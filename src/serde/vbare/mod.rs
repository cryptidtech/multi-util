// SPDX-License-Identifier: Apache-2.0
//! The sealed VBARE wire forms of [`crate::Varuint`] and
//! [`crate::VarbytesMax`]
//!
//! Present only with the `vbare` feature. One sealed message is the schema
//! version of the wrapper as a little-endian `u16` of two bytes, and then
//! the BARE body of the wrapper: a [`crate::Varuint`] carries the BARE
//! `uint` of its numeric value, and a [`crate::VarbytesMax`] the BARE
//! `data` of its content. The [`VbareValue`] trait gives the wrappers their
//! sealed forms: [`seal`](VbareValue::seal) writes the bytes of
//! [`SCHEMA_VERSION`] and the body, and [`open`](VbareValue::open) reads
//! them back.
//!
//! The BARE `uint` body carries a 64-bit value, so the sealed form carries
//! the numeric types `u8`, `u16`, `u32`, `u64`, and `usize`. A `u128` value
//! is above the range of a BARE `uint` and only carries the multiformats
//! form.
//!
//! One sealed message is one value, so `open` rejects an input that carries
//! trailing bytes behind the body, a varint that is not in its shortest
//! form, a varint above 64 bits, a truncated header, or a version the
//! framing does not support.
//!
//! With the `serde` feature, the binary serde form of a wrapper is these
//! sealed bytes.
//!
//! ```
//! use multi_util::prelude::*;
//!
//! let varuint = Varuint(300_u64);
//! let sealed = varuint.seal().expect("the value seals");
//!
//! // The schema version of two bytes, then the BARE `uint` of 300
//! assert_eq!(sealed, vec![0x01, 0x00, 0xAC, 0x02]);
//!
//! let opened = Varuint::<u64>::open(&sealed)?;
//! assert_eq!(*opened, 300);
//! # Ok::<(), WireError>(())
//! ```

use ::vbare::{
    Bytes, DecodeError, DecodeErrorKind, Wire,
    wire::{Data, Uint},
};
use anyhow::anyhow;

mod error;

pub use error::WireError;

use crate::{VarbytesMax, Varuint};

/// The length of the little-endian version header of the sealed framing.
const HEADER_LEN: usize = 2;

/// The newest schema version of the sealed framing of the wrappers
///
/// One sealed message starts with this version as a little-endian `u16` of
/// two bytes. An input that carries a truncated header, version `0`, or any
/// later version rejects.
pub const SCHEMA_VERSION: u16 = 1;

/// The sealed VBARE value of a wrapper.
///
/// The sealed bytes are [`SCHEMA_VERSION`] as a little-endian `u16` of two
/// bytes, and then the BARE body of the value, exactly the bytes
/// [`seal`](Self::seal) writes.
pub trait VbareValue: Sized {
    /// The sealed VBARE bytes of the value.
    ///
    /// # Errors
    ///
    /// Returns a [`WireError`] when the value does not fit the sealed form.
    /// For a sealed [`crate::VarbytesMax`] this cannot happen: every content
    /// is a valid BARE `data` body. For a sealed [`crate::Varuint`] the BARE
    /// `uint` body carries 64 bits, so a value above that range rejects; on
    /// the supported targets, where `usize` is at most 64 bits, every value
    /// of the sealed numeric types fits.
    fn seal(&self) -> Result<Vec<u8>, WireError>;

    /// Opens the sealed VBARE bytes of the value.
    ///
    /// # Errors
    ///
    /// Returns every rejection of the sealed framing: a truncated header, a
    /// version the framing does not support, trailing bytes, a varint that
    /// is not in its shortest form, a varint above 64 bits, a body that
    /// breaks the rules of the wrapper, or a body value outside the range
    /// of the numeric type the wrapper wraps.
    fn open(bytes: &[u8]) -> Result<Self, WireError>;
}

/// The numeric types of the BARE `uint` body of the sealed form
///
/// A sealed [`crate::Varuint`] body is a BARE `uint`, and a BARE `uint`
/// carries a 64-bit value, so the sealed form carries the numeric types
/// `u8`, `u16`, `u32`, `u64`, and `usize`.
pub(crate) trait SealedUint: Sized {
    /// The value as the BARE `uint` carries it, or `None` when the value
    /// does not fit the 64-bit range of the BARE `uint` body.
    fn uint_value(&self) -> Option<u64>;

    /// The value of a BARE `uint`, or `None` when the value is above this
    /// type's range.
    fn from_uint(value: u64) -> Option<Self>;
}

impl SealedUint for u8 {
    fn uint_value(&self) -> Option<u64> {
        Some(u64::from(*self))
    }

    fn from_uint(value: u64) -> Option<Self> {
        Self::try_from(value).ok()
    }
}

impl SealedUint for u16 {
    fn uint_value(&self) -> Option<u64> {
        Some(u64::from(*self))
    }

    fn from_uint(value: u64) -> Option<Self> {
        Self::try_from(value).ok()
    }
}

impl SealedUint for u32 {
    fn uint_value(&self) -> Option<u64> {
        Some(u64::from(*self))
    }

    fn from_uint(value: u64) -> Option<Self> {
        Self::try_from(value).ok()
    }
}

impl SealedUint for u64 {
    fn uint_value(&self) -> Option<u64> {
        Some(*self)
    }

    fn from_uint(value: u64) -> Option<Self> {
        Some(value)
    }
}

impl SealedUint for usize {
    /// Widening without loss: the value carries itself on every supported
    /// target (`usize` is at most 64 bits wide), and a target wider than
    /// 64 bits carries no sealed form, so the value reports `None`.
    fn uint_value(&self) -> Option<u64> {
        u64::try_from(*self).ok()
    }

    fn from_uint(value: u64) -> Option<Self> {
        Self::try_from(value).ok()
    }
}

impl<T> VbareValue for Varuint<T>
where
    T: SealedUint,
{
    fn seal(&self) -> Result<Vec<u8>, WireError> {
        let value = self.0.uint_value().ok_or_else(|| {
            conversion_wire_error(anyhow!(
                "the value is above the 64-bit range of the BARE uint body"
            ))
        })?;
        let mut sealed = Vec::with_capacity(HEADER_LEN + <Uint as Wire>::encoded_len(&value));
        sealed.extend_from_slice(&SCHEMA_VERSION.to_le_bytes());
        <Uint as Wire>::encode(&value, &mut sealed);
        Ok(sealed)
    }

    fn open(bytes: &[u8]) -> Result<Self, WireError> {
        let body = split_header(bytes)?;
        let value = body_value::<Uint>(body)?;
        T::from_uint(value).map(Varuint).ok_or_else(|| {
            conversion_wire_error(anyhow!(
                "uint {value} is above the range of the value's numeric type"
            ))
        })
    }
}

impl<const MAX: usize> VbareValue for VarbytesMax<MAX> {
    fn seal(&self) -> Result<Vec<u8>, WireError> {
        let data = Bytes::copy_from_slice(self.as_bytes());
        let mut sealed = Vec::with_capacity(HEADER_LEN + <Data as Wire>::encoded_len(&data));
        sealed.extend_from_slice(&SCHEMA_VERSION.to_le_bytes());
        <Data as Wire>::encode(&data, &mut sealed);
        Ok(sealed)
    }

    /// Opens the sealed VBARE bytes of a varbytes value.
    ///
    /// The bytes carry the schema version header and the BARE `data` of the
    /// content. A content above the `MAX` of the type rejects, so an opened
    /// [`crate::VarbytesMax`] never holds more than its cap.
    fn open(bytes: &[u8]) -> Result<Self, WireError> {
        open_sealed_data(bytes, MAX).map(Self::new)
    }
}

/// The content of one sealed BARE `data` body with a caller-supplied maximum
/// decoded size.
///
/// This is the open side of the sealed [`crate::Varbytes`] body, with the
/// runtime `max` in the place of the type's own cap. It is the shared
/// bounds-checked decode path of the sealed serde form.
///
/// # Errors
///
/// Returns a [`WireError`] when the framing or the body does not decode, or
/// when the decoded length exceeds `max`.
pub(crate) fn open_sealed_data(bytes: &[u8], max: usize) -> Result<Vec<u8>, WireError> {
    let body = split_header(bytes)?;
    let data = body_value::<Data>(body)?;
    if data.len() > max {
        return Err(conversion_wire_error(anyhow!(
            "decoded length {} exceeds maximum {max}",
            data.len()
        )));
    }
    Ok(data.to_vec())
}

/// The sealed bytes of one wrapper that the binary serde form writes
///
/// # Errors
///
/// Follows [`VbareValue::seal`].
#[cfg(feature = "serde")]
pub(crate) fn to_wire<T>(value: &T) -> Result<Vec<u8>, WireError>
where
    T: VbareValue,
{
    value.seal()
}

/// The wrapper of one sealed byte string, exactly as the binary serde form
/// reads it
#[cfg(feature = "serde")]
pub(crate) fn from_wire<T>(bytes: &[u8]) -> Result<T, WireError>
where
    T: VbareValue,
{
    T::open(bytes)
}

/// The sealed bytes of one varbytes value that the binary serde form writes
///
/// # Errors
///
/// Follows [`VbareValue::seal`]; the sealed framing of a varbytes value
/// cannot fail.
#[cfg(feature = "serde")]
pub(crate) fn varbytes_to_wire<const MAX: usize>(
    value: &VarbytesMax<MAX>,
) -> Result<Vec<u8>, WireError> {
    value.seal()
}

/// The content of one varbytes value with a caller-supplied maximum decoded
/// size, exactly as the binary serde form reads it
#[cfg(feature = "serde")]
pub(crate) fn varbytes_from_wire(bytes: &[u8], max: usize) -> Result<Vec<u8>, WireError> {
    open_sealed_data(bytes, max)
}

/// The BARE body of one sealed message, after the version header
///
/// # Errors
///
/// Returns a decode error when the input is shorter than the header or
/// carries a version the framing does not support.
fn split_header(bytes: &[u8]) -> Result<&[u8], WireError> {
    if bytes.len() < HEADER_LEN {
        return Err(WireError::Decode(DecodeError::with_detail(
            DecodeErrorKind::Truncated,
            bytes.len(),
            "missing version header",
        )));
    }
    let version = u16::from_le_bytes([bytes[0], bytes[1]]);
    if version == 0 || version > SCHEMA_VERSION {
        return Err(WireError::Decode(DecodeError::with_detail(
            DecodeErrorKind::UnsupportedVersion,
            0,
            format!("version {version}, latest is {SCHEMA_VERSION}"),
        )));
    }
    Ok(&bytes[HEADER_LEN..])
}

/// The maximum number of byte elements one serialized varuint carries
///
/// One sealed message is the `SCHEMA_VERSION` header of two bytes, then the
/// BARE `uint` of the value, which encodes at most 10 octets of a `u64` (7
/// payload bits per octet). A longer input can never decode.
#[cfg(feature = "serde")]
pub(crate) const VARUINT_SEQ_CAP: usize = HEADER_LEN + 10;

/// The maximum number of byte elements one serialized varbytes of a
/// `max`-capped type carries
///
/// One sealed message is the `SCHEMA_VERSION` header of two bytes, then the
/// BARE `data` body: the varint of the content length (at most 9 octets),
/// then the content of at most `max` bytes.
#[cfg(feature = "serde")]
pub(crate) const fn varbytes_seq_cap(max: usize) -> usize {
    HEADER_LEN.saturating_add(max).saturating_add(9)
}

/// The owned BARE value of one sealed body, read exactly
///
/// # Errors
///
/// Returns a decode error when the body does not carry exactly one value of
/// the BARE type: a body that ends inside the value, carries trailing
/// bytes, breaks the shortest-form rule of the BARE `uint`, or reads a
/// value above 64 bits.
fn body_value<W: Wire>(body: &[u8]) -> Result<W::Owned, WireError> {
    ::vbare::decode::<W>(&Bytes::copy_from_slice(body)).map_err(WireError::from)
}

/// The rejection of a body the wire rules accept but the wrapper does not
fn conversion_wire_error(message: anyhow::Error) -> WireError {
    WireError::Decode(DecodeError::conversion(message))
}
