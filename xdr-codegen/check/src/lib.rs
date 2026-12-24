//! Compiles and tests thruput-xdr-codegen's Rust output for check.x and
//! plain.x, which `xdr-codegen/tests/golden.rs` keeps current. Adapted from
//! hogd's `x23/tests/rust_check`.

#[rustfmt::skip]
#[allow(missing_debug_implementations, clippy::wildcard_imports)]
mod generated;
pub use generated::*;

// Generated from plain.x without the xdrs derives.
#[rustfmt::skip]
pub mod plain;

use std::sync::Arc;
use thruput_rpc_api::{ProgramError, RpcError};

// In-place decoding fixes the field's lifetime behind a mutable pointer.
// Generated borrowed newtypes must accept a reader that outlives that field.
#[derive(Debug, xdrs::ReadXDR, xdrs::WriteXDR)]
pub struct BorrowedHash<'a> {
    pub hash: &'a Hash,
}

/// A `private_inner` newtype gets its public API from the crate that includes
/// the generated module, here in units of a hundred ticks.
///
/// Another crate can neither wrap a value nor read one back:
///
/// ```compile_fail,E0624
/// let _ = thruput_xdrc_check::Ticks::new(1);
/// ```
///
/// ```compile_fail,E0624
/// let _ = thruput_xdrc_check::Ticks::ZERO.into_inner();
/// ```
///
/// ```compile_fail,E0277
/// let _ = thruput_xdrc_check::Ticks::from(1u64);
/// ```
///
/// ```compile_fail,E0614
/// let _ = *thruput_xdrc_check::Ticks::ZERO;
/// ```
impl Ticks {
    pub const ZERO: Ticks = Ticks::new(0);

    pub const fn from_hundreds(hundreds: u64) -> Ticks {
        Ticks::new(hundreds * 100)
    }

    pub const fn into_hundreds(self) -> u64 {
        self.into_inner() / 100
    }
}

// Bytes kept private the same way. Only a fixed length can leave its wrapper
// in a `const fn`.
impl Seed {
    pub const fn from_byte(byte: u8) -> Seed {
        Seed::new([byte; 32])
    }

    pub const fn first_byte(self) -> u8 {
        self.into_inner()[0]
    }
}

impl Token {
    pub fn byte_count(self) -> usize {
        self.into_inner().len()
    }
}

#[derive(Debug)]
pub struct Server;

// Handlers are plain `async fn`s; a concrete reply type refines the trait's
// `impl EncodesAs<_>`.
#[allow(refining_impl_trait)]
impl check_check_v1 for Server {
    async fn ping(&self) -> Result<(), ProgramError> {
        Ok(())
    }

    async fn report(&self, _: Hash, _: i32) -> Result<(), ProgramError> {
        Ok(())
    }

    async fn add(&self, a: i32, b: u64) -> Result<i32, ProgramError> {
        Ok(a + b as i32)
    }

    async fn submit(&self, _batch: TxBatch, _urgent: bool) -> Result<Outcome, ProgramError> {
        Ok(Outcome::REJECTED)
    }

    async fn credit(&self, _amount: Amount, tx: Tx) -> Result<Receipt, ProgramError> {
        Ok(Receipt {
            outcome: Outcome::REJECTED,
            tx: Some(tx),
        })
    }

    async fn verify(&self, _hash: Hash) -> Result<bool, ProgramError> {
        Ok(true)
    }

    async fn pending(&self) -> Result<TxBatch, ProgramError> {
        Ok(TxBatch::default())
    }

    async fn scale(&self, t: T) -> Result<T, ProgramError> {
        Ok(t * 2)
    }

    async fn ratio(&self, f: f32, r: Reading) -> Result<f64, ProgramError> {
        Ok(f as f64 * r.sum.total)
    }
}

// Replies can be anything that encodes like the wire type: borrowed from the
// server or shared with it, instead of an owned copy.
struct SharedServer {
    receipt: Receipt,
    pending: Vec<Arc<Tx>>,
}

#[allow(refining_impl_trait)]
impl check_check_v1 for SharedServer {
    async fn ping(&self) -> Result<(), ProgramError> {
        Ok(())
    }

    async fn report(&self, _: Hash, _: i32) -> Result<(), ProgramError> {
        Ok(())
    }

    async fn add(&self, a: i32, b: u64) -> Result<i32, ProgramError> {
        Ok(a + b as i32)
    }

    async fn submit(&self, _batch: TxBatch, _urgent: bool) -> Result<&Outcome, ProgramError> {
        Ok(&self.receipt.outcome)
    }

    async fn credit(&self, _amount: Amount, _tx: Tx) -> Result<&Receipt, ProgramError> {
        Ok(&self.receipt)
    }

    async fn verify(&self, _hash: Hash) -> Result<bool, ProgramError> {
        Ok(true)
    }

    async fn pending(&self) -> Result<Arc<[Arc<Tx>]>, ProgramError> {
        Ok(self.pending.iter().cloned().collect())
    }

    async fn scale(&self, t: T) -> Result<T, ProgramError> {
        Ok(t * 2)
    }

    async fn ratio(&self, f: f32, r: Reading) -> Result<f64, ProgramError> {
        Ok(f as f64 * r.sum.total)
    }
}

// A handler may also return its reply opaquely, as the trait declares it.
struct OpaqueServer {
    pending: Vec<Tx>,
}

impl check_check_v1 for OpaqueServer {
    async fn ping(&self) -> Result<impl xdrs::EncodesAs<()>, ProgramError> {
        Ok(())
    }

    async fn report(&self, _: Hash, _: i32) -> Result<impl xdrs::EncodesAs<()>, ProgramError> {
        Ok(())
    }

    async fn add(&self, a: i32, b: u64) -> Result<impl xdrs::EncodesAs<i32>, ProgramError> {
        Ok(a + b as i32)
    }

    async fn submit(
        &self,
        _batch: TxBatch,
        _urgent: bool,
    ) -> Result<impl xdrs::EncodesAs<Outcome>, ProgramError> {
        Ok(Outcome::REJECTED)
    }

    async fn credit(
        &self,
        _amount: Amount,
        tx: Tx,
    ) -> Result<impl xdrs::EncodesAs<Receipt>, ProgramError> {
        Ok(Receipt {
            outcome: Outcome::REJECTED,
            tx: Some(tx),
        })
    }

    async fn verify(&self, _hash: Hash) -> Result<impl xdrs::EncodesAs<bool>, ProgramError> {
        Ok(true)
    }

    async fn pending(&self) -> Result<impl xdrs::EncodesAs<TxBatch>, ProgramError> {
        Ok(&self.pending[..])
    }

    async fn scale(&self, t: T) -> Result<impl xdrs::EncodesAs<T>, ProgramError> {
        Ok(t * 2)
    }

    async fn ratio(&self, f: f32, r: Reading) -> Result<impl xdrs::EncodesAs<f64>, ProgramError> {
        Ok(f as f64 * r.sum.total)
    }
}

pub fn dispatcher() -> check_check_v1_Dispatcher<Server> {
    check_check_v1_Dispatcher::new(Box::new(Server))
}

// Dispatchers are services the RPC server holds as trait objects.
pub fn handlers(receipt: Receipt) -> Vec<Box<dyn thruput_rpc_api::RpcHandler>> {
    vec![
        Box::new(dispatcher()),
        Box::new(check_check_v1_Dispatcher::new(Box::new(SharedServer {
            receipt,
            pending: Vec::new(),
        }))),
        Box::new(check_check_v1_Dispatcher::new(Box::new(OpaqueServer {
            pending: Vec::new(),
        }))),
    ]
}

// Clients take any argument that encodes like the wire type, so each of these
// shapes has to keep compiling: the owned value, slices of borrowed or shared
// elements, and pointers to it.
pub async fn call_sites(
    client: &check_check_v1_Client,
    batch: &TxBatch,
    tx: &mut Tx,
) -> Result<(), RpcError> {
    client.ping().await?;
    client.add(1, 2).await?;

    client.submit(batch, true).await?;
    let arcs: Vec<Arc<Tx>> = batch.iter().cloned().map(Arc::new).collect();
    client.submit(&arcs[..], false).await?;
    let refs: Vec<&Tx> = batch.iter().collect();
    client.submit(refs.as_slice(), false).await?;

    client.credit(&5, &*tx).await?;
    client.credit(&5, tx).await?;
    client.credit(&5, &Arc::new(tx.clone())).await?;
    client.credit(&5, &Box::new(tx.clone())).await?;

    client.verify(&Hash::default()).await?;
    client.pending().await?;
    client.scale(&3).await?;
    client.ratio(0.5, &reading()).await?;
    Ok(())
}

pub fn reading() -> Reading {
    Reading {
        level: 1.5,
        sum: Reading_sum { total: 4.0 },
        last: Reading_last::TRUE { value: -0.0 },
    }
}

// Generated client futures have to stay Send to be spawned.
fn _client_futures_are_send(client: &check_check_v1_Client, batch: &TxBatch, tx: &mut Tx) {
    fn send<T: Send>(_: T) {}
    send(call_sites(client, batch, tx));
}

/// `#[rust(untrusted)]`: the server takes a `SignedRequest` only wrapped, and
/// reads it only once `Validate` passes. The client gets the `Ruling` back
/// wrapped too, and checks it against its request.
///
/// The type itself has no reader:
///
/// ```compile_fail,E0277
/// let _: thruput_xdrc_check::SignedRequest = xdrs::txs::decode(&[]).unwrap();
/// ```
#[derive(Debug)]
pub struct SignedServer {
    /// Each signer's key: here the "signature" must equal it.
    pub keys: Vec<(u32, [u8; 4])>,
}

impl xdrs::Validate for SignedRequest {
    type Context<'a> = SignedServer;
    type Error = &'static str;
    fn validate(&self, server: &SignedServer) -> Result<(), &'static str> {
        match server.keys.iter().find(|(id, _)| *id == self.signer) {
            Some((_, key)) if *key == self.signature => Ok(()),
            Some(_) => Err("bad signature"),
            None => Err("unknown signer"),
        }
    }
}

/// A client checks a ruling against the transaction it asked about.
impl xdrs::Validate for Ruling {
    type Context<'a> = Tx;
    type Error = &'static str;
    fn validate(&self, tx: &Tx) -> Result<(), &'static str> {
        match self {
            Ruling::TRUE { hash } if *hash != tx.hash => Err("ruling for another transaction"),
            _ => Ok(()),
        }
    }
}

/// Defined outside check.x, as a type from another `.x` file is, so the
/// generator does not know it is untrusted. The handler still gets it
/// wrapped, through `xdrs::Decoded`:
///
/// ```compile_fail,E0277
/// let _: thruput_xdrc_check::ForeignSigned = xdrs::txs::decode(&[0; 8]).unwrap();
/// ```
#[derive(
    Clone,
    Debug,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    schemars::JsonSchema,
    xdrs::ReadXDR,
    xdrs::WriteXDR,
    xdrs::ConstXDRSize,
    xdrs::XDR,
)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[xdr(untrusted)]
pub struct ForeignSigned {
    pub signer: u32,
    pub signature: [u8; 4],
}

impl xdrs::Validate for ForeignSigned {
    type Context<'a> = SignedServer;
    type Error = &'static str;
    fn validate(&self, server: &SignedServer) -> Result<(), &'static str> {
        server
            .keys
            .contains(&(self.signer, self.signature))
            .then_some(())
            .ok_or("bad signature")
    }
}

#[allow(refining_impl_trait)]
impl signed_signed_v1 for SignedServer {
    async fn submit_signed(
        &self,
        request: xdrs::Untrusted<SignedRequest>,
        tip: u32,
    ) -> Result<Ruling, ProgramError> {
        Ok(match request.validate(self) {
            Ok(request) if tip > 0 => Ruling::TRUE {
                hash: request.tx.hash,
            },
            _ => Ruling::FALSE,
        })
    }

    async fn check_foreign(
        &self,
        signed: xdrs::Untrusted<ForeignSigned>,
    ) -> Result<bool, ProgramError> {
        Ok(signed.validate(self).is_ok())
    }

    async fn count_valid(
        &self,
        batch: SignedBatch,
        others: SignedRequests,
        relayed: Relayed,
    ) -> Result<u32, ProgramError> {
        // The batch's own fields are plain; only the signed ones wait on a
        // check.
        let requests = Vec::from(batch.requests)
            .into_iter()
            .chain(batch.extra)
            .chain(Vec::from(others));
        let relayed = match relayed {
            Relayed::_0 { request } => Some(request),
            _ => None,
        };
        let valid = requests
            .chain(relayed)
            .filter(|r| r.clone().validate(self).is_ok())
            .count()
            + usize::from(batch.foreign.validate(self).is_ok());
        Ok(valid as u32)
    }

    async fn echo_signed(
        &self,
        signed: xdrs::Untrusted<SignedRequest>,
    ) -> Result<SignedAlias, ProgramError> {
        // Relayed as it is: a handler can reply with an unchecked value.
        Ok(signed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::{Future, pending, poll_fn};
    use std::pin::pin;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::{Context, Poll, Waker};
    use thruput_rpc_api::{CallBuf, ProgVers, RpcHandler, RpcResponse, RpcSender};

    type Decode<'a> = &'a mut (dyn for<'reply> FnMut(&'reply [u8]) -> Result<(), RpcError> + Send);

    /// Runs each call through the dispatcher in place. It keeps the default
    /// `send_call_decoded`, so the client decodes an owned response.
    struct Loopback<T>(check_check_v1_Dispatcher<T>);

    #[async_trait::async_trait]
    impl<T: check_check_v1> RpcSender for Loopback<T> {
        fn call_buf(&self) -> CallBuf {
            CallBuf::new()
        }

        async fn send_call(
            &self,
            progvers: ProgVers,
            proc: u32,
            call: CallBuf,
        ) -> Result<RpcResponse, RpcError> {
            assert_eq!(progvers, self.0.prog_vers());
            let reply = self.0.dispatch(proc, call.payload()).await?;
            Ok(RpcResponse::from_payload(reply))
        }
    }

    /// Decodes the way a driver connection does: the call waits once, then
    /// `decode` runs on a reply the sender owns. `send_call` is off limits.
    struct Reader<T>(check_check_v1_Dispatcher<T>);

    #[async_trait::async_trait]
    impl<T: check_check_v1> RpcSender for Reader<T> {
        fn call_buf(&self) -> CallBuf {
            CallBuf::new()
        }

        async fn send_call(
            &self,
            _: ProgVers,
            _: u32,
            _: CallBuf,
        ) -> Result<RpcResponse, RpcError> {
            panic!("generated clients call send_call_decoded");
        }

        async unsafe fn send_call_decoded(
            &self,
            progvers: ProgVers,
            proc: u32,
            call: CallBuf,
            decode: Decode<'_>,
        ) -> Result<(), RpcError> {
            assert_eq!(progvers, self.0.prog_vers());
            let reply = self.0.dispatch(proc, call.payload()).await?;
            let mut waited = false;
            poll_fn(|_| {
                if std::mem::replace(&mut waited, true) {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            })
            .await;
            decode(&reply)
        }
    }

    /// Never answers, and records when the call future is dropped.
    struct Stalled(Arc<AtomicBool>);

    struct SetOnDrop(Arc<AtomicBool>);

    impl Drop for SetOnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[async_trait::async_trait]
    impl RpcSender for Stalled {
        fn call_buf(&self) -> CallBuf {
            CallBuf::new()
        }

        async fn send_call(
            &self,
            _: ProgVers,
            _: u32,
            _: CallBuf,
        ) -> Result<RpcResponse, RpcError> {
            panic!("generated clients call send_call_decoded");
        }

        async unsafe fn send_call_decoded(
            &self,
            _: ProgVers,
            _: u32,
            _: CallBuf,
            _: Decode<'_>,
        ) -> Result<(), RpcError> {
            let _dropped = SetOnDrop(self.0.clone());
            pending().await
        }
    }

    /// Takes fire-and-forget calls only, and keeps what each one sent.
    #[derive(Default)]
    struct Unanswered(Mutex<Vec<(ProgVers, u32, Vec<u8>)>>);

    #[async_trait::async_trait]
    impl RpcSender for Unanswered {
        fn call_buf(&self) -> CallBuf {
            CallBuf::new()
        }

        async fn send_call(
            &self,
            _: ProgVers,
            _: u32,
            _: CallBuf,
        ) -> Result<RpcResponse, RpcError> {
            panic!("a fire-and-forget call waits for no reply");
        }

        async fn send_fire_and_forget(
            &self,
            progvers: ProgVers,
            proc: u32,
            call: CallBuf,
        ) -> Result<(), RpcError> {
            let sent = (progvers, proc, call.payload().to_vec());
            self.0.lock().unwrap().push(sent);
            Ok(())
        }
    }

    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = pin!(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(out) = f.as_mut().poll(&mut cx) {
                return out;
            }
        }
    }

    fn tx() -> Tx {
        Tx {
            seq: 7,
            memo: Default::default(),
            note: Default::default(),
            hash: Hash::default(),
            digest: [1; 32],
            sig: [2; SIG_SIZE as usize],
        }
    }

    fn round_trip(client: &check_check_v1_Client) {
        block_on(async {
            client.ping().await.unwrap();
            assert_eq!(client.add(1, 2).await.unwrap(), 3);
            assert!(client.verify(&Hash::default()).await.unwrap());
            assert_eq!(client.scale(&3).await.unwrap(), 6);
            assert_eq!(client.ratio(0.5, &reading()).await.unwrap(), 2.0);
            let tx = tx();
            let receipt = client.credit(&5, &tx).await.unwrap();
            assert_eq!(receipt.tx, Some(tx));
        });
    }

    #[test]
    fn private_inner_bytes_decode_owned_and_in_place() {
        const SEED: Seed = Seed::from_byte(7);
        assert_eq!(SEED.first_byte(), 7);
        let bytes = xdrs::txs::encode(&SEED).unwrap();
        assert_eq!(bytes, [7; 32]);
        assert_eq!(xdrs::txs::decode::<Seed>(&bytes).unwrap(), SEED);
        assert_eq!(xdrs::txs::decode::<&Seed>(&bytes).unwrap(), &SEED);

        let token = xdrs::txs::decode::<Token>(&[0, 0, 0, 2, 5, 6, 0, 0]).unwrap();
        assert_eq!(token.byte_count(), 2);
    }

    #[test]
    fn private_inner_newtype_encodes_as_its_wrapped_value() {
        const SOME_TICKS: Ticks = Ticks::from_hundreds(36);
        assert_eq!(SOME_TICKS.into_hundreds(), 36);
        assert!(Ticks::ZERO < SOME_TICKS);
        let bytes = xdrs::txs::encode(&SOME_TICKS).unwrap();
        assert_eq!(bytes, xdrs::txs::encode(&3_600u64).unwrap());
        assert_eq!(xdrs::txs::decode::<Ticks>(&bytes).unwrap(), SOME_TICKS);
    }

    #[test]
    fn clients_decode_owned_replies() {
        round_trip(&check_check_v1_Client::new(Arc::new(
            Loopback(dispatcher()),
        )));
    }

    #[test]
    fn clients_decode_where_the_sender_holds_the_reply() {
        round_trip(&check_check_v1_Client::new(Arc::new(Reader(dispatcher()))));
    }

    #[test]
    fn borrowed_and_shared_replies_decode_like_owned_ones() {
        let receipt = Receipt {
            outcome: Outcome::REJECTED,
            tx: Some(tx()),
        };
        let batch = TxBatch::try_from(vec![tx(), tx()]).unwrap();
        let shared = check_check_v1_Client::new(Arc::new(Reader(check_check_v1_Dispatcher::new(
            Box::new(SharedServer {
                receipt: receipt.clone(),
                pending: batch.iter().cloned().map(Arc::new).collect(),
            }),
        ))));
        let opaque = check_check_v1_Client::new(Arc::new(Loopback(
            check_check_v1_Dispatcher::new(Box::new(OpaqueServer {
                pending: batch.to_vec(),
            })),
        )));
        block_on(async {
            assert_eq!(shared.credit(&5, &tx()).await.unwrap(), receipt);
            assert_eq!(
                shared.submit(&batch, false).await.unwrap(),
                Outcome::REJECTED
            );
            assert_eq!(shared.pending().await.unwrap(), batch);
            assert_eq!(opaque.pending().await.unwrap(), batch);
        });
    }

    #[test]
    fn void_procedures_can_be_called_without_waiting() {
        let sender = Arc::new(Unanswered::default());
        let client = check_check_v1_Client::new(sender.clone());
        let hash = Hash::default();
        block_on(async {
            client.fire_and_forget().ping().await.unwrap();
            client.fire_and_forget().report(&hash, -1).await.unwrap();
        });
        let progvers = dispatcher().prog_vers();
        assert_eq!(
            *sender.0.lock().unwrap(),
            [
                (progvers, 0, vec![]),
                (progvers, 8, xdrs::txs::encode(&(&hash, -1i32)).unwrap()),
            ]
        );
    }

    #[test]
    fn dropping_a_waiting_client_call_drops_the_call() {
        let dropped = Arc::new(AtomicBool::new(false));
        let client = check_check_v1_Client::new(Arc::new(Stalled(dropped.clone())));
        {
            let mut call = pin!(client.add(1, 2));
            let poll = call.as_mut().poll(&mut Context::from_waker(Waker::noop()));
            assert!(poll.is_pending());
            assert!(!dropped.load(Ordering::SeqCst));
        }
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn case_values_keep_the_switch_type() {
        let max = Unsigned::_4294967295 { v: 1 };
        let bytes = xdrs::txs::encode(&max).unwrap();
        assert_eq!(bytes, [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 1]);
        assert_eq!(xdrs::txs::decode::<Unsigned>(&bytes).unwrap(), max);
        assert_eq!(max.k(), u32::MAX);
        assert_eq!(Unsigned::_0x80000000.k(), 0x8000_0000);
        assert_eq!(Unsigned::_MAX_BATCH.k(), MAX_BATCH);
        assert_eq!(Unsigned::_V.k(), V);
        assert_eq!(xdrs::txs::encode(&Unsigned::_V).unwrap(), [0, 0, 0, 9]);

        let neg = Signed::_neg1 { v: 2 };
        let bytes = xdrs::txs::encode(&neg).unwrap();
        assert_eq!(bytes, [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 2]);
        assert_eq!(xdrs::txs::decode::<Signed>(&bytes).unwrap(), neg);
        assert_eq!(Signed::_neg2147483648.k(), i32::MIN);
    }

    #[test]
    fn typedefd_switch_types_resolve() {
        let last = ByIndex::_4294967295 { v: 3 };
        let bytes = xdrs::txs::encode(&last).unwrap();
        assert_eq!(bytes, [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 3]);
        assert_eq!(xdrs::txs::decode::<ByIndex>(&bytes).unwrap(), last);
        let i: Index = last.i();
        assert_eq!(i, u32::MAX);
        assert_eq!(ByIndex::_1.i(), 1);

        let f: Flag = ByFlag::TRUE { v: 4 }.f();
        assert!(f);
        assert!(!ByFlag::FALSE.f());
        assert!(xdrs::txs::decode::<ByFlag>(&[0, 0, 0, 2]).is_err());
    }

    fn txs<T: xdrs::WriteXDR>(v: &T) -> Vec<u8> {
        xdrs::txs::encode(v).unwrap()
    }

    #[test]
    fn default_arms_and_shared_arms() {
        // Two cases share an arm; each keeps its own value.
        let hi = UnsignedDefault::_0x80000000 { v: 1 };
        assert_eq!(txs(&hi), [0x80, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(hi.k(), 0x8000_0000);
        assert_eq!(UnsignedDefault::_4294967295 { v: 1 }.k(), u32::MAX);
        assert_eq!(UnsignedDefault::_7.k(), 7);
        // An unknown value lands in the default arm and keeps its value.
        let other = xdrs::txs::decode::<UnsignedDefault>(&[0xff, 0, 0, 0]).unwrap();
        assert_eq!(other.k(), 0xff00_0000);
        assert_eq!(txs(&other), [0xff, 0, 0, 0]);

        assert_eq!(SignedDefault::_neg1.k(), -1);
        assert_eq!(SignedDefault::_MAX_BATCH.k(), MAX_BATCH as i32);
        let other =
            xdrs::txs::decode::<SignedDefault>(&[0xff, 0xff, 0xff, 0xfe, 0, 0, 0, 9]).unwrap();
        assert_eq!(other.k(), -2);

        assert!(BoolDefault::TRUE { v: 1 }.ok());
        let other = xdrs::txs::decode::<BoolDefault>(&[0, 0, 0, 0]).unwrap();
        assert!(!other.ok());
    }

    #[test]
    fn typedefd_enum_and_single_case_unions() {
        let ok = ByVerdict::OK { n: 3 };
        let v: Verdict = ok.v();
        assert_eq!(v, Status::OK);
        assert_eq!(txs(&ok), [0, 0, 0, 0, 0, 0, 0, 3]);
        assert_eq!(ByVerdict::REJECTED.v(), Status::REJECTED);

        let c: Code = ByCode::_0.c();
        assert_eq!(c, 0);
        assert!(xdrs::txs::decode::<ByCode>(&[0, 0, 0, 1]).is_err());
    }

    #[test]
    #[cfg(feature = "serde")]
    fn opaque_arms_serialize_as_hex() {
        let sig = Sig::_0 { sig: [0xab; 64] };
        let json = serde_json::to_string(&sig).unwrap();
        assert_eq!(json, format!(r#"{{"_0":{{"sig":"{}"}}}}"#, "ab".repeat(64)));
        assert_eq!(serde_json::from_str::<Sig>(&json).unwrap(), sig);
    }

    #[test]
    fn lowercase_booleans_are_true_and_false() {
        assert!(LowerBool::TRUE { v: 1 }.b());
        assert!(!LowerBool::FALSE.b());
        assert_eq!(txs(&LowerBool::TRUE { v: 3 }), [0, 0, 0, 1, 0, 0, 0, 3]);
        assert_eq!(LowerInt::TRUE { v: 0 }.k(), 1);
        assert_eq!(txs(&LowerInt::_2), [0, 0, 0, 2]);
    }

    #[test]
    fn enum_values_may_be_names() {
        assert_eq!(Aliased::SAME, Aliased::FIRST);
        assert_eq!(Aliased::SAME.0, 7);
        assert_eq!(Aliased::OTHER.0, Status::REJECTED.0);
        assert_eq!(Aliased::CONSTANT.0, MAX_BATCH as i32);
    }

    const CONST_MAX: ConstUnsigned = ConstUnsigned::_4294967295 { v: 5 };
    const CONST_MAX_TXS: [u8; CONST_MAX.const_txs_size()] = {
        let mut w = xdrs::txs::ConstWriter::<{ CONST_MAX.const_txs_size() }>::new();
        CONST_MAX.const_write_txs(&mut w);
        w.into_bytes()
    };

    const ALIAS_DEFAULT: ConstAliasDefault = ConstAliasDefault::Default { i: 7 };
    const ALIAS_DEFAULT_TXS: [u8; ALIAS_DEFAULT.const_txs_size()] = {
        let mut w = xdrs::txs::ConstWriter::<{ ALIAS_DEFAULT.const_txs_size() }>::new();
        ALIAS_DEFAULT.const_write_txs(&mut w);
        w.into_bytes()
    };

    #[test]
    fn const_writers_on_a_default_arm_switched_on_an_alias() {
        assert_eq!(ALIAS_DEFAULT_TXS, [0, 0, 0, 7]);
        assert_eq!(ALIAS_DEFAULT_TXS.as_slice(), txs(&ALIAS_DEFAULT).as_slice());
        let i: Index = ALIAS_DEFAULT.i();
        assert_eq!(i, 7);
        assert_eq!(
            xdrs::txs::decode::<ConstAliasDefault>(&ALIAS_DEFAULT_TXS).unwrap(),
            ALIAS_DEFAULT
        );
    }

    #[test]
    fn const_writers_and_inline_unions() {
        assert_eq!(CONST_MAX_TXS, [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 5]);
        assert_eq!(CONST_MAX_TXS.as_slice(), txs(&CONST_MAX).as_slice());
        assert_eq!(ConstUnsigned::_0xA.i(), 10);

        let tagged = Tagged {
            tag: Tagged_tag::_4294967295 { v: 6 },
        };
        assert_eq!(txs(&tagged), [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 6]);
        assert_eq!(xdrs::txs::decode::<Tagged>(&txs(&tagged)).unwrap(), tagged);
        assert_eq!(tagged.tag.k(), u32::MAX);
    }

    #[test]
    fn default_tags_do_not_collide_with_cases() {
        let idle = BySignal::IDLE { n: 1 };
        assert_eq!(txs(&idle), [0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(xdrs::txs::decode::<BySignal>(&txs(&idle)).unwrap(), idle);
        assert_eq!(txs(&BySignal::DOWN), [0xff, 0xff, 0xff, 0xff]);
        assert_eq!(BySignal::DOWN.s(), Signal::DOWN);
        let up = xdrs::txs::decode::<BySignal>(&[0, 0, 0, 1]).unwrap();
        assert_eq!(up.s(), Signal::UP);
        assert_eq!(txs(&up), [0, 0, 0, 1]);

        assert_eq!(txs(&Wrapping::_0), [0, 0, 0, 0]);
        assert_eq!(Wrapping::_CASES.k(), CASES);
        assert_eq!(txs(&Wrapping::_CASES), [0, 0, 0, 11]);
        let max = Wrapping::_4294967295 { v: 2 };
        assert_eq!(xdrs::txs::decode::<Wrapping>(&txs(&max)).unwrap(), max);
        let other = xdrs::txs::decode::<Wrapping>(&[0, 0, 0, 5, 0, 0, 0, 9]).unwrap();
        assert_eq!(other.k(), 5);
        assert_eq!(txs(&other), [0, 0, 0, 5, 0, 0, 0, 9]);
    }

    fn cxs<T: xdrs::WriteXDR>(v: &T) -> Vec<u8> {
        xdrs::cxs::encode(v).unwrap()
    }

    // A discriminant is encoded as its switch type, so CXS bytes match what
    // x23's C++ writes: an unsigned int switch encodes unsigned, also through
    // a typedef and in a default arm, and an int switch signed.
    #[test]
    fn discriminants_encode_by_switch_type() {
        assert_eq!(cxs(&UnsignedDefault::Default { k: 32 }), [0x20]);
        assert_eq!(cxs(&Unsigned::_0x80000000), [0xbf, 0, 0, 0, 0x80]);
        let max = ByIndex::_4294967295 { v: 3 };
        assert_eq!(cxs(&max), [0xbf, 0xff, 0xff, 0xff, 0xff, 0x03]);
        assert_eq!(xdrs::cxs::decode::<ByIndex>(&cxs(&max)).unwrap(), max);
        let signed = SignedDefault::Default { k: 32, other: 1 };
        assert_eq!(cxs(&signed), [0x3f, 0x20, 0x01]);
        assert_eq!(
            xdrs::cxs::decode::<SignedDefault>(&cxs(&signed)).unwrap(),
            signed
        );

        // A default arm holds its discriminant with the switch type.
        let other = xdrs::cxs::decode::<UnsignedDefault>(&[0x20]).unwrap();
        let k: u32 = other.k();
        assert_eq!(k, 32);
        // A bool discriminant is only 0 or 1, even with a default arm.
        assert!(!xdrs::cxs::decode::<BoolDefault>(&[0x00]).unwrap().ok());
        assert!(xdrs::cxs::decode::<BoolDefault>(&[0x02]).is_err());
    }

    // An enum's schema is the XDR enum, with its members' names and values,
    // not the newtype's one-field struct, so a union switched on it, directly
    // or through a typedef, takes its case labels from it.
    #[test]
    fn enums_describe_themselves_as_enums() {
        use xdrs::xdr_repr::{HasSpecification, XDR};
        assert_eq!(
            Status::def().to_string(),
            "enum Status {\n\tOK = 0,\n\tREJECTED = 1,\n};\n"
        );
        // A reference to the enum names it without building its members.
        use xdrs::xdr_repr::{Declaration, HasTypeDef, TypeSpec, ident};
        assert_eq!(Status::type_ident(), ident("Status"));
        assert_eq!(
            Status::named_declaration(ident("s")),
            Declaration::Named {
                name: ident("s"),
                ty: TypeSpec::Ident(ident("Status")),
            }
        );
        // Members that name another member or a constant take its value.
        assert_eq!(
            Aliased::def().to_string(),
            "enum Aliased {\n\tFIRST = 7,\n\tSAME = 7,\n\tOTHER = 1,\n\tCONSTANT = 4,\n};\n"
        );
        assert_eq!(
            Outcome::spec().to_string(),
            "union Outcome switch (Status which)\n{\ncase OK:\n\tHash hash;\n\
             case REJECTED:\n\tvoid;\n};\n\n"
        );
        assert_eq!(
            ByVerdict::spec().to_string(),
            "union ByVerdict switch (Status which)\n{\ncase OK:\n\tint n;\n\
             case REJECTED:\n\tvoid;\n};\n\n"
        );
        assert_eq!(
            BySignal::spec().to_string(),
            "union BySignal switch (Signal which)\n{\ncase IDLE:\n\tint n;\n\
             case DOWN:\n\tvoid;\ndefault:\n\tvoid;\n};\n\n"
        );
    }

    fn bulk(byte: u8) -> Bulk {
        Bulk {
            bytes: vec![byte; 5].try_into().unwrap(),
        }
    }

    fn shares() -> Shares {
        Shares {
            whole: Arc::new(bulk(1)),
            maybe: Some(Arc::new(bulk(2))),
            list: vec![Arc::new(bulk(3))].try_into().unwrap(),
            pair: [Arc::new(bulk(4)), Arc::new(bulk(5))],
            txs: Arc::new(vec![tx()].try_into().unwrap()),
        }
    }

    // Cloning the holder of an `Arc` field does not copy what it shares.
    #[test]
    fn clones_share_arc_fields() {
        let shares = shares();
        let clone = shares.clone();
        assert!(Arc::ptr_eq(&shares.whole, &clone.whole));
        assert!(Arc::ptr_eq(&shares.txs, &clone.txs));
    }

    #[test]
    fn arc_fields_encode_as_what_they_share() {
        let shares = shares();
        let bare = (
            (bulk(1), Some(bulk(2))),
            xdr_common::VecM::<Bulk, 4>::try_from(vec![bulk(3)]).unwrap(),
            [bulk(4), bulk(5)],
            TxBatch::try_from(vec![tx()]).unwrap(),
        );
        assert_eq!(txs(&shares), txs(&bare));
        assert_eq!(cxs(&shares), cxs(&bare));
        assert_eq!(xdrs::txs::decode::<Shares>(&txs(&shares)).unwrap(), shares);

        let result = SharesResult::TRUE {
            shares: Arc::new(shares),
        };
        assert_eq!(
            xdrs::txs::decode::<SharesResult>(&txs(&result)).unwrap(),
            result
        );
    }

    #[test]
    fn arc_fields_are_described_as_what_they_share() {
        use xdrs::xdr_repr::XDR;
        assert_eq!(
            Shares::def().to_string(),
            "struct Shares {\n\tBulk whole;\n\tBulk *maybe;\n\tBulk list<4>;\n\
             \tBulk pair[2];\n\tTx txs<4>;\n};\n"
        );
        assert_eq!(
            SharedAliases::def().to_string(),
            "struct SharedAliases {\n\tunsigned hyper amount;\n\
             \tint pair[2];\n};\n"
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn arc_fields_serialize_as_what_they_share() {
        let shares = shares();
        let json = serde_json::to_value(&shares).unwrap();
        assert_eq!(json["whole"], serde_json::to_value(bulk(1)).unwrap());
        assert_eq!(serde_json::from_value::<Shares>(json).unwrap(), shares);
    }

    // Without the xdrs derives, a default arm is a plain variant.
    #[test]
    fn default_arms_without_the_xdrs_derives() {
        let raw = plain::Reading::LOW { raw: 3 };
        assert_eq!(raw.l(), plain::Level::LOW);
        let other = plain::Count::Default { n: 7, other: 8 };
        assert_eq!(other.n(), 7);
        let sample = plain::Sample {
            reading: plain::Reading::Default { l: plain::Level(5) },
            count: plain::Count::_1 { one: 1 },
        };
        assert_eq!(sample.reading.l(), plain::Level(5));
        assert_eq!(sample.count.n(), 1);
    }
}

#[cfg(test)]
mod untrusted {
    use super::*;
    use core::pin::pin;
    use core::task::{Context, Poll, Waker};
    use thruput_rpc_api::{CallBuf, ProgVers, RpcHandler, RpcResponse, RpcSender};

    struct Loopback(signed_signed_v1_Dispatcher<SignedServer>);

    #[async_trait::async_trait]
    impl RpcSender for Loopback {
        fn call_buf(&self) -> CallBuf {
            CallBuf::new()
        }

        async fn send_call(
            &self,
            progvers: ProgVers,
            proc: u32,
            call: CallBuf,
        ) -> Result<RpcResponse, RpcError> {
            assert_eq!(progvers, self.0.prog_vers());
            Ok(RpcResponse::from_payload(
                self.0.dispatch(proc, call.payload()).await?,
            ))
        }
    }

    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = pin!(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(out) = f.as_mut().poll(&mut cx) {
                return out;
            }
        }
    }

    fn client() -> signed_signed_v1_Client {
        let server = SignedServer {
            keys: vec![(7, *b"key7")],
        };
        signed_signed_v1_Client::new(Arc::new(Loopback(signed_signed_v1_Dispatcher::new(
            Box::new(server),
        ))))
    }

    fn request(signer: u32, signature: [u8; 4]) -> SignedRequest {
        let tx = Tx {
            seq: 7,
            memo: Default::default(),
            note: Default::default(),
            hash: Hash::new([9; 32]),
            digest: [1; 32],
            sig: [2; SIG_SIZE as usize],
        };
        SignedRequest {
            signer,
            signature,
            tx,
        }
    }

    #[test]
    fn signed_requests_are_checked_on_both_sides() {
        let client = client();
        block_on(async {
            let good = request(7, *b"key7");
            let ruling = client.submit_signed(&good, 1).await.unwrap();
            assert_eq!(
                ruling.validate(&good.tx),
                Ok(Ruling::TRUE { hash: good.tx.hash })
            );

            // The client can forward an unchecked request as it is.
            let relayed = xdrs::Untrusted::new(request(7, *b"nope"));
            let ruling = client.submit_signed(&relayed, 1).await.unwrap();
            assert_eq!(ruling.validate(&good.tx), Ok(Ruling::FALSE));

            // A ruling about another transaction fails the client's check.
            let mut other = good.tx.clone();
            other.hash = Hash::new([8; 32]);
            let ruling = client.submit_signed(&good, 1).await.unwrap();
            assert_eq!(
                ruling.validate(&other),
                Err("ruling for another transaction")
            );
        });
    }

    #[test]
    fn signed_values_inside_other_types_are_checked_one_by_one() {
        let client = client();
        block_on(async {
            let good = || xdrs::Untrusted::new(request(7, *b"key7"));
            let bad = || xdrs::Untrusted::new(request(7, *b"nope"));
            let batch = SignedBatch {
                round: 1,
                requests: vec![good(), bad(), good()].try_into().unwrap(),
                foreign: xdrs::Untrusted::new(ForeignSigned {
                    signer: 7,
                    signature: *b"key7",
                }),
                extra: Some(bad()),
            };
            let others: SignedRequests = vec![good()].try_into().unwrap();
            let relayed = Relayed::_0 { request: good() };
            // 2 of the batch's requests, the foreign one, 1 other, 1 relayed.
            assert_eq!(
                client.count_valid(&batch, &others, &relayed).await.unwrap(),
                5
            );
            // The wrapped fields encode as the bare values would.
            assert_eq!(
                xdrs::txs::encode(&batch.requests).unwrap(),
                xdrs::txs::encode(
                    &xdr_common::VecM::<SignedRequest, 4>::try_from(vec![
                        request(7, *b"key7"),
                        request(7, *b"nope"),
                        request(7, *b"key7"),
                    ])
                    .unwrap()
                )
                .unwrap()
            );
        });
    }

    #[test]
    fn a_shared_unchecked_value_encodes_as_the_bare_one() {
        let shared = SharedRequest {
            request: Arc::new(xdrs::Untrusted::new(request(7, *b"key7"))),
        };
        let bytes = xdrs::txs::encode(&shared).unwrap();
        assert_eq!(bytes, xdrs::txs::encode(&request(7, *b"key7")).unwrap());
        let back = xdrs::txs::decode::<SharedRequest>(&bytes).unwrap();
        assert_eq!(back.clone(), shared);
        let keys = SignedServer {
            keys: vec![(7, *b"key7")],
        };
        // The one holder left takes the value out to check it.
        drop(shared);
        let unchecked = Arc::into_inner(back.request).unwrap();
        assert_eq!(unchecked.validate(&keys), Ok(request(7, *b"key7")));
    }

    #[test]
    fn a_marked_alias_goes_both_ways() {
        let client = client();
        block_on(async {
            let keys = SignedServer {
                keys: vec![(7, *b"key7")],
            };
            // Sent as the bare type, and as an unchecked one.
            let back = client.echo_signed(&request(7, *b"key7")).await.unwrap();
            assert_eq!(back.validate(&keys), Ok(request(7, *b"key7")));
            let relayed = xdrs::Untrusted::new(request(7, *b"nope"));
            let back = client.echo_signed(&relayed).await.unwrap();
            assert_eq!(back.validate(&keys), Err("bad signature"));
        });
    }

    #[test]
    fn untrusted_types_from_other_files_are_wrapped_too() {
        let client = client();
        block_on(async {
            let good = ForeignSigned {
                signer: 7,
                signature: *b"key7",
            };
            assert!(client.check_foreign(&good).await.unwrap());
            let bad = ForeignSigned {
                signer: 7,
                signature: *b"nope",
            };
            assert!(!client.check_foreign(&bad).await.unwrap());
        });
    }
}
