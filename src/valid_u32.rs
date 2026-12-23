//! Compile-time validation that a const generic usize fits in a u32.

/// This struct is used as a compile-time assertion. Accessing [`ValidU32::OK`]
/// will cause a compile error if `N` is greater than `u32::MAX as usize`.
pub(crate) struct ValidU32<const N: usize>;

impl<const N: usize> ValidU32<N> {
    /// A compile-time assertion that `N` fits in a `u32`.
    ///
    /// Accessing this constant will cause a compile error if `N > u32::MAX as usize`.
    pub(crate) const OK: () = assert!(N <= u32::MAX as usize, "N must fit in a u32",);

    /// `N` as a `u32`, checked as [`OK`](Self::OK) is.
    #[expect(clippy::cast_possible_truncation, reason = "`OK` checks that `N` fits")]
    pub(crate) const LEN: u32 = {
        let () = Self::OK;
        N as u32
    };
}
