//! Signed values handed over in the buffer they arrived in, to be decoded
//! and checked later.

use super::Permit;
use crate::serialize::reader::{ReadError, ReadResult};
use crate::txs::buf_reader::BufReader;
use core::ops::Range;

#[cfg(feature = "alloc")]
use crate::read_xdr::ReadXDR;
#[cfg(feature = "alloc")]
use alloc::borrow::Cow;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;
#[cfg(feature = "alloc")]
use core::marker::PhantomData;

/// The check of a type with a field marked `#[xdr(signed)]`, given the bytes
/// that field arrived in. `Received::validate` calls it; an `Untrusted` value
/// has no such bytes, so its check is [`Validate`](super::Validate).
///
/// ```compile_fail
/// #[derive(xdrs::ReadXDR)] // without `#[xdr(untrusted)]`
/// struct Envelope {
///     signature: [u8; 64],
///     #[xdr(signed)]
///     body: u64,
/// }
/// ```
pub trait ValidateSigned {
    /// What the check consults.
    type Context<'a>: ?Sized;

    /// Why a value failed the check.
    type Error;

    /// Checks `self` in `ctx`. `signed` is the TXS encoding of the signed
    /// field, as it was received.
    fn validate_signed(&self, signed: &[u8], ctx: &Self::Context<'_>) -> Result<(), Self::Error>;
}

/// The reader `#[derive(ReadXDR)]` adds for a type with a field marked
/// `#[xdr(signed)]`: the value, and where in the input that field is.
#[doc(hidden)]
pub trait ReadSignedXDR<'r>: Sized {
    fn read_signed(r: &mut BufReader<'r>, permit: Permit<Self>)
    -> ReadResult<(Self, Range<usize>)>;
}

/// A signed `T` that a peer sent, still in the buffer it arrived in, which
/// can be queued for another task to check. [`validate`](Self::validate)
/// decodes it; until then nothing of it can be read, malformed or not.
///
/// ```compile_fail,E0616
/// fn peek(call: xdrs::Received<u32>) -> Vec<u8> {
///     call.bytes
/// }
/// ```
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub struct Received<T> {
    bytes: Vec<u8>,
    value: PhantomData<fn() -> T>,
}

#[cfg(feature = "alloc")]
impl<T> Received<T> {
    /// Wraps what may be the TXS encoding of a `T`.
    pub const fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            value: PhantomData,
        }
    }

    /// The value, if the bytes decode and it passes `T`'s check in `ctx`.
    pub fn validate(self, ctx: &T::Context<'_>) -> Result<T, Rejected<T::Error>>
    where
        T: ValidateSigned + for<'r> ReadSignedXDR<'r>,
    {
        let mut r = BufReader::new(&self.bytes);
        let (value, signed) =
            T::read_signed(&mut r, Permit(PhantomData)).map_err(Rejected::Malformed)?;
        if r.remaining() > 0 {
            let remaining = r.remaining() as u64;
            return Err(Rejected::Malformed(ReadError::source_remaining(remaining)));
        }
        #[expect(
            clippy::indexing_slicing,
            reason = "the reader was at both ends of the range"
        )]
        let signed = &self.bytes[signed];
        value
            .validate_signed(signed, ctx)
            .map_err(Rejected::Refused)?;
        Ok(value)
    }
}

/// Shows the size only: the value is unchecked, and may be large.
#[cfg(feature = "alloc")]
impl<T> core::fmt::Debug for Received<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Received({} bytes)", self.bytes.len())
    }
}

/// Why a [`Received`] value was rejected.
#[derive(Clone, Copy, Debug)]
pub enum Rejected<E> {
    /// The bytes do not decode.
    Malformed(ReadError),
    /// The value failed its check.
    Refused(E),
}

impl<E> core::fmt::Display for Rejected<E> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Malformed(_) => "the value does not decode",
            Self::Refused(_) => "the value failed its check",
        })
    }
}

impl<E: core::error::Error + 'static> core::error::Error for Rejected<E> {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Malformed(error) => Some(error),
            Self::Refused(error) => Some(error),
        }
    }
}

/// What a handler takes for a type with a signed field.
#[cfg(feature = "alloc")]
#[doc(hidden)]
pub type SignedArgument<T> = Received<T>;
#[cfg(not(feature = "alloc"))]
#[doc(hidden)]
pub type SignedArgument<T> = super::Untrusted<T>;

/// The sole argument of a call, read from the call's bytes.
#[cfg(feature = "alloc")]
#[doc(hidden)]
pub trait ReadArgument: Sized {
    fn read_argument(call: &mut Cow<'_, [u8]>) -> ReadResult<Self>;
}

#[cfg(feature = "alloc")]
impl<T: for<'r> ReadXDR<'r>> ReadArgument for T {
    #[inline]
    fn read_argument(call: &mut Cow<'_, [u8]>) -> ReadResult<Self> {
        crate::txs::decode(call)
    }
}

/// Takes the bytes, without a copy if the call owns them.
#[cfg(feature = "alloc")]
impl<T> ReadArgument for Received<T> {
    fn read_argument(call: &mut Cow<'_, [u8]>) -> ReadResult<Self> {
        let mut bytes = core::mem::take(call).into_owned();
        // The transport's buffers are recycled, so a small call can sit in a
        // large one.
        if bytes.capacity() / 2 > bytes.len() {
            bytes.shrink_to_fit();
        }
        Ok(Self::new(bytes))
    }
}

/// Reads a call's sole argument, for generated dispatchers. A [`Received`]
/// takes the bytes and leaves `call` empty.
#[cfg(feature = "alloc")]
#[doc(hidden)]
pub fn read_argument<T: ReadArgument>(call: &mut Cow<'_, [u8]>) -> ReadResult<T> {
    T::read_argument(call)
}
