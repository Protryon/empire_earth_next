//! Exercise production issuance on the page, including the largest catalog and serial.
use crate::keys::KeyIssuer;

crate::issued_keys! {
    Unit = Unit;
    Player = Player;
}

#[cfg_attr(all(target_arch = "wasm32", target_os = "unknown"), wasm_bindgen::prelude::wasm_bindgen)]
pub fn key_probe() -> Vec<u64> {
    let mut last = KeyIssuer::<Player>::in_catalog(u16::MAX);
    last.skip_to(u32::MAX - 1);
    vec![
        KeyIssuer::<Unit>::new().issue().raw(),
        KeyIssuer::<Unit>::in_catalog(1).issue().raw(),
        KeyIssuer::<Player>::new().issue().raw(),
        last.issue().raw(),
    ]
}

/// Exercise the return trip from a JS BigUint64Array to Rust, too.
#[cfg_attr(all(target_arch = "wasm32", target_os = "unknown"), wasm_bindgen::prelude::wasm_bindgen)]
pub fn key_roundtrip(values: &[u64]) -> bool {
    values == key_probe()
}

#[cfg(test)]
mod tests {
    #[test]
    fn issued_keys_preserve_the_kind_catalog_and_serial() {
        let keys = super::key_probe();
        assert_eq!(keys, [0x0f000000000001, 0x0f000100000001, 0x10000000000001, 0x10ffffffffffff]);
        assert!(super::key_roundtrip(&keys));
        assert!(!super::key_roundtrip(&[1, 1, 1, u64::from(u32::MAX)]));
    }
}
