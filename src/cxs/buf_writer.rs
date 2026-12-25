//! CXS buffer writer implementation.
//!
//! This module provides [`BufWriter`], which implements [`Writer`](crate::Writer)
//! for writing CXS-encoded XDR data to a growable buffer.

use super::put::Put;
use crate::serialize::writer::{WriteError, WriteResult};

use alloc::{vec, vec::Vec};

/// Write CXS-encoded XDR data into a growable buffer.
///
/// This writer implements the [`Writer`](crate::Writer) trait for the CXS (Compact XDR
/// Serialization) format. It writes data to an internal `Vec<u8>` buffer that
/// grows as needed.
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[derive(Debug)]
pub struct BufWriter(Vec<u8>);

impl BufWriter {
    /// Creates a new `BufWriter` with an empty buffer.
    #[inline]
    pub fn new() -> Self {
        Self(vec![])
    }

    /// Clear the buffer, to later reuse the memory
    /// for another encoding
    #[inline]
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Reserve space for the given number of bytes
    #[inline]
    pub fn reserve(&mut self, len: usize) {
        self.0.reserve(len);
    }

    /// Returns the length of the buffer in bytes.
    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `true` if the buffer contains no bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Creates a new `BufWriter` with the specified capacity.
    #[inline]
    pub fn with_capacity(cap: usize) -> Self {
        Self(Vec::with_capacity(cap))
    }
}

impl Default for BufWriter {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl From<Vec<u8>> for BufWriter {
    #[inline]
    fn from(vec: Vec<u8>) -> Self {
        Self(vec)
    }
}

impl AsRef<[u8]> for BufWriter {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.0.as_ref()
    }
}

impl AsMut<Vec<u8>> for BufWriter {
    #[inline]
    fn as_mut(&mut self) -> &mut Vec<u8> {
        &mut self.0
    }
}

impl From<BufWriter> for Vec<u8> {
    #[inline]
    fn from(w: BufWriter) -> Self {
        w.0
    }
}

// Implement the basic byte operations in order
// to get a Writer implementation for free
impl BufWriter {
    /// Appends `bytes`, as `Vec::extend_from_slice` does, but sets the new
    /// length without an overflow check in a build with `overflow-checks`
    /// on.
    #[inline]
    fn append(&mut self, bytes: &[u8]) {
        let len = self.0.len();
        self.0.reserve(bytes.len());
        debug_assert!(
            self.0
                .capacity()
                .checked_sub(len)
                .is_some_and(|spare| bytes.len() <= spare)
        );
        // SAFETY: `reserve` made room for `bytes.len()` more bytes after
        // `len`, so the copy stays in the allocation, and the new length is
        // at most the capacity, which is at most `isize::MAX`.
        unsafe {
            self.0
                .as_mut_ptr()
                .add(len)
                .copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            self.0.set_len(len.unchecked_add(bytes.len()));
        }
    }
}

impl Put for BufWriter {
    #[inline]
    fn put_byte(&mut self, b: u8) -> WriteResult<()> {
        self.append(&[b]);
        Ok(())
    }

    #[inline]
    fn put_bytes(&mut self, bytes: &[u8]) -> WriteResult<()> {
        if bytes.len() > u32::MAX as usize {
            return Err(WriteError::InvalidArrayLength);
        }

        self.append(bytes);

        Ok(())
    }
}
