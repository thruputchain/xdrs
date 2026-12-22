//! Tests `cxs::const_encode!` / `txs::const_encode!` with values whose
//! variable-length fields are built by the `unsafe` `from_static`
//! constructors. Runs with and without `alloc`: with `alloc` it covers the
//! static-backed `Vec`, without it the `&'static [T]` storage.

use core::mem::MaybeUninit;
use xdrs::{BytesM, StringM, VecM, cxs, txs};

/// Runtime-encode `val` with CXS into a fixed buffer, returning the bytes.
fn cxs_runtime_encode<'a, T: xdrs::WriteXDR>(val: &T, buf: &'a mut [MaybeUninit<u8>]) -> &'a [u8] {
    let n = cxs::encode_into(val, buf).unwrap();
    // SAFETY: encode_into initialized the first `n` bytes.
    unsafe { buf[..n].assume_init_ref() }
}

/// Runtime-encode `val` with TXS into a fixed buffer, returning the bytes.
fn txs_runtime_encode<'a, T: xdrs::WriteXDR>(val: &T, buf: &'a mut [MaybeUninit<u8>]) -> &'a [u8] {
    let n = txs::encode_into(val, buf).unwrap();
    // SAFETY: encode_into initialized the first `n` bytes.
    unsafe { buf[..n].assume_init_ref() }
}

// The shapes `xdr-codegen` generates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, xdrs::ConstWriteXDR, xdrs::WriteXDR)]
#[repr(i32)]
pub enum ExtensionPoint {
    _0 = 0,
}

#[derive(Debug, xdrs::ConstWriteXDR, xdrs::WriteXDR)]
pub struct DomainSeparator {
    pub ext: ExtensionPoint,
    pub domain_separator: BytesM<256>,
}

#[derive(Debug, xdrs::ConstWriteXDR, xdrs::WriteXDR)]
pub struct Named {
    pub name: StringM<32>,
    pub ids: VecM<u32, 8>,
}

#[derive(Debug, xdrs::ConstWriteXDR, xdrs::WriteXDR)]
pub struct Nested {
    pub seps: VecM<DomainSeparator, 4>,
    pub tail: Option<BytesM<8>>,
}

const DOGWOOD_CXS: &[u8] = &cxs::const_encode!(DomainSeparator {
    ext: ExtensionPoint::_0,
    domain_separator: unsafe { BytesM::from_static(b"DogwoodDelivery") },
});

const DOGWOOD_TXS: &[u8] = &txs::const_encode!(DomainSeparator {
    ext: ExtensionPoint::_0,
    domain_separator: unsafe { BytesM::from_static(b"DogwoodDelivery") },
});

// The same value behind a shared reference in a const item, which is never
// dropped, so it can also be read at runtime.
const DOGWOOD_VALUE: &DomainSeparator = &DomainSeparator {
    ext: ExtensionPoint::_0,
    domain_separator: unsafe { BytesM::from_static(b"DogwoodDelivery") },
};

#[test]
fn bytesm_const_encode_cxs() {
    assert_eq!(DOGWOOD_CXS, b"\x00\x0fDogwoodDelivery");
    let mut buf = [MaybeUninit::uninit(); 64];
    assert_eq!(DOGWOOD_CXS, cxs_runtime_encode(DOGWOOD_VALUE, &mut buf));
}

#[test]
fn bytesm_const_encode_txs() {
    assert_eq!(
        DOGWOOD_TXS,
        b"\x00\x00\x00\x00\x00\x00\x00\x0fDogwoodDelivery\x00"
    );
    let mut buf = [MaybeUninit::uninit(); 64];
    assert_eq!(DOGWOOD_TXS, txs_runtime_encode(DOGWOOD_VALUE, &mut buf));
}

/// With `alloc`, a heap-built value encodes to the same bytes.
#[cfg(feature = "alloc")]
#[test]
fn bytesm_const_encode_matches_heap_value() {
    let heap = DomainSeparator {
        ext: ExtensionPoint::_0,
        domain_separator: BytesM::try_from(b"DogwoodDelivery".to_vec()).unwrap(),
    };
    assert_eq!(DOGWOOD_CXS, cxs::encode(&heap).unwrap().as_slice());
    assert_eq!(DOGWOOD_TXS, txs::encode(&heap).unwrap().as_slice());
    assert_eq!(&heap.domain_separator, &DOGWOOD_VALUE.domain_separator);
}

const EMPTY_CXS: &[u8] = &cxs::const_encode!(DomainSeparator {
    ext: ExtensionPoint::_0,
    domain_separator: unsafe { BytesM::from_static(b"") },
});

#[test]
fn empty_bytesm_const_encode() {
    assert_eq!(EMPTY_CXS, b"\x00\x00");
}

const NAMED_VALUE: &Named = &Named {
    name: unsafe { StringM::from_static(b"dogwood") },
    ids: unsafe { VecM::from_static(&[1, 70_000, u32::MAX]) },
};

const NAMED_CXS: &[u8] = &cxs::const_encode!(Named {
    name: unsafe { StringM::from_static(b"dogwood") },
    ids: unsafe { VecM::from_static(&[1, 70_000, u32::MAX]) },
});

const NAMED_TXS: &[u8] = &txs::const_encode!(Named {
    name: unsafe { StringM::from_static(b"dogwood") },
    ids: unsafe { VecM::from_static(&[1, 70_000, u32::MAX]) },
});

#[test]
fn stringm_and_vecm_const_encode() {
    let mut buf = [MaybeUninit::uninit(); 64];
    assert_eq!(NAMED_CXS, cxs_runtime_encode(NAMED_VALUE, &mut buf));
    assert_eq!(NAMED_TXS, txs_runtime_encode(NAMED_VALUE, &mut buf));
}

// Elements that hold `from_static` data go in a const item first: an
// inline array of them cannot be borrowed for 'static.
const SEPS: &[DomainSeparator] = &[
    DomainSeparator {
        ext: ExtensionPoint::_0,
        domain_separator: unsafe { BytesM::from_static(b"a") },
    },
    DomainSeparator {
        ext: ExtensionPoint::_0,
        domain_separator: unsafe { BytesM::from_static(b"bc") },
    },
];

const NESTED_CXS: &[u8] = &cxs::const_encode!(Nested {
    seps: unsafe { VecM::from_static(SEPS) },
    tail: Some(unsafe { BytesM::from_static(b"zz") }),
});

const NESTED_VALUE: &Nested = &Nested {
    seps: unsafe { VecM::from_static(SEPS) },
    tail: Some(unsafe { BytesM::from_static(b"zz") }),
};

#[test]
fn nested_const_encode() {
    assert_eq!(NESTED_CXS, b"\x02\x00\x01a\x00\x02bc\x01\x02zz");
    let mut buf = [MaybeUninit::uninit(); 64];
    assert_eq!(NESTED_CXS, cxs_runtime_encode(NESTED_VALUE, &mut buf));
}

#[test]
#[should_panic(expected = "length exceeds MAX")]
fn from_static_rejects_over_max() {
    // Panics before any value exists, so nothing is dropped.
    let b = unsafe { BytesM::<2>::from_static(b"abc") };
    core::mem::forget(b);
}

#[test]
fn const_encode_in_a_fn_body() {
    // The macro also works as an expression outside a const item.
    let bytes = cxs::const_encode!(DomainSeparator {
        ext: ExtensionPoint::_0,
        domain_separator: unsafe { BytesM::from_static(b"x") },
    });
    assert_eq!(bytes, *b"\x00\x01x");
}

// Zero-sized elements: with `alloc`, `Vec::capacity()` is `usize::MAX`
// for them whatever the stored capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, xdrs::ConstWriteXDR, xdrs::WriteXDR)]
pub struct Empty {}

#[derive(Debug, xdrs::ConstWriteXDR, xdrs::WriteXDR)]
pub struct Empties {
    pub items: VecM<Empty, 4>,
}

const EMPTIES_CXS: &[u8] = &cxs::const_encode!(Empties {
    items: unsafe { VecM::from_static(&[Empty {}, Empty {}, Empty {}]) },
});

const NO_EMPTIES_CXS: &[u8] = &cxs::const_encode!(Empties {
    items: unsafe { VecM::from_static(&[]) },
});

const EMPTIES_VALUE: &Empties = &Empties {
    items: unsafe { VecM::from_static(&[Empty {}, Empty {}, Empty {}]) },
};

#[test]
fn zero_sized_elements_const_encode() {
    assert_eq!(EMPTIES_CXS, b"\x03");
    assert_eq!(NO_EMPTIES_CXS, b"\x00");
    assert_eq!(EMPTIES_VALUE.items.as_slice().len(), 3);
    let mut buf = [MaybeUninit::uninit(); 8];
    assert_eq!(EMPTIES_CXS, cxs_runtime_encode(EMPTIES_VALUE, &mut buf));
}

// On 32-bit targets a zero-sized slice can be longer than `isize::MAX`,
// which a `Vec`'s capacity word cannot hold.
#[cfg(target_pointer_width = "32")]
const HUGE_ZST: &VecM<()> = &unsafe { VecM::from_static(&[(); 1 << 31]) };

#[cfg(target_pointer_width = "32")]
#[test]
fn huge_zero_sized_slice() {
    assert_eq!(HUGE_ZST.as_slice().len(), 1 << 31);
}
