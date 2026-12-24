//! `#[xdr(signed)]`: a handler's argument is the call's own bytes, and the
//! check gets the signed field's part of them.

use std::borrow::Cow;
use xdrs::{
    Argument, BytesM, ReadXDR, Received, Rejected, Untrusted, ValidateSigned, VecM, WriteXDR,
    read_argument, txs,
};

#[derive(Clone, Debug, PartialEq, ReadXDR, WriteXDR)]
struct Body {
    round: u64,
    parts: VecM<BytesM<64>, 8>,
}

#[derive(Clone, Debug, PartialEq, ReadXDR, WriteXDR)]
#[xdr(untrusted)]
struct Envelope {
    signature: u64,
    #[xdr(signed)]
    body: Body,
    hops: Option<u32>,
}

/// A stand-in for a signature: any change to `bytes` changes it.
fn sign(key: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(key, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

impl ValidateSigned for Envelope {
    type Context<'a> = u64;
    type Error = &'static str;
    fn validate_signed(&self, signed: &[u8], key: &u64) -> Result<(), &'static str> {
        (sign(*key, signed) == self.signature)
            .then_some(())
            .ok_or("bad signature")
    }
}

const KEY: u64 = 0xcbf2_9ce4_8422_2325;

fn envelope() -> Envelope {
    let parts: Vec<BytesM<64>> = vec![
        vec![1, 2, 3].try_into().unwrap(),
        vec![4; 9].try_into().unwrap(),
    ];
    let body = Body {
        round: 9,
        parts: parts.try_into().unwrap(),
    };
    Envelope {
        // Over the field's own encoding, as a sender signs it.
        signature: sign(KEY, &txs::encode(&body).unwrap()),
        body,
        hops: Some(2),
    }
}

#[test]
fn the_check_gets_the_signed_fields_encoding() {
    let bytes = txs::encode(&envelope()).unwrap();
    let received = Received::<Envelope>::new(bytes);
    assert_eq!(received.validate(&KEY).unwrap(), envelope());
}

#[test]
fn a_change_to_any_signed_bit_is_rejected() {
    let bytes = txs::encode(&envelope()).unwrap();
    let body = 8..8 + txs::encode(&envelope().body).unwrap().len();
    for bit in body.start * 8..body.end * 8 {
        let mut changed = bytes.clone();
        changed[bit / 8] ^= 1 << (bit % 8);
        assert!(Received::<Envelope>::new(changed).validate(&KEY).is_err());
    }
    let wrong_key = Received::<Envelope>::new(bytes).validate(&1);
    assert!(matches!(wrong_key, Err(Rejected::Refused("bad signature"))));
}

#[test]
fn bytes_that_are_not_one_value_are_malformed() {
    let bytes = txs::encode(&envelope()).unwrap();
    for len in 0..bytes.len() {
        let cut = Received::<Envelope>::new(bytes[..len].to_vec());
        assert!(matches!(cut.validate(&KEY), Err(Rejected::Malformed(_))));
    }
    let mut long = bytes;
    long.extend([0; 4]);
    assert!(matches!(
        Received::<Envelope>::new(long).validate(&KEY),
        Err(Rejected::Malformed(_))
    ));
}

/// Its "check" is that the signed bytes are at a given address.
#[derive(Debug, ReadXDR)]
#[xdr(untrusted)]
struct Located {
    #[xdr(signed)]
    body: Body,
}

impl ValidateSigned for Located {
    type Context<'a> = *const u8;
    type Error = ();
    fn validate_signed(&self, signed: &[u8], at: &*const u8) -> Result<(), ()> {
        (signed.as_ptr() == *at).then_some(()).ok_or(())
    }
}

#[test]
fn an_owned_call_is_taken_without_a_copy() {
    let mut call: Cow<'_, [u8]> = Cow::Owned(txs::encode(&envelope().body).unwrap());
    let (at, len) = (call.as_ptr(), call.len());
    let received: Received<Located> = read_argument(&mut call).unwrap();
    assert!(call.is_empty());
    assert_eq!(format!("{received:?}"), format!("Received({len} bytes)"));
    assert_eq!(received.validate(&at).unwrap().body, envelope().body);
}

#[test]
fn a_borrowed_call_is_left_as_it_was() {
    let bytes = txs::encode(&envelope()).unwrap();
    let mut call = Cow::Borrowed(&bytes[..]);
    let received: Received<Envelope> = read_argument(&mut call).unwrap();
    assert_eq!(received.validate(&KEY).unwrap(), envelope());
}

#[test]
fn other_arguments_are_decoded_and_leave_the_call() {
    let bytes = txs::encode(&envelope().body).unwrap();
    let mut call = Cow::Owned(bytes.clone());
    let body: Argument<Body> = read_argument(&mut call).unwrap();
    assert_eq!(body, envelope().body);
    assert_eq!(call, bytes);
}

#[test]
fn argument_names_what_a_handler_takes() {
    fn same<A: 'static, B: 'static>() -> bool {
        core::any::TypeId::of::<A>() == core::any::TypeId::of::<B>()
    }
    assert!(same::<Argument<Envelope>, Received<Envelope>>());
    assert!(same::<xdrs::Decoded<Envelope>, Untrusted<Envelope>>());
    assert!(same::<Argument<Body>, Body>());
}
