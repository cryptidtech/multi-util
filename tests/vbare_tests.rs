// SPDX-License-Identifier: Apache-2.0
//! The sealed VBARE wire form without serde
//!
//! [`VbareValue`] gives the wrappers `seal` and `open`: the two-byte
//! little-endian schema version, then the BARE body. This target needs the
//! `vbare` feature.

use multi_util::prelude::*;

// the byte pins

#[test]
fn test_seal_u8() {
    assert_eq!(
        Varuint(0x01_u8).seal().expect("seals"),
        vec![0x01, 0x00, 0x01]
    );
}

#[test]
fn test_seal_u8_max() {
    assert_eq!(
        Varuint(0xFF_u8).seal().expect("seals"),
        vec![0x01, 0x00, 0xFF, 0x01]
    );
}

#[test]
fn test_seal_u16() {
    assert_eq!(
        Varuint(300_u16).seal().expect("seals"),
        vec![0x01, 0x00, 0xAC, 0x02]
    );
}

#[test]
fn test_seal_u32() {
    assert_eq!(
        Varuint(0x0100_0000_u32).seal().expect("seals"),
        vec![0x01, 0x00, 0x80, 0x80, 0x80, 0x08]
    );
}

#[test]
fn test_seal_u64_max() {
    assert_eq!(
        Varuint(0xFFFF_FFFF_FFFF_FFFF_u64).seal().expect("seals"),
        vec![
            0x01, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01
        ]
    );
}

#[test]
fn test_seal_usize() {
    assert_eq!(
        Varuint(42_usize).seal().expect("seals"),
        vec![0x01, 0x00, 0x2A]
    );
}

#[test]
fn test_seal_varbytes() {
    assert_eq!(
        Varbytes::try_new(vec![0x01, 0x02, 0x03])
            .unwrap()
            .seal()
            .expect("seals"),
        vec![0x01, 0x00, 0x03, 0x01, 0x02, 0x03]
    );
}

#[test]
fn test_seal_empty_varbytes() {
    assert_eq!(
        Varbytes::try_new(Vec::new())
            .unwrap()
            .seal()
            .expect("seals"),
        vec![0x01, 0x00, 0x00]
    );
}

#[test]
fn test_schema_version_header() {
    // The header is the schema version as a little-endian u16
    assert_eq!(SCHEMA_VERSION, 1);
    assert_eq!(
        &Varuint(300_u64).seal().expect("seals")[..2],
        &SCHEMA_VERSION.to_le_bytes()
    );
}

// seal and open round trips across the numeric types

#[test]
fn test_round_trip() {
    assert_eq!(
        *Varuint::<u8>::open(&Varuint(0xFF_u8).seal().expect("seals")).unwrap(),
        0xFF
    );
    assert_eq!(
        *Varuint::<u16>::open(&Varuint(0xFFFF_u16).seal().expect("seals")).unwrap(),
        0xFFFF
    );
    assert_eq!(
        *Varuint::<u32>::open(&Varuint(0xFFFF_FFFF_u32).seal().expect("seals")).unwrap(),
        0xFFFF_FFFF
    );
    assert_eq!(
        *Varuint::<u64>::open(&Varuint(0x0100_0000_0000_0000_u64).seal().expect("seals")).unwrap(),
        0x0100_0000_0000_0000
    );
    assert_eq!(
        *Varuint::<usize>::open(&Varuint(0x0100_0000_0000_0000_usize).seal().expect("seals"))
            .unwrap(),
        0x0100_0000_0000_0000_usize
    );
}

#[test]
fn test_open_accepts_the_value_of_a_wider_type() {
    // The BARE uint body carries the value, so a narrow seal opens as a
    // wider type
    let sealed = Varuint(200_u8).seal().expect("seals");
    assert_eq!(*Varuint::<u64>::open(&sealed).unwrap(), 200);
}

#[test]
fn test_open_rejects_a_body_above_the_numeric_range() {
    // The sealed body of 300 is above the range of u8
    let sealed = Varuint(300_u64).seal().expect("seals");
    assert!(matches!(
        Varuint::<u8>::open(&sealed),
        Err(WireError::Decode(_))
    ));
}

// the rejection rules of the sealed framing

#[test]
fn test_open_rejects_an_empty_input() {
    assert!(matches!(
        Varuint::<u64>::open(&[]),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_rejects_a_truncated_header() {
    assert!(matches!(
        Varuint::<u64>::open(&[0x01]),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_rejects_an_unknown_version() {
    assert!(matches!(
        Varuint::<u64>::open(&[0x02, 0x00, 0x01]),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_rejects_a_version_of_zero() {
    assert!(matches!(
        Varuint::<u64>::open(&[0x00, 0x00, 0x01]),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_rejects_a_non_shortest_varint() {
    // The shortest form of 1 is one byte; the body 81 00 is its padded form
    assert!(matches!(
        Varuint::<u64>::open(&[0x01, 0x00, 0x81, 0x00]),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_rejects_a_varint_above_64_bits() {
    // An eleven-byte body cannot fit 64 bits
    let mut sealed = vec![0x01, 0x00];
    sealed.extend(vec![0xFF; 11]);
    assert!(matches!(
        Varuint::<u64>::open(&sealed),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_rejects_trailing_bytes_behind_the_body() {
    assert!(matches!(
        Varuint::<u64>::open(&[0x01, 0x00, 0x01, 0xFF]),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_accepts_the_full_u64_range() {
    // The ten-byte body of the u64 maximum is legal
    assert_eq!(
        *Varuint::<u64>::open(&Varuint(0xFFFF_FFFF_FFFF_FFFF_u64).seal().expect("seals")).unwrap(),
        0xFFFF_FFFF_FFFF_FFFF
    );
}

// the varbytes cap on the open side

#[test]
fn test_open_varbytes_round_trip() {
    let vb = Varbytes::try_new(vec![0xDE, 0xAD, 0xBE, 0xEF]).unwrap();
    let opened = Varbytes::open(&vb.seal().expect("seals")).unwrap();
    assert_eq!(opened.as_bytes(), &[0xDE, 0xAD, 0xBE, 0xEF]);
}

#[test]
fn test_open_varbytes_max_rejects_an_over_cap_length() {
    // A sealed message whose BARE data carries five bytes, opened with a
    // cap of four
    let sealed = Varbytes::try_new(vec![0u8; 5])
        .unwrap()
        .seal()
        .expect("seals");
    assert!(matches!(
        VarbytesMax::<4>::open(&sealed),
        Err(WireError::Decode(_))
    ));
}

#[test]
fn test_open_varbytes_max_accepts_an_at_cap_length() {
    let sealed = Varbytes::try_new(vec![0u8; 4])
        .unwrap()
        .seal()
        .expect("seals");
    let opened = VarbytesMax::<4>::open(&sealed).unwrap();
    assert_eq!(opened.as_bytes().len(), 4);
}

#[test]
fn test_open_varbytes_rejects_trailing_bytes() {
    // The sealed message of a one-byte content, then a trailing byte
    let mut trailing = Varbytes::try_new(vec![0xAB])
        .unwrap()
        .seal()
        .expect("seals");
    trailing.push(0x99);
    assert!(matches!(
        Varbytes::open(&trailing),
        Err(WireError::Decode(_))
    ));
}
