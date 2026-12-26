//! Compile-time checks of `ConstMaxSize` on the types xdrs implements it for.

mod cxs {
    use xdrs::cxs::ConstMaxSize;
    use xdrs::{BytesM, StringM, VecM};

    const fn bound<T: ConstMaxSize>() -> Option<usize> {
        T::MAX_SIZE
    }

    // Primitives: worst-case CXS widths.
    const _: () = assert!(matches!(bound::<u32>(), Some(5)));
    const _: () = assert!(matches!(bound::<i64>(), Some(9)));
    const _: () = assert!(matches!(bound::<bool>(), Some(1)));
    const _: () = assert!(matches!(bound::<f32>(), Some(4)));
    const _: () = assert!(matches!(bound::<u16>(), Some(3)));

    // Fixed opaque bytes: no padding in CXS.
    const _: () = assert!(matches!(bound::<[u8; 5]>(), Some(5)));
    // Element arrays multiply the element bound.
    const _: () = assert!(matches!(bound::<[u32; 3]>(), Some(15)));

    // Pointer cuts: all references bound to None.
    const _: () = assert!(bound::<&'static u32>().is_none());
    const _: () = assert!(bound::<&'static [u8]>().is_none());
    const _: () = assert!(bound::<&'static str>().is_none());
    const _: () = assert!(bound::<&'static [u32]>().is_none());

    // Owned heap `Box` is also a pointer cut (alloc only; no-alloc `Box`
    // holds `T` inline and is not a pointer). None propagates through an
    // enclosing fold.
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Box<u32>>().is_none());
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Box<[u8; 4]>>().is_none());
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Option<Box<u32>>>().is_none());

    // A type whose recursion passes through `Box` folds to `None` with no
    // const-eval cycle, the property the literal `None` protects. Mirrors
    // what `#[derive(ConstXDRSize)]` emits for `struct Rec(Option<Box<Rec>>)`.
    #[cfg(feature = "alloc")]
    struct Rec;
    #[cfg(feature = "alloc")]
    impl ConstMaxSize for Rec {
        const MAX_SIZE: Option<usize> = <Option<Box<Rec>> as ConstMaxSize>::MAX_SIZE;
    }
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Rec>().is_none());

    // Option adds the worst-case discriminant; None propagates.
    const _: () = assert!(matches!(bound::<Option<u32>>(), Some(6)));
    const _: () = assert!(bound::<Option<&'static u32>>().is_none());

    // Result takes the max arm plus discriminant.
    const _: () = assert!(matches!(bound::<Result<u32, i64>>(), Some(10)));

    // Tuples fold element bounds. Unit is zero.
    const _: () = assert!(matches!(bound::<(u16, i16)>(), Some(6)));
    const _: () = assert!(matches!(bound::<()>(), Some(0)));

    // Zero-sized markers.
    const _: () = assert!(matches!(bound::<core::marker::PhantomData<u64>>(), Some(0)));
    const _: () = assert!(matches!(bound::<core::convert::Infallible>(), Some(0)));

    // A zero-length array of unbounded elements still encodes zero bytes.
    const _: () = assert!(matches!(bound::<[&'static [u8]; 0]>(), Some(0)));

    // Bounded byte containers: exact. size_u32(16) == 1 in CXS.
    const _: () = assert!(matches!(bound::<BytesM<16>>(), Some(17)));
    const _: () = assert!(matches!(bound::<StringM<8>>(), Some(9)));
    const _: () = assert!(matches!(bound::<VecM<u8, 4>>(), Some(5)));

    // Element-generic VecM is heap indirection: literal None even with MAX.
    const _: () = assert!(bound::<VecM<u32, 5>>().is_none());

    // Unspelled MAX defaults to u32::MAX at the type level.
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(matches!(
        bound::<BytesM>(),
        Some(n) if n == 5 + u32::MAX as usize
    ));

    const _: () = assert!(matches!(bound::<i128>(), Some(18)));
    const _: () = assert!(matches!(bound::<u128>(), Some(18)));
}

mod txs {
    use xdrs::txs::ConstMaxSize;
    use xdrs::{BytesM, StringM, VecM};

    const fn bound<T: ConstMaxSize>() -> Option<usize> {
        T::MAX_SIZE
    }

    // Primitives: TXS is fixed-width.
    const _: () = assert!(matches!(bound::<u32>(), Some(4)));
    const _: () = assert!(matches!(bound::<i64>(), Some(8)));
    const _: () = assert!(matches!(bound::<bool>(), Some(4)));
    const _: () = assert!(matches!(bound::<f32>(), Some(4)));
    const _: () = assert!(matches!(bound::<u16>(), Some(4)));

    // Fixed opaque bytes pad to 4 in TXS.
    const _: () = assert!(matches!(bound::<[u8; 5]>(), Some(8)));
    // Element arrays multiply the element bound.
    const _: () = assert!(matches!(bound::<[u32; 3]>(), Some(12)));

    // Pointer cuts: all references bound to None.
    const _: () = assert!(bound::<&'static u32>().is_none());
    const _: () = assert!(bound::<&'static [u8]>().is_none());
    const _: () = assert!(bound::<&'static str>().is_none());
    const _: () = assert!(bound::<&'static [u32]>().is_none());

    // Owned heap `Box` is also a pointer cut (alloc only; no-alloc `Box`
    // holds `T` inline and is not a pointer). None propagates through an
    // enclosing fold.
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Box<u32>>().is_none());
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Box<[u8; 4]>>().is_none());
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Option<Box<u32>>>().is_none());

    // A type whose recursion passes through `Box` folds to `None` with no
    // const-eval cycle, the property the literal `None` protects. Mirrors
    // what `#[derive(ConstXDRSize)]` emits for `struct Rec(Option<Box<Rec>>)`.
    #[cfg(feature = "alloc")]
    struct Rec;
    #[cfg(feature = "alloc")]
    impl ConstMaxSize for Rec {
        const MAX_SIZE: Option<usize> = <Option<Box<Rec>> as ConstMaxSize>::MAX_SIZE;
    }
    #[cfg(feature = "alloc")]
    const _: () = assert!(bound::<Rec>().is_none());

    // Option adds the worst-case discriminant; None propagates.
    const _: () = assert!(matches!(bound::<Option<u32>>(), Some(8)));
    const _: () = assert!(bound::<Option<&'static u32>>().is_none());

    // Result takes the max arm plus discriminant.
    const _: () = assert!(matches!(bound::<Result<u32, i64>>(), Some(12)));

    // Tuples fold element bounds. Unit is zero.
    const _: () = assert!(matches!(bound::<(u16, i16)>(), Some(8)));
    const _: () = assert!(matches!(bound::<()>(), Some(0)));

    // Zero-sized markers.
    const _: () = assert!(matches!(bound::<core::marker::PhantomData<u64>>(), Some(0)));
    const _: () = assert!(matches!(bound::<core::convert::Infallible>(), Some(0)));

    // A zero-length array of unbounded elements still encodes zero bytes.
    const _: () = assert!(matches!(bound::<[&'static [u8]; 0]>(), Some(0)));

    // Bounded byte containers: 4-byte length prefix + padded payload.
    const _: () = assert!(matches!(bound::<BytesM<16>>(), Some(20)));
    const _: () = assert!(matches!(bound::<StringM<8>>(), Some(12)));
    const _: () = assert!(matches!(bound::<VecM<u8, 4>>(), Some(8)));

    // Element-generic VecM is heap indirection: literal None even with MAX.
    const _: () = assert!(bound::<VecM<u32, 5>>().is_none());

    // Unspelled MAX defaults to u32::MAX at the type level.
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(matches!(
        bound::<BytesM>(),
        Some(n) if n == 4 + u32::MAX as usize + 1
    ));

    const _: () = assert!(matches!(bound::<i128>(), Some(16)));
    const _: () = assert!(matches!(bound::<u128>(), Some(16)));
}
