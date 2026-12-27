//! Game data and the desktop setup form in match.json. The media index
//! and browser shell are independent from simulation compatibility.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Catalog {
    pub parts: Vec<Part>,
    /// Decoded by the shared Iced setup model in ee_game.
    pub setup: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub bytes: u32,
    pub files: Vec<(String, u32)>,
    /// SHA-256 of the original file bytes, concatenated in manifest order.
    /// Desktop installations can check their existing files without fetching a pack.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unpacked: String,
}

impl Catalog {
    pub fn data_id(&self) -> String {
        // Hash the typed manifest, including file boundaries. Blob names
        // are SHA-256 digests, checked on download by each client.
        let data = serde_json::to_vec(&self.parts).expect("catalog consists of strings and unsigned integers");
        format!("{}:{:x}", crate::duel::RULES, Sha256::digest(data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compatibility_checks_files_and_boundaries_independently_of_ui() {
        let mut doc = json!({
            "parts":[{"name":"a.pack","bytes":2,"files":[["/Data/db/units.csv",42]]}],
            "setup":{"title":"English"},
            "revision":"release-a",
        });
        let read = |doc: &serde_json::Value| serde_json::from_value::<Catalog>(doc.clone()).unwrap();
        let id = read(&doc).data_id();
        doc["revision"] = json!("release-b");
        doc["setup"]["title"] = json!("Local title");
        assert_eq!(read(&doc).data_id(), id);
        doc["parts"][0]["files"][0][1] = json!(43);
        assert_ne!(read(&doc).data_id(), id);
    }
}
