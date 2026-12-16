//! Representation of a SunRPC program definition.
//!
//! This module provides types for representing RPC program definitions
//! as specified in [RFC 5531, section 12](https://datatracker.ietf.org/doc/html/rfc5531#section-12).
//!
//! These types are data holders, not validated builders. Callers are
//! responsible for ensuring RFC 5531 structural constraints beyond what
//! the type system enforces — in particular:
//!
//! - Version identifiers and numbers must be unique within a [`Program`].
//! - Procedure identifiers and numbers must be unique within a [`Version`].
//! - [`Arg::name`] is rendered inside a C-style comment in the formatted
//!   output; values containing `*/` will break the comment boundary.

pub use super::xdr::TypeSpec;
use super::xdr::validate_xdr_identifier;
use alloc::string::String;
use alloc::vec::Vec;

/// An identifier in an RPC program definition.
///
/// Validated at construction to contain only ASCII letters, digits,
/// and underscores per RFC 4506 §6.1.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Id(String);

impl Id {
    /// Creates a new identifier from a string.
    ///
    /// # Panics
    ///
    /// Panics if `s` is not a valid XDR identifier (ASCII letters, digits,
    /// and underscores; must start with a letter or underscore).
    pub fn new(s: impl Into<String>) -> Self {
        let s = s.into();
        validate_xdr_identifier(&s);
        Self(s)
    }

    /// Returns a string slice of this identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A constant value in an RPC program definition.
///
/// RFC 4506 unsigned integers are 32-bit, so RPC program, version,
/// and procedure numbers are bounded to `u32`.
#[derive(Debug)]
pub struct Constant(pub u32);

/// An RPC program definition.
///
/// Programs contain one or more versions, each with their own procedures.
#[derive(Debug)]
pub struct Program {
    /// The program identifier.
    pub id: Id,
    /// The program number.
    pub value: Constant,
    /// The versions of this program.
    pub versions: Vec<Version>,
}

/// A version of an RPC program.
///
/// Versions contain a set of procedures that can be called.
#[derive(Debug)]
pub struct Version {
    /// The version identifier.
    pub id: Id,
    /// The version number.
    pub value: Constant,
    /// The procedures in this version.
    pub procedures: Vec<Procedure>,
}

/// A procedure in an RPC program.
///
/// Procedures define the signature of an RPC call, including
/// the return type and argument types.
#[derive(Debug)]
pub struct Procedure {
    /// The procedure identifier.
    pub id: Id,
    /// The procedure number.
    pub value: Constant,
    /// The return type of the procedure, if any.
    pub return_type: Option<TypeSpec>,
    /// The argument types of the procedure.
    pub arg_types: Vec<Arg>,
}

/// An argument to an RPC procedure.
#[derive(Debug)]
pub struct Arg {
    /// The type specification of the argument.
    pub ty: TypeSpec,
    /// The name of the argument.
    pub name: String,
}
