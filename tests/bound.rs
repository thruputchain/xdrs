//! `#[xdr(bound(write = "...", read = "..."))]` adds where-clause predicates
//! to the derived impls, so a generic type can bound its field types rather
//! than its type parameters.

mod common;
use common::*;
use core::marker::PhantomData;
use xdrs::*;

/// A value whose type parameter is only a marker: it encodes as a `u32` for
/// every `T`, including a `T` that does not encode.
#[derive(Debug, PartialEq, Eq)]
struct Tagged<T>(u32, PhantomData<T>);

impl<T> WriteXDR for Tagged<T> {
    fn write_xdr<F, W: Writer<F>>(&self, w: &mut W) -> WriteResult<()> {
        self.0.write_xdr(w)
    }

    unsafe fn write_xdr_unchecked<F, W: WriterUnchecked<F>>(&self, w: &mut W) {
        unsafe { self.0.write_xdr_unchecked(w) }
    }
}

impl<'r, T> ReadXDR<'r> for Tagged<T> {
    fn read_xdr<R: Reader<'r>>(r: &mut R) -> ReadResult<Self> {
        Ok(Tagged(u32::read_xdr(r)?, PhantomData))
    }
}

/// Implements neither `WriteXDR` nor `ReadXDR`.
#[derive(Debug, PartialEq, Eq)]
struct NotEncodable;

#[derive(Debug, PartialEq, Eq, WriteXDR, ReadXDR)]
#[xdr(bound(write = "Tagged<T>: WriteXDR", read = "Tagged<T>: ReadXDR<'_r>"))]
struct Envelope<T> {
    nonce: u32,
    body: Tagged<T>,
}

#[test]
fn a_field_type_bound_lets_a_struct_encode_with_a_parameter_that_does_not() {
    let envelope = Envelope::<NotEncodable> {
        nonce: 1,
        body: Tagged(2, PhantomData),
    };
    TXS::check_codec(&envelope, &hex!("0000000100000002"));
    CXS::check_codec(&envelope, &hex!("0102"));
}

#[derive(Debug, PartialEq, Eq, WriteXDR, ReadXDR)]
#[repr(i32)]
#[xdr(bound(write = "Vec<T>: WriteXDR", read = "Vec<T>: ReadXDR<'_r>"))]
enum Page<T> {
    Empty,
    Items(Vec<T>),
}

#[test]
fn a_union_takes_bounds_on_its_arm_types() {
    TXS::check_codec(&Page::<u32>::Empty, &hex!("00000000"));
    TXS::check_codec(
        &Page::Items(vec![7u32, 8]),
        &hex!("00000001000000020000000700000008"),
    );
}

/// The derived impls name their own generic parameters, so a type's own
/// parameters may use any name, including `R`, `F` and `W`.
#[derive(Debug, PartialEq, Eq, WriteXDR, ReadXDR)]
#[xdr(bound(
    write = "R: WriteXDR, F: WriteXDR, W: WriteXDR",
    read = "R: ReadXDR<'_r>, F: ReadXDR<'_r>, W: ReadXDR<'_r>"
))]
struct Triple<R, F, W> {
    r: R,
    f: F,
    w: W,
}

#[test]
fn type_parameters_may_use_any_name() {
    TXS::check_codec(
        &Triple {
            r: 1u32,
            f: 2u32,
            w: 3u32,
        },
        &hex!("000000010000000200000003"),
    );
}

#[cfg(feature = "repr")]
#[test]
fn the_xdr_definition_derive_accepts_bound() {
    use xdrs::xdr_repr::*;

    #[derive(xdrs::XDR, WriteXDR, ReadXDR)]
    #[xdr(bound(write = "u32: WriteXDR", read = "u32: ReadXDR<'_r>"))]
    struct Plain {
        value: u32,
    }

    let def = Definition::Type(<Plain as HasTypeDef>::type_def()).to_string();
    assert!(def.contains("unsigned int value;"), "{def}");
}
