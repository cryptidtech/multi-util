// SPDX-License-Identifier: Apache-2.0
//! The serde `Serialize` impls of the wrappers
//!
//! Binary formats carry the bytes of the one wire form that the build
//! enables, and the human-readable form of a [`crate::BaseEncoded`] value
//! multibase-encodes the byte form of its inner value.

#[cfg(not(feature = "std"))]
use alloc::{string::ToString, vec::Vec};
#[cfg(feature = "multiformats")]
use multi_trait::EncodeInto;
use serde::ser;

use super::wire;
#[cfg(feature = "vbare")]
use crate::serde::vbare::SealedUint;
use crate::{BaseEncoded, BaseEncoder, EncodingInfo, Varbytes, Varuint};

/// Serialize instance of [`crate::BaseEncoded`] into
impl<T, Enc> ser::Serialize for BaseEncoded<T, Enc>
where
    T: ser::Serialize + EncodingInfo + Clone + Into<Vec<u8>>,
    Enc: BaseEncoder,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        if serializer.is_human_readable() {
            self.to_string().as_str().serialize(serializer)
        } else {
            (self.base.code(), self.t.clone()).serialize(serializer)
        }
    }
}

/// Serialize instance of [`crate::Varuint`]: the varint bytes of the value
#[cfg(feature = "multiformats")]
impl<T> ser::Serialize for Varuint<T>
where
    T: EncodeInto,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        serializer.serialize_bytes(wire::to_wire(&self.0).as_slice())
    }
}

/// Serialize instance of [`crate::Varuint`]: the sealed bytes of the BARE
/// `uint` of the value
///
/// The sealed form carries the numeric types `u8`, `u16`, `u32`, `u64`, and
/// `usize`.
#[cfg(feature = "vbare")]
impl<T> ser::Serialize for Varuint<T>
where
    T: SealedUint,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        let sealed = wire::to_wire(self).map_err(|e| ser::Error::custom(e.to_string()))?;
        serializer.serialize_bytes(sealed.as_slice())
    }
}

/// Serialize instance of [`crate::Varbytes`]: the bytes of the build's wire
/// form, the varint length of the content followed by the content, or the
/// sealed bytes of the content
#[cfg(feature = "multiformats")]
impl ser::Serialize for Varbytes {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        serializer.serialize_bytes(wire::varbytes_to_wire(self).as_slice())
    }
}

/// Serialize instance of [`crate::Varbytes`]: the sealed bytes of the
/// content
///
/// The sealed framing of the content cannot fail, so the serde error path
/// mirrors the fallible shape of [`crate::serde::vbare::VbareValue::seal`].
#[cfg(all(feature = "vbare", not(feature = "multiformats")))]
impl ser::Serialize for Varbytes {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: ser::Serializer,
    {
        let sealed = wire::varbytes_to_wire(self).map_err(|e| ser::Error::custom(e.to_string()))?;
        serializer.serialize_bytes(sealed.as_slice())
    }
}
