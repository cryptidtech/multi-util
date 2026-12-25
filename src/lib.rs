// SPDX-License-Identifier: Apache-2.0
//! # multi-util
//!
//! Multiformat utility functions and types.
//!
//! ## Wire forms
//!
//! The wrappers `Varuint` and `VarbytesMax` carry two wire forms. The
//! `multiformats` feature (default) gives the unsigned varint of a numeric
//! value and the length-prefixed varbytes of a byte array. The `vbare`
//! feature gives the sealed VBARE message with the `seal` and `open` of the
//! `VbareValue` trait. With the `serde` feature, a binary format carries
//! the bytes of the one wire form that the build enables, so a build with
//! `serde` takes exactly one of the two form features.
//!
//! ## `no_std` Support
//!
//! This crate supports `no_std` environments with `alloc`. Disable the
//! default features to drop the `std` dependency:
//!
//! ```toml
//! [dependencies]
//! multi-util = { version = "3.0", default-features = false }
//! ```
//!
//! To use serde under `no_std`, enable `serde` with the `multiformats`
//! form:
//!
//! ```toml
//! [dependencies]
//! multi-util = { version = "3.0", default-features = false, features = ["multiformats", "serde"] }
//! ```
#![warn(missing_docs)]
// The dev-dependency chains carry two `syn` majors (2.0 for the vbare,
// zerocopy, and data-encoding macro chains, 3.0 for serde_derive), so the
// clippy cargo lint documents the duplicate instead of widening the lock
// with a forced transitive update; the deny.toml advisory gate keeps the
// same stance.
#![allow(clippy::multiple_crate_versions)]
#![deny(
    unsafe_code,
    trivial_casts,
    trivial_numeric_casts,
    unused_import_braces,
    unused_qualifications
)]
#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(not(feature = "std"))]
extern crate alloc;

/// `BaseEncoded` smart pointer
pub mod base_encoded;
pub use base_encoded::BaseEncoded;

/// `BaseEncoder` trait and impls
pub mod base_encoder;
pub use base_encoder::{Base58Encoder, BaseEncoder, DetectedEncoder, MultibaseEncoder};

/// Base related utility functions / types
pub mod base_util;
pub use base_util::{BaseIter, base_name};

/// `CodecInfo` trait
pub mod codec_info;
pub use codec_info::CodecInfo;

/// `EncodingInfo` trait
pub mod encoding_info;
pub use encoding_info::EncodingInfo;

/// Errors generated from the implementations
pub mod error;
pub use error::Error;

/// The wire forms and the serde traits of the wrappers
pub mod serde;

/// Varbytes type for forcing serde of `Vec<u8>` to/from bytes
pub mod varbytes;
pub use varbytes::{EncodedVarbytes, Varbytes, VarbytesMax};

/// Varunit type for handling serde of numeric types
pub mod varuint;
pub use varuint::{EncodedVaruint, Varuint};

/// one-stop shop for all exported symbols
pub mod prelude {
    pub use super::{
        base_encoded::*, base_encoder::*, base_util::*, codec_info::*, encoding_info::*, error::*,
        varbytes::*, varuint::*,
    };

    /// re-exports
    pub use multi_base::Base;
    pub use multi_codec::Codec;

    /// the sealed VBARE wire form, with the `vbare` feature
    #[cfg(feature = "vbare")]
    pub use super::serde::vbare::{SCHEMA_VERSION, VbareValue, WireError};
}

#[cfg(test)]
mod test {
    use super::prelude::*;

    #[test]
    fn test_base_name() {
        assert_eq!(base_name(Base::Base16Upper), "Base16Upper".to_string());
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Unit([u8; 2]);
    type EncodedUnit = BaseEncoded<Unit>;
    type Base58EncodedUnit = BaseEncoded<Unit, Base58Encoder>;

    impl Unit {
        pub fn encoded_default() -> EncodedUnit {
            EncodedUnit::new(Self::preferred_encoding(), Self::default()).unwrap()
        }

        pub fn base58_encoded_default() -> Base58EncodedUnit {
            Base58EncodedUnit::new(Base::Base58Btc, Self::default()).unwrap()
        }

        pub fn value(&self) -> u8 {
            self.0[0]
        }
    }

    impl Default for Unit {
        fn default() -> Self {
            Self([0x42, 0xAA])
        }
    }

    impl EncodingInfo for Unit {
        fn preferred_encoding() -> Base {
            Base::Base16Lower
        }

        fn encoding(&self) -> Base {
            Base::Base16Lower
        }
    }

    impl AsRef<[u8]> for Unit {
        fn as_ref(&self) -> &[u8] {
            &self.0
        }
    }

    impl<'a> TryFrom<&'a [u8]> for Unit {
        type Error = Error;

        fn try_from(s: &'a [u8]) -> Result<Self, Error> {
            if s.len() < 2 {
                Err(Error::custom("too few items in the vec"))
            } else {
                Ok(Self([s[0], s[1]]))
            }
        }
    }

    impl From<Unit> for Vec<u8> {
        fn from(unit: Unit) -> Self {
            let mut v = Self::default();
            v.extend_from_slice(&unit.0);
            v
        }
    }

    #[test]
    fn test_display() {
        let betu = Unit::encoded_default();
        assert_eq!("f42aa".to_string(), betu.to_string());
    }

    #[test]
    fn test_legacy_display() {
        let betu = Unit::base58_encoded_default();
        assert_eq!("65F".to_string(), betu.to_string());
    }

    #[test]
    fn test_try_from_str() {
        let betu = EncodedUnit::try_from("f42aa").unwrap();
        assert_eq!(Unit::encoded_default(), betu);
    }

    #[test]
    fn test_try_from_base58_str() {
        let betu = Base58EncodedUnit::try_from("65F").unwrap();
        assert_eq!(Unit::base58_encoded_default(), betu);
    }

    #[test]
    fn test_string_round_trip() {
        let betu1 = Unit::encoded_default();
        let s = betu1.to_string();
        let betu2 = EncodedUnit::try_from(s.as_str()).unwrap();
        assert_eq!(betu1, betu2);
    }

    #[test]
    fn test_bytes_round_trip() {
        let betu1 = Unit::encoded_default();
        let s = betu1.to_string();
        let betu2 = EncodedUnit::try_from(s.as_str()).unwrap();
        assert_eq!(betu1, betu2);
    }

    #[test]
    fn test_smart_pointer() {
        let betu = Unit::encoded_default();
        assert_eq!(betu.value(), 0x42);
    }

    #[test]
    fn test_as_ref() {
        let betu = Unit::encoded_default();
        assert_eq!(&[0x42, 0xAA], betu.to_inner().as_ref());
    }
}
