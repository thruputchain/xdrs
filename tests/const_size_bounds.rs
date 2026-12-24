//! Tests worst-case size bounds: the `cxs::ConstMaxSize` / `txs::ConstMaxSize`
//! traits, implemented via `#[derive(ConstXDRSize)]`.
//!
//! Bounds fold through by-value layout only. Pointer-cut shapes (`&T`,
//! `&[T]`, `&str`, element-generic `VecM<T, MAX>`) report `None`, which is
//! what lets recursive types derive `ConstXDRSize` without a const-eval
//! cycle — see `Node` below.
#![allow(dead_code)]

use core::marker::PhantomData;
use xdrs::{BytesM, StringM, VecM};

const fn cxs_max<T: xdrs::cxs::ConstMaxSize>() -> Option<usize> {
    T::MAX_SIZE
}

const fn txs_max<T: xdrs::txs::ConstMaxSize>() -> Option<usize> {
    T::MAX_SIZE
}

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Primitives {
    a: u32,
    b: i64,
    c: bool,
    d: f32,
    e: [u8; 5],
    f: (u16, i16),
    g: PhantomData<u64>,
}

// CXS worst case: 5 + 9 + 1 + 4 + 5 + (3 + 3) + 0.
const _: () = assert!(matches!(cxs_max::<Primitives>(), Some(30)));
// TXS: 4 + 8 + 4 + 4 + pad4(5) + (4 + 4) + 0.
const _: () = assert!(matches!(txs_max::<Primitives>(), Some(36)));

/// A CXS bound sizes a `ConstWriter` buffer, and worst-case values fill it
/// exactly (`into_bytes` asserts the buffer is filled).
const CXS_BOUND: usize = match cxs_max::<Primitives>() {
    Some(n) => n,
    None => panic!("unbounded"),
};
const TXS_BOUND: usize = match txs_max::<Primitives>() {
    Some(n) => n,
    None => panic!("unbounded"),
};

const WORST: Primitives = Primitives {
    a: u32::MAX,
    b: i64::MAX,
    c: true,
    d: 0.0,
    e: [0xAB; 5],
    f: (u16::MAX, i16::MAX),
    g: PhantomData,
};

const WORST_CXS: [u8; CXS_BOUND] = {
    let mut w = xdrs::cxs::ConstWriter::<CXS_BOUND>::new();
    WORST.const_write_cxs(&mut w);
    w.into_bytes()
};

// TXS is fixed-width, so every value's encoded size equals the bound.
const SMALL: Primitives = Primitives {
    a: 0,
    b: 0,
    c: false,
    d: 0.0,
    e: [0; 5],
    f: (0, 0),
    g: PhantomData,
};

const SMALL_TXS: [u8; TXS_BOUND] = {
    let mut w = xdrs::txs::ConstWriter::<TXS_BOUND>::new();
    SMALL.const_write_txs(&mut w);
    w.into_bytes()
};

#[test]
fn value_sizes_never_exceed_bounds() {
    assert!(WORST.const_cxs_size() <= CXS_BOUND);
    assert_eq!(WORST.const_cxs_size(), CXS_BOUND);
    assert!(SMALL.const_cxs_size() <= CXS_BOUND);
    assert_eq!(SMALL.const_txs_size(), TXS_BOUND);
    assert_eq!(WORST.const_txs_size(), TXS_BOUND);
}

// -- Nested by-value leaves fold through the leaf's bound --

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Outer {
    inner: Primitives,
    pair: [Primitives; 2],
    maybe: Option<Primitives>,
    choice: Result<u32, Primitives>,
}

// CXS: 30 + 2*30 + (1 + 30) + (1 + max(5, 30)).
const _: () = assert!(matches!(cxs_max::<Outer>(), Some(152)));
// TXS: 36 + 2*36 + (4 + 36) + (4 + max(4, 36)).
const _: () = assert!(matches!(txs_max::<Outer>(), Some(188)));

// -- Enums bound to the max over variants --

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
#[repr(i32)]
enum Choice {
    Small(u16),
    Big(u64, u64),
}

// CXS: max(size_i32(0) + 3, size_i32(1) + 9 + 9) = max(4, 19).
const _: () = assert!(matches!(cxs_max::<Choice>(), Some(19)));
// TXS: max(4 + 4, 4 + 8 + 8).
const _: () = assert!(matches!(txs_max::<Choice>(), Some(20)));

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
#[repr(i32)]
enum WithDefault {
    Known(u16),
    #[xdr(default_variant)]
    Other(i32),
}

// The default arm's discriminant is a runtime i32: CXS worst case 5.
const _: () = assert!(matches!(cxs_max::<WithDefault>(), Some(5)));
// TXS: max(4 + 4, 4).
const _: () = assert!(matches!(txs_max::<WithDefault>(), Some(8)));

// An explicit tag on the default arm is only its in-memory tag: the bound is
// still its runtime i32, so CXS worst case 5 (with the tag 1 it would be 4,
// from Known).
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
#[repr(i32)]
enum WithTaggedDefault {
    Known(u16) = 0,
    Bad = -1,
    #[xdr(default_variant)]
    Other(i32) = 1,
}

const _: () = assert!(matches!(cxs_max::<WithTaggedDefault>(), Some(5)));
// TXS: max(4 + 4, 4, 4).
const _: () = assert!(matches!(txs_max::<WithTaggedDefault>(), Some(8)));

// The bound follows the switch type's encoding: 32 takes 1 byte as a CXS
// unsigned int and 2 as a signed one.
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
#[repr(i32)]
#[xdr(discriminant = "u32")]
enum UnsignedSmall {
    A = 32,
}

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
#[repr(i32)]
enum SignedSmall {
    A = 32,
}

const _: () = assert!(matches!(cxs_max::<UnsignedSmall>(), Some(1)));
const _: () = assert!(matches!(cxs_max::<SignedSmall>(), Some(2)));
const _: () = assert!(matches!(txs_max::<UnsignedSmall>(), Some(4)));

// -- Bounded byte containers keep exact bounds --

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Bytes {
    blob: BytesM<16>,
    name: StringM<8>,
    raw: VecM<u8, 4>,
}

// CXS: (size_u32(16) + 16) + (size_u32(8) + 8) + (size_u32(4) + 4).
const _: () = assert!(matches!(cxs_max::<Bytes>(), Some(31)));
// TXS: (4 + 16) + (4 + 8) + (4 + 4).
const _: () = assert!(matches!(txs_max::<Bytes>(), Some(40)));

// A `MAX` that is not spelled out defaults to `u32::MAX` (a type-level
// default on `BytesM` itself): a huge but finite bound on 64-bit targets.
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct DefaultMax {
    blob: BytesM,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(matches!(
    cxs_max::<DefaultMax>(),
    Some(n) if n == 5 + u32::MAX as usize
));
#[cfg(target_pointer_width = "64")]
const _: () = assert!(matches!(
    txs_max::<DefaultMax>(),
    Some(n) if n == 4 + u32::MAX as usize + 1
));

// -- Pointer cuts and unbounded lengths report None --

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Cuts<'a> {
    by_ref: &'a u32,
}

const _: () = assert!(cxs_max::<Cuts<'static>>().is_none());
const _: () = assert!(txs_max::<Cuts<'static>>().is_none());

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Slices<'a> {
    raw: &'a [u8],
    name: &'a str,
    items: &'a [u32],
}

const _: () = assert!(cxs_max::<Slices<'static>>().is_none());
const _: () = assert!(txs_max::<Slices<'static>>().is_none());

// Element-generic VecM is heap-backed indirection: cut even with a MAX.
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Items {
    items: VecM<u32, 5>,
}

const _: () = assert!(cxs_max::<Items>().is_none());
const _: () = assert!(txs_max::<Items>().is_none());

/// A shared pointer cuts the bound, and so lets a type recurse through it.
#[cfg(feature = "alloc")]
#[derive(xdrs::ConstXDRSize)]
struct Shared {
    whole: std::sync::Arc<u32>,
    next: Option<std::sync::Arc<Shared>>,
}

#[cfg(feature = "alloc")]
const _: () = assert!(cxs_max::<Shared>().is_none());
#[cfg(feature = "alloc")]
const _: () = assert!(txs_max::<Shared>().is_none());

// A single unbounded field makes the whole type unbounded, even alongside
// bounded ones.
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Mixed<'a> {
    n: u32,
    raw: &'a [u8],
}

const _: () = assert!(cxs_max::<Mixed<'static>>().is_none());

// An unbounded variant makes the whole enum unbounded.
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
#[repr(i32)]
enum MixedEnum<'a> {
    Bounded(u32),
    Unbounded(&'a [u8]),
}

const _: () = assert!(cxs_max::<MixedEnum<'static>>().is_none());
const _: () = assert!(txs_max::<MixedEnum<'static>>().is_none());

// A zero-length array encodes nothing, so it stays bounded even with an
// unbounded element type.
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct ZeroLen<'a> {
    n: u32,
    none_of_them: [&'a [u8]; 0],
}

const _: () = assert!(matches!(cxs_max::<ZeroLen<'static>>(), Some(5)));
const _: () = assert!(matches!(txs_max::<ZeroLen<'static>>(), Some(4)));

// A finite bound that overflows `usize` reports None instead of failing
// const evaluation: each element bounds to ~2^32, and 2^16 * 2^16 elements
// push the product past 2^64. (Compile-time only; never instantiated.)
#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Overflowing {
    blobs: [[BytesM; 65536]; 65536],
}

const _: () = assert!(cxs_max::<Overflowing>().is_none());
const _: () = assert!(txs_max::<Overflowing>().is_none());

// -- The point of the pointer cut: recursive types derive and bound to None
// without a const-eval cycle --

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Node<'a> {
    val: u32,
    next: Option<&'a Node<'a>>,
}

const _: () = assert!(cxs_max::<Node<'static>>().is_none());
const _: () = assert!(txs_max::<Node<'static>>().is_none());

// -- int128 --

#[derive(xdrs::ConstWriteXDR, xdrs::ConstXDRSize)]
struct Wide {
    a: i128,
    b: u128,
}

const _: () = assert!(matches!(cxs_max::<Wide>(), Some(36)));
const _: () = assert!(matches!(txs_max::<Wide>(), Some(32)));

#[test]
fn bounds_are_stable() {
    // Const asserts above are the real test; this keeps the target non-empty
    // and exercises the consts at runtime too.
    assert_eq!(cxs_max::<Primitives>(), Some(30));
    assert_eq!(txs_max::<Primitives>(), Some(36));
    assert_eq!(cxs_max::<Choice>(), Some(19));
    assert_eq!(cxs_max::<Items>(), None);
    assert_eq!(WORST_CXS.len(), CXS_BOUND);
    assert_eq!(SMALL_TXS.len(), TXS_BOUND);
}
