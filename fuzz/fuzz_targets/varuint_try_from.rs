#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_util::Varuint;

// The strict slice rule of the multiformats varint form: `TryFrom<&[u8]>`
// accepts exactly one varint of at most nine octets (63 bits, the family
// rule of multi-trait 2.0) and nothing else; every other input is a
// structured `Error`, never a panic. An accepted varint is its own minimal
// encoding, so it re-encodes into a byte string that does not outgrow the
// input and re-decodes to the same value.
fuzz_target!(|data: &[u8]| {
    if let Ok(value) = Varuint::<u64>::try_from(data) {
        let expected = *value;
        let minimal: Vec<u8> = Vec::from(value);
        assert!(minimal.len() <= data.len());
        let again =
            Varuint::<u64>::try_from(minimal.as_slice()).expect("varuint minimal re-encode");
        assert_eq!(*again, expected);
    }
});
