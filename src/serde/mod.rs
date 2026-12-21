// SPDX-License-Identifier: Apache-2.0
//! The wire forms and the serde traits of [`crate::Varuint`],
//! [`crate::VarbytesMax`], and [`crate::BaseEncoded`]
//!
//! Each wire form lives in its own module, behind its own feature:
//!
//! - `multiformats` (the `multiformats` feature): the unsigned varint of a
//!   numeric value and the length-prefixed varbytes of a byte array, with
//!   the `multi-trait` conversions of the wrappers.
//! - `vbare` (the `vbare` feature): the sealed VBARE message of a wrapper,
//!   with the `VbareValue` trait and its `seal` and `open`.
//!
//! The `Serialize` and `Deserialize` impls of the wrappers (the `serde`
//! feature) do not depend on the wire form. Binary formats carry the bytes
//! of the one wire form that the build enables, and the human-readable form
//! of a [`crate::BaseEncoded`] value multibase-encodes the active-form bytes
//! of its inner value. The serde traits need exactly one wire form, so a
//! build with `serde` and neither or both of `multiformats` and `vbare`
//! does not compile.

#[cfg(all(feature = "serde", feature = "multiformats", feature = "vbare"))]
compile_error!(
    "the `serde` feature takes one wire form: enable the `multiformats` or the `vbare` feature, not both"
);

#[cfg(feature = "multiformats")]
pub mod multiformats;

#[cfg(feature = "vbare")]
pub mod vbare;

/// The one wire form of the binary serde form
#[cfg(all(feature = "serde", feature = "multiformats", not(feature = "vbare")))]
use self::multiformats as wire;

/// The one wire form of the binary serde form
#[cfg(all(feature = "serde", feature = "vbare", not(feature = "multiformats")))]
use self::vbare as wire;

#[cfg(all(feature = "serde", any(feature = "multiformats", feature = "vbare")))]
mod de;

#[cfg(all(feature = "serde", any(feature = "multiformats", feature = "vbare")))]
mod ser;

#[cfg(all(feature = "serde", any(feature = "multiformats", feature = "vbare")))]
pub use de::deserialize_varbytes_with_max;
