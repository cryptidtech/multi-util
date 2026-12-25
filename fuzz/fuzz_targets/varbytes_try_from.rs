#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_util::Varbytes;

// The strict slice rule of the multiformats varbytes form: `TryFrom<&[u8]>`
// accepts one varint length prefix and exactly that much content and
// nothing else, and a length above the cap of the type or the input rejects
// without allocating; every other input is a structured `Error`, never a
// panic. An accepted varbytes re-encodes into its wire form, which does not
// outgrow the input, and re-decodes to the same content.
fuzz_target!(|data: &[u8]| {
    if let Ok(value) = Varbytes::try_from(data) {
        let contents = value.as_bytes().to_vec();
        let wire: Vec<u8> = Vec::from(value);
        assert!(wire.len() <= data.len());
        let again = Varbytes::try_from(wire.as_slice()).expect("varbytes minimal re-encode");
        assert_eq!(again.as_bytes(), contents.as_slice());
    }
});
