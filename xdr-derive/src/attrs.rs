use crate::util::*;
use darling::*;
use syn::Result;

#[derive(Clone, Debug, Default, FromDeriveInput)]
#[darling(attributes(xdr, xdrs), default)]
pub struct InputAttrs {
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
    pub bound: Bound,
}

/// Where-clause predicates for the `WriteXDR` and `ReadXDR` impls, each a
/// comma-separated list such as `"Vec<T>: WriteXDR"`. The derives add no
/// bounds of their own, so a generic type states what its fields need.
#[derive(Clone, Debug, Default, FromMeta)]
#[darling(default)]
pub struct Bound {
    pub write: Option<String>,
    pub read: Option<String>,
}

#[derive(Clone, Debug, Default, FromField)]
#[darling(attributes(xdr, xdrs), default)]
pub struct FieldAttrs {
    // The name for the XDR item, if different from the rust name
    name: Option<String>,

    pub into_type: Option<syn::Type>,
    pub from_type: Option<syn::Type>,
    pub via: Option<syn::Type>,
}

#[derive(Clone, Debug, Default, FromVariant)]
#[darling(attributes(xdr, xdrs), default)]
pub struct VariantAttrs {
    // The name for the XDR item, if different from the rust name
    pub name: Option<String>,

    pub default_variant: bool,
}

impl InputAttrs {
    /// The union's switch type: the `discriminant` attribute, or `i32`.
    pub fn discriminant_type(&self) -> syn::Type {
        self.discriminant
            .clone()
            .unwrap_or_else(|| syn::parse_quote!(i32))
    }

    pub fn crate_path(&self) -> syn::Path {
        self.krate
            .clone()
            .unwrap_or_else(|| syn::parse_quote!(::xdrs))
    }

    pub fn check<S: syn::spanned::Spanned>(&self, item: &S) -> Result<()> {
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
    pub fn check<S: syn::spanned::Spanned>(&self, item: &S) -> Result<()> {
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
pub fn with_bound(input: &syn::DeriveInput, predicates: Option<&str>) -> Result<syn::DeriveInput> {
    let mut input = input.clone();
    let Some(predicates) = predicates else {
        return Ok(input);
    };
    let parser =
        syn::punctuated::Punctuated::<syn::WherePredicate, syn::Token![,]>::parse_terminated;
    let parsed = syn::parse::Parser::parse_str(parser, predicates).map_err(|e| {
        error(
            &input.ident,
            format!("invalid `xdr(bound)` predicates `{predicates}`: {e}"),
        )
    })?;
    input.generics.make_where_clause().predicates.extend(parsed);
    Ok(input)
}

/// The encoding of a union's discriminant, `<T as XDRDiscriminant>::ENCODING`
/// for its switch type `T`, with `trait_path` naming `XDRDiscriminant`.
/// rustc resolves `T`, so it may be a type alias from anywhere.
pub fn discriminant_encoding(
    input: &syn::DeriveInput,
    trait_path: proc_macro2::TokenStream,
) -> Result<proc_macro2::TokenStream> {
    let ty = InputAttrs::from_derive_input(input)?.discriminant_type();
    Ok(quote::quote! { <#ty as #trait_path>::ENCODING })
}
