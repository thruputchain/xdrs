// Copied from https://github.com/stellar/xdrgen/blob/master/lib/xdrgen/generators/rust/src/types.rs

#![allow(unused_imports)]
#![allow(dead_code)]

#[cfg(all(feature = "serde", feature = "alloc"))]
pub(crate) use serde::de::{
    Deserialize, Deserializer, Error as DeError, IgnoredAny, SeqAccess, Visitor,
};
#[cfg(all(feature = "serde", feature = "alloc"))]
pub(crate) use serde::ser::{Error as SerError, Serialize, Serializer};

#[cfg(feature = "alloc")]
pub(crate) use alloc::{
    borrow::ToOwned,
    string::{FromUtf8Error, String},
};

/// A pointer type that uniquely owns a heap allocation of type `T`.
///
/// # Feature Variants
///
/// - **With `alloc` feature**: Standard heap-allocated `Box<T>` from the alloc crate
/// - **Without `alloc` feature**: Transparent newtype holding `T` inline
#[cfg_attr(docsrs, doc(cfg(all())))]
#[cfg(feature = "alloc")]
pub type Box<T> = alloc::boxed::Box<T>;

/// No-`alloc` stand-in for `Box<T>`: a transparent newtype holding `T`
/// inline.
///
/// Without an allocator nothing can be heap-boxed, and a `&'static T` cannot
/// be decoded into from a non-`'static` buffer, so a boxed field would make
/// the derived `ReadXDR<'r>` of its containing type fail to compile. Holding
/// the value inline keeps encoding, decoding and size bounds working, and
/// keeping `Box<T>` a distinct type from `T` keeps `Box::new`, `Deref`,
/// `AsRef<T>` and impl coherence identical to the `alloc` `Box`.
/// Recursive types still need `alloc`: through an inline `Box` they have
/// infinite size.
#[cfg_attr(docsrs, doc(hidden))]
#[cfg(not(feature = "alloc"))]
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Box<T>(T);

#[cfg(not(feature = "alloc"))]
impl<T> Box<T> {
    /// Wraps `x` (inline; nothing is allocated).
    #[inline]
    pub const fn new(x: T) -> Self {
        Self(x)
    }
    /// Unwraps the value.
    #[inline]
    pub fn into_inner(b: Self) -> T {
        b.0
    }
}

#[cfg(not(feature = "alloc"))]
impl<T> core::ops::Deref for Box<T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        &self.0
    }
}
#[cfg(not(feature = "alloc"))]
impl<T> core::ops::DerefMut for Box<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
#[cfg(not(feature = "alloc"))]
impl<T> AsRef<T> for Box<T> {
    #[inline]
    fn as_ref(&self) -> &T {
        &self.0
    }
}
#[cfg(not(feature = "alloc"))]
impl<T> AsMut<T> for Box<T> {
    #[inline]
    fn as_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
#[cfg(not(feature = "alloc"))]
impl<T> core::borrow::Borrow<T> for Box<T> {
    #[inline]
    fn borrow(&self) -> &T {
        &self.0
    }
}
#[cfg(not(feature = "alloc"))]
impl<T> From<T> for Box<T> {
    #[inline]
    fn from(x: T) -> Self {
        Self(x)
    }
}
#[cfg(not(feature = "alloc"))]
impl<T: core::fmt::Debug> core::fmt::Debug for Box<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}
#[cfg(not(feature = "alloc"))]
impl<T: core::fmt::Display> core::fmt::Display for Box<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

/// Borrows the value behind a [`Box`] in a `const` context.
///
/// `const fn` code cannot go through `Deref`, so the `ConstWriteXDR` derive
/// uses this to reach a boxed field. With `alloc` it is the heap `Box`'s
/// (const) deref; without `alloc` it borrows the inline value.
#[cfg(feature = "alloc")]
#[inline]
pub const fn box_as_ref<T>(b: &Box<T>) -> &T {
    b
}

/// Borrows the value behind a [`Box`] in a `const` context.
///
/// `const fn` code cannot go through `Deref`, so the `ConstWriteXDR` derive
/// uses this to reach a boxed field. With `alloc` it is the heap `Box`'s
/// (const) deref; without `alloc` it borrows the inline value.
#[cfg(not(feature = "alloc"))]
#[inline]
pub const fn box_as_ref<T>(b: &Box<T>) -> &T {
    &b.0
}

/// A contiguous growable array type.
///
/// # Feature Variants
///
/// - **With `alloc` feature**: Standard heap-allocated `Vec<T>` from the alloc crate
/// - **Without `alloc` feature**: Type alias for `&'static [T]`, requires static data
#[cfg_attr(docsrs, doc(cfg(all())))]
#[cfg(feature = "alloc")]
pub type Vec<T> = alloc::vec::Vec<T>;

/// No-`alloc` stand-in for `Vec<T>`: an alias for `&'static [T]`,
/// requiring static data.
#[cfg_attr(docsrs, doc(hidden))]
#[cfg(not(feature = "alloc"))]
pub type Vec<T> = &'static [T];

/// Builds a [`Vec`] over `s` without copying, in a `const` context.
///
/// The `from_static` constructors of [`BytesM`](crate::BytesM),
/// [`StringM`](crate::StringM) and [`VecM`](crate::VecM) use this so that a
/// value with non-empty variable-length data can be built in a `const` and
/// encoded with `ConstWriteXDR`.
///
/// `Vec::from_raw_parts` is not usable in `const fn` on stable Rust, so the
/// `Vec` is assembled from its three words. The pointer word is found from an
/// empty `Vec::new()`, whose pointer is dangling at `align_of::<T>()`
/// (non-zero) while its capacity and length are zero. Capacity and length
/// are both set to `s.len()`, so their relative order does not matter. If
/// std's `Vec` ever stops being three words of which one is the pointer, the
/// assertions here fail, and in `const` evaluation so does any read through
/// a misplaced pointer: either way a compile error, never a wrong encoding.
///
/// # Safety
///
/// The returned `Vec` does not own its buffer, which is `s`'s static
/// memory. It must never be dropped, grown, shrunk or written to, or have
/// its buffer taken: any of those would free, reallocate or write to static
/// memory. It may only be read. Use it inside `xdrs::cxs::const_encode!` or
/// `xdrs::txs::const_encode!`, which forget the value after encoding it at
/// compile time, or behind a shared reference in a `const` or `static` item
/// (for example `const SEPS: &[T] = &[...]`), which is never dropped.
#[cfg(feature = "alloc")]
#[doc(hidden)]
pub const unsafe fn vec_from_static<T>(s: &'static [T]) -> Vec<T> {
    use core::mem::{size_of, transmute};
    assert!(
        size_of::<Vec<T>>() == 3 * size_of::<*const T>(),
        "vec_from_static: Vec<T> is not three words"
    );
    // SAFETY: `Vec<T>` is three pointer-sized words (asserted above), and an
    // empty `Vec::new()` holds no allocation, so its words can be read as
    // pointers without provenance and it needs no drop.
    let probe: [*const T; 3] = unsafe { transmute(Vec::<T>::new()) };
    let ptr_at = if !probe[0].is_null() {
        0
    } else if !probe[1].is_null() {
        1
    } else {
        2
    };
    assert!(
        probe[(ptr_at + 1) % 3].is_null() && probe[(ptr_at + 2) % 3].is_null(),
        "vec_from_static: unexpected Vec layout"
    );
    let len = core::ptr::without_provenance::<T>(s.len());
    let mut raw = [len, len, len];
    raw[ptr_at] = s.as_ptr();
    // SAFETY: `raw` holds `s`'s pointer in the pointer word and `s.len()` as
    // both capacity and length, which `s` backs with initialized elements.
    // The caller guarantees the `Vec` is never dropped or mutated, so the
    // allocator never sees the non-heap buffer.
    let v: Vec<T> = unsafe { transmute(raw) };
    // A `Vec` of zero-sized elements reports `usize::MAX` capacity whatever
    // its capacity word holds.
    let capacity = if size_of::<T>() == 0 {
        usize::MAX
    } else {
        s.len()
    };
    assert!(
        v.len() == s.len() && v.capacity() == capacity,
        "vec_from_static: unexpected Vec layout"
    );
    v
}

/// Builds a [`Vec`] over `s` in a `const` context. Without `alloc`, `Vec<T>`
/// is `&'static [T]`, so this is `s` itself.
///
/// # Safety
///
/// Always safe without `alloc`; `unsafe` to match the `alloc` version, whose
/// safety rules callers must follow so the same code builds both ways.
#[cfg(not(feature = "alloc"))]
#[doc(hidden)]
pub const unsafe fn vec_from_static<T>(s: &'static [T]) -> Vec<T> {
    s
}
