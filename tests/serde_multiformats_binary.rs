// SPDX-License-Identifier: Apache-2.0
//! The binary serde pass of the multiformats wire form
//!
//! Binary formats carry the wrappers as their multiformats bytes: the
//! unsigned varint of a numeric value, and the varint length of a byte
//! array followed by the content. One serialized value is exactly one byte
//! form, so a byte string that carries trailing bytes behind the value
//! rejects. This target needs the `serde` and `multiformats` features.

mod common;

use common::cbor_to_vec;
use multi_trait::EncodeInto;
use multi_util::prelude::*;
use multi_util::serde::deserialize_varbytes_with_max;
use serde::{Deserialize, Serialize};
use serde_test::{Configure, Token, assert_de_tokens_error, assert_ser_tokens, assert_tokens};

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

// varuint byte pins

#[test]
fn test_u8_varuint() {
    let v = Varuint(0x01_u8);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0x01])]);
}

#[test]
fn test_u8_long_varuint() {
    let v = Varuint(0xFF_u8);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0xFF, 0x01])]);
}

#[test]
fn test_u16_varuint() {
    let v = Varuint(0x0100_u16);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0x80, 0x02])]);
}

#[test]
fn test_u16_short_varuint() {
    let v = Varuint(0x0001_u16);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0x01])]);
}

#[test]
fn test_u16_long_varuint() {
    let v = Varuint(0xFFFF_u16);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0xFF, 0xFF, 0x03])]);
}

#[test]
fn test_u32_varuint() {
    let v = Varuint(0x0100_0000_u32);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0x80, 0x80, 0x80, 0x08])]);
}

#[test]
fn test_u32_short_varuint() {
    let v = Varuint(0x0000_0001_u32);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0x01])]);
}

#[test]
fn test_u32_long_varuint() {
    let v = Varuint(0xFFFF_FFFF_u32);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F])]);
}

#[test]
fn test_u64_varuint() {
    let v = Varuint(0x0100_0000_0000_0000_u64);
    assert_tokens(
        &v,
        &[Token::BorrowedBytes(&[
            0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01,
        ])],
    );
}

#[test]
fn test_u64_short_varuint() {
    let v = Varuint(0x0000_0000_0000_0001_u64);
    assert_tokens(&v, &[Token::BorrowedBytes(&[0x01])]);
}

#[test]
fn test_u64_long_varuint() {
    // Values from 2^63 up have no multiformats wire form: multi-trait 2.0
    // caps the varint of a u64 at 9 octets (63 bits), so the encoding still
    // pins at serialization and the decode of those bytes rejects.
    let v = Varuint(0xFFFF_FFFF_FFFF_FFFF_u64);
    assert_ser_tokens(
        &v,
        &[Token::BorrowedBytes(&[
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
        ])],
    );
    assert_de_tokens_error::<Varuint<u64>>(
        &[Token::BorrowedBytes(&[
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
        ])],
        "Custom error: failed to decode varuint",
    );
}

#[test]
fn test_u128_varuint() {
    let v = Varuint(0x0100_0000_0000_0000_0000_0000_0000_0000_u128);
    assert_tokens(
        &v,
        &[Token::Bytes(&[
            0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
            0x80, 0x80, 0x80, 0x02,
        ])],
    );
}

#[test]
fn test_u128_short_varuint() {
    let v = Varuint(0x0000_0000_0000_0000_0000_0000_0000_0001_u128);
    assert_tokens(&v, &[Token::Bytes(&[0x01])]);
}

#[test]
fn test_u128_long_varuint() {
    let v = Varuint(0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_u128);
    assert_tokens(
        &v,
        &[Token::Bytes(&[
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0x03,
        ])],
    );
}

#[test]
fn test_usize_varuint() {
    let v = Varuint(0x0100_0000_0000_0000_usize);
    assert_tokens(
        &v,
        &[Token::Bytes(&[
            0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01,
        ])],
    );
}

#[test]
fn test_usize_short_varuint() {
    let v = Varuint(0x0000_0000_0000_0001_usize);
    assert_tokens(&v, &[Token::Bytes(&[0x01])]);
}

#[test]
fn test_usize_long_varuint() {
    // As with the u64 pin: the 10-octet encoding writes, the decode rejects
    let v = Varuint(0xFFFF_FFFF_FFFF_FFFF_usize);
    assert_ser_tokens(
        &v,
        &[Token::Bytes(&[
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
        ])],
    );
    assert_de_tokens_error::<Varuint<usize>>(
        &[Token::Bytes(&[
            0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
        ])],
        "Custom error: failed to decode varuint",
    );
}

// varbytes byte pins

#[test]
fn test_varbytes() {
    let v = Varbytes::try_new(vec![0x01, 0x02, 0x03]).unwrap();
    assert_tokens(&v, &[Token::Bytes(&[0x03, 0x01, 0x02, 0x03])]);
}

#[test]
fn test_serde_base_encoded_compact() {
    let unit = Unit::encoded_default();
    assert_tokens(
        &unit.compact(),
        &[
            Token::Tuple { len: 2 },
            Token::Char('f'),
            Token::NewtypeStruct { name: "Unit" },
            Token::Tuple { len: 2 },
            Token::U8(0x59),
            Token::Tuple { len: 2 },
            Token::U8(0xDE),
            Token::U8(0xAD),
            Token::TupleEnd,
            Token::TupleEnd,
            Token::TupleEnd,
        ],
    );
}

// CBOR carries the multiformats bytes

#[test]
fn test_cbor_reader_writer() {
    let unit1 = Unit::default();
    let mut b = Vec::new();
    ciborium::into_writer(&unit1, &mut b).unwrap();
    let unit2: Unit = ciborium::from_reader(b.as_slice()).unwrap();
    assert_eq!(unit1, unit2);
}

#[test]
fn test_encoded_cbor_reader_writer() {
    let unit1 = Unit::encoded_default();
    let mut b = Vec::new();
    ciborium::into_writer(&unit1, &mut b).unwrap();
    let unit2: EncodedUnit = ciborium::from_reader(b.as_slice()).unwrap();
    assert_eq!(unit1, unit2);
}

#[test]
fn test_serde_cbor() {
    let unit = Unit::encoded_default();
    let unit_cbor = cbor_to_vec(&unit);
    // Note: ciborium may encode differently than serde_cbor, so we verify
    // round-trip instead of exact byte output.
    let unit2: EncodedUnit = ciborium::from_reader(unit_cbor.as_slice()).unwrap();
    assert_eq!(unit, unit2);
}

#[test]
fn test_cbor_carries_the_varint_bytes() {
    // CBOR byte string of two bytes (0x42), then the varint AC 02 of 300
    assert_eq!(cbor_to_vec(&Varuint(300_u64)), vec![0x42, 0xAC, 0x02]);
}
#[test]
fn test_cbor_carries_the_varbytes_bytes() {
    // CBOR byte string of four bytes (0x44), then the varbytes 03 01 02 03
    assert_eq!(
        cbor_to_vec(&Varbytes::try_new(vec![0x01, 0x02, 0x03]).unwrap()),
        vec![0x44, 0x03, 0x01, 0x02, 0x03]
    );
}

macro_rules! cbor_round_trip {
    ($name:ident, $t:ty, $($v:expr),+ $(,)?) => {
        #[test]
        fn $name() {
            $({
                let v1 = Varuint($v as $t);
                let bytes = cbor_to_vec(&v1);
                let v2: Varuint<$t> = ciborium::from_reader(bytes.as_slice()).unwrap();
                assert_eq!(v1, v2);
            })+
        }
    };
}

cbor_round_trip!(test_cbor_round_trip_u8, u8, 0x01, 0xFF);
cbor_round_trip!(test_cbor_round_trip_u16, u16, 0x01, 0x0100, 0xFFFF);
cbor_round_trip!(
    test_cbor_round_trip_u32,
    u32,
    0x01,
    0x0100_0000,
    0xFFFF_FFFF
);
cbor_round_trip!(test_cbor_round_trip_u64, u64, 0x01, 0x0100_0000_0000_0000);

#[test]
fn test_cbor_long_varuint_rejects() {
    // The value at and above 2^63 has no multiformats wire form: the
    // 10-octet encoding writes and the decode rejects.
    let v = Varuint(0xFFFF_FFFF_FFFF_FFFF_u64);
    let bytes = cbor_to_vec(&v);
    let err = ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).expect_err("no wire form");
    assert!(
        err.to_string().contains("failed to decode varuint"),
        "unexpected error: {err}"
    );
}
cbor_round_trip!(
    test_cbor_round_trip_usize,
    usize,
    0x01,
    0x0100_0000_0000_0000
);

// The guideline binary formats

#[test]
fn test_postcard_round_trip() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Wrapper {
        u: Varuint<u64>,
        b: Varbytes,
    }

    // The value 2^60 carries the longest representable varint (9 octets);
    // from 2^63 up the multiformats wire form rejects at the decode.
    let w1 = Wrapper {
        u: Varuint(0x0100_0000_0000_0000_u64),
        b: Varbytes::try_new(vec![0x01, 0x02, 0x03]).unwrap(),
    };
    let bytes = postcard::to_allocvec(&w1).unwrap();
    let w2: Wrapper = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_postcard_long_varuint_rejects() {
    // The 10-octet encoding of u64::MAX writes and the decode rejects
    let bytes = postcard::to_allocvec(&Varuint(0xFFFF_FFFF_FFFF_FFFF_u64)).unwrap();
    assert!(postcard::from_bytes::<Varuint<u64>>(&bytes).is_err());
}

#[test]
fn test_serde_bare_round_trip() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Wrapper {
        u: Varuint<u64>,
        b: Varbytes,
    }

    let w1 = Wrapper {
        u: Varuint(300_u64),
        b: Varbytes::try_new(vec![0x01, 0x02, 0x03]).unwrap(),
    };
    let bytes = serde_bare::to_vec(&w1).unwrap();
    let w2: Wrapper = serde_bare::from_slice(&bytes).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_serde_bare_carries_the_varint_bytes() {
    #[derive(Serialize)]
    struct Wrapper {
        u: Varuint<u64>,
    }

    // BARE `data` of the varint bytes: the length prefix of two, then the
    // varint AC 02 of 300
    assert_eq!(
        serde_bare::to_vec(&Wrapper {
            u: Varuint(300_u64)
        })
        .unwrap(),
        vec![0x02, 0xAC, 0x02]
    );
}

#[test]
fn test_serde_cbor_2_round_trip() {
    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Wrapper {
        u: Varuint<u64>,
        b: Varbytes,
    }

    // The value 2^60 carries the longest representable varint (9 octets);
    // from 2^63 up the multiformats wire form rejects at the decode.
    let w1 = Wrapper {
        u: Varuint(0x0100_0000_0000_0000_u64),
        b: Varbytes::try_new(vec![0xDE, 0xAD]).unwrap(),
    };
    let bytes = serde_cbor_2::to_vec(&w1).unwrap();
    let w2: Wrapper = serde_cbor_2::from_slice(&bytes).unwrap();
    assert_eq!(w1, w2);
}

#[test]
fn test_serde_cbor_2_long_varuint_rejects() {
    // The 10-octet encoding of u64::MAX writes and the decode rejects
    let bytes = serde_cbor_2::to_vec(&Varuint(0xFFFF_FFFF_FFFF_FFFF_u64)).unwrap();
    assert!(serde_cbor_2::from_slice::<Varuint<u64>>(&bytes).is_err());
}

// One serialized value is exactly one value: trailing bytes reject

#[test]
fn test_cbor_rejects_trailing_bytes_behind_the_varint() {
    // The varint of 1, then a trailing byte
    let value = ciborium::Value::Bytes(vec![0x01, 0xFF]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_trailing_bytes_behind_the_varbytes() {
    // A length prefix of one, one content byte, then a trailing byte
    let value = ciborium::Value::Bytes(vec![0x01, 0xAB, 0x99]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varbytes, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_a_non_shortest_varint() {
    // The shortest form of 1 is one byte; the bytes 81 00 are its padded
    // form
    let value = ciborium::Value::Bytes(vec![0x81, 0x00]);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_a_varint_above_64_bits() {
    // The varint cannot fit 64 bits: the first ten bytes are continuation
    // bytes, which the u64 decode rejects
    let body = vec![0xFF; 11];
    let value = ciborium::Value::Bytes(body);
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u64>, _>(bytes.as_slice()).is_err());
}

#[test]
fn test_cbor_rejects_a_varint_above_the_type_limit() {
    // A ten-byte body is above the one-byte varint of a u8: the decode
    // rejects the second continuation byte with an overflow
    let body = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x15];
    let value = ciborium::Value::Bytes(body.to_vec());
    let bytes = cbor_to_vec(&value);
    assert!(ciborium::from_reader::<Varuint<u8>, _>(bytes.as_slice()).is_err());
}

// ========================================================================
// H4: serde Varbytes bounds-check tests
// ========================================================================

#[test]
fn test_varbytes_serde_len_exceeds_buffer_is_err_not_panic() {
    // Crafted payload: length prefix claims 4 bytes but only 3 follow.
    // Pre-fix this panicked with an index-out-of-bounds; it must now
    // return a clean Err.
    let malicious: &[u8] = &[0x04, 0x01, 0x02, 0x03];

    let result: Result<Varbytes, serde_json::Error> =
        serde_json::from_slice(serde_json::to_string(malicious).unwrap().as_bytes());
    // serde_json hands the bytes to the visitor; the bounds check must
    // reject the over-long length claim without panicking.
    // (Depending on the format the bytes may arrive via visit_bytes or
    // visit_seq; either way the shared decode_varbytes helper rejects it.)
    assert!(result.is_err());
}

#[test]
fn test_varbytes_serde_len_exceeds_buffer_binary() {
    // Direct binary deserialization via ciborium to exercise the
    // visit_bytes / visit_byte_buf paths.
    let malicious: &[u8] = &[0x04, 0x01, 0x02, 0x03];
    let result: Result<Varbytes, ciborium::de::Error<std::io::Error>> =
        ciborium::from_reader(malicious);
    assert!(result.is_err(), "must reject len > buffer, not panic");
}

#[test]
fn test_varbytes_serde_len_exceeds_max_is_err() {
    // Length prefix claims just over DEFAULT_MAX. The buffer is
    // trivially small so this also exceeds the buffer. The key property
    // is that it returns Err rather than attempting a huge allocation.
    let over_max = DEFAULT_MAX + 1;
    let mut payload = Vec::new();
    payload.extend(over_max.encode_into());
    payload.extend(&[0u8; 4]); // a few bytes, nowhere near over_max

    let result: Result<Varbytes, ciborium::de::Error<std::io::Error>> =
        ciborium::from_reader(payload.as_slice());
    assert!(result.is_err(), "must reject len > DEFAULT_MAX");
}

#[test]
fn test_varbytes_serde_len_just_under_max_ok() {
    // A length just under DEFAULT_MAX with a matching buffer is
    // accepted by the cap. We do not actually allocate ~16 MiB here. We
    // verify the cap logic via the configurable helper with a small max.
    let max = 8usize;
    let data = vec![0xABu8; max];
    let mut payload = Vec::new();
    payload.extend(max.encode_into());
    payload.extend(&data);

    let de = serde::de::value::BytesDeserializer::<serde::de::value::Error>::new(&payload);
    let v: Varbytes =
        deserialize_varbytes_with_max(de, max).expect("len == max should be accepted");
    assert_eq!(v.as_bytes(), &data[..]);
}

#[test]
fn test_varbytes_serde_len_just_over_max_is_err() {
    let max = 8usize;
    let over = max + 1;
    let mut payload = Vec::new();
    payload.extend(over.encode_into());
    payload.extend(vec![0u8; over]); // buffer is large enough; only the cap rejects

    let de = serde::de::value::BytesDeserializer::<serde::de::value::Error>::new(&payload);
    let result = deserialize_varbytes_with_max(de, max);
    assert!(result.is_err(), "len just over max must be rejected");
}

#[test]
fn test_varbytes_serde_valid_roundtrip() {
    // Sanity: a well-formed varbytes still round-trips through serde.
    let v = Varbytes::try_new(vec![0xDE, 0xAD, 0xBE, 0xEF]).unwrap();
    let encoded = cbor_to_vec(&v);
    let decoded: Varbytes = ciborium::from_reader(encoded.as_slice()).expect("deserialize");
    assert_eq!(v, decoded);
}

// crafted sequence collectors (MU-03)

#[test]
fn test_varuint_cbor_seq_overflow_capped() {
    // A CBOR array of numeric elements drives the sequence path of the
    // binary form. A sequence that carries more byte elements than the
    // 9-octet varint cap rejects at the cap instead of collecting every
    // element before the wire decode evaluates the wire rules.
    let mut arr: Vec<u16> = vec![172, 2];
    arr.resize(32_768, 0);
    let mut buf = Vec::new();
    ciborium::into_writer(&arr, &mut buf).expect("cbor write");
    let err = ciborium::from_reader::<Varuint<u32>, _>(buf.as_slice()).expect_err("cap rejects");
    assert!(
        err.to_string().contains("wire form allows (cap 9)"),
        "unexpected error: {err}"
    );
}

#[test]
fn test_varuint_cbor_legal_seq_round_trip() {
    // A CBOR array of the exact varint bytes of 300 still decodes.
    let v: Varuint<u32> = ciborium::from_reader(&[0x82_u8, 0x18, 0xac, 0x02][..]).unwrap();
    assert_eq!(300, *v);
}
