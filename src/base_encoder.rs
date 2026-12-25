// SPDX-License-Identifier: Apache-2.0
use crate::{
    Error, base_name,
    error::{BaseEncodedError, BaseEncoderError},
    prelude::Base,
};
#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec, vec::Vec};

/// a trait for base encoding implementations
pub trait BaseEncoder {
    /// convert a &[u8] to a base encoded value
    fn to_base_encoded(base: Base, b: &[u8]) -> String;

    /// convert a base encoded value to a `Vec<u8>`.
    ///
    /// # Errors
    ///
    /// Returns an error if the input cannot be decoded as a valid base-encoded
    /// value for any of the encoder's supported bases.
    fn from_base_encoded(s: &str) -> Result<Vec<(Base, Vec<u8>)>, Error>;

    /// get the debug string for the given base
    fn debug_string(base: Base) -> String;

    /// get the preferred base encoding for this encoder
    fn preferred_encoding(base: Base) -> Base;
}

/// a multibase encoder implementation for use as the default encoder
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultibaseEncoder {}

impl BaseEncoder for MultibaseEncoder {
    fn to_base_encoded(base: Base, b: &[u8]) -> String {
        // Sealed-boundary invariant: every `BaseEncoded` value reachable
        // through the public API is representable for its base (the
        // `Identity` base with bytes that are not valid UTF-8 has no
        // wrapper): construction (`new`, `from_preferred`) and the checked
        // mutator `try_set_value` reject it, and the type carries no
        // `DerefMut` or `&mut T` path, so the unwrap below cannot fire.
        multi_base::encode(base, b).expect("multibase encoding is valid")
    }
    fn from_base_encoded(s: &str) -> Result<Vec<(Base, Vec<u8>)>, Error> {
        // one multibase string decodes canonically: a body that the base
        // does not write in its shortest form decodes to a different byte
        // value, so a non-canonical string rejects (MU-04)
        Ok(vec![
            multi_base::decode(s, true).map_err(|_| BaseEncodedError::ValueFailed)?,
        ])
    }
    fn debug_string(base: Base) -> String {
        format!("{} ('{}')", base_name(base), base.code())
    }
    fn preferred_encoding(base: Base) -> Base {
        base
    }
}

/// a bare `Base58Btc` encoder implementation for use with legacy CIDs
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Base58Encoder {}

impl BaseEncoder for Base58Encoder {
    fn to_base_encoded(_base: Base, b: &[u8]) -> String {
        Base::Base58Btc
            .encode(b)
            .expect("base58btc encoding is valid")
    }
    fn from_base_encoded(s: &str) -> Result<Vec<(Base, Vec<u8>)>, Error> {
        // try strict Base58Btc decoding
        match Base::Base58Btc.decode(s, true) {
            Ok(v) => Ok(vec![(Base::Base58Btc, v)]),
            Err(e) => Err(BaseEncoderError::Base58(format!("{e:?}")).into()),
        }
    }
    fn debug_string(_base: Base) -> String {
        format!(
            "{} ('{}')",
            base_name(Base::Base58Btc),
            Base::Base58Btc.code()
        )
    }
    fn preferred_encoding(_base: Base) -> Base {
        Base::Base58Btc
    }
}

/// A speculative encoder that tries to detect the correct encoding and decode it.
///
/// Encoding is always done using multibase so this does not support symmetric
/// decode/encode round trips. This is useful for decoding CIDs that might be
/// base58 encoded "legacy" CIDs but also may be multibase encoded CIDs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DetectedEncoder {}

impl BaseEncoder for DetectedEncoder {
    fn to_base_encoded(base: Base, b: &[u8]) -> String {
        // Sealed-boundary invariant: every `BaseEncoded` value reachable
        // through the public API is representable for its base (the
        // `Identity` base with bytes that are not valid UTF-8 has no
        // wrapper): construction (`new`, `from_preferred`) and the checked
        // mutator `try_set_value` reject it, and the type carries no
        // `DerefMut` or `&mut T` path, so the unwrap below cannot fire.
        multi_base::encode(base, b).expect("multibase encoding is valid")
    }
    fn from_base_encoded(s: &str) -> Result<Vec<(Base, Vec<u8>)>, Error> {
        // First try permissive multibase decoding (prefix-based).
        if let Ok((base, data)) = multi_base::decode(s, false) {
            return Ok(vec![(base, data)]);
        }

        // A naked string is the legacy bare Base58Btc form of the multibase
        // table (the shape of a CIDv0 string) and nothing else (MU-05).
        // Decoding it under the first base whose alphabet happens to cover
        // the text fabricated a value with no input-side base declaration,
        // and left legitimate naked Base58Btc strings at the mercy of a
        // neighboring base's first hit.
        Base::Base58Btc.decode(s, true).map_or_else(
            |_| Err(BaseEncodedError::ValueFailed.into()),
            |data| Ok(vec![(Base::Base58Btc, data)]),
        )
    }
    fn debug_string(base: Base) -> String {
        format!("{} ('{}')", base_name(base), base.code())
    }
    fn preferred_encoding(base: Base) -> Base {
        base
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{BaseEncoded, EncodingInfo, Varbytes, Varuint};

    // MU-04

    #[test]
    fn test_multibase_encoder_rejects_non_canonical() {
        // "fAC02" carries a non-canonical Base16Lower body; the permissive
        // decode of the pre-fix code accepted it and degraded the value to
        // the [0x1a] prefix.
        assert!(MultibaseEncoder::from_base_encoded("fAC02").is_err());
    }

    #[test]
    fn test_multibase_encoder_accepts_canonical() {
        let decodings = MultibaseEncoder::from_base_encoded("fac02").expect("canonical");
        assert_eq!(decodings, vec![(Base::Base16Lower, vec![0xac, 0x02])]);
    }

    #[test]
    fn test_base_encoded_try_from_rejects_non_canonical() {
        assert!(BaseEncoded::<Varuint<u64>, MultibaseEncoder>::try_from("fAC02").is_err());
    }

    #[test]
    fn test_base_encoded_try_from_accepts_canonical() {
        let ok = BaseEncoded::<Varuint<u64>, MultibaseEncoder>::try_from("fac02")
            .expect("canonical string decodes");
        assert_eq!(*ok, Varuint(300_u64));
    }

    // MU-05

    #[test]
    fn test_detected_rejects_naked_non_base58btc() {
        // "lQQ" carries no valid multibase prefix and does not strict-decode
        // as Base58Btc ('l' is outside the Base58Btc alphabet). The pre-fix
        // base sweep accepted it under Base64 and fabricated a value.
        assert!(BaseEncoded::<Varuint<u64>, DetectedEncoder>::try_from("lQQ").is_err());
        // "0aa" carries an excluded Base58Btc character; the pre-fix sweep
        // accepted it under Base36Lower.
        assert!(BaseEncoded::<Varbytes, DetectedEncoder>::try_from("0aa").is_err());
    }

    #[test]
    fn test_detected_accepts_naked_base58btc() {
        // "xyz" carries no valid multibase prefix and strict-decodes as
        // Base58Btc, the legacy shape of a CIDv0 string.
        let r = BaseEncoded::<Varbytes, DetectedEncoder>::try_from("xyz")
            .expect("naked base58btc decodes");
        assert_eq!(r.encoding(), Base::Base58Btc);
        assert_eq!(r.to_string(), "zxyz");
    }

    #[test]
    fn test_detected_accepts_prefixed() {
        // The permissive prefix decode of a valid multibase string is
        // unchanged.
        let r = BaseEncoded::<Varuint<u64>, DetectedEncoder>::try_from("fac02")
            .expect("prefixed string decodes");
        assert_eq!(r.encoding(), Base::Base16Lower);
    }
}
