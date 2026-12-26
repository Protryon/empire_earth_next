//! The simulation packs and two-player starts from match.json. Labels,
//! single-player scenarios, shell code, audio and texture quality have no
//! influence on which two players can share an opening.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Catalog {
    pub parts: Vec<Part>,
    pub duels: Vec<Opening>,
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

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Opening {
    pub key: String,
    pub kind: String,
    pub age: usize,
    pub name: String,
    pub bytes: u32,
}

impl Catalog {
    pub fn data_id(&self) -> String {
        // Hash the typed manifest, including file boundaries. Blob names
        // are SHA-256 digests, checked on download by each client.
        let data = serde_json::to_vec(self).expect("catalog consists of strings and unsigned integers");
        format!("{}:{:x}", crate::duel::RULES, Sha256::digest(data))
    }

    pub fn map_names(&self) -> Vec<String> {
        let mut maps = Vec::new();
        for item in &self.duels {
            if !maps.contains(&item.kind) {
                maps.push(item.kind.clone());
            }
        }
        maps
    }

    pub fn opening(&self, map: usize, age: usize) -> Option<&Opening> {
        let kind = self.map_names().into_iter().nth(map)?;
        self.duels.iter().find(|start| start.age == age && start.kind == kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn check_game_data_and_ordered_duels_only() {
        let mut doc = json!({
            "parts":[{"name":"a.pack","bytes":2,"files":[["/Data/db/units.csv",42]]}],
            "duels":[{"key":"first","kind":"Test","age":0,"name":"a.ees","bytes":5}],
            "revision":"release-a",
        });
        let read = |doc: &serde_json::Value| serde_json::from_value::<Catalog>(doc.clone()).unwrap();
        let initial = read(&doc);
        assert_eq!(initial.opening(0, 0).unwrap().key, "first");
        assert!(initial.opening(1, 0).is_none() && initial.opening(0, 1).is_none());
        let id = initial.data_id();
        doc["revision"] = json!("release-b");
        doc["maps"] = json!([]);
        doc["duels"][0]["title"] = json!("Local title");
        assert_eq!(read(&doc).data_id(), id);
        doc["duels"][0]["name"] = json!("other.ees");
        assert_ne!(read(&doc).data_id(), id);
        doc["duels"][0]["name"] = json!("a.ees");
        doc["parts"][0]["files"][0][1] = json!(43);
        assert_ne!(read(&doc).data_id(), id);
    }
}
