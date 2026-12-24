//! Values decoded from an untrusted source, which must be validated before
//! they can be read.
//!
//! A type derived with `#[derive(ReadXDR)] #[xdr(untrusted)]` gets no
//! `ReadXDR` impl of its own: only [`Untrusted<T>`] decodes, and the `T`
//! comes out only through [`Untrusted::validate`], or
//! [`Untrusted::validate_async`] for a check that awaits. The encoding is
//! unchanged, since `Untrusted<T>` writes exactly the bytes `T` does.
//!
//! The check covers XDR decoding only: serde's `Deserialize`, where a type
//! derives it, still yields a bare `T`, which suits JSON a node reads from
//! its own files and nothing received from a peer.

use crate::encodes_as::EncodesAs;
use crate::read_xdr::{Init, ReadXDR, Slot};
use crate::serialize::reader::{ReadResult, Reader};
use crate::serialize::writer::{WriteResult, Writer};
use crate::serialize::writer_unchecked::WriterUnchecked;
use crate::write_xdr::WriteXDR;
#[cfg(feature = "alloc")]
use alloc::boxed::Box;
use core::marker::PhantomData;

/// A `T` decoded from the wire that nobody has checked yet.
///
/// It encodes exactly like `T`, so it can be hashed, logged or relayed
/// as it is, but its fields cannot be read until [`validate`] passes.
///
/// It can also be a field, element or arm of another type, so that a type
/// holding a signed value still decodes, and only the signed value waits on
/// its check. For that it has the traits that generated types derive: the
/// comparisons, `Hash`, `Default`, and, with the matching features, serde,
/// schemars and the XDR specification traits, each as `T` has them. None of
/// them gives the `T` back.
///
/// The examples that need the derive macros are tested in `DeriveExamples`.
///
/// [`validate`]: Untrusted::validate
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Untrusted<T>(T);

/// The check a `T` must pass before it can be used: everything that makes
/// a received value acceptable, in one place.
///
/// The context is an associated type, not a parameter, so a type has one
/// check: a second impl does not compile. What the check needs from the
/// receiver (its validator set, the request a reply answers) is the
/// [`Context`](Validate::Context), often a trait object the receiver
/// implements. By the orphan rule the impl lives with the type.
///
/// ```compile_fail,E0119
/// struct Envelope { signer: u32 }
/// impl xdrs::Validate for Envelope {
///     type Context<'a> = [u32];
///     type Error = ();
///     fn validate(&self, _: &[u32]) -> Result<(), ()> { Ok(()) }
/// }
/// impl xdrs::Validate for Envelope {
///     type Context<'a> = ();
///     type Error = ();
///     fn validate(&self, _: &()) -> Result<(), ()> { Ok(()) }
/// }
/// ```
pub trait Validate {
    /// What the check consults.
    type Context<'a>: ?Sized;

    /// Why a value failed the check.
    type Error;

    /// Checks `self` in `ctx`.
    fn validate(&self, ctx: &Self::Context<'_>) -> Result<(), Self::Error>;
}

/// The check of a `T` that is too much work for one thread, or that has to
/// wait: [`Validate`] as an async function that owns the value.
///
/// A spawned task cannot borrow the value it works on, so the check takes the
/// value, can share it with its tasks in an `Arc`, and hands it back if it
/// passes. A type has either this check or [`Validate`]'s.
///
/// ```
/// use std::sync::Arc;
/// use xdrs::{Untrusted, ValidateAsync};
///
/// #[derive(Debug, PartialEq)]
/// struct Batch(Vec<u8>);
///
/// impl ValidateAsync for Batch {
///     type Context<'a> = u64;
///     type Error = &'static str;
///     async fn validate_async(self, sum: &u64) -> Result<Self, &'static str> {
///         let batch = Arc::new(self);
///         let shared = Arc::clone(&batch);
///         let task = tokio::spawn(async move {
///             shared.0.iter().copied().map(u64::from).sum::<u64>()
///         });
///         if task.await.map_err(|_| "the task failed")? != *sum {
///             return Err("wrong sum");
///         }
///         Arc::into_inner(batch).ok_or("still shared")
///     }
/// }
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() {
/// let batch = Untrusted::new(Batch(vec![1, 2]));
/// assert_eq!(batch.validate_async(&3).await, Ok(Batch(vec![1, 2])));
/// # }
/// ```
pub trait ValidateAsync: Sized {
    /// What the check consults.
    type Context<'a>: ?Sized;

    /// Why a value failed the check.
    type Error;

    /// Checks `self` in `ctx`, and returns it if it passes.
    // `ctx` has one lifetime for the borrow and the context: with two, an impl
    // that names its context's type would not match this declaration.
    fn validate_async<'a>(
        self,
        ctx: &'a Self::Context<'a>,
    ) -> impl Future<Output = Result<Self, Self::Error>> + Send;
}

/// What a received `T` shows before its check, for a receiver to decide
/// whether to check it at all: the sender it names, say, or its timestamp.
/// The claims are the type's choice, made once, as its check is; they are
/// not checked, and do not give the `T` back.
pub trait Claims {
    /// The claimed fields.
    type Claimed<'a>
    where
        Self: 'a;

    /// The claims of `self`.
    fn claims(&self) -> Self::Claimed<'_>;
}

impl<T> Untrusted<T> {
    /// Wraps a value. Wrapping is always safe; only unwrapping is checked.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// The value, if it passes `T`'s check in `ctx`.
    pub fn validate(self, ctx: &T::Context<'_>) -> Result<T, T::Error>
    where
        T: Validate,
    {
        self.0.validate(ctx)?;
        Ok(self.0)
    }

    /// A borrow of the value, if it passes `T`'s check in `ctx`. The value
    /// stays where it is, as a field of the type that holds it, say, so a
    /// caller can check a field without moving it out.
    pub fn validate_ref(&self, ctx: &T::Context<'_>) -> Result<&T, T::Error>
    where
        T: Validate,
    {
        self.0.validate(ctx)?;
        Ok(&self.0)
    }

    /// The boxed value, if it passes `T`'s check in `ctx`, in the same
    /// allocation, so that a large value decoded into a box stays off the
    /// stack.
    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    pub fn validate_boxed(self: Box<Self>, ctx: &T::Context<'_>) -> Result<Box<T>, T::Error>
    where
        T: Validate,
    {
        self.0.validate(ctx)?;
        // SAFETY: `Untrusted<T>` is `repr(transparent)` over `T`, so the box
        // holds a valid `T` with `T`'s layout, allocated as a `T` would be.
        Ok(unsafe { Box::from_raw(Box::into_raw(self).cast::<T>()) })
    }

    /// The value, if it passes `T`'s async check in `ctx`. If the future is
    /// dropped, tasks that the check spawned may still run and hold the value,
    /// unless the check aborts them.
    pub fn validate_async<'a>(
        self,
        ctx: &'a T::Context<'a>,
    ) -> impl Future<Output = Result<T, T::Error>> + Send
    where
        T: ValidateAsync,
    {
        self.0.validate_async(ctx)
    }

    /// What the value claims, unchecked (see [`Claims`]).
    pub fn claims(&self) -> T::Claimed<'_>
    where
        T: Claims,
    {
        self.0.claims()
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

/// The same CXS bound as the `T`, which it encodes as.
impl<T: crate::cxs::ConstMaxSize> crate::cxs::ConstMaxSize for Untrusted<T> {
    const MAX_SIZE: Option<usize> = T::MAX_SIZE;
}

/// The same TXS bound as the `T`, which it encodes as.
impl<T: crate::txs::ConstMaxSize> crate::txs::ConstMaxSize for Untrusted<T> {
    const MAX_SIZE: Option<usize> = T::MAX_SIZE;
}

/// Serializes as the `T`, as a JSON field of an untrusted type is written.
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<T: serde::Serialize> serde::Serialize for Untrusted<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

/// Deserializes a `T`, and keeps it unchecked.
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Untrusted<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Untrusted)
    }
}

/// The schema of the `T`, whose JSON it is.
#[cfg(feature = "schemars")]
#[cfg_attr(docsrs, doc(cfg(feature = "schemars")))]
impl<T: schemars::JsonSchema> schemars::JsonSchema for Untrusted<T> {
    fn inline_schema() -> bool {
        T::inline_schema()
    }

    fn schema_name() -> alloc::borrow::Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> alloc::borrow::Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }
}

/// The XDR definition of the `T`, which it encodes as.
#[cfg(feature = "repr")]
#[cfg_attr(docsrs, doc(cfg(feature = "repr")))]
impl<T: xdr_repr::HasTypeDef> xdr_repr::HasTypeDef for Untrusted<T> {
    fn type_def() -> xdr_repr::TypeDef {
        T::type_def()
    }

    fn type_ident() -> xdr_repr::Ident {
        T::type_ident()
    }

    fn named_declaration(name: xdr_repr::Ident) -> xdr_repr::Declaration {
        T::named_declaration(name)
    }
}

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
/// `ReadXDR`. Its methods are `ReadXDR`'s, plus a [`Permit<Self>`], which
/// only `Untrusted<Self>`'s `ReadXDR` can make. So nothing else can call
/// them and get a bare `Self`: not other code, and not another type's
/// `ReadUntrustedXDR`, whose permit is for that type.
#[doc(hidden)]
pub trait ReadUntrustedXDR<'r>: Sized {
    fn read_xdr<R: Reader<'r>>(r: &mut R, permit: Permit<Self>) -> ReadResult<Self>;

    #[inline]
    fn read_xdr_in_place<'s, R: Reader<'r>>(
        r: &mut R,
        slot: Slot<'s, Self>,
        permit: Permit<Self>,
    ) -> ReadResult<Init<'s, Self>> {
        Ok(slot.write(Self::read_xdr(r, permit)?))
    }
}

/// Permission to call `T`'s [`ReadUntrustedXDR`], which only
/// `Untrusted<T>`'s `ReadXDR` makes, for the `T` it is decoding.
#[doc(hidden)]
#[derive(Debug)]
pub struct Permit<T>(PhantomData<fn(T) -> T>);

impl<'r, T: ReadUntrustedXDR<'r>> ReadXDR<'r> for Untrusted<T> {
    #[inline]
    fn read_xdr<R: Reader<'r>>(r: &mut R) -> ReadResult<Self> {
        T::read_xdr(r, Permit(PhantomData)).map(Untrusted)
    }

    /// Decodes the `T` in place, as `T` would, so that a large value stays
    /// off the stack when it is decoded into a box.
    #[inline]
    fn read_xdr_in_place<'s, R: Reader<'r>>(
        r: &mut R,
        mut slot: Slot<'s, Self>,
    ) -> ReadResult<Init<'s, Self>> {
        // SAFETY: `Untrusted<T>` is `repr(transparent)` over `T`, so the
        // slot's storage is valid, aligned and exclusively borrowed storage
        // for a `T`, which holds nothing that needs dropping.
        let inner = unsafe { Slot::from_raw(slot.as_mut_ptr().cast::<T>()) };
        T::read_xdr_in_place(r, inner, Permit(PhantomData))?;
        // SAFETY: `T::read_xdr_in_place` returned an `Init`, so the `T`, and
        // with it the `Untrusted<T>`, is initialized.
        Ok(unsafe { slot.assume_init() })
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
/// nor can the hidden reader the derive implements be called directly,
/// since only `Untrusted<Envelope>` can make the permit it takes:
///
/// ```compile_fail,E0423
/// use xdrs::untrusted::{Permit, ReadUntrustedXDR};
/// #[derive(xdrs::ReadXDR, xdrs::WriteXDR)]
/// #[xdr(untrusted)]
/// struct Envelope { signer: u32 }
/// let mut r = xdrs::txs::buf_reader::BufReader::new(&[0, 0, 0, 7]);
/// let _: Envelope = Envelope::read_xdr(&mut r, Permit(core::marker::PhantomData)).unwrap();
/// ```
///
/// and another type's reader cannot pass on the permit it gets, which is
/// for that type:
///
/// ```compile_fail,E0308
/// use xdrs::untrusted::{Permit, ReadUntrustedXDR};
/// use xdrs::{ReadResult, Reader};
/// #[derive(xdrs::ReadXDR, xdrs::WriteXDR)]
/// #[xdr(untrusted)]
/// struct Envelope { signer: u32 }
/// struct Thief(Envelope);
/// impl<'r> ReadUntrustedXDR<'r> for Thief {
///     fn read_xdr<R: Reader<'r>>(r: &mut R, permit: Permit<Self>) -> ReadResult<Self> {
///         Envelope::read_xdr(r, permit).map(Thief)
///     }
/// }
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
/// impl Validate for Envelope {
///     type Context<'a> = [u32];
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
