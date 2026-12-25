// SPDX-License-Identifier: Apache-2.0
//! The serde `Deserialize` impls of the wrappers
//!
//! Binary formats carry the bytes of the one wire form that the build
//! enables, and the human-readable form of a [`crate::BaseEncoded`] value
//! multibase-decodes into its inner value.

#[cfg(not(feature = "std"))]
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::{fmt, marker};
use multi_base::Base;
#[cfg(feature = "multiformats")]
use multi_trait::TryDecodeFrom;
use serde::de;

use super::wire;
#[cfg(feature = "vbare")]
use crate::serde::vbare::SealedUint;
use crate::{BaseEncoded, BaseEncoder, EncodingInfo, Varbytes, Varuint, varbytes::VarbytesMax};

/// Deserialize instance of [`crate::BaseEncoded`] from a byte slice
impl<'de, T, Enc> de::Deserialize<'de> for BaseEncoded<T, Enc>
where
    T: de::Deserialize<'de> + EncodingInfo + Clone + Into<Vec<u8>> + for<'a> TryFrom<&'a [u8]>,
    Enc: BaseEncoder,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        #[derive(Clone, Default)]
        struct BaseEncodedVisitor<T, Enc> {
            _enc: marker::PhantomData<Enc>,
            _t: marker::PhantomData<T>,
        }

        impl<'de, T, Enc> de::Visitor<'de> for BaseEncodedVisitor<T, Enc>
        where
            T: de::Deserialize<'de>
                + EncodingInfo
                + Clone
                + Into<Vec<u8>>
                + for<'a> TryFrom<&'a [u8]>,
            Enc: BaseEncoder,
        {
            type Value = BaseEncoded<T, Enc>;

            fn expecting(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
                write!(fmt, "borrowed str, str, String, or tuple of (u8, T)")
            }

            // human readable

            // shortest lifetime
            #[inline]
            fn visit_borrowed_str<E>(self, s: &'de str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Self::Value::try_from(s).map_err(|e| de::Error::custom(e.to_string()))
            }

            #[inline]
            fn visit_str<E>(self, s: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Self::Value::try_from(s).map_err(|e| de::Error::custom(e.to_string()))
            }

            // longest lifetime
            #[inline]
            fn visit_string<E>(self, s: String) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Self::Value::try_from(s.as_str()).map_err(|e| de::Error::custom(e.to_string()))
            }

            // binary
            #[inline]
            fn visit_seq<S>(self, mut seq: S) -> Result<Self::Value, S::Error>
            where
                S: de::SeqAccess<'de>,
            {
                let base = match seq.next_element::<char>()? {
                    Some(b) => Base::from_code(b).map_err(|e| de::Error::custom(e.to_string()))?,
                    None => {
                        return Err(de::Error::custom("expected base encoding char".to_string()));
                    }
                };

                let t = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::custom("expected inner type value".to_string()))?;

                // The binary form carries an arbitrary base code and byte
                // string, so build the pairing through the checking
                // constructor: it rejects the `Identity` base with encoded
                // bytes that are not valid UTF-8, the one pairing the
                // multibase table cannot represent.
                Self::Value::new(base, t).map_err(|e| de::Error::custom(e.to_string()))
            }
        }

        deserializer.deserialize_any(BaseEncodedVisitor {
            _enc: marker::PhantomData,
            _t: marker::PhantomData,
        })
    }
}

/// Deserialize instance of [`crate::Varuint`] from the varint bytes of the
/// value
///
/// One serialized value is exactly one varint, so the visitor rejects an
/// input that carries trailing bytes behind the value.
#[cfg(feature = "multiformats")]
impl<'de, T> de::Deserialize<'de> for Varuint<T>
where
    T: for<'a> TryDecodeFrom<'a>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        struct VaruintVisitor<T>(marker::PhantomData<T>);

        impl<'de, T> de::Visitor<'de> for VaruintVisitor<T>
        where
            T: for<'a> TryDecodeFrom<'a>,
        {
            type Value = Varuint<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "varuint encoded numeric value")
            }

            // only binary

            // shortest lifetime
            #[inline]
            fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                wire::from_wire(v).map_err(|e| de::Error::custom(e.to_string()))
            }

            #[inline]
            fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                wire::from_wire(v).map_err(|e| de::Error::custom(e.to_string()))
            }

            // longest lifetime
            #[inline]
            fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                wire::from_wire(v.as_slice()).map_err(|e| de::Error::custom(e.to_string()))
            }

            // binary / human readable

            // this typically only happens when there are bytes serialized into
            // a human readable format.
            #[inline]
            fn visit_seq<S>(self, mut seq: S) -> Result<Self::Value, S::Error>
            where
                S: de::SeqAccess<'de>,
            {
                // The wire form carries a bounded number of byte elements,
                // so the collector stops at the cap instead of gathering an
                // attacker-controlled sequence before the wire decode
                // evaluates the wire rules.
                let cap = wire::VARUINT_SEQ_CAP;
                let mut v = Vec::with_capacity(cap);
                while let Some(b) = seq.next_element()? {
                    if v.len() >= cap {
                        return Err(seq_overflow_error(cap));
                    }
                    v.push(b);
                }
                wire::from_wire(v.as_slice()).map_err(|e| de::Error::custom(e.to_string()))
            }
        }

        deserializer.deserialize_bytes(VaruintVisitor::<T>(marker::PhantomData::<T>))
    }
}

/// Deserialize instance of [`crate::Varuint`] from the sealed bytes of the
/// BARE `uint` of the value
///
/// The sealed form carries the numeric types `u8`, `u16`, `u32`, `u64`, and
/// `usize`.
#[cfg(feature = "vbare")]
impl<'de, T> de::Deserialize<'de> for Varuint<T>
where
    T: SealedUint,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        struct VaruintVisitor<T>(marker::PhantomData<T>);

        impl<'de, T> de::Visitor<'de> for VaruintVisitor<T>
        where
            T: SealedUint,
        {
            type Value = Varuint<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "varuint encoded numeric value")
            }

            // only binary

            // shortest lifetime
            #[inline]
            fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                wire::from_wire(v).map_err(|e| de::Error::custom(e.to_string()))
            }

            #[inline]
            fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                wire::from_wire(v).map_err(|e| de::Error::custom(e.to_string()))
            }

            // longest lifetime
            #[inline]
            fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                wire::from_wire(v.as_slice()).map_err(|e| de::Error::custom(e.to_string()))
            }

            // binary / human readable

            // this typically only happens when there are bytes serialized into
            // a human readable format.
            #[inline]
            fn visit_seq<S>(self, mut seq: S) -> Result<Self::Value, S::Error>
            where
                S: de::SeqAccess<'de>,
            {
                // The wire form carries a bounded number of byte elements,
                // so the collector stops at the cap instead of gathering an
                // attacker-controlled sequence before the wire decode
                // evaluates the wire rules.
                let cap = wire::VARUINT_SEQ_CAP;
                let mut v = Vec::with_capacity(cap);
                while let Some(b) = seq.next_element()? {
                    if v.len() >= cap {
                        return Err(seq_overflow_error(cap));
                    }
                    v.push(b);
                }
                wire::from_wire(v.as_slice()).map_err(|e| de::Error::custom(e.to_string()))
            }
        }

        deserializer.deserialize_bytes(VaruintVisitor::<T>(marker::PhantomData::<T>))
    }
}

/// Deserialize instance of [`crate::VarbytesMax`] from a byte slice.
///
/// The `MAX` const generic sets the maximum decoded size. The default
/// (`DEFAULT_MAX = 16 MiB`) applies when deserializing the [`Varbytes`] alias.
/// Use `VarbytesMax<N>` directly for a custom cap at the type level. For a
/// per-field override without a distinct type, use
/// [`deserialize_varbytes_with_max`].
impl<'de, const MAX: usize> de::Deserialize<'de> for VarbytesMax<MAX> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: de::Deserializer<'de>,
    {
        struct VarbytesVisitorMaxConst<const MAX: usize>;

        impl<'de, const M: usize> de::Visitor<'de> for VarbytesVisitorMaxConst<M> {
            type Value = VarbytesMax<M>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "varuint encoded len followed by bytes")
            }

            // only binary

            // shortest lifetime
            #[inline]
            fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                decode_varbytes(v, M).map(VarbytesMax::new)
            }

            #[inline]
            fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                decode_varbytes(v, M).map(VarbytesMax::new)
            }

            // longest lifetime
            #[inline]
            fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                decode_varbytes(v.as_slice(), M).map(VarbytesMax::new)
            }

            // binary / human readable

            // This typically only happens when bytes are serialized into a
            // human-readable format.
            #[inline]
            fn visit_seq<S>(self, mut seq: S) -> Result<Self::Value, S::Error>
            where
                S: de::SeqAccess<'de>,
            {
                // The wire form carries a bounded number of byte elements,
                // so the collector stops at the cap instead of gathering an
                // attacker-controlled sequence before the wire decode
                // evaluates the wire rules.
                let cap = wire::varbytes_seq_cap(M);
                let mut v = Vec::with_capacity(cap);
                while let Some(b) = seq.next_element()? {
                    if v.len() >= cap {
                        return Err(seq_overflow_error(cap));
                    }
                    v.push(b);
                }
                decode_varbytes(v.as_slice(), M).map(VarbytesMax::new)
            }
        }

        deserializer.deserialize_bytes(VarbytesVisitorMaxConst::<MAX>)
    }
}

/// Decode a `Varbytes` payload from the byte form of the build's wire form
/// with a caller-supplied maximum decoded size.
///
/// This is the shared bounds-checked decode path used by the
/// [`VarbytesMax`] [`Deserialize`](de::Deserialize) impl and by
/// [`deserialize_varbytes_with_max`]. It delegates to the build's wire form,
/// which mirrors the safety checks in the `TryFrom<&[u8]>` conversion of
/// [`crate::VarbytesMax`]: it rejects a length above the maximum, a length
/// above the available buffer, and trailing bytes behind the content.
fn decode_varbytes<E>(input: &[u8], max: usize) -> Result<Vec<u8>, E>
where
    E: de::Error,
{
    wire::varbytes_from_wire(input, max).map_err(|e| de::Error::custom(e.to_string()))
}

/// Deserialize a [`Varbytes`] with a caller-specified maximum decoded size,
/// overriding the default [`DEFAULT_MAX`](crate::varbytes::DEFAULT_MAX) cap.
///
/// Use this with `#[serde(deserialize_with = "...")]` when a field needs a
/// tighter or looser bound than the crate-wide default:
///
/// ```
/// # use serde::Deserialize;
/// # use multi_util::Varbytes;
/// # use multi_util::serde::deserialize_varbytes_with_max;
/// #[derive(Deserialize)]
/// struct Small {
///     #[serde(deserialize_with = "deserialize_varbytes_with_max_256")]
///     data: Varbytes,
/// }
///
/// // Wrapper that fixes the max at 256 bytes for use with
/// // `#[serde(deserialize_with = "...")]` (which requires an `fn(D) -> Result<T, D::Error>`).
/// fn deserialize_varbytes_with_max_256<'de, D>(deserializer: D) -> Result<Varbytes, D::Error>
/// where
///     D: serde::Deserializer<'de>,
/// {
///     deserialize_varbytes_with_max(deserializer, 256)
/// }
/// ```
///
/// The `max` argument is the maximum number of bytes the decoded `Varbytes`
/// value may contain. A length prefix claiming more than `max` bytes (or more
/// bytes than remain in the buffer) is rejected with a clean `Err`, never a
/// panic.
///
/// # Errors
///
/// Returns a deserializer error if:
/// - the length prefix cannot be decoded as a varuint,
/// - the decoded length exceeds `max`,
/// - the decoded length exceeds the remaining buffer,
/// - trailing bytes follow the content.
pub fn deserialize_varbytes_with_max<'de, D>(
    deserializer: D,
    max: usize,
) -> Result<Varbytes, D::Error>
where
    D: de::Deserializer<'de>,
{
    struct VarbytesVisitorMax(usize);

    impl<'de> de::Visitor<'de> for VarbytesVisitorMax {
        type Value = Varbytes;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "varuint encoded len followed by bytes")
        }

        #[inline]
        fn visit_borrowed_bytes<E>(self, v: &'de [u8]) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            decode_varbytes(v, self.0).and_then(bound_varbytes)
        }

        #[inline]
        fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            decode_varbytes(v, self.0).and_then(bound_varbytes)
        }

        #[inline]
        fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            decode_varbytes(v.as_slice(), self.0).and_then(bound_varbytes)
        }

        #[inline]
        fn visit_seq<S>(self, mut seq: S) -> Result<Self::Value, S::Error>
        where
            S: de::SeqAccess<'de>,
        {
            // The wire form carries a bounded number of byte elements, so
            // the collector stops at the cap instead of gathering an
            // attacker-controlled sequence before the wire decode evaluates
            // the wire rules.
            let cap = wire::varbytes_seq_cap(self.0);
            let mut v = Vec::new();
            while let Some(b) = seq.next_element()? {
                if v.len() >= cap {
                    return Err(seq_overflow_error(cap));
                }
                v.push(b);
            }
            decode_varbytes(v.as_slice(), self.0).and_then(bound_varbytes)
        }
    }

    deserializer.deserialize_bytes(VarbytesVisitorMax(max))
}

/// Wrap the decoded content of one serialized varbytes into the
/// default-cap `Varbytes`, enforcing the cap of the type
///
/// The caller-supplied maximum of the deserializer call is independent of
/// the cap of the result type, so the wrapped value enforces its own cap.
fn bound_varbytes<E>(raw: Vec<u8>) -> Result<Varbytes, E>
where
    E: de::Error,
{
    Varbytes::try_new(raw).map_err(|e| de::Error::custom(e.to_string()))
}

/// The rejection of one wire form's byte sequence that carries more byte
/// elements than the wire form allows
fn seq_overflow_error<E>(cap: usize) -> E
where
    E: de::Error,
{
    de::Error::custom(format!(
        "byte sequence carries more elements than the wire form allows (cap {cap})"
    ))
}
