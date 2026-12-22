//! The INI files of a mod: `mod.ini`, `config.ini` and the player's values. Sections and names ignore letter case, a
//! line that starts with `;` or `#` is a comment, and the first of two equal names counts.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub values: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ini {
    pub sections: Vec<Section>,
}

impl Ini {
    pub fn parse(bytes: &[u8]) -> Ini {
        let text = String::from_utf8_lossy(bytes);
        let mut ini = Ini::default();
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.is_empty() || line.starts_with([';', '#']) {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                ini.sections.push(Section { name: name.trim().to_string(), values: Vec::new() });
            } else if let (Some((name, value)), Some(section)) = (line.split_once('='), ini.sections.last_mut()) {
                section.values.push((name.trim().to_string(), value.trim().to_string()));
            }
        }
        ini
    }

    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }
}

impl Section {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub fn flag(&self, name: &str) -> bool {
        self.get(name) == Some("1")
    }

    /// The entries of a comma-separated value, without the empty ones.
    pub fn list(&self, name: &str) -> Vec<String> {
        let entries = self.get(name).unwrap_or("").split(',').map(str::trim);
        entries.filter(|e| !e.is_empty()).map(str::to_string).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_names_and_comments() {
        let ini =
            Ini::parse(b"\xef\xbb\xbflost = 1\r\n; no\r\n[ Mod ]\r\nId = a.b\r\nid = second\r\nx=y = z\r\nword\r\n");
        assert_eq!(ini.sections.len(), 1);
        let s = ini.section("mod").unwrap();
        assert_eq!((s.get("ID"), s.get("x"), s.get("word")), (Some("a.b"), Some("y = z"), None));
    }

    #[test]
    fn lists_drop_empty_entries() {
        let ini = Ini::parse(b"[m]\nr = a, ,b,\n");
        assert_eq!(ini.section("m").unwrap().list("r"), ["a", "b"]);
        assert!(ini.section("m").unwrap().list("none").is_empty());
    }
}
