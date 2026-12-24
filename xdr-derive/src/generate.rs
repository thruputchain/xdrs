use crate::attrs::{FieldAttrs, InputAttrs, discriminant_encoding, with_bound};
use crate::util::{
    FieldAccess, check_enum_repr, check_variants, err, find_default_variant, implicit_discriminant,
    is_repr_packed, modify_for_reader_impl, tmp_binding, token_reduce, variant_is_default,
};
use darling::{FromDeriveInput, FromField};
use proc_macro2::TokenStream;
use quote::quote;
use syn::Result;

// ---- derive WriteXDR ------------------------------------------------------

/// Which of `WriteXDR`'s two write methods a generated fragment targets.
///
/// The checked and unchecked write paths emit structurally identical code,
/// differing only in the method called and whether errors propagate:
/// `Checked` fragments call `write_xdr(...)?` while `Unchecked` fragments
/// call `write_xdr_unchecked(...)` with no `?` (the enclosing method wraps
/// them in an `unsafe` block).
#[derive(Copy, Clone)]
enum Mode {
    Checked,
    Unchecked,
}

impl Mode {
    /// The `WriteXDR` method name a fragment calls.
    fn method(self) -> TokenStream {
        match self {
            Mode::Checked => quote! { write_xdr },
            Mode::Unchecked => quote! { write_xdr_unchecked },
        }
    }

    /// The error-propagation operator: `?` for checked, nothing for
    /// unchecked (whose calls are infallible).
    fn q(self) -> TokenStream {
        match self {
            Mode::Checked => quote! { ? },
            Mode::Unchecked => quote! {},
        }
    }
}

pub(crate) fn write_xdr(input: &syn::DeriveInput) -> Result<TokenStream> {
    let attrs = InputAttrs::from_derive_input(input)?;
    attrs.check(input)?;
    // Re-bind `input` with the caller's extra where-clause predicates.
    let input = &with_bound(input, &attrs.bound.write);
    let krate = attrs.crate_path();
    let impls = write_data(input, &attrs)?;
    let encodes_as = encodes_as_self(input);
    // An untrusted type encodes as `Untrusted<Self>` does, so it stands in for
    // it too. With the forwarding impl on `Untrusted`, that also makes
    // `Untrusted<Self>` and `[Self]`/`[Untrusted<Self>]` stand in for
    // `Untrusted<Self>` and its vectors: what a typedef or field marked
    // untrusted takes on the encode side.
    let encodes_as_untrusted = attrs.untrusted.then(|| {
        let ty_ident = &input.ident;
        let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
        quote! {
            impl #impl_generics __xdrs::EncodesAs<#krate::untrusted::Untrusted<#ty_ident #ty_generics>>
                for #ty_ident #ty_generics #where_clause {}
        }
    });

    Ok(quote! {
        const _: () = {
            mod __xdrs {
                pub use #krate::serialize::writer::{Writer, WriteResult};
                pub use #krate::serialize::writer_unchecked::WriterUnchecked;
                pub use #krate::discrim::XDRDiscriminant;
                pub use #krate::{EncodesAs, WriteXDR};
            }

            #impls
            #encodes_as
            #encodes_as_untrusted
        };
    })
}

// Every `WriteXDR` type stands in for itself. xdrs cannot provide this as a
// blanket impl (it would overlap the pointer impls), so the derive emits it.
fn encodes_as_self(input: &syn::DeriveInput) -> TokenStream {
    let ty_ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    quote! {
        impl #impl_generics __xdrs::EncodesAs<#ty_ident #ty_generics>
            for #ty_ident #ty_generics #where_clause {}
    }
}

fn write_data(input: &syn::DeriveInput, attrs: &InputAttrs) -> Result<TokenStream> {
    if let Some(into_type) = attrs.into_type.as_ref().or(attrs.via.as_ref()) {
        return Ok(write_into_type(input, into_type));
    }

    match &input.data {
        syn::Data::Struct(item) => write_struct(input, item),
        syn::Data::Enum(item) => write_enum(input, item),
        _ => err(input, "Can't derive for this item"),
    }
}

fn write_into_type(input: &syn::DeriveInput, into_type: &syn::Type) -> TokenStream {
    let ty_ident = &input.ident;

    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    quote! {
        impl #impl_generics __xdrs::WriteXDR for #ty_ident #ty_generics #where_clause {
            fn write_xdr<__F, __W: __xdrs::Writer<__F>>(&self, w: &mut __W) -> __xdrs::WriteResult<()> {
                <#into_type as __xdrs::WriteXDR>::write_xdr(
                    &::core::convert::Into::into(::core::clone::Clone::clone(self)),
                    w,
                )
            }

            unsafe fn write_xdr_unchecked<__F, __W: __xdrs::WriterUnchecked<__F>>(&self, w: &mut __W) {
                unsafe {
                    <#into_type as __xdrs::WriteXDR>::write_xdr_unchecked(
                        &::core::convert::Into::into(::core::clone::Clone::clone(self)),
                        w,
                    )
                }
            }
        }
    }
}

fn write_struct(input: &syn::DeriveInput, item: &syn::DataStruct) -> Result<TokenStream> {
    let ty_ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let write_fields = item
        .fields
        .iter()
        .enumerate()
        .map(|(i, f)| write_field(i, f, Mode::Checked))
        .collect::<Result<Vec<_>>>()?;

    let write_fields_unchecked = item
        .fields
        .iter()
        .enumerate()
        .map(|(i, f)| write_field(i, f, Mode::Unchecked))
        .collect::<Result<Vec<_>>>()?;

    Ok(quote! {
        impl #impl_generics __xdrs::WriteXDR for #ty_ident #ty_generics #where_clause {
            fn write_xdr<__F, __W: __xdrs::Writer<__F>>(&self, w: &mut __W) -> __xdrs::WriteResult<()> {
                #(#write_fields)*
                Ok(())
            }

            #[allow(unused_unsafe)]
            unsafe fn write_xdr_unchecked<__F, __W: __xdrs::WriterUnchecked<__F>>(&self, w: &mut __W) {
                unsafe {
                    #(#write_fields_unchecked)*
                }
            }
        }
    })
}

fn write_field(index: usize, field: &syn::Field, mode: Mode) -> Result<TokenStream> {
    let ty = &field.ty;
    let fa = FieldAccess::new(index, field);
    let attrs = FieldAttrs::from_field(field)?;
    attrs.check(field)?;

    let method = mode.method();
    let q = mode.q();

    if let Some(into_type) = attrs.into_type.as_ref().or(attrs.via.as_ref()) {
        Ok(quote! {
            <#into_type as __xdrs::WriteXDR>::#method(
                &::core::convert::Into::into(::core::clone::Clone::clone(&self.#fa)),
                w,
            )#q;
        })
    } else {
        Ok(quote! {
            <#ty as __xdrs::WriteXDR>::#method(&self.#fa, w)#q;
        })
    }
}

fn write_enum(input: &syn::DeriveInput, item: &syn::DataEnum) -> Result<TokenStream> {
    check_enum_repr(input)?;
    check_variants(input, item)?;

    if let Some(toks) = write_enum_fast(input, item) {
        return Ok(toks);
    }

    let ty_ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    // The discriminant is written once, before matching on the payload, rather
    // than inside every arm.  Where each discriminant is a constant the match
    // folds to a plain read of the enum's tag, so the write and its error path
    // appear once instead of once per variant and the generated code stops
    // growing with the variant count.  (This is what the `write_enum_fast`
    // TODO below wanted an `unsafe` tag read for; the compiler gets there on
    // its own from safe code.)
    let discriminant_arms = item
        .variants
        .iter()
        .enumerate()
        .map(|(i, v)| discriminant_arm(i, v, input))
        .collect::<Vec<_>>();

    let payload_variants = item
        .variants
        .iter()
        .map(|v| payload_arm(v, input, Mode::Checked))
        .collect::<Result<Vec<_>>>()?;

    let payload_variants_unchecked = item
        .variants
        .iter()
        .map(|v| payload_arm(v, input, Mode::Unchecked))
        .collect::<Result<Vec<_>>>()?;

    let encoding = discriminant_encoding(input, &quote! { __xdrs::XDRDiscriminant })?;

    Ok(quote! {
        impl #impl_generics __xdrs::WriteXDR for #ty_ident #ty_generics #where_clause {
            fn write_xdr<__F, __W: __xdrs::Writer<__F>>(&self, __write_xdr_writer: &mut __W) -> __xdrs::WriteResult<()> {
                let __xdr_discriminant: i32 = match self {
                    #(#discriminant_arms)*
                };
                __write_xdr_writer.write_discriminant(__xdr_discriminant, #encoding)?;

                match self {
                    #(#payload_variants)*
                }
                Ok(())
            }

            #[allow(unused_unsafe)]
            unsafe fn write_xdr_unchecked<__F, __W: __xdrs::WriterUnchecked<__F>>(&self, __write_xdr_writer: &mut __W) {
                unsafe {
                    let __xdr_discriminant: i32 = match self {
                        #(#discriminant_arms)*
                    };
                    __write_xdr_writer.write_discriminant(__xdr_discriminant, #encoding);

                    match self {
                        #(#payload_variants_unchecked)*
                    }
                }
            }
        }
    })
}

// Give an alternate implementation in certain cases
fn write_enum_fast(_input: &syn::DeriveInput, _item: &syn::DataEnum) -> Option<TokenStream> {
    // TODO: Determine when, if ever, to use "fast" enums.
    // (see https://doc.rust-lang.org/reference/items/enumerations.html)
    // (see https://github.com/rust-lang/rfcs/blob/master/text/2195-really-tagged-unions.md)

    None

    /*
    let ty_ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let write_variants = token_reduce(&item.variants, |i, v| write_variant(i, v, input));

    Some(quote! {
        impl #impl_generics __xdrs::XDRDiscriminant for #ty_ident #ty_generics {
            fn discriminant(&self) -> i32 {
                // or use numeric cast if enum is unit-only, or in some other cases
                unsafe { *<*const _>::from(self).cast::<i32>() }
            }
        }

        impl #impl_generics __xdrs::WriteXDR for #ty_ident #ty_generics #where_clause {
            fn write_xdr<__F, __W: __xdrs::Writer<__F>>(&self, __write_xdr_writer: &mut __W) -> __xdrs::Result {
                let d = <Self as __xdrs::XDRDiscriminant>::discriminant(self);
                __write_xdr_writer.write_i32(d)
            }
        }
    })
    */
}

/// An arm mapping a variant to the `i32` it writes as its wire discriminant.
fn discriminant_arm(index: usize, v: &syn::Variant, input: &syn::DeriveInput) -> TokenStream {
    let is_default_arm = variant_is_default(v);
    let var_ident = &v.ident;
    let ty_ident = &input.ident;
    let var_bindings = var_bindings(&v.fields);

    let variant_idx = implicit_discriminant(index);
    let discriminant = if is_default_arm {
        // Use the default-arm value as the discriminant; the variant's own
        // Rust discriminant, if any, is only its in-memory tag.
        quote! { __xdrs::XDRDiscriminant::discriminant(_self_0) }
    } else if let Some((_, d)) = v.discriminant.as_ref() {
        quote! { #d }
    } else {
        // Use the zero-based index
        quote! { #variant_idx }
    };

    quote! {
        #ty_ident::#var_ident #var_bindings => #discriminant,
    }
}

/// An arm writing a variant's fields, in declaration order.  The discriminant
/// has already been written, so a default arm's first field — which holds it —
/// is skipped here.
fn payload_arm(v: &syn::Variant, input: &syn::DeriveInput, mode: Mode) -> Result<TokenStream> {
    let is_default_arm = variant_is_default(v);
    let var_ident = &v.ident;
    let ty_ident = &input.ident;
    let var_bindings = var_bindings(&v.fields);

    let write_bindings = v
        .fields
        .iter()
        .enumerate()
        .map(|(i, field)| {
            if is_default_arm && i == 0 {
                Ok(quote! {})
            } else {
                write_binding(i, field, mode)
            }
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(quote! {
        #ty_ident::#var_ident #var_bindings => {
            #(#write_bindings)*
        }
    })
}

fn write_binding(index: usize, field: &syn::Field, mode: Mode) -> Result<TokenStream> {
    let ty = &field.ty;
    let bind = tmp_binding(index);
    let attrs = FieldAttrs::from_field(field)?;
    attrs.check(field)?;

    let method = mode.method();
    let q = mode.q();

    if let Some(into_type) = attrs.into_type.as_ref().or(attrs.via.as_ref()) {
        Ok(quote! {
            <#into_type as __xdrs::WriteXDR>::#method(
                &::core::convert::Into::into(::core::clone::Clone::clone(#bind)),
                __write_xdr_writer,
            )#q;
        })
    } else {
        Ok(quote! {
            <#ty as __xdrs::WriteXDR>::#method(#bind, __write_xdr_writer)#q;
        })
    }
}

fn var_bindings(fields: &syn::Fields) -> TokenStream {
    match fields {
        syn::Fields::Named(fields) => named_field_bindings(fields),
        syn::Fields::Unnamed(fields) => unnamed_field_bindings(fields),
        syn::Fields::Unit => quote! {},
    }
}

fn unnamed_field_bindings(fields: &syn::FieldsUnnamed) -> TokenStream {
    let bindings = token_reduce(&fields.unnamed, unnamed_field_binding);
    quote! {
        ( #bindings )
    }
}

fn unnamed_field_binding(index: usize, _field: &syn::Field) -> TokenStream {
    let bind = tmp_binding(index);
    quote! { #bind, }
}

fn named_field_bindings(fields: &syn::FieldsNamed) -> TokenStream {
    let bindings = token_reduce(&fields.named, named_field_binding);
    quote! {
        { #bindings }
    }
}

fn named_field_binding(index: usize, field: &syn::Field) -> TokenStream {
    let bind = tmp_binding(index);
    let ident = &field.ident;
    quote! { #ident: #bind, }
}

// ---- derive ReadXDR ------------------------------------------------------

pub(crate) fn read_xdr(input: &syn::DeriveInput) -> Result<TokenStream> {
    let attrs = InputAttrs::from_derive_input(input)?;
    attrs.check(input)?;
    let krate = attrs.crate_path();
    let signed = signed_field(input, &attrs)?;
    // An untrusted type decodes as `Untrusted<Self>`, which generated code
    // names as `Decoded<Self>`.
    let argument = if signed.is_some() {
        quote! { SignedArgument }
    } else {
        quote! { Untrusted }
    };
    let from_wire = attrs.untrusted.then(|| {
        let ty_ident = &input.ident;
        let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
        quote! {
            impl #impl_generics #krate::untrusted::FromWire for #ty_ident #ty_generics #where_clause {
                type Decoded = #krate::untrusted::Untrusted<Self>;
                type Argument = #krate::untrusted::#argument<Self>;
            }
        }
    });
    // Re-bind `input` with the caller's extra where-clause predicates.
    let input = &with_bound(input, &attrs.bound.read);
    let permit = permit_param(&attrs);
    let impls = read_data(input, &attrs, &permit)?;
    let read_signed = match (&input.data, signed) {
        (syn::Data::Struct(item), Some(signed)) => read_signed(input, item, signed, &krate)?,
        _ => quote! {},
    };

    // An untrusted type implements the same methods under another trait, with
    // a `Permit<Self>` that only `Untrusted<Self>`'s `ReadXDR` can make.
    let read_trait = if attrs.untrusted {
        quote! { pub use #krate::untrusted::{Permit, ReadUntrustedXDR as ReadXDR}; }
    } else {
        quote! { pub use #krate::read_xdr::ReadXDR; }
    };

    Ok(quote! {
        const _: () = {
            mod __xdrs {
                pub use #krate::discrim::XDRDiscriminant;
                #read_trait
                pub use #krate::read_xdr::{Init, Slot, in_place, read_xdr};
                pub use #krate::serialize::reader::{Reader, ReadError, ReadResult};
            }

            #impls
            #from_wire
            #read_signed
        };
    })
}

/// The index of the field marked `#[xdr(signed)]`, if any: at most one, of a
/// struct that is untrusted and is decoded field by field.
fn signed_field(input: &syn::DeriveInput, attrs: &InputAttrs) -> Result<Option<usize>> {
    let (fields, is_struct): (Vec<_>, _) = match &input.data {
        syn::Data::Struct(item) => (item.fields.iter().collect(), true),
        syn::Data::Enum(item) => (
            item.variants.iter().flat_map(|v| &v.fields).collect(),
            false,
        ),
        syn::Data::Union(_) => (Vec::new(), false),
    };
    let mut signed = None;
    for (i, field) in fields.into_iter().enumerate() {
        if !FieldAttrs::from_field(field)?.signed {
            continue;
        }
        if !is_struct || !attrs.untrusted || attrs.from_type.is_some() || attrs.via.is_some() {
            err(
                field,
                "`#[xdr(signed)]` goes on a field of a struct that is `#[xdr(untrusted)]` and \
                 has no `from_type` or `via`.",
            )?;
        }
        if signed.replace(i).is_some() {
            err(field, "A struct can have only one `#[xdr(signed)]` field.")?;
        }
    }
    Ok(signed)
}

/// Implements `ReadSignedXDR`: `read_xdr` for TXS only, noting where the field
/// at index `signed` starts and ends.
fn read_signed(
    input: &syn::DeriveInput,
    item: &syn::DataStruct,
    signed: usize,
    krate: &syn::Path,
) -> Result<TokenStream> {
    let ty_ident = &input.ident;
    let (_, ty_generics, where_clause) = input.generics.split_for_impl();
    let generics = modify_for_reader_impl(input.generics.clone());
    let (impl_generics, _, _) = generics.split_for_impl();

    let fields = item
        .fields
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let (name, value) = field_value(field)?;
            Ok(if i == signed {
                quote! {
                    #name {
                        let start = r.position();
                        let value = #value;
                        signed = start..r.position();
                        value
                    }
                }
            } else {
                quote! { #name #value }
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let body = match &item.fields {
        syn::Fields::Named(_) => quote! { { #(#fields),* } },
        syn::Fields::Unnamed(_) => quote! { ( #(#fields),* ) },
        syn::Fields::Unit => quote! {},
    };

    Ok(quote! {
        impl #impl_generics #krate::untrusted::ReadSignedXDR<'_r> for #ty_ident #ty_generics #where_clause {
            fn read_signed(
                r: &mut #krate::txs::buf_reader::BufReader<'_r>,
                _: __xdrs::Permit<Self>,
            ) -> __xdrs::ReadResult<(Self, ::core::ops::Range<usize>)> {
                let signed;
                let value = #ty_ident #body;
                Ok((value, signed))
            }
        }
    })
}

/// The parameter the read methods of an untrusted type add: the permit
/// `Untrusted<Self>`'s `ReadXDR` passes them. Nothing for any other type.
fn permit_param(attrs: &InputAttrs) -> TokenStream {
    if attrs.untrusted {
        quote! { , _: __xdrs::Permit<Self> }
    } else {
        quote! {}
    }
}

fn read_data(
    input: &syn::DeriveInput,
    attrs: &InputAttrs,
    permit: &TokenStream,
) -> Result<TokenStream> {
    if let Some(from_type) = attrs.from_type.as_ref().or(attrs.via.as_ref()) {
        return Ok(read_from_type(input, from_type, permit));
    }

    match &input.data {
        syn::Data::Struct(item) => read_struct(input, item, permit),
        syn::Data::Enum(item) => read_enum(input, item, permit),
        _ => err(input, "Can't derive for this item"),
    }
}

// Target type must impl From<from_type>
fn read_from_type(
    input: &syn::DeriveInput,
    from_type: &syn::Type,
    permit: &TokenStream,
) -> TokenStream {
    let ty_ident = &input.ident;
    let (_, ty_generics, where_clause) = input.generics.split_for_impl();
    let generics = modify_for_reader_impl(input.generics.clone());
    let (impl_generics, _, _) = generics.split_for_impl();

    quote! {
        impl #impl_generics __xdrs::ReadXDR<'_r> for #ty_ident #ty_generics #where_clause {
            fn read_xdr<__R: __xdrs::Reader<'_r>>(r: &mut __R #permit) -> __xdrs::ReadResult<Self> {
                let from_val: #from_type = __xdrs::read_xdr(r)?;
                Ok(::core::convert::Into::into(from_val))
            }
        }
    }
}

fn read_struct(
    input: &syn::DeriveInput,
    item: &syn::DataStruct,
    permit: &TokenStream,
) -> Result<TokenStream> {
    let ty_ident = &input.ident;

    let (_, ty_generics, where_clause) = input.generics.split_for_impl();
    let generics = modify_for_reader_impl(input.generics.clone());
    let (impl_generics, _, _) = generics.split_for_impl();

    let read_fields = read_fields(&item.fields)?;
    let read_in_place = read_struct_in_place(input, item, permit)?;

    Ok(quote! {
        impl #impl_generics __xdrs::ReadXDR<'_r> for #ty_ident #ty_generics #where_clause {
            #[cfg_attr(not(target_arch = "riscv32"), inline(always))]
            fn read_xdr<__R: __xdrs::Reader<'_r>>(r: &mut __R #permit) -> __xdrs::ReadResult<Self> {
                Ok(#ty_ident #read_fields)
            }

            #read_in_place
        }
    })
}

/// Generates `read_xdr_in_place` for a struct, decoding each field directly
/// into its place in the destination instead of building the struct first.
///
/// Each field yields a drop guard; an error in a later field drops the
/// earlier ones (guards drop in reverse order), and success forgets them all.
/// Fields decoded through `#[xdr(from = ..)]` or `via` are converted by
/// value and then moved into place. Borrowed fields decode in place like any
/// other, since borrowed types implement `ReadXDR<'_r>` for every lifetime
/// the reader outlives and the impl already bounds `'_r` by each lifetime
/// parameter of the type.
///
/// Returns nothing for unit structs, which have nothing to place, and for
/// `#[repr(packed)]` structs, whose fields may be unaligned; both fall back
/// to the trait's default.
fn read_struct_in_place(
    input: &syn::DeriveInput,
    item: &syn::DataStruct,
    permit: &TokenStream,
) -> Result<TokenStream> {
    if item.fields.is_empty() || is_repr_packed(input) {
        return Ok(quote! {});
    }

    let mut reads = Vec::new();
    let mut guards = Vec::new();

    for (i, field) in item.fields.iter().enumerate() {
        let attrs = FieldAttrs::from_field(field)?;
        attrs.check(field)?;

        let member = match field.ident.as_ref() {
            Some(ident) => quote! { #ident },
            None => {
                let index = syn::Index::from(i);
                quote! { #index }
            }
        };
        let guard = quote::format_ident!("__xdrs_guard_{}", i);
        let place = quote! { &raw mut (*__xdrs_base).#member };

        let read = if let Some(from_type) = attrs.from_type.as_ref().or(attrs.via.as_ref()) {
            quote! {
                let #guard = {
                    let from_value: #from_type = __xdrs::read_xdr(r)?;
                    __xdrs::in_place::write_field(
                        #place,
                        ::core::convert::Into::into(from_value),
                    )
                };
            }
        } else {
            quote! {
                let #guard = __xdrs::in_place::read_field(r, #place)?;
            }
        };

        reads.push(read);
        guards.push(guard);
    }

    // Use a hint: forcing large nested structs to inline can slow the
    // element-decoding loops. Small structs still benefit from inlining.
    Ok(quote! {
        // Allowed for the caller's benefit: downstream crates can't edit
        // generated code.
        #[allow(unsafe_code, clippy::mem_forget)]
        #[cfg_attr(not(target_arch = "riscv32"), inline)]
        fn read_xdr_in_place<'__xdrs_s, __R: __xdrs::Reader<'_r>>(
            r: &mut __R,
            mut __xdrs_slot: __xdrs::Slot<'__xdrs_s, Self>
            #permit
        ) -> __xdrs::ReadResult<__xdrs::Init<'__xdrs_s, Self>> {
            let __xdrs_base: *mut Self = __xdrs_slot.as_mut_ptr();
            // SAFETY: `__xdrs_base` points to the caller's slot, which is
            // valid, aligned and exclusively borrowed for this call. The type
            // is not packed, so every field place is aligned. Fields are
            // written once each, in declaration order; on error the guards
            // drop exactly the fields already written. Once every field is
            // written the value is fully initialized.
            unsafe {
                #(#reads)*
                #(::core::mem::forget(#guards);)*
                Ok(__xdrs_slot.assume_init())
            }
        }
    })
}

fn read_fields(fields: &syn::Fields) -> Result<TokenStream> {
    let read_fields = fields
        .iter()
        .enumerate()
        .map(|(i, f)| read_field(i, f))
        .collect::<Result<Vec<_>>>()?;

    match fields {
        syn::Fields::Named(_) => Ok(quote! { { #(#read_fields),* } }),
        syn::Fields::Unnamed(_) => Ok(quote! { ( #(#read_fields),* ) }),
        syn::Fields::Unit => Ok(quote! {}),
    }
}

fn read_field(_index: usize, field: &syn::Field) -> Result<TokenStream> {
    let (name, value) = field_value(field)?;
    Ok(quote! { #name #value })
}

/// A field's `name:`, empty if it has none, and the expression that reads it
/// from `r`.
fn field_value(field: &syn::Field) -> Result<(TokenStream, TokenStream)> {
    let attrs = FieldAttrs::from_field(field)?;
    attrs.check(field)?;

    let field_spec = if let Some(field_ident) = field.ident.as_ref() {
        quote! { #field_ident: }
    } else {
        quote! {}
    };

    let field_value = if let Some(from_type) = attrs.from_type.as_ref().or(attrs.via.as_ref()) {
        quote! { {
            let from_value: #from_type = __xdrs::read_xdr(r)?;
            ::core::convert::Into::into(from_value)
        } }
    } else {
        quote! {
            __xdrs::read_xdr(r)?
        }
    };

    Ok((field_spec, field_value))
}

fn read_enum(
    input: &syn::DeriveInput,
    item: &syn::DataEnum,
    permit: &TokenStream,
) -> Result<TokenStream> {
    check_enum_repr(input)?;
    check_variants(input, item)?;
    let default_variant = find_default_variant(item);
    let discrim_ty = InputAttrs::from_derive_input(input)?.discriminant_type();

    let ty_ident = &input.ident;
    let (_, ty_generics, where_clause) = input.generics.split_for_impl();
    let generics = modify_for_reader_impl(input.generics.clone());
    let (impl_generics, _, _) = generics.split_for_impl();

    let read_variants: Vec<_> = item
        .variants
        .iter()
        .enumerate()
        .map(|(i, v)| read_variant(i, v, input, &discrim_ty))
        .collect::<Result<Vec<_>>>()?;

    let catch_bad_index = if default_variant.is_none() {
        quote! { _ => Err(__xdrs::ReadError::bad_discriminator(d)) }
    } else {
        quote! {}
    };

    // The switch type decides how the discriminant is read: a bool rejects
    // anything but 0 and 1 before the default arm can absorb it.
    let encoding = discriminant_encoding(input, &quote! { __xdrs::XDRDiscriminant })?;
    let read_discrim = quote! { let d = r.read_discriminant(#encoding)?; };

    Ok(quote! {
        impl #impl_generics __xdrs::ReadXDR<'_r> for #ty_ident #ty_generics #where_clause {
            fn read_xdr<__R: __xdrs::Reader<'_r>>(r: &mut __R #permit) -> __xdrs::ReadResult<Self> {
                #read_discrim

                match d {
                    #(#read_variants)*
                    #catch_bad_index
                }
            }
        }
    })
}

fn read_variant(
    index_u: usize,
    variant: &syn::Variant,
    input: &syn::DeriveInput,
    discrim_ty: &syn::Type,
) -> Result<TokenStream> {
    let index = implicit_discriminant(index_u);
    let is_default = variant_is_default(variant);
    let var_match = if is_default {
        quote! { _ }
    } else if let Some((_, d)) = variant.discriminant.as_ref() {
        // this formulation is needed in case of an explicit discriminant
        // expression like "Enum::Variant as i32"
        quote! { d if d == (#d) }
    } else {
        quote! { #index }
    };
    let ty_ident = &input.ident;
    let var_ident = &variant.ident;
    let read_fields: Vec<_> = variant
        .fields
        .iter()
        .enumerate()
        .map(|(i, field)| {
            if is_default && i == 0 {
                return Ok(quote! {});
            }

            let attrs = FieldAttrs::from_field(field)?;
            attrs.check(field)?;
            let bind = tmp_binding(i);

            if let Some(from_type) = attrs.from_type.as_ref().or(attrs.via.as_ref()) {
                let ty = &field.ty;
                Ok(quote! {
                    let #bind: #from_type = __xdrs::read_xdr(r)?;
                    let #bind: #ty = <_ as ::core::convert::Into<_>>::into(#bind);
                })
            } else {
                let ty = &field.ty;
                Ok(quote! { let #bind: #ty = __xdrs::read_xdr(r)?; })
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let init_fields = init_fields(&variant.fields, is_default, discrim_ty);

    Ok(quote! {
        #var_match => {
            #(#read_fields)*
            Ok(#ty_ident::#var_ident #init_fields)
        }
    })
}

fn init_fields(fields: &syn::Fields, is_default: bool, discrim_ty: &syn::Type) -> TokenStream {
    let init_fields = token_reduce(fields, |i, field| {
        let bind = tmp_binding(i);

        let init_val = if is_default && i == 0 {
            // Field 0 is the discriminant, of the union's switch type
            quote! { <#discrim_ty as __xdrs::XDRDiscriminant>::from_discriminant(d) }
        } else {
            quote! { #bind }
        };

        if let Some(ident) = field.ident.as_ref() {
            quote! { #ident: #init_val, }
        } else {
            quote! { #init_val, }
        }
    });

    match fields {
        syn::Fields::Named(_) => quote! { { #init_fields } },
        syn::Fields::Unnamed(_) => quote! { ( #init_fields ) },
        syn::Fields::Unit => quote! {},
    }
}
