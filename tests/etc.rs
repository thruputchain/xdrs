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

    assert!(matches!(
        xdrs::txs::decode::<Result<u32, Infallible>>(&hex!("00000001")),
        Err(BadDiscriminator(0))
    ));
    assert!(matches!(
        xdrs::txs::decode::<Option<Infallible>>(&hex!("00000001")),
        Err(BadDiscriminator(0))
    ));
    assert!(matches!(
        xdrs::cxs::decode::<Result<u32, Infallible>>(&hex!("01")),
        Err(BadDiscriminator(0))
    ));
}

#[test]
fn reading_infallible_consumes_no_input() {
    let mut reader = xdrs::txs::buf_reader::BufReader::new(&[0; 4]);
    assert!(xdrs::read_xdr::<_, core::convert::Infallible>(&mut reader).is_err());
    assert_eq!(reader.position(), 0);
}
