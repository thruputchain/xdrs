//! Const-compatible CXS encoding.
//!
//! This module provides [`ConstWriter`], which encodes CXS data into a
//! fixed-size buffer in `const` contexts, along with `size_*` functions
//! that compute the encoded size of each primitive type and `max_size_*`
//! functions that compute worst-case size bounds over all values.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "a write past the end is documented to panic, and only a length that no \
              slice can have sums past `usize`"
)]
#![expect(
    clippy::cast_possible_truncation,
    reason = "each cast follows a range check; `TryFrom` is not const"
)]

use crate::discrim::DiscriminantEncoding;

/// A const-compatible writer for CXS (Compact XDR Serialization).
///
/// All methods panic on buffer overflow. In a `const` context, this
/// produces a compile-time error.
///
/// Use [`into_bytes`](Self::into_bytes) to extract the final buffer,
/// which panics if the writer has not filled the buffer exactly.
#[derive(Debug)]
pub struct ConstWriter<const N: usize> {
    buf: [u8; N],
    pos: usize,
}

// CXS encoding constants (mirrors cxs::limits and cxs::put)
const V_MULTIBYTE: u8 = 63;
const S_8BYTE: u8 = 3 << 6;
const S_4BYTE: u8 = 2 << 6;
const S_2BYTE: u8 = 1 << 6;
const S_1BYTE: u8 = 0 << 6;
const S_HEADER: u8 = 0 << 6;

const IH_MAX: i8 = 31;
const IH_MIN: i8 = -31;
const UH_MAX: u8 = 62;

impl<const N: usize> Default for ConstWriter<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> ConstWriter<N> {
    /// Creates a new writer with a zeroed buffer.
    pub const fn new() -> Self {
        Self {
            buf: [0u8; N],
            pos: 0,
        }
    }

    /// Returns the number of bytes written so far.
    pub const fn pos(&self) -> usize {
        self.pos
    }

    /// Consumes the writer and returns the buffer.
    ///
    /// # Panics
    ///
    /// Panics if the number of bytes written does not equal `N`.
    pub const fn into_bytes(self) -> [u8; N] {
        assert!(
            self.pos == N,
            "ConstWriter: bytes written does not equal buffer size N"
        );
        self.buf
    }

    // -- internal helpers --

    const fn put_byte(&mut self, b: u8) {
        self.buf[self.pos] = b;
        self.pos += 1;
    }

    const fn put_bytes(&mut self, bytes: &[u8]) {
        let mut i = 0;
        while i < bytes.len() {
            self.buf[self.pos + i] = bytes[i];
            i += 1;
        }
        self.pos += bytes.len();
    }

    // -- opaque writes --

    #[doc(hidden)]
    pub const fn write_opaque_fixed(&mut self, bytes: &[u8]) {
        assert!(
            bytes.len() <= u32::MAX as usize,
            "opaque length exceeds u32::MAX"
        );
        self.put_bytes(bytes);
    }

    /// Writes variable-length opaque data: CXS-encoded u32 length prefix,
    /// then raw bytes.
    pub const fn write_opaque_variable(&mut self, bytes: &[u8]) {
        assert!(
            bytes.len() <= u32::MAX as usize,
            "opaque length exceeds u32::MAX"
        );
        self.write_u32(bytes.len() as u32);
        self.put_bytes(bytes);
    }

    // -- integer writes --

    /// Writes a boolean as CXS-encoded i32 (0 or 1).
    pub const fn write_bool(&mut self, v: bool) {
        self.write_i32(if v { 1 } else { 0 });
    }

    /// Writes a 32-bit IEEE 754 float as raw little-endian bytes (4 bytes).
    ///
    /// Unlike integers, floats are not compressed with CXS variable-width
    /// encoding — the bit pattern is written as-is. Little-endian byte order
    /// follows CXS convention (not RFC 4506 big-endian).
    pub const fn write_f32(&mut self, n: f32) {
        let b = n.to_le_bytes();
        self.put_bytes(&b);
    }

    /// Writes a 64-bit IEEE 754 double as raw little-endian bytes (8 bytes).
    ///
    /// Unlike integers, floats are not compressed with CXS variable-width
    /// encoding — the bit pattern is written as-is. Little-endian byte order
    /// follows CXS convention (not RFC 4506 big-endian).
    pub const fn write_f64(&mut self, n: f64) {
        let b = n.to_le_bytes();
        self.put_bytes(&b);
    }

    /// Writes a signed 64-bit integer using CXS variable-width encoding.
    pub const fn write_i64(&mut self, n: i64) {
        if n > i32::MAX as i64 || n < (i32::MIN as i64) {
            let h = V_MULTIBYTE | S_8BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
            self.put_bytes(&combined);
        } else {
            self.write_i32(n as i32);
        }
    }

    /// Writes a union's `i32` tag `d` as a discriminant encoded as
    /// `encoding`.
    pub const fn write_discriminant(&mut self, d: i32, encoding: DiscriminantEncoding) {
        match encoding {
            DiscriminantEncoding::Signed => self.write_i32(d),
            DiscriminantEncoding::Unsigned => self.write_u32(d.cast_unsigned()),
            DiscriminantEncoding::Bool => self.write_bool(d != 0),
        }
    }

    /// Writes a signed 32-bit integer using CXS variable-width encoding.
    pub const fn write_i32(&mut self, n: i32) {
        if n > i16::MAX as i32 || n < (i16::MIN as i32) {
            let h = V_MULTIBYTE | S_4BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3]];
            self.put_bytes(&combined);
        } else {
            self.write_i16(n as i16);
        }
    }

    /// Writes a signed 16-bit integer using CXS variable-width encoding.
    pub const fn write_i16(&mut self, n: i16) {
        if n > i8::MAX as i16 || n < (i8::MIN as i16) {
            let h = V_MULTIBYTE | S_2BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1]];
            self.put_bytes(&combined);
        } else {
            self.const_write_i8(n as i8);
        }
    }

    const fn const_write_i8(&mut self, n: i8) {
        if n < IH_MIN || n > IH_MAX {
            let h = V_MULTIBYTE | S_1BYTE;
            let combined = [h, n.cast_unsigned()];
            self.put_bytes(&combined);
        } else {
            // 6-bit one's complement in header byte
            let nu: u8 = n.unsigned_abs();
            let v = if n >= 0 {
                nu
            } else {
                (!nu & 0b01_1111) | 0b0010_0000
            };
            let h = v | S_HEADER;
            self.put_byte(h);
        }
    }

    /// Writes a signed 128-bit integer as `(i64, u64)` using CXS variable-width encoding.
    pub const fn write_i128(&mut self, n: i128) {
        self.write_i64((n >> 64) as i64);
        self.write_u64((n.cast_unsigned() & 0xffffffffffffffff) as u64);
    }

    /// Writes an unsigned 128-bit integer as `(u64, u64)` using CXS variable-width encoding.
    pub const fn write_u128(&mut self, n: u128) {
        self.write_u64((n >> 64) as u64);
        self.write_u64((n & 0xffffffffffffffff) as u64);
    }

    /// Writes an unsigned 64-bit integer using CXS variable-width encoding.
    pub const fn write_u64(&mut self, n: u64) {
        if n > u32::MAX as u64 {
            let h = V_MULTIBYTE | S_8BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
            self.put_bytes(&combined);
        } else {
            self.write_u32(n as u32);
        }
    }

    /// Writes an unsigned 32-bit integer using CXS variable-width encoding.
    pub const fn write_u32(&mut self, n: u32) {
        if n > u16::MAX as u32 {
            let h = V_MULTIBYTE | S_4BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1], b[2], b[3]];
            self.put_bytes(&combined);
        } else {
            self.write_u16(n as u16);
        }
    }

    /// Writes an unsigned 16-bit integer using CXS variable-width encoding.
    pub const fn write_u16(&mut self, n: u16) {
        if n > u8::MAX as u16 {
            let h = V_MULTIBYTE | S_2BYTE;
            let b = n.to_le_bytes();
            let combined = [h, b[0], b[1]];
            self.put_bytes(&combined);
        } else {
            self.const_write_u8(n as u8);
        }
    }

    const fn const_write_u8(&mut self, n: u8) {
        if n > UH_MAX {
            let h = V_MULTIBYTE | S_1BYTE;
            let combined = [h, n];
            self.put_bytes(&combined);
        } else {
            self.put_byte(n);
        }
    }
}

// -- Size calculation helpers --
// These are free functions usable in const contexts to compute CXS encoded sizes.
// Sizes are value-dependent due to variable-width encoding.

/// Returns the CXS encoded size of a boolean (encoded as i32).
pub const fn size_bool(v: bool) -> usize {
    size_i32(if v { 1 } else { 0 })
}

/// Returns the CXS encoded size of a 32-bit float (always 4).
pub const fn size_f32(_n: f32) -> usize {
    4
}

/// Returns the CXS encoded size of a 64-bit double (always 8).
pub const fn size_f64(_n: f64) -> usize {
    8
}

/// Returns the CXS encoded size of a signed 64-bit integer.
pub const fn size_i64(n: i64) -> usize {
    if n > i32::MAX as i64 || n < (i32::MIN as i64) {
        9 // 1 header + 8 data
    } else {
        size_i32(n as i32)
    }
}

/// Returns the CXS encoded size of a signed 32-bit integer.
pub const fn size_i32(n: i32) -> usize {
    if n > i16::MAX as i32 || n < (i16::MIN as i32) {
        5 // 1 header + 4 data
    } else {
        size_i16(n as i16)
    }
}

/// Returns the CXS encoded size of a signed 16-bit integer.
pub const fn size_i16(n: i16) -> usize {
    if n > i8::MAX as i16 || n < (i8::MIN as i16) {
        3 // 1 header + 2 data
    } else {
        size_i8(n as i8)
    }
}

const fn size_i8(n: i8) -> usize {
    if n < IH_MIN || n > IH_MAX {
        2 // 1 header + 1 data
    } else {
        1 // header only
    }
}

/// Returns the CXS encoded size of a signed 128-bit integer.
pub const fn size_i128(n: i128) -> usize {
    size_i64((n >> 64) as i64) + size_u64((n.cast_unsigned() & 0xffffffffffffffff) as u64)
}

/// Returns the CXS encoded size of an unsigned 128-bit integer.
pub const fn size_u128(n: u128) -> usize {
    size_u64((n >> 64) as u64) + size_u64((n & 0xffffffffffffffff) as u64)
}

/// Returns the CXS encoded size of an unsigned 64-bit integer.
pub const fn size_u64(n: u64) -> usize {
    if n > u32::MAX as u64 {
        9
    } else {
        size_u32(n as u32)
    }
}

/// Returns the CXS encoded size of an unsigned 32-bit integer.
pub const fn size_u32(n: u32) -> usize {
    if n > u16::MAX as u32 {
        5
    } else {
        size_u16(n as u16)
    }
}

/// Returns the CXS encoded size of an unsigned 16-bit integer.
pub const fn size_u16(n: u16) -> usize {
    if n > u8::MAX as u16 {
        3
    } else {
        size_u8(n as u8)
    }
}

const fn size_u8(n: u8) -> usize {
    if n > UH_MAX { 2 } else { 1 }
}

/// Returns the CXS encoded size of fixed-length opaque data (raw bytes, no padding).
pub const fn size_opaque_fixed(len: usize) -> usize {
    assert!(len <= u32::MAX as usize, "opaque length exceeds u32::MAX");
    len
}

/// Returns the CXS encoded size of variable-length opaque data
/// (CXS-encoded u32 length prefix + raw bytes).
pub const fn size_opaque_variable(len: usize) -> usize {
    assert!(len <= u32::MAX as usize, "opaque length exceeds u32::MAX");
    size_u32(len as u32) + len
}

// -- Worst-case size helpers --
// Type-level maximums over all values of a type, used by
// `#[derive(ConstXDRSize)]` to fold `ConstMaxSize::MAX_SIZE` bounds.
// `None` means unbounded, or a bound that overflows `usize` on this target.

/// Returns the size of a union discriminant with tag `d`, encoded as
/// `encoding`.
pub const fn size_discriminant(d: i32, encoding: DiscriminantEncoding) -> usize {
    match encoding {
        DiscriminantEncoding::Signed => size_i32(d),
        DiscriminantEncoding::Unsigned => size_u32(d.cast_unsigned()),
        DiscriminantEncoding::Bool => size_bool(d != 0),
    }
}

/// Returns the largest size of a union discriminant encoded as `encoding`.
pub const fn max_size_discriminant(encoding: DiscriminantEncoding) -> usize {
    match encoding {
        DiscriminantEncoding::Signed => max_size_i32(),
        DiscriminantEncoding::Unsigned => max_size_u32(),
        DiscriminantEncoding::Bool => max_size_bool(),
    }
}

/// Worst-case CXS encoded size of a boolean (always 1: header byte only).
pub const fn max_size_bool() -> usize {
    1
}

/// Worst-case CXS encoded size of a 32-bit float (always 4).
pub const fn max_size_f32() -> usize {
    4
}

/// Worst-case CXS encoded size of a 64-bit double (always 8).
pub const fn max_size_f64() -> usize {
    8
}

/// Worst-case CXS encoded size of a signed 16-bit integer (1 header + 2 data).
pub const fn max_size_i16() -> usize {
    3
}

/// Worst-case CXS encoded size of an unsigned 16-bit integer (1 header + 2 data).
pub const fn max_size_u16() -> usize {
    3
}

/// Worst-case CXS encoded size of a signed 32-bit integer (1 header + 4 data).
pub const fn max_size_i32() -> usize {
    5
}

/// Worst-case CXS encoded size of an unsigned 32-bit integer (1 header + 4 data).
pub const fn max_size_u32() -> usize {
    5
}

/// Worst-case CXS encoded size of a signed 64-bit integer (1 header + 8 data).
pub const fn max_size_i64() -> usize {
    9
}

/// Worst-case CXS encoded size of an unsigned 64-bit integer (1 header + 8 data).
pub const fn max_size_u64() -> usize {
    9
}

/// Worst-case CXS encoded size of a signed 128-bit integer (two 64-bit halves).
pub const fn max_size_i128() -> usize {
    18
}

/// Worst-case CXS encoded size of an unsigned 128-bit integer (two 64-bit halves).
pub const fn max_size_u128() -> usize {
    18
}

/// Worst-case CXS encoded size of fixed-length opaque data, or `None` if the
/// length exceeds `u32::MAX` (such data can never be encoded).
pub const fn max_size_opaque_fixed(len: usize) -> Option<usize> {
    if len > u32::MAX as usize {
        None
    } else {
        Some(len)
    }
}

/// Worst-case CXS encoded size of variable-length opaque data with declared
/// bound `max_len`, or `None` if the bound overflows `usize` on this target.
pub const fn max_size_opaque_variable(max_len: u32) -> Option<usize> {
    size_u32(max_len).checked_add(max_len as usize)
}

/// Adds two size bounds. `None` (unbounded) and `usize` overflow propagate.
pub const fn max_size_add(a: Option<usize>, b: Option<usize>) -> Option<usize> {
    match (a, b) {
        (Some(a), Some(b)) => a.checked_add(b),
        _ => None,
    }
}

/// Takes the larger of two size bounds. `None` (unbounded) propagates.
pub const fn max_size_max(a: Option<usize>, b: Option<usize>) -> Option<usize> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a > b { a } else { b }),
        _ => None,
    }
}

/// Multiplies an element size bound by a fixed array length. `None` if the
/// element is unbounded, the product overflows `usize`, or the length exceeds
/// `u32::MAX` (such arrays can never be encoded). A zero-length array encodes
/// zero bytes regardless of its element type.
pub const fn max_size_array(len: usize, elem: Option<usize>) -> Option<usize> {
    if len == 0 {
        return Some(0);
    }
    if len > u32::MAX as usize {
        return None;
    }
    match elem {
        Some(elem) => elem.checked_mul(len),
        None => None,
    }
}
