use crate::util::err;
use darling::{FromDeriveInput, FromField, FromMeta, FromVariant};
use syn::Result;

#[derive(Clone, Debug, Default, FromDeriveInput)]
#[darling(attributes(xdr, xdrs), default)]
pub(crate) struct InputAttrs {
    /// Override the path to the `xdrs` crate, e.g. `#[xdr(crate = "my_sdk::xdrs")]`.
    #[darling(rename = "crate")]
    pub krate: Option<syn::Path>,

    /// The name for the XDR item, if different from the rust name
    pub name: Option<String>,

    /// The name of the discriminant variable, if not "which"
    pub discrim_var: Option<String>,

    pub into_type: Option<syn::Type>,
    pub from_type: Option<syn::Type>,
    pub via: Option<syn::Type>,

    /// A union's switch type, which decides how its discriminant is
    /// encoded: `#[xdr(discriminant = "u32")]`.  `i32` if not given.
    pub discriminant: Option<syn::Type>,

    /// Where-clause predicates to add to the derived impls:
    /// `#[xdr(bound(write = "...", read = "..."))]`.
    pub bound: BoundAttrs,

    /// `#[xdr(untrusted)]`: `ReadXDR` decodes only `Untrusted<Self>`, not
    /// `Self`. `WriteXDR` is unaffected.
    pub untrusted: bool,
}

/// Where-clause predicates for the `WriteXDR` and `ReadXDR` impls, each
/// written as a comma-separated list such as `"Vec<T>: WriteXDR"`. The
/// derives add no bounds of their own, so a generic type states what its
/// fields need.
#[derive(Clone, Debug, Default, FromMeta)]
#[darling(default)]
pub(crate) struct BoundAttrs {
    pub write: Vec<syn::WherePredicate>,
    pub read: Vec<syn::WherePredicate>,
}

#[derive(Clone, Debug, Default, FromField)]
#[darling(attributes(xdr, xdrs), default)]
pub(crate) struct FieldAttrs {
    // The name for the XDR item, if different from the rust name
    name: Option<String>,

    pub into_type: Option<syn::Type>,
    pub from_type: Option<syn::Type>,
    pub via: Option<syn::Type>,

    /// `#[xdr(signed)]`: the field of an untrusted struct whose received
    /// bytes the struct's check needs.
    pub signed: bool,
}

#[derive(Clone, Debug, Default, FromVariant)]
#[darling(attributes(xdr, xdrs), default)]
pub(crate) struct VariantAttrs {
    // The name for the XDR item, if different from the rust name
    pub name: Option<String>,

    pub default_variant: bool,
}

// The same `#[xdr(...)]` / `#[xdrs(...)]` namespaces as the other derives, so
// `#[xdr(crate = "...")]` and the `into_type`/`via` rejection reach the const
// derives too. Only the keys these derives act on are read; the rest belong to
// ReadXDR/WriteXDR, which validate them.
#[derive(Clone, Debug, Default, FromDeriveInput, FromField)]
#[darling(attributes(xdr, xdrs), default, allow_unknown_fields)]
pub(crate) struct ConstAttrs {
    pub into_type: Option<syn::Type>,
    pub via: Option<syn::Type>,

    #[darling(rename = "crate")]
    pub krate: Option<syn::Path>,
}

impl ConstAttrs {
    pub(crate) fn crate_path(&self) -> syn::Path {
        self.krate
            .clone()
            .unwrap_or_else(|| syn::parse_quote!(::xdrs))
    }

    pub(crate) fn check_no_conversion<S: syn::spanned::Spanned>(&self, item: &S) -> Result<()> {
        if self.into_type.is_some() || self.via.is_some() {
            err(
                item,
                "ConstWriteXDR does not support `into_type` or `via` attributes, \
                 as the required conversions are not const-compatible.",
            )?;
        }
        Ok(())
    }
}

/// The `#[xdr(...)]` attributes that `#[derive(XDR)]` reads.
#[derive(Clone, Debug, FromField, FromDeriveInput, FromVariant)]
#[darling(attributes(xdr))]
pub(crate) struct XdrDeriveAttrs {
    // The name for the XDR item, if different from the rust name
    pub name: Option<String>,

    // The name of the discriminant variable, if not "which"
    pub discrim_var: Option<String>,

    // A union's switch type, which must implement `SwitchType`.  When given,
    // the union is declared as switched on that type, with case labels that
    // the type supplies, instead of on a generated `{Name}Type` enum.
    // (Renamed because `FromVariant` reserves a field named `discriminant`.)
    #[darling(rename = "discriminant")]
    pub switch_ty: Option<syn::Type>,

    // The encoding derives' `bound`. It adds impl bounds only, so it does not
    // change the XDR definition.
    #[allow(dead_code)]
    pub bound: Option<darling::util::Ignored>,

    // The encoding derives' `untrusted`. It changes which Rust type decodes,
    // not the XDR definition.
    #[allow(dead_code)]
    pub untrusted: Option<darling::util::Ignored>,

    // The encoding derives' `signed`, for the same reason.
    #[allow(dead_code)]
    pub signed: Option<darling::util::Ignored>,
}

#[derive(Clone, Debug, Default, FromDeriveInput)]
#[darling(attributes(xdrs), default, allow_unknown_fields)]
pub(crate) struct CrateAttr {
    #[darling(rename = "crate")]
    pub krate: Option<syn::Path>,
}

impl InputAttrs {
    /// The union's switch type: the `discriminant` attribute, or `i32`.
    pub(crate) fn discriminant_type(&self) -> syn::Type {
        self.discriminant
            .clone()
            .unwrap_or_else(|| syn::parse_quote!(i32))
    }

    pub(crate) fn crate_path(&self) -> syn::Path {
        self.krate
            .clone()
            .unwrap_or_else(|| syn::parse_quote!(::xdrs))
    }

    pub(crate) fn check<S: syn::spanned::Spanned>(&self, item: &S) -> Result<()> {
        if self.via.is_some() {
            if self.into_type.is_some() {
                err(
                    item,
                    "Attributes `xdr(via)` and `xdr(into_type)` may not be combined, \
                    as `via` implies both `from_type` and `into_type`.",
                )?;
            }

            if self.from_type.is_some() {
                err(
                    item,
                    "Attributes `xdr(via)` and `xdr(from_type)` may not be combined, \
                    as `via` implies both `from_type` and `into_type`.",
                )?;
            }
        }

        Ok(())
    }
}

impl FieldAttrs {
    pub(crate) fn check<S: syn::spanned::Spanned>(&self, item: &S) -> Result<()> {
        if self.via.is_some() {
            if self.into_type.is_some() {
                err(
                    item,
                    "Attributes `xdr(via)` and `xdr(into_type)` may not be combined, \
                    as `via` implies both `from_type` and `into_type`.",
                )?;
            }

            if self.from_type.is_some() {
                err(
                    item,
                    "Attributes `xdr(via)` and `xdr(from_type)` may not be combined, \
                    as `via` implies both `from_type` and `into_type`.",
                )?;
            }
        }

        Ok(())
    }
}

/// `input`, with `predicates` added to its where clause.
pub(crate) fn with_bound(
    input: &syn::DeriveInput,
    predicates: &[syn::WherePredicate],
) -> syn::DeriveInput {
    let mut input = input.clone();
    if !predicates.is_empty() {
        let where_clause = input.generics.make_where_clause();
        where_clause.predicates.extend(predicates.iter().cloned());
    }
    input
}

/// The encoding of a union's discriminant, `<T as XDRDiscriminant>::ENCODING`
/// for its switch type `T`, with `trait_path` naming `XDRDiscriminant`.
/// rustc resolves `T`, so it may be a type alias from anywhere.
pub(crate) fn discriminant_encoding(
    input: &syn::DeriveInput,
    trait_path: &proc_macro2::TokenStream,
) -> Result<proc_macro2::TokenStream> {
    let ty = InputAttrs::from_derive_input(input)?.discriminant_type();
    Ok(quote::quote! { <#ty as #trait_path>::ENCODING })
}
