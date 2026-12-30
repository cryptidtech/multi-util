# Security Policy

## Supported Releases

| Version | Supported |
| ------- | --------- |
| 4.0.x   | :white_check_mark: |
| < 4.0   | :x: |

Security fixes land on `4.0.x`. The `4.0.0` release carries the findings of the multi-util security audit: MU-01, MU-03, MU-04, MU-05, MU-06, MU-07, and MU-08. Releases before `4.0.0` do not carry the audit fixes and do not receive them.

## Overview

The `multi-util` crate gives utility traits and types to the multiformats stack. These types are `BaseEncoded`, `Varuint`, `Varbytes`, `CodecInfo`, and `EncodingInfo`. This document describes the security properties of the crate.

## `no_std` Support

The crate works in `no_std` environments with `alloc`. Disable the default features to remove the `std` dependency:

```toml
[dependencies]
multi-util = { version = "4.0", default-features = false }
```

To use serde under `no_std`, enable only the `serde` feature:

```toml
[dependencies]
multi-util = { version = "4.0", default-features = false, features = ["std", "serde", "multiformats"] }
```

The `std` feature is on by default. It enables `multi-base/std`, `multi-codec/std`, `multi-trait/std`, `thiserror/std`, and `serde?/std`. The CI jobs build the `no_std`-capable feature sets (the default multiformats build, the vbare build, and the both-forms build without serde) on the pinned toolchain on each push.

## Memory Safety

- No unsafe code. `[lints.rust] unsafe_code = "forbid"` in `Cargo.toml` forbids unsafe code at the crate root. A crate-local `allow(unsafe_code)` does not compile (E0453).
- The untrusted-input paths return `Result` and do not panic on invalid input: `TryFrom<&[u8]>`, `TryDecodeFrom`, the sealed form's `open`, `VbareValue::seal`, and every serde `Deserialize` and `Serialize` step surface a structured `Error` or `WireError`.
- The encoder side carries the three `.expect` guards of the family lift (74b5f51) in `src/base_encoder.rs`: `to_base_encoded` panics when the multibase encoder cannot encode, which happens for the Identity base on a payload that is not valid UTF-8. Feed those encoders only payloads the base accepts, and use the decoded-value path (`BaseEncoded::try_from`) to gate untrusted strings before re-encoding.

## Decoded-Size Caps

`Varbytes::try_decode_from` and the serde `Varbytes` path enforce caps on untrusted wire data. These caps mitigate CWE-400 and CWE-125.

- `DEFAULT_MAX = 16 MiB`. This is the most bytes a single decoded `Varbytes` value can allocate. A length prefix that claims more returns `Error::InputTooLarge { claimed, max }`.
- Buffer-length check. A length prefix that claims more bytes than remain returns `Error::InsufficientData { expected, actual }`. This prevents an out-of-bounds read and a panic.
- The cap invariant holds at construction. The public constructor `VarbytesMax::try_new` returns `Error::InputTooLarge` above the cap, `deserialize_varbytes_with_max` wraps its decode through the cap of the result type, and a caller-supplied maximum above the crate default rejects instead of returning an over-cap value (MU-07).

The serde path routes all four visitor impls through a shared `decode_varbytes(input, max)` helper. The helper runs both checks before it slices the buffer.

### Sequence Caps on the Serde Byte Collectors (MU-03)

Human-readable formats carry a wrapper as a sequence of numbers, and the pre-4.0 collectors gathered every element before the wire decode ran, so deserialization time scaled with an attacker-controlled element count. The `visit_seq` collectors now stop at the cap of the build's wire form and reject with a deserializer error before the wire decode:

- Multiformats varuint: 9 elements (the 9-octet, 63-bit varint family rule of multi-trait 2.0).
- Sealed varuint: 12 elements (the two-byte schema header plus the 10-octet BARE `uint` of a `u64`).
- Varbytes, both forms: the type or caller maximum plus the 9-octet length prefix maximum; the sealed form adds its two-byte header.

Every cap equals or exceeds the maximum length of a legal wire encoding, so no legal input changes outcome.

## Wire-Form Acceptance Rules

The audit findings tightened what the wire forms accept:

- MU-01. The one-value `TryFrom<&[u8]>` conversions of `Varuint` and `Varbytes` reject non-empty remainder input with `Error::TrailingData { consumed, remaining }`. The sequential-parse `TryDecodeFrom` API keeps its remainder semantics.
- MU-04. `MultibaseEncoder` decodes strictly: a body that the base does not write in its canonical form rejects instead of degrading the value.
- MU-05. `DetectedEncoder` accepts exactly two shapes: a valid multibase-prefixed string, or a naked string that strict-decodes as Base58Btc (the legacy CIDv0 shape). The per-base naked sweep that fabricated values from arbitrary texts is gone.
- MU-06. The `Ord` and `PartialOrd` of `BaseEncoded` compare the multibase prefix code of the base first, then the value, in agreement with `PartialEq`. A sort no longer collapses distinct wire values into one group.
- MU-07. `VarbytesMax::new` is no longer public; use `try_new`, which enforces the cap, and `encoded_new`, which returns `Result` and enforces the cap of the encoded type it builds.
- MU-08. `VbareValue::seal` and the sealed serde form's `to_wire` and `varbytes_to_wire` helpers return `Result<Vec<u8>, WireError>`: a value that does not fit the sealed form surfaces as an error instead of sealing a clamped wrong value.

## Display/Hash Allocation

The `Hash` impl hashes the raw encoded bytes directly. It does not go through `Display` or `String`. This removes the `Display` and `String` allocation overhead. The `Display` impl keeps one `Vec<u8>` allocation. It needs `&[u8]` to pass the bytes to the base encoder. A zero-allocation `AsRef<[u8]>` path was not adopted. It would need a breaking bound change on the `T` type parameter of `BaseEncoded`. That change would break `Varuint<T>` because its inner value is not a contiguous byte buffer. It would also need language specialization, which is not stable. The source documents this trade-off in `src/base_encoded.rs`.

## Reporting Vulnerabilities

Report security issues through GitHub private vulnerability reporting on this repository. Do not file a public issue for a vulnerability report. You can also report them privately to the maintainers at the address in the repository owner profile.

## CI Trust Model

The CI runs on self-hosted runners. Those runners execute code from
branches of this same repository, so a pushed branch builds on them
with repository-scoped permissions. The `if:` guards exclude forked
pull requests: a fork pull request never runs on the self-hosted pool.
The maintainers accept the remaining same-repository trust risk
(this records the accepted risk of audit finding XC-11).
