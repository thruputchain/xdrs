//! # _XDRS_ (XDR Serialization)
//!
//! This crate provides:
//!
//! - Traits [`ReadXDR`] and [`WriteXDR`], for converting between Rust values
//!   and the [XDR][RFC-4506] data model.
//!
//! - Trait [`EncodesAs`], for declaring that a type encodes to the same bytes
//!   as some XDR type, so it can be passed where that type is expected.
//!
//! - Type [`Untrusted`] and trait [`Validate`], for values that must be
//!   checked before they are used: a type derived with `#[xdr(untrusted)]`
//!   decodes only as `Untrusted<T>`, which yields the `T` through its one
//!   `Validate` impl, and shows only what its [`Claims`] impl allows before
//!   the check.
//!
//! - Types [`ChunkedBytes`] and [`ChunkedVec`], which encode data held in
//!   separate chunks like one `BytesM` or `VecM`, without first copying the
//!   chunks together.
//!
//! - Traits [`Reader`] and [`Writer`], for converting between the
//!   [XDR][RFC-4506] data model and some serialization format.
//!
//! - Trait [`WriterUnchecked`], an infallible, unsafe counterpart to
//!   [`Writer`] with no runtime checks, for code-size-sensitive targets.
//!
//! - Implementations of [`Reader`] and [`Writer`]:
//!   - [CXS](cxs) ("Compact XDR Serialization")
//!   - [TXS](txs) ("Traditional XDR Serialization")
//!
//! The library is `no_std`, but a few extra things can be
//! enabled with feature `alloc`.
//!
//! ## Features
//!
//! This crate supports several optional features:
//!
//! ### Deserialization options
//!
//! - **`permissive`**: When reading CXS data, don't reject (as is the default)
//!   integers using non-minimal-size encoding.
//!   Also, when reading TXS data, do not reject non-zero padding bytes.
//!   This includes the upper two bytes of a 4-byte wire integer decoded as
//!   `i16` or `u16`, which are treated as padding; in permissive mode these
//!   bytes are allowed to be non-zero and the value is truncated to 16 bits.
//!
//! ### Allocation
//!
//! - **`alloc`**: Enables allocation-based interfaces:
//!   - `Vec<u8>` and `Vec<T>` implementations of [`ReadXDR`] and [`WriteXDR`]
//!   - `String` implementations of [`ReadXDR`] and [`WriteXDR`]
//!   - `BufWriter` types in [`cxs`] and [`txs`] modules
//!     for growable buffers
//!   - `encode()` functions that return owned `Vec<u8>`
//!
//!   **`xdr_common` owned types require `alloc`.** Without the `alloc` feature,
//!   `BytesM<MAX>`, `StringM<MAX>`, and `VecM<T, MAX>` compile but their
//!   `ReadXDR` implementations panic unconditionally at runtime. Do not call
//!   the decode APIs for these types in a no-alloc build.
//!
//! ### Extended types
//!
//! `i128` and `u128` are supported unconditionally as an extension to the
//! XDR specification. They are encoded as two 64-bit integers (high bits and
//! low bits).
//!
//! ### Optional dependencies
//!
//! - **`derive`**: Enables derive macros from the `xdr-derive` crate:
//!   - `#[derive(ReadXDR)]`: Automatically implement [`ReadXDR`]
//!   - `#[derive(WriteXDR)]`: Automatically implement [`WriteXDR`]
//!   - `#[derive(XDR)]`: Automatically implement XDR type representation
//!     traits
//!
//! - **`repr`** (requires `alloc`): Enables the `xdr-repr` crate for XDR
//!   specification representation. Provides types and traits for describing XDR
//!   type definitions.
//!
//! - **`heapless`**: Enables support for types from the `heapless` package.
//!
//! - **`ns`** (implies `repr`): Enables namespace support in `xdr-repr` for
//!   C++-like scoping of XDR definitions.
//!
//! [RFC-4506]: https://datatracker.ietf.org/doc/html/rfc4506

#![no_std]
#![warn(missing_docs)]
#![allow(ambiguous_glob_reexports)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![allow(hidden_glob_reexports)]

#[cfg(target_pointer_width = "16")]
compile_error!("xdrs does not support 16-bit targets");

#[cfg(feature = "alloc")]
extern crate alloc;

// Traits for translating Rust values to and from the XDR data model
pub mod discrim;
pub mod encodes_as;
pub mod read_xdr;
pub mod untrusted;
pub mod write_xdr;

// Variable-length data written from separate chunks
pub mod chunked;

// The abstract interface for serialization formats
pub mod serialize;

// CXS serialization
pub mod cxs;

// TXS serialization
pub mod txs;

pub(crate) mod mu;

pub(crate) mod valid_u32;

pub use chunked::*;
pub use discrim::*;
pub use encodes_as::*;
pub use read_xdr::*;
#[cfg(feature = "alloc")]
pub use untrusted::Received;
#[cfg(feature = "alloc")]
#[doc(hidden)]
pub use untrusted::read_argument;
pub use untrusted::{
    Argument, Claims, Decoded, FromWire, Rejected, Untrusted, Validate, ValidateSigned,
};
pub use write_xdr::*;

pub use serialize::reader::ReadError;
pub use serialize::reader::ReadResult;
pub use serialize::reader::*;

pub use serialize::writer::WriteError;
pub use serialize::writer::WriteResult;
pub use serialize::writer::*;

pub use serialize::writer_unchecked::*;

#[cfg(feature = "repr")]
#[cfg_attr(docsrs, doc(cfg(feature = "repr")))]
pub use xdr_repr;

#[cfg(feature = "derive")]
#[cfg_attr(docsrs, doc(cfg(feature = "derive")))]
pub use xdr_derive::{ConstWriteXDR, ConstXDRSize, ReadXDR, WriteXDR};

#[cfg(all(feature = "derive", feature = "repr"))]
#[cfg_attr(docsrs, doc(cfg(all(feature = "derive", feature = "repr"))))]
pub use xdr_derive::XDR;

mod int128;

pub use xdr_common::*;

#[cfg(feature = "heapless")]
#[cfg_attr(docsrs, doc(cfg(feature = "heapless")))]
mod heapless;
