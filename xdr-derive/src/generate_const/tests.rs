use super::{const_write_xdr, const_xdr_size};

fn normalize_tokens(tokens: &str) -> String {
    tokens.chars().filter(|c| !c.is_whitespace()).collect()
}

// The const derives used to read only `#[xdrs(...)]`, so these attributes,
// written the way the other derives document them, were silently ignored.
#[test]
fn xdr_crate_attribute_sets_the_path() {
    let input: syn::DeriveInput = syn::parse_quote! {
        #[xdr(crate = "my_sdk::xdrs", discriminant = "u32")]
        struct S {
            a: u32,
        }
    };
    for generated in [const_write_xdr(&input), const_xdr_size(&input)] {
        let tokens = normalize_tokens(&generated.unwrap().to_string());
        assert!(tokens.contains("usemy_sdk::xdrs::cxs;"), "{tokens}");
        assert!(!tokens.contains("use::xdrs::"), "{tokens}");
    }
}

#[test]
fn an_unknown_variant_attribute_is_an_error() {
    let input: syn::DeriveInput = syn::parse_quote! {
        #[repr(i32)]
        enum E {
            #[xdr(defualt_variant)]
            A,
        }
    };
    let error = const_write_xdr(&input).unwrap_err().to_string();
    assert!(error.contains("defualt_variant"), "{error}");
}

#[test]
fn xdr_conversion_attributes_are_rejected() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct S {
            #[xdr(via = "u32")]
            a: Wrapper,
        }
    };
    assert!(const_write_xdr(&input).is_err());
    assert!(const_xdr_size(&input).is_err());
}

#[test]
fn lifetime_only_generics_are_allowed() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Borrowed<'a> {
            items: &'a [Leaf],
            maybe: Option<Leaf>,
        }
    };

    let toks = const_write_xdr(&input).unwrap().to_string();
    assert!(toks.contains("const_write_txs"));
    assert!(toks.contains("const_cxs_size"));
}

#[test]
fn const_generics_are_allowed() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Fixed<const N: usize> {
            bytes: [u8; N],
            pair: (u32, u32),
        }
    };

    let toks = const_write_xdr(&input).unwrap().to_string();
    assert!(toks.contains("const_write_cxs"));
    assert!(toks.contains("const_txs_size"));
}

#[test]
fn recursive_concrete_shapes_are_allowed() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct RecursiveShapes {
            maybe: Option<Leaf>,
            nested: Option<Option<Leaf>>,
            choice: Result<Leaf, Leaf>,
            items: [Leaf; 2],
            pair: (Leaf, Leaf),
        }
    };

    let toks = normalize_tokens(&const_write_xdr(&input).unwrap().to_string());
    assert!(toks.contains("match&self.maybe{Some(_inner)=>"));
    assert!(toks.contains("match&self.nested{Some(_inner)=>"));
    assert!(toks.contains("match&self.choice{Ok(_inner)=>"));
    assert!(toks.contains("whilei<arr.len()"));
    assert!(toks.contains("&(*&self.pair).0"));
    assert!(toks.contains("&(*&self.pair).1"));
}

#[test]
fn borrowed_tuple_recursion_dereferences_before_indexing() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct BorrowedTupleRecursion {
            maybe_pair: Option<(Leaf, (Leaf, Leaf))>,
        }
    };

    let toks = normalize_tokens(&const_write_xdr(&input).unwrap().to_string());
    assert!(toks.contains("&(*_inner).0"));
    assert!(toks.contains("&(*&(*_inner).1).0"));
    assert!(!toks.contains("&&_inner.0"));
}

#[test]
fn const_generic_named_dunder_n_does_not_collide() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Packet<const __N: usize> {
            bytes: [u8; __N],
        }
    };

    let toks = const_write_xdr(&input).unwrap().to_string();
    assert!(toks.contains("const_write_cxs"));
    assert!(toks.contains("const_write_txs"));
    assert!(
        toks.contains("const __N0 : usize"),
        "buffer generic should be renamed to avoid collision with user's __N"
    );
}

#[test]
fn const_generic_named_dunder_n_and_n0_skips_to_n1() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Packet<const __N: usize, const __N0: usize> {
            a: [u8; __N],
            b: [u8; __N0],
        }
    };

    let toks = const_write_xdr(&input).unwrap().to_string();
    assert!(
        toks.contains("const __N1 : usize"),
        "buffer generic should skip to __N1 when __N and __N0 are both taken"
    );
}

#[test]
fn vecm_bytesm_stringm_are_recognized() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Containers {
            nums: VecM<u32, 5>,
            raw: VecM<u8, 4>,
            bytes: BytesM<4>,
            name: StringM<8>,
        }
    };

    let toks = normalize_tokens(&const_write_xdr(&input).unwrap().to_string());
    // VecM<u32, 5> writes a length prefix and iterates elements.
    assert!(toks.contains("w.write_u32(slice.len()asu32)"));
    assert!(toks.contains("whilei<slice.len()"));
    // VecM<u8, _>, BytesM, and StringM take the opaque fast path.
    assert!(toks.contains("w.write_opaque_variable(slice)"));
    // Explicit MAX bounds become length guards.
    assert!(toks.contains("slice.len()<=(5)asusize"));
    assert!(toks.contains("slice.len()<=(4)asusize"));
    assert!(toks.contains("slice.len()<=(8)asusize"));
}

#[test]
fn box_is_recognized() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Boxed {
            leaf: Box<Leaf>,
            maybe: Option<Box<Leaf>>,
            raw: Box<[u8; 4]>,
        }
    };

    let toks = normalize_tokens(&const_write_xdr(&input).unwrap().to_string());
    // Boxed fields are reached through the const accessor, not `Deref`.
    assert!(toks.contains("(box_as_ref::<Leaf>(&self.leaf)).const_write_cxs(w)"));
    assert!(toks.contains("(box_as_ref::<Leaf>(_inner)).const_write_txs(w)"));
    // The pointee's own fast path still applies.
    assert!(toks.contains("w.write_opaque_fixed(box_as_ref::<[u8;4]>(&self.raw))"));
    assert!(toks.contains("usexdrs::box_as_ref") || toks.contains("use::xdrs::box_as_ref"));
}

#[test]
fn vecm_without_explicit_max_has_no_max_guard() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Unbounded {
            items: VecM<u32>,
        }
    };

    let toks = normalize_tokens(&const_write_xdr(&input).unwrap().to_string());
    assert!(!toks.contains("lengthexceedsMAX"));
}

#[test]
fn vecm_max_accepts_const_generic_param() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Bounded<const M: u32> {
            items: VecM<u32, M>,
            blob: BytesM<M>,
        }
    };

    let toks = normalize_tokens(&const_write_xdr(&input).unwrap().to_string());
    assert!(toks.contains("slice.len()<=(M)asusize"));
}

#[test]
fn nested_vecm_recurses() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Nested {
            items: VecM<VecM<u32, 2>, 3>,
        }
    };

    let toks = normalize_tokens(&const_write_xdr(&input).unwrap().to_string());
    // The inner VecM is reached through the outer element loop.
    assert!(toks.contains("(&slice[i]).as_slice()"));
}

#[test]
fn const_write_xdr_emits_no_max_size_fns() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Plain {
            n: u32,
        }
    };

    let toks = const_write_xdr(&input).unwrap().to_string();
    assert!(toks.contains("const_write_cxs"));
    assert!(toks.contains("const_cxs_size"));
    assert!(!toks.contains("const_max_cxs_size"));
    assert!(!toks.contains("const_max_txs_size"));
}

#[test]
fn type_generics_are_rejected() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Bad<T> {
            value: Option<T>,
        }
    };

    let err = const_write_xdr(&input).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("generic types") || msg.contains("type parameters"));
}

#[test]
fn array_guard_uses_qualified_u32_max() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct WithArray {
            items: [Leaf; 3],
        }
    };

    let toks = const_write_xdr(&input).unwrap().to_string();
    assert!(
        toks.contains(":: core :: primitive :: u32 :: MAX"),
        "array guard must use fully qualified ::core::primitive::u32::MAX, got:\n{toks}"
    );
    let bare = toks.replace(":: core :: primitive :: u32 :: MAX", "");
    assert!(
        !bare.contains("u32 :: MAX"),
        "no bare u32::MAX should remain in generated code"
    );
}

#[test]
fn const_xdr_size_generates_trait_impls() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Leafy {
            n: u32,
            blob: BytesM<4>,
        }
    };

    let toks = normalize_tokens(&super::const_xdr_size(&input).unwrap().to_string());
    assert!(toks.contains("implcxs::ConstMaxSizeforLeafy"));
    assert!(toks.contains("impltxs::ConstMaxSizeforLeafy"));
    // Every field folds through the trait — no shape recognition.
    assert!(toks.contains("<u32ascxs::ConstMaxSize>::MAX_SIZE"));
    assert!(toks.contains("<BytesM<4>astxs::ConstMaxSize>::MAX_SIZE"));
    // No inherent methods.
    assert!(!toks.contains("const_max_cxs_size"));
    assert!(!toks.contains("const_max_txs_size"));
}

#[test]
fn const_xdr_size_enum_uses_discriminant_terms() {
    let input: syn::DeriveInput = syn::parse_quote! {
        #[repr(i32)]
        enum Choice {
            A(u64) = 7,
            B(u32, u32) = 9,
        }
    };

    let toks = normalize_tokens(&super::const_xdr_size(&input).unwrap().to_string());
    assert!(toks.contains("max_size_max("));
    // Each case's discriminant is sized by the switch type, i32 by default.
    assert!(toks.contains("size_discriminant(7,<i32as::xdrs::XDRDiscriminant>::ENCODING)"));
    assert!(toks.contains("size_discriminant(9,<i32as::xdrs::XDRDiscriminant>::ENCODING)"));
    assert!(toks.contains("<u64ascxs::ConstMaxSize>::MAX_SIZE"));
}

#[test]
fn const_xdr_size_default_variant_uses_worst_case_discriminant() {
    let input: syn::DeriveInput = syn::parse_quote! {
        #[repr(i32)]
        enum WithDefault {
            Known(u32),
            #[xdr(default_variant)]
            Other(i32),
        }
    };

    let toks = normalize_tokens(&super::const_xdr_size(&input).unwrap().to_string());
    assert!(toks.contains("max_size_discriminant(<i32as::xdrs::XDRDiscriminant>::ENCODING)"));
    // The default arm's first field holds the discriminant; it must not
    // be folded again as a payload field.
    assert!(!toks.contains("<i32ascxs::ConstMaxSize>::MAX_SIZE"));
}

#[test]
fn const_xdr_size_rejects_type_parameters() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Bad<T> {
            value: Option<T>,
        }
    };

    let msg = super::const_xdr_size(&input).unwrap_err().to_string();
    assert!(msg.contains("type parameters"));
}

#[test]
fn const_xdr_size_allows_lifetimes_and_const_generics() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct Ok<'a, const M: usize> {
            items: &'a [u32],
            bytes: [u8; M],
        }
    };

    let toks = normalize_tokens(&super::const_xdr_size(&input).unwrap().to_string());
    assert!(toks.contains("impl<'a,constM:usize>cxs::ConstMaxSizeforOk<'a,M>"));
}

#[test]
fn slice_guard_uses_qualified_u32_max() {
    let input: syn::DeriveInput = syn::parse_quote! {
        struct WithSlice<'a> {
            items: &'a [Leaf],
        }
    };

    let toks = const_write_xdr(&input).unwrap().to_string();
    assert!(
        toks.contains(":: core :: primitive :: u32 :: MAX"),
        "slice guard must use fully qualified ::core::primitive::u32::MAX, got:\n{toks}"
    );
    let bare = toks.replace(":: core :: primitive :: u32 :: MAX", "");
    assert!(
        !bare.contains("u32 :: MAX"),
        "no bare u32::MAX should remain in generated code"
    );
}
