//! The builder's tests over a fake host: the forms' own model ([`CivBuilderForms`]), a civilization manager of a few
//! categories, one civilization, in-memory files, the sounds, messages and questions.

use std::collections::HashMap;

use super::*;
use crate::civilization::civ_builder_model::civilization_file_lines;
use ee_base::string_ids::{IDS_DEFAULT_CIVILIZATION, IDS_SPECIAL_POWERS};

/// A category: its name string id, cost per pick and levels' (value, bonus).
pub(crate) struct FakeCategory {
    pub name_id: u32,
    pub cost: i32,
    pub levels: Vec<(f32, f32)>,
}

/// A call whose only effect is outside the fake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    Played(u32),
    Message(String),
    Question(CivQuestion),
}

pub(crate) struct Fake {
    pub heard: Vec<Heard>,
    pub without_sound: bool,
    pub model: CivBuilderForms,
    pub edited: Option<Arc<Editable>>,
    pub stack: Vec<ScreenId>,
    pub strings: HashMap<u32, Vec<u8>>,
    pub categories: Vec<FakeCategory>,
    pub premade: Vec<Vec<u8>>,
    pub civ_name: Vec<u8>,
    pub civ_purchased: Vec<CivUpgrade>,
    pub civ_available: i32,
    pub civ_max: i32,
    pub civ_unchanged: bool,
    pub multiplayer: bool,
    pub has_game_result: bool,
    pub chosen: bool,
    pub locked: bool,
    pub can_buy: bool,
    pub custom: bool,
    pub files: HashMap<Vec<u8>, Vec<u8>>,
    pub requests: Vec<(PlayerId, Vec<u8>, Vec<CivUpgrade>)>,
}

pub(crate) const CIV: CivSource = CivSource::Menu;

impl Fake {
    pub(crate) fn new() -> Self {
        let strings = [
            (500, "Archers"),
            (501, "Cavalry"),
            (IDS_SPECIAL_POWERS, "Special Powers"),
            (1001, "Attack"),
            (1002, "Hit Points"),
            (1003, "Armor"),
            (IDS_DEFAULT_CIVILIZATION, "Default Civilization"),
            (IDS_CIVILIZATION_NAME, "Civilization Name"),
            (IDS_CUSTOM_CIVILIZATION, "Custom Civilization"),
            (IDS_CIVILIZATION_WITH_THAT_NAME_EXISTS_OVERWRITE, "overwrite?"),
            (IDS_ERROR_SAVING_FILE, "Error Saving File"),
            (IDS_INVALID_FILE_NAME, "Invalid File Name"),
        ];
        Self {
            heard: Vec::new(),
            without_sound: false,
            model: CivBuilderForms::default(),
            edited: None,
            stack: Vec::new(),
            strings: strings.into_iter().map(|(id, s)| (id, s.as_bytes().to_vec())).collect(),
            categories: vec![
                FakeCategory { name_id: 500, cost: 2, levels: vec![(0.2, 0.25), (0.3, 0.05), (0.0, 0.0)] },
                FakeCategory { name_id: 501, cost: 3, levels: vec![(0.1, 0.1), (0.15, 0.2)] },
                FakeCategory { name_id: IDS_SPECIAL_POWERS, cost: 15, levels: vec![(0.01, 0.15)] },
            ],
            premade: vec![b"austria".to_vec()],
            civ_name: b"Old".to_vec(),
            civ_purchased: Vec::new(),
            civ_available: 20,
            civ_max: 20,
            civ_unchanged: true,
            multiplayer: false,
            has_game_result: false,
            chosen: false,
            locked: false,
            can_buy: false,
            custom: false,
            files: HashMap::new(),
            requests: Vec::new(),
        }
    }

    /// The points spent and left as the builder shows them.
    fn points(&self) -> (i32, i32) {
        let points = self.model.points.expect("an open builder");
        (points.spent, points.left)
    }
}

fn text_of(t: &[u8]) -> String {
    String::from_utf8_lossy(t).into_owned()
}

impl CivCatalog for Fake {
    fn edited(&mut self) -> Option<Arc<Editable>> {
        self.edited.clone()
    }
    fn string(&mut self, id: u32) -> LangString {
        match self.strings.get(&id) {
            Some(text) => LangString { missing: false, text: text.clone() },
            None => LangString { missing: true, text: Vec::new() },
        }
    }
    fn percent(&mut self, value: f32) -> Vec<u8> {
        format!("{value:6.2}%").into_bytes()
    }
    fn level(&mut self, upgrade: CivUpgrade, _: &ee_sim::World) -> Option<LevelValues> {
        let category = self.categories.get(upgrade.category() as usize)?;
        let index = upgrade.level() as usize;
        let (value, bonus) = index.checked_sub(1).and_then(|i| category.levels.get(i)).copied().unwrap_or_default();
        Some(LevelValues { value, bonus })
    }
    fn extra_cost(&mut self, upgrade: CivUpgrade, _: &ee_sim::World) -> i32 {
        self.categories[upgrade.category() as usize].cost
    }
    fn base_cost(&mut self, upgrade: CivUpgrade, sim_world: &ee_sim::World) -> i32 {
        self.extra_cost(upgrade, sim_world)
    }
    fn category_name_id(&mut self, category: u32, _: &ee_sim::World) -> Option<u32> {
        self.categories.get(category as usize).map(|c| c.name_id)
    }
    fn level_name_id(&mut self, level: u32, _: &ee_sim::World) -> u32 {
        1000 + level
    }
    fn upgrades(&mut self, _: &ee_sim::World) -> Vec<CivUpgrade> {
        let levels = |(c, category): (usize, &FakeCategory)| {
            (1..=category.levels.len() as u32).map(move |level| CivUpgrade::new(c as u32, level))
        };
        self.categories.iter().enumerate().flat_map(levels).collect()
    }
    fn purchased_upgrades(&mut self, _: CivSource, _: &ee_sim::World) -> Vec<CivUpgrade> {
        self.civ_purchased.clone()
    }
}

impl CivGame for Fake {
    fn reserved_name_message(&mut self, file: &[u8], _: &ee_sim::World) -> Option<Vec<u8>> {
        let reserved = self.premade.contains(&file.to_ascii_lowercase());
        reserved.then(|| format!("reserved '{}'", text_of(file)).into_bytes())
    }
    fn upgrade_key(&mut self, upgrade: CivUpgrade, _: &ee_sim::World) -> Option<Vec<u8>> {
        Some(format!("c{}.l{}", upgrade.category(), upgrade.level()).into_bytes())
    }
    fn quote(&mut self, text: &[u8]) -> Vec<u8> {
        [b"\"", text, b"\""].concat()
    }

    fn available_points(&mut self, _: CivSource, _: &ee_sim::World) -> i32 {
        self.civ_available
    }
    fn max_points(&mut self, _: CivSource, _: &ee_sim::World) -> i32 {
        self.civ_max
    }
    fn is_unchanged(&mut self, _: CivSource, _: &ee_sim::World) -> bool {
        self.civ_unchanged
    }
    fn civilization_name(&mut self, _: CivSource, _: &ee_sim::World) -> Vec<u8> {
        self.civ_name.clone()
    }
    fn request_upgrades(&mut self, player: PlayerId, name: &[u8], upgrades: &[CivUpgrade], _: &mut ee_sim::World) {
        self.requests.push((player, name.to_vec(), upgrades.to_vec()));
    }

    fn is_multiplayer(&mut self) -> bool {
        self.multiplayer
    }
    fn has_game_result(&mut self, _: &ee_sim::World) -> bool {
        self.has_game_result
    }
    fn pause(&mut self) -> BuilderResult<bool> {
        Ok(true)
    }
    fn unpause(&mut self) {}
    fn player_civilization(&mut self, _: &ee_sim::World) -> Option<CivSource> {
        Some(CIV)
    }
    fn player_id(&mut self, _: &ee_sim::World) -> PlayerId {
        PlayerId::new(1).unwrap()
    }
    fn civilization_chosen(&mut self, _: &ee_sim::World) -> bool {
        self.chosen
    }
    fn civilization_locked(&mut self, _: &ee_sim::World) -> bool {
        self.locked
    }
    fn set_civilization_chosen(&mut self, _: &mut ee_sim::World) {
        self.chosen = true;
    }
    fn set_civilization_locked(&mut self, _: &mut ee_sim::World) {
        self.locked = true;
    }
    fn can_buy_civilization(&mut self, _: &ee_sim::World) -> bool {
        self.can_buy
    }
    fn campaign_name(&mut self, _: &ee_sim::World) -> Option<Vec<u8>> {
        None
    }
    fn allows_custom_civilizations(&mut self, _: &ee_sim::World) -> bool {
        self.custom
    }

    fn load_sound(&mut self, sound: BuilderSound) -> Option<SampleId> {
        SampleId::from_raw(match sound {
            _ if self.without_sound => return None,
            BuilderSound::Moved => 10,
            BuilderSound::Refused => 11,
        })
    }
    fn unload_sound(&mut self, _: SampleId) {}
    fn play_sound(&mut self, sound: SampleId) {
        self.heard.push(Heard::Played(sound.raw()));
    }
    fn message(&mut self, text: &[u8]) {
        self.heard.push(Heard::Message(text_of(text)));
    }
    fn ask(&mut self, _: &[u8], question: CivQuestion) {
        self.heard.push(Heard::Question(question));
    }

    fn set_main_form_blinking(&mut self, _: bool) {}
    fn has_main_form(&mut self) -> bool {
        false
    }
    fn set_main_control_blinking(&mut self, _: MainControl, _: bool) {}
    fn set_main_control_shown(&mut self, _: MainControl, _: bool) {}

    fn has_saved_file(&mut self, file: &[u8]) -> bool {
        self.files.contains_key(file)
    }
    fn write_saved_file(&mut self, file: &[u8], bytes: &[u8]) -> Result<(), SaveError> {
        self.files.remove(file);
        if file.contains(&b'?') {
            return Err(SaveError::Name);
        }
        self.files.insert(file.to_vec(), bytes.to_vec());
        Ok(())
    }
    fn reload_players(&mut self, _: &[u8], _: &mut ee_sim::World) {}
    /// A legacy file's name and upgrades.
    fn load_civilization_file(&mut self, name: &[u8], _: &ee_sim::World) -> ee_base::fs::Result<Civilization> {
        let bytes = self
            .files
            .get(&[name, b".civ"].concat())
            .filter(|bytes| bytes.len() >= 8)
            .ok_or(ee_base::fs::Error::NotFound)?;
        let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let n = number(0) as usize;
        let upgrade = |i: u32| CivUpgrade::from_file(number(8 + n + 4 * i as usize));
        Ok(Civilization { name: bytes[4..4 + n].to_vec(), upgrades: (0..number(4 + n)).map(upgrade).collect() })
    }
}

impl CbHost for Fake {
    fn forms<R>(&mut self, f: impl FnOnce(&mut CivBuilderForms) -> R) -> R {
        f(&mut self.model)
    }
    fn set_edited(&mut self, edit: Option<Arc<Editable>>) {
        self.edited = edit;
    }
    fn top_screen(&mut self) -> Option<ScreenId> {
        self.stack.last().copied()
    }
    fn push(&mut self, form: BuilderForm, _: &mut ee_sim::World) {
        self.stack.push(form.screen());
    }
    fn push_choice(&mut self, _: &mut ee_sim::World) {
        self.stack.push(ScreenId::CivChoice);
    }
    fn close_top_form(&mut self) {
        self.stack.pop();
    }
    fn fill_files(&mut self, dialog: FileDialog) {
        self.model.files(dialog).lines = civilization_file_lines(self.files.keys().cloned().collect());
    }
    fn delete_selected_file(&mut self, dialog: FileDialog) -> bool {
        let name = self.model.files(dialog).current_line().cloned().expect("a selection");
        self.files.remove(&[&name[..], b".civ"].concat()).is_some()
    }
}

fn names(lines: &[UpgradeLine]) -> Vec<String> {
    lines.iter().map(civ_list::tests::original_text).collect()
}

/// The legacy file of the gate's script (`cb put cbgatelegacy`).
#[test]
fn legacy_file_bytes() {
    let bytes = legacy_file(b"Legacy", &[CivUpgrade::new(3, 1), CivUpgrade::new(5, 2)]);
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, "060000004c656761637902000000c100000042010000");
    assert_eq!(legacy_file(b"", &[]), vec![0; 8]);
}

/// The keyed file as the unmodified builder wrote cbgate1 (the gate's file step).
#[test]
fn keyed_file_bytes() {
    let keys: Vec<Vec<u8>> = ["special_powers.adaptation", "aircraft_bombers.attack", "aircraft_fighters.attack"]
        .iter()
        .map(|k| k.as_bytes().to_vec())
        .collect();
    let want = "# a civilization (the civilization builder): its upgrades as <category id>.<attribute id>\n\
eedata: civ\nformat: 3\nname: \"cbgate1\"\nupgrades: [special_powers.adaptation, aircraft_bombers.attack, \
aircraft_fighters.attack]\n";
    assert_eq!(keyed_file(b"\"cbgate1\"", &keys), want.as_bytes());
    assert_eq!(keyed_file(b"\"x\"", &[]), b"# a civilization (the civilization builder): its upgrades as <category id>.<attribute id>\needata: civ\nformat: 3\nname: \"x\"\nupgrades: []\n");
}

/// The creator with points: open, buy two, refused past the points, return one, save, overwrite asked, accept.
#[test]
fn builder_flow() {
    let sim_world = &mut ee_sim::World::new();
    let camera = ee_render::camera::GameCamera::default();
    let mut h = Fake::new();
    // the creator over the civilization (no free camera: points)
    assert_eq!(create_civilization(&mut h, &camera, CIV, sim_world), Ok(()));
    let e = h.edited().expect("an edit");
    assert_eq!(e.creator, Some(false));
    assert_eq!(e.name(), b"Old");
    assert_eq!(h.stack, vec![ScreenId::CivBuilder]);
    assert_eq!(h.model.title, b"Old");
    assert_eq!(h.points(), (0, 20));
    // no accept button's flag without the purchase option: accept and exit
    let buttons = OpenButtons { accept: true, exit: true, ..OpenButtons::default() };
    assert_eq!(h.model.open_buttons, Some(buttons));
    // the available list: three categories' headers and their upgrades (level 3 of the first has no value)
    assert_eq!(
        names(&h.model.available.lines),
        [
            "Special Powers/15/Category",
            "Special Powers/Attack/15/131073/15/15/  1.00%",
            "Archers/2/Category",
            "Archers/Attack/25/1/2/2/ 20.00%",
            "Archers/Hit Points/5/2/2/2/ 30.00%",
            "Cavalry/3/Category",
            "Cavalry/Attack/10/65537/3/3/ 10.00%",
            "Cavalry/Hit Points/20/65538/3/3/ 15.00%",
        ]
    );
    // buy the archers' attack (the selected line), then the hit points by id
    h.model.available.select(3, false);
    assert_eq!(buy_upgrade(&mut h, None, sim_world), Ok(()));
    assert_eq!(e.choices().points, 18);
    assert_eq!(names(&h.model.bought.lines), ["Archers/2/Category", "Archers/Attack/25/1/2/2/ 20.00%"]);
    assert_eq!(buy_upgrade(&mut h, Some(CivUpgrade::new(0, 2)), sim_world), Ok(()));
    assert_eq!(e.choices().points, 14, "the second of a category costs base + step");
    assert_eq!(h.points(), (6, 14));
    // the available list lost the archers (header with them)
    assert_eq!(h.model.available.lines.len(), 5);
    // the special power costs 15 + 0: refused (14 left), the refused sound
    assert_eq!(std::mem::take(&mut h.heard), [Heard::Played(10), Heard::Played(10)]);
    assert_eq!(buy_upgrade(&mut h, Some(CivUpgrade::new(2, 1)), sim_world), Ok(()));
    assert_eq!(e.choices().points, 14);
    assert_eq!(std::mem::take(&mut h.heard), [Heard::Played(11)]);
    // return the selected bought line (the hit points: refund at one fewer picked)
    let at = h.model.bought.lines.iter().position(|l| l.upgrade() == Some(CivUpgrade::new(0, 2))).unwrap() as u32;
    h.model.bought.select(at, false);
    assert_eq!(return_upgrade(&mut h, sim_world), Ok(()));
    assert_eq!(e.choices().points, 18);
    assert_eq!(e.choices().upgrades, vec![CivUpgrade::new(0, 1)]);
    // save: the keyed text; then again: the overwrite question (nothing written yet)
    h.model.typed_file = b"mine".to_vec();
    h.stack.push(ScreenId::CivSave);
    assert_eq!(save_as(&mut h, sim_world), Ok(()));
    assert_eq!(h.model.state.last_file, b"mine");
    let file = h.files[&b"mine.civ".to_vec()].clone();
    assert_eq!(file, keyed_file(b"\"Old\"", &[b"c0.l1".to_vec()]));
    assert_eq!(h.stack, vec![ScreenId::CivBuilder], "a clean write closes the dialog");
    h.heard.clear();
    assert_eq!(save_civilization(&mut h, b"mine", sim_world), Ok(()));
    assert_eq!(std::mem::take(&mut h.heard), [Heard::Question(CivQuestion::Overwrite { file: b"mine.civ".to_vec() })]);
    // a reserved name
    assert_eq!(save_civilization(&mut h, b"Austria", sim_world), Err(BuilderError::ReservedName));
    assert_eq!(std::mem::take(&mut h.heard), [Heard::Message("reserved 'Austria'".into())]);
    // an invalid name: the message, the file deleted
    save_civilization(&mut h, b"bad?", sim_world).unwrap();
    assert_eq!(std::mem::take(&mut h.heard), [Heard::Message("Invalid File Name".into())]);
    assert!(!h.files.contains_key(b"bad?.civ".as_slice()));
    // A failed load leaves the edit and its balance untouched.
    let name = e.name();
    let upgrades = e.choices().upgrades.clone();
    let points = e.choices().points;
    assert_eq!(load_civilization(&mut h, b"missing", sim_world), Err(BuilderError::File(ee_base::fs::Error::NotFound)));
    assert_eq!(e.name(), name);
    assert_eq!(e.choices().upgrades, upgrades);
    assert_eq!(e.choices().points, points);
    assert!(!h.model.state.premade_loaded);
    // load a legacy file over the edit: everything returned, its upgrades bought
    h.files.insert(b"leg.civ".to_vec(), legacy_file(b"Leg", &[CivUpgrade::new(1, 2)]));
    assert_eq!(load_civilization(&mut h, b"leg", sim_world), Ok(()));
    assert_eq!(e.name(), b"Leg");
    assert_eq!(e.choices().upgrades, vec![CivUpgrade::new(1, 2)]);
    assert!(h.model.state.premade_loaded);
    // accept: the creator applies nothing; the builder closed
    accept_changes(&mut h, sim_world);
    assert!(h.requests.is_empty());
    assert!(h.stack.is_empty());
    h.set_edited(None);
    // A reader that acquired this edit before close still owns its snapshot.
    assert_eq!(e.name(), b"Leg");
    drop(e);

    // ---- the edit of the player's civilization: the timer with custom civilizations, then accept with a name
    h.custom = true;
    h.can_buy = false;
    assert_eq!(process_timer_expired(&mut h, &camera, sim_world), Ok(()));
    let e = h.edited().expect("an edit");
    assert_eq!(e.creator, None);
    assert!(h.chosen);
    e.set_name(b"New");
    assert!(e.has_choices(&mut h, sim_world));
    accept_changes(&mut h, sim_world);
    assert_eq!(h.requests, [(PlayerId::new(1).unwrap(), b"New".to_vec(), vec![])]);
    h.set_edited(None);

    // ---- the timer without custom civilizations: the choice form, once
    h.custom = false;
    h.chosen = false;
    h.stack.clear();
    assert_eq!(process_timer_expired(&mut h, &camera, sim_world), Ok(()));
    assert_eq!(h.stack, vec![ScreenId::CivChoice]);
    assert!(h.chosen && h.locked);
    assert_eq!(process_timer_expired(&mut h, &camera, sim_world), Ok(()), "the choice form on top");
    assert_eq!(h.stack, vec![ScreenId::CivChoice]);
}

/// A file can hold any number. One that is no upgrade is refused, and the player's selected line stays unbought.
#[test]
fn a_file_s_level_0_buys_nothing() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Fake::new();
    assert_eq!(create_civilization(&mut h, &ee_render::camera::GameCamera::default(), CIV, sim_world), Ok(()));
    h.model.available.select(3, false);
    let upgrades = [CivUpgrade::new(0, 0), CivUpgrade::new(1, 0), CivUpgrade::new(1, 2)];
    h.files.insert(b"leg.civ".to_vec(), legacy_file(b"Leg", &upgrades));
    assert_eq!(load_civilization(&mut h, b"leg", sim_world), Ok(()));
    assert_eq!(h.edited().expect("an edit").choices().upgrades, upgrades[2..]);
}

#[test]
fn the_builder_opens_without_its_sounds() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Fake::new();
    h.without_sound = true;
    assert_eq!(create_civilization(&mut h, &ee_render::camera::GameCamera::default(), CIV, sim_world), Ok(()));
    assert!(!h.model.available.lines.is_empty());
}

/// The end of a campaign's scenario saves the player's own civilization over the file that is there, without a
/// question, while the builder may be open on another edit: that one stays, with its state and its form.
#[test]
fn the_players_civilization_is_saved_beside_an_open_edit() {
    let sim_world = &mut ee_sim::World::new();
    let camera = ee_render::camera::GameCamera::default();
    let mut h = Fake::new();
    assert_eq!(create_civilization(&mut h, &camera, CIV, sim_world), Ok(()));
    let open = h.edited().expect("an edit");
    open.set_name(b"Being edited");
    assert!(open.add_upgrade(&mut h, CivUpgrade::new(0, 1), sim_world));
    let state = h.model.state.clone();
    h.heard.clear();
    h.civ_purchased = vec![CivUpgrade::new(1, 2)];
    h.files.insert(b"end.civ".to_vec(), b"the last game's".to_vec());
    save_player_civilization(&mut h, b"end", sim_world);
    assert_eq!(h.files[b"end.civ".as_slice()], keyed_file(b"\"Old\"", &[b"c1.l2".to_vec()]));
    assert!(Arc::ptr_eq(&open, &h.edited().expect("the same edit")));
    assert_eq!((h.stack.as_slice(), h.heard.len(), &h.model.state), (&[ScreenId::CivBuilder][..], 0, &state));
}

/// The overwrite question is about the file it was asked for, also when the end of a campaign's scenario saves
/// another one before the player answers.
#[test]
fn the_overwrite_question_keeps_its_file() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Fake::new();
    assert_eq!(create_civilization(&mut h, &ee_render::camera::GameCamera::default(), CIV, sim_world), Ok(()));
    h.edited().expect("an edit").set_name(b"Edited");
    h.files.insert(b"mine.civ".to_vec(), b"old".to_vec());
    h.heard.clear();
    assert_eq!(save_civilization(&mut h, b"mine", sim_world), Ok(()));
    let Some(Heard::Question(question)) = h.heard.pop() else { panic!("no question") };
    save_player_civilization(&mut h, b"end", sim_world);
    let end = h.files[b"end.civ".as_slice()].clone();
    answer(&mut h, question, sim_world);
    assert_eq!(h.files[b"mine.civ".as_slice()], keyed_file(b"\"Edited\"", &[]));
    assert_eq!(h.files[b"end.civ".as_slice()], end);
}

#[test]
fn an_editor_edit_retains_only_its_own_source_after_the_form_closes() {
    let sim_world = &mut ee_sim::World::new();
    use crate::ui_runtime::world_form;
    let key = world_form::register_editor(Default::default());
    let source = world_form::editor_civ(key).unwrap();
    let other = world_form::FormKey::from_word(usize::MAX).unwrap();
    let mut host = Fake::new();
    let edit = crate::civilization::civ_edit::Editable::new(
        &mut host,
        Some(CivSource::Editor(key)),
        PlayerId::GAIA,
        Some(false),
        sim_world,
    );
    world_form::get(key).unwrap().unregister();
    assert!(world_form::editor_civ(key).is_none());
    assert!(edit.retained_editor(other).is_none());
    assert!(std::sync::Arc::ptr_eq(&source, &edit.retained_editor(key).unwrap()));
}

/// The unlimited creator counts its costs up; its points left stay 0.
#[test]
fn unlimited_creator() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Fake::new();
    let e = crate::civilization::civ_edit::Editable::new(&mut h, Some(CIV), PlayerId::GAIA, Some(true), sim_world);
    assert_eq!(e.points_left(), 0);
    assert!(e.add_upgrade(&mut h, CivUpgrade::new(0, 1), sim_world));
    assert!(e.add_upgrade(&mut h, CivUpgrade::new(0, 2), sim_world));
    assert_eq!(e.max_points(&mut h, sim_world), 2 + 4);
    assert!(e.remove_upgrade(&mut h, CivUpgrade::new(0, 1), sim_world));
    assert_eq!(e.max_points(&mut h, sim_world), 6 - 4, "the refund at the count before the removal less one");
    assert!(!e.add_upgrade(&mut h, CivUpgrade::new(0, 0), sim_world));
    assert!(!e.remove_upgrade(&mut h, CivUpgrade::new(3, 1), sim_world));
    assert!(e.apply(&mut h, sim_world));
    assert!(h.requests.is_empty());
}

/// The edit: can change by the game's kind; the costs count the civilization's own upgrades.
#[test]
fn edit_rules() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Fake::new();
    h.civ_purchased = vec![CivUpgrade::new(0, 1)];
    let e = crate::civilization::civ_edit::Editable::new(&mut h, Some(CIV), PlayerId::new(3).unwrap(), None, sim_world);
    assert_eq!(e.cost(&mut h, CivUpgrade::new(0, 2), sim_world), 2 + 2);
    assert_eq!(e.refund(&mut h, CivUpgrade::new(0, 2), sim_world), 2);
    assert_eq!(e.copy_upgrade_ids(&mut h, sim_world), vec![CivUpgrade::new(0, 1)]);
    assert!(e.can_change(&mut h, sim_world));
    h.has_game_result = true;
    assert!(!e.can_change(&mut h, sim_world));
    h.multiplayer = true;
    assert!(e.can_change(&mut h, sim_world));
    h.civ_unchanged = false;
    assert!(!e.can_change(&mut h, sim_world));
    assert!(!e.has_choices(&mut h, sim_world));
    assert!(!e.apply(&mut h, sim_world));
    e.choices().points = -5;
    assert_eq!(e.points_left(), (-5i32) as u32);
    assert!(e.add_upgrade(&mut h, CivUpgrade::new(0, 2), sim_world), "an unsigned compare: a negative left is plenty");
}

#[test]
fn builder_events_use_the_model_form_id_and_the_game_session() {
    let mut event = BuilderEvent { host: Fake::new(), form: BuilderForm::Save };
    assert_eq!(event.form(), BuilderForm::Save);
    for multiplayer in [false, true] {
        event.host.multiplayer = multiplayer;
        assert_eq!(event.is_multiplayer(), multiplayer);
    }
}

#[test]
fn a_form_without_the_list_has_no_file_and_no_selection_to_reset() {
    let mut event = BuilderEvent { host: Fake::new(), form: BuilderForm::Save };
    event.host.model.save_files.lines = vec![b"a".to_vec(), b"b".to_vec()];
    event.host.model.load_files.lines = vec![b"c".to_vec()];
    assert_eq!(event.selected_file(FileDialog::Save), Err(NoFile::NoSelection));
    event.host.model.save_files.select(1, false);
    event.host.model.load_files.select(0, false);
    assert_eq!(event.selected_file(FileDialog::Save), Ok(b"b".to_vec()));
    assert_eq!(event.reset_selection(UpgradeList::Bought), Err(BuilderError::NotFound));
    assert_eq!(event.save_name_selected(), Ok(()));
    assert_eq!(event.typed_name(NameField::File), Ok(b"b".to_vec()));
    // the save list is the event's form's, the load list any form's
    event.form = BuilderForm::Builder;
    assert_eq!(event.selected_file(FileDialog::Save), Err(NoFile::NoList));
    assert_eq!(event.selected_file(FileDialog::Load), Ok(b"c".to_vec()));
    event.host.model.bought.lines = vec![civ_list::tests::heading("", 0); 3];
    event.host.model.bought.select(2, false);
    assert_eq!(event.reset_selection(UpgradeList::Bought), Ok(()));
    assert_eq!(event.host.model.bought.current(), Some(0));
}

/// The scenario editor's builder hides the points left. The forms' model stays, so a game's builder shows them again.
#[test]
fn the_points_left_come_back_after_the_editors_builder() {
    use crate::civilization::civ_builder::opened;
    let mut event = BuilderEvent { host: Fake::new(), form: BuilderForm::Builder };
    let points_shown = |event: &BuilderEvent<Fake>| !event.host.model.shown.hide_points;
    let editor = OpenButtons { exit: true, load: true, save: true, hide_points: true, ..OpenButtons::default() };
    opened(&mut event, editor);
    assert!(!points_shown(&event) && !event.host.model.shown.accept);
    opened(&mut event, OpenButtons { accept: true, load: true, ..OpenButtons::default() });
    assert!(points_shown(&event) && event.host.model.shown.accept);
}
