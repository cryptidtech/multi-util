// SPDX-License-Identifier: Apache-2.0
//! # Varuint
//!
//! A wrapper type for handling serde serialization of numeric types as varuint
//! bytes.
//!
//! ## Relationship to `multi-trait`
//!
//! [`Varuint<T>`] is a thin newtype that delegates encoding/decoding to the
//! `EncodeInto` and `TryDecodeFrom` implementations that `multi-trait`
//! provides for the integer types themselves. It exists primarily to give
//! numeric values a concrete `EncodingInfo` impl and a serde-friendly
//! representation, not to define a separate varint encoding. In other words,
//! `Varuint` and the integer trait impls in `multi-trait` are two abstraction
//! levels over the same underlying `unsigned-varint` codec.
use crate::{BaseEncoded, EncodingInfo, Error};
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::{fmt, ops};
use multi_base::Base;
use multi_trait::{EncodeInto, TryDecodeFrom};

/// A wrapper type to handle serde of numeric types as varuint bytes
#[derive(Clone, PartialEq, Eq)]
pub struct Varuint<T>(pub T);

/// type alias for a Varuint base encoded to/from string
pub type EncodedVaruint<T> = BaseEncoded<Varuint<T>>;

impl<T> Varuint<T>
where
    T: EncodeInto + Clone + for<'a> TryDecodeFrom<'a>,
{
    /// create a new encoded varuint
    ///
    /// # Errors
    ///
    /// Returns [`crate::error::BaseEncodedError::IdentityInvalidUtf8`] when
    /// the `Identity` base cannot represent the value: the varint bytes of
    /// `t` are not valid UTF-8, so the render of the wrapper would panic.
    pub fn encoded_new(base: Base, t: T) -> Result<EncodedVaruint<T>, Error> {
        BaseEncoded::new(base, Self(t)).map_err(Error::from)
    }

    /// consume self and return inner value
    pub fn to_inner(self) -> T {
        self.0
    }
}

impl<T> Default for Varuint<T>
where
    T: Default,
{
    fn default() -> Self {
        Self(T::default())
    }
}

impl<T> fmt::Debug for Varuint<T>
where
    T: EncodeInto,
{
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self.0.encode_into().as_slice())
    }
}

impl<T> ops::Deref for Varuint<T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> EncodingInfo for Varuint<T> {
    fn preferred_encoding() -> Base {
        Base::Base16Lower
    }

    fn encoding(&self) -> Base {
        Base::Base16Lower
    }
}

impl<T> From<Varuint<T>> for Vec<u8>
where
    T: EncodeInto,
{
    fn from(vu: Varuint<T>) -> Self {
        vu.0.encode_into()
    }
}

impl<'a, T> TryFrom<&'a [u8]> for Varuint<T>
where
    T: TryDecodeFrom<'a>,
{
    type Error = Error;

    fn try_from(s: &'a [u8]) -> Result<Self, Error> {
        let (t, rest) = Self::try_decode_from(s)?;
        // One serialized value is exactly one value, so the byte slice may
        // not carry anything behind the varint. Trailing bytes belong to the
        // value in the next slice, which `TryDecodeFrom` returns to callers
        // that parse a stream.
        if !rest.is_empty() {
            return Err(Error::TrailingData {
                consumed: s.len() - rest.len(),
                remaining: rest.len(),
            });
        }
        Ok(t)
    }
}

impl<'a, T> TryDecodeFrom<'a> for Varuint<T>
where
    T: TryDecodeFrom<'a>,
{
    type Error = Error;

    fn try_decode_from(bytes: &'a [u8]) -> Result<(Self, &'a [u8]), Self::Error> {
        let (t, ptr) =
            T::try_decode_from(bytes).map_err(|_| Error::custom("failed to decode varuint"))?;
        Ok((Self(t), ptr))
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_default() {
        let v = Varuint::<u64>::default();
        assert_eq!(0_u64, *v);
    }

    #[test]
    fn test_to_inner() {
        let v = Varuint(42_u64);
        assert_eq!(42_u64, v.to_inner());
    }

    #[test]
    fn test_default_round_trip() {
        let v1 = Varuint::<u64>::default();
        let v: Vec<u8> = v1.clone().into();
        let v2 = Varuint::<u64>::try_from(v.as_slice()).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn test_encode_decode_round_trip() {
        let v1 = Varuint(42_u64);
        let (v2, _) = Varuint::<u64>::try_decode_from(&v1.encode_into()).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn test_into_tryfrom_round_trip() {
        let v1 = Varuint(42_u64);
        let data: Vec<u8> = v1.clone().into();
        let v2 = Varuint::<u64>::try_from(data.as_slice()).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn test_try_from_rejects_trailing() {
        // The varint bytes of 300 followed by a stray byte: the trailing
        // byte rejects instead of silently dropping.
        let err = Varuint::<u64>::try_from(&[0xAC, 0x02, 0x01][..]).unwrap_err();
        assert!(
            matches!(
                err,
                Error::TrailingData {
                    consumed: 2,
                    remaining: 1
                }
            ),
            "expected TrailingData, got: {err:?}"
        );
    }

    #[test]
    fn test_try_from_accepts_exact() {
        // The exact varint bytes of 300 still decode.
        let v = Varuint::<u64>::try_from(&[0xAC, 0x02][..]).unwrap();
        assert_eq!(300, *v);
    }

    #[test]
    fn test_debug() {
        let v = Varuint(0xed_u64);
        assert_eq!("[237, 1]".to_string(), format!("{v:?}"));
    }
}
