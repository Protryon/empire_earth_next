//! The scenario's introduction: its texts, its map picture and its sound, and what its screen was opened for. The
//! screens' mailbox owns it, from its first use on.

use crate::menu::form_managers::CampaignManager;
use crate::menu::scenario_screens::{IntroFlags, IntroPage};
use crate::ui_runtime::world_form::FormKey;
use ee_base::fs::spec::TempSpec;
use ee_sim::scenario::elements::EESMMediaStrings;
use ee_sim::wide_text::WideText;

/// What the introduction shows and plays of a scenario's media strings.
#[derive(Default)]
struct Media {
    instructions: Vec<u8>,
    hints: Vec<u8>,
    history: Vec<u8>,
    /// The names of the sound and of the map's picture.
    sound: Vec<u8>,
    map: Vec<u8>,
}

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
    media: Media,
    /// The scenario's file name.
    scenario: Option<Vec<u8>>,
    /// The scenario as last found, for the game that starts with it.
    found: Option<TempSpec>,
    /// The form of the running game that the scenarios' list was opened from: its Cancel goes back there.
    game_form: Option<FormKey>,
}

impl ScenarioIntro {
    /// Each string up to its first 0 byte.
    pub(crate) fn set_media(&mut self, media: &EESMMediaStrings) {
        let text = |text: &WideText| CampaignManager::text(text.bytes());
        self.media = Media {
            instructions: text(&media.instructions),
            hints: text(&media.hints),
            history: text(&media.history),
            sound: text(&media.sound_file),
            map: text(&media.map_file),
        };
    }

    /// The sound's and the map's names below the campaign's scenario prefix.
    pub(crate) fn prefix_media(&mut self, prefix: &[u8]) {
        for name in [&mut self.media.sound, &mut self.media.map] {
            *name = CampaignManager::text(&[prefix, &name[..]].concat());
        }
    }

    pub(crate) fn text(&self, page: IntroPage) -> &[u8] {
        match page {
            IntroPage::Briefing => &self.media.instructions,
            IntroPage::Hints => &self.media.hints,
            IntroPage::History => &self.media.history,
        }
    }

    fn has_text(&self) -> bool {
        [IntroPage::Briefing, IntroPage::Hints, IntroPage::History].iter().any(|&page| !self.text(page).is_empty())
    }
}

/// The introduction and the game's files. No file call is made while the introduction is borrowed.
pub(crate) trait IntroFiles {
    fn with<R>(&mut self, f: impl FnOnce(&mut ScenarioIntro) -> R) -> R;
    /// The file `path` on the data path.
    fn find(&mut self, path: &[u8]) -> Option<TempSpec>;
}

/// Finds the file `which` by its name: the map's picture (.jpg, else .png) and the scenario in Scenarios, the scenario
/// else on the data path, the sound (.mp3) in Sounds. `None` when it is not found, and for a scenario that was not set.
/// A scenario is known by the name it was found by from then on, and not at all when it was not found.
pub(crate) fn open(h: &mut impl IntroFiles, which: IntroFile) -> Option<TempSpec> {
    let paths = match which {
        IntroFile::Map => {
            let name = h.with(|intro| intro.media.map.clone());
            [&b".jpg"[..], b".png"].map(|extension| [b"Scenarios\\", &name[..], extension].concat()).to_vec()
        }
        IntroFile::Scenario => {
            let name = h.with(|intro| intro.scenario.take())?;
            vec![[b"Scenarios\\", &name[..]].concat(), name]
        }
        IntroFile::Sound => vec![h.with(|intro| [b"Sounds\\", &intro.media.sound[..], b".mp3"].concat())],
    };
    let found = paths.iter().find_map(|path| h.find(path))?;
    if which == IntroFile::Scenario {
        h.with(|intro| intro.scenario = Some(found.0.file.bytes().to_vec()));
    }
    Some(found)
}

/// Whether there is anything to show or play: a text, the map or the sound.
pub(crate) fn has_media(h: &mut impl IntroFiles) -> bool {
    h.with(|intro| intro.has_text()) || open(h, IntroFile::Map).is_some() || open(h, IntroFile::Sound).is_some()
}

/// The game's introduction.
#[cfg(not(test))]
pub(crate) mod live {
    use super::*;
    use crate::iced_ui::with_scenario_intro;
    use crate::ui_host::game_cpp::{EeScreensShimOut, EeScreensShimText, IntroFlag};
    use crate::ui_host::str_direct;

    struct Files;

    impl IntroFiles for Files {
        fn with<R>(&mut self, f: impl FnOnce(&mut ScenarioIntro) -> R) -> R {
            with_scenario_intro(f)
        }
        fn find(&mut self, path: &[u8]) -> Option<TempSpec> {
            crate::gamecpp::startup::with_data_path(|data| data.find_owned(path))?.ok().map(|found| found.into_spec())
        }
    }

    pub(crate) fn forget_scenario() {
        with_scenario_intro(|intro| intro.scenario = None);
    }
    /// The scenario's file name.
    pub(crate) fn set_scenario(name: EeScreensShimText) {
        with_scenario_intro(|intro| intro.scenario = Some(name.bytes().to_vec()));
    }
    pub(crate) fn has_map() -> bool {
        open(&mut Files, IntroFile::Map).is_some()
    }
    pub(crate) fn has_sound() -> bool {
        open(&mut Files, IntroFile::Sound).is_some()
    }
    /// The file name of the map's picture; nothing when it is not found.
    pub(crate) fn map_name(out: EeScreensShimOut) {
        name(IntroFile::Map, out);
    }
    pub(crate) fn sound_name(out: EeScreensShimOut) {
        name(IntroFile::Sound, out);
    }
    fn name(which: IntroFile, out: EeScreensShimOut) {
        if let Some(found) = open(&mut Files, which) {
            out.0.extend_from_slice(found.0.file.bytes());
        }
    }
    /// Finds the scenario and keeps it for [`found_scenario`]; false, and the last one kept, when it is not found.
    pub(crate) fn find_scenario() -> bool {
        let Some(found) = open(&mut Files, IntroFile::Scenario) else { return false };
        with_scenario_intro(|intro| intro.found = Some(found));
        true
    }
    /// The scenario [`find_scenario`] last found; without one, no file in the startup folder.
    pub(crate) fn found_scenario() -> TempSpec {
        with_scenario_intro(|intro| intro.found.as_ref().map(|found| TempSpec::clone_from(&found.0)))
            .unwrap_or_else(TempSpec::startup)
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

    /// Remembers the main game's form for [`open_game_form`].
    pub(crate) fn keep_game_form() {
        let form = crate::ui_runtime::ui_objects::main_game_form();
        with_scenario_intro(|intro| intro.game_form = form);
    }
    pub(crate) fn forget_game_form() {
        with_scenario_intro(|intro| intro.game_form = None);
    }
    pub(crate) fn has_game_form() -> bool {
        with_scenario_intro(|intro| intro.game_form.is_some())
    }
    pub(crate) fn open_game_form() {
        let form = with_scenario_intro(|intro| intro.game_form);
        crate::ui_runtime::ui_objects::UiSignal::OpenForm(form).post();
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
        fn find(&mut self, path: &[u8]) -> Option<TempSpec> {
            self.log.push(String::from_utf8_lossy(path).into_owned());
            self.present.contains(&path).then(|| {
                let mut found = TempSpec::new();
                found.0.file.assign_bytes(path);
                found
            })
        }
    }

    fn disk(present: &[&'static [u8]]) -> Disk {
        let mut disk = Disk { present: present.to_vec(), ..Disk::default() };
        disk.intro.media.map = b"m".to_vec();
        disk.intro.media.sound = b"v".to_vec();
        disk
    }

    fn found(h: &mut Disk, which: IntroFile) -> Option<Vec<u8>> {
        open(h, which).map(|found| found.0.file.bytes().to_vec())
    }

    #[test]
    fn the_map_is_a_jpeg_or_a_png() {
        let mut h = disk(&[b"Scenarios\\m.png"]);
        assert_eq!(found(&mut h, IntroFile::Map).unwrap(), b"Scenarios\\m.png");
        assert_eq!(h.log, ["Scenarios\\m.jpg", "Scenarios\\m.png"]);
        let mut h = disk(&[b"Scenarios\\m.png", b"Scenarios\\m.jpg"]);
        assert_eq!(found(&mut h, IntroFile::Map).unwrap(), b"Scenarios\\m.jpg");
    }

    #[test]
    fn a_missing_sound_is_not_found() {
        let mut h = disk(&[]);
        assert_eq!(found(&mut h, IntroFile::Sound), None);
        assert_eq!(h.log, ["Sounds\\v.mp3"]);
    }

    #[test]
    fn the_scenario_is_found_again_by_name_or_on_the_data_path() {
        let mut h = disk(&[b"s.scn"]);
        assert_eq!(found(&mut h, IntroFile::Scenario), None);
        assert!(h.log.is_empty());
        h.intro.scenario = Some(b"s.scn".to_vec());
        for _ in 0..2 {
            assert_eq!(found(&mut h, IntroFile::Scenario).unwrap(), b"s.scn");
            assert_eq!(std::mem::take(&mut h.log), ["Scenarios\\s.scn", "s.scn"]);
        }
        // a scenario that is gone is not looked for a second time
        h.present.clear();
        assert_eq!((found(&mut h, IntroFile::Scenario), h.log.len()), (None, 2));
        assert_eq!((found(&mut h, IntroFile::Scenario), h.log.len()), (None, 2));
    }

    #[test]
    fn files_are_looked_for_only_without_a_text() {
        for page in 0..3 {
            let mut h = disk(&[]);
            let media = &mut h.intro.media;
            *[&mut media.instructions, &mut media.hints, &mut media.history][page] = b"text".to_vec();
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
        let mut media = EESMMediaStrings::new();
        for text in [&mut media.instructions, &mut media.hints, &mut media.history] {
            text.assign_bytes(b"original\0rest");
        }
        media.map_file.assign_str("東京");
        intro.set_media(&media);
        intro.prefix_media(b"folder/");
        assert_eq!(intro.media.sound, b"folder/");
        assert_eq!(intro.media.map, "folder/東京".as_bytes());
        for page in [IntroPage::Briefing, IntroPage::Hints, IntroPage::History] {
            assert_eq!(intro.text(page), b"original");
        }
    }
}
