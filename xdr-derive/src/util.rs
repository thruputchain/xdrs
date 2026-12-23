use crate::attrs::VariantAttrs;
use darling::FromVariant;
use proc_macro2::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Error, Result};

// Produce an error result referencing a particular code span
pub(crate) fn err<T, S, M>(item: &S, msg: M) -> Result<T>
where
    S: Spanned,
    M: AsRef<str>,
{
    Err(error(item, msg))
}

// Produce an error result referencing a particular code span
pub(crate) fn error<S, M>(item: &S, msg: M) -> Error
where
    S: Spanned,
    M: AsRef<str>,
{
    syn::Error::new(item.span(), msg.as_ref())
}

#[allow(dead_code)]
pub(crate) fn err_tok<S, M>(item: &S, msg: M) -> TokenStream
where
    S: Spanned,
    M: AsRef<str>,
{
    syn::Error::new(item.span(), msg.as_ref()).into_compile_error()
}

pub(crate) enum FieldAccess<'a> {
    Ident(&'a syn::Ident),
    Index(usize),
}

impl<'a> FieldAccess<'a> {
    pub(crate) fn new(index: usize, field: &'a syn::Field) -> Self {
        if let Some(id) = field.ident.as_ref() {
            FieldAccess::Ident(id)
        } else {
            FieldAccess::Index(index)
        }
    }
}

impl<'a> quote::ToTokens for FieldAccess<'a> {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match *self {
            FieldAccess::Ident(id) => id.to_tokens(tokens),
            FieldAccess::Index(ix) => {
                let ix = syn::Index::from(ix);
                tokens.extend(quote! { #ix });
            }
        }
    }
}

pub(crate) fn token_reduce<T, I, F>(i: I, mut f: F) -> TokenStream
where
    I: IntoIterator<Item = T>,
    F: FnMut(usize, T) -> TokenStream,
{
    TokenStream::from_iter(i.into_iter().enumerate().map(|(i, x)| f(i, x)))
}

pub(crate) fn tmp_binding(index: usize) -> syn::Ident {
    quote::format_ident!("_self_{}", index)
}

pub(crate) fn option_tok(opt: Option<TokenStream>) -> TokenStream {
    if let Some(val) = opt {
        quote! { Some(#val) }
    } else {
        quote! { None }
    }
}

pub(crate) fn modify_for_reader_impl(mut generics: syn::Generics) -> syn::Generics {
    // `ReadXDR` derive reserves this reader lifetime name in its public docs.
    //
    // The reader lifetime `'_r` is constrained to outlive every lifetime
    // parameter of the type being derived. This matches the natural
    // semantics: if a struct holds borrowed data of lifetime `'a`, that
    // borrow must point into the reader's buffer, so the buffer must
    // outlive `'a`. The same bound applies even when `'a` is only used in
    // a `PhantomData<&'a _>` — see the crate-level docs on ReadXDR for the
    // implications when decoding into types like `Marker<'static>`.
    let ty_lifetimes = generics.params.iter().filter_map(|g| {
        if let syn::GenericParam::Lifetime(param) = g {
            Some(&param.lifetime)
        } else {
            None
        }
    });

    let mut lifetime_param: syn::LifetimeParam = syn::parse_quote! { '_r };
    for lt in ty_lifetimes {
        lifetime_param.bounds.push(lt.clone());
    }

    generics
        .params
        .push(syn::GenericParam::Lifetime(lifetime_param));

    generics
}

pub(crate) fn variant_is_fieldless(v: &syn::Variant) -> bool {
    v.fields.is_empty()
}

/// A variant marked `#[xdr(default_variant)]` becomes the XDR union's
/// default arm.  Its first field stores the wire discriminant; its type
/// implements `XDRDiscriminant` (usually `i32`, or `bool` for a
/// bool-switched union) and decides which wire values the reader accepts.
///
/// The variant's own Rust discriminant (its in-memory tag) is not used on
/// the wire, but the enum's tags must still be distinct.  Left implicit, it
/// is the previous variant's plus one, which can collide with a concrete
/// arm; give it an explicit one that no concrete arm uses to avoid that.
///
/// The writer emits the stored discriminant verbatim and does **not** check
/// whether it collides with a concrete variant's discriminant.  If a
/// variant `Default(d, ..)` is encoded where `d` matches a concrete arm,
/// the reader will decode it as that concrete variant — not as `Default`.
/// Callers are responsible for avoiding this overlap.
#[expect(
    clippy::expect_used,
    reason = "every enum derive calls `check_variants` first, which returns this error"
)]
pub(crate) fn variant_is_default(v: &syn::Variant) -> bool {
    let attrs = VariantAttrs::from_variant(v).expect("`check_variants` parsed these attributes");

    attrs.default_variant
}

/// The discriminant of a variant that gives none: its zero-based index.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "no enum has 2^31 variants"
)]
pub(crate) fn implicit_discriminant(index: usize) -> i32 {
    index as i32
}

pub(crate) fn enum_is_fieldless(e: &syn::DataEnum) -> bool {
    e.variants.iter().all(variant_is_fieldless)
}

pub(crate) fn find_default_variant(item: &syn::DataEnum) -> Option<&syn::Variant> {
    item.variants.iter().find(|v| variant_is_default(v))
}

pub(crate) fn check_variants(input: &syn::DeriveInput, item: &syn::DataEnum) -> Result<()> {
    let variants = &item.variants;
    for v in variants {
        VariantAttrs::from_variant(v)?;
    }

    let default_variant = item.variants.iter().find(|v| variant_is_default(v));

    let n_variants = variants.iter().count();
    // A default variant's own discriminant is only its in-memory tag, so it
    // does not count toward the implicit/explicit rule.
    let n_explicit = variants
        .iter()
        .filter(|v| v.discriminant.is_some() && !variant_is_default(v))
        .count();
    let n_default = if default_variant.is_some() { 1 } else { 0 };
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "explicit and default variants are disjoint subsets of the variants"
    )]
    let n_implicit = n_variants - n_explicit - n_default;

    if n_explicit > 0 && n_implicit > 0 {
        err(
            input,
            "derive XDR: enum discriminants must be all implicit or \
             all explicit, and may optionally also include a default \
             variant marked `#[xdr(default_variant)]`, whose first field \
             holds the discriminant",
        )
    } else if let Some(dv) = default_variant {
        // RFC 4506 requires the default arm of a union to be trailing.
        // A non-trailing Default would generate a wildcard match arm that
        // shadows later concrete variants.
        if !variants.iter().next_back().is_some_and(variant_is_default) {
            err(
                &dv.ident,
                "derive XDR: Default variant must be the last variant \
                 (RFC 4506 requires the default arm of a union to be trailing)",
            )
        } else if dv.fields.is_empty() {
            err(
                &dv.ident,
                "derive XDR: Default variant must have at least one field \
                 (implementing XDRDiscriminant, e.g. i32) to hold the \
                 unmatched discriminant value",
            )
        } else {
            Ok(())
        }
    } else {
        Ok(())
    }
}

pub(crate) fn check_enum_repr(input: &syn::DeriveInput) -> Result<()> {
    if let Some(repr_attr) = input
        .attrs
        .iter()
        .find(|a| a.path().get_ident().is_some_and(|i| i == "repr"))
    {
        if let Ok(repr_ident) = repr_attr.parse_args::<syn::Ident>() {
            let repr_str = repr_ident.to_string();
            if &repr_str != "i32" {
                return err(
                    repr_attr,
                    format!("enum must use #[repr(i32)] to derive XDR; found {repr_str}"),
                );
            }
        } else {
            return err(
                input,
                "enum must use #[repr(i32)] to derive XDR; couldn't parse repr args",
            );
        }
    } else {
        return err(
            input,
            "enum must use #[repr(i32)] to derive XDR; no #[repr(_)] found",
        );
    }
    Ok(())
}

/// Whether the type has `#[repr(packed)]` in any form, such as
/// `repr(C, packed(2))`. Fields of a packed type may be unaligned, so they
/// cannot be decoded in place through references.
///
/// A `repr` whose arguments do not parse is reported as packed: that only
/// costs the in-place fast path, whereas missing a real `packed` would be
/// unsound.
pub(crate) fn is_repr_packed(input: &syn::DeriveInput) -> bool {
    let mut packed = false;
    for attr in &input.attrs {
        if !attr.path().is_ident("repr") {
            continue;
        }
        let parsed = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("packed") {
                packed = true;
            }
            // `packed(N)` and `align(N)` carry an integer argument.
            if meta.input.peek(syn::token::Paren) {
                let content;
                syn::parenthesized!(content in meta.input);
                content.parse::<syn::LitInt>()?;
            }
            Ok(())
        });
        if parsed.is_err() {
            return true;
        }
    }
    packed
}
