mod common;
use common::*;

#[test]
fn infallible() {
    let val: Result<u32, core::convert::Infallible> = Ok(3);

    let expected = &hex!("0003");
    CXS::check_codec(&val, expected);

    let expected = &hex!("0000000000000003");
    TXS::check_codec(&val, expected);
}

/// A value no `Infallible` can encode is an error, not a panic.
#[test]
fn infallible_on_the_wire_is_an_error() {
    type Never = core::convert::Infallible;

    assert!(xdrs::txs::decode::<Result<u32, Never>>(&hex!("0000000100000000")).is_err());
    assert!(xdrs::cxs::decode::<Result<u32, Never>>(&hex!("0100")).is_err());
    assert!(xdrs::txs::decode::<Option<Never>>(&hex!("00000001")).is_err());
}
