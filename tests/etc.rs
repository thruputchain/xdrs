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
    use xdrs::serialize::reader::ReadError::BadDiscriminator;

    let txs = &hex!("0000000100000000");
    assert!(matches!(
        xdrs::txs::decode::<Result<u32, Infallible>>(txs),
        Err(BadDiscriminator(0))
    ));
    assert!(matches!(
        xdrs::txs::decode::<Option<Infallible>>(txs),
        Err(BadDiscriminator(0))
    ));
    assert!(matches!(
        xdrs::cxs::decode::<Result<u32, Infallible>>(&hex!("0100")),
        Err(BadDiscriminator(0))
    ));
}
