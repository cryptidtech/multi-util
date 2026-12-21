// SPDX-License-Identifier: Apache-2.0
//! Helpers shared by the serde test passes

use serde::Serialize;

/// Serialize a value to CBOR bytes using `ciborium` (replaces the
/// unmaintained `serde_cbor` dev-dependency).
pub fn cbor_to_vec<T: Serialize>(value: &T) -> Vec<u8> {
    let mut buf = Vec::new();
    ciborium::into_writer(value, &mut buf).expect("CBOR serialize");
    buf
}
