//! TXS writer that writes into a pre-allocated buffer without runtime checks.
//!
//! This module provides [`UncheckedBufWriter`], which implements
//! [`WriterUnchecked`](crate::serialize::writer_unchecked::WriterUnchecked)
//! for writing TXS-encoded XDR data into a pre-allocated buffer of
//! `MaybeUninit<u8>` that the caller guarantees is large enough.

use super::put::{PutUnchecked, opaque_size, padding};
use core::mem::MaybeUninit;

type Mu8 = MaybeUninit<u8>;

/// A writer for TXS-encoded XDR data into a pre-allocated buffer, without
/// runtime bounds checks.
///
/// This writer implements the
/// [`WriterUnchecked`](crate::serialize::writer_unchecked::WriterUnchecked)
/// trait for the TXS format. Unlike
/// [`IntoBufWriter`](crate::txs::into_buf_writer::IntoBufWriter), it never
/// checks that space remains in the buffer: every write method is `unsafe`,
/// and the caller must guarantee up front that the buffer is large enough
/// for everything written (see
/// [`encode_into_unchecked`](crate::txs::encode_into_unchecked)).
///
/// Buffer overflow is caught by `debug_assert!` in debug builds; in release
/// builds it is undefined behavior.
#[derive(Debug)]
pub struct UncheckedBufWriter<'a> {
    buf: &'a mut [Mu8],
    written: usize,
}

impl<'a> UncheckedBufWriter<'a> {
    /// Creates a new `UncheckedBufWriter` that writes into the given buffer.
    ///
    /// Construction is safe; the unsafety attaches to the write methods,
    /// which require the buffer to have enough space remaining.
    pub fn new(buf: &'a mut [Mu8]) -> Self {
        Self { buf, written: 0 }
    }

    /// Returns the number of bytes written so far.
    pub fn written(&self) -> usize {
        self.written
    }

    /// # Safety
    /// `self.written + len` must not exceed `self.buf.len()`.
    #[inline]
    unsafe fn reserve<'s>(&'s mut self, len: usize) -> &'s mut [Mu8]
    where
        'a: 's,
    {
        debug_assert!(
            self.written
                .checked_add(len)
                .is_some_and(|end| end <= self.buf.len()),
            "UncheckedBufWriter: buffer overflow"
        );
        // SAFETY: the caller guarantees that the sum is in bounds.
        let extent = unsafe { self.written.unchecked_add(len) };

        let start = self.written;
        self.written = extent;

        // SAFETY: the caller contract `written + len <= buf.len()` bounds
        // the mathematical sum by `buf.len() <= isize::MAX`, so
        // `self.written + len` cannot overflow usize when the contract is
        // upheld. `start <= extent` follows because `start` is the old
        // `self.written` and `len` is non-negative (usize). Both `start`
        // and `extent` are therefore in `0..=self.buf.len()`, making the
        // range valid for `get_unchecked_mut`.
        unsafe { self.buf.get_unchecked_mut(start..extent) }
    }
}

impl PutUnchecked for UncheckedBufWriter<'_> {
    #[inline]
    unsafe fn put_bytes(&mut self, bytes: &[u8]) {
        // SAFETY: the caller guarantees space for bytes.len() more bytes;
        // reserve returns a slice of exactly that length (so the copy below
        // cannot panic either).
        let buf = unsafe { self.reserve(bytes.len()) };
        buf.write_copy_of_slice(bytes);
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the caller guarantees that the length fits"
    )]
    #[inline]
    unsafe fn put_opaque_variable(&mut self, bytes: &[u8]) {
        debug_assert!(bytes.len() <= u32::MAX as usize);

        let len = bytes.len();
        let pad = padding(len);
        let size = opaque_size::<4>(bytes);

        // SAFETY: the caller guarantees space for `size` more bytes. The
        // three sub-slices partition the reserved slice (of length
        // `size`) exactly, so every range is in bounds and each copy has
        // matching lengths.
        unsafe {
            let buf = self.reserve(size);
            buf.get_unchecked_mut(0..4)
                .write_copy_of_slice(&(len as u32).to_be_bytes());
            // `size` is `4 + len` plus the padding, so this cannot wrap.
            debug_assert!(size.checked_sub(4).is_some_and(|n| len <= n));
            let end = 4usize.unchecked_add(len);
            buf.get_unchecked_mut(4..end).write_copy_of_slice(bytes);
            buf.get_unchecked_mut(end..size).write_copy_of_slice(pad);
        }
    }

    #[inline]
    unsafe fn put_opaque_fixed(&mut self, bytes: &[u8]) {
        debug_assert!(bytes.len() <= u32::MAX as usize);

        let len = bytes.len();
        let pad = padding(len);
        let size = opaque_size::<0>(bytes);

        // SAFETY: the caller guarantees space for `size` more bytes; the two
        // sub-slices partition the reserved slice exactly.
        unsafe {
            let buf = self.reserve(size);
            buf.get_unchecked_mut(0..len).write_copy_of_slice(bytes);
            buf.get_unchecked_mut(len..size).write_copy_of_slice(pad);
        }
    }
}
