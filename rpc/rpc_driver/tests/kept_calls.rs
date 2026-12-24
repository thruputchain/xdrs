//! A handler can keep a call's bytes past its reply, taking the buffer they
//! arrived in; the reply then goes out in another.

use std::borrow::Cow;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use thruput_rpc_driver::loopback::LoopbackLink;
use thruput_rpc_driver::{
    ProgVers, RpcError, RpcSender, RpcServer, ServiceMap, connect_client, handler::RpcHandler,
};
use tokio::sync::mpsc;

const KEEPER: ProgVers = ProgVers::new(700, 1);

/// Keeps every call's bytes. Proc 1 then replies with their length, proc 2
/// fails, and proc 3 replies only after it has yielded.
struct Keeper {
    kept: mpsc::UnboundedSender<Kept>,
}

struct Kept {
    bytes: Vec<u8>,
    was_owned: bool,
}

#[async_trait]
impl RpcHandler for Keeper {
    async fn dispatch(&self, proc: u32, data: &[u8]) -> Result<Vec<u8>, RpcError> {
        self.dispatch_call(proc, &mut Cow::Borrowed(data)).await
    }

    fn dispatch_call<'a>(
        &'a self,
        proc: u32,
        call: &'a mut Cow<'_, [u8]>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<u8>, RpcError>> + Send + 'a>> {
        Box::pin(async move {
            let call = std::mem::take(call);
            let was_owned = matches!(call, Cow::Owned(_));
            let bytes = call.into_owned();
            let len = bytes.len() as u64;
            let _ = self.kept.send(Kept { bytes, was_owned });
            match proc {
                1 => Ok(len.to_be_bytes().to_vec()),
                2 => Err(RpcError::SystemError),
                3 => {
                    tokio::task::yield_now().await;
                    Ok(len.to_be_bytes().to_vec())
                }
                _ => Err(RpcError::InvalidProcedure),
            }
        })
    }

    fn prog_vers(&self) -> ProgVers {
        KEEPER
    }
}

fn keeper() -> (ServiceMap, mpsc::UnboundedReceiver<Kept>) {
    let (kept, calls) = mpsc::unbounded_channel();
    let mut services = ServiceMap::new();
    services.add_service(Box::new(Keeper { kept }));
    (services, calls)
}

/// Each payload has its own length and contents, so a buffer that the driver
/// still used after handing it over would show.
fn payload(i: u8) -> Vec<u8> {
    vec![i; 4 * (usize::from(i) + 1)]
}

async fn call_and_keep(client: &dyn RpcSender, calls: &mut mpsc::UnboundedReceiver<Kept>) -> bool {
    let mut all_owned = true;
    for i in 0..60 {
        let mut call = client.call_buf();
        call.extend_from_slice(&payload(i));
        let reply = client.send_call(KEEPER, 1 + u32::from(i % 3), call).await;
        if i % 3 == 1 {
            assert_eq!(reply.unwrap_err(), RpcError::SystemError);
        } else {
            let len = payload(i).len() as u64;
            assert_eq!(&*reply.unwrap(), len.to_be_bytes());
        }
    }
    // Every reply is in, and the calls are still as they were sent.
    for i in 0..60 {
        let kept = calls.recv().await.unwrap();
        assert_eq!(kept.bytes, payload(i));
        all_owned &= kept.was_owned;
    }
    all_owned
}

#[tokio::test]
async fn kept_calls_outlive_their_replies_over_tcp() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (services, mut calls) = keeper();
    RpcServer::new(listener, services).spawn();
    let client = Arc::new(connect_client(&addr).await.unwrap());
    assert!(
        call_and_keep(&*client, &mut calls).await,
        "the driver hands over its own buffer"
    );
}

#[tokio::test]
async fn kept_calls_outlive_their_replies_over_loopback() {
    let (services, mut calls) = keeper();
    let link = LoopbackLink::connect(ServiceMap::new(), services);
    let (client, _server) = link.senders();
    // The caller's buffer is lent, so keeping the bytes copies them.
    assert!(!call_and_keep(&client, &mut calls).await);
}
