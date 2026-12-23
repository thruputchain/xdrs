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

#[cfg(feature = "detailed-errors")]
#[test]
fn infallible_on_the_wire_is_an_error() {
    use core::convert::Infallible;
    use xdrs::serialize::reader::ReadError::InvalidEncoding;

    // Nothing follows the tag: reading an `Infallible` consumes no input.
    let txs = &hex!("00000001");
    assert!(matches!(
        xdrs::txs::decode::<Result<u32, Infallible>>(txs),
        Err(InvalidEncoding(why)) if why.contains("no values")
    ));
    assert!(matches!(
        xdrs::txs::decode::<Option<Infallible>>(txs),
        Err(InvalidEncoding(why)) if why.contains("no values")
    ));
    assert!(matches!(
        xdrs::cxs::decode::<Result<u32, Infallible>>(&hex!("01")),
        Err(InvalidEncoding(why)) if why.contains("no values")
    ));
}
