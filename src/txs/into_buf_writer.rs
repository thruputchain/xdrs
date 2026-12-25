//! TXS writer that writes into a pre-allocated buffer.
//!
//! This module provides [`IntoBufWriter`], which implements [`Writer`](crate::Writer) for
//! writing TXS-encoded XDR data into a pre-allocated buffer of
//! `MaybeUninit<u8>`.

use super::put::{Put, opaque_size, padding};
use crate::serialize::writer::{WriteError, WriteResult};
use core::mem::MaybeUninit;

type Mu8 = MaybeUninit<u8>;

/// A writer for TXS-encoded XDR data into a pre-allocated buffer.
///
/// This writer implements the [`Writer`](crate::Writer) trait for the TXS (Traditional XDR
/// Serialization) format. It writes data into a provided buffer of
/// `MaybeUninit<u8>`, which is useful for `no_std` environments where
/// allocation is not available.
///
/// The buffer must be large enough to hold all the data being written, or
/// [`WriteError::SpaceExhausted`] will be returned.
///
#[derive(Debug)]
pub struct IntoBufWriter<'a> {
    buf: &'a mut [Mu8],
    written: usize,
}

impl<'a> IntoBufWriter<'a> {
    /// Creates a new `IntoBufWriter` that writes into the given buffer.
    pub fn new(buf: &'a mut [Mu8]) -> Self {
        Self { buf, written: 0 }
    }

    /// Returns the number of bytes written so far.
    pub fn written(&self) -> usize {
        self.written
    }

    #[inline]
    fn reserve<'s>(&'s mut self, len: usize) -> WriteResult<&'s mut [Mu8]>
    where
        'a: 's,
    {
        debug_assert!(self.written <= self.buf.len(), "the cursor passed the end");
        // SAFETY: `written` never passes the end of `buf`.
        let left = unsafe { self.buf.len().unchecked_sub(self.written) };
        if len > left {
            return Err(WriteError::SpaceExhausted);
        }
        // SAFETY: `len <= left`, so the sum is at most `buf.len()`.
        let extent = unsafe { self.written.unchecked_add(len) };

        let start = self.written;
        self.written = extent;

        // SAFETY: we just verified extent <= self.buf.len(), and
        // start <= extent (since len >= 0 and start = old written).
        let reserved = unsafe { self.buf.get_unchecked_mut(start..extent) };

        Ok(reserved)
    }
}

impl<'a> Put for IntoBufWriter<'a> {
    #[inline]
    fn put_bytes(&mut self, bytes: &[u8]) -> WriteResult<()> {
        let len = bytes.len();
        let buf = self.reserve(len)?;

        // Cannot panic: reserve returns a slice of exactly `len` bytes,
        // and bytes.len() == len.
        buf.write_copy_of_slice(bytes);

        Ok(())
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the caller checks that the length fits"
    )]
    #[inline]
    fn put_opaque_variable(&mut self, bytes: &[u8]) -> WriteResult<()> {
        debug_assert!(bytes.len() <= u32::MAX as usize);

        let len = bytes.len();
        let pad = padding(len);
        let size = opaque_size::<4>(bytes);
        debug_assert!(size.is_multiple_of(4));

        let buf = self.reserve(size)?;

        // Cannot panic: the three parts split `buf`, of length `size`,
        // exactly, so each pair of slices has matching lengths.
        let (prefix, rest) = buf.split_at_mut(4);
        let (data, tail) = rest.split_at_mut(len);
        prefix.write_copy_of_slice(&(len as u32).to_be_bytes());
        data.write_copy_of_slice(bytes);
        tail.write_copy_of_slice(pad);

        Ok(())
    }

    #[inline]
    fn put_opaque_fixed(&mut self, bytes: &[u8]) -> WriteResult<()> {
        debug_assert!(bytes.len() <= u32::MAX as usize);

        let len = bytes.len();
        let pad = padding(len);
        let size = opaque_size::<0>(bytes);
        debug_assert!(size.is_multiple_of(4));

        let buf = self.reserve(size)?;

        // Cannot panic: `data` and `bytes` both have length `len`, and
        // `tail` and `pad` have the rest of `size`.
        let (data, tail) = buf.split_at_mut(len);
        data.write_copy_of_slice(bytes);
        tail.write_copy_of_slice(pad);

        Ok(())
    }
}
