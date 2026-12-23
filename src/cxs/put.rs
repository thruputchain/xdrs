//! Provide a generic CXS implementation for any type
//! that implements some basic byte operations

#![allow(clippy::upper_case_acronyms)]

use super::limits::{IH_MAX, IH_MIN, UH_MAX};
use crate::serialize::writer::{WriteError, WriteResult, Writer};
use crate::serialize::writer_unchecked::WriterUnchecked;

const V_MULTIBYTE: u8 = 63;
const S_8BYTE: u8 = 3 << 6;
const S_4BYTE: u8 = 2 << 6;
const S_2BYTE: u8 = 1 << 6;
const S_1BYTE: u8 = 0 << 6;
const S_HEADER: u8 = 0 << 6;

/// Implement these basic byte operations in order
/// to get a `Writer<CXS>` implementation for free
pub(crate) trait Put {
    // Required:
    fn put_byte(&mut self, b: u8) -> WriteResult<()>;
    fn put_bytes(&mut self, bytes: &[u8]) -> WriteResult<()>;
}

#[derive(Debug)]
pub struct CXS;

impl<P> Writer<CXS> for P
where
    P: Put,
{
    #[inline]
    fn write_opaque_fixed(&mut self, bytes: &[u8]) -> WriteResult<()> {
        debug_assert!(bytes.len() <= u32::MAX as usize);
        self.put_bytes(bytes)
    }

    #[inline]
    fn write_opaque_unpadded(&mut self, bytes: &[u8]) -> WriteResult<()> {
        self.put_bytes(bytes)
    }

    // CXS does not pad opaques.
    #[inline]
    fn write_opaque_padding(&mut self, _len: usize) -> WriteResult<()> {
        Ok(())
    }

    // inline here slows down benchmarks
    fn write_opaque_variable(&mut self, bytes: &[u8]) -> WriteResult<()> {
        let Ok(len) = u32::try_from(bytes.len()) else {
            return Err(WriteError::InvalidArrayLength);
        };

        self.write_u32(len)?;
        self.put_bytes(bytes)
    }

    #[inline]
    fn write_bool(&mut self, v: bool) -> WriteResult<()> {
        self.write_i32(if v { 1 } else { 0 })
    }

    #[inline]
    fn write_i64(&mut self, n: i64) -> WriteResult<()> {
        if let Ok(n) = i32::try_from(n) {
            self.write_i32(n)
        } else {
            // Use the 8-byte representation
            let h = V_MULTIBYTE | S_8BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
            self.put_bytes(&combined)
        }
    }

    #[inline]
    fn write_i32(&mut self, n: i32) -> WriteResult<()> {
        if let Ok(n) = i16::try_from(n) {
            self.write_i16(n)
        } else {
            // use 4-byte repr
            let h = V_MULTIBYTE | S_4BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3]];
            self.put_bytes(&combined)
        }
    }

    #[inline]
    fn write_i16(&mut self, n: i16) -> WriteResult<()> {
        if let Ok(n) = i8::try_from(n) {
            write_i8(self, n)
        } else {
            // use 2-byte repr
            let h = V_MULTIBYTE | S_2BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1]];
            self.put_bytes(&combined)
        }
    }

    #[inline]
    fn write_u64(&mut self, n: u64) -> WriteResult<()> {
        if let Ok(n) = u32::try_from(n) {
            self.write_u32(n)
        } else {
            // Use 8-byte representation
            let h = V_MULTIBYTE | S_8BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
            self.put_bytes(&combined)
        }
    }

    #[inline]
    fn write_u32(&mut self, n: u32) -> WriteResult<()> {
        if let Ok(n) = u16::try_from(n) {
            self.write_u16(n)
        } else {
            // Use 4-byte representation
            let h = V_MULTIBYTE | S_4BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3]];
            self.put_bytes(&combined)
        }
    }

    #[inline]
    fn write_u16(&mut self, n: u16) -> WriteResult<()> {
        if let Ok(n) = u8::try_from(n) {
            write_u8(self, n)
        } else {
            // Use 2-byte representation
            let h = V_MULTIBYTE | S_2BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1]];
            self.put_bytes(&combined)
        }
    }

    /// Writes a 32-bit IEEE 754 float as raw little-endian bytes.
    ///
    /// Unlike integers, floats are not compressed with CXS variable-width
    /// encoding — the bit pattern is written as-is. Little-endian byte order
    /// follows CXS convention (not RFC 4506 big-endian).
    #[inline]
    fn write_f32(&mut self, n: f32) -> WriteResult<()> {
        let bytes: [u8; 4] = n.to_le_bytes();
        self.put_bytes(&bytes)
    }

    /// Writes a 64-bit IEEE 754 double as raw little-endian bytes.
    ///
    /// Unlike integers, floats are not compressed with CXS variable-width
    /// encoding — the bit pattern is written as-is. Little-endian byte order
    /// follows CXS convention (not RFC 4506 big-endian).
    #[inline]
    fn write_f64(&mut self, n: f64) -> WriteResult<()> {
        let bytes: [u8; 8] = n.to_le_bytes();
        self.put_bytes(&bytes)
    }
}

#[inline]
fn write_u8<P>(p: &mut P, n: u8) -> WriteResult<()>
where
    P: Put,
{
    if n > UH_MAX {
        // Use 1-additional-byte representation
        let h = V_MULTIBYTE | S_1BYTE;
        let combined = [h, n];
        p.put_bytes(&combined)
    } else {
        // Use header-byte-only representation
        p.put_byte(n)
    }
}

#[inline]
fn write_i8<P>(p: &mut P, n: i8) -> WriteResult<()>
where
    P: Put,
{
    if !(IH_MIN..=IH_MAX).contains(&n) {
        // Use the 1-byte repr
        let h = V_MULTIBYTE | S_1BYTE;
        let combined = [h, n.cast_unsigned()];
        p.put_bytes(&combined)
    } else {
        // Represent this small, signed number in the header-byte with 6-bit,
        // one's-complement encoding
        let nu: u8 = n.unsigned_abs();
        let v = if n >= 0 {
            nu
        } else {
            // invert and set the high bit
            (!nu & 0b01_1111) | 0b0010_0000
        };

        let s = S_HEADER;
        let h = v | s;
        p.put_byte(h)
    }
}

/// The unchecked counterpart to [`Put`]: implement these basic byte
/// operations to get a `WriterUnchecked<CXS>` implementation for free.
pub(crate) trait PutUnchecked {
    /// # Safety
    /// The underlying buffer must have space for 1 more byte.
    unsafe fn put_byte(&mut self, b: u8);

    /// # Safety
    /// The underlying buffer must have space for `bytes.len()` more bytes.
    unsafe fn put_bytes(&mut self, bytes: &[u8]);
}

impl<P> WriterUnchecked<CXS> for P
where
    P: PutUnchecked,
{
    #[inline]
    unsafe fn write_opaque_fixed(&mut self, bytes: &[u8]) {
        debug_assert!(bytes.len() <= u32::MAX as usize);
        // SAFETY: forwarded caller contract.
        unsafe { self.put_bytes(bytes) }
    }

    #[inline]
    unsafe fn write_opaque_unpadded(&mut self, bytes: &[u8]) {
        // SAFETY: forwarded caller contract.
        unsafe { self.put_bytes(bytes) }
    }

    // CXS does not pad opaques.
    #[inline]
    unsafe fn write_opaque_padding(&mut self, _len: usize) {}

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the caller guarantees that the length fits"
    )]
    unsafe fn write_opaque_variable(&mut self, bytes: &[u8]) {
        debug_assert!(bytes.len() <= u32::MAX as usize);
        // SAFETY: forwarded caller contract.
        unsafe {
            self.write_u32(bytes.len() as u32);
            self.put_bytes(bytes);
        }
    }

    #[inline]
    unsafe fn write_bool(&mut self, v: bool) {
        // SAFETY: forwarded caller contract.
        unsafe { self.write_i32(if v { 1 } else { 0 }) }
    }

    #[inline]
    unsafe fn write_i64(&mut self, n: i64) {
        if let Ok(n) = i32::try_from(n) {
            // SAFETY: forwarded caller contract.
            unsafe { self.write_i32(n) }
        } else {
            // Use the 8-byte representation
            let h = V_MULTIBYTE | S_8BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
            // SAFETY: forwarded caller contract.
            unsafe { self.put_bytes(&combined) }
        }
    }

    #[inline]
    unsafe fn write_i32(&mut self, n: i32) {
        if let Ok(n) = i16::try_from(n) {
            // SAFETY: forwarded caller contract.
            unsafe { self.write_i16(n) }
        } else {
            // use 4-byte repr
            let h = V_MULTIBYTE | S_4BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3]];
            // SAFETY: forwarded caller contract.
            unsafe { self.put_bytes(&combined) }
        }
    }

    #[inline]
    unsafe fn write_i16(&mut self, n: i16) {
        if let Ok(n) = i8::try_from(n) {
            // SAFETY: forwarded caller contract.
            unsafe { write_i8_unchecked(self, n) }
        } else {
            // use 2-byte repr
            let h = V_MULTIBYTE | S_2BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1]];
            // SAFETY: forwarded caller contract.
            unsafe { self.put_bytes(&combined) }
        }
    }

    #[inline]
    unsafe fn write_u64(&mut self, n: u64) {
        if let Ok(n) = u32::try_from(n) {
            // SAFETY: forwarded caller contract.
            unsafe { self.write_u32(n) }
        } else {
            // Use 8-byte representation
            let h = V_MULTIBYTE | S_8BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
            // SAFETY: forwarded caller contract.
            unsafe { self.put_bytes(&combined) }
        }
    }

    #[inline]
    unsafe fn write_u32(&mut self, n: u32) {
        if let Ok(n) = u16::try_from(n) {
            // SAFETY: forwarded caller contract.
            unsafe { self.write_u16(n) }
        } else {
            // Use 4-byte representation
            let h = V_MULTIBYTE | S_4BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3]];
            // SAFETY: forwarded caller contract.
            unsafe { self.put_bytes(&combined) }
        }
    }

    #[inline]
    unsafe fn write_u16(&mut self, n: u16) {
        if let Ok(n) = u8::try_from(n) {
            // SAFETY: forwarded caller contract.
            unsafe { write_u8_unchecked(self, n) }
        } else {
            // Use 2-byte representation
            let h = V_MULTIBYTE | S_2BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1]];
            // SAFETY: forwarded caller contract.
            unsafe { self.put_bytes(&combined) }
        }
    }

    /// Writes a 32-bit IEEE 754 float as raw little-endian bytes,
    /// mirroring the checked CXS writer.
    #[inline]
    unsafe fn write_f32(&mut self, n: f32) {
        let bytes: [u8; 4] = n.to_le_bytes();
        // SAFETY: forwarded caller contract.
        unsafe { self.put_bytes(&bytes) }
    }

    /// Writes a 64-bit IEEE 754 double as raw little-endian bytes,
    /// mirroring the checked CXS writer.
    #[inline]
    unsafe fn write_f64(&mut self, n: f64) {
        let bytes: [u8; 8] = n.to_le_bytes();
        // SAFETY: forwarded caller contract.
        unsafe { self.put_bytes(&bytes) }
    }
}

/// # Safety
/// The underlying buffer must have space for the encoded form (1-2 bytes).
#[inline]
unsafe fn write_u8_unchecked<P>(p: &mut P, n: u8)
where
    P: PutUnchecked,
{
    if n > UH_MAX {
        // Use 1-additional-byte representation
        let h = V_MULTIBYTE | S_1BYTE;
        let combined = [h, n];
        // SAFETY: forwarded caller contract.
        unsafe { p.put_bytes(&combined) }
    } else {
        // Use header-byte-only representation
        // SAFETY: forwarded caller contract.
        unsafe { p.put_byte(n) }
    }
}

/// # Safety
/// The underlying buffer must have space for the encoded form (1-2 bytes).
#[inline]
unsafe fn write_i8_unchecked<P>(p: &mut P, n: i8)
where
    P: PutUnchecked,
{
    if !(IH_MIN..=IH_MAX).contains(&n) {
        // Use the 1-byte repr
        let h = V_MULTIBYTE | S_1BYTE;
        let combined = [h, n.cast_unsigned()];
        // SAFETY: forwarded caller contract.
        unsafe { p.put_bytes(&combined) }
    } else {
        // Represent this small, signed number in the header-byte with 6-bit,
        // one's-complement encoding
        let nu: u8 = n.unsigned_abs();
        let v = if n >= 0 {
            nu
        } else {
            // invert and set the high bit
            (!nu & 0b01_1111) | 0b0010_0000
        };

        let s = S_HEADER;
        let h = v | s;
        // SAFETY: forwarded caller contract.
        unsafe { p.put_byte(h) }
    }
}
