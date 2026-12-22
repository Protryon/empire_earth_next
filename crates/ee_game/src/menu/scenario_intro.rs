//! The scenario's introduction: its texts, its map picture and its sound, and what its screen was opened for. The
//! screens' mailbox owns it, from its first use on.

use crate::menu::scenario_screens::{IntroFlags, IntroPage};
use ee_base::fs::FileHandle;

/// A scenario's media strings: the aftermath, the hints, the history, the movie, the sound, the instructions and the
/// map.
pub(crate) type MediaStrings = [Vec<u8>; 7];
const HINTS: usize = 1;
const HISTORY: usize = 2;
const SOUND: usize = 4;
const INSTRUCTIONS: usize = 5;
const MAP: usize = 6;

/// The introduction's files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntroFile {
    /// The map's picture.
    Map,
    /// The scenario itself, a save's or a campaign's.
    Scenario,
    Sound,
}

#[derive(Default)]
pub(crate) struct ScenarioIntro {
    pub(crate) flags: IntroFlags,
    media: MediaStrings,
    map: FileHandle,
    scenario: FileHandle,
    sound: FileHandle,
}

impl ScenarioIntro {
    fn file(&mut self, which: IntroFile) -> &mut FileHandle {
        match which {
            IntroFile::Map => &mut self.map,
            IntroFile::Scenario => &mut self.scenario,
            IntroFile::Sound => &mut self.sound,
        }
    }

    /// Each string up to its first 0 byte.
    pub(crate) fn set_media(&mut self, media: MediaStrings) {
        self.media = media.map(|text| super::form_managers::CampaignManager::text(&text));
    }

    /// The sound's and the map's names below the campaign's scenario prefix.
    pub(crate) fn prefix_media(&mut self, prefix: &[u8]) {
        for which in [SOUND, MAP] {
            let name = [prefix, &self.media[which]].concat();
            self.media[which] = super::form_managers::CampaignManager::text(&name);
        }
    }

    pub(crate) fn text(&self, page: IntroPage) -> &[u8] {
        &self.media[match page {
            IntroPage::Briefing => INSTRUCTIONS,
            IntroPage::Hints => HINTS,
            IntroPage::History => HISTORY,
        }]
    }

    fn has_text(&self) -> bool {
        [IntroPage::Briefing, IntroPage::Hints, IntroPage::History].iter().any(|&page| !self.text(page).is_empty())
    }
}

/// The introduction and the game's files. No file call is made while the introduction is borrowed.
pub(crate) trait IntroFiles {
    fn with<R>(&mut self, f: impl FnOnce(&mut ScenarioIntro) -> R) -> R;
    /// The file `path` on the data path.
    fn find(&mut self, path: &[u8]) -> Option<FileHandle>;
    fn name(&mut self, file: FileHandle) -> Vec<u8>;
    /// Makes `to` name the file `from` names.
    fn assign(&mut self, to: FileHandle, from: FileHandle);
    fn delete(&mut self, file: FileHandle);
}

/// Sets the file `which`, the old one deleted.
pub(crate) fn set_file(h: &mut impl IntroFiles, which: IntroFile, file: FileHandle) {
    let old = h.with(|intro| std::mem::replace(intro.file(which), file));
    if !old.is_null() {
        h.delete(old);
    }
}

pub(crate) fn delete_files(h: &mut impl IntroFiles) {
    for which in [IntroFile::Map, IntroFile::Scenario, IntroFile::Sound] {
        set_file(h, which, FileHandle::NULL);
    }
}

/// Finds the file `which` again by its name: the map's picture (.jpg, else .png) and the scenario in Scenarios, the
/// scenario else on the data path, the sound (.mp3) in Sounds. `None` when it is not found, and for a scenario that
/// was not set.
pub(crate) fn open(h: &mut impl IntroFiles, which: IntroFile) -> Option<FileHandle> {
    let paths = match which {
        IntroFile::Map => {
            let name = h.with(|intro| intro.media[MAP].clone());
            [&b".jpg"[..], b".png"].map(|extension| [b"Scenarios\\", &name[..], extension].concat()).to_vec()
        }
        IntroFile::Scenario => {
            let file = h.with(|intro| intro.scenario);
            if file.is_null() {
                return None;
            }
            let name = h.name(file);
            vec![[b"Scenarios\\", &name[..]].concat(), name]
        }
        IntroFile::Sound => vec![h.with(|intro| [b"Sounds\\", &intro.media[SOUND][..], b".mp3"].concat())],
    };
    set_file(h, which, FileHandle::NULL);
    let found = paths.iter().find_map(|path| h.find(path))?;
    h.with(|intro| *intro.file(which) = found);
    Some(found)
}

/// Finds the file `which` and makes `to` name it; false when it is not found.
pub(crate) fn open_into(h: &mut impl IntroFiles, which: IntroFile, to: FileHandle) -> bool {
    let found = open(h, which);
    if let Some(file) = found {
        h.assign(to, file);
    }
    found.is_some()
}

/// Whether there is anything to show or play: a text, the map or the sound.
pub(crate) fn has_media(h: &mut impl IntroFiles) -> bool {
    h.with(|intro| intro.has_text()) || open(h, IntroFile::Map).is_some() || open(h, IntroFile::Sound).is_some()
}

/// `to` assigned the name of `from`; its open and search state is reset, also when they are the same file.
fn assign_spec(to: FileHandle, from: FileHandle) {
    let name = from.with(|f| ee_base::fs::spec::TempSpec::clone_from(f.spec()));
    to.with(|f| f.spec_mut().assign(&name.0));
}

/// The game's introduction.
#[cfg(not(test))]
pub(crate) mod live {
    use super::*;
    use crate::iced_ui::with_scenario_intro;
    use crate::ui_host::game_cpp::{EeScreensShimOut, IntroFlag};
    use crate::ui_host::{fs_direct, str_direct};

    struct Files;

    impl IntroFiles for Files {
        fn with<R>(&mut self, f: impl FnOnce(&mut ScenarioIntro) -> R) -> R {
            with_scenario_intro(f)
        }
        fn find(&mut self, path: &[u8]) -> Option<FileHandle> {
            fs_direct::find_data_file(path).ok()
        }
        fn name(&mut self, file: FileHandle) -> Vec<u8> {
            file.file_name()
        }
        fn assign(&mut self, to: FileHandle, from: FileHandle) {
            assign_spec(to, from);
        }
        fn delete(&mut self, file: FileHandle) {
            fs_direct::spec_delete(file);
        }
    }

    pub(crate) fn delete_files() {
        super::delete_files(&mut Files);
    }
    pub(crate) fn set_scenario(file: FileHandle) {
        set_file(&mut Files, IntroFile::Scenario, file);
    }
    pub(crate) fn open_map() -> bool {
        open(&mut Files, IntroFile::Map).is_some()
    }
    pub(crate) fn open_sound() -> bool {
        open(&mut Files, IntroFile::Sound).is_some()
    }
    pub(crate) fn map_into(file: FileHandle) {
        open_into(&mut Files, IntroFile::Map, file);
    }
    pub(crate) fn sound_into(file: FileHandle) {
        open_into(&mut Files, IntroFile::Sound, file);
    }
    pub(crate) fn scenario_into(file: FileHandle) -> bool {
        open_into(&mut Files, IntroFile::Scenario, file)
    }
    pub(crate) fn has_media() -> bool {
        super::has_media(&mut Files)
    }

    pub(crate) fn prefix_media() {
        let mut prefix = Vec::new();
        str_direct::scenario_prefix(EeScreensShimOut::of(&mut prefix));
        with_scenario_intro(|intro| intro.prefix_media(&prefix));
    }
    fn text(page: IntroPage, out: EeScreensShimOut) {
        with_scenario_intro(|intro| out.0.extend_from_slice(intro.text(page)));
    }
    pub(crate) fn briefing(out: EeScreensShimOut) {
        text(IntroPage::Briefing, out);
    }
    pub(crate) fn hints(out: EeScreensShimOut) {
        text(IntroPage::Hints, out);
    }
    pub(crate) fn history(out: EeScreensShimOut) {
        text(IntroPage::History, out);
    }

    pub(crate) fn in_game() -> bool {
        with_scenario_intro(|intro| intro.flags.in_game)
    }
    pub(crate) fn loading() -> bool {
        with_scenario_intro(|intro| intro.flags.loading)
    }
    pub(crate) fn campaign() -> bool {
        with_scenario_intro(|intro| intro.flags.campaign)
    }
    pub(crate) fn scroll_to_end() -> bool {
        with_scenario_intro(|intro| intro.flags.scroll_to_end)
    }
    pub(crate) fn set_flag(flag: IntroFlag, value: bool) {
        with_scenario_intro(|intro| {
            *match flag {
                IntroFlag::InGame => &mut intro.flags.in_game,
                IntroFlag::LoadingFromGame => &mut intro.flags.loading,
                IntroFlag::Campaign => &mut intro.flags.campaign,
                IntroFlag::ScrollToEnd => &mut intro.flags.scroll_to_end,
            } = value;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files `present` has, each opened as its place in the list and 1.
    #[derive(Default)]
    struct Disk {
        intro: ScenarioIntro,
        present: Vec<&'static [u8]>,
        log: Vec<String>,
    }

    impl IntroFiles for Disk {
        fn with<R>(&mut self, f: impl FnOnce(&mut ScenarioIntro) -> R) -> R {
            f(&mut self.intro)
        }
        fn find(&mut self, path: &[u8]) -> Option<FileHandle> {
            self.log.push(format!("find {}", String::from_utf8_lossy(path)));
            self.present.iter().position(|p| *p == path).map(|i| FileHandle::from_raw(i + 1))
        }
        fn name(&mut self, _: FileHandle) -> Vec<u8> {
            b"s.scn".to_vec()
        }
        fn assign(&mut self, to: FileHandle, from: FileHandle) {
            self.log.push(format!("{to:?} = {from:?}"));
        }
        fn delete(&mut self, file: FileHandle) {
            self.log.push(format!("delete {file:?}"));
        }
    }

    fn disk(present: &[&'static [u8]]) -> Disk {
        let mut disk = Disk { present: present.to_vec(), ..Disk::default() };
        disk.intro.media[MAP] = b"m".to_vec();
        disk.intro.media[SOUND] = b"v".to_vec();
        disk
    }

    const OLD: FileHandle = FileHandle::from_raw(9);
    const TO: FileHandle = FileHandle::from_raw(8);

    #[test]
    fn every_file_is_deleted_once() {
        let mut h = disk(&[]);
        h.intro.map = OLD;
        h.intro.sound = TO;
        delete_files(&mut h);
        delete_files(&mut h);
        assert_eq!(h.log, ["delete FileHandle(9)", "delete FileHandle(8)"]);
        set_file(&mut h, IntroFile::Scenario, OLD);
        set_file(&mut h, IntroFile::Scenario, TO);
        assert_eq!((h.intro.scenario, h.log.last().unwrap().as_str()), (TO, "delete FileHandle(9)"));
    }

    #[test]
    fn the_map_is_a_jpeg_or_a_png() {
        let mut h = disk(&[b"Scenarios\\m.png"]);
        h.intro.map = OLD;
        assert!(open_into(&mut h, IntroFile::Map, TO));
        assert_eq!(
            h.log,
            ["delete FileHandle(9)", "find Scenarios\\m.jpg", "find Scenarios\\m.png", "FileHandle(8) = FileHandle(1)"]
        );
        assert_eq!(h.intro.map, FileHandle::from_raw(1));
        let mut h = disk(&[b"Scenarios\\m.png", b"Scenarios\\m.jpg"]);
        assert_eq!(open(&mut h, IntroFile::Map), Some(FileHandle::from_raw(2)));
    }

    #[test]
    fn a_missing_sound_leaves_the_target_alone() {
        let mut h = disk(&[]);
        h.intro.sound = OLD;
        assert!(!open_into(&mut h, IntroFile::Sound, TO));
        assert_eq!(h.log, ["delete FileHandle(9)", "find Sounds\\v.mp3"]);
        assert!(h.intro.sound.is_null());
    }

    #[test]
    fn the_scenario_is_found_again_by_name_or_on_the_data_path() {
        let mut h = disk(&[b"s.scn"]);
        assert_eq!(open(&mut h, IntroFile::Scenario), None);
        assert!(h.log.is_empty());
        h.intro.scenario = OLD;
        assert!(open_into(&mut h, IntroFile::Scenario, TO));
        assert_eq!(
            h.log,
            ["delete FileHandle(9)", "find Scenarios\\s.scn", "find s.scn", "FileHandle(8) = FileHandle(1)"]
        );
    }

    #[test]
    fn files_are_looked_for_only_without_a_text() {
        for which in [HINTS, HISTORY, INSTRUCTIONS] {
            let mut h = disk(&[]);
            h.intro.media[which] = b"text".to_vec();
            assert!(has_media(&mut h));
            assert!(h.log.is_empty());
        }
        assert!(!has_media(&mut disk(&[])));
        assert!(has_media(&mut disk(&[b"Scenarios\\m.jpg"])));
        assert!(has_media(&mut disk(&[b"Sounds\\v.mp3"])));
    }

    #[test]
    fn a_prefix_only_changes_the_sound_and_map_names() {
        let mut intro = ScenarioIntro::default();
        let mut media: MediaStrings = std::array::from_fn(|_| b"original\0rest".to_vec());
        media[MAP] = "東京".as_bytes().to_vec();
        media[SOUND].clear();
        intro.set_media(media);
        intro.prefix_media(b"folder/");
        assert_eq!(intro.media[SOUND], b"folder/");
        assert_eq!(intro.media[MAP], "folder/東京".as_bytes());
        for page in [IntroPage::Briefing, IntroPage::Hints, IntroPage::History] {
            assert_eq!(intro.text(page), b"original");
        }
    }

    #[test]
    fn an_assigned_file_keeps_the_name_and_resets_its_access() {
        use ee_base::fs::spec::TempSpec;
        let mut source = TempSpec::new();
        source.0.volume.assign_bytes(b"disk");
        source.0.directory.assign_bytes(b"scenarios/");
        source.0.file.assign_bytes(b"test.scn");
        let target = TempSpec::new();
        let read_access = target.0.file_access;
        let to = FileHandle::own(target);
        let from = FileHandle::own(source);
        assign_spec(to, from);
        from.with(|f| f.spec_mut().file.assign_bytes(b"other.scn"));
        from.free();
        to.with(|f| f.spec_mut().file_access = 2);
        assign_spec(to, to);
        let target = to.release().expect("an owned spec");
        assert_eq!(target.0.volume.bytes(), b"disk");
        assert_eq!(target.0.directory.bytes(), b"scenarios/");
        assert_eq!(target.0.file.bytes(), b"test.scn");
        assert_eq!(target.0.file_access, read_access);
    }
}
