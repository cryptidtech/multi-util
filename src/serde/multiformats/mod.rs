// SPDX-License-Identifier: Apache-2.0
//! The multiformats wire forms of [`crate::Varuint`] and
//! [`crate::VarbytesMax`]
//!
//! Present only with the `multiformats` feature. The byte forms of the
//! wrappers are the `multi-trait` conversions that live on the types
//! themselves: a [`crate::Varuint`] turns into the unsigned varint of its
//! numeric value with `Vec::from`, and a [`crate::VarbytesMax`] into the
//! varint length of its content followed by the content. Those conversions
//! are the existing wire forms, and their bytes do not change.
//!
//! This module adapts the forms to the binary serde pass. One serialized
//! value is exactly one byte form, so the read helpers here are stricter
//! than the `multi-trait` conversions: they reject an input that carries
//! trailing bytes behind the value with [`Error::TrailingData`], the way the
//! `multi-codec` multiformats form does. Callers parsing a stream that may
//! carry more values behind one value keep using the `TryDecodeFrom` form,
//! which returns the remaining bytes.
//!
//! ```
//! use multi_trait::TryDecodeFrom;
//! use multi_util::prelude::*;
//!
//! // The varint bytes of 300
//! let bytes: Vec<u8> = Varuint(300_u64).into();
//! assert_eq!(bytes, vec![0xAC, 0x02]);
//!
//! // The varbytes bytes of a short payload: the varint length, then the
//! // content
//! let varbytes_bytes: Vec<u8> = Varbytes::try_new(vec![0xAB]).unwrap().into();
//! assert_eq!(varbytes_bytes, vec![0x01, 0xAB]);
//!
//! // The `TryDecodeFrom` form returns the remaining bytes of a stream
//! let (value, rest) = Varuint::<u64>::try_decode_from(&[0x02, 0xFF]).unwrap();
//! assert_eq!(*value, 2);
//! assert_eq!(rest, &[0xFF]);
//! ```

#[cfg(feature = "serde")]
use crate::{Error, VarbytesMax};
#[cfg(feature = "serde")]
use multi_trait::{EncodeInto, TryDecodeFrom};

/// The varint bytes of `value`, exactly as the binary serde form writes them
#[cfg(feature = "serde")]
pub(crate) fn to_wire<T>(value: &T) -> Vec<u8>
where
    T: EncodeInto,
{
    value.encode_into()
}

/// The maximum number of byte elements one serialized varuint carries
///
/// The varint of the value carries at most 9 octets: 7 payload bits per
/// octet give 63 value bits at 9 octets, the family rule of the varuint
/// specification. Every type that carries the multiformats form (`u8`,
/// `u16`, `u32`, `u64`, and `usize`) obeys it, and a varint of more octets
/// rejects at the wire decode.
#[cfg(feature = "serde")]
pub(crate) const VARUINT_SEQ_CAP: usize = 9;

/// The maximum number of byte elements one serialized varbytes of a
/// `max`-capped type carries
///
/// The wire form is the varint of the content length, then the content, so
/// the length prefix itself carries at most 9 octets, the family rule of the
/// varuint specification.
#[cfg(feature = "serde")]
pub(crate) const fn varbytes_seq_cap(max: usize) -> usize {
    max.saturating_add(9)
}

/// The wrapper of one multiformats byte string, exactly as the binary serde
/// form reads it
///
/// # Errors
///
/// Returns [`Error::TrailingData`] for an input that continues after the
/// value, [`Error::Custom`] for a malformed varint, a varint above the range
/// of the type, or a length claim above the remaining buffer or the maximum,
/// and [`Error::InputTooLarge`] or [`Error::InsufficientData`] from the
/// varbytes form of the type.
#[cfg(feature = "serde")]
pub(crate) fn from_wire<'a, T>(bytes: &'a [u8]) -> Result<T, Error>
where
    T: TryDecodeFrom<'a>,
{
    let (t, rest) =
        T::try_decode_from(bytes).map_err(|_| Error::custom("failed to decode varuint"))?;
    if !rest.is_empty() {
        return Err(Error::TrailingData {
            consumed: bytes.len() - rest.len(),
            remaining: rest.len(),
        });
    }
    Ok(t)
}

/// The varbytes bytes of `value`: the varint length of the content, then the
/// content, exactly as the binary serde form writes them
#[cfg(feature = "serde")]
pub(crate) fn varbytes_to_wire<const MAX: usize>(value: &VarbytesMax<MAX>) -> Vec<u8> {
    value.encode_into()
}

/// The content of one length-prefixed varbytes with a caller-supplied
/// maximum decoded size, exactly as the binary serde form reads it
///
/// Every serialized value is exactly one varbytes, so an input that carries
/// trailing bytes behind the content rejects with [`Error::TrailingData`].
///
/// # Errors
///
/// Returns [`Error::TrailingData`] for an input that continues after the
/// content, [`Error::InputTooLarge`] for a length claim above `max`,
/// [`Error::InsufficientData`] for a claim above the remaining buffer, and
/// the `TryDecodeFrom` errors of a malformed length prefix.
#[cfg(feature = "serde")]
pub(crate) fn varbytes_from_wire(bytes: &[u8], max: usize) -> Result<Vec<u8>, Error> {
    let (len, ptr) = usize::try_decode_from(bytes)?;
    if len > max {
        return Err(Error::InputTooLarge { claimed: len, max });
    }
    if len > ptr.len() {
        return Err(Error::InsufficientData {
            expected: len,
            actual: ptr.len(),
        });
    }
    if ptr.len() > len {
        let remaining = ptr.len() - len;
        return Err(Error::TrailingData {
            consumed: bytes.len() - remaining,
            remaining,
        });
    }
    Ok(ptr[..len].to_vec())
}
