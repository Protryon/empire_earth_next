//! The civilization builder's host: the strings, the current player, the sounds, the messages and the saved file
//! through the screens' calls ([`Cpp`]), with the civilization tables' queries read from `ee_sim::tech::civ` directly.
//! `civ_whole_ffi.rs` adds the screen stack to it; the tests run it on the recording fake.

use ee_sim::tech::capture_rec::CivilizationFiles;
use ee_sim::tech::civ;
use ee_sim::tech::civ_file::Civilization;

use crate::civilization::civ_load::load_civilization;
use crate::civilization::civ_whole::*;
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
    /// The builder's string (`kScratchCBString`): the last string looked up, formatted or loaded.
    fn builder_string(&mut self) -> Vec<u8> {
        self.read(|io, out| io.cbh_string_out(out))
    }
}

use ee_base::ustring::until_nul as c_str;

/// A text for a call that takes a C string.
fn shim(text: &[u8]) -> EeScreensShimText<'_> {
    EeScreensShimText::of(c_str(text))
}

fn main_control(control: MainControl) -> u32 {
    use crate::iced_ui::hud::{CTL_CIV_BUILDER, CTL_LARGE_CIV_BUILDER_ALERT};
    match control {
        MainControl::BuilderButton => CTL_CIV_BUILDER,
        MainControl::LargeAlert => CTL_LARGE_CIV_BUILDER_ALERT,
    }
}

impl<C: Cpp> CivCatalog for Host<C> {
    fn string(&mut self, id: i32) -> LangString {
        let error = self.io.cbh_string_load(id as u32);
        LangString { error, text: self.builder_string() }
    }
    fn percent(&mut self, value: f32) -> Vec<u8> {
        self.io.cbh_format_percent();
        self.io.cbh_print_float(value);
        self.builder_string()
    }
    fn level(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> Option<LevelValues> {
        let level = self.tables(sim_world).category_level(upgrade >> 16, upgrade & 0xffff)?;
        Some(LevelValues { value: level.mValue, bonus: level.mBonus })
    }
    fn extra_cost(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> i32 {
        self.tables(sim_world).extra_cost(upgrade)
    }
    fn base_cost(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> i32 {
        ee_sim::tech::civilization::ee_tech_civ_base_cost(self.tables(sim_world), upgrade)
    }
    fn category_name_id(&mut self, category: u32, sim_world: &ee_sim::World) -> Option<i32> {
        self.tables(sim_world).category(category).map(|category| category.mNameID)
    }
    fn level_name_id(&mut self, level: u32, sim_world: &ee_sim::World) -> i32 {
        civ::level_name_id(self.files(sim_world).rules(), level)
    }
    fn upgrades(&mut self, sim_world: &ee_sim::World) -> Vec<u32> {
        self.tables(sim_world).upgrades()
    }
    fn purchased_upgrades(&mut self, civ: usize, sim_world: &ee_sim::World) -> Vec<u32> {
        let count = self.io.cbh_civ_purchased_count(civ, sim_world);
        (0..count).map(|i| self.io.cbh_civ_purchased(civ, i, sim_world)).collect()
    }
}

impl<C: Cpp> CivGame for Host<C> {
    fn reserved_name_message(&mut self, file: &[u8], sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        let name = c_str(file);
        let reserved = self.tables(sim_world).civilizations.iter().any(|entry| {
            let file: Vec<u8> = entry.mFileName.iter().take_while(|&&b| b != 0).map(|&b| b as u8).collect();
            file.eq_ignore_ascii_case(name)
        });
        reserved.then(|| {
            self.io.cbh_format_reserved();
            self.io.cbh_print_text(EeScreensShimText::of(name));
            self.builder_string()
        })
    }
    fn upgrade_key(&mut self, upgrade: u32, sim_world: &ee_sim::World) -> Option<Vec<u8>> {
        self.tables(sim_world).upgrade_key(self.files(sim_world).rules(), upgrade)
    }
    fn quote(&mut self, text: &[u8]) -> Vec<u8> {
        self.read(|io, out| io.cbh_quote(EeScreensShimText::of(text), out))
    }

    fn available_points(&mut self, civ: usize, sim_world: &ee_sim::World) -> i32 {
        self.io.cbh_civ_available(civ, sim_world)
    }
    fn max_points(&mut self, civ: usize, sim_world: &ee_sim::World) -> i32 {
        self.io.cbh_civ_max(civ, sim_world)
    }
    fn is_unchanged(&mut self, civ: usize, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_civ_unchanged(civ, sim_world) != 0
    }
    fn civilization_name(&mut self, civ: usize, sim_world: &ee_sim::World) -> Vec<u8> {
        self.read(|io, out| io.cbh_civ_name(civ, out, sim_world))
    }
    fn request_upgrades(&mut self, player: u8, name: &[u8], upgrades: &[u32], sim_world: &mut ee_sim::World) {
        let upgrades: Vec<u8> = upgrades.iter().flat_map(|u| u.to_le_bytes()).collect();
        let message = self.io.cbh_request_new(player, shim(name), EeScreensShimText::of(&upgrades));
        if self.io.cbh_multiplayer() {
            self.io.cbh_send_server(message);
        } else {
            let owner = self.owner.expect("local civilization purchase session");
            self.io.civ_request_execute(message, sim_world, owner);
            self.io.cbh_message_release(message);
        }
    }

    fn is_multiplayer(&mut self) -> bool {
        self.io.cbh_multiplayer()
    }
    fn game_result(&mut self, sim_world: &ee_sim::World) -> i32 {
        self.io.cbh_game_result(sim_world)
    }
    fn pause(&mut self) -> i32 {
        self.io.cbh_pause()
    }
    fn unpause(&mut self) {
        self.io.cbh_unpause();
    }
    fn player_civilization(&mut self, sim_world: &ee_sim::World) -> Option<usize> {
        let player = self.io.cbh_current_player(sim_world);
        (player != 0).then(|| self.io.cbh_player_civ(player))
    }
    fn player_id(&mut self, sim_world: &ee_sim::World) -> u8 {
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
        self.io.cbh_string_clear();
        self.io.cbh_campaign_name(sim_world).then(|| self.builder_string())
    }
    fn allows_custom_civilizations(&mut self, sim_world: &ee_sim::World) -> bool {
        self.io.cbh_custom_civs(sim_world)
    }

    fn load_sound(&mut self, sound: BuilderSound) -> u32 {
        let name: &[u8] = match sound {
            BuilderSound::Moved => b"sounds\\button1.wav",
            BuilderSound::Refused => b"sounds\\button2.wav",
        };
        self.io.cbh_sound_load(EeScreensShimText::of(name))
    }
    fn unload_sound(&mut self, sound: u32) {
        self.io.cbh_sound_unload(sound);
    }
    fn play_sound(&mut self, sound: u32) {
        self.io.cbh_sound_play(sound);
    }
    fn message(&mut self, text: &[u8]) {
        self.io.cbh_message(shim(text));
    }
    fn ask(&mut self, text: &[u8], question: CivQuestion, form: i64) {
        self.io.cbh_question(shim(text), form as usize, question.code());
    }

    fn set_main_form_blinking(&mut self, blinking: bool) {
        self.io.cbh_set_blink_flag(blinking);
    }
    fn has_main_form(&mut self) -> bool {
        self.io.sci_main_form() != 0
    }
    fn set_main_control_blinking(&mut self, control: MainControl, blinking: bool) {
        self.io.hud_blink(main_control(control), blinking);
    }
    fn set_main_control_shown(&mut self, control: MainControl, shown: bool) {
        self.io.hud_visible(main_control(control), shown);
    }

    fn set_file_directory(&mut self, directory: &[u8]) {
        self.io.cbh_f_volume();
        self.io.cbh_f_directory(shim(directory));
    }
    fn set_file_name(&mut self, name: &[u8]) {
        self.io.cbh_f_name(shim(name));
    }
    fn file_name(&mut self) -> Vec<u8> {
        self.read(|io, out| io.cbh_f_file(out))
    }
    fn open_file(&mut self, access: FileAccess) -> i32 {
        match access {
            FileAccess::Read => self.io.cbh_f_open_read(),
            FileAccess::Write => self.io.cbh_f_open_write(),
        }
    }
    fn close_file(&mut self) -> i32 {
        self.io.cbh_f_close()
    }
    fn delete_file(&mut self) {
        self.io.cbh_f_delete();
    }
    fn create_file(&mut self) -> i32 {
        self.io.cbh_f_create()
    }
    fn write_file(&mut self, bytes: &[u8]) -> i32 {
        self.io.cbh_f_write(EeScreensShimText::of(bytes))
    }
    fn startup_directory(&mut self) -> Vec<u8> {
        self.read(|io, out| io.cbh_startup_directory(out))
    }
    fn reload_players(&mut self, file: &[u8], sim_world: &mut ee_sim::World) {
        let c = &mut self.io;
        c.cbh_players_clear();
        let mut found = false;
        let players = c.cbh_num_players(sim_world);
        for i in 1..players {
            if c.cbh_player_civ_file_is(i, shim(file), sim_world) {
                c.cbh_players_push(i);
                found = true;
            }
        }
        if found {
            let action = c.cbh_reset_players_new();
            c.cbh_post_action(action, sim_world);
            c.cbh_action_release(action, sim_world);
        }
    }
    // the game's file, else (into the same name and upgrades) the user's
    fn load_civilization_file(&mut self, name: &[u8], sim_world: &ee_sim::World) -> Result<Civilization, i32> {
        self.io.cbh_string_clear();
        let mut upgrades = Vec::new();
        let out_name = self.io.cbh_string_at();
        let files = self.files.get_or_init(|| CivilizationFiles::from_world(sim_world));
        let mut result = load_civilization(&mut self.io, files, name, false, out_name, &mut upgrades);
        if result != 0 {
            result = load_civilization(&mut self.io, files, name, true, out_name, &mut upgrades);
        }
        let name = self.builder_string();
        if result == 0 {
            Ok(Civilization { name, upgrades })
        } else {
            Err(result)
        }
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
        let mut fake = Fake::default();
        fake.answer("cbh_request_new", &[77]);
        let mut h = host(fake);
        h.request_upgrades(2, b"Rome", &[0x0002_0003, 5], sim_world);
        assert_eq!(
            h.io.calls(),
            "cbh_request_new(2, \"Rome\", \"\\u{3}\\0\\u{2}\\0\\u{5}\\0\\0\\0\")\n\
             cbh_multiplayer()\nciv_request_execute(77)\ncbh_message_release(77)"
        );
        let mut fake = Fake::default();
        fake.answer("cbh_request_new", &[77]).answer("cbh_multiplayer", &[1]);
        let mut h = host(fake);
        h.request_upgrades(2, b"Rome", &[], sim_world);
        assert!(h.io.calls().ends_with("cbh_multiplayer()\ncbh_send_server(77)"));
    }

    #[test]
    fn the_reload_posts_one_action_for_the_players_of_the_file() {
        let sim_world = &mut ee_sim::World::new();
        let mut fake = Fake::default();
        fake.answer("cbh_num_players", &[4]).answer("cbh_player_civ_file_is", &[1, 0, 1]);
        fake.answer("cbh_reset_players_new", &[50]);
        let mut h = host(fake);
        h.reload_players(b"a.civ\0junk", sim_world);
        assert_eq!(
            h.io.calls(),
            "cbh_players_clear()\ncbh_num_players()\ncbh_player_civ_file_is(1, \"a.civ\")\ncbh_players_push(1)\n\
             cbh_player_civ_file_is(2, \"a.civ\")\ncbh_player_civ_file_is(3, \"a.civ\")\ncbh_players_push(3)\n\
             cbh_reset_players_new()\ncbh_post_action(50)\ncbh_action_release(50)"
        );
        // nobody plays it: no action
        let mut fake = Fake::default();
        fake.answer("cbh_num_players", &[2]);
        let mut h = host(fake);
        h.reload_players(b"a.civ", sim_world);
        assert!(h.io.calls().ends_with("cbh_player_civ_file_is(1, \"a.civ\")"));
    }

    #[test]
    fn the_load_tries_the_users_directory_after_the_games() {
        let sim_world = &ee_sim::World::new();
        let mut fake = Fake::default();
        // the game's file does not open; the user's is read into the same name
        fake.answer("cbh_string_at", &[21]).answer("civl_open", &[3, 4]).text("cbh_string_out", b"Name");
        let mut h = host(fake);
        assert_eq!(h.load_civilization_file(b"x", sim_world), Err(4));
        let calls = h.io.calls();
        let (game, user) = (calls.find("civl_directory(false, out)").unwrap(), calls.find("civl_directory(true, out)"));
        assert!(
            calls.starts_with("cbh_string_clear()\ncbh_string_at()\n") && user.is_some_and(|u| u > game),
            "{calls}"
        );
        assert!(calls.contains("civl_capture(\"x\", false, 3, 21, [], Recording { opened: false })"), "{calls}");
        assert!(
            calls.ends_with("civl_capture(\"x\", true, 4, 21, [], Recording { opened: false })\ncbh_string_out(out)"),
            "{calls}"
        );
    }

    #[test]
    fn a_loaded_file_answers_its_name_and_upgrades() {
        let mut fake = Fake::default();
        let bytes: Vec<u8> = [0u32, 2, 9, 7].iter().flat_map(|v| v.to_le_bytes()).collect();
        fake.out("civl_length", 0).text("civl_buffer", &bytes).text("cbh_string_out", b"Name");
        let mut h = host(fake);
        let loaded = h.load_civilization_file(b"x", &ee_sim::World::new());
        assert_eq!(loaded, Ok(Civilization { name: b"Name".to_vec(), upgrades: vec![9, 7] }));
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
        assert_eq!(h.io.calls(), "sci_main_form()\nhud_blink(5, true)\nhud_visible(234, false)\nhud_blink(234, false)");
    }

    #[test]
    fn the_sound_names_and_the_question_answers() {
        let mut h = host(Fake::default());
        h.load_sound(BuilderSound::Refused);
        h.ask(b"Delete?", CivQuestion::Delete, 5);
        assert_eq!(h.io.calls(), "cbh_sound_load(\"sounds\\\\button2.wav\")\ncbh_question(\"Delete?\", 5, 1)");
        for question in [CivQuestion::Overwrite, CivQuestion::Delete, CivQuestion::Accept] {
            assert_eq!(CivQuestion::from_code(question.code().into()), question);
        }
    }

    #[test]
    fn the_percent_prints_the_value_through_the_format() {
        let mut fake = Fake::default();
        fake.text("cbh_string_out", b" 12.5%");
        let mut h = host(fake);
        assert_eq!(h.percent(12.5), b" 12.5%");
        assert_eq!(h.io.calls(), "cbh_format_percent()\ncbh_print_float(12.5)\ncbh_string_out(out)");
    }
}
