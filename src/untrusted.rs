//! Values decoded from an untrusted source, which must be validated before
//! they can be read.
//!
//! A type derived with `#[derive(ReadXDR)] #[xdr(untrusted)]` gets no
//! `ReadXDR` impl of its own: only [`Untrusted<T>`] decodes, and the `T`
//! comes out only through [`Untrusted::validate`]. The encoding is
//! unchanged, since `Untrusted<T>` writes exactly the bytes `T` does.

use crate::encodes_as::EncodesAs;
use crate::read_xdr::{Init, ReadXDR, Slot};
use crate::serialize::reader::{ReadResult, Reader};
use crate::serialize::writer::{WriteResult, Writer};
use crate::serialize::writer_unchecked::WriterUnchecked;
use crate::write_xdr::WriteXDR;

/// A `T` decoded from the wire that nobody has checked yet. The examples
/// that need the derive macros are tested in `DeriveExamples`.
///
/// It encodes exactly like `T`, so it can be hashed, logged or relayed
/// as it is, but its fields cannot be read until [`validate`] passes.
///
/// [`validate`]: Untrusted::validate
#[repr(transparent)]
#[derive(Clone, Debug)]
pub struct Untrusted<T>(T);

/// The check a `T` must pass in context `Ctx` (a validator set, a sender's
/// key, the request a reply answers) before it can be used.
pub trait Validate<Ctx: ?Sized> {
    /// Why a value failed the check.
    type Error;

    /// Checks `self` in `ctx`.
    fn validate(&self, ctx: &Ctx) -> Result<(), Self::Error>;
}

impl<T> Untrusted<T> {
    /// Wraps a value. Wrapping is always safe; only unwrapping is checked.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// The value, if it passes `T`'s check in `ctx`.
    pub fn validate<Ctx: ?Sized>(self, ctx: &Ctx) -> Result<T, T::Error>
    where
        T: Validate<Ctx>,
    {
        self.0.validate(ctx)?;
        Ok(self.0)
    }

    /// The value, unchecked. Callers should ban this with
    /// `clippy::disallowed_methods` and allow it case by case.
    pub fn into_unvalidated(self) -> T {
        self.0
    }
}

impl<T: WriteXDR> WriteXDR for Untrusted<T> {
    #[inline]
    fn write_xdr<F, W: Writer<F>>(&self, w: &mut W) -> WriteResult<()> {
        self.0.write_xdr(w)
    }

    #[inline]
    unsafe fn write_xdr_unchecked<F, W: WriterUnchecked<F>>(&self, w: &mut W) {
        // SAFETY: forwarded caller contract.
        unsafe { self.0.write_xdr_unchecked(w) }
    }
}

/// An unchecked value can go wherever a `T` goes on the encode side, so it
/// can be relayed without validating it.
impl<X: ?Sized, T: EncodesAs<X>> EncodesAs<X> for Untrusted<T> {}

/// What decoding a `T` off the wire gives: `T` itself, or `Untrusted<T>` for
/// a type derived with `#[xdr(untrusted)]`.
///
/// Generated RPC code names decoded values as [`Decoded<T>`], so a procedure
/// that takes an untrusted type gets it wrapped wherever the type is
/// defined, without the code generator knowing which types are untrusted.
/// Every type that implements `ReadXDR` for all lifetimes has
/// `Decoded = Self`; the derive gives an untrusted type
/// `Decoded = Untrusted<Self>`.
pub trait FromWire {
    /// The type a decoder yields for `Self`.
    type Decoded;
}

impl<T: for<'r> ReadXDR<'r>> FromWire for T {
    type Decoded = T;
}

/// What decoding a `T` off the wire gives; see [`FromWire`].
pub type Decoded<T> = <T as FromWire>::Decoded;

/// The reader `#[derive(ReadXDR)] #[xdr(untrusted)]` implements in place of
/// `ReadXDR`. Its methods are `ReadXDR`'s.
#[doc(hidden)]
pub trait ReadUntrustedXDR<'r>: Sized {
    fn read_xdr<R: Reader<'r>>(r: &mut R) -> ReadResult<Self>;

    #[inline]
    fn read_xdr_in_place<'s, R: Reader<'r>>(
        r: &mut R,
        slot: Slot<'s, Self>,
    ) -> ReadResult<Init<'s, Self>> {
        Ok(slot.write(Self::read_xdr(r)?))
    }
}

impl<'r, T: ReadUntrustedXDR<'r>> ReadXDR<'r> for Untrusted<T> {
    #[inline]
    fn read_xdr<R: Reader<'r>>(r: &mut R) -> ReadResult<Self> {
        T::read_xdr(r).map(Untrusted)
    }
}

/// Examples that need the derive macros, tested only with them.
///
/// The type itself has no reader:
///
/// ```compile_fail,E0277
/// #[derive(xdrs::ReadXDR, xdrs::WriteXDR)]
/// #[xdr(untrusted)]
/// struct Envelope { signer: u32 }
/// let _: Envelope = xdrs::txs::decode(&[0, 0, 0, 7]).unwrap();
/// ```
///
/// and its fields cannot be read through the wrapper:
///
/// ```compile_fail,E0609
/// #[derive(xdrs::ReadXDR, xdrs::WriteXDR)]
/// #[xdr(untrusted)]
/// struct Envelope { signer: u32 }
/// let u: xdrs::Untrusted<Envelope> = xdrs::txs::decode(&[0, 0, 0, 7]).unwrap();
/// let _ = u.signer;
/// ```
///
/// while the wrapper decodes, and validates:
///
/// ```
/// use xdrs::{Untrusted, Validate};
///
/// #[derive(Debug, PartialEq, xdrs::ReadXDR, xdrs::WriteXDR)]
/// #[xdr(untrusted)]
/// struct Envelope { signer: u32 }
///
/// impl Validate<[u32]> for Envelope {
///     type Error = ();
///     fn validate(&self, known: &[u32]) -> Result<(), ()> {
///         known.contains(&self.signer).then_some(()).ok_or(())
///     }
/// }
///
/// let u: Untrusted<Envelope> = xdrs::txs::decode(&[0, 0, 0, 7]).unwrap();
/// assert_eq!(u.validate(&[7][..]), Ok(Envelope { signer: 7 }));
/// ```
#[cfg(all(doctest, feature = "derive"))]
pub struct DeriveExamples;
