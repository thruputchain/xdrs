//! Constructor functions for programmatically building XDR specifications.
//!
//! These free functions are shorthand for constructing the types in
//! [`crate::xdr`] — declarations ([`declare_int`], [`declare_string`],
//! [`declare_variable_array`], ...), type specs ([`named_type`],
//! [`struct_type`], [`enum_type`]), definitions ([`struct_def`],
//! [`enum_def`], [`union_def`], [`def_const`]), and whole
//! [`specification`]s. They are used by the `XDR` derive macro's
//! generated code and can be used directly to build specifications by
//! hand.
//!
//! # Panics
//!
//! Constructors that take a name validate it with [`ident`] and panic
//! if it is not a valid XDR identifier.

#[cfg(feature = "ns")]
use crate::xdr::Namespace;
use crate::xdr::{
    CaseSpec, ConstDef, Constant, Declaration, Definition, EnumBody, Ident, Specification,
    StructBody, TypeDef, TypeSpec, UnionBody, Value, validate_xdr_identifier,
};
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

fn values_wire_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Const(ca), Value::Const(cb)) => const_wire_bits(ca) == const_wire_bits(cb),
        _ => a == b,
    }
}

fn const_wire_bits(c: &Constant) -> u32 {
    match *c {
        Constant::Unsigned(n) => n,
        Constant::Signed(n) => n.cast_unsigned(),
    }
}

/// Creates an identifier from a string.
///
/// Validates that `s` conforms to the ASCII identifier shape required by
/// RFC 4506 but does **not** reject reserved keywords (see
/// [`validate_xdr_identifier`] for the full list).  Callers are
/// responsible for avoiding reserved words.
///
/// # Panics
///
/// Panics if `s` is not a valid XDR identifier (ASCII letters, digits,
/// and underscores; must start with a letter or underscore).
///
pub fn ident(s: &str) -> Ident {
    validate_xdr_identifier(s);
    Ident(s.to_string())
}

impl From<u32> for Constant {
    fn from(n: u32) -> Self {
        Self::Unsigned(n)
    }
}

impl From<i32> for Constant {
    fn from(n: i32) -> Self {
        Self::Signed(n)
    }
}

/// Creates an unsigned constant.
pub fn unsigned_constant(n: u32) -> Constant {
    Constant::Unsigned(n)
}

/// Creates a signed constant.
pub fn signed_constant(n: i32) -> Constant {
    Constant::Signed(n)
}

/// Creates an unsigned value.
pub fn unsigned(n: u32) -> Value {
    unsigned_constant(n).into()
}

/// Creates a signed value.
pub fn signed(n: i32) -> Value {
    signed_constant(n).into()
}

impl From<Constant> for Value {
    fn from(c: Constant) -> Self {
        Self::Const(c)
    }
}

impl From<Ident> for Value {
    fn from(i: Ident) -> Self {
        Self::Ident(i)
    }
}

/// Creates a value that references a named constant.
pub fn name_ref(s: &str) -> Value {
    Value::Ident(ident(s))
}

/// Creates a void declaration.
pub fn declare_void() -> Declaration {
    Declaration::Void
}

/// Creates a named type declaration.
pub fn declare_type(s: &str, type_spec: TypeSpec) -> Declaration {
    Declaration::Named {
        name: ident(s),
        ty: type_spec,
    }
}

/// Creates a fixed-length opaque data declaration.
pub fn declare_fixed_opaque(s: &str, size: u32) -> Declaration {
    Declaration::FixedOpaque {
        name: ident(s),
        size: Value::Const(size.into()),
    }
}

/// Creates an unsigned integer declaration.
pub fn declare_unsigned(s: &str) -> Declaration {
    declare_type(s, TypeSpec::Unsigned)
}

/// Creates a signed integer declaration.
pub fn declare_int(s: &str) -> Declaration {
    declare_type(s, TypeSpec::Int)
}

/// Creates a variable-length opaque data declaration.
pub fn declare_variable_opaque(name: &str, max: u32) -> Declaration {
    Declaration::VariableOpaque {
        name: ident(name),
        max: unsigned(max),
    }
}

/// Creates a string declaration.
pub fn declare_string(name: &str, max: u32) -> Declaration {
    Declaration::String {
        name: ident(name),
        max: unsigned(max),
    }
}

/// Creates a fixed-length array declaration.
pub fn declare_fixed_array(name: &str, element_type: TypeSpec, len: u32) -> Declaration {
    Declaration::FixedArray {
        name: ident(name),
        elt_ty: element_type,
        len: unsigned(len),
    }
}

/// Creates a variable-length array declaration.
pub fn declare_variable_array(name: &str, element_type: TypeSpec, max: u32) -> Declaration {
    Declaration::VariableArray {
        name: ident(name),
        elt_ty: element_type,
        max: unsigned(max),
    }
}

/// Creates an optional (pointer) declaration.
pub fn declare_optional(name: &str, optional_type: TypeSpec) -> Declaration {
    Declaration::Optional {
        name: ident(name),
        opt_ty: optional_type,
    }
}

/// Creates a type specification that references a named type.
pub fn named_type(name: &str) -> TypeSpec {
    TypeSpec::Ident(ident(name))
}

/// Creates an inline struct type specification.
///
/// Empty field lists are normalized to contain a single `void` declaration.
pub fn struct_type(fields: Vec<Declaration>) -> TypeSpec {
    TypeSpec::Struct(StructBody::new(fields))
}

/// Creates an inline enum type specification.
pub fn enum_type(variants: Vec<(Ident, Value)>) -> TypeSpec {
    TypeSpec::Enum(EnumBody(variants))
}

/// Creates a struct type definition.
///
/// Empty field lists are normalized to contain a single `void` declaration.
pub fn struct_def(name: &str, fields: Vec<Declaration>) -> TypeDef {
    TypeDef::Struct(ident(name), StructBody::new(fields))
}

/// Creates an enum type definition.
///
/// # Panics
///
/// Panics if any variant value is a [`Constant::Unsigned`] that exceeds
/// `i32::MAX` (2 147 483 647).  XDR enums are signed 32-bit integers per
/// RFC 4506, and this crate's derive macros and runtime codecs enforce the
/// `i32` domain.
pub fn enum_def(name: &str, variants: Vec<(Ident, Value)>) -> TypeDef {
    for (id, val) in &variants {
        if let Value::Const(Constant::Unsigned(n)) = val {
            assert!(
                *n <= i32::MAX as u32,
                "XDR Enum '{}': variant '{}' has unsigned value {} which exceeds \
                 i32::MAX ({}). XDR enums use signed 32-bit integers.",
                name,
                id.0,
                n,
                i32::MAX,
            );
        }
    }
    TypeDef::Enum(ident(name), EnumBody(variants))
}

/// Creates a union type definition.
///
/// # Panics
///
/// Panics if both `case_specs` is empty and `default_decl` is `None`,
/// as XDR unions must have at least one arm.
/// Also panics if any `CaseSpec` has an empty `cases` vector,
/// or if any discriminant value appears more than once across all arms.
///
/// # Symbolic label caveat
///
/// Duplicate detection compares concrete [`Value::Const`] pairs by their
/// 32-bit wire representation and [`Value::Ident`] pairs by name equality.
/// It **cannot** detect that a symbolic label and a numeric literal refer to
/// the same underlying constant (e.g. `case ZERO:` vs `case 0:` when
/// `const ZERO = 0`).  Callers that mix symbolic and literal case values in
/// the same union should verify uniqueness externally.
///
/// # Payload name caveat
///
/// This function does **not** validate that payload declaration names are
/// unique across case arms and the default arm.  If two arms carry a
/// payload field with the same name (e.g., both called `value`), the
/// resulting XDR-IDL contains duplicate member names in the union body,
/// which downstream XDR compilers may reject.  Callers should ensure
/// payload names are distinct.
pub fn union_def(
    name: &str,
    discrim_name: &str,
    discrim_type: TypeSpec,
    case_specs: Vec<CaseSpec>,
    default_decl: Option<Declaration>,
) -> TypeDef {
    assert!(
        !case_specs.is_empty() || default_decl.is_some(),
        "XDR Union: must have at least one case-spec or a default arm"
    );
    assert!(
        case_specs.iter().all(|cs| !cs.cases.is_empty()),
        "XDR Union: every CaseSpec must have at least one discriminant value"
    );
    let mut seen: Vec<&Value> = Vec::new();
    for cs in &case_specs {
        for v in &cs.cases {
            assert!(
                !seen.iter().any(|s| values_wire_equal(s, v)),
                "XDR Union: duplicate discriminant value across case arms"
            );
            seen.push(v);
        }
    }

    TypeDef::Union(
        ident(name),
        UnionBody {
            discriminant_decl: declare_type(discrim_name, discrim_type),
            case_specs,
            default_decl,
        },
    )
}

/// Creates a case specification with a single case.
pub fn single_case_spec(case: &str, decl: Declaration) -> CaseSpec {
    CaseSpec {
        cases: vec![Value::Ident(ident(case))],
        decl,
    }
}

/// Creates a case specification for a single case label, such as one from
/// [`SwitchType::case_label`](crate::SwitchType::case_label).
pub fn case_spec(case: Value, decl: Declaration) -> CaseSpec {
    CaseSpec {
        cases: vec![case],
        decl,
    }
}

/// Creates a constant definition.
pub fn def_const(name: &str, constant: Constant) -> Definition {
    Definition::Const(ConstDef {
        ident: ident(name),
        constant,
    })
}

/// Creates an XDR specification from a list of definitions.
pub fn specification(definitions: Vec<Definition>) -> Specification {
    Specification { definitions }
}

/// Creates a namespace containing an XDR specification.
///
/// *Requires feature `ns`.*
#[cfg(feature = "ns")]
#[cfg_attr(docsrs, doc(cfg(feature = "ns")))]
pub fn namespace(name: &str, spec: Specification) -> Namespace {
    Namespace {
        name: name.to_string(),
        spec,
    }
}

impl From<TypeDef> for Definition {
    fn from(type_def: TypeDef) -> Self {
        Definition::Type(type_def)
    }
}

impl From<ConstDef> for Definition {
    fn from(const_def: ConstDef) -> Self {
        Definition::Const(const_def)
    }
}

impl From<Declaration> for TypeDef {
    fn from(decl: Declaration) -> Self {
        TypeDef::Def(decl)
    }
}

impl From<Declaration> for Definition {
    fn from(decl: Declaration) -> Self {
        Into::<TypeDef>::into(decl).into()
    }
}
