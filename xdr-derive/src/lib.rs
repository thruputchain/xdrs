//! Derive macros for XDR serialization and type representation.
//!
//! This crate provides procedural macros that automatically generate
//! implementations of `ReadXDR`, `WriteXDR`, and `XDR` traits for your Rust
//! types, allowing them to be serialized/deserialized to/from [XDR][RFC-4506]
//! format and to describe their XDR type representation.
//!
//! ## Macros
//!
//! - **`#[derive(ReadXDR)]`**: Automatically implements the `ReadXDR` trait
//!   for structs and enums, enabling deserialization from XDR-encoded data.
//!
//! - **`#[derive(WriteXDR)]`**: Automatically implements the `WriteXDR` trait
//!   for structs and enums, enabling serialization to XDR-encoded data.
//!
//! - **`#[derive(XDR)]`**: Automatically implements the `XDR` and `HasTypeDef`
//!   traits, allowing types to describe their XDR type representation for
//!   generation of specifications.
//!
//! ## Examples
//!
//! ### Serialization and Deserialization
//!
//! ```rust
//! use xdrs::{ReadXDR, WriteXDR, cxs};
//!
//! #[derive(ReadXDR, WriteXDR)]
//! struct Person {
//!     name: Vec<u8>,
//!     age: u32,
//! }
//!
//! let person = Person {
//!     name: b"Alice".to_vec(),
//!     age: 30,
//! };
//!
//! // Serialize
//! let encoded = cxs::encode(&person).unwrap();
//!
//! // Deserialize
//! let decoded: Person = cxs::decode(&encoded).unwrap();
//!
//! assert_eq!(person.name, decoded.name);
//! assert_eq!(person.age, decoded.age);
//! ```
//!
//! ### XDR Type Representation
//!
//! ```rust
//! use xdrs::xdr_repr::XDR;
//!
//! #[derive(xdrs::XDR)]
//! struct Message {
//!     id: u32,
//!     data: [u8; 16],
//! }
//!
//! // Generate XDR specification
//! let xdr_def = Message::def();
//!
//! // The generated XDR specification would be:
//! //
//! //     struct Message {
//! //         unsigned int id;
//! //         opaque data[16];
//! //     };
//! # let _ = xdr_def;
//! ```
//!
//! ### Enums
//!
//! ```rust
//! use xdrs::{ReadXDR, WriteXDR, cxs};
//!
//! #[derive(ReadXDR, WriteXDR, PartialEq, Debug)]
//! #[repr(i32)]
//! enum Status {
//!     Success = 0,
//!     Error { msg: Vec<u8> } = 1,
//! }
//!
//! let status = Status::Success;
//!
//! let encoded = cxs::encode(&status).unwrap();
//! let decoded: Status = cxs::decode(&encoded).unwrap();
//!
//! assert_eq!(status, decoded);
//! ```
//!
//! ## Attributes
//!
//! The derive macros support various attributes for customization.  When
//! deriving `XDR`:
//!
//! - **`#[xdr(name = "XdrName")]`**: Use a different name in the XDR
//!   specification
//! - **`#[xdr(discrim_var = "field_name")]`**: Specify a custom discriminant
//!   field name
//! - **`#[xdr(discriminant = "T")]`**: The union's switch type, which the
//!   encoding derives also use; see [`XDR`](macro@XDR)
//!
//! When deriving `ReadXDR`:
//!
//! - `#[xdr(from_type = "Type")]` - Deserialize to the intermediate type
//!   "Type" before converting into the target type via `Into`.
//! - `#[xdr(via = "Type")]` - Same as above.
//!
//! ### ReadXDR Notes
//!
//! The lifetime name `'_r` is reserved for the generated reader lifetime. Types
//! deriving `ReadXDR` must not declare their own generic lifetime with that
//! name. The type parameter names `__F`, `__W` and `__R` are reserved in the
//! same way for the generated writer and reader methods.
//!
//! When deriving `WriteXDR`:
//!
//! - `#[xdr(into_type = "Type")]` - Convert (via `Into`) a different type before
//!   serializing.
//! - `#[xdr(via = "Type")]` - Same as above.
//!
//! When deriving `ReadXDR`, `WriteXDR`, or `XDR` on an enum, the trailing
//! variant may be marked `#[xdr(default_variant)]` to act as the union's
//! default arm; see the individual derive macros for details.
//!
//! ### Crate path override
//!
//! All three derives accept `#[xdr(crate = "path")]` to override the default
//! `::xdrs` import path (useful when the dependency is renamed or re-exported).
//!
//! [RFC-4506]: https://datatracker.ietf.org/doc/html/rfc4506

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[expect(
    clippy::unreachable,
    reason = "darling's derives expand to `unreachable!`"
)]
mod attrs;
mod generate;
mod generate_const;
mod generate_type;
mod util;

use proc_macro::TokenStream;

/// Derives the `WriteXDR` trait for a struct or enum.
///
/// This macro generates an implementation that serializes the type to XDR format.
/// All field types must implement `WriteXDR`. It also implements
/// `EncodesAs<Self>`, so the type can be passed where an `EncodesAs` bound
/// expects it.
///
/// # Attributes
///
/// - `#[xdr(into_type = "Type")]` - Convert (via `Into`) a different type before
///   serializing.
/// - `#[xdr(via = "Type")]` - Same as above (also implies `from_type`).
/// - `#[xdr(default_variant)]` - On an enum variant: mark it as the union's
///   default arm. The variant must be the trailing variant. Its first field
///   has the union's switch type (`i32` unless `#[xdr(discriminant = "T")]`
///   names another) and stores the wire discriminant, which is emitted
///   verbatim when encoding. An explicit Rust discriminant on the variant
///   never goes on the wire.
/// - `#[xdr(bound(write = "Predicates"))]` - Add where-clause predicates to the
///   generated impls, for a generic type whose fields need them. For example,
///   `#[xdr(bound(write = "Vec<T>: WriteXDR"))]` on `Page<T>` bounds the field
///   type, so `Page<T>` encodes for every `T` whose field type encodes.
/// - `#[xdr(crate = "path::to::xdrs")]` - Override the path to the `xdrs` crate
///   (useful when re-exporting from another crate).
///
/// # Limitations
///
/// - **No recursive types.** XDR encoding is not self-describing; a recursive
///   type will loop at runtime. The macro does not detect or reject recursion.
///   In particular, `#[xdr(into_type = "Self")]` is an infinite loop — the
///   generated impl converts `self` into `Self` (a no-op) and re-enters the
///   same encoder until the stack overflows. The surrogate type must always be
///   a **distinct**, non-recursive type.
/// - **All field types must be serializable.** Every field (or the surrogate
///   type, when using `into_type`/`via`) must independently satisfy `WriteXDR`.
///   The macro copies the input type's generic bounds verbatim — it does **not**
///   infer or propagate trait bounds required by a surrogate type's own generic
///   parameters. For example, `#[xdr(into_type = "VecM<T, 8>")]` on a generic
///   `Wrapper<T>` will not automatically add `T: WriteXDR`; you must supply the
///   bound yourself, on the type or with `#[xdr(bound(write = "..."))]`.
/// - **Default variant discriminant is not validated.** When a default
///   variant is encoded, the writer emits its stored discriminant without
///   checking whether it collides with a concrete variant. Encoding a `Default`
///   with a known discriminant value will produce bytes that the reader decodes
///   as the concrete variant, not as `Default`.
/// - **The type parameter names `__F` and `__W` are reserved.** The generated
///   write methods use them, so a type deriving `WriteXDR` must not declare
///   type parameters with those names.
///
#[proc_macro_derive(WriteXDR, attributes(xdr, xdrs))]
pub fn derive_write_xdr(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);

    generate::write_xdr(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derives the `ReadXDR` trait for a struct or enum.
///
/// This macro generates an implementation that deserializes the type from XDR
/// format. All field types must implement `ReadXDR`.
///
/// # Attributes
///
/// - `#[xdr(from_type = "Type")]` - Deserialize to the intermediate type
///   "Type" before converting into the target type via `Into`.
/// - `#[xdr(via = "Type")]` - Same as above (also implies `into_type`).
/// - `#[xdr(default_variant)]` - On an enum variant (which must be the
///   trailing variant): mark it as the union's default arm. Discriminants that
///   match no other variant decode to this variant, with the wire discriminant
///   stored in its first field, which has the union's switch type (`i32`
///   unless `#[xdr(discriminant = "T")]` names another). Without a default
///   variant, unknown discriminants fail with a decode error.
/// - `#[xdr(bound(read = "Predicates"))]` - Add where-clause predicates to the
///   generated impl, as for `WriteXDR`. The predicates may name the reader
///   lifetime `'_r`, for example `#[xdr(bound(read = "Vec<T>: ReadXDR<'_r>"))]`.
/// - `#[xdr(untrusted)]` - Implement the reader for `xdrs::Untrusted<Self>`
///   instead of `Self`, so the value can be decoded only wrapped, and comes
///   out only through `Untrusted::validate`. It also makes
///   `xdrs::Decoded<Self>` name `Untrusted<Self>`. `WriteXDR` is unaffected.
///   A type that holds this type derives `ReadXDR` only if it holds it as
///   `Untrusted<Self>`.
/// - `#[xdr(signed)]` - On one field of an untrusted struct: give the bytes
///   this field arrived in to the struct's check, `xdrs::ValidateSigned`. A
///   generated handler then takes a sole such argument as `xdrs::Received`.
/// - `#[xdr(crate = "path::to::xdrs")]` - Override the path to the `xdrs` crate
///   (useful when re-exporting from another crate).
///
/// # Limitations
///
/// - **No recursive types.** XDR decoding is not self-describing; a recursive
///   type will loop at runtime. The macro does not detect or reject recursion.
///   In particular, `#[xdr(from_type = "Self")]` is an infinite loop — the
///   generated impl reads a `Self` and converts it into `Self` (a no-op),
///   re-entering the same decoder until the stack overflows. The surrogate type
///   must always be a **distinct**, non-recursive type.
/// - **All field types must be deserializable.** Every field (or the surrogate
///   type, when using `from_type`/`via`) must independently satisfy `ReadXDR`.
///   The macro copies the input type's generic bounds verbatim — it does **not**
///   infer or propagate trait bounds required by a surrogate type's own generic
///   parameters. For example, `#[xdr(from_type = "VecM<T, 8>")]` on a generic
///   `Wrapper<T>` will not automatically add `T: ReadXDR`; you must supply the
///   bound yourself, on the type or with `#[xdr(bound(read = "..."))]`.
/// - **Borrowed fields need a general lifetime implementation.** A custom
///   field type `Borrowed<'a>` must implement `ReadXDR<'r>` whenever `'r: 'a`,
///   just like the built-in borrowed types. Implementing only
///   `ReadXDR<'a> for Borrowed<'a>` does not suffice for in-place decoding:
///   the field's type is fixed behind a mutable pointer, so the compiler
///   cannot shorten the returned value's lifetime at the assignment site.
///   Use `impl<'r: 'a, 'a> ReadXDR<'r> for Borrowed<'a>`.
/// - **The lifetime name `'_r` is reserved.** The generated `ReadXDR` impl uses
///   `'_r` as its reader lifetime. A type deriving `ReadXDR` must not declare a
///   generic lifetime parameter with that same name; choose another name for
///   user-defined lifetimes.
/// - **The type parameter names `__F` and `__R` are reserved.** The generated
///   read methods use them, so a type deriving `ReadXDR` must not declare type
///   parameters with those names.
///
#[proc_macro_derive(ReadXDR, attributes(xdr, xdrs))]
pub fn derive_read_xdr(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);

    generate::read_xdr(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derives the `XDR` and `HasTypeDef` traits.
///
/// This macro generates an implementation that describes the type's XDR
/// representation, enabling automatic generation of XDR specifications.
///
/// # Attributes
///
/// - `#[xdr(name = "XdrName")]` - Use a different name in the XDR
///   specification
/// - `#[xdr(discrim_var = "field_name")]` - Specify a custom discriminant
///   field name
/// - `#[xdr(discriminant = "T")]` - The union's switch type, as for the
///   encoding derives. `T` must implement `xdr_repr::SwitchType`, as `i32`,
///   `u32`, `bool` and any type whose `HasTypeDef` is an enum do. The union
///   is then declared as `switch (T which)`, using `T`'s own type
///   specification, and no `{Name}Type` enum is generated. Each arm is
///   labelled with the value of `T` whose tag is the variant's discriminant:
///   a number for `int` and `unsigned int` (a `u32` tag is reinterpreted, so
///   `4294967295 as u32 as i32` is labelled `4294967295`), `TRUE` or `FALSE`
///   for `bool`, and the member name, from the enum's own definition, for an
///   enum. A variant's `#[xdr(name)]` does not change its label. A fieldless
///   enum with this attribute is described as a union whose arms are all
///   `void`. rustc resolves `T`, so it may be an alias or a type from
///   another crate. Without this attribute, the union is switched on a
///   generated `{Name}Type` enum, with each arm labelled by its variant
///   name.
///
///   `T` must implement `SwitchType` even when the union's only arm is
///   `default:`, so a type that can't switch a union is rejected:
///
///   ```rust,compile_fail
///   #[derive(xdrs::XDR)]
///   #[xdr(discriminant = "i64")]
///   #[repr(i32)]
///   pub enum OnlyDefault {
///       #[xdr(default_variant)]
///       Other(i64),
///   }
///   ```
/// - `#[xdr(default_variant)]` - On an enum variant: mark it as the union's
///   `default:` arm in the generated XDR specification. The variant must be
///   the trailing variant, and its first field has the union's switch type:
///   `i32`, or the type named by `discriminant`. An explicit Rust
///   discriminant on the variant never goes on the wire. The
///   arm is described as `default:` for any switch type: in a `bool` union
///   with only a `TRUE` arm, it is the `FALSE` case.
///
/// All three derive macros (`ReadXDR`, `WriteXDR`, `XDR`) accept:
///
/// - `#[xdr(crate = "path::to::xdrs")]` - Override the path to the `xdrs` crate
///   (useful when re-exporting from another crate).
///
/// # Limitations
///
/// - **Raw identifiers produce invalid XDR IDL.** A field declared as
///   `r#type: u32` emits `r#type` into the schema, which is not a valid XDR
///   identifier. Use `#[xdr(name = "type_field")]` (or a rename that avoids the
///   reserved Rust keyword entirely) to give the field a valid XDR name.
///
/// - **Reference fields support only one indirection layer.** `xdr-repr`
///   implements `HasTypeSpec` for `&T` and `&mut T`, but not for `&&T` or
///   deeper nesting. A struct field of type `&&u32` or `&&bool` compiles for
///   `WriteXDR` (which delegates recursively) but fails to derive `XDR` schema
///   metadata. Flatten the reference to a single `&T` if schema support is
///   needed.
///
/// - **Const-generic monomorphs share the XDR type name.** When a struct
///   contains two fields of the same generic wrapper type with different const
///   bounds — for example `Packet<4>` and `Packet<8>` — the generated XDR
///   schema names both parent fields `Packet`, creating a collision. Define
///   distinct concrete type aliases (`type Packet4 = Packet<4>;`) so each
///   monomorph gets its own XDR name.
///
#[proc_macro_derive(XDR, attributes(xdr, xdrs))]
pub fn derive_xdr(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);

    generate_type::xdr(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derives const-compatible XDR encoding methods for compile-time use.
///
/// Generates four inherent `const fn` methods on the type:
/// - `const_write_cxs<const N: usize>(&self, w: &mut cxs::ConstWriter<N>)`
/// - `const_write_txs<const N: usize>(&self, w: &mut txs::ConstWriter<N>)`
/// - `const_cxs_size(&self) -> usize`
/// - `const_txs_size(&self) -> usize`
///
/// These methods can be used in `const` blocks to encode values at compile time.
/// The size methods allow the buffer size to be derived automatically:
///
/// ```rust,ignore
/// static ENCODED: [u8; MY_VAL.const_txs_size()] = {
///     let mut w = xdrs::txs::ConstWriter::<{ MY_VAL.const_txs_size() }>::new();
///     MY_VAL.const_write_txs(&mut w);
///     w.into_bytes()
/// };
/// ```
///
/// For worst-case size bounds over all values of a type (buffer sizing
/// before a value is known), see `#[derive(ConstXDRSize)]`.
///
/// # Limitations
///
/// - Does not support `#[xdr(into_type)]` or `#[xdr(via)]` attributes on the
///   derive input, struct fields, or enum variant fields. The `via`/`into_type`
///   conversions require `Into::into()` which is not `const fn`.
/// - Supports lifetime and const generics, but not type parameters
/// - Field types may use recursive concrete shapes inline, including `Option<T>`,
///   `Result<T, E>`, `&[T]`, `[T; N]`, `Box<T>`, `VecM<T, MAX>`, `BytesM<MAX>`,
///   `StringM<MAX>`, and tuples, as long as leaf types are concrete and
///   const-encodable
/// - With the `alloc` feature, non-empty `VecM`/`BytesM`/`StringM` values
///   cannot be constructed in const contexts (const heap allocation is not
///   possible), so const encoding of non-empty values of these types is only
///   available in no-`alloc` builds, where they wrap `&'static [T]`
/// - Likewise `Box<T>` values can only be constructed in const contexts in
///   no-`alloc` builds, where `Box::new` is const and the value is inline;
///   with `alloc` the generated methods still compile and run at runtime
/// - A union's default arm writes the wire discriminant stored in its first
///   field as a value of that field's type, under the same rules as any
///   field: a primitive named directly (`i32`, `u32`, `bool`), or a type with
///   its own const methods. So an enum newtype used as the switch type must
///   also derive `ConstWriteXDR`, and an alias of a primitive isn't recognized
///   (see "Generated code hygiene" below)
///
/// # Generated code hygiene
///
/// The generated `const fn` methods are syntax-directed: type recognition uses
/// raw identifiers rather than Rust's resolved types, and generated code emits
/// unqualified names into the call site scope. This means:
///
/// - **Use bare primitive names.** `u32` is recognized; `core::primitive::u32`
///   is not and will be treated as a named leaf type.
/// - **Do not shadow built-in types.** A local `type u8 = MyType;` will cause
///   the opaque byte fast-path to misfire. Similarly, shadowing `str` will
///   confuse string detection.
/// - Length guards use `::core::assert!()` to resist call-site macro shadowing.
/// - **Do not use `__N`-prefixed names in discriminant expressions.** The
///   generated methods introduce a buffer-size const generic with an
///   `__N`-prefixed name; discriminant expressions referencing a same-named
///   constant will resolve to the wrong binding.
/// - **Avoid naming const generics `i`, `arr`, `slice`, or `total`.** The
///   generated array/slice iteration uses these as local bindings, and Rust
///   does not allow a `let` binding to shadow an in-scope const parameter.
/// - **Avoid naming modules `cxs` or `txs` in discriminant paths.** The
///   generated const block imports `use xdrs::cxs; use xdrs::txs;`, which can
///   capture discriminant expressions whose paths start with those segments.
///
/// # Standard library type recognition
///
/// The macro recognizes `Option`, `Result`, `Box`, `PhantomData`, `Infallible`,
/// and the `xdr_common` container types `VecM`, `BytesM`, and `StringM` by their
/// **last path segment** (e.g. both `Option<T>` and `std::option::Option<T>`
/// match). This is a syntactic check — type aliases are not resolved. A field
/// declared as `type MyOpt = Option<Foo>; ..  my_field: MyOpt` will **not** be
/// recognized as an `Option` and will instead be treated as a named leaf whose
/// type must provide its own `const_cxs_size` / `const_write_cxs` / etc. inherent
/// methods (i.e. it must itself derive `ConstWriteXDR` or provide them manually).
/// The same applies to `PhantomData` — if you need a type-alias, wrap it in a
/// newtype and derive `ConstWriteXDR` on the newtype instead.
///
#[proc_macro_derive(ConstWriteXDR, attributes(xdr, xdrs))]
pub fn derive_const_write_xdr(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);

    generate_const::const_write_xdr(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Derives worst-case XDR size bounds as `cxs::ConstMaxSize` and
/// `txs::ConstMaxSize` trait implementations.
///
/// The associated const `MAX_SIZE` is the worst-case encoded size over
/// **all** values of the type — a bound suitable for sizing a buffer before
/// a value is known — or `None` when no usable bound exists:
///
/// ```rust,ignore
/// #[derive(xdrs::ConstXDRSize)]
/// struct Frame {
///     kind: u32,
///     payload: [u8; 32],
/// }
///
/// const BOUND: usize = match <Frame as xdrs::txs::ConstMaxSize>::MAX_SIZE {
///     Some(n) => n,
///     None => panic!("unbounded"),
/// };
/// let buf = [0u8; BOUND];
/// ```
///
/// Every field bounds through the `ConstMaxSize` trait — there is no
/// syntactic type recognition. A field's type participates by implementing
/// the traits: user types derive `ConstXDRSize`; `xdrs` provides impls for
/// primitives, `[u8; N]`, `[T; N]`, references, `Option`, `Result`, tuples
/// (arity ≤ 12), `PhantomData`, `Infallible`, `VecM`/`BytesM`/`StringM`, and
/// (with the `heapless` feature) `heapless::Vec` / `heapless::String`;
/// foreign types can implement the traits manually.
///
/// Bounds fold through by-value layout only; boundedness does not cross
/// pointers. References (`&T`, `&[T]`, `&str`) and the heap-backed
/// element-generic `VecM<T, MAX>` bound to a literal `None` that never names
/// the pointee's bound, which is what makes const-evaluation cycles
/// impossible for recursive types: recursion must pass through indirection,
/// and every indirection bounds to `None`. Recursive types therefore derive
/// cleanly and report `None`.
///
/// Enums bound to the maximum over their variants. All arithmetic is
/// checked: a bound that overflows `usize` (possible on 32-bit targets for
/// `u32::MAX`-bounded containers) reports `None` rather than failing
/// compilation.
///
/// # Limitations
///
/// - Does not support `#[xdr(into_type)]` or `#[xdr(via)]` attributes.
/// - Supports lifetime and const generics, but not type parameters.
/// - Enums require `#[repr(i32)]`, matching the other XDR derives.
/// - Avoid naming modules `cxs` or `txs` in discriminant paths: the
///   generated const block imports `use xdrs::cxs; use xdrs::txs;`.
///
/// All derives accept `#[xdr(crate = "path")]` to override the `::xdrs`
/// import path.
#[proc_macro_derive(ConstXDRSize, attributes(xdr, xdrs))]
pub fn derive_const_xdr_size(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);

    generate_const::const_xdr_size(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
