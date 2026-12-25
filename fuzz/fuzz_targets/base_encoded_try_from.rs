#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_util::{BaseEncoded, EncodingInfo, MultibaseEncoder, Varuint};

// The canonical multibase string rule: `BaseEncoded::try_from(&str)` under
// `MultibaseEncoder` decodes one canonically encoded multibase string and
// rejects a non-canonical body; every other input is a structured `Error`,
// never a panic. A decoded value re-encodes canonically and re-decodes to
// the same value under the same base.
fuzz_target!(|data: &[u8]| {
    if let Ok(s) = core::str::from_utf8(data) {
        if let Ok(encoded) = BaseEncoded::<Varuint<u64>, MultibaseEncoder>::try_from(s) {
            let text = encoded.to_string();
            let again = BaseEncoded::<Varuint<u64>, MultibaseEncoder>::try_from(text.as_str())
                .expect("canonical re-encode re-decodes");
            assert_eq!(*again, *encoded);
            assert_eq!(again.encoding(), encoded.encoding());
        }
    }
});
