// SPDX-License-Identifier: Apache-2.0
//! The human-readable serde pass of the multiformats wire form
//!
//! Human-readable formats carry a [`crate::BaseEncoded`] value as its
//! multibase string, and accept the multiformats bytes of a wrapper written
//! as a sequence of numbers. TOML and YAML carry the multibase strings; TOML
//! has no byte-string type, so its round trips run on the string form only.
//! This target needs the `serde` and `multiformats` features.

use multi_util::prelude::*;
use serde::{Deserialize, Serialize};
use serde_test::{Configure, Token, assert_tokens};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Unit((u8, [u8; 2]));

type EncodedUnit = BaseEncoded<Unit>;

impl Unit {
    fn encoded_default() -> EncodedUnit {
        EncodedUnit::new(Self::preferred_encoding(), Self::default()).unwrap()
    }
}

impl Default for Unit {
    fn default() -> Self {
        Self((0x59, [0xDE, 0xAD]))
    }
}

impl EncodingInfo for Unit {
    fn preferred_encoding() -> Base {
        Base::Base16Lower
    }

    fn encoding(&self) -> Base {
        Self::preferred_encoding()
    }
}

impl<'a> TryFrom<&'a [u8]> for Unit {
    type Error = Error;

    fn try_from(s: &'a [u8]) -> Result<Self, Error> {
        if s.len() < 3 {
            Err(Error::custom("too few items in the vec"))
        } else {
            Ok(Self((s[0], [s[1], s[2]])))
        }
    }
}

impl From<Unit> for Vec<u8> {
    fn from(unit: Unit) -> Self {
        let mut v: Self = Self::default();
        v.push(unit.0.0);
        v.extend_from_slice(&unit.0.1);
        v
    }
}

// readable tokens

#[test]
fn test_serde_base_encoded_readable() {
    let unit = Unit::encoded_default();
    assert_tokens(&unit.readable(), &[Token::BorrowedStr("f59dead")]);
}

#[test]
fn test_usize_encoded() {
    let v = Varuint::encoded_new(Base::Base16Lower, 0x0100_0000_0000_0000_usize).unwrap();
    assert_tokens(&v.readable(), &[Token::Str("f808080808080808001")]);
}

#[test]
fn test_encoded_varbytes() {
    let v = Varbytes::encoded_new(Base::Base16Lower, vec![0x01, 0x02, 0x03]).unwrap();
    assert_tokens(&v.readable(), &[Token::Str("f03010203")]);
}

// JSON

#[test]
fn test_serde_json() {
    let unit = Unit::encoded_default();
    let unit_s = serde_json::to_string(&unit).unwrap();
    assert_eq!(unit_s, "\"f59dead\"".to_string());
}

#[test]
fn test_json_reader_writer() {
    let unit1 = Unit::default();
    let mut b = Vec::new();
    serde_json::to_writer_pretty(&mut b, &unit1).unwrap();
    let unit2: Unit = serde_json::from_reader(b.as_slice()).unwrap();
    assert_eq!(unit1, unit2);
}

#[test]
fn test_encoded_json_reader_writer() {
    let unit1 = Unit::encoded_default();
    let mut b = Vec::new();
    serde_json::to_writer_pretty(&mut b, &unit1).unwrap();
    let unit2: EncodedUnit = serde_json::from_reader(b.as_slice()).unwrap();
    assert_eq!(unit1, unit2);
}

#[test]
fn test_json_varint_sequence_round_trip() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Wrapper {
        v: Varuint<u64>,
    }

    let w1 = Wrapper {
        v: Varuint(300_u64),
    };
    let json = serde_json::to_string(&w1).unwrap();
    assert_eq!(json, r#"{"v":[172,2]}"#);
    let w2: Wrapper = serde_json::from_str(&json).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_json_accepts_the_varint_sequence() {
    // The varint bytes of 300 written as a JSON sequence of numbers
    let w: Varuint<u64> = serde_json::from_str("[172, 2]").unwrap();
    assert_eq!(w, Varuint(300_u64));
}

// TOML and YAML carry the multibase strings

#[test]
fn test_toml_round_trip() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Wrapper {
        encoded: EncodedUnit,
        varuint: String,
    }

    let w1 = Wrapper {
        encoded: Unit::encoded_default(),
        varuint: "f808080808080808001".to_string(),
    };
    let text = toml::to_string(&w1).unwrap();
    let w2: Wrapper = toml::from_str(&text).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_yaml_round_trip() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Wrapper {
        encoded: EncodedUnit,
    }

    let w1 = Wrapper {
        encoded: Unit::encoded_default(),
    };
    let text = yaml_serde::to_string(&w1).unwrap();
    let w2: Wrapper = yaml_serde::from_str(&text).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_yaml_carries_the_multibase_string() {
    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct Wrapper {
        encoded: EncodedUnit,
    }

    let text = yaml_serde::to_string(&Wrapper {
        encoded: Unit::encoded_default(),
    })
    .unwrap();
    assert!(
        text.contains("f59dead"),
        "the multibase string is in {text}"
    );
}

// crafted sequence collectors (MU-03)

#[test]
fn test_varuint_seq_overflow_capped() {
    // The multiformats wire form of 300 is the varint [0xac, 0x02]. A
    // sequence that carries more byte elements than the 9-octet varint cap
    // rejects at the cap, instead of collecting the whole attacker
    // controlled sequence before the wire decode evaluates the wire rules.
    let mut crafted = String::from("[172,2");
    for _ in 2..32_768 {
        crafted.push_str(",0");
    }
    crafted.push(']');
    let err = serde_json::from_str::<Varuint<u32>>(&crafted).expect_err("cap rejects");
    assert!(
        err.to_string().contains("wire form allows (cap 9)"),
        "unexpected error: {err}"
    );
}

#[test]
fn test_varuint_legal_seq_round_trip() {
    // The exact varint bytes of 300 still decode through the sequence form.
    let v: Varuint<u32> = serde_json::from_str("[172,2]").unwrap();
    assert_eq!(300, *v);
}

#[test]
fn test_varbytes_seq_overflow_capped() {
    // The sequence cap of a `VarbytesMax<1024>` is 1033 byte elements: the
    // 9-octet length prefix maximum plus the 1024 content maximum.
    type Small = multi_util::VarbytesMax<1024>;
    let mut crafted = String::from("[2,170,187");
    for _ in 3..32_768 {
        crafted.push_str(",0");
    }
    crafted.push(']');
    let err = serde_json::from_str::<Small>(&crafted).expect_err("cap rejects");
    assert!(
        err.to_string().contains("wire form allows (cap 1033)"),
        "unexpected error: {err}"
    );
}

#[test]
fn test_varbytes_legal_seq_round_trip() {
    // The exact varbytes wire bytes of [0xaa, 0xbb] still decode through
    // the sequence form.
    let v: multi_util::VarbytesMax<1024> = serde_json::from_str("[2,170,187]").unwrap();
    assert_eq!(vec![0xaa, 0xbb], *v);
}

#[test]
fn test_with_max_seq_overflow_capped() {
    // The caller-supplied maximum carries its own sequence cap: 256 gives
    // 265 byte elements.
    let mut crafted = String::from("[2,170,187");
    for _ in 3..32_768 {
        crafted.push_str(",0");
    }
    crafted.push(']');
    let mut de = serde_json::Deserializer::from_str(&crafted);
    let r = multi_util::serde::deserialize_varbytes_with_max(&mut de, 256);
    let err = r.expect_err("cap rejects");
    assert!(
        err.to_string().contains("wire form allows (cap 265)"),
        "unexpected error: {err}"
    );
}
