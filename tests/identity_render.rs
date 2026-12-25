// SPDX-License-Identifier: Apache-2.0
//! The construction boundary rejects the pairing that the multibase table
//! cannot represent: the `Identity` base passes bytes through unchanged, so
//! it has no representation for a value whose encoded bytes are not valid
//! UTF-8, and `BaseEncoded::new` returns the structured error instead of
//! letting the later render through `Display` panic (the judge's blocking
//! finding C of plan 0005 phase 3; the fail-first run of these test names
//! is in the audit record).

use multi_util::prelude::*;

#[cfg(all(feature = "serde", feature = "multiformats"))]
use serde_test::{Token, assert_de_tokens_error};

#[test]
fn display_of_an_identity_wrapped_varuint_does_not_panic() {
    // The canonical case from the audit: the varint form of 300 is
    // [0xac, 0x02], which is not valid UTF-8, so the Identity base cannot
    // represent it and the construction rejects with the structured error.
    let err = BaseEncoded::<Varuint<u64>, MultibaseEncoder>::new(
        Base::Identity,
        Varuint::<u64>::try_from(&[0xacu8, 0x02][..]).unwrap(),
    )
    .unwrap_err();
    assert!(matches!(err, BaseEncodedError::IdentityInvalidUtf8));

    // The same value under a representable base constructs, renders, and
    // round-trips through the string decode.
    let wrapped = BaseEncoded::<Varuint<u64>, MultibaseEncoder>::new(
        Base::Base16Lower,
        Varuint::<u64>::try_from(&[0xacu8, 0x02][..]).unwrap(),
    )
    .unwrap();
    assert_eq!(wrapped.to_string(), "fac02");
    let decoded = BaseEncoded::<Varuint<u64>, MultibaseEncoder>::try_from("fac02").unwrap();
    assert_eq!(decoded, wrapped);
}

#[test]
fn representable_identity_and_base58btc_wrappers_still_render() {
    // Identity of UTF-8-representable content renders as the pass-through
    // string; the encoded bytes carry the length-prefixed varbytes form.
    let ascii = BaseEncoded::<Varbytes, MultibaseEncoder>::new(
        Base::Identity,
        Varbytes::try_new(b"hi".to_vec()).unwrap(),
    )
    .unwrap();
    assert_eq!(ascii.to_string(), "\u{0}\u{2}hi");

    // Base58Btc of arbitrary bytes renders unchanged for the naked Base58Btc
    // decoder, and the render round-trips.
    let arbitrary = BaseEncoded::<Varbytes, Base58Encoder>::new(
        Base::Base58Btc,
        Varbytes::try_new(vec![0xac, 0x02]).unwrap(),
    )
    .unwrap();
    let rendered = arbitrary.to_string();
    assert_ne!(rendered, "");
    let decoded = BaseEncoded::<Varbytes, Base58Encoder>::try_from(rendered.as_str()).unwrap();
    assert_eq!(decoded, arbitrary);
}

#[cfg(all(feature = "serde", feature = "multiformats"))]
#[test]
fn binary_deserialize_rejects_the_unrepresentable_identity_pairing() {
    // The binary serde sequence carries the raw bytes of the pairing with
    // no UTF-8 constraint: the base code '\0' (Identity) and the byte
    // string [0xac, 0x02] (the varint form of 300). The visitor builds the
    // pairing through the checking constructor, so the decode rejects with
    // the structured error instead of yielding a wrapper whose render
    // panics.
    assert_de_tokens_error::<BaseEncoded<Varuint<u64>, MultibaseEncoder>>(
        &[
            Token::Seq { len: Some(2) },
            Token::Char('\0'),
            Token::Bytes(&[0xacu8, 0x02]),
            Token::SeqEnd,
        ],
        "the Identity base cannot represent the value: the bytes are not valid UTF-8",
    );
}
