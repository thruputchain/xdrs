//! `#[xdr(untrusted)]`: only `Untrusted<T>` decodes, and the `T` comes out
//! only through `Validate`.

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(feature = "repr")]
#[allow(unused_imports)]
use xdrs::xdr_repr::*;
use xdrs::{BytesM, Claims, ReadXDR, Refused, Untrusted, Validate, WriteXDR, txs};

#[derive(Clone, Debug, PartialEq, ReadXDR, WriteXDR)]
#[cfg_attr(feature = "repr", derive(xdrs::XDR))]
#[xdr(untrusted)]
struct Envelope {
    signer: u32,
    signature: [u8; 4],
    body: BytesM<64>,
}

#[derive(Clone, Debug, PartialEq, ReadXDR, WriteXDR)]
#[cfg_attr(feature = "repr", derive(xdrs::XDR))]
#[xdr(untrusted, discriminant = "bool")]
#[repr(i32)]
enum Reply {
    TRUE { body: BytesM<64> } = true as i32,
    FALSE = false as i32,
}

struct Keys(Vec<(u32, [u8; 4])>);

impl Validate for Envelope {
    type Context<'a> = Keys;
    type Error = &'static str;
    fn validate(&self, keys: &Keys) -> Result<(), &'static str> {
        match keys.0.iter().find(|(id, _)| *id == self.signer) {
            Some((_, key)) if *key == self.signature => Ok(()),
            Some(_) => Err("bad signature"),
            None => Err("unknown signer"),
        }
    }
}

impl Validate for Reply {
    type Context<'a> = ();
    type Error = &'static str;
    fn validate(&self, _: &()) -> Result<(), &'static str> {
        match self {
            Reply::TRUE { body } if body.is_empty() => Err("empty body"),
            _ => Ok(()),
        }
    }
}

/// What an envelope shows before its check: the signer it names.
impl Claims for Envelope {
    type Claims<'a> = u32;
    fn claims(&self) -> u32 {
        self.signer
    }
}

fn envelope(signer: u32, signature: [u8; 4]) -> Envelope {
    Envelope {
        signer,
        signature,
        body: vec![1, 2, 3].try_into().unwrap(),
    }
}

#[test]
fn untrusted_encodes_like_the_value() {
    let e = envelope(7, *b"key7");
    assert_eq!(
        txs::encode(&e).unwrap(),
        txs::encode(&Untrusted::new(e)).unwrap()
    );
}

#[test]
fn struct_decodes_only_through_validate() {
    let keys = Keys(vec![(7, *b"key7")]);
    let good = txs::encode(&envelope(7, *b"key7")).unwrap();
    let u: Untrusted<Envelope> = txs::decode(&good).unwrap();
    assert_eq!(u.validate(&keys), Ok(envelope(7, *b"key7")));

    let bad = txs::encode(&envelope(7, *b"nope")).unwrap();
    let u: Untrusted<Envelope> = txs::decode(&bad).unwrap();
    assert_eq!(u.validate(&keys).map_err(|r| r.error), Err("bad signature"));
}

#[test]
fn struct_decodes_in_place_inside_a_box() {
    // `Box<T>` decodes `T` in place, which runs the derived in-place reader
    // under the other trait.
    let bytes = txs::encode(&envelope(7, *b"key7")).unwrap();
    let u: Box<Untrusted<Envelope>> = txs::decode(&bytes).unwrap();
    assert_eq!(
        u.validate(&Keys(vec![(7, *b"key7")])),
        Ok(envelope(7, *b"key7"))
    );
}

#[test]
fn union_decodes_only_through_validate() {
    let empty = Reply::TRUE {
        body: BytesM::default(),
    };
    let u: Untrusted<Reply> = txs::decode(&txs::encode(&empty).unwrap()).unwrap();
    assert_eq!(u.validate(&()).map_err(|r| r.error), Err("empty body"));

    let u: Untrusted<Reply> = txs::decode(&txs::encode(&Reply::FALSE).unwrap()).unwrap();
    assert_eq!(u.validate(&()), Ok(Reply::FALSE));
}

/// A receiver's state, which a check consults through a trait object that
/// borrows it.
trait Signers {
    fn key(&self, signer: u32) -> Option<[u8; 4]>;
}

/// The keys a receiver holds, borrowed.
struct Keyring<'k>(&'k [(u32, [u8; 4])]);

impl Signers for Keyring<'_> {
    fn key(&self, signer: u32) -> Option<[u8; 4]> {
        self.0
            .iter()
            .find(|(id, _)| *id == signer)
            .map(|(_, key)| *key)
    }
}

/// Checked against a borrowed receiver, and claiming a borrowed field.
#[derive(Clone, Debug, PartialEq, ReadXDR, WriteXDR)]
#[xdr(untrusted)]
struct Note {
    signer: u32,
    signature: [u8; 4],
    body: BytesM<64>,
}

impl Validate for Note {
    type Context<'a> = dyn Signers + 'a;
    type Error = &'static str;
    fn validate(&self, signers: &(dyn Signers + '_)) -> Result<(), &'static str> {
        (signers.key(self.signer) == Some(self.signature))
            .then_some(())
            .ok_or("bad signature")
    }
}

impl Claims for Note {
    type Claims<'a> = &'a [u8];
    fn claims(&self) -> &[u8] {
        self.body.as_ref()
    }
}

#[test]
fn a_check_can_borrow_its_context_and_a_claim_its_value() {
    let note = Note {
        signer: 7,
        signature: *b"key7",
        body: vec![1, 2, 3].try_into().unwrap(),
    };
    let u: Untrusted<Note> = txs::decode(&txs::encode(&note).unwrap()).unwrap();
    let claimed: &[u8] = u.claims();
    assert_eq!(claimed, [1, 2, 3]);

    let signers = vec![(7, *b"key7")];
    assert_eq!(u.validate(&Keyring(&signers)), Ok(note));
}

/// A refused value comes back unchecked, and passes once the receiver knows
/// its signer.
#[test]
fn a_refused_value_comes_back_to_be_checked_again() {
    let bytes = txs::encode(&envelope(7, *b"key7")).unwrap();
    let u: Untrusted<Envelope> = txs::decode(&bytes).unwrap();

    let Refused { value, error } = u.validate(&Keys(Vec::new())).unwrap_err();
    assert_eq!(error, "unknown signer");
    assert_eq!(value, Untrusted::new(envelope(7, *b"key7")));
    assert_eq!(
        value.validate(&Keys(vec![(7, *b"key7")])),
        Ok(envelope(7, *b"key7"))
    );
}

/// The claims are readable unchecked, a forged signature's included.
#[test]
fn claims_are_readable_before_the_check() {
    let bytes = txs::encode(&envelope(7, *b"nope")).unwrap();
    let u: Untrusted<Envelope> = txs::decode(&bytes).unwrap();
    assert_eq!(u.claims(), 7);
    assert!(u.validate(&Keys(vec![(7, *b"key7")])).is_err());
}

#[test]
fn bad_bytes_are_still_rejected_at_decode() {
    assert!(txs::decode::<Untrusted<Reply>>(&[0, 0, 0, 2]).is_err());
}

#[test]
fn decoded_names_the_wrapped_type_for_untrusted_types_only() {
    fn same<A: 'static, B: 'static>() -> bool {
        core::any::TypeId::of::<A>() == core::any::TypeId::of::<B>()
    }
    assert!(same::<xdrs::Decoded<Envelope>, Untrusted<Envelope>>());
    assert!(same::<xdrs::Decoded<Reply>, Untrusted<Reply>>());
    assert!(same::<xdrs::Decoded<u32>, u32>());
    assert!(same::<xdrs::Decoded<BytesM<64>>, BytesM<64>>());

    // A decoder can be written against `Decoded<T>` for any `T`.
    fn decode<T: xdrs::FromWire>(bytes: &[u8]) -> xdrs::Decoded<T>
    where
        xdrs::Decoded<T>: for<'r> ReadXDR<'r>,
    {
        txs::decode(bytes).unwrap()
    }
    let bytes = txs::encode(&envelope(7, *b"key7")).unwrap();
    let u: Untrusted<Envelope> = decode::<Envelope>(&bytes);
    assert_eq!(
        u.validate(&Keys(vec![(7, *b"key7")])),
        Ok(envelope(7, *b"key7"))
    );
    assert_eq!(decode::<u32>(&[0, 0, 0, 5]), 5);
}

/// Records whether it was decoded in place, as a large untrusted type wants
/// to be inside a box.
struct InPlaceProbe(u32);

static DECODED_IN_PLACE: AtomicBool = AtomicBool::new(false);

impl<'r> xdrs::untrusted::ReadUntrustedXDR<'r> for InPlaceProbe {
    fn read_xdr<R: xdrs::Reader<'r>>(
        r: &mut R,
        _: xdrs::untrusted::Permit<Self>,
    ) -> xdrs::ReadResult<Self> {
        xdrs::read_xdr(r).map(InPlaceProbe)
    }

    fn read_xdr_in_place<'s, R: xdrs::Reader<'r>>(
        r: &mut R,
        slot: xdrs::Slot<'s, Self>,
        permit: xdrs::untrusted::Permit<Self>,
    ) -> xdrs::ReadResult<xdrs::Init<'s, Self>> {
        DECODED_IN_PLACE.store(true, Ordering::Relaxed);
        Ok(slot.write(Self::read_xdr(r, permit)?))
    }
}

#[test]
fn boxed_untrusted_values_decode_in_place() {
    let boxed: Box<Untrusted<InPlaceProbe>> = txs::decode(&[0, 0, 0, 7]).unwrap();
    assert!(DECODED_IN_PLACE.load(Ordering::Relaxed));
    assert_eq!(boxed.into_unvalidated().0, 7);
}

#[test]
fn validate_boxed_keeps_the_allocation() {
    let keys = Keys(vec![(7, *b"key7")]);
    let bytes = txs::encode(&envelope(7, *b"key7")).unwrap();
    let boxed: Box<Untrusted<Envelope>> = txs::decode(&bytes).unwrap();
    let before = &*boxed as *const Untrusted<Envelope> as usize;
    let checked: Box<Envelope> = boxed.validate_boxed(&keys).unwrap();
    assert_eq!(&*checked as *const Envelope as usize, before);
    assert_eq!(*checked, envelope(7, *b"key7"));

    let bad = txs::encode(&envelope(7, *b"nope")).unwrap();
    let boxed: Box<Untrusted<Envelope>> = txs::decode(&bad).unwrap();
    assert_eq!(boxed.validate_boxed(&keys), Err("bad signature"));
}

/// A type that holds a signed value, which waits on its check while the rest
/// of the type does not.
#[derive(Clone, Debug, PartialEq, ReadXDR, WriteXDR)]
struct Carrier {
    round: u64,
    envelope: Untrusted<Envelope>,
}

#[test]
fn a_held_value_is_checked_in_place() {
    let keys = Keys(vec![(7, *b"key7")]);
    let carrier = Carrier {
        round: 3,
        envelope: Untrusted::new(envelope(7, *b"key7")),
    };
    let carrier: Carrier = txs::decode(&txs::encode(&carrier).unwrap()).unwrap();
    assert_eq!(carrier.round, 3);

    let checked: &Envelope = carrier.envelope.validate_ref(&keys).unwrap();
    assert_eq!(
        checked as *const Envelope as usize,
        &carrier.envelope as *const Untrusted<Envelope> as usize
    );
    assert_eq!(*checked, envelope(7, *b"key7"));

    let forged = Carrier {
        round: 3,
        envelope: Untrusted::new(envelope(7, *b"nope")),
    };
    assert_eq!(forged.envelope.validate_ref(&keys), Err("bad signature"));
}

#[test]
fn untrusted_types_stand_in_for_their_wrappers_on_the_encode_side() {
    // What a typedef or field marked untrusted takes when sent or returned.
    fn stands_in<X: ?Sized, T: xdrs::EncodesAs<X> + ?Sized>(_: &T) {}
    let e = envelope(7, *b"key7");
    stands_in::<Untrusted<Envelope>, _>(&e);
    stands_in::<Untrusted<Envelope>, _>(&Untrusted::new(e.clone()));
    stands_in::<xdrs::VecM<Untrusted<Envelope>, 4>, _>(&[Untrusted::new(e.clone())][..]);
    stands_in::<xdrs::VecM<Untrusted<Envelope>, 4>, _>(&[e.clone()][..]);
    // And the bytes agree.
    assert_eq!(
        txs::encode(&e).unwrap(),
        txs::encode(&Untrusted::new(e)).unwrap()
    );
}
