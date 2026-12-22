//! `const_encode!` macros: encode a value built in a `const` to bytes at
//! compile time. Exported as `xdrs::cxs::const_encode!` and
//! `xdrs::txs::const_encode!`.

/// Shared body of `cxs::const_encode!` and `txs::const_encode!`.
///
/// The value is built twice in inner `const` items, once to size the buffer
/// and once to write it, and is passed to `mem::forget` each time rather
/// than dropped: values built with the `unsafe` `from_static` constructors
/// borrow static memory and must never be dropped. Only the byte array
/// leaves the macro.
#[doc(hidden)]
#[macro_export]
macro_rules! __const_encode {
    ($fmt:ident, $size:ident, $write:ident, $value:expr) => {{
        const __XDRS_CONST_ENCODE_LEN: usize = {
            let value = $value;
            let len = value.$size();
            ::core::mem::forget(value);
            len
        };
        const __XDRS_CONST_ENCODE_BYTES: [u8; __XDRS_CONST_ENCODE_LEN] = {
            let value = $value;
            let mut w = $crate::$fmt::ConstWriter::<__XDRS_CONST_ENCODE_LEN>::new();
            value.$write(&mut w);
            ::core::mem::forget(value);
            w.into_bytes()
        };
        __XDRS_CONST_ENCODE_BYTES
    }};
}

/// Encodes a value as CXS at compile time, returning `[u8; N]`.
///
/// The argument is a constant expression of a type with
/// `#[derive(ConstWriteXDR)]`. Variable-length fields are built with the
/// `unsafe` `from_static` constructors, which work with and without
/// `alloc`:
///
/// ```ignore
/// const SEP: &[u8] = &xdrs::cxs::const_encode!(DomainSeparator {
///     ext: ExtensionPoint::_0,
///     domain_separator: unsafe { BytesM::from_static(b"DogwoodDelivery") },
/// });
/// ```
///
/// The value is forgotten, not dropped, after encoding, which is what makes
/// `from_static` values sound to use here. It is evaluated in `const` items,
/// so it cannot refer to local variables. A `VecM` of values that themselves
/// hold `from_static` data needs its elements in a `const` item first
/// (`const ELEMS: &[T] = &[...]`), since such an array cannot be borrowed for
/// `'static` inline.
#[doc(hidden)]
#[macro_export]
macro_rules! __cxs_const_encode {
    ($value:expr $(,)?) => {
        $crate::__const_encode!(cxs, const_cxs_size, const_write_cxs, $value)
    };
}

/// Encodes a value as TXS at compile time, returning `[u8; N]`.
///
/// The TXS counterpart of `xdrs::cxs::const_encode!`; see there for the
/// argument and the use of `from_static`.
///
/// ```ignore
/// const SEP: &[u8] = &xdrs::txs::const_encode!(DomainSeparator {
///     ext: ExtensionPoint::_0,
///     domain_separator: unsafe { BytesM::from_static(b"DogwoodDelivery") },
/// });
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! __txs_const_encode {
    ($value:expr $(,)?) => {
        $crate::__const_encode!(txs, const_txs_size, const_write_txs, $value)
    };
}
