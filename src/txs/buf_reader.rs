//! TXS buffer reader implementation.
//!
//! This module provides [`BufReader`], which implements [`Reader`]
//! for reading TXS-encoded XDR data from a byte slice.

use super::put::padding_len;
use crate::serialize::reader::{ReadError, ReadResult, Reader};

/// A reader for TXS-encoded XDR data from a byte slice.
///
/// This reader implements the [`Reader`] trait for the TXS (Traditional XDR
/// Serialization) format. It reads data from a byte slice and tracks the
/// current position.
#[derive(Debug)]
pub struct BufReader<'r> {
    data: &'r [u8],
    pos: usize,
}

macro_rules! read_int {
    [ $($read:ident($nbytes:expr): $ty:ty),* $(,)? ] => { $(
        #[inline]
        fn $read(&mut self) -> ReadResult<$ty> {
            let input = self.get_input($nbytes)?;
            let mut bytes = [0u8; $nbytes];
            // SAFETY: get_input($nbytes) returns exactly $nbytes bytes.
            unsafe { core::ptr::copy_nonoverlapping(input.as_ptr(), bytes.as_mut_ptr(), $nbytes) };
            let n = <$ty>::from_be_bytes(bytes);
            Ok(n)
        }
    )* };
}

impl<'a> BufReader<'a> {
    /// Creates a new `BufReader` that reads from the given byte slice.
    ///
    /// The reader starts at position 0.
    pub fn new(data: &'a [u8]) -> Self {
        let pos = 0;
        Self { data, pos }
    }

    /// Returns the current read position in the buffer.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Returns the number of bytes remaining to be read.
    #[inline]
    pub fn remaining(&self) -> usize {
        debug_assert!(self.pos <= self.data.len(), "the cursor passed the end");
        // SAFETY: `pos` never passes the end of `data`. Unlike `-`, this
        // carries no overflow check in a build with `overflow-checks` on.
        unsafe { self.data.len().unchecked_sub(self.pos) }
    }

    /// Returns a slice of the remaining unread bytes.
    #[expect(
        clippy::indexing_slicing,
        reason = "`pos` never passes the end of `data`"
    )]
    pub fn remaining_slice(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    #[inline]
    fn get_input(&mut self, requested: usize) -> ReadResult<&'a [u8]> {
        let Some(extent) = self
            .pos
            .checked_add(requested)
            .filter(|&e| e <= self.data.len())
        else {
            return Err(ReadError::source_empty(requested, self.remaining()));
        };

        // SAFETY: we just verified extent <= self.data.len() and
        // self.pos <= extent (since requested >= 0)
        let buf = unsafe { self.data.get_unchecked(self.pos..extent) };

        self.pos = extent;

        Ok(buf)
    }
}

// SAFETY: read_opaque_fixed returns exactly `len` bytes (or an error).
unsafe impl<'r> Reader<'r> for BufReader<'r> {
    #[inline]
    fn read_opaque_fixed(&mut self, len: usize) -> ReadResult<&'r [u8]> {
        let padlen = padding_len(len);
        if padlen == 0 {
            return self.get_input(len);
        }

        // SAFETY: padlen <= 3 and get_input(len + padlen) returns exactly
        // len + padlen initialized bytes. The first `len` bytes are
        // payload, the trailing `padlen` bytes are padding.
        let combined = len.checked_add(padlen).ok_or_else(|| {
            // TODO(geoff): The actual requested amount if this overflow fails
            // is 2^32, i.e. one more than u32::MAX, on 32-bit targets
            // This check overflows for i.e. len = u32::MAX, padding=1 on 32-bit targets,
            // but on such targets we cannot have a buffer of size usize::MAX anyways.
            ReadError::source_empty(usize::MAX, self.remaining())
        })?;
        let buf = self.get_input(combined)?;
        let payload = unsafe { buf.get_unchecked(..len) };

        #[cfg(not(feature = "permissive"))]
        if unsafe { buf.get_unchecked(len..) }.iter().any(|&b| b != 0) {
            return Err(ReadError::invalid_encoding("non-zero padding"));
        }

        Ok(payload)
    }

    #[inline]
    fn read_opaque_variable(&mut self, max: u32) -> ReadResult<&'r [u8]> {
        let len = self.read_u32()?;

        if len > max {
            return Err(ReadError::max_length_exceeded());
        }

        self.read_opaque_fixed(len as usize)
    }

    #[inline]
    fn read_i16(&mut self) -> ReadResult<i16> {
        // i16 is encoded as a 4-byte big-endian i32. The upper two bytes are
        // padding: they must be zero (or 0xFF for sign-extension) by default,
        // but in permissive mode non-zero padding is accepted and the value is
        // truncated to 16 bits.
        let n = self.read_i32()?;
        #[cfg(not(feature = "permissive"))]
        let n = i16::try_from(n).map_err(|_| ReadError::integer_out_of_range())?;
        #[cfg(feature = "permissive")]
        #[expect(clippy::cast_possible_truncation, reason = "permissive mode truncates")]
        let n = n as i16;
        Ok(n)
    }

    #[inline]
    fn read_u16(&mut self) -> ReadResult<u16> {
        // u16 is encoded as a 4-byte big-endian u32. The upper two bytes are
        // padding: they must be zero by default, but in permissive mode
        // non-zero padding is accepted and the value is truncated to 16 bits.
        let n = self.read_u32()?;
        #[cfg(not(feature = "permissive"))]
        let n = u16::try_from(n).map_err(|_| ReadError::integer_out_of_range())?;
        #[cfg(feature = "permissive")]
        #[expect(clippy::cast_possible_truncation, reason = "permissive mode truncates")]
        let n = n as u16;
        Ok(n)
    }

    read_int! [
        read_u64(8): u64,
        read_u32(4): u32,

        read_i64(8): i64,
        read_i32(4): i32,
    ];

    #[inline]
    fn read_f32(&mut self) -> ReadResult<f32> {
        let input = self.get_input(4)?;
        let mut bytes = [0u8; 4];
        // SAFETY: get_input(4) returns exactly 4 bytes.
        unsafe { core::ptr::copy_nonoverlapping(input.as_ptr(), bytes.as_mut_ptr(), 4) };
        Ok(f32::from_be_bytes(bytes))
    }

    #[inline]
    fn read_f64(&mut self) -> ReadResult<f64> {
        let input = self.get_input(8)?;
        let mut bytes = [0u8; 8];
        // SAFETY: get_input(8) returns exactly 8 bytes.
        unsafe { core::ptr::copy_nonoverlapping(input.as_ptr(), bytes.as_mut_ptr(), 8) };
        Ok(f64::from_be_bytes(bytes))
    }
}
