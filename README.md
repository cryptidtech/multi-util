[![](https://img.shields.io/badge/made%20by-Cryptid%20Technologies-gold.svg?style=flat-square)][CRYPTID]
[![](https://img.shields.io/badge/project-provenance-purple.svg?style=flat-square)][PROVENANCE]
[![](https://img.shields.io/badge/project-multiformats-blue.svg?style=flat-square)][MULTIFORMATS]
![](https://github.com/cryptidtech/multiutil/actions/workflows/rust.yml/badge.svg)

# multi-util

Traits, types, and functions to construct multiformat types.

The serde module carries the two wire forms of the wrappers: `serde::multiformats` (the unsigned varint and the length-prefixed varbytes) and `serde::vbare` (the sealed, versioned VBARE message).

## Features

- `no_std` support. The crate works in `no_std` environments with `alloc`.
- Zero unsafe code. `[lints.rust] unsafe_code = "forbid"` in `Cargo.toml` forbids it at the crate root.
- DoS protection. The `Varbytes` decode path enforces a decoded-size cap and a buffer-length check.
- Configurable decoded-size cap. Use `VarbytesMax<N>` to set a custom cap at the type level. The default `Varbytes` alias uses 16 MiB.

## Install

Add this to your `Cargo.toml`:

```toml
[dependencies]
multi-util = "3.0"
```

For `no_std` environments, disable the default features and keep the `multiformats` form:

```toml
[dependencies]
multi-util = { version = "3.0", default-features = false, features = ["multiformats"] }
```

To use serde under `no_std`, enable `serde` together with `multiformats`:

```toml
[dependencies]
multi-util = { version = "3.0", default-features = false, features = ["multiformats", "serde"] }
```

To use serde over the sealed VBARE form, turn off the default features, which carry `multiformats`:

```toml
[dependencies]
multi-util = { version = "3.0", default-features = false, features = ["std", "serde", "vbare"] }
```

MSRV: Rust 1.99 (Edition 2024).

## Feature Flags

| Feature | Default | Effect |
|---|---|---|
| `std` | on | `std` support. It pulls in the `std`-gated features of `multi-base`, `multi-codec`, `multi-trait`, `thiserror`, and `serde`. |
| `multiformats` | on | The multiformats wire form in `serde::multiformats`. With `serde`, binary formats carry the unsigned varint of a `Varuint` and the length-prefixed varbytes of a `Varbytes`. |
| `serde` | on | The serde traits of `BaseEncoded`, `Varuint`, and `Varbytes(Max)`. Needs exactly one of `multiformats` and `vbare`. |
| `vbare` | off | The sealed VBARE wire form in `serde::vbare`: `VbareValue` with `seal` and `open`. Needs `std`. |

The serde traits need exactly one wire form. A build with `serde` and neither or both of `multiformats` and `vbare` does not compile. Without `serde`, a build can carry both forms:

```toml
[dependencies]
multi-util = { version = "3.0", default-features = false, features = ["std", "multiformats", "vbare"] }
```

The `multi-trait` conversions of the wrappers (`Vec<u8>` from, `TryFrom<&[u8]>`, `TryDecodeFrom`, `EncodeInto`) stay unconditional: they always carry the varint and varbytes bytes whatever the feature set.

## BaseEncoded

The `BaseEncoded` smart pointer wraps any multiformat type that implements the `EncodingInfo` trait. `BaseEncoded` handles base encoding of the inner value. It uses the [Multibase][MULTIBASE] text encoding systems.

## CodecInfo

The `CodecInfo` trait lets a multiformat type expose its [Multicodec][MULTICODEC] value to code that uses this trait.

## Varuint

`Varuint` is an implementation of a [variable length, unsigned integer][VARUINT]. It is common to all multiformat protocols and types.

## Varbytes

`Varbytes` is a `Varuint` followed by a binary octet array of equal length. It is a common way to encode arbitrary binary data. Any code can skip over the data if it does not know how, or does not want, to process it.

```
<varbytes> ::= <varuint> N(OCTET)
                    ^        ^
                   /          \
           count of            variable number
             octets            of octets
```

### Decoded-Size Caps

`Varbytes::try_decode_from` and the serde `Varbytes` path enforce two caps on untrusted wire data:

- `DEFAULT_MAX = 16 MiB`. This is the most bytes a single decoded `Varbytes` value can allocate. If the length prefix claims more, the decode returns `Error::InputTooLarge`.
- Buffer-length check. If the length prefix claims more bytes than remain in the buffer, the decode returns `Error::InsufficientData`. This prevents an out-of-bounds read.

The serde path routes all visitor impls through the wire form of the build. The path runs both checks before it slices the buffer.

### Configurable Cap (A4)

The decoded-size cap is configurable at the type level. `VarbytesMax<const MAX: usize>` is the generic struct. `Varbytes` is a type alias for `VarbytesMax<DEFAULT_MAX>` (16 MiB). To set a custom cap, instantiate `VarbytesMax<N>` directly:

```rust
use multi_util::varbytes::VarbytesMax;

// A Varbytes that rejects payloads over 1024 bytes.
type SmallVarbytes = VarbytesMax<1024>;
```

The `MAX` const generic sets the maximum decoded size. `try_decode_from` and the serde `Deserialize` impl both enforce it. The crate exports `deserialize_varbytes_with_max(deserializer, max)` for a per-field override without a distinct type.

## The Sealed VBARE Form

The `vbare` feature gives the sealed VBARE wire in `serde::vbare` through the `VbareValue` trait. A wrapper `seal`s to the schema version as a little-endian `u16` and then the BARE body of the value: a `uint` varint for a `Varuint`, and BARE `data` (`varuint` length, then content) for a `Varbytes`:

```rust
use multi_util::prelude::{Varuint, VbareValue};

assert_eq!(Varuint(300_u64).seal(), [0x01, 0x00, 0xAC, 0x02]);
```

`open` is the inverse, and it rejects a truncated input, an unknown version, a non-shortest varint, a varint above 64 bits, trailing bytes behind the body, and a body above the range of the numeric type through `WireError`. The sealed bytes of a `Varbytes` are its varbytes bytes behind the header.

## Serde Integration

With the `serde` feature, a binary format carries the bytes of the one wire form that the build enables, so a build takes exactly one of `multiformats` and `vbare`. A human-readable format carries a `BaseEncoded` value as its multibase string. One serialized value is exactly one wire form, so a byte string with trailing bytes behind the value rejects.

## Security

See [SECURITY.md](SECURITY.md) for the full security policy.

- `[lints.rust] unsafe_code = "forbid"` in `Cargo.toml` forbids unsafe code at the crate root.
- All errors return `Result`. No path panics on invalid input.
- The `Varbytes` decode path enforces `DEFAULT_MAX` (16 MiB) and a buffer-length check. This mitigates CWE-400 and CWE-125.

[CRYPTID]: https://cryptid.tech/
[PROVENANCE]: https://github.com/cryptidtech/provenance-specifications/
[MULTIFORMATS]: https://github.com/multiformats/multiformats/
[MULTIBASE]: https://github.com/multiformats/multibase
[MULTICODEC]: https://github.com/multiformats/multicodec
[VARUINT]: https://github.com/multiformats/unsigned-varint