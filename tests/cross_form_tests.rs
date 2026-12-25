// SPDX-License-Identifier: Apache-2.0
//! Cross-form tests: one build carries the multiformats varint and varbytes
//! forms and the sealed VBARE forms, and each form keeps its own bytes.
//!
//! This target needs the `multiformats` and `vbare` features. The two forms
//! can share a build only without the `serde` feature, which takes exactly
//! one wire form.
//!
//! The varint bytes of a numeric value come from `Vec::from` (the
//! multiformats form), and the sealed bytes from `seal()` (the VBARE form).
//! The sealed bytes are the varint bytes behind the two-byte schema version
//! header, and the sealed bytes of a varbytes value are its varbytes bytes
//! behind the same header.

use multi_trait::EncodeInto;
use multi_util::prelude::*;

/// Sample values across the numeric types: each varint length and each
/// sealed body that a BARE `uint` carries.
const U64_VALUES: &[u64] = &[
    0,
    1,
    0x7F,
    0x80,
    300,
    0xFFFF,
    0xFFFF_FFFF,
    0x0100_0000_0000_0000,
];

#[test]
fn both_forms_round_trip_in_one_build() {
    for value in U64_VALUES {
        let encoded = Varuint(*value);

        // The varint multiformats form round trips by itself
        let varint = Vec::from(encoded);
        let decoded = Varuint::<u64>::try_from(varint.as_slice()).expect("varint form decodes");
        assert_eq!(*decoded, *value, "the varint form of {value}");

        // The sealed VBARE form round trips by itself
        let sealed = Varuint(*value).seal().expect("seals");
        assert_eq!(
            Varuint::<u64>::open(&sealed).ok(),
            Some(Varuint(*value)),
            "the sealed form of {value}"
        );

        // One value, two forms: the sealed bytes are the varint bytes
        // behind the two-byte schema version header
        assert_eq!(&sealed[2..], &varint[..], "body of {value}");
        assert_eq!(sealed.len(), varint.len() + 2, "length of {value}");
    }
}

#[test]
fn the_sealed_varbytes_body_carries_the_varbytes_bytes() {
    let varbytes = Varbytes::try_new(vec![0xDE, 0xAD, 0xBE, 0xEF]).unwrap();

    let varbytes_bytes: Vec<u8> = varbytes.clone().into();
    let sealed = varbytes.seal().expect("seals");

    // The BARE data body of a varbytes value is its varbytes bytes
    assert_eq!(&sealed[2..], &varbytes_bytes[..]);
    assert_eq!(sealed.len(), varbytes_bytes.len() + 2);

    // The varbytes form and the sealed form carry the same content
    let opened = Varbytes::open(&sealed).unwrap();
    assert_eq!(opened.as_bytes(), varbytes.as_bytes());
    assert_eq!(
        <Varbytes as TryFrom<&[u8]>>::try_from(varbytes_bytes.as_slice()).ok(),
        Some(varbytes),
    );
}

#[test]
fn try_from_rejects_the_sealed_bytes_of_a_small_value() {
    // The sealed form is the two-byte schema version header plus the BARE
    // `uint` body. The one-value multiformats `TryFrom` reads exactly one
    // varint with no trailing input, so the sealed bytes reject as trailing
    // data (the header byte 0x01 reads as the varint one, leaving two
    // trailing bytes). The sequential-parse `TryDecodeFrom` API keeps the
    // stream semantics.
    let sealed = Varuint(0x01_u8).seal().expect("seals");
    assert!(
        matches!(
            Varuint::<u8>::try_from(sealed.as_slice()),
            Err(Error::TrailingData {
                consumed: 1,
                remaining: 2
            })
        ),
        "sealed bytes reject as trailing data"
    );
}

#[test]
fn open_rejects_the_varint_bytes_of_a_small_value() {
    // A sealed message starts with the two-byte schema version header, so a
    // bare varint byte is truncated input, whatever its value
    let varint = 42_u64.encode_into();
    assert!(matches!(
        Varuint::<u64>::open(&varint),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn open_rejects_the_varbytes_bytes() {
    // The varbytes bytes of a one-byte content, opened without the header
    assert!(matches!(
        Varbytes::open(&[0x01, 0xAB]),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn the_forms_disagree_on_the_header_only() {
    // A version header of the bytes the multiformats form reads as a
    // two-byte value is still one message short of its body
    assert!(matches!(
        Varuint::<u8>::open(&[0x01, 0x00]),
        Err(WireError::Decode(_))
    ));
}
