//! Unit tests (Levels 1–3) for the iced Scenario Editor Sub-Dialogs (`editor_subscreens.rs`).

use ee_base::string_ids;
use std::collections::BTreeMap;

use super::*;
use crate::editor::editor_groups::EditorPage;
use crate::editor::editor_players::{tech::TechList, UnitLimits};
use ee_iced::Rgba;
use iced_core::{Font, Pixels, Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

/// The editor as the screen reads it: what a test leaves out is empty or hidden.
#[derive(Default)]
struct FakeSubscreensHost {
    strings: BTreeMap<u32, String>,
    active_tab: EditorPage,
    page: PlayerPage,
    colors: BTreeMap<usize, [u8; 3]>,
    combos: BTreeMap<Combo, ComboSnapshot>,
    cells: BTreeMap<Cell, String>,
    checks: BTreeMap<PlayerCheck, bool>,
    citizens: BTreeMap<usize, PlayerSlider>,
    options: GameOptions,
    grid: Option<(DiplomacyGrid, usize)>,
    tech: TechPage,
    help: Option<HelpPopup>,
}

fn combo<const N: usize>(lines: [&str; N], selected: usize) -> ComboSnapshot {
    ComboSnapshot { lines: lines.map(str::to_owned).to_vec(), selected: Some(selected) }
}

fn epoch(row: usize, start: bool) -> Combo {
    Combo::Epoch(EpochField { row, start })
}

fn resource(row: usize, column: usize) -> Cell {
    Cell::Resource(PlayerResource { row, column })
}

fn ai(row: usize, flag: usize) -> PlayerCheck {
    PlayerCheck { row, flag: PlayerFlag::Ai(flag) }
}

fn pair(row: u32, col: u32) -> PlayerPair {
    PlayerPair::all().find(|pair| (pair.row(), pair.col()) == (row, col)).unwrap()
}

/// The options page of a new scenario.
fn game_options(limits: UnitLimits) -> GameOptions {
    GameOptions::new(0, limits)
}

impl FakeSubscreensHost {
    /// Populates the string table entries read by [`Snapshot::read`] (matching `ee_base::string_ids`).
    fn with_strings(tab: EditorPage) -> Self {
        let mut h = Self { active_tab: tab, ..Default::default() };
        for (id, text) in [
            (20519, "Player Page 1"),
            (20520, "Player Page 2"),
            (20521, "Tech Tree"),
            (20522, "Set All Players"),
            (20523, "Player"),
            (20528, "Enable Technologies"),
            (20529, "Disable Technologies"),
            (20530, "Unit Types"),
            (20531, "Units"),
            (20532, "Buildings"),
            (20533, "Technologies"),
            (20534, "Wonders"),
            (20543, "Map Image"),
            (20544, "Movie"),
            (20545, "Sound Over"),
            (20546, "Options"),
            (20547, "Display Epochs"),
            (20548, "End Epoch"),
            (20549, "Scenario Instructions"),
            (20551, "Hints"),
            (20552, "Human"),
            (20565, "AI Settings"),
            (30116, "Food"),
            (30117, "Wood"),
            (30118, "Stone"),
            (30119, "Gold"),
            (30120, "Iron"),
            (30455, "CPU"),
            (30471, "Import"),
            (30472, "Export"),
            (30473, "Localization Text File Name"),
            (string_ids::IDS_MAX_PLAYERS, "Max Players"),
            (string_ids::IDS_ALL_PLAYERS, "All Players"),
            (string_ids::IDS_LOBBY_RESOURCES, "Resources"),
            (string_ids::IDS_START_EPOCH, "Start Epoch"),
        ] {
            h.strings.insert(id, text.into());
        }
        h
    }

    fn sample(tab: EditorPage) -> Self {
        let mut h = Self::with_strings(tab);
        h.combos.insert(Combo::Player, combo(["Athens", "Persia", "Sparta"], 0));
        h.combos.insert(Combo::MaxPlayers, combo(["2 Players", "3 Players"], 0));
        for row in 0..=2 {
            let caps = if row == 0 { ["1000"; 5] } else { ["15000", "15000", "5000", "10000", "10000"] };
            for (column, cap) in caps.into_iter().enumerate() {
                h.cells.insert(resource(row, column), cap.into());
            }
            h.combos.insert(epoch(row, true), combo(["Prehistoric Age"], 0));
            h.combos.insert(epoch(row, false), combo(["Space Age"], 0));
        }
        let limits = crate::app::game_options::DEFAULT_UNIT_LIMIT as i32;
        let max = crate::app::game_options::MAX_UNIT_LIMIT as i32;
        h.options = game_options(UnitLimits { min: 50, max, default: limits });
        h.colors = [(1, [0, 0, 255]), (2, [255, 0, 0])].into();
        h.tech.lists[0] = tech_list(&["Clubman", "Granary"], None);
        h.tech.lists[1] = tech_list(&["Catapult"], None);
        h
    }
}

fn tech_list(labels: &[&str], selected: Option<usize>) -> TechList {
    TechList {
        ids: (0..labels.len() as i32).map(ee_sim::ids::TechnologyId::new).collect(),
        labels: labels.iter().map(|&label| label.to_owned()).collect(),
        selected,
        top: 0,
    }
}

impl EditorSubscreensHost for FakeSubscreensHost {
    fn string(&mut self, id: u32) -> String {
        self.strings.get(&id).cloned().unwrap_or_default()
    }

    fn active_page(&mut self) -> EditorPage {
        self.active_tab
    }

    fn players_page(&mut self) -> PlayerPage {
        self.page
    }

    fn player_color(&mut self, row: usize) -> Option<[u8; 3]> {
        self.colors.get(&row).copied()
    }

    fn combo(&mut self, combo: Combo) -> Option<ComboSnapshot> {
        self.combos.get(&combo).cloned()
    }

    fn cell(&mut self, cell: Cell) -> String {
        self.cells.get(&cell).cloned().unwrap_or_default()
    }

    fn player_check(&mut self, check: PlayerCheck) -> Option<bool> {
        self.checks.get(&check).copied()
    }

    fn citizens(&mut self, row: usize) -> PlayerSlider {
        self.citizens.get(&row).copied().unwrap_or_else(|| PlayerSlider::citizens(row))
    }

    fn game_options(&mut self) -> GameOptions {
        self.options
    }

    fn diplomacy_grid(&mut self) -> Option<(DiplomacyGrid, usize)> {
        self.grid.clone()
    }

    fn tech_page(&mut self) -> TechPage {
        self.tech.clone()
    }

    fn help_popup(&mut self) -> Option<HelpPopup> {
        self.help.clone()
    }
}

fn synthetic_assets() -> Assets {
    let full_bg = Rgba { width: 16, height: 16, pixels: [220, 205, 175, 255].repeat(16 * 16), scale: 1 }.handle();
    let panel_rgba = Rgba { width: 16, height: 16, pixels: [225, 210, 175, 255].repeat(16 * 16), scale: 1 };
    let buttons_rgba = Rgba { width: 256, height: 256, pixels: [120, 105, 80, 255].repeat(256 * 256), scale: 1 };
    let controls_sheet = Rgba { width: 128, height: 128, pixels: [180, 185, 190, 255].repeat(128 * 128), scale: 1 };
    Assets { full_bg, chrome: EditorChromeAssets::from_textures(&panel_rgba, &buttons_rgba, &controls_sheet) }
}

fn check_snapshot(ui: &mut Simulator<'_, Message, Theme, Cpu>, name: &str) -> String {
    crate::iced_ui::golden::check(ui, name)
}

// =====================================================================================================================
// Level 1: Logic, Host Reads, Sub-Dialog Switching, Property & Action Dispatch
// =====================================================================================================================

#[test]
fn snapshot_reads_host_and_maps_form_tabs() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeSubscreensHost::sample(EditorPage::Players);
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(snap.page, Subscreen::Players(PlayerPage::Resources));
    assert_eq!(snap.combos[&Combo::Player].lines, ["Athens", "Persia", "Sparta"]);
    host.active_tab = EditorPage::Instructions;
    assert_eq!(Snapshot::read(&mut host, sim_world).page, Subscreen::Instructions);

    assert!(!is_subscreen_tab(EditorPage::Map));
    assert!(is_subscreen_tab(EditorPage::Players));
    assert!(is_subscreen_tab(EditorPage::Instructions));
    assert!(!is_subscreen_tab(EditorPage::Terrain));

    // Empty host stays empty (no demo/placeholder data)
    let mut empty = FakeSubscreensHost::with_strings(EditorPage::Players);
    let snap_empty = Snapshot::read(&mut empty, sim_world);
    assert!(snap_empty.player_rows.is_empty());
    assert!(snap_empty.combos.is_empty());
    assert_eq!(snap_empty.tech, TechPage::default());
}

#[test]
#[should_panic(expected = "missing string table entry")]
fn missing_string_table_entry_panics_in_tests() {
    let sim_world = &ee_sim::World::new();
    let mut empty = FakeSubscreensHost::default();
    let _ = Snapshot::read(&mut empty, sim_world);
}

#[test]
fn snapshot_reads_live_colors_epochs_and_tech_selection() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = FakeSubscreensHost::sample(EditorPage::Players);
    h.colors.insert(1, [12, 34, 56]);
    h.colors.insert(2, [200, 100, 50]);
    // Live tech selection on disabled list (no enabled selection)
    h.tech.lists[0].selected = None;
    h.tech.lists[1].selected = Some(0);
    h.combos.insert(epoch(1, true), combo(["First", "Second", "Third"], 2));
    // Localized string table labels
    h.strings.insert(string_ids::IDS_SE_HUMAN, "Mensch".into());
    h.strings.insert(string_ids::IDS_SE_PLAYER, "Spieler".into());
    h.strings.insert(string_ids::IDS_START_EPOCH, "Startepoche".into());

    let snap = Snapshot::read(&mut h, sim_world);
    assert_eq!(snap.player_rows[0].color_rgb, [12, 34, 56]);
    assert_eq!(snap.player_rows[1].color_rgb, [200, 100, 50]);
    assert_eq!(snap.player_rows[0].title, "Mensch");
    assert_eq!(snap.player_rows[1].title, "Spieler 2");
    assert_eq!(snap.combos[&epoch(1, true)].text(), "Third");
    assert_eq!(snap.tech.lists.each_ref().map(|list| list.selected), [None, Some(0)]);
    assert_eq!(snap.start_epoch_label, "Startepoche");
    assert_eq!(snap.set_all_players_label, "Set All Players");
}

#[test]
fn players_instructions_and_tech_dispatch_correctly() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeSubscreensHost::sample(EditorPage::Players);
    let mut screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));

    assert_eq!(screen.update(Message::ImportText), vec![Action::ImportText]);
    assert_eq!(screen.update(Message::ExportText), vec![Action::ExportText]);

    // The tech page
    assert_eq!(
        screen.update(Message::SelectPlayersPage(PlayerPage::Tech)),
        vec![Action::SelectPlayerPage(PlayerPage::Tech)]
    );
    assert_eq!(
        screen.update(Message::SelectTechType(TechFilter::Heroes)),
        vec![Action::SelectTechFilter(TechFilter::Heroes)]
    );
    assert_eq!(screen.snapshot().tech.filter, TechFilter::Heroes);
    for (side, line) in [(Side::Enabled, 1), (Side::Disabled, 0)] {
        assert_eq!(screen.update(Message::SelectTechnology(side, line)), vec![Action::SelectTechnology(side, line)]);
        assert_eq!(screen.snapshot().tech.lists[side as usize].selected, Some(line));
    }
    assert_eq!(
        screen.update(Message::HoldTechnology(TechArrow::Right)),
        vec![Action::MoveTechnology(TechArrow::Right)]
    );
    assert_eq!(screen.repeat_tech_move(100), None);
    assert_eq!(screen.repeat_tech_move(599), None);
    assert_eq!(screen.repeat_tech_move(600), Some(Message::MoveTechnology(TechArrow::Right)));
    assert_eq!(screen.repeat_tech_move(799), None);
    assert_eq!(screen.repeat_tech_move(800), Some(Message::MoveTechnology(TechArrow::Right)));
    screen.update(Message::ReleaseTechnology(TechArrow::Right));
    assert_eq!(screen.repeat_tech_move(1200), None);
    assert_eq!(
        screen.update(Message::MoveTechnology(TechArrow::AllLeft)),
        vec![Action::MoveTechnology(TechArrow::AllLeft)]
    );
    assert_eq!(screen.repeat_tech_move(2000), None);
    assert_eq!(screen.update(Message::ToggleDisplayEpochs), vec![Action::SetDisplayEpochs(true)]);
    assert!(screen.snapshot().tech.display_epochs);
    assert_eq!(screen.update(Message::ToggleDisplayEpochs), vec![Action::SetDisplayEpochs(false)]);
    assert!(!screen.snapshot().tech.display_epochs);
    assert_eq!(screen.update(Message::OpenCivBuilder), vec![Action::ScenarioEvent(ScenarioEvent::OpenCivBuilder)]);
}

// =====================================================================================================================
// Level 2 & 3: Simulator Interaction, Probe Keys, and CPU Golden Snapshots
// =====================================================================================================================

#[test]
fn simulator_probes_and_clicks_subscreens() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut host = FakeSubscreensHost::sample(EditorPage::Players);
    let mut screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));

    let mut renderer = Cpu::new(Font::with_name("Fira Sans"), Pixels(16.0));
    let probed = ee_iced::probe::probe(screen.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = probed.iter().map(|p| p.key).collect();
    for expected in ["se_tab_map", "se_tab_players", "se_tab_triggers", "se_tab_terrain", "esub_players_general"] {
        assert!(keys.contains(&expected), "missing probe key {expected} in {keys:?}");
    }

    // Click AI Settings sub-tab via Simulator
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    ui.click("AI Settings").expect("click AI Settings");
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert!(msgs.contains(&Message::SelectPlayersPage(PlayerPage::Ai)));

    // Switch to Tech and verify toolkit exact positions (`editor/editor_players.rs:691-733`)
    screen.update(Message::SelectPlayersPage(PlayerPage::Tech));
    let probed_tech = ee_iced::probe::probe(screen.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let find_rect = |key: &str| {
        probed_tech.iter().find(|p| p.key == key).unwrap_or_else(|| panic!("missing tech probe key {key}")).bounds
    };
    let player_lbl = find_rect("esub_tech_player_label");
    assert_eq!((player_lbl.x, player_lbl.y, player_lbl.width), (5.0, 50.0, 140.0));
    for i in 0..4 {
        let r = find_rect(&format!("esub_tech_type_{i}"));
        assert_eq!((r.x, r.y, r.width, r.height), (5.0, 220.0 + i as f32 * 25.0, 140.0, 24.0));
    }
    let enabled = find_rect("esub_tech_enabled_list");
    assert_eq!((enabled.x, enabled.y, enabled.width, enabled.height), (245.0, 74.0, 250.0, 450.0));
    let disabled = find_rect("esub_tech_disabled_list");
    assert_eq!((disabled.x, disabled.y, disabled.width, disabled.height), (545.0, 74.0, 250.0, 450.0));
    for (k, y) in [240.0, 271.0, 302.0, 333.0].into_iter().enumerate() {
        let r = find_rect(&format!("esub_tech_arrow_{k}"));
        assert_eq!((r.x, r.y), (500.0, y));
    }
    let display_epochs = find_rect("esub_tech_display_epochs");
    assert_eq!((display_epochs.x, display_epochs.y), (5.0, 370.0));
}

#[test]
fn golden_snapshots_for_editor_subscreens() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut hashes = Vec::new();
    for (tab, page, name) in [
        (EditorPage::Players, PlayerPage::Resources, "editor_subscreens_players"),
        (EditorPage::Players, PlayerPage::Players, "editor_subscreens_players_page2"),
        (EditorPage::Players, PlayerPage::Ai, "editor_subscreens_players_ai"),
        (EditorPage::Players, PlayerPage::Options, "editor_subscreens_players_options"),
        (EditorPage::Players, PlayerPage::Tech, "editor_subscreens_tech"),
        (EditorPage::Instructions, PlayerPage::Resources, "editor_subscreens_instructions"),
    ] {
        let mut host = FakeSubscreensHost::sample(tab);
        host.page = page;
        let screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
        let mut ui: Simulator<'_, Message, Theme, Cpu> =
            Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
        let h = check_snapshot(&mut ui, name);
        hashes.push((name, h));
    }

    // every page has its own picture
    for i in 0..hashes.len() {
        for j in (i + 1)..hashes.len() {
            assert_ne!(hashes[i].1, hashes[j].1, "{} and {} should differ", hashes[i].0, hashes[j].0);
        }
    }
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let sim_world = &mut ee_sim::World::new();
    for (tab, page) in PlayerPage::ALL
        .map(|page| (EditorPage::Players, page))
        .into_iter()
        .chain([(EditorPage::Instructions, PlayerPage::default())])
    {
        let mut host = FakeSubscreensHost::sample(tab);
        host.page = page;
        let screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
        crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("editor_subscreens", |size| {
            screen.view::<Cpu>(size)
        });
    }
}

// Combo boxes and edit cells (P3-5 step 0): the drop-downs and cells the toolkit's controls had
// =====================================================================================================================

const EPOCHS: [&str; 15] = [
    "Prehistoric Age",
    "Stone Age",
    "Copper Age",
    "Bronze Age",
    "Dark Age",
    "Middle Ages",
    "Renaissance",
    "Imperial Age",
    "Industrial Age",
    "Atomic Age - WW1",
    "Atomic Age - WW2",
    "Atomic Age - Modern",
    "Digital Age",
    "Nano Age",
    "Space Age",
];

/// The sample's Players tab with the editor's real combo lines: every epoch, the civilizations, the AI engines.
fn players_host() -> FakeSubscreensHost {
    let mut h = FakeSubscreensHost::sample(EditorPage::Players);
    h.colors = [(1, [0; 3]), (2, [0; 3])].into();
    let counts = (2..=16).map(|n| format!("{n} Players")).collect();
    h.combos.insert(Combo::MaxPlayers, ComboSnapshot { lines: counts, selected: Some(0) });
    for row in 0..=2 {
        h.combos.insert(epoch(row, true), combo(EPOCHS, 0));
        h.combos.insert(epoch(row, false), combo(EPOCHS, 14));
        h.combos.insert(Combo::Civilization { row }, combo(["None", "Babylonians", "Greeks", "Romans"], 0));
        if row != 0 {
            h.cells.insert(Cell::Name { row }, format!("Player {row}"));
        }
    }
    h.combos.insert(Combo::Engine { row: 2 }, combo(["Classic", "Classic Lua"], 1));
    h
}

#[test]
fn player_pages_dispatch_typed_selections_including_the_tech_tree() {
    let sim_world = &mut ee_sim::World::new();
    let mut screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut players_host(), sim_world));
    for page in PlayerPage::ALL {
        assert_eq!(screen.update(Message::SelectPlayersPage(page)), vec![Action::SelectPlayerPage(page)]);
        assert_eq!(screen.snapshot().page, Subscreen::Players(page));
    }
}

fn players_screen(page: PlayerPage, sim_world: &ee_sim::World) -> EditorSubscreensScreen {
    let mut host = players_host();
    host.page = page;
    EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world))
}

const HUMAN_END_EPOCH: Combo = Combo::Epoch(EpochField { row: 1, start: false });

#[test]
fn snapshot_reads_the_shown_combo_boxes_lines() {
    let sim_world = &mut ee_sim::World::new();
    let screen = players_screen(PlayerPage::Resources, sim_world);
    let s = screen.snapshot();
    assert_eq!(s.player_rows.iter().map(|r| r.row).collect::<Vec<_>>(), [1, 2]);
    let end = &s.combos[&HUMAN_END_EPOCH];
    assert_eq!((end.lines.len(), end.selected), (15, Some(14)));
    assert_eq!(s.combos[&Combo::MaxPlayers].lines.len(), 15);
    assert!(s.combos.contains_key(&Combo::Civilization { row: 0 }));
    assert!(!s.combos.contains_key(&Combo::Engine { row: 1 }), "the human's engine is hidden");
}

#[test]
fn dropdown_opens_below_the_box_or_above_it_as_the_toolkit() {
    // measured: the Human row's End Epoch list (620, 130): from y 149, 261 pixels high (15 lines of 17, a 2 px
    // bevel, inclusive edges)
    assert_eq!(dropdown_rect(130.0, 15, LIST_MAX_HEIGHT), (149.0, 261.0));
    // the limit caps it
    assert_eq!(dropdown_rect(130.0, 40, LIST_MAX_HEIGHT), (149.0, 401.0));
    // a box low on the form with more room above opens upwards, ending a pixel above the box
    let (top, h) = dropdown_rect(600.0, 15, LIST_MAX_HEIGHT);
    assert_eq!(top + h, 600.0);
    assert_eq!(h, 261.0);
    // no room either side beyond the room above
    let (top, h) = dropdown_rect(700.0, 60, 2000.0);
    assert_eq!((top, h), (0.0, 700.0));
}

#[test]
fn cells_take_what_the_toolkit_edit_boxes_take() {
    assert_eq!(cell_limits(resource(0, 4)), (6, true));
    assert_eq!(cell_limits(resource(1, 0)), (6, true));
    assert_eq!(cell_limits(Cell::Name { row: 16 }), (50, false));
    assert_eq!(edit_filter("12a34b5678", 6, true), "123456");
    assert_eq!(edit_filter("Ramses II", 50, false), "Ramses II");
    assert_eq!(edit_filter(&"x".repeat(60), 50, false).len(), 50);
}

#[test]
fn combo_opens_picks_a_line_and_commits_it_on_the_toolkit() {
    let sim_world = &mut ee_sim::World::new();
    let mut screen = players_screen(PlayerPage::Resources, sim_world);
    assert_eq!(screen.update(Message::ToggleCombo(HUMAN_END_EPOCH)), vec![]);
    assert_eq!(screen.open_combo(), Some(HUMAN_END_EPOCH));
    // a second click on it closes it
    screen.update(Message::ToggleCombo(HUMAN_END_EPOCH));
    assert_eq!(screen.open_combo(), None);
    // a click elsewhere only closes it
    screen.update(Message::ToggleCombo(HUMAN_END_EPOCH));
    assert_eq!(screen.update(Message::CloseCombo), vec![]);
    assert_eq!(screen.open_combo(), None);

    screen.update(Message::ToggleCombo(HUMAN_END_EPOCH));
    let actions = screen.update(Message::SelectComboLine(HUMAN_END_EPOCH, 8));
    assert_eq!(actions, vec![Action::CommitComboLine(HUMAN_END_EPOCH, 8)]);
    assert_eq!(screen.open_combo(), None);
    assert_eq!(screen.snapshot().combos[&HUMAN_END_EPOCH].text(), "Industrial Age");
    assert_eq!(screen.snapshot().combos[&HUMAN_END_EPOCH].selected, Some(8));
    // a line past the list does nothing
    assert_eq!(screen.update(Message::SelectComboLine(HUMAN_END_EPOCH, 15)), vec![]);

    for (combo, line, text) in [
        (Combo::MaxPlayers, 2usize, "4 Players"),
        (epoch(0, true), 3, "Bronze Age"),
        (epoch(0, false), 12, "Digital Age"),
    ] {
        assert_eq!(screen.update(Message::SelectComboLine(combo, line)), vec![Action::CommitComboLine(combo, line)]);
        assert_eq!(screen.snapshot().combos[&combo].text(), text);
    }
}

#[test]
fn cells_send_the_filtered_text_to_the_toolkit() {
    let sim_world = &mut ee_sim::World::new();
    let mut screen = players_screen(PlayerPage::Resources, sim_world);
    for (cell, typed, text) in
        [(resource(1, 0), "2500x0", "25000"), (resource(0, 2), "77", "77"), (Cell::Name { row: 2 }, "Ramses", "Ramses")]
    {
        let actions = screen.update(Message::EditCell(cell, typed.into()));
        assert_eq!(actions, vec![Action::SetEditText(cell, text.into())]);
        assert_eq!(screen.snapshot().cells[&cell], text);
    }
}

#[test]
fn combo_rects_follow_the_shown_page() {
    let sim_world = &mut ee_sim::World::new();
    let mut screen = players_screen(PlayerPage::Resources, sim_world);
    assert_eq!(screen.combo_rect(HUMAN_END_EPOCH), Some([620.0, 130.0, 175.0]));
    assert_eq!(screen.combo_rect(epoch(2, true)), Some([440.0, 156.0, 175.0]));
    assert_eq!(screen.combo_rect(Combo::MaxPlayers), Some([5.0, 47.0, 125.0]));
    let civilization = Combo::Civilization { row: 1 };
    assert_eq!(screen.combo_rect(civilization), None, "page 2's");
    screen.update(Message::SelectPlayersPage(PlayerPage::Players));
    assert_eq!(screen.combo_rect(civilization), Some([325.0, 130.0, 175.0]));
    assert_eq!(screen.combo_rect(HUMAN_END_EPOCH), None);
    assert_eq!(screen.combo_rect(Combo::Engine { row: 2 }), Some([605.0, 156.0, 175.0]));
    assert_eq!(screen.combo_rect(Combo::Engine { row: 1 }), None, "the human's engine is hidden");
}

fn click_at(ui: &mut Simulator<'_, Message, Theme, Cpu>, at: iced_core::Point) {
    ui.point_at(at);
    ui.simulate(ee_iced::events::click_at(at));
}

#[test]
fn simulator_opens_the_epoch_list_and_picks_a_line() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut screen = players_screen(PlayerPage::Resources, sim_world);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    // the exercise's point: the Human row's End Epoch box
    click_at(&mut ui, iced_core::Point::new(707.0, 139.0));
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(msgs, vec![Message::ToggleCombo(HUMAN_END_EPOCH)]);
    for m in msgs {
        screen.update(m);
    }

    // the drop-down is where the toolkit draws its list, probed for the fixture
    let mut renderer = Cpu::new(Font::with_name("Fira Sans"), Pixels(16.0));
    let probed = ee_iced::probe::probe(screen.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let popup = probed.iter().find(|p| p.key == "combo_popup").expect("the drop-down is probed");
    assert_eq!((popup.bounds.x, popup.bounds.y, popup.bounds.width, popup.bounds.height), (620.0, 149.0, 175.0, 261.0));

    // line 3 (Bronze Age) is 17 px a line from 2 px in
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, iced_core::Point::new(680.0, 149.0 + 2.0 + 3.0 * 17.0 + 8.0));
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(msgs, vec![Message::SelectComboLine(HUMAN_END_EPOCH, 3)]);

    // a click outside the list only closes it (the Player Page 2 tab under it is not pressed)
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, iced_core::Point::new(225.0, 12.0));
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(msgs, vec![Message::CloseCombo]);
}

#[test]
fn simulator_types_into_a_resource_cell() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let screen = players_screen(PlayerPage::Resources, sim_world);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    // the Human row's Food cell (145, 130, 55 x 24), clicked past its text (the caret at the end)
    click_at(&mut ui, iced_core::Point::new(196.0, 142.0));
    ui.typewrite("7");
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert!(msgs.contains(&Message::EditCell(resource(1, 0), "150007".into())), "{msgs:?}");
}

#[test]
fn simulator_opens_page2_and_instructions_combo_boxes() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut screen = players_screen(PlayerPage::Players, sim_world);
    assert_eq!(screen.snapshot().page, Subscreen::Players(PlayerPage::Players));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    // Player 2's AI engine (605, 156)
    click_at(&mut ui, iced_core::Point::new(690.0, 165.0));
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(msgs, vec![Message::ToggleCombo(Combo::Engine { row: 2 })]);

    let mut host = FakeSubscreensHost::sample(EditorPage::Instructions);
    let files = Combo::Media(MediaFile::Map);
    host.combos.insert(files, combo(["none", "marathon.jpg"], 0));
    screen.set_snapshot(Snapshot::read(&mut host, sim_world));
    assert_eq!(screen.snapshot().combos[&files].lines.len(), 2);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, iced_core::Point::new(60.0, 31.0));
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(msgs, vec![Message::ToggleCombo(files)]);
    screen.update(Message::ToggleCombo(files));
    assert_eq!(screen.update(Message::SelectComboLine(files, 1)), vec![Action::CommitComboLine(files, 1)]);
    assert_eq!(screen.snapshot().combos[&files].text(), "marathon.jpg");
}

#[test]
fn golden_snapshots_for_open_combo_boxes() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut hashes = Vec::new();
    let mut screen = players_screen(PlayerPage::Resources, sim_world);
    screen.update(Message::ToggleCombo(HUMAN_END_EPOCH));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    hashes.push(check_snapshot(&mut ui, "editor_subscreens_players_epoch_list"));
    drop(ui);
    screen.update(Message::ToggleCombo(Combo::MaxPlayers));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    hashes.push(check_snapshot(&mut ui, "editor_subscreens_players_max_list"));

    let mut screen = players_screen(PlayerPage::Players, sim_world);
    screen.update(Message::ToggleCombo(Combo::Civilization { row: 1 }));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    hashes.push(check_snapshot(&mut ui, "editor_subscreens_players_civ_list"));
    assert_ne!(hashes[0], hashes[1]);
    assert_ne!(hashes[1], hashes[2]);
}

#[test]
fn wide_window_keeps_the_toolkit_places() {
    let sim_world = &mut ee_sim::World::new();
    // 1226 x 768: the tabs' controls and the bottom strip stay at their 1024-pixel places, Scenfull stretches
    theme::load_test_fonts();
    let wide = Size::new(1226.0, 768.0);
    let screen = players_screen(PlayerPage::Resources, sim_world);
    let mut renderer = Cpu::new(Font::with_name("Fira Sans"), Pixels(16.0));
    let probed = ee_iced::probe::probe(screen.view::<Cpu>(wide), wide, &mut renderer);
    let at = |key: &str| probed.iter().find(|p| p.key == key).unwrap_or_else(|| panic!("{key}")).bounds;
    assert_eq!(at("se_tab_players").x, 220.0);
    assert_eq!(at("se_tab_instructions").x, 264.0);
    let end = probed.iter().filter(|p| p.key == "esub_players_end_epoch").nth(1).expect("the Human row's").bounds;
    assert_eq!((end.x, end.y), (620.0, 130.0));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), wide, screen.view::<Cpu>(wide));
    // the exercise's clicks: the tabs 44 pixels apart from x 15
    click_at(&mut ui, iced_core::Point::new(44.0 * 6.0 + 15.0, 750.0));
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(msgs, vec![Message::SwitchFormTab(EditorPage::Instructions)]);
}

// ---- P3-5b: the Players tab's check boxes, sliders, Set All Players, colours, the diplomacy grid and the
// Instructions tab's text boxes

/// The Players tab on `page` with the AI rows shown (player 2 a computer), sliders and the options page's grid.
fn live_players_host(page: PlayerPage) -> FakeSubscreensHost {
    let mut h = players_host();
    h.page = page;
    for flag in 0..8 {
        h.checks.insert(ai(0, flag), flag == 7);
        h.checks.insert(ai(2, flag), matches!(flag, 0 | 3));
    }
    h.checks.insert(PlayerCheck { row: 2, flag: PlayerFlag::CpuOnly }, false);
    h.checks.insert(PlayerCheck { row: 2, flag: PlayerFlag::SharedLos }, true);
    let mut citizens = PlayerSlider::citizens(2);
    citizens.drag(600);
    citizens.value = 30;
    h.citizens.insert(2, citizens);
    // the options page: three players, their pairs (1-2 allies, 1-3 and 2-3 enemies), the unit limit's thumb
    let mut grid = DiplomacyGrid::default();
    grid.toggle(pair(1, 2));
    grid.hide_sprites_for_test();
    h.grid = Some((grid, 3));
    // These rules place the 500 limit at x=640 in the original fixture.
    h.options = game_options(UnitLimits { min: 100, max: 1160, default: 500 });
    h.options.checks[1] = true;
    h
}

fn live_players_screen(page: PlayerPage, sim_world: &ee_sim::World) -> EditorSubscreensScreen {
    EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut live_players_host(page), sim_world))
}

#[test]
fn snapshot_reads_the_checks_thumbs_grid_and_history() {
    let sim_world = &mut ee_sim::World::new();
    let s = live_players_screen(PlayerPage::Ai, sim_world).snapshot().clone();
    let checked = |row| std::array::from_fn(|flag| s.checks[&Check::Player(ai(row, flag))]);
    assert_eq!(checked(2), [true, false, false, true, false, false, false, false]);
    assert_eq!(checked(0), [false, false, false, false, false, false, false, true]);
    assert!(!s.checks.contains_key(&Check::ai(1, 0)), "the human's boxes are hidden");
    assert_eq!(s.sliders[&SliderField::Citizens { row: 2 }].thumb(), [600, 156, 619, 175]);
    assert_eq!((s.checks[&Check::cpu_only(2)], s.checks[&Check::shared_los(2)]), (false, true));
    let grid = &s.game_options_page.diplomacy_cells;
    let pairs: Vec<_> = grid.iter().map(|cell| (cell.pair.row(), cell.pair.col(), cell.allies)).collect();
    assert_eq!(pairs, [(1, 2, true), (1, 3, false), (2, 3, false)], "the pairs of three players");
    assert_eq!(grid[2].pair.origin(), [324, 150]);
    assert_eq!(s.sliders[&SliderField::UnitLimit].thumb(), [640, 114, 659, 133]);
    assert!(s.checks[&Check::Rule(Rule::ALL[1])]);
    let mut host = FakeSubscreensHost::sample(EditorPage::Instructions);
    host.cells.insert(Cell::Text(TextField::Hints), "a hint".into());
    host.cells.insert(Cell::Text(TextField::History), "a history".into());
    let s = Snapshot::read(&mut host, sim_world);
    assert_eq!(s.cells[&Cell::Text(TextField::Hints)], "a hint");
    assert_eq!(s.cells[&Cell::Text(TextField::History)], "a history");
}

#[test]
fn the_pairs_follow_the_toolkits_making_order() {
    let pairs: Vec<_> = PlayerPair::all().map(|pair| (pair.id(), pair.row(), pair.col())).collect();
    assert_eq!(pairs.len(), 120);
    assert_eq!(pairs[0], (1245, 1, 2));
    assert_eq!(pairs[14], (1259, 1, 16));
    assert_eq!(pairs[15], (1260, 2, 3));
    assert_eq!(pairs[119], (1364, 15, 16));
}

#[test]
fn checks_sliders_and_buttons_reach_the_toolkit_controls() {
    let sim_world = &mut ee_sim::World::new();
    let mut screen = live_players_screen(PlayerPage::Ai, sim_world);
    for (check, checked) in [
        (Check::ai(2, 3), false),
        (Check::ai(0, 2), true),
        (Check::shared_los(2), false),
        (Check::Rule(Rule::ALL[4]), true),
    ] {
        assert_eq!(screen.update(Message::ToggleCheck(check)), vec![Action::ToggleCheck(check)]);
        assert_eq!(screen.snapshot().checks[&check], checked);
    }
    assert_eq!(screen.update(Message::ToggleCheck(Check::ai(1, 0))), vec![], "a hidden box");
    // sliders: the drag and the release go to the editor's slider (its value, trigger and count label)
    let slider = SliderField::Citizens { row: 2 };
    assert_eq!(
        screen.update(Message::SliderDrag { slider, x: 640, y: 160 }),
        vec![Action::SliderDragTo { slider, x: 640, y: 160 }]
    );
    assert_eq!(
        screen.update(Message::SliderRelease { slider, x: 680, y: 160 }),
        vec![Action::SliderReleaseAt { slider, x: 680, y: 160 }]
    );
    assert_eq!(screen.update(Message::SetAllPlayers), vec![Action::SetAllPlayers]);
    assert_eq!(
        screen.update(Message::CycleColor { row: 1, back: true }),
        vec![Action::CycleColor { row: 1, back: true }]
    );
    // the grid: a shown pair toggles, an unknown one does nothing
    let shown = pair(1, 3);
    assert_eq!(screen.update(Message::ToggleDiplomacy(shown)), vec![Action::ToggleDiplomacy(shown)]);
    assert!(screen.snapshot().game_options_page.diplomacy_cells[1].allies);
    assert_eq!(screen.update(Message::ToggleDiplomacy(pair(9, 10))), vec![]);
    // the toolbar is the editor form's
    assert_eq!(
        screen.update(Message::Toolbar(ToolbarAction::Save)),
        vec![Action::ScenarioEvent(crate::editor::scenario_editor::ScenarioEvent::SaveScenario)]
    );
}

#[test]
fn instructions_edit_the_complete_draft_and_forward_lookup_requests() {
    let sim_world = &mut ee_sim::World::new();
    let mut screen = EditorSubscreensScreen::new(
        synthetic_assets(),
        Snapshot::read(&mut FakeSubscreensHost::sample(EditorPage::Instructions), sim_world),
    );
    let (history, file_name) = (Cell::Text(TextField::History), Cell::Text(TextField::Localization));
    assert_eq!(cell_limits(history), (usize::MAX, false));
    assert_eq!(cell_limits(file_name), (0x100, false));
    let actions = screen.update(Message::EditCell(history, "///12".into()));
    assert_eq!(actions, vec![Action::SetEditText(history, "///12".into())]);
    assert_eq!(screen.snapshot().cells[&history], "///12");
    let actions = screen.update(Message::EditCell(file_name, "x".repeat(300)));
    assert_eq!(actions, vec![Action::SetEditText(file_name, "x".repeat(256))]);
    assert_eq!(
        screen.update(Message::SubmitText(TextField::Instructions)),
        vec![Action::ResolveInstruction(TextField::Instructions)]
    );
    assert_eq!(screen.update(Message::SubmitText(TextField::Localization)), vec![]);
}

#[test]
fn simulator_clicks_checks_the_slider_set_all_and_the_colour() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let screen = live_players_screen(PlayerPage::Ai, sim_world);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    // player 2's Defend box (182 + 3 * 50, 156), the All Players row's Gather box, Set All Players (5, 91)
    click_at(&mut ui, iced_core::Point::new(342.0, 166.0));
    click_at(&mut ui, iced_core::Point::new(542.0, 84.0));
    click_at(&mut ui, iced_core::Point::new(55.0, 103.0));
    // the slider: a press on its thumb (600..619), a drag, the release
    ui.point_at(iced_core::Point::new(605.0, 165.0));
    ui.simulate([iced_core::Event::Mouse(iced_core::mouse::Event::ButtonPressed(iced_core::mouse::Button::Left))]);
    ui.simulate([iced_core::Event::Mouse(iced_core::mouse::Event::CursorMoved {
        position: iced_core::Point::new(630.0, 166.0),
    })]);
    ui.simulate([iced_core::Event::Mouse(iced_core::mouse::Event::ButtonReleased(iced_core::mouse::Button::Left))]);
    // the colour swatch (110, 156): a right click is the previous colour
    ui.point_at(iced_core::Point::new(120.0, 166.0));
    ui.simulate([
        iced_core::Event::Mouse(iced_core::mouse::Event::ButtonPressed(iced_core::mouse::Button::Right)),
        iced_core::Event::Mouse(iced_core::mouse::Event::ButtonReleased(iced_core::mouse::Button::Right)),
    ]);
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(
        msgs,
        vec![
            Message::ToggleCheck(Check::ai(2, 3)),
            Message::ToggleCheck(Check::ai(0, 7)),
            Message::SetAllPlayers,
            Message::SliderDrag { slider: SliderField::Citizens { row: 2 }, x: 625, y: 166 },
            Message::CycleColor { row: 2, back: true },
        ]
    );
}

#[test]
fn simulator_transfers_one_or_all_in_both_directions() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut screen = live_players_screen(PlayerPage::Tech, sim_world);
    assert_eq!(screen.snapshot().page, Subscreen::Players(PlayerPage::Tech));
    for (k, arrow) in TechArrow::ALL.into_iter().enumerate() {
        let mut ui: Simulator<'_, Message, Theme, Cpu> =
            Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
        click_at(&mut ui, iced_core::Point::new(520.0, 252.0 + k as f32 * 31.0));
        let messages: Vec<_> = ui.into_messages().collect();
        let actions: Vec<_> = messages
            .into_iter()
            .flat_map(|message| screen.update(message))
            .filter(|a| matches!(a, Action::MoveTechnology(_)))
            .collect();
        assert_eq!(actions, vec![Action::MoveTechnology(arrow)]);
        assert_eq!(screen.held_arrow, None);
    }
}

#[test]
fn simulator_toggles_a_pair_and_an_option_and_types_the_history() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let screen = live_players_screen(PlayerPage::Options, sim_world);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, iced_core::Point::new(335.0, 160.0));
    click_at(&mut ui, iced_core::Point::new(700.0, 249.0));
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert_eq!(msgs, vec![Message::ToggleDiplomacy(pair(2, 3)), Message::ToggleCheck(Check::Rule(Rule::ALL[2]))]);

    let screen = EditorSubscreensScreen::new(
        synthetic_assets(),
        Snapshot::read(&mut FakeSubscreensHost::sample(EditorPage::Instructions), sim_world),
    );
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    // the History box (20, 360, 965 x 120), clicked near its top: the whole box takes the click
    click_at(&mut ui, iced_core::Point::new(400.0, 365.0));
    ui.typewrite("A");
    ui.tap_key(iced_core::keyboard::key::Named::Enter);
    let msgs: Vec<Message> = ui.into_messages().filter(|m| !matches!(m, Message::PointerMoved { .. })).collect();
    assert!(msgs.contains(&Message::EditCell(Cell::Text(TextField::History), "A".into())), "{msgs:?}");
    assert!(msgs.contains(&Message::EditCell(Cell::Text(TextField::History), "A\n".into())), "{msgs:?}");
    assert!(!msgs.contains(&Message::SubmitText(TextField::History)), "{msgs:?}");
}

#[test]
fn golden_snapshots_for_checked_boxes_moved_sliders_and_the_grid() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let screen = live_players_screen(PlayerPage::Ai, sim_world);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    let ai = check_snapshot(&mut ui, "editor_subscreens_players_ai_checked");
    let screen = live_players_screen(PlayerPage::Options, sim_world);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    let grid = check_snapshot(&mut ui, "editor_subscreens_players_options_grid");
    let mut host = FakeSubscreensHost::sample(EditorPage::Instructions);
    host.cells
        .insert(Cell::Text(TextField::Instructions), "Hold the river crossing until the reinforcements arrive.".into());
    host.cells.insert(Cell::Text(TextField::Localization), "marathon.txt".into());
    let screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    let instr = check_snapshot(&mut ui, "editor_subscreens_instructions_texts");
    assert_ne!(ai, grid);
    assert_ne!(grid, instr);
}

// ---- P3-5c: the diplomacy buttons blank until clicked, the help label, the tech lists' scroll bars

#[test]
fn a_diplomacy_button_draws_its_sprite_once_clicked() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut screen = live_players_screen(PlayerPage::Options, sim_world);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    let blank = check_snapshot(&mut ui, "editor_subscreens_players_options_grid");
    drop(ui);
    // the toggle shows the pair's new state; the others stay blank
    screen.update(Message::ToggleDiplomacy(pair(1, 3)));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    let shown = check_snapshot(&mut ui, "editor_subscreens_players_options_pair_shown");
    assert_ne!(blank, shown, "the clicked pair's sprite draws");
    drop(ui);
    // the pointer resting on it: the form's help label under it (the toolkit's rectangle and text)
    let mut snapshot = screen.snapshot().clone();
    snapshot.help_popup =
        HelpPopup::new([310, 168, 604, 183], "Players currently Allies.  Click to make them Enemies.");
    screen.set_snapshot(snapshot);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    let help = check_snapshot(&mut ui, "editor_subscreens_players_options_pair_help");
    assert_ne!(shown, help, "the help label draws");
}

#[test]
fn the_help_label_and_the_tech_lists_scroll_come_from_the_toolkit() {
    let sim_world = &mut ee_sim::World::new();
    let help = HelpPopup::new([310, 168, 560, 183], "Players currently Allies.");
    let mut host = live_players_host(PlayerPage::Tech);
    host.help = help.clone();
    let names: Vec<_> = (0..60).map(|i| format!("Technology {i}")).collect();
    host.tech.lists[0] = tech_list(&names.iter().map(String::as_str).collect::<Vec<_>>(), Some(3));
    host.tech.lists[0].top = 2;
    let mut screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
    let s = screen.snapshot();
    assert_eq!(s.page, Subscreen::Players(PlayerPage::Tech));
    assert_eq!(s.help_popup, help);
    let mut renderer = Cpu::new(Font::DEFAULT, Pixels(16.0));
    let probed = ee_iced::probe::probe(screen.view::<Cpu>(SIZE), SIZE, &mut renderer);
    assert_eq!(probed.iter().filter(|p| p.key == "list_scroll_down").count(), 1, "the short list has no bar");
    let call = scroll::ListScrollCall::Step { by: -1 };
    assert_eq!(
        screen.update(Message::ListScroll(Side::Disabled, call.clone())),
        vec![Action::ListScroll(Side::Disabled, call)]
    );
}

#[test]
fn instructions_scroll_independently_without_truncating_the_edits() {
    let sim_world = &mut ee_sim::World::new();
    use iced_core::{mouse, Event, Point};
    theme::load_test_fonts();
    let mut host = FakeSubscreensHost::sample(EditorPage::Instructions);
    let document = (0..30).map(|i| format!("Line {i}")).collect::<Vec<_>>().join("\n");
    for field in TEXT_BOXES {
        host.cells.insert(Cell::Text(field), document.clone());
    }
    let mut screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
    let mut renderer = Cpu::new(Font::DEFAULT, Pixels(16.0));
    let probed = ee_iced::probe::probe(screen.view::<Cpu>(SIZE), SIZE, &mut renderer);
    for key in ["esub_instr_text", "esub_instr_hints", "esub_instr_history", "esub_instr_localization"] {
        assert!(probed.iter().any(|p| p.key == key), "{key}");
    }
    assert_eq!(probed.iter().filter(|p| p.key == "list_scroll_down").count(), 3);
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, Point::new(995.0, 188.0));
    ui.point_at(Point::new(50.0, 260.0));
    ui.simulate([Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 } })]);
    let messages: Vec<_> = ui.into_messages().collect();
    for msg in messages {
        if matches!(msg, Message::InstructionScroll(..)) {
            assert!(screen.update(msg).is_empty());
        }
    }
    screen.set_snapshot(Snapshot::read(&mut host, sim_world));
    let tops = screen.instruction_windows.each_ref().map(|window| window.as_ref().unwrap().scroll.top);
    assert_eq!(tops, [1, 1, 0]);
    assert!(screen.instruction_windows[0].as_ref().unwrap().text.starts_with("Line 1\n"));
    let history = Cell::Text(TextField::History);
    let text = format!("{document}\nLast line");
    let actions = screen.update(Message::EditCell(history, text.clone()));
    assert_eq!(actions, vec![Action::SetEditText(history, text)]);
    assert!(screen.instruction_windows[2].as_ref().unwrap().text.ends_with("Last line"));
    host.cells.insert(history, "short".to_owned());
    screen.set_snapshot(Snapshot::read(&mut host, sim_world));
    assert!(screen.instruction_windows[2].is_none());
    assert_eq!(screen.instruction_windows[1].as_ref().unwrap().scroll.top, 1);
}

#[test]
fn instructions_publish_only_the_commit_at_the_composition_caret() {
    let sim_world = &mut ee_sim::World::new();
    use iced_core::{
        input_method::Event::{Commit, Preedit},
        Event, Point,
    };
    theme::load_test_fonts();
    let mut host = FakeSubscreensHost::sample(EditorPage::Instructions);
    host.cells.insert(Cell::Text(TextField::Hints), "First\nSecond".into());
    let screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, Point::new(23.0, 244.0));
    ui.simulate([
        Event::InputMethod(Preedit("ka".into(), Some(0..2))),
        Event::Window(iced_core::window::Event::RedrawRequested(iced_core::time::Instant::now())),
        Event::InputMethod(Commit("か".into())),
    ]);
    let edits = ui.into_messages().filter(|m| matches!(m, Message::EditCell(..))).collect::<Vec<_>>();
    assert_eq!(edits, vec![Message::EditCell(Cell::Text(TextField::Hints), "First\nかSecond".into())]);
}

#[test]
fn instructions_place_the_caret_at_a_clicked_line_and_resolve_lookup_on_enter() {
    let sim_world = &mut ee_sim::World::new();
    use iced_core::{keyboard::key::Named, Point};
    theme::load_test_fonts();
    let mut host = FakeSubscreensHost::sample(EditorPage::Instructions);
    host.cells.insert(Cell::Text(TextField::Hints), "First\nSecond\nThird".into());
    let screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, Point::new(23.0, 244.0));
    ui.typewrite("é");
    ui.tap_key(Named::Home);
    ui.tap_key(Named::ArrowDown);
    ui.tap_key(Named::End);
    ui.tap_key(Named::Enter);
    ui.typewrite("Fourth");
    ui.tap_key(Named::ArrowUp);
    ui.tap_key(Named::Home);
    ui.tap_key(Named::Backspace);
    click_at(&mut ui, Point::new(35.0, 365.0));
    ui.typewrite("///20549");
    ui.tap_key(Named::Enter);
    let msgs = ui.into_messages().collect::<Vec<_>>();
    for text in ["First\néSecond\nThird", "First\néSecond\nThird\nFourth", "First\néSecondThird\nFourth"] {
        assert!(msgs.contains(&Message::EditCell(Cell::Text(TextField::Hints), text.into())), "{msgs:?}");
    }
    assert!(msgs.contains(&Message::SubmitText(TextField::History)), "{msgs:?}");
    assert_eq!(msgs.iter().filter(|msg| matches!(msg, Message::SubmitText(_))).count(), 1);
}

#[test]
fn instructions_end_and_home_stay_on_the_same_soft_wrapped_row() {
    let sim_world = &mut ee_sim::World::new();
    use iced_core::{keyboard::key::Named, Point};
    theme::load_test_fonts();
    let mut host = FakeSubscreensHost::sample(EditorPage::Instructions);
    let document = "wide words ".repeat(30);
    host.cells.insert(Cell::Text(TextField::Instructions), document.clone());
    let screen = EditorSubscreensScreen::new(synthetic_assets(), Snapshot::read(&mut host, sim_world));
    let mut ui: Simulator<'_, Message, Theme, Cpu> =
        Simulator::with_size(Settings::default(), SIZE, screen.view::<Cpu>(SIZE));
    click_at(&mut ui, Point::new(33.0, 85.0));
    ui.tap_key(Named::End);
    ui.tap_key(Named::Home);
    ui.typewrite("X");
    let msgs = ui.into_messages().collect::<Vec<_>>();
    assert!(msgs.contains(&Message::EditCell(Cell::Text(TextField::Instructions), format!("X{document}"))), "{msgs:?}");
}
