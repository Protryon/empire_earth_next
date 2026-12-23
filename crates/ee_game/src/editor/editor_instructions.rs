//! Scenario Instructions draft. Preserve the original scenario bytes until a field is edited, including the
//! hidden Aftermath field and references to media missing from this installation.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Instructions {
    pub first_index: u32,
    pub files: [Media; 3],
    pub texts: [Vec<u8>; 4],
    pub localization: Vec<u8>,
}

/// A file the Instructions tab picks from a list, in the order of [`Instructions::files`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaFile {
    Map,
    Movie,
    Sound,
}

impl MediaFile {
    pub const ALL: [Self; 3] = [Self::Map, Self::Movie, Self::Sound];

    pub(crate) fn by_id(id: u32) -> Option<Self> {
        match id {
            0x44d => Some(Self::Map),
            0x44f => Some(Self::Movie),
            0x451 => Some(Self::Sound),
            _ => None,
        }
    }
}

/// A text of the Instructions tab: the first four in the order of [`Instructions::texts`], then the file name of the
/// localized texts. No page shows the aftermath.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextField {
    Instructions,
    Aftermath,
    Hints,
    History,
    Localization,
}

impl TextField {
    /// The History box shares the original Hints control id. The scripts address it by an id of its own.
    pub(crate) const HISTORY_ID: u32 = 0x1_0457;

    pub(crate) fn by_id(id: u32) -> Option<Self> {
        match id {
            0x453 => Some(Self::Instructions),
            0x455 => Some(Self::Aftermath),
            0x457 => Some(Self::Hints),
            Self::HISTORY_ID => Some(Self::History),
            0x45b => Some(Self::Localization),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Media {
    pub name: Vec<u8>,
    names: Vec<Vec<u8>>,
}

impl Media {
    pub fn refresh(&mut self, mut names: Vec<Vec<u8>>, extension: &[u8]) {
        names.retain(|n| {
            n.get(n.len().saturating_sub(extension.len())..).is_some_and(|s| s.eq_ignore_ascii_case(extension))
        });
        self.names = names;
    }

    fn listed(&self) -> Option<usize> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(&self.name))
    }

    pub fn lines(&self, none: String) -> Vec<String> {
        let mut lines = vec![none];
        lines.extend(self.names.iter().map(|n| String::from_utf8_lossy(n).into_owned()));
        if !self.name.is_empty() && self.listed().is_none() {
            lines.push(String::from_utf8_lossy(&self.name).into_owned());
        }
        lines
    }

    pub fn selection(&self) -> usize {
        if self.name.is_empty() {
            0
        } else {
            1 + self.listed().unwrap_or(self.names.len())
        }
    }

    pub fn pick(&mut self, index: usize) {
        if index == 0 {
            self.name.clear();
        } else if let Some(name) = self.names.get(index - 1) {
            self.name.clone_from(name);
        }
    }
}

impl Instructions {
    pub fn field(&self, field: TextField) -> &[u8] {
        match field {
            TextField::Localization => &self.localization,
            _ => &self.texts[field as usize],
        }
    }

    pub fn edit(&mut self, field: TextField, value: Vec<u8>) {
        *match field {
            TextField::Localization => &mut self.localization,
            _ => &mut self.texts[field as usize],
        } = value;
    }

    pub fn load_localization(&mut self, file: &[u8], readable: bool) {
        self.localization.clear();
        if readable && file.len() >= 4 {
            self.localization.extend_from_slice(&file[..file.len() - 4]);
        }
    }
}

pub(crate) fn help_at(x: i32, y: i32) -> Option<i64> {
    match (x, y) {
        (20..170, 494..514) => Some(11001),
        (20..170, 516..536) => Some(11002),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_action_help_respects_the_gap_between_buttons() {
        assert_eq!(help_at(40, 510), Some(11001));
        assert_eq!(help_at(40, 515), None);
        assert_eq!(help_at(40, 520), Some(11002));
    }

    #[test]
    fn media_refresh_preserves_missing_and_mixed_case_references() {
        assert_eq!(MediaFile::by_id(0x451), Some(MediaFile::Sound));
        assert_eq!(MediaFile::by_id(0x452), None);
        let mut media = Media { name: b"custom.JPG".to_vec(), ..Media::default() };
        media.refresh(vec![b"other.jpg".to_vec(), b"other.jpg.bak".to_vec()], b".jpg");
        assert_eq!(media.lines("None".into()), ["None", "other.jpg", "custom.JPG"]);
        assert_eq!(media.selection(), 2);
        media.refresh(vec![b"custom.jpg".to_vec(), b"other.JPG".to_vec()], b".jpg");
        assert_eq!(media.selection(), 1);
        assert_eq!(media.name, b"custom.JPG");
        media.pick(2);
        assert_eq!(media.name, b"other.JPG");
        media.pick(0);
        assert!(media.name.is_empty());
    }

    #[test]
    fn independent_texts_keep_hidden_aftermath_and_only_load_readable_exports() {
        let mut draft = Instructions::default();
        for (index, id) in [0x453, 0x455, 0x457, TextField::HISTORY_ID].into_iter().enumerate() {
            draft.edit(TextField::by_id(id).unwrap(), vec![index as u8 + 65, b'\n', 0xe9]);
        }
        draft.edit(TextField::History, b"first\nsecond".to_vec());
        assert_eq!(draft.field(TextField::Aftermath), b"B\n\xe9");
        assert_eq!(draft.field(TextField::Hints), b"C\n\xe9");
        assert_eq!(draft.field(TextField::History), b"first\nsecond");
        draft.load_localization(b"scenario.en.lcl", true);
        assert_eq!(draft.localization, b"scenario.en");
        draft.load_localization(b"missing.lcl", false);
        assert!(draft.localization.is_empty());
    }
}
