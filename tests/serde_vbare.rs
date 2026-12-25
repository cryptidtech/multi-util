// SPDX-License-Identifier: Apache-2.0
//! The serde pass of the sealed VBARE wire form
//!
//! Binary serde formats carry the wrappers as their sealed VBARE bytes: the
//! two-byte little-endian schema version, then the BARE body of the value.
//! One sealed message is one value, so an input that carries trailing bytes
//! behind the body, a varint that is not in its shortest form, a varint
//! above 64 bits, a truncated header, or an unknown version rejects.
//! Human-readable formats also accept the sealed bytes written as a
//! sequence. This target needs the `serde` and `vbare` features.

mod common;

use common::cbor_to_vec;
use multi_util::prelude::*;
use multi_util::serde::deserialize_varbytes_with_max;
use serde::{Deserialize, Serialize};
use serde_test::{Configure, Token, assert_tokens};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Wrapper {
    v: Varuint<u64>,
}

// the sealed byte pins

#[test]
fn test_u8_sealed_tokens() {
    // The schema version of two bytes, then the BARE uint of 1
    assert_tokens(
        &Varuint(0x01_u8).compact(),
        &[Token::BorrowedBytes(&[0x01, 0x00, 0x01])],
    );
}

#[test]
fn test_u32_sealed_tokens() {
    assert_tokens(
        &Varuint(0xFFFF_FFFF_u32).compact(),
        &[Token::BorrowedBytes(&[
            0x01, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F,
        ])],
    );
}

#[test]
fn test_u64_sealed_tokens() {
    assert_tokens(
        &Varuint(300_u64).compact(),
        &[Token::BorrowedBytes(&[0x01, 0x00, 0xAC, 0x02])],
    );
}

#[test]
fn test_u64_max_sealed_tokens() {
    assert_tokens(
        &Varuint(0xFFFF_FFFF_FFFF_FFFF_u64).compact(),
        &[Token::BorrowedBytes(&[
            0x01, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
        ])],
    );
}

#[test]
fn test_varbytes_sealed_tokens() {
    assert_tokens(
        &Varbytes::try_new(vec![0x01, 0x02, 0x03]).unwrap().compact(),
        &[Token::BorrowedBytes(&[0x01, 0x00, 0x03, 0x01, 0x02, 0x03])],
    );
}

// CBOR carries the sealed bytes

#[test]
fn test_cbor_carries_the_sealed_bytes() {
    // CBOR byte string of four bytes (0x44), then the sealed message of 300
    assert_eq!(
        cbor_to_vec(&Varuint(300_u64)),
        vec![0x44, 0x01, 0x00, 0xAC, 0x02]
    );
}

#[test]
fn test_cbor_round_trip() {
    let v1 = Wrapper {
        v: Varuint(0xFFFF_FFFF_FFFF_FFFF_u64),
    };
    let bytes = cbor_to_vec(&v1);
    let v2: Wrapper = ciborium::from_reader(bytes.as_slice()).unwrap();
    assert_eq!(v1, v2);
}

#[test]
fn test_cbor_array_of_sealed_bytes() {
    let value = ciborium::Value::Array(vec![
        0x01u8.into(),
        0x00u8.into(),
        0xACu8.into(),
        0x02u8.into(),
    ]);
    let bytes = cbor_to_vec(&value);
    let decoded: Varuint<u64> = ciborium::from_reader(bytes.as_slice()).unwrap();
    assert_eq!(decoded, Varuint(300_u64));
}

#[test]
fn test_cbor_rejects_the_bare_varint() {
    // The varint without the schema version header is truncated input
    let value = ciborium::Value::Bytes(vec![0xAC, 0x02]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_an_unknown_version() {
    let value = ciborium::Value::Bytes(vec![0x02, 0x00, 0xAC, 0x02]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

// the rejection rules of the sealed framing

#[test]
fn test_cbor_rejects_a_non_shortest_varint() {
    // The shortest form of 1 is one byte; the body 81 00 is its padded form
    let value = ciborium::Value::Bytes(vec![0x01, 0x00, 0x81, 0x00]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_a_varint_above_64_bits() {
    // An eleven-byte body cannot fit 64 bits: the tenth byte 0xFF is above
    // the two high bits the last byte of a 64-bit BARE varint may carry
    let body = vec![0xFF; 11];
    let mut sealed = vec![0x01, 0x00];
    sealed.extend(body);
    let value = ciborium::Value::Bytes(sealed);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_trailing_bytes_behind_the_body() {
    // The sealed message of 1, then a trailing byte
    let value = ciborium::Value::Bytes(vec![0x01, 0x00, 0x01, 0xFF]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_a_truncated_header() {
    let value = ciborium::Value::Bytes(vec![0x01]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_the_body_of_an_empty_message() {
    // The header names version 1, but the body is empty
    let value = ciborium::Value::Bytes(vec![0x01, 0x00]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_a_version_of_zero() {
    let value = ciborium::Value::Bytes(vec![0x00, 0x00, 0x01]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

// the guideline binary formats

#[test]
fn test_postcard_round_trip() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Capped {
        v: Varuint<u64>,
        b: Varbytes,
    }

    let w1 = Capped {
        v: Varuint(0xFFFF_FFFF_FFFF_FFFF_u64),
        b: Varbytes::try_new(vec![0x01, 0x02, 0x03]).unwrap(),
    };
    let bytes = postcard::to_stdvec(&w1).unwrap();
    let w2: Capped = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_serde_bare_round_trip() {
    let w1 = Wrapper {
        v: Varuint(300_u64),
    };
    let bytes = serde_bare::to_vec(&w1).unwrap();
    let w2: Wrapper = serde_bare::from_slice(&bytes).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_serde_bare_carries_the_sealed_bytes() {
    // BARE `data` of the sealed message of 300: the length prefix of four,
    // then the version header and the body
    assert_eq!(
        serde_bare::to_vec(&Wrapper {
            v: Varuint(300_u64)
        })
        .unwrap(),
        vec![0x04, 0x01, 0x00, 0xAC, 0x02]
    );
}

#[test]
fn test_serde_cbor_2_round_trip() {
    let w1 = Wrapper {
        v: Varuint(u64::from(0xFFFF_FFFF_u32)),
    };
    let bytes = serde_cbor_2::to_vec(&w1).unwrap();
    let w2: Wrapper = serde_cbor_2::from_slice(&bytes).unwrap();
    assert_eq!(w1, w2);
}

// the varbytes cap on the sealed deserialize side

#[test]
fn test_cbor_varbytes_max_rejects_an_over_cap_length() {
    #[derive(Debug, PartialEq, Deserialize)]
    struct Capped {
        data: VarbytesMax<8>,
    }

    // A cbor map with the sealed message of a nine-byte content, opened
    // with the cap of the field type at eight
    let mut payload = vec![0x01, 0x00, 0x09];
    payload.extend(vec![0u8; 9]);
    let value = ciborium::Value::Map(vec![(
        ciborium::Value::Text("data".to_string()),
        ciborium::Value::Bytes(payload),
    )]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Capped, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_varbytes_max_accepts_an_at_cap_length() {
    #[derive(Debug, PartialEq, Deserialize)]
    struct Capped {
        data: VarbytesMax<8>,
    }

    // A cbor map with the sealed message of an eight-byte content
    let mut payload = vec![0x01, 0x00, 0x08];
    payload.extend(vec![0u8; 8]);
    let value = ciborium::Value::Map(vec![(
        ciborium::Value::Text("data".to_string()),
        ciborium::Value::Bytes(payload),
    )]);
    let bytes = cbor_to_vec(&value);
    let decoded: Capped = ciborium::from_reader(bytes.as_slice()).unwrap();
    assert_eq!(decoded.data.as_bytes().len(), 8);
}

#[test]
fn test_deserialize_varbytes_with_max_of_sealed_bytes() {
    // The sealed message of a two-byte content, with the cap at two
    let payload = vec![0x01, 0x00, 0x02, 0xAB, 0xCD];
    let de = serde::de::value::BytesDeserializer::<serde::de::value::Error>::new(&payload);
    let v: Varbytes = deserialize_varbytes_with_max(de, 2).expect("a len == max message opens");
    assert_eq!(v.as_bytes(), &[0xAB, 0xCD]);
}

#[test]
fn test_deserialize_varbytes_with_max_rejects_an_over_cap_sealed_length() {
    // A sealed message of a three-byte content, with the cap at two
    let payload = vec![0x01, 0x00, 0x03, 0xAB, 0xCD, 0xEF];
    let de = serde::de::value::BytesDeserializer::<serde::de::value::Error>::new(&payload);
    let result = deserialize_varbytes_with_max(de, 2);
    assert!(result.is_err(), "a content above the cap rejects");
}

// human readable

#[test]
fn test_json_round_trip() {
    let w1 = Wrapper {
        v: Varuint(300_u64),
    };
    let json = serde_json::to_string(&w1).unwrap();
    let w2: Wrapper = serde_json::from_str(&json).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_json_accepts_a_sealed_sequence() {
    // The sealed bytes of 300 written as a JSON sequence of numbers
    let w: Varuint<u64> = serde_json::from_str("[1, 0, 172, 2]").unwrap();
    assert_eq!(w, Varuint(300_u64));
}

// crafted sequence collectors (MU-03)

#[test]
fn test_varuint_seq_overflow_capped() {
    // One sealed message is the schema version header of two bytes, then
    // the BARE uint of the value, which encodes at most 10 octets. A
    // sequence that carries more byte elements than the 12-byte cap rejects
    // at the cap, instead of collecting the whole attacker controlled
    // sequence before the wire decode evaluates the wire rules.
    let mut crafted = String::from("[1,0,172,2");
    for _ in 4..32_768 {
        crafted.push_str(",0");
    }
    crafted.push(']');
    let err = serde_json::from_str::<Varuint<u16>>(&crafted).expect_err("cap rejects");
    assert!(
        err.to_string().contains("wire form allows (cap 12)"),
        "unexpected error: {err}"
    );
}

#[test]
fn test_varuint_legal_seq_round_trip() {
    // The exact sealed bytes of 300 still decode through the sequence form.
    let v: Varuint<u32> = serde_json::from_str("[1,0,172,2]").unwrap();
    assert_eq!(300, *v);
}
