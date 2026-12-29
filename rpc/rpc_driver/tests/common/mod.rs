//! Helpers shared by the driver's test binaries.

use std::net::SocketAddr;

use thruput_rpc_driver::{CallBuf, ConnectionConfig, RpcServer, ServiceMap, handler::RpcHandler};
use tokio::net::TcpListener;

pub(crate) fn call_with(payload: &[u8]) -> CallBuf {
    let mut call = CallBuf::new();
    call.extend_from_slice(payload);
    call
}

/// Serve `service` with the default configuration and return the address.
pub(crate) async fn start_server(service: Box<dyn RpcHandler>) -> SocketAddr {
    let mut services = ServiceMap::new();
    services.add_service(service);
    start_server_with_config(ConnectionConfig::new(None, services)).await
}

/// Start a server with the given config (services are in the config).
pub(crate) async fn start_server_with_config(config: ConnectionConfig) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    RpcServer::new_with_config(listener, config).spawn();
    addr
}
