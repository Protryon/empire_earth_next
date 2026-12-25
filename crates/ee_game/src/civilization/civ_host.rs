//! The civilization builder's host: the strings, the current player, the sounds, the messages and the saved file
//! through the screens' calls ([`Cpp`]), with the civilization tables' queries read from `ee_sim::tech::civ` directly.
//! `civ_whole_ffi.rs` adds the screen stack to it; the tests run it on the recording fake.

use ee_audio::sound::managerobj::SampleId;
use ee_base::string_ids;
use ee_sim::ids::{CivUpgrade, PlayerId};
use ee_sim::tech::capture_rec::CivilizationFiles;
use ee_sim::tech::civ;
use ee_sim::tech::civ_file::Civilization;

use crate::civilization::civ_builder::{BuilderError, BuilderResult};
use crate::civilization::civ_load::load_with_fallback;
use crate::civilization::civ_whole::*;
use crate::civilization::saved_file::{self, SaveError};
use crate::civilization::CivSource;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText};

/// One builder operation reads a single snapshot, initialized on the first
/// database query. A subsequent operation observes any intervening reload.
pub(crate) struct Host<C> {
    io: C,
    owner: Option<&'static crate::sim_world::WorldCell>,
    files: std::cell::OnceCell<CivilizationFiles>,
}

impl<C: Cpp> Host<C> {
    pub(crate) fn new(io: C, owner: Option<&'static crate::sim_world::WorldCell>) -> Self {
        Self { io, owner, files: std::cell::OnceCell::new() }
    }

    /// A host whose tables are the world's as they are now.
    #[cfg(not(test))]
    pub(super) fn catalog(io: C, world: &ee_sim::World) -> Self {
        Self { io, owner: None, files: std::cell::OnceCell::from(CivilizationFiles::from_world(world)) }
    }
    #[cfg(not(test))]
    pub(super) fn catalog_tables(&self) -> &civ::CivTables {
        self.files.get().expect("choice catalog").tables()
    }

    fn files(&self, world: &ee_sim::World) -> &CivilizationFiles {
        self.files.get_or_init(|| CivilizationFiles::from_world(world))
    }
    fn tables(&self, world: &ee_sim::World) -> &civ::CivTables {
        self.files(world).tables()
    }

    /// A call's text into a fresh buffer.
    fn read(&mut self, call: impl FnOnce(&mut C, EeScreensShimOut)) -> Vec<u8> {
        let mut out = Vec::new();
        call(&mut self.io, EeScreensShimOut::of(&mut out));
        out
    }
}

use ee_base::ustring::until_nul as c_str;

/// A text for a call that takes a C string.
fn shim(text: &[u8]) -> EeScreensShimText<'_> {
    EeScreensShimText::of(c_str(text))
}

fn main_control(control: MainControl) -> crate::iced_ui::hud::Control {
    use crate::iced_ui::hud::Control;
    match control {
        MainControl::BuilderButton => Control::CivBuilder,
        MainControl::LargeAlert => Control::CivBuilderAlert,
    }
}

/// The civilizations' directory (`gStartupDirectory` + `Users\default\Civilizations\`), in the game's form.
pub(super) fn civilizations_directory() -> Vec<u8> {
    crate::ui_runtime::startup_files::directory(b"Users\\default\\Civilizations\\")
}

impl<C: Cpp> CivCatalog for Host<C> {
    fn edited(&mut self) -> Option<std::sync::Arc<crate::civilization::civ_edit::Editable>> {
        crate::iced_ui::edited_civilization()
    }
    fn string(&mut self, id: u32) -> LangString {
        let mut text = Vec::new();
        let error = self.io.cbh_string(id, EeScreensShimOut::of(&mut text));
        LangString { missing: error != 0, text }
    }
    fn percent(&mut self, value: f32) -> Vec<u8> {
        let format = self.string(string_ids::IDS_FORMAT_PERCENT_6_2G).text;
        format_label(&format, LabelValue::Percent(value))
    }
    fn level(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> Option<LevelValues> {
        let level = self.tables(sim_world).lookup_level(upgrade)?;
        Some(LevelValues { value: level.value, bonus: level.bonus })
    }
    fn extra_cost(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> i32 {
        self.tables(sim_world).extra_cost(upgrade)
    }
    fn base_cost(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> i32 {
        ee_sim::tech::civilization::civ_base_cost(self.tables(sim_world), upgrade)
    }
    fn category_name_id(&mut self, category: u32, sim_world: &ee_sim::World) -> Option<u32> {
        self.tables(sim_world).category(category).map(|category| category.name_id as u32)
    }
    fn level_name_id(&mut self, level: u32, sim_world: &ee_sim::World) -> u32 {
        civ::level_name_id(self.files(sim_world).rules(), level) as u32
    }
    fn upgrades(&mut self, sim_world: &ee_sim::World) -> Vec<CivUpgrade> {
        self.tables(sim_world).upgrades()
    }
    fn purchased_upgrades(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> Vec<CivUpgrade> {
        let mut upgrades = Vec::new();
        self.io.cbh_civ_purchased(civ, &mut upgrades, sim_world);
        upgrades
    }
}

impl<C: Cpp> CivGame for Host<C> {
    fn reserved_name_message(&mut self, file: &[u8], sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        let name = c_str(file);
        let reserved = self.tables(sim_world).civilizations.iter().any(|entry| {
            let file: Vec<u8> = entry.file_name.iter().take_while(|&&b| b != 0).map(|&b| b as u8).collect();
            file.eq_ignore_ascii_case(name)
        });
        reserved.then(|| {
            let format = self.string(string_ids::IDS_FILE_NAME_YOU_SPECIFIED_IS_RESERVED).text;
            format_label(&format, LabelValue::FileName(name))
        })
    }
    fn upgrade_key(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        self.tables(sim_world).upgrade_key(self.files(sim_world).rules(), upgrade)
    }
    fn quote(&mut self, text: &[u8]) -> Vec<u8> {
        self.read(|io, out| io.cbh_quote(EeScreensShimText::of(text), out))
    }

    fn available_points(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> i32 {
        self.io.cbh_civ_available(civ, sim_world)
    }
    fn max_points(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> i32 {
        self.io.cbh_civ_max(civ, sim_world)
    }
    fn is_unchanged(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_civ_unchanged(civ, sim_world)
    }
    fn civilization_name(&mut self, civ: CivSource, sim_world: &ee_sim::World) -> Vec<u8> {
        self.read(|io, out| io.cbh_civ_name(civ, out, sim_world))
    }
    fn request_upgrades(
        &mut self,
        player: PlayerId,
        name: &[u8],
        upgrades: &[CivUpgrade],
        sim_world: &mut ee_sim::World,
    ) {
        if self.io.cbh_multiplayer() {
            self.io.civ_request_send(player, shim(name), upgrades);
        } else {
            let owner = self.owner.expect("local civilization purchase session");
            self.io.civ_request_run(player, shim(name), upgrades, sim_world, owner);
        }
    }

    fn is_multiplayer(&mut self) -> bool {
        self.io.cbh_multiplayer()
    }
    fn has_game_result(&mut self, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_has_game_result(sim_world)
    }
    fn pause(&mut self) -> BuilderResult<bool> {
        // The original permits opening with an existing pause or a refused pause,
        // but the builder must not unpause the game on either path.
        match self.io.cbh_pause() {
            0 => Ok(true),
            2 | 9 => Ok(false),
            _ => Err(BuilderError::Pause),
        }
    }
    fn unpause(&mut self) {
        self.io.cbh_unpause();
    }
    fn player_civilization(&mut self, sim_world: &ee_sim::World) -> Option<CivSource> {
        self.io.cbh_current_player(sim_world).map(CivSource::Player)
    }
    fn player_id(&mut self, sim_world: &ee_sim::World) -> PlayerId {
        self.io.cbh_player_id(sim_world)
    }
    fn civilization_chosen(&mut self, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_civ_chosen(sim_world)
    }
    fn civilization_locked(&mut self, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_civ_locked(sim_world)
    }
    fn set_civilization_chosen(&mut self, sim_world: &mut ee_sim::World) {
        self.io.cbh_set_civ_chosen(true, sim_world);
    }
    fn set_civilization_locked(&mut self, sim_world: &mut ee_sim::World) {
        self.io.cbh_set_civ_locked(true, sim_world);
    }
    fn can_buy_civilization(&mut self, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_can_buy(sim_world)
    }
    fn campaign_name(&mut self, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        let mut name = Vec::new();
        self.io.cbh_campaign_name(EeScreensShimOut::of(&mut name), sim_world).then_some(name)
    }
    fn allows_custom_civilizations(&mut self, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_custom_civs(sim_world)
    }

    fn load_sound(&mut self, sound: BuilderSound) -> Option<SampleId> {
        let name: &[u8] = match sound {
            BuilderSound::Moved => b"sounds\\button1.wav",
            BuilderSound::Refused => b"sounds\\button2.wav",
        };
        self.io.cbh_sound_load(EeScreensShimText::of(name))
    }
    fn unload_sound(&mut self, sound: SampleId) {
        self.io.cbh_sound_unload(sound);
    }
    fn play_sound(&mut self, sound: SampleId) {
        self.io.cbh_sound_play(sound);
    }
    fn message(&mut self, text: &[u8]) {
        self.io.cbh_message(shim(text));
    }
    fn ask(&mut self, text: &[u8], question: CivQuestion) {
        self.io.cbh_question(shim(text), question);
    }

    fn set_main_form_blinking(&mut self, blinking: bool) {
        self.io.cbh_set_blink_flag(blinking);
    }
    fn has_main_form(&mut self) -> bool {
        self.io.sci_main_form().is_some()
    }
    fn set_main_control_blinking(&mut self, control: MainControl, blinking: bool) {
        self.io.hud_blink(main_control(control), blinking);
    }
    fn set_main_control_shown(&mut self, control: MainControl, shown: bool) {
        self.io.hud_visible(main_control(control), shown);
    }

    fn has_saved_file(&mut self, file: &[u8]) -> bool {
        saved_file::exists(&civilizations_directory(), c_str(file))
    }
    fn write_saved_file(&mut self, file: &[u8], bytes: &[u8]) -> Result<(), SaveError> {
        saved_file::write(&civilizations_directory(), c_str(file), bytes)
    }
    fn reload_players(&mut self, file: &[u8], sim_world: &mut ee_sim::World) {
        let c = &mut self.io;
        let players = c.cbh_num_players(sim_world);
        let players: Vec<PlayerId> = (1..players)
            .filter_map(|player| PlayerId::from_index(player as usize))
            .filter(|&player| c.cbh_player_civ_file_is(player, shim(file), sim_world))
            .collect();
        if !players.is_empty() {
            c.cbh_reset_players(&players);
        }
    }
    fn load_civilization_file(&mut self, name: &[u8], sim_world: &ee_sim::World) -> ee_base::fs::Result<Civilization> {
        let files = self.files.get_or_init(|| CivilizationFiles::from_world(sim_world));
        load_with_fallback(&mut self.io, files, name).map(|(choice, _)| choice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    fn host(fake: Fake) -> Host<Fake> {
        Host::new(fake, Some(crate::sim_world::cell()))
    }

    #[test]
    fn the_request_takes_the_name_and_the_upgrades_and_runs_it_alone() {
        let sim_world = &mut ee_sim::World::new();
        for (multiplayer, request) in [(0, "civ_request_run"), (1, "civ_request_send")] {
            let mut fake = Fake::default();
            fake.answer("cbh_multiplayer", &[multiplayer]);
            let mut h = host(fake);
            h.request_upgrades(
                PlayerId::new(2).unwrap(),
                b"Rome",
                &[7, 5].map(|level| CivUpgrade::new(0, level)),
                sim_world,
            );
            assert_eq!(h.io.calls(), format!("cbh_multiplayer()\n{request}(PlayerId(2), \"Rome\", [7, 5])"));
        }
    }

    #[test]
    fn the_reload_posts_one_action_for_the_players_of_the_file() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("cbh_num_players", &[4]).answer("cbh_player_civ_file_is", &[1, 0, 1]);
        let mut h = host(fake);
        h.reload_players(b"a.civ\0junk", sim_world);
        assert_eq!(
            h.io.calls(),
            "cbh_num_players()\ncbh_player_civ_file_is(PlayerId(1), \"a.civ\")\n\
             cbh_player_civ_file_is(PlayerId(2), \"a.civ\")\ncbh_player_civ_file_is(PlayerId(3), \"a.civ\")\n\
             cbh_reset_players([PlayerId(1), PlayerId(3)])"
        );
        // nobody plays it: no action
        let mut fake = Fake::default();
        fake.answer("cbh_num_players", &[2]);
        let mut h = host(fake);
        h.reload_players(b"a.civ", sim_world);
        assert!(h.io.calls().ends_with("cbh_player_civ_file_is(PlayerId(1), \"a.civ\")"));
    }

    #[test]
    fn only_a_successful_pause_needs_an_unpause() {
        let mut fake = Fake::default();
        fake.answer("cbh_pause", &[0, 2, 9, 6]);
        let mut h = host(fake);
        assert_eq!(h.pause(), Ok(true));
        assert_eq!(h.pause(), Ok(false));
        assert_eq!(h.pause(), Ok(false));
        assert_eq!(h.pause(), Err(BuilderError::Pause));
    }

    #[test]
    fn the_load_tries_the_users_directory_after_the_games() {
        let sim_world = &ee_sim::World::new();
        let mut fake = Fake::default();
        // the game's file does not open; the user's is read into the same name
        fake.answer("civl_file", &[3, 4]);
        let mut h = host(fake);
        assert_eq!(h.load_civilization_file(b"x", sim_world), Err(ee_base::fs::Error::NotOpen));
        let calls = h.io.calls();
        let (game, user) = (calls.find("civl_directory(false, out)").unwrap(), calls.find("civl_directory(true, out)"));
        assert!(user.is_some_and(|u| u > game), "{calls}");
        assert!(calls.contains("civl_capture(\"x\", false, 3, \"\", [], Recording { opened: false })"), "{calls}");
        assert!(calls.ends_with("civl_capture(\"x\", true, 4, \"\", [], Recording { opened: false })"), "{calls}");
    }

    #[test]
    fn a_loaded_file_answers_its_name_and_upgrades() {
        let mut fake = Fake::default();
        let numbers = |numbers: &[u32]| -> Vec<u8> { numbers.iter().flat_map(|v| v.to_le_bytes()).collect() };
        let bytes = [numbers(&[4]), b"Name".to_vec(), numbers(&[2, 9, 7])].concat();
        fake.text("civl_file", &bytes);
        let mut h = host(fake);
        let loaded = h.load_civilization_file(b"x", &ee_sim::World::new());
        let upgrades = vec![CivUpgrade::new(0, 9), CivUpgrade::new(0, 7)];
        assert_eq!(loaded, Ok(Civilization { name: b"Name".to_vec(), upgrades }));
        assert!(!h.io.calls().contains("civl_directory(true, out)"), "the game's own file is enough");
    }

    #[test]
    fn the_main_buttons_the_builder_on_its_form_and_the_alert() {
        let mut fake = Fake::default();
        fake.answer("sci_main_form", &[10]);
        let mut h = host(fake);
        assert!(h.has_main_form());
        h.set_main_control_blinking(MainControl::BuilderButton, true);
        h.set_main_control_shown(MainControl::LargeAlert, false);
        h.set_main_control_blinking(MainControl::LargeAlert, false);
        assert_eq!(h.io.calls(), "sci_main_form()\nhud_blink(CivBuilder, true)\nhud_visible(CivBuilderAlert, false)\nhud_blink(CivBuilderAlert, false)");
    }

    #[test]
    fn a_sound_has_its_file_and_a_question_its_dialog() {
        let mut h = host(Fake::default());
        h.load_sound(BuilderSound::Refused);
        h.ask(b"Delete?", CivQuestion::Delete(crate::civilization::civ_builder_model::FileDialog::Load));
        assert_eq!(h.io.calls(), "cbh_sound_load(\"sounds\\\\button2.wav\")\ncbh_question(\"Delete?\", Delete(Load))");
    }

    #[test]
    fn the_percent_prints_the_value_through_the_format() {
        let mut fake = Fake::default();
        fake.text("cbh_string", b"%6.2g%%");
        let mut h = host(fake);
        assert_eq!(h.percent(12.5), b"    12%");
        assert_eq!(h.io.calls(), format!("cbh_string({}, out)", string_ids::IDS_FORMAT_PERCENT_6_2G));
    }
}
