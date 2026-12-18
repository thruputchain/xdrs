//! The code `#[derive(ReadXDR)]` generates passes the lints a strict crate
//! denies. Clippy checks this file with the rest: it fails if the generated
//! code trips one.

#![deny(clippy::mem_forget)]

use xdrs::txs;

#[derive(Debug, PartialEq, Eq, xdrs::ReadXDR, xdrs::WriteXDR)]
struct Key {
    hash: [u8; 32],
    height: i64,
}

#[test]
fn a_struct_derived_under_the_lints_round_trips() {
    let key = Key {
        hash: [7; 32],
        height: 9,
    };
    let bytes = txs::encode(&key).unwrap();
    assert_eq!(txs::decode::<Key>(&bytes).unwrap(), key);
}
