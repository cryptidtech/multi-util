# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).
This project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [4.0.2] - 2026-12-30

### Security

- X4: the CI toolchains are pinned explicitly. The MSRV job states
  `toolchain: 1.99.1` on the action snapshot, runs `cargo +1.99.1
  check`, and prints `rustc +1.99.1 --version`; the fuzz job states
  `toolchain: nightly`.
- XC-14: the root and `fuzz/` lockfiles are committed, so the resolved
  dependency versions ride the repository and CI audits the exact
  versions the builds use.
- XC-16: the audit workflow adds the license gate, running `cargo deny
  check advisories bans licenses sources` on the weekly cron.
- XC-15: the manifest lints forbid `unsafe` code
  (`unsafe_code = "forbid"`).
- XC-17: the postcard dev-dependency sets `default-features = false`,
  which drops heapless 0.7.17 and the unmaintained atomic-polyfill from
  the lock.
- XC-11: SECURITY.md documents the CI trust model: the self-hosted
  runners execute code from branches of this repository, forked pull
  requests do not run, and the maintainers accept this risk.

### Fixed

- X5: the `base_encoded_try_from` fuzz target collapses its nested
  `if` statements into one let-chain; the target logic is unchanged.

## [4.0.1] - 2026-12-27

### Dependencies

- Updated the `toml` dev-dependency from 0.9 to 1.2 (PR #16).

### CI

- Updated the pinned `dtolnay/rust-toolchain` GitHub Action to `e3de266d830a87de7ef0d2a8fd0427848d6e58f1` (PR #14).
- Updated the pinned `actions/checkout` GitHub Action from 4.4.0 to 7.0.1 (PR #15).

## [4.0.0] - 2026-12-25

### Security

The multi-util security audit findings, with the fail-first evidence in the audit record:

- MU-01. BREAKING. The one-value `TryFrom<&[u8]>` conversions of `Varuint` and `Varbytes` reject non-empty remainder input with the existing `Error::TrailingData { consumed, remaining }`. The `TryDecodeFrom` sequential-parse API keeps its remainder semantics.
- MU-03. The serde `visit_seq` collectors of the binary pass stop at the cap of the build's wire form and reject before the wire decode, instead of gathering an attacker-controlled element count (the pre-fix path measured about 50 ns per element): the multiformats varuint caps at 9 elements (the 9-octet, 63-bit varint rule), the sealed varuint at 12 (the two-byte header plus the 10-octet BARE `uint`), and varbytes at the type or caller maximum plus the 9-octet prefix maximum. No legal input changes outcome.
- MU-04. BREAKING. `MultibaseEncoder` decodes strictly: a non-canonical multibase body rejects instead of degrading the value (`"fAC02"` no longer yields the `[0x1a]` prefix).
- MU-05. BREAKING. `DetectedEncoder` accepts exactly two shapes: a valid multibase-prefixed string, or a naked string that strict-decodes as Base58Btc (the legacy CIDv0 shape). The pre-fix per-base naked sweep accepted arbitrary texts (`"lQQ"` under Base64, `"0aa"` under Base36Lower) and rejected a legitimate naked Base58Btc string at the mercy of a neighboring base's first hit.
- MU-06. The `Ord` and `PartialOrd` of `BaseEncoded` now compare the multibase prefix code of the base first, then the inner value, in agreement with `PartialEq`. The pre-fix order returned `Equal` for wrappers of one value under two bases while `PartialEq` said not equal, and a sort collapsed distinct wire values.
- MU-07. BREAKING. The `VarbytesMax` cap invariant holds at construction: `VarbytesMax::<16>::new(vec![0; 32])` is no longer possible because `new` is pub(crate); the public `try_new` enforces the cap and returns `Error::InputTooLarge`, `encoded_new` returns `Result` and enforces the cap of the encoded type, and `deserialize_varbytes_with_max` wraps its decoded content through the cap of the result type.
- MU-08. BREAKING. `VbareValue::seal`, `SealedUint::uint_value`, and the sealed serde form's `to_wire` and `varbytes_to_wire` helpers now return `Result`: the sealed form surfaces a value that does not fit (a `usize` on a target wider than 64 bits no longer seals a clamped wrong value) as a `WireError` instead of returning bytes, and the serde `Serialize` impls map it to a serde custom error.
- Blocking finding C of the phase 3 judge review. BREAKING. `BaseEncoded::new` is fallible and returns `Result<Self, BaseEncodedError>`: it rejects the unrepresentable pairing of the `Identity` base with a value whose encoded bytes (`Into<Vec<u8>>`) are not valid UTF-8 with the new `BaseEncodedError::IdentityInvalidUtf8`, closing the reachable `expect` panic that the `Display` render of `MultibaseEncoder::to_base_encoded` and `DetectedEncoder::to_base_encoded` carried (a `Varuint(300)` under the `Identity` base). The unguarded construction paths route through the checked boundary now: the binary serde `Deserialize` builds the `(base, T)` pairing through it and its `T` bound gains `Clone + Into<Vec<u8>>`, the string decodes `TryFrom<&str>` and `FromStr` build through it and gain the same bound, the infallible `From<T>` impl of `BaseEncoded` is the fallible `BaseEncoded::from_preferred` (a caller-controlled preferred encoding could still have constructed the pairing), and `Varuint::encoded_new` returns `Result` and loses `const`. The string-decode path could never construct the pairing: the strict decoders carry the minimal-encoding rule of the wire, so the body of an `Identity` string is its own minimal wire form and valid UTF-8. The encoder-side `expect` sites stay, defended at the construction boundary.
- Follow-up of the finding C review, criterion 3. BREAKING. The `DerefMut` impl of `BaseEncoded` is removed: through it a caller could replace the wrapped value after the construction boundary checked it (`*e.as_bytes_mut() = vec![0xff]` under the `Identity` base) and panic the render through the encoder-side `expect`. Mutation goes through the checked mutator `BaseEncoded::try_set_value(&mut self, t: T) -> Result<(), BaseEncodedError>`, which re-runs the unrepresentable-pairing guard and returns `BaseEncodedError::IdentityInvalidUtf8` for the `Identity` base with encoded bytes that are not valid UTF-8, keeping the current value on failure. `Deref` stays for reads, the two `expect` guards carry the sealed-boundary invariant comment (guarded construction, checked mutator, no `DerefMut` or `&mut T` path), and no other `&mut` accessor exists on the type, so the invariant behind the encoder-side `expect` guards holds for every public-API-reachable value.

### Changed

- BREAKING. The dependency line moves to the wire-8 family release: multi-base 2.0, multi-codec 5.0, and multi-trait 2.0. The crate version moves to 4.0.0 and the lock refreshes with `cargo update -p <crate> --precise` updates only.
- BREAKING. With multi-trait 2.0.0 (carrying MT-01 and XC-03 from the multi-trait audit), the multiformats varint caps at 9 octets (63 value bits), so values from 2^63 up no longer decode: they have no wire form. The `bool` wire rule of MT-01 rejects every non-0/1 varint. The `seal` paths above are the only shape changes this crate carries; multi-cid and the other consumers implement `to_base_encoded` and keep their own shape.
- In `src/base_encoder.rs` the encode side carries the verbatim lift of the family commit 74b5f51: the three multibase `encode` calls unwrap as the family does (the encoder-side `expect` guards of the Identity base rejection).

### CI

- XC-01. Every self-hosted job carries the fork-PR guard, so forked pull requests never execute on the runner pool.
- XC-02. All workflows run with `contents: read`.
- XC-04. Every action pins its commit SHA with the tag comment (checkout v4, rust-toolchain 1.99.1, stable, nightly, all verified with `git ls-remote`). The inline audit job pins cargo-audit 0.23.0 with `--locked`.
- XC-05. Dependabot now tracks the github-actions ecosystem beside the cargo ecosystem.
- XC-06. The fuzz targets run weekly on the schedule: three cargo-fuzz targets (`varuint_try_from`, `varbytes_try_from`, `base_encoded_try_from`) drive the strict decode paths, and the 60-second smokes run on the macOS self-hosted runner, because the linux runner ships no C++ toolchain for the libFuzzer runtime.
- XC-07. The dedicated audit schedule runs `cargo audit` and `cargo deny` weekly.
- XC-10. `deny.toml` is committed next to the audit workflow with the advisory, ban, and source gates and an empty allow list; the dependency lock clears the yanked pin-project-lite 0.2.18 and the serde 1.0.229 pins (1.0.230 and 0.2.19 now).

## [3.0.0] - 2026-12-20

### Added

- The sealed VBARE wire form. The `vbare` feature turns on the `VbareValue` trait of `Varuint` and `Varbytes(Max)`, the `SCHEMA_VERSION` constant, and `WireError`. `seal` writes the schema version as a little-endian `u16` and then the BARE body of the value: a `uint` varint for a `Varuint`, and BARE `data` for a `Varbytes`. `open` rejects a truncated input, an unknown version, a non-shortest varint, a varint above 64 bits, trailing bytes behind the body, and a body above the range of the numeric type. Sealed pins: `Varuint(300_u64)` seals as `01 00 ac 02`, the `u64` maximum as `01 00 ff ff ff ff ff ff ff ff ff 01`, and `Varbytes([1, 2, 3])` as `01 00 03 01 02 03`. The sealed body of a varbytes value is its varbytes bytes.
- With `serde` and `vbare`, binary formats carry the sealed bytes of the wrapper, and human-readable formats carry the sealed bytes as a sequence of numbers. One serialized value is exactly one sealed message: an input with trailing bytes behind the body rejects, and so do the bare varint and varbytes bytes.
- The `multiformats` feature (default). With `serde`, binary formats carry the varint and varbytes bytes of the wrapper, as the 1.x releases did. The `multi-trait` conversions of the wrappers (`Vec<u8>` from, `TryFrom<&[u8]>`, `TryDecodeFrom`, `EncodeInto`) stay unconditional.
- The `WireError` error type (`#[non_exhaustive]`, with `Decode` and `Encode` kinds) and `Error::Wire`, both behind the `vbare` feature.
- The `serde_multiformats_binary`, `serde_multiformats_readable`, `serde_vbare`, `vbare_tests`, and `cross_form_tests` integration test targets, which carry the pins and the edge cases of the two forms. The cross-form tests run in a build with `multiformats` and `vbare` and without `serde`: the sealed bytes of a numeric value are its varint bytes behind the two-byte header, and the sealed bytes of a varbytes value are its varbytes bytes behind the header.

### Changed

- BREAKING. The crate requires exactly one wire form behind `serde` again, this time at the multi-util layer. The `serde` feature no longer implies one form by itself: `serde` with neither or both of `multiformats` and `vbare` is a compile error. A default build carries `std`, `serde`, and `multiformats`, so the default wire bytes keep the 1.x varint form. To use serde over the sealed VBARE form: `default-features = false, features = ["std", "serde", "vbare"]`.
- BREAKING. The `vbare` feature turns on `std`, because the `vbare` runtime needs it. A `multiformats`-only build stays `no_std`-capable.
- BREAKING. A binary `Deserialize` of a `Varuint` or `Varbytes` now rejects an input that carries trailing bytes behind the value, as multi-codec 4.1 already does for `Codec`. The public `TryFrom<&[u8]>` and `TryDecodeFrom` conversions keep their tolerant stream-decode semantics.
- The tests of the old inline `src/serde` module moved to the five integration targets, with the binary pins, the readable tokens, and the varbytes cap tests carried verbatim.

### CI

- The crate no longer builds with `--all-features`. The MSRV check, lint, build, and test steps run once per valid feature set: the multiformats build (the default), the vbare build, and both forms without serde.
- Added a macOS build job covering aarch64-apple-darwin and x86_64-apple-darwin on the self-hosted macOS runner pool.

## [2.0.0] - 2026-10-29

### Changed

- BREAKING. The `multi-codec` dependency moves from 1.6 to 2.0. The crate version moves to 2.0.0 with the family major bump.

## [1.2.0] - 2026-10-08

### Changed

- Raised `rust-version` from 1.85 to 1.99. The CI MSRV job pins 1.99.0 and the README MSRV line reads 1.99. A minor release carries this change: a raised MSRV is possibly breaking per the Cargo book rules.
- Fixed the clippy 0.1.99 `assert_is_empty` findings in the `VarBytes` tests. No public API changes.

## [1.1.0] - 2026-07-29

### Added

- `no_std` support. The crate now works in `no_std` environments with `alloc`. `src/lib.rs` sets `#![cfg_attr(not(feature = "std"), no_std)]` and `#[cfg(not(feature = "std"))] extern crate alloc;`. The crate root doc gives the `no_std` recipe for both serde-off and serde-on configurations.
- `std` feature gate. `default = ["std", "serde"]`. The `std` feature enables `multi-base/std`, `multi-codec/std`, `multi-trait/std`, `thiserror/std`, and `serde?/std`.
- `no_std` CI job. The `ensure_no_std` job in `.github/workflows/rust.yml` builds for `thumbv6m-none-eabi` with `--no-default-features`.
- Coverage CI job. The `coverage` job uses `cargo-llvm-cov` and uploads the result to Codecov.
- Added `no_std` to the crate keywords.
- Configurable `MAX_DECODED_SIZE` via const-generic `VarbytesMax<const MAX: usize>` with `pub type Varbytes = VarbytesMax<{DEFAULT_MAX}>` for backward compatibility (finding A4). The `DEFAULT_MAX` const (16 MiB) replaces the old hardcoded `MAX_DECODED_SIZE`. The crate keeps `MAX_DECODED_SIZE` as a deprecated alias for `DEFAULT_MAX`. A custom cap is set by instantiating `VarbytesMax<N>` directly. The per-field `deserialize_varbytes_with_max` helper remains for a runtime override without a distinct type.

### Changed

- The `multi-base`, `multi-codec`, and `multi-trait` dependencies now use `default-features = false`. The `std` feature enables their `std` features.
- The `thiserror` dependency now uses `default-features = false`.
- The `serde` dependency changed from `features = ["std"]` to `features = ["alloc", "derive"]`. This lets serde work under `no_std`. The `std` feature gates `serde?/std`.
- Added `#[cfg(not(feature = "std"))] use alloc::...` imports to `src/base_encoded.rs`, `src/base_encoder.rs`, `src/base_util.rs`, `src/error.rs`, `src/varbytes.rs`, `src/varuint.rs`, `src/serde/de.rs`, and `src/serde/ser.rs`. These imports give the crate `Vec`, `String`, `format!`, `vec!`, and `ToString` in `no_std` mode.
- Added a doc comment on the `Error` enum. It was missing before. The absence triggered `missing_docs`.
- Replaced the old `std` Requirement module doc with a `no_std` Support section.
- Rewrote `README.md`, `SECURITY.md`, and `CHANGELOG.md` in ASD-STE100 strict mode. Removed marketing language, passive voice, and long sentences.

### Notes

- P1 (Display/Hash clone). The `Hash` impl for `BaseEncoded` was optimized in 1.0.4. It hashes the raw encoded bytes directly. It does not go through `Display` or `String`. The `Display` impl keeps one `Vec<u8>` clone. A zero-allocation `AsRef<[u8]>` path would need a breaking bound change on the `T` parameter of `BaseEncoded`. That change would break `Varuint<T>` because its inner value is not a contiguous byte buffer. It would also need language specialization, which is not stable. The source documents this trade-off in `src/base_encoded.rs`.

## [1.0.5] - 2026-07-16

### Security

- Removed the unmaintained `serde_cbor` dev-dependency (RUSTSEC-2021-0127). Replaced it with `ciborium` (a maintained CBOR library) in all test code.

### Changed

- Added the `cbor_to_vec` helper function in the serde test module. It wraps `ciborium::into_writer` to replace `serde_cbor::to_vec`.
- Replaced `serde_cbor::from_slice` with `ciborium::from_reader`. The call uses `bytes.as_slice()`, which implements `std::io::Read`.
- Replaced `serde_cbor::to_writer` with `ciborium::into_writer`.
- Replaced `serde_cbor::from_reader` with `ciborium::from_reader`. The API name is the same. The crate is different.
- Changed `test_serde_cbor` from exact-byte comparison to round-trip verification. `ciborium` may encode differently than `serde_cbor`.
- Changed error type annotations from `serde_cbor::Error` to `ciborium::de::Error<std::io::Error>` in bounds-check tests.

### Dependencies

- Removed the `serde_cbor = "0.11"` dev-dependency.
- Added the `ciborium = "0.2"` dev-dependency.
- The dependency count went from 118 to 116 crates.

## [1.0.4] - 2026-07-16

### Security

- Added bounds checks to the serde `Varbytes` deserialization path (`src/serde/de.rs`). All four visitor impls (`visit_borrowed_bytes`, `visit_bytes`, `visit_byte_buf`, `visit_seq`) now route through a shared `decode_varbytes(input, max)` helper. The helper checks `len <= max` and `len <= ptr.len()` before it slices. This prevents panics on crafted input with `len > ptr.len()` and unbounded allocation from large valid `len`. It mirrors the safety checks already in `Varbytes::try_decode_from`.
- Added `pub fn deserialize_varbytes_with_max`. It is a serde `deserialize_with`-compatible function that overrides the default `MAX_DECODED_SIZE` cap for fields that need a tighter or looser bound. Exported via `pub use de::deserialize_varbytes_with_max;`.

### Changed

- `Hash` impl for `BaseEncoded` optimized to hash raw encoded bytes directly. It no longer goes through `Display`/`String` formatting. This removes the `Display` and `String` allocation overhead. It still uses one `Vec<u8>` allocation.
- `Debug` impl for `BaseEncoded` tightened. It removed the unused `Clone + Into<Vec<u8>>` bound.
- Added `impl AsRef<[u8]> for Varbytes` for future zero-alloc paths.
- Reconciled `serde` alloc feature vs std-only crate. Changed the `serde` dependency from `features = ["alloc"]` to `features = ["std"]` to match the crate's std-only reality. Updated the `lib.rs` doc note from `no_std` Note to `std` Requirement.

### Tests

- Added 6 serde bounds-check tests. They are `test_varbytes_serde_len_exceeds_buffer_is_err_not_panic`, `test_varbytes_serde_len_exceeds_buffer_binary`, `test_varbytes_serde_len_exceeds_max_is_err`, `test_varbytes_serde_len_just_under_max_ok`, `test_varbytes_serde_len_just_over_max_is_err`, and `test_varbytes_serde_valid_roundtrip`.

## [1.0.3] - 2026-07-15

### Added

- `#![deny(unsafe_code)]` at the crate root.
- `#[must_use]` on `Error::custom()`.
- MSRV declared. `rust-version = "1.85"` in `Cargo.toml`. CI verifies the MSRV with a dedicated job.
- `cargo audit` job in CI.
- `cargo fmt --check` and `clippy -D warnings` steps in CI.
- Clippy lint configuration. `[lints.clippy]` with `pedantic`, `nursery`, and `cargo` groups set to `warn`. `[lints.rust] unsafe_code = "deny"`.
- `no_std` documentation in the crate root. It notes that the crate is currently std-only. The `serde` alloc feature config does not make the crate `no_std`.
- `Varuint` module documentation. It explains the relationship between `Varuint` and the integer trait impls in `multi-trait`.
- `# Errors` doc section on `BaseEncoder::from_base_encoded`.
- `#[inline]` on `Deref`/`DerefMut` impls. It replaced `#[inline(always)]`.

### Changed

- Edition 2024. Updated from Rust 2021.
- `Varbytes::encode_into`. Replaced `v.append(&mut self.0.clone())` with `v.extend_from_slice(&self.0)`. This avoids cloning the entire payload.
- `Varbytes` serde `Serialize`. Replaced `v.append(&mut self.as_bytes().to_vec())` with `v.extend_from_slice(self.as_bytes())`. This avoids an intermediate allocation.
- `DetectedEncoder::from_base_encoded`. It now bails on the first strict decode success instead of collecting all successful decodings. This avoids O(n) redundant decodes and false positives from overlapping alphabets.
- `DetectedEncoder` doc comment. Fixed typos and formatting.
- Resolved all clippy pedantic, nursery, and cargo warnings across source.

## [1.0.2] - 2026-07-13

### Changed

- Updated `multi-base`, `multi-codec`, and `multi-trait` dependencies from path-based to published crates.io versions.
- Fixed codec name references after the multicodec table sync.

## [1.0.1] - 2026-07-13

### Fixed

- Fixed `use` import formatting in `src/serde/de.rs`, `src/varbytes.rs`, and `src/varuint.rs`. This is cosmetic. The `core::` imports were reformatted.

## [1.0.0] - 2026-07-13

### Changed

- Synced from the bettersign workspace (`bs-multiutil` 0.7.0).
- Renamed the crate from `bs-multiutil` to `multi-util`.
- Initial published release on crates.io as `multi-util`.

[1.2.0]: https://github.com/cryptidtech/multi-util/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/cryptidtech/multi-util/compare/v1.0.5...v1.1.0
[1.0.5]: https://github.com/cryptidtech/multi-util/compare/v1.0.4...v1.0.5
[1.0.4]: https://github.com/cryptidtech/multi-util/compare/v1.0.3...v1.0.4
[1.0.3]: https://github.com/cryptidtech/multi-util/compare/v1.0.0...v1.0.3
[1.0.2]: https://github.com/cryptidtech/multi-util/releases/tag/v1.0.2
[1.0.1]: https://github.com/cryptidtech/multi-util/releases/tag/v1.0.1
[1.0.0]: https://github.com/cryptidtech/multi-util/releases/tag/v1.0.0