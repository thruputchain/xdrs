pub(crate) const IH_MAX: i8 = 31; // max signed that fits in header byte
pub(crate) const IH_MIN: i8 = -31; // min signed that fits in header byte
pub(crate) const UH_MAX: u8 = 62; // max unsigned that fits in header byte

// The value bits of a header byte whose number is in the bytes after it.
pub(crate) const V_MULTIBYTE: u8 = 63;

// The size bits of a header byte.
pub(crate) const S_8BYTE: u8 = 3 << 6;
pub(crate) const S_4BYTE: u8 = 2 << 6;
pub(crate) const S_2BYTE: u8 = 1 << 6;
pub(crate) const S_1BYTE: u8 = 0 << 6;
pub(crate) const S_HEADER: u8 = 0 << 6;
