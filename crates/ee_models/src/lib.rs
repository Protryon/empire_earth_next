//! Model records shared by simulation and rendering. The optional glTF
//! decoder consumes bytes and a caller-supplied buffer resolver.

#![forbid(unsafe_code)]

pub mod model_store;

/// A weapon mount is a named tag, never the mesh that owns it.
pub fn is_weapon_mount(name: &[u8]) -> bool {
    name.starts_with(b"weapon_mount")
}

/// A turret is a named mesh in the model hierarchy.
pub fn is_turret_name(name: &[u8]) -> bool {
    name.starts_with(b"turret_")
}

#[cfg(feature = "gltf")]
pub mod cem;
#[cfg(feature = "gltf")]
mod document;
#[cfg(feature = "gltf")]
mod export;
#[cfg(feature = "gltf")]
mod import;
#[cfg(feature = "gltf")]
mod json;

#[cfg(feature = "gltf")]
pub use import::{geometry, gltf_to_model, Geometry, Resolver};

#[cfg(all(test, feature = "gltf"))]
mod tests {
    /// Standard base64 for test documents' data URIs (with padding omitted, as cgltf reads exactly the declared size).
    pub(crate) fn base64(data: &[u8]) -> String {
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let n = (chunk[0] as u32) << 16
                | (chunk.get(1).copied().unwrap_or(0) as u32) << 8
                | chunk.get(2).copied().unwrap_or(0) as u32;
            out.push(ALPHABET[(n >> 18) as usize & 63] as char);
            out.push(ALPHABET[(n >> 12) as usize & 63] as char);
            if chunk.len() > 1 {
                out.push(ALPHABET[(n >> 6) as usize & 63] as char);
            }
            if chunk.len() > 2 {
                out.push(ALPHABET[n as usize & 63] as char);
            }
        }
        out
    }
}
