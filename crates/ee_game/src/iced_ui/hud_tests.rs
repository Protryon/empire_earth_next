//! Unit, interaction (`iced_test::Simulator`), layout (800x600 & 1920x1080), event-parity, and
//! deterministic `iced_tiny_skia` golden tests for the rebuilt form 11 data-driven HUD (`hud.rs`).

use ee_base::string_ids;
use std::collections::{BTreeMap, BTreeSet};

use ee_iced::hud_widgets::{ButtonClick, MinimapButton, MinimapEvent, UnitIconClick};
use ee_iced::probe::Probed;
use ee_iced::Rgba;
use iced_core::{image, keyboard, mouse, Event, Point, Size};
use iced_test::Simulator;

use super::*;
use crate::hud::resource::Resource;
use crate::iced_ui::golden;

/// Fake [`HudHost`] driving form 11's live backgrounds, controls, status bars, and minimap.
struct FakeHudHost {
    form_size: (f32, f32),
    strings: BTreeMap<u32, String>,
    labels: BTreeMap<Control, String>,
    visible_bgs: BTreeSet<Background>,
    visible_ctls: BTreeSet<Control>,
    status_bars: BTreeMap<Control, (i32, i32)>,
    help_ids: BTreeMap<Control, u32>,
    improvement_help: BTreeMap<Control, String>,
    queue_counts: BTreeMap<Control, i32>,
    portrait: PortraitFace,
    minimap: MinimapSnapshot,
}

impl FakeHudHost {
    fn idle() -> Self {
        let mut strings = BTreeMap::new();
        strings.insert(string_ids::IDS_GAME_OPTIONS_F10, "Game Menu (F10)".to_owned());
        strings.insert(string_ids::IDS_ALLIANCES_TRIBUTES, "Diplomacy".to_owned());
        strings.insert(string_ids::IDS_CIVILIZATION_SELECTIONS, "Tech Tree / Civilization".to_owned());
        strings.insert(string_ids::IDS_INGAME_BRIEFING, "Objectives & Briefing".to_owned());
        strings.insert(string_ids::IDS_PREVIOUS_MESSAGES_PAGE_UP, "Previous Messages".to_owned());
        strings.insert(string_ids::IDS_CHAT_ENTER_KEY, "Chat (Enter)".to_owned());
        strings.insert(string_ids::IDS_CANCEL_ACTION, "Cancel (Esc)".to_owned());
        strings.insert(40001, "Idle Citizen (.)".to_owned());
        strings.insert(40002, "Toggle Hidden Units".to_owned());
        strings.insert(40003, "Signal Flare".to_owned());

        let mut labels = BTreeMap::new();
        labels.insert(Control::Resource(Resource::Food), "200".to_owned());
        labels.insert(Control::Resource(Resource::Wood), "175".to_owned());
        labels.insert(Control::Resource(Resource::Stone), "210".to_owned());
        labels.insert(Control::Resource(Resource::Gold), "0".to_owned());
        labels.insert(Control::Resource(Resource::Iron), "0".to_owned());
        labels.insert(Control::Population, "5/250".to_owned());
        labels.insert(Control::Title, "Prehistoric Age".to_owned());

        let db = Form11Db::builtin();
        let visible_bgs: BTreeSet<Background> =
            db.backgrounds.iter().filter(|b| b.default_visible).map(|b| b.id).collect();

        let mut visible_ctls = BTreeSet::new();
        for ctl in [
            Control::Options,
            Control::Diplomacy,
            Control::Chat,
            Control::Resource(Resource::Food),
            Control::Resource(Resource::Wood),
            Control::Resource(Resource::Stone),
            Control::Resource(Resource::Gold),
            Control::Resource(Resource::Iron),
            Control::Population,
            Control::Title,
            Control::MiniMap,
            Control::Idle(IdleUnit::Citizen),
            Control::HiddenUnits,
            Control::Flare,
        ] {
            visible_ctls.insert(ctl);
        }
        for i in 0..Control::SAVED_GROUPS {
            visible_ctls.insert(Control::SavedGroup(i));
        }

        let mut help_ids = BTreeMap::new();
        help_ids.insert(Control::Options, string_ids::IDS_GAME_OPTIONS_F10);
        help_ids.insert(Control::Diplomacy, string_ids::IDS_ALLIANCES_TRIBUTES);
        help_ids.insert(Control::CivBuilder, string_ids::IDS_CIVILIZATION_SELECTIONS);
        help_ids.insert(Control::Briefing, string_ids::IDS_INGAME_BRIEFING);
        help_ids.insert(Control::PreviousMessages, string_ids::IDS_PREVIOUS_MESSAGES_PAGE_UP);
        help_ids.insert(Control::Chat, string_ids::IDS_CHAT_ENTER_KEY);
        help_ids.insert(Control::CancelMode, string_ids::IDS_CANCEL_ACTION);
        help_ids.insert(Control::Idle(IdleUnit::Citizen), 40001);
        help_ids.insert(Control::HiddenUnits, 40002);
        help_ids.insert(Control::Flare, 40003);

        // Synthetic 16x16 minimap with explored patch + blue unit dot + camera trapezoid.
        let mut mm_pixels = vec![0u8; 16 * 16 * 4];
        for y in 0..16 {
            for x in 0..16 {
                let dst = (y * 16 + x) * 4;
                let explored = (9..=13).contains(&x) && (9..=13).contains(&y);
                let unit = x == 11 && y == 11;
                let c = if unit {
                    [40, 80, 240, 255]
                } else if explored {
                    [145, 128, 72, 255]
                } else {
                    [0, 0, 0, 255]
                };
                mm_pixels[dst..dst + 4].copy_from_slice(&c);
            }
        }
        let minimap = MinimapSnapshot {
            source: MinimapSource::CpuPixels { width: 16, height: 16, pixels: mm_pixels },
            camera_lines: [
                [0.55, 0.55, 0.85, 0.55],
                [0.85, 0.55, 0.80, 0.85],
                [0.80, 0.85, 0.60, 0.85],
                [0.60, 0.85, 0.55, 0.55],
            ],
            show_camera_lines: true,
            flare: None,
        };

        FakeHudHost {
            form_size: (1024.0, 768.0),
            strings,
            labels,
            visible_bgs,
            visible_ctls,
            status_bars: BTreeMap::new(),
            help_ids,
            improvement_help: BTreeMap::new(),
            queue_counts: BTreeMap::new(),
            portrait: PortraitFace::default(),
            minimap,
        }
    }

    fn with_unit_selected() -> Self {
        let mut h = Self::idle();
        h.visible_bgs.remove(&Background::NoUnitInfo);
        for bg in [
            Background::UnitInfo,
            Background::UnitInfoTopEdge,
            Background::UnitInfoTopRight,
            Background::UnitInfoBottomRight,
        ] {
            h.visible_bgs.insert(bg);
        }
        for ctl in [
            Control::CIV_NAME,
            Control::UNIT_NAME,
            Control::PORTRAIT,
            Control::HP_BAR,
            Control::Box(BoxControl::Bar(BoxBar::Third)),
            Control::CancelMode,
        ] {
            h.visible_ctls.insert(ctl);
        }
        h.labels.insert(Control::CIV_NAME, "Greek".to_owned());
        h.labels.insert(Control::UNIT_NAME, "Citizen".to_owned());
        h.status_bars.insert(Control::HP_BAR, (65, 100));
        h.status_bars.insert(Control::Box(BoxControl::Bar(BoxBar::Third)), (40, 100));

        for (i, label) in [(0u32, "Build"), (1, "Gather"), (2, "Stop"), (6, "House"), (7, "Barracks")] {
            let ctl = Control::Action(i);
            h.visible_ctls.insert(ctl);
            h.labels.insert(ctl, label.to_owned());
            let help_id = 50000 + i;
            h.help_ids.insert(ctl, help_id);
            h.strings.insert(help_id, format!("Command: {label}"));
        }
        h
    }

    /// The capitol selected: its name, hit points and the buildings' commands (no secondary bar: no resources).
    fn with_building_selected() -> Self {
        let mut h = Self::with_unit_selected();
        h.visible_ctls.remove(&Control::Box(BoxControl::Bar(BoxBar::Third)));
        h.status_bars.remove(&Control::Box(BoxControl::Bar(BoxBar::Third)));
        h.labels.insert(Control::UNIT_NAME, "Capitol".to_owned());
        h.status_bars.insert(Control::HP_BAR, (3000, 3000));
        for i in 0..Control::ACTIONS {
            h.visible_ctls.remove(&(Control::Action(i)));
        }
        for (i, label) in [(0u32, "Citizen"), (1, "Set Gather Point"), (2, "Ungarrison")] {
            let ctl = Control::Action(i);
            h.visible_ctls.insert(ctl);
            h.labels.insert(ctl, label.to_owned());
        }
        h
    }
}

impl HudHost<ee_sim::World> for FakeHudHost {
    fn form_size(&mut self) -> (f32, f32) {
        self.form_size
    }

    fn background_state(&mut self, def: &BgDef) -> Option<(bool, [f32; 4])> {
        let (w, h) = self.form_size;
        let r = [def.rect_frac[0] * w, def.rect_frac[1] * h, def.rect_frac[2] * w, def.rect_frac[3] * h];
        Some((self.visible_bgs.contains(&def.id), r))
    }

    fn string(&mut self, id: u32) -> String {
        self.strings.get(&id).cloned().unwrap_or_default()
    }

    fn label_text(&mut self, control: Control) -> String {
        assert_ne!(control, Control::PORTRAIT, "the portrait has no label");
        self.labels.get(&control).cloned().unwrap_or_default()
    }

    fn player_color(&self, control: Control) -> Option<[f32; 3]> {
        (control == Control::WonderCountdown(0)).then_some([0.2, 0.3, 0.4])
    }

    fn is_visible(&mut self, control: &ControlDef) -> bool {
        self.visible_ctls.contains(&control.control)
    }

    fn control_rect(&mut self, def: &ControlDef) -> Option<[f32; 4]> {
        let (w, h) = self.form_size;
        Some([def.rect_frac[0] * w, def.rect_frac[1] * h, def.rect_frac[2] * w, def.rect_frac[3] * h])
    }

    fn status_bar(&mut self, control: Control) -> Option<(i32, i32)> {
        if !self.visible_ctls.contains(&control) {
            return None;
        }
        self.status_bars.get(&control).copied()
    }

    fn improvement_help(&mut self, ctl: &ControlDef, _sim_world: &mut ee_sim::World) -> Option<String> {
        self.improvement_help.get(&ctl.control).cloned()
    }

    fn control_help_id(&mut self, control: Control) -> u32 {
        self.help_ids.get(&control).copied().unwrap_or(0)
    }

    fn minimap(&mut self, _rect_w: f32, _rect_h: f32) -> MinimapSnapshot {
        self.minimap.clone()
    }

    fn portrait(&mut self, _width: f32) -> PortraitFace {
        self.portrait
    }

    fn command_face(&mut self, control: Control) -> CommandFace {
        CommandFace { queue_count: self.queue_counts.get(&control).copied().unwrap_or(0), ..Default::default() }
    }
}

fn sim_of(screen: &HudScreen, size: Size) -> Simulator<'_, Message, iced_core::Theme, iced_tiny_skia::Renderer> {
    Simulator::with_size(iced_core::Settings::default(), size, screen.view(size))
}

fn collect_probes(screen: &HudScreen, size: Size) -> Vec<Probed> {
    let mut renderer = iced_tiny_skia::Renderer::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    ee_iced::probe::probe(screen.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer)
}

fn click_key(screen: &HudScreen, size: Size, key: &str) -> Vec<Message> {
    let probed = collect_probes(screen, size);
    let target = probed.iter().find(|p| p.key == key).unwrap_or_else(|| panic!("probe key {key:?} not found"));
    let p = target.bounds.center();
    let mut sim = sim_of(screen, size);
    sim.point_at(p);
    sim.simulate(ee_iced::events::click_at(p));
    sim.into_messages().collect()
}

// =====================================================================================================================
// Level 1: Logic, Sprite Cutting, Minimap Seam, Snapshot, Event Parity, World Pass-Through & Multi-Resolution Layout
// =====================================================================================================================

#[test]
fn sprite_cut_handles_normal_and_flipped_uv_rects() {
    // 4x2 image where pixel (x, y) has R = x*60, G = y*120.
    let mut pixels = Vec::new();
    for y in 0..2u8 {
        for x in 0..4u8 {
            pixels.extend_from_slice(&[x * 60, y * 120, 0, 255]);
        }
    }
    let tex = Rgba { width: 4, height: 2, pixels, scale: 1 };

    let normal = cut_sprite(&tex, [0, 0, 4, 2]);
    assert_eq!((normal.width, normal.height), (4, 2));
    assert_eq!(normal.pixels[0], 0);
    assert_eq!(normal.pixels[12], 180);

    // Horizontal flip (`left > right`, as in `dbuiback.csv` `(199,70,-1,140)` -> `0..199` mirrored).
    let flipped_h = cut_sprite(&tex, [3, 0, -1, 2]);
    assert_eq!((flipped_h.width, flipped_h.height), (3, 2));
    assert_eq!(flipped_h.pixels[0], 120);
    assert_eq!(flipped_h.pixels[8], 0);

    // Horizontal + vertical flip (as in control group pressed `(40,40,0,0)`).
    let flipped_hv = cut_sprite(&tex, [4, 2, 0, 0]);
    assert_eq!((flipped_hv.width, flipped_hv.height), (4, 2));
    assert_eq!((flipped_hv.pixels[0], flipped_hv.pixels[1]), (180, 120));
}

/// `picture` as a texture pack file: each pixel `k` x `k` times, `k` pixels to a logical one.
fn pack_file(picture: &Rgba, k: u32) -> Rgba {
    let mut pixels = Vec::new();
    for y in 0..picture.height * k {
        for x in 0..picture.width * k {
            let i = (((y / k) * picture.width + x / k) * 4) as usize;
            pixels.extend_from_slice(&picture.pixels[i..i + 4]);
        }
    }
    Rgba { width: picture.width * k, height: picture.height * k, pixels, scale: k }
}

/// A 256 x 192 atlas whose every pixel is distinct: (x, y, x ^ y).
fn atlas_256() -> Rgba {
    let pixels = (0..192u32).flat_map(|y| (0..256u32).flat_map(move |x| [x as u8, y as u8, (x ^ y) as u8, 255]));
    Rgba { width: 256, height: 192, pixels: pixels.collect(), scale: 1 }
}

#[test]
fn a_texture_pack_cuts_the_original_rectangles() {
    // The playtest: with `texture_resolution: 4` the HUD cut its db rectangles (`dbuiback` `mTexture*`, original
    // pixels) out of the 4x pack file's pixels, so every piece was a part of the file's top-left quarter. A cut is in
    // logical pixels: the pack's piece is the original's piece, 4x (or 2x) as fine.
    let original = atlas_256();
    for k in [2, 4] {
        let pack = pack_file(&original, k);
        assert_eq!((pack.logical_width(), pack.logical_height()), (256, 192));
        // the top bar's mirrored cut (`(199, 70, -1, 140)`), a plain one, a vertical flip
        for uv in [[199, 70, -1, 140], [0, 70, 200, 140], [59, 129, 186, 164], [40, 40, 0, 0]] {
            let want = pack_file(&cut_sprite(&original, uv), k);
            let got = cut_sprite(&pack, uv);
            assert_eq!(got, want, "uv {uv:?} at {k}x");
        }
        // `EEButtonObject` cells (`dbbuttons`): 40 x 40 at (col * 41 + 1, row * 41 + 1)
        for (col, row) in [(0, 0), (3, 2), (5, 3)] {
            assert_eq!(cut_button_cell(&pack, col, row), pack_file(&cut_button_cell(&original, col, row), k));
        }
    }
    // a standalone icon under 256 logical pixels wide stays one (its 1-pixel border cut off), at any scale
    let icon = original.cut(0..64, 0..64);
    assert_eq!(cut_button_cell(&pack_file(&icon, 4), 0, 0), pack_file(&cut_button_cell(&icon, 0, 0), 4));
}

#[test]
fn normalize_texture_stem_strips_dir_and_extension() {
    assert_eq!(normalize_texture_stem(r"textures\ingamebackground_01a"), "ingamebackground_01a");
    assert_eq!(normalize_texture_stem(r"textures\topbuttons.sst"), "topbuttons");
    assert_eq!(normalize_texture_stem(r"textures\but_cancel input.sst"), "but_cancel input");
    assert_eq!(normalize_texture_stem(r"textures/MGBevels.SST"), "mgbevels");
}

#[test]
fn minimap_source_seam_supports_empty_cpu_and_gpu_texture() {
    assert!(MinimapSource::Empty.to_handle().is_none());

    let cpu = MinimapSource::CpuPixels { width: 2, height: 2, pixels: vec![255; 16] };
    assert!(cpu.to_handle().is_some());

    // Malformed CPU pixel length safely returns None rather than panicking.
    let bad_cpu = MinimapSource::CpuPixels { width: 2, height: 2, pixels: vec![0; 4] };
    assert!(bad_cpu.to_handle().is_none());

    let gpu_handle = image::Handle::from_rgba(2, 2, vec![128; 16]);
    let gpu = MinimapSource::GpuTexture(gpu_handle);
    assert!(gpu.to_handle().is_some());
}

#[test]
fn snapshot_read_idle_and_unit_selected_mirror_form11() {
    let sim_world = &mut ee_sim::World::new();
    let mut idle_host = FakeHudHost::idle();
    let idle = Snapshot::read(&mut idle_host, sim_world);
    // Backgrounds are in draw priority order; unit info panel is hidden when idle.
    assert!(idle.backgrounds.iter().any(|b| b.id == Background::TopBar));
    assert!(idle.backgrounds.iter().any(|b| b.id == Background::ResourceBar));
    assert!(idle.backgrounds.iter().any(|b| b.id == Background::NoUnitInfo));
    assert!(!idle.backgrounds.iter().any(|b| b.id == Background::UnitInfo));
    // Resource & epoch readouts present.
    assert_eq!(
        idle.controls.iter().find(|c| c.control == Control::Resource(Resource::Food)).map(|c| c.text.as_str()),
        Some("200")
    );
    assert_eq!(
        idle.controls.iter().find(|c| c.control == Control::Title).map(|c| c.text.as_str()),
        Some("Prehistoric Age")
    );
    assert!(idle.minimap.show_camera_lines);
    assert!(matches!(idle.minimap.source, MinimapSource::CpuPixels { width: 16, height: 16, .. }));

    let mut sel_host = FakeHudHost::with_unit_selected();
    let sel = Snapshot::read(&mut sel_host, sim_world);
    assert!(sel.backgrounds.iter().any(|b| b.id == Background::UnitInfo));
    assert!(!sel.backgrounds.iter().any(|b| b.id == Background::NoUnitInfo));
    assert_eq!(sel.controls.iter().find(|c| c.control == Control::UNIT_NAME).map(|c| c.text.as_str()), Some("Citizen"));
    assert_eq!(sel.controls.iter().find(|c| c.control == Control::HP_BAR).and_then(|c| c.status), Some((65, 100)));
    assert_eq!(sel.controls.iter().find(|c| c.control == Control::Action(0)).map(|c| c.text.as_str()), Some("Build"));
    assert!(sel.controls.iter().any(|c| c.control == Control::CancelMode));
}

#[test]
fn update_dispatches_all_controls_and_matches_toolkit_event_table() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));

    // Verify every button with a dedicated toolkit event matches the toolkit's event constants.
    let expected_events: &[(Control, Action)] = &[
        (Control::Options, Action::MainGameEvent(MainGameEvent::Options)),
        (Control::Diplomacy, Action::MainGameEvent(MainGameEvent::Diplomacy)),
        (Control::CivBuilder, Action::MainGameEvent(MainGameEvent::CivBuilder)),
        (Control::Clock, Action::MainGameEvent(MainGameEvent::ToggleClock)),
        (Control::Briefing, Action::OptionsEvent(OptionsEvent::DisplayIntro)),
        (Control::PreviousMessages, Action::MainGameEvent(MainGameEvent::PreviousMessages)),
        (Control::Chat, Action::MainGameEvent(MainGameEvent::Chat)),
        (Control::HiddenUnits, Action::MainGameEvent(MainGameEvent::ToggleHidden)),
        (Control::Flare, Action::MainGameEvent(MainGameEvent::Flare)),
        (Control::CancelMode, Action::MainGameEvent(MainGameEvent::CancelMode)),
        (Control::Idle(IdleUnit::Citizen), Action::SelectIdle { unit: IdleUnit::Citizen, shift: false }),
        (Control::Action(0), Action::Command { control: Control::Action(0), right_button: false, shift: false }),
        (Control::Action(8), Action::Command { control: Control::Action(8), right_button: false, shift: false }),
        (Control::SavedGroup(0), Action::SavedGroup { group: 0, click: ButtonClick::default() }),
        (Control::SavedGroup(9), Action::SavedGroup { group: 9, click: ButtonClick::default() }),
    ];
    for &(ctl, ref expected) in expected_events {
        assert_eq!(
            screen.update(Message::ControlClicked(ctl, ButtonClick::default())),
            Some(expected.clone()),
            "control {ctl:?}"
        );
    }
}

#[test]
fn hit_rects_pass_through_transparent_center_viewport_at_800x600_and_1920x1080() {
    let sim_world = &mut ee_sim::World::new();
    for viewport in [Size::new(800.0, 600.0), Size::new(1024.0, 768.0), Size::new(1920.0, 1080.0)] {
        let mut host = FakeHudHost::idle();
        // Turn on floating chat lines and win/lose banner: they must STILL pass clicks through to the 3D world!
        host.visible_ctls.insert(Control::Result);
        host.visible_ctls.insert(Control::ChatLine(0));
        host.labels.insert(Control::Result, "Victory!".to_owned());
        host.labels.insert(Control::ChatLine(0), "Player 1: hello".to_owned());

        let screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
        let rects = screen.hit_rects(viewport);

        // Center 3D world & upper-left chat region stay transparent to mouse clicks.
        assert!(!is_point_in_rects(Point::new(viewport.width * 0.5, viewport.height * 0.5), &rects));
        assert!(!is_point_in_rects(Point::new(viewport.width * 0.25, viewport.height * 0.4), &rects));
        assert!(!is_point_in_rects(Point::new(viewport.width * 0.10, viewport.height * 0.05), &rects));
        // HUD panels capture clicks.
        assert!(is_point_in_rects(Point::new(viewport.width * 0.5, viewport.height * 0.014), &rects)); // top bar
        assert!(is_point_in_rects(Point::new(viewport.width * 0.5, viewport.height * 0.92), &rects)); // resource bar
        assert!(is_point_in_rects(Point::new(viewport.width * 0.92, viewport.height * 0.85), &rects)); // minimap
        assert!(is_point_in_rects(Point::new(viewport.width * 0.5, viewport.height * 0.97), &rects)); // bottom strip
                                                                                                      // Unit-info area is free when no unit is selected.
        assert!(!is_point_in_rects(Point::new(viewport.width * 0.08, viewport.height * 0.80), &rects));

        // Selecting a unit adds the unit-info & command-card hit rects, while center world stays free.
        let mut sel_host = FakeHudHost::with_unit_selected();
        let sel_screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut sel_host, sim_world));
        let sel_rects = sel_screen.hit_rects(viewport);
        assert!(is_point_in_rects(Point::new(viewport.width * 0.08, viewport.height * 0.80), &sel_rects));
        assert!(is_point_in_rects(Point::new(viewport.width * 0.24, viewport.height * 0.88), &sel_rects));
        assert!(!is_point_in_rects(Point::new(viewport.width * 0.5, viewport.height * 0.5), &sel_rects));
    }
}

#[test]
fn layout_bounds_fit_viewport_at_800x600_and_1920x1080() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    host.visible_ctls.insert(Control::CivBuilder);
    host.visible_ctls.insert(Control::Briefing);
    host.visible_ctls.insert(Control::PreviousMessages);
    let screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));

    for viewport in [Size::new(800.0, 600.0), Size::new(1920.0, 1080.0)] {
        let probed = collect_probes(&screen, viewport);
        assert!(!probed.is_empty());
        for p in &probed {
            assert!(
                p.bounds.x >= 0.0 && p.bounds.y >= 0.0,
                "{} out of top-left at {viewport:?}: {:?}",
                p.key,
                p.bounds
            );
            assert!(
                p.bounds.x + p.bounds.width <= viewport.width + 1.0
                    && p.bounds.y + p.bounds.height <= viewport.height + 1.0,
                "{} overflows at {viewport:?}: {:?}",
                p.key,
                p.bounds
            );
        }
    }
}

// =====================================================================================================================
// Level 2: iced_test::Simulator Interaction & Probe Verification
// =====================================================================================================================

#[test]
fn simulator_clicks_top_bar_and_quick_buttons() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::idle();
    host.visible_ctls.insert(Control::CivBuilder);
    host.visible_ctls.insert(Control::Briefing);
    host.visible_ctls.insert(Control::PreviousMessages);
    let screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let size = DESIGN;

    for (key, ctl) in [
        ("hud_options", Control::Options),
        ("hud_diplomacy", Control::Diplomacy),
        ("hud_civ_builder", Control::CivBuilder),
        ("hud_briefing", Control::Briefing),
        ("hud_prev_messages", Control::PreviousMessages),
        ("hud_chat", Control::Chat),
        ("hud_idle_citizen", Control::Idle(IdleUnit::Citizen)),
        ("hud_hidden_units", Control::HiddenUnits),
        ("hud_flare", Control::Flare),
    ] {
        let msgs = click_key(&screen, size, key);
        assert!(msgs.contains(&Message::ControlClicked(ctl, ButtonClick::default())), "key {key} emitted {msgs:?}");
    }
}

#[test]
fn simulator_clicks_command_card_cancel_and_control_groups() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    let screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let size = DESIGN;

    for (key, ctl) in [
        ("hud_cmd_1", Control::Action(0)),
        ("hud_cmd_2", Control::Action(1)),
        ("hud_cmd_7", Control::Action(6)),
        ("hud_cancel_mode", Control::CancelMode),
        ("hud_grp_1", Control::SavedGroup(0)),
        ("hud_grp_10", Control::SavedGroup(9)),
    ] {
        let msgs = click_key(&screen, size, key);
        assert!(msgs.contains(&Message::ControlClicked(ctl, ButtonClick::default())), "key {key} emitted {msgs:?}");
    }
}

#[test]
fn simulator_hover_renders_and_clears_the_help_strip() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut host = FakeHudHost::idle();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let p = collect_probes(&screen, DESIGN).into_iter().find(|p| p.key == "hud_diplomacy").unwrap().bounds.center();
    let initial = render_screen_rgba(&screen);
    let mut sim = sim_of(&screen, DESIGN);
    sim.point_at(p);
    sim.simulate([Event::Mouse(mouse::Event::CursorMoved { position: p })]);
    assert!(sim.into_messages().next().is_none(), "hover should not dispatch a command");
    screen.set_pointer(p, true, DESIGN, 10);
    assert!(render_screen_rgba(&screen) == initial);
    screen.set_pointer(p, true, DESIGN, 11);
    assert_eq!(screen.button_help.as_ref().unwrap().text, "Diplomacy");
    let hovered = render_screen_rgba(&screen);
    let bottom = initial.len() - DESIGN.width as usize * 4 * 16;
    assert!(hovered[bottom..] != initial[bottom..]);
    screen.set_pointer(Point::new(400.0, 300.0), true, DESIGN, 12);
    assert!(screen.button_help.is_none());
    assert!(render_screen_rgba(&screen) == initial);
}

/// The portraits of a large selection reach under the help strip: its backdrop must darken them too.
#[test]
fn the_help_strip_covers_the_portraits_of_a_large_selection() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut host = FakeHudHost::with_unit_selected();
    host.visible_ctls.insert(Control::UnitIcons);
    let mut assets = Assets::synthetic();
    let tables = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    let bar = tables.controls.into_iter().find(|c| c.control == Control::UnitIcons).unwrap();
    assets.sprites.insert(bar.normal.clone().expect("the portrait frame"), image::Handle::from_rgba(1, 1, vec![0; 4]));
    assets.db.controls.push(bar);
    let mut snap = Snapshot::read_with_db(&mut host, &assets.db, sim_world);
    let white = image::Handle::from_rgba(1, 1, vec![255; 4]);
    assets.button_cache.lock().unwrap().handles.insert(0, Some(white));
    snap.unit_icon_bar = UnitIconBarSnapshot {
        icon_w: 36.0,
        icon_h: 36.0,
        spacing: 1.0,
        slots: (0..20).map(|_| LiveUnitIcon { button_id: 0, health: 1.0, marked: false, number: None }).collect(),
    };
    let mut screen = HudScreen::new(assets, snap);
    let p = collect_probes(&screen, DESIGN).into_iter().find(|p| p.key == "hud_diplomacy").unwrap().bounds.center();
    let plain = render_screen_rgba(&screen);
    screen.set_pointer(p, true, DESIGN, 10);
    screen.set_pointer(p, true, DESIGN, 11);
    let help = screen.button_help.clone().unwrap();
    let def = &screen.assets.db.controls[screen.ctl_by_control[&Control::Help]];
    let strip = screen.control_rect(def, &help, DESIGN);
    let hovered = render_screen_rgba(&screen);
    // the portraits' lower part, to the right of the short text
    let y = strip.y as usize + 4;
    let mut portraits = 0;
    for x in (strip.x + 100.0) as usize..(strip.x + strip.width) as usize - 1 {
        let at = (y * DESIGN.width as usize + x) * 4;
        if plain[at] > 200 {
            portraits += 1;
            assert!(hovered[at] < 100, "x {x}: {} stayed {}", plain[at], hovered[at]);
        }
    }
    assert!(portraits > 0, "no bright portrait under the strip {strip:?}");
}

// =====================================================================================================================
// Level 3: Deterministic iced_tiny_skia Pixel Goldens
// =====================================================================================================================

#[test]
fn pixels_idle_selected_and_topbar_states() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let assets = Assets::synthetic();
    let size = DESIGN;

    let mut idle_host = FakeHudHost::idle();
    let idle_screen = HudScreen::new(assets.clone(), Snapshot::read(&mut idle_host, sim_world));
    let mut idle_sim = sim_of(&idle_screen, size);
    golden::check(&mut idle_sim, "hud_idle");

    let mut sel_host = FakeHudHost::with_unit_selected();
    let sel_screen = HudScreen::new(assets.clone(), Snapshot::read(&mut sel_host, sim_world));
    let mut sel_sim = sim_of(&sel_screen, size);
    golden::check(&mut sel_sim, "hud_selected");

    // The widget owns the press between frames, without a second snapshot from the host.
    let probes = collect_probes(&sel_screen, size);
    let p = probes.iter().find(|p| p.key == "hud_grp_1").unwrap().bounds.center();
    sel_sim.point_at(p);
    sel_sim.simulate([Event::Mouse(mouse::Event::CursorMoved { position: p })]);
    golden::check(&mut sel_sim, "hud_selected");
    sel_sim.simulate([Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
    let pressed = sel_sim.snapshot(&iced_core::Theme::Dark).unwrap();
    assert!(!pressed.matches_hash(concat!(env!("CARGO_MANIFEST_DIR"), "/snapshots/hud_selected")).unwrap());
    sel_sim.simulate([Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
    golden::check(&mut sel_sim, "hud_selected");

    let mut top_host = FakeHudHost::idle();
    top_host.visible_ctls.insert(Control::CivBuilder);
    top_host.visible_ctls.insert(Control::Briefing);
    top_host.visible_ctls.insert(Control::PreviousMessages);
    top_host.visible_ctls.insert(Control::Clock);
    top_host.visible_ctls.insert(Control::Result);
    top_host.visible_ctls.insert(Control::ChatLine(0));
    top_host.labels.insert(Control::Clock, "05:30".to_owned());
    top_host.labels.insert(Control::Result, "Victory!".to_owned());
    top_host.labels.insert(Control::ChatLine(0), "Ally: Attack now!".to_owned());
    let top_screen = HudScreen::new(assets, Snapshot::read(&mut top_host, sim_world));
    let mut top_sim = sim_of(&top_screen, size);
    golden::check(&mut top_sim, "hud_topbar_chat");
}

#[test]
fn r38_gpu_minimap_seam_overrides_and_falls_back() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::idle();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));

    // Initially using CPU fallback (`classic` / headless).
    assert_eq!(screen.gpu_minimap_revision(), 0);
    assert!(matches!(screen.active_minimap().source, MinimapSource::CpuPixels { .. }));
    assert!(screen.active_minimap().show_camera_lines);

    // Install R3.8 GPU-composited minimap readback (`render.engine == wgpu`).
    let gpu_rgba = vec![0x44u8; 32 * 32 * 4];
    let lines = [[0.1, 0.1, 0.9, 0.1], [0.9, 0.1, 0.8, 0.9], [0.8, 0.9, 0.2, 0.9], [0.2, 0.9, 0.1, 0.1]];
    let gpu_snap = MinimapSnapshot::from_gpu_readback(32, 32, gpu_rgba, lines, true);
    assert!(matches!(gpu_snap.source, MinimapSource::GpuTexture(_)));
    assert!(!gpu_snap.show_camera_lines, "GPU shader already composited camera lines");

    screen.set_gpu_minimap(0xDEAD_BEEF, gpu_snap);
    assert_eq!(screen.gpu_minimap_revision(), 0xDEAD_BEEF);
    assert!(matches!(screen.active_minimap().source, MinimapSource::GpuTexture(_)));

    // Renders cleanly through Simulator with GpuTexture active.
    {
        let mut sim = sim_of(&screen, DESIGN);
        let _ = sim.snapshot(&iced_core::Theme::Dark);
    }

    // Clearing GPU override restores CPU fallback cleanly.
    screen.clear_gpu_minimap();
    assert_eq!(screen.gpu_minimap_revision(), 0);
    assert!(matches!(screen.active_minimap().source, MinimapSource::CpuPixels { .. }));
}

#[test]
fn unit_selected_detail_status_bar_and_icon_bar_render() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    let mut snap = Snapshot::read(&mut host, sim_world);
    // Attach detailed status bar + unit icon bar slots and verify clean layout/rendering.
    if let Some(hp) = snap.controls.iter_mut().find(|c| c.control == Control::HP_BAR) {
        hp.status_detail = Some(StatusBarDetail {
            cur: 65,
            max: 65,
            value_top: "+ 0".to_owned(),
            value_bottom: "65/65".to_owned(),
            icon_index: Some(0),
            color_code: 3,
            enabled: false,
        });
    }
    snap.unit_icon_bar = UnitIconBarSnapshot {
        icon_w: 36.0,
        icon_h: 36.0,
        spacing: 1.0,
        slots: vec![
            LiveUnitIcon { button_id: 0, health: 1.0, marked: false, number: None },
            LiveUnitIcon { button_id: 0, health: 0.5, marked: true, number: None },
        ],
    };
    let screen = HudScreen::new(Assets::synthetic(), snap);
    let mut sim = sim_of(&screen, DESIGN);
    let _ = sim.snapshot(&iced_core::Theme::Dark);
}

#[test]
fn simulator_minimap_left_click_drag_and_right_click_capture_the_view_layout() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::idle();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let size = DESIGN;
    let probed = collect_probes(&screen, size);
    let mm = probed.iter().find(|p| p.key == "hud_minimap").expect("hud_minimap probe");

    // Left-click at (25%, 75%) of minimap -> camera jump action with matching normalized coords.
    let p_left = Point::new(mm.bounds.x + mm.bounds.width * 0.25, mm.bounds.y + mm.bounds.height * 0.75);
    let p_drag = Point::new(mm.bounds.x + mm.bounds.width * 0.75, mm.bounds.y + mm.bounds.height * 0.50);
    let mut sim = sim_of(&screen, size);
    sim.point_at(p_left);
    sim.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: p_left }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::CursorMoved { position: p_drag }),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    let msgs: Vec<_> = sim.into_messages().collect();
    let actions: Vec<_> = msgs.into_iter().filter_map(|m| screen.update(m)).collect();
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::Minimap { event: MinimapEvent { button: MinimapButton::Left, drag: false, u, v, .. }, .. }
                if (*u - 0.25).abs() < 0.05 && (*v - 0.75).abs() < 0.05
        )),
        "expected left-click Action::Minimap, got {actions:?}"
    );
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::Minimap { event: MinimapEvent { button: MinimapButton::Left, drag: true, u, v, .. }, .. }
                if (*u - 0.75).abs() < 0.05 && (*v - 0.50).abs() < 0.05
        )),
        "expected left-drag Action::Minimap, got {actions:?}"
    );

    // Right-click at center of minimap with Shift held -> minimap order action.
    let p_right = mm.bounds.center();
    let mut sim = sim_of(&screen, size);
    sim.point_at(p_right);
    sim.simulate([
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
        Event::Mouse(mouse::Event::CursorMoved { position: p_right }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    let msgs: Vec<_> = sim.into_messages().collect();
    let actions: Vec<_> = msgs.into_iter().filter_map(|m| screen.update(m)).collect();
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::Minimap { event: MinimapEvent { button: MinimapButton::Right, drag: false, shift: true, u, v, .. }, .. }
                if (*u - 0.5).abs() < 0.05 && (*v - 0.5).abs() < 0.05
        )),
        "expected right-click Action::Minimap, got {actions:?}"
    );
}

#[test]
fn simulator_unit_icon_bar_clicks_reach_toolkit_action() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    host.visible_ctls.insert(Control::UnitIcons);
    let mut db = Form11Db::builtin();
    db.controls.push(ControlDef {
        control: Control::UnitIcons,
        role: ControlRole::UnitIconBar,
        rect_frac: [0.01, 0.945, 0.48, 0.995],
        normal: None,
        pressed: None,
        backdrop: None,
        border_width: 0.0,
        font: None,
        text_color: [255, 255, 255, 255],
        align: TextAlign::Left,
        group: 0,
        default_visible: false,
        help_id: 0,
        fit_text: false,
        blocks_world_clicks: true,
    });
    let mut assets = Assets::synthetic();
    assets.db = db.clone();
    let mut snap = Snapshot::read_with_db(&mut host, &db, sim_world);
    snap.unit_icon_bar = UnitIconBarSnapshot {
        icon_w: 36.0,
        icon_h: 36.0,
        spacing: 1.0,
        slots: vec![
            LiveUnitIcon { button_id: 1, health: 1.0, marked: false, number: None },
            LiveUnitIcon { button_id: 2, health: 0.5, marked: false, number: None },
            LiveUnitIcon { button_id: 3, health: 0.25, marked: true, number: None },
        ],
    };
    let mut screen = HudScreen::new(assets, snap);
    let size = DESIGN;
    let probed = collect_probes(&screen, size);
    let bar = probed.iter().find(|p| p.key == "hud_unit_icon_bar").expect("hud_unit_icon_bar probe");

    // Left-click slot 1 (step = 37px -> center at x + 37 + 18 = x + 55).
    let p_slot1 = Point::new(bar.bounds.x + 55.0, bar.bounds.center_y());
    let mut sim = sim_of(&screen, size);
    sim.point_at(p_slot1);
    sim.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: p_slot1 }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
    assert_eq!(
        actions,
        vec![Action::UnitIconClick(UnitIconClick { slot: 1, right_button: false, shift: false, ctrl: false })]
    );

    // Releasing Shift without moving the pointer finalizes the collection exactly once.
    let mut sim = sim_of(&screen, size);
    sim.point_at(p_slot1);
    sim.simulate([
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::empty())),
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::CTRL)),
    ]);
    let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
    assert_eq!(
        actions,
        vec![
            Action::UnitIconClick(UnitIconClick { slot: 1, right_button: false, shift: true, ctrl: false }),
            Action::FinishIconSelection
        ]
    );

    // Right-click slot 2 with Ctrl held.
    let p_slot2 = Point::new(bar.bounds.x + 92.0, bar.bounds.center_y());
    let mut sim = sim_of(&screen, size);
    sim.point_at(p_slot2);
    sim.simulate([
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::CTRL)),
        Event::Mouse(mouse::Event::CursorMoved { position: p_slot2 }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
    assert_eq!(
        actions,
        vec![Action::UnitIconClick(UnitIconClick { slot: 2, right_button: true, shift: false, ctrl: true })]
    );
}

#[test]
fn the_next_train_click_survives_the_first_orders_progress_bar() {
    let mut host = FakeHudHost::with_building_selected();
    let snapshot = Snapshot::read(&mut host, &mut ee_sim::World::new());
    let mut screen = HudScreen::new(Assets::synthetic(), snapshot.clone());
    let probes = collect_probes(&screen, DESIGN);
    let citizen = probes.iter().find(|p| p.key == "hud_cmd_1").unwrap().bounds.center();
    let mut session = ee_iced::overlay::Session::default();
    let mut renderer = iced_tiny_skia::Renderer::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let mut frame = |screen: &mut HudScreen, input: Vec<Event>| {
        session.push_at(input, citizen);
        let layer = ee_iced::Layer { key: ScreenId::Hud, initial_focus: None, element: screen.view(DESIGN) };
        // At draw time the real pointer has moved off the panel.
        let messages =
            session.run(&mut renderer, DESIGN, Point::ORIGIN, vec![layer], &mut iced_core::clipboard::Null, |_, _| ());
        messages.into_iter().filter_map(|m| screen.update(m)).collect::<Vec<_>>()
    };
    let shift = Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT));
    let plain = Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::empty()));
    let down = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let up = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let train = |shift| Action::Command { control: Control::Action(0), right_button: false, shift };

    // Press again before the game publishes the new queue. Release after the portrait changed.
    assert_eq!(frame(&mut screen, vec![shift, down.clone(), up.clone(), plain, down.clone()]), [train(true)]);
    let mut training = snapshot.clone();
    training.portrait_progress.training = Some(0.01);
    let button = training.controls.iter_mut().find(|c| c.control == Control::Action(0)).unwrap();
    (button.queue_count, button.number) = (5, Some(5));
    screen.set_snapshot(training);
    assert_eq!(frame(&mut screen, vec![up.clone()]), [train(false)]);

    // The last item finishing while the next click is held must work in the other direction too.
    assert!(frame(&mut screen, vec![down.clone()]).is_empty());
    screen.set_snapshot(snapshot.clone());
    assert_eq!(frame(&mut screen, vec![up.clone()]), [train(false)]);

    // A different command in this position must never inherit the old button's press.
    assert!(frame(&mut screen, vec![down]).is_empty());
    let mut replaced = snapshot;
    let slot = replaced.controls.iter_mut().find(|c| c.control == Control::Action(0)).unwrap();
    slot.control = Control::Action(4);
    screen.set_snapshot(replaced);
    assert!(frame(&mut screen, vec![up]).is_empty());
}

#[test]
fn releasing_shift_just_before_the_train_button_keeps_that_click_batched() {
    let mut host = FakeHudHost::with_building_selected();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, &mut ee_sim::World::new()));
    let probes = collect_probes(&screen, DESIGN);
    let citizen = probes.iter().find(|p| p.key == "hud_cmd_1").unwrap().bounds.center();
    for button in [mouse::Button::Left, mouse::Button::Right] {
        let mut sim = sim_of(&screen, DESIGN);
        sim.point_at(citizen);
        sim.simulate([
            Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
            Event::Mouse(mouse::Event::ButtonPressed(button)),
            Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::empty())),
            Event::Mouse(mouse::Event::ButtonReleased(button)),
            Event::Mouse(mouse::Event::ButtonPressed(button)),
            Event::Mouse(mouse::Event::ButtonReleased(button)),
        ]);
        let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
        let train = |shift| Action::Command {
            control: Control::Action(0),
            right_button: button == mouse::Button::Right,
            shift,
        };
        assert_eq!(actions, [train(true), train(false)]);
    }
}

#[test]
fn simulator_sprite_button_right_click_and_shift_click_reach_toolkit_action() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let size = DESIGN;
    let probed = collect_probes(&screen, size);
    let cmd1 = probed.iter().find(|p| p.key == "hud_cmd_1").expect("hud_cmd_1 probe");
    let p = cmd1.bounds.center();

    // Right-click on train/command button -> dequeue (`right_button: true`).
    let mut sim = sim_of(&screen, size);
    sim.point_at(p);
    sim.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: p }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
    assert_eq!(actions, vec![Action::Command { control: Control::Action(0), right_button: true, shift: false }]);

    // Shift+left-click on train/command button -> +5 queue (`shift: true`).
    let mut sim = sim_of(&screen, size);
    sim.point_at(p);
    sim.simulate([
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
        Event::Mouse(mouse::Event::CursorMoved { position: p }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
    assert_eq!(actions, vec![Action::Command { control: Control::Action(0), right_button: false, shift: true }]);

    // Shift+right-click -> dequeue 5 (`right_button: true, shift: true`).
    let mut sim = sim_of(&screen, size);
    sim.point_at(p);
    sim.simulate([
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
        Event::Mouse(mouse::Event::CursorMoved { position: p }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
    assert_eq!(actions, vec![Action::Command { control: Control::Action(0), right_button: true, shift: true }]);
}

#[test]
fn form11_db_fails_loudly_on_missing_or_corrupt_csv_tables() {
    // Missing directory fails loudly (no silent fallback to builtin).
    assert!(Form11Db::load_from_root(Path::new("/nonexistent/ee_form11_db")).is_err());

    // Corrupt CSV (unterminated quote) fails loudly via `ee_data::text::parse_csv`.
    let bad_csv = b"#eedata 1\n#table dbuiback\nmFormID,mBackgroundID\n\"unterminated";
    assert!(Form11Db::parse_bytes(bad_csv, bad_csv).is_err());

    // Valid `#eedata` CSV with quoted fields parses cleanly via `ee_data::text::parse_csv`.
    let back_csv = b"#eedata 1\n#table dbuiback\nmFormID,mBackgroundID,mDrawPriority,mBackgroundType,mLeftOffset,mTopOffset,mRightOffset,mBottomOffset,mVisible,mRed,mGreen,mBlue,mOpacity\nscott_main_game_form,101,1,101,0.0,0.0,1.0,0.1,1,10,20,30,0.5\n";
    let ctl_csv = b"#eedata 1\n#table dbuicontrols\nmFormID,mFormIndex,mControlType,mLeftOffset,mTopOffset,mRightOffset,mBottomOffset,mNormalFileName,mPressedFileName,mBackgroundOpacity,mBorderThickness,mFontTableIndex,mTextForegroundRed,mTextForegroundGreen,mTextForegroundBlue,mTextAlignment\nscott_main_game_form,26,1001,0.8,0.7,1.0,0.95,,,0,0,Arial12,255,255,255,0\n";
    let db = Form11Db::parse_bytes(back_csv, ctl_csv).expect("valid eedata csv");
    assert_eq!(db.backgrounds.len(), 1);
    assert_eq!(db.controls.len(), 1);
    assert_eq!(db.controls[0].control, Control::MiniMap);
}

#[test]
fn upgrade_tint_and_border_follow_the_available_stat_without_hover() {
    let mut assets = Assets::synthetic();
    assets.db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    // Leave the art transparent to measure the button face and its one-pixel edge over black.
    assets.status_icons.clear();
    let mut snap = Snapshot::default();
    let mut samples = Vec::new();
    for control in [Control::Box(BoxControl::Icon(0)), Control::HP_BAR] {
        let rect_frac = assets.db.controls.iter().find(|ctl| ctl.control == control).unwrap().rect_frac;
        let rect = frac_to_rect(rect_frac, DESIGN);
        samples.push((rect.x.round() as usize, rect.y.round() as usize + 5));
        let mut ctl = LiveControl { control, rect_frac, ..Default::default() };
        if control == Control::HP_BAR {
            ctl.status_detail =
                Some(StatusBarDetail { enabled: true, value_bottom: "65/65".into(), ..Default::default() });
        } else {
            ctl.attr_icons = (Some(0), Some(1));
        }
        snap.controls.push(ctl);
    }
    for available in [Some(Control::Box(BoxControl::Icon(0))), Some(Control::HP_BAR), None] {
        for ctl in &mut snap.controls {
            ctl.upgrade_available = Some(ctl.control) == available;
        }
        let pixels = render_hud_rgba(assets.clone(), snap.clone());
        for (ctl, &(x, y)) in snap.controls.iter().zip(&samples) {
            let red = |dx: usize| pixels[4 * (y * DESIGN.width as usize + x + dx)];
            if ctl.upgrade_available {
                assert!((36..=40).contains(&red(3)), "tint on {:?}", ctl.control);
                assert!(red(0) > red(3) * 2, "border on {:?}", ctl.control);
                assert_eq!(red(1), red(3));
            } else {
                assert_eq!((red(0), red(3)), (0, 0), "plain stat {:?}", ctl.control);
            }
        }
    }
}

#[test]
fn hovered_improvements_replace_static_help_and_restore_it_after_the_pointer_moves() {
    let sim_world = &mut ee_sim::World::new();
    let db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    let mut host = FakeHudHost::with_unit_selected();
    for control in [Control::HP_BAR, Control::Box(BoxControl::Icon(0))] {
        assert!(crate::iced_ui::hud_model::owns_control(control));
        host.visible_ctls.insert(control);
        host.help_ids.insert(control, string_ids::IDS_CHAT_ENTER_KEY);
        host.improvement_help.insert(control, "+ 25".into());
        let mut help = |host: &mut FakeHudHost| {
            Snapshot::read_with_db(host, &db, sim_world)
                .controls
                .into_iter()
                .find(|ctl| ctl.control == control)
                .unwrap()
                .help
        };
        assert_eq!(help(&mut host), "+ 25");
        host.improvement_help.remove(&control);
        assert_eq!(help(&mut host), "Chat (Enter)");
    }
}

#[test]
fn help_uses_the_database_string_unless_a_writer_overrides_it() {
    let sim_world = &mut ee_sim::World::new();
    let db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    let mut host = FakeHudHost::idle();
    let mut help = |host: &mut FakeHudHost| {
        Snapshot::read_with_db(host, &db, sim_world)
            .controls
            .into_iter()
            .find(|c| c.control == Control::Diplomacy)
            .unwrap()
            .help
    };
    host.help_ids.clear();
    assert_eq!(help(&mut host), "Diplomacy");
    host.help_ids.insert(Control::Diplomacy, string_ids::IDS_CHAT_ENTER_KEY);
    assert_eq!(help(&mut host), "Chat (Enter)");
}

#[test]
fn top_bar_events_match_toolkit_event_for_control() {
    use crate::ui_runtime::factories::control_event_for;
    for (ctl_ev, expected) in [
        (23, MainGameEvent::Diplomacy.number()),
        (24, MainGameEvent::CivBuilder.number()),
        (25, MainGameEvent::Chat.number()),
        (26, MainGameEvent::Options.number()),
        (204, MainGameEvent::Flare.number()),
        (249, MainGameEvent::PreviousMessages.number()),
    ] {
        let ev = control_event_for(ctl_ev, true, false);
        assert_eq!(ev, expected, "control event {ctl_ev}");
    }
}

#[test]
fn command_click_uses_captured_shift_and_hit_test() {
    let sim_world = &mut ee_sim::World::new();
    use crate::hud::status_button::{self, tests::FakeButton, ButtonMessage};

    let button = |live_shift| FakeButton { shift: Some(live_shift), ..Default::default() };

    fn dispatch_to_status_button(click: ButtonClick, host: &mut FakeButton, sim_world: &mut ee_sim::World) {
        let Some(Action::Command { right_button, shift, .. }) = action_for_control_click(Control::Research(0), click)
        else {
            panic!("expected a research command");
        };
        status_button::dispatch_hud_click(host, right_button, shift, sim_world);
    }

    // Shift+left-click queues 5 units even when live key state reports Shift is not held.
    let mut host = button(false);
    dispatch_to_status_button(
        ButtonClick { right_button: false, shift: true, ..Default::default() },
        &mut host,
        sim_world,
    );
    assert_eq!(host.produce_counts, vec![5]);
    assert_eq!(host.messages, [ButtonMessage::Research { five: true }]);

    // Unshifted left-click queues 1 unit even when live key state reports Shift is held.
    let mut host = button(true);
    dispatch_to_status_button(
        ButtonClick { right_button: false, shift: false, ..Default::default() },
        &mut host,
        sim_world,
    );
    assert_eq!(host.produce_counts, vec![1]);
    assert_eq!(host.messages, [ButtonMessage::Research { five: false }]);

    // Shift+right-click cancels 5 queued units even when live key state reports Shift is not held.
    let mut host = button(false);
    dispatch_to_status_button(
        ButtonClick { right_button: true, shift: true, ..Default::default() },
        &mut host,
        sim_world,
    );
    assert_eq!(host.messages, [ButtonMessage::CancelResearch { five: true }]);

    // Direct toolkit calls still use live key state.
    let mut host = button(true);
    status_button::button_up_with_modifiers(&mut host, Default::default(), sim_world);
    assert_eq!(host.produce_counts, vec![5]);
    assert_eq!(host.messages, [ButtonMessage::Research { five: true }]);
}

#[test]
fn covering_dialog_clips_hud_text() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let area = crate::iced_ui::diplomacy::RECT_FORM;
    let rect = theme::scale_frac_rect(area, DESIGN);
    // Two units with other names: the pixels that differ are the names'.
    let changed_under_dialog = |covers: Vec<[f32; 4]>, sim_world: &mut ee_sim::World| {
        let render = |name: &str, sim_world: &mut ee_sim::World| {
            let mut host = FakeHudHost::with_unit_selected();
            host.labels.insert(Control::CIV_NAME, name.to_owned());
            let mut snap = Snapshot::read(&mut host, sim_world);
            assert!(snap.text_clip_rects.is_empty());
            snap.text_clip_rects = covers.clone();
            render_hud_rgba(Assets::synthetic(), snap)
        };
        let (first, second) = (render("Ancient Greece", sim_world), render("Novaya Russia", sim_world));
        let width = DESIGN.width as usize;
        let pixels = first.as_chunks::<4>().0.iter().zip(second.as_chunks::<4>().0).enumerate();
        pixels
            .filter(|&(i, (a, b))| a != b && rect.contains(Point::new((i % width) as f32, (i / width) as f32)))
            .count()
    };
    assert!(changed_under_dialog(Vec::new(), sim_world) > 0);
    assert_eq!(changed_under_dialog(vec![area], sim_world), 0);
}

#[test]
fn controls_take_their_fonts_from_their_dbuicontrols_records() {
    // the fonts come from the UI database read at run time (`UiDb`), not a table in the code: the command buttons
    // are `tahoma_12` at the table's size, the unit name its own record's font
    let ui_db = crate::iced_ui::ui_db::UiDb::repo();
    let mut db = Form11Db::builtin();
    db.resolve_fonts(&ui_db);
    let font = |control| db.controls.iter().find(|c| c.control == control).and_then(|c| c.font);
    assert_eq!(font(Control::Diplomacy), None, "a bitmap button has no font");
    let name = font(Control::UNIT_NAME).expect("the unit name's font");
    assert_eq!(name, ui_db.control_font_at(ScreenId::Hud, Control::UNIT_NAME.number()).unwrap());
    let cmd = ui_db.control_font_at(ScreenId::Hud, Control::Action(0).number()).expect("a command button's font");
    assert_eq!((cmd.px, cmd.bold, cmd.shadow, cmd.scale), (12, false, false, FontScale::Table));
    // the size `SetupFont` gives a control-scaled font: the closest size to the control's height (less its border)
    theme::load_test_fonts();
    let fonts = FontCache::default();
    let rect = Rectangle { x: 0.0, y: 0.0, width: 100.0, height: 21.0 };
    let label = ControlFont::tahoma(22, true, FontScale::Control);
    assert_eq!(fonts.control_px(label, rect, 0.0, 768.0, 1200.0), Some(16));
    assert_eq!(fonts.control_px(cmd, rect, 0.0, 768.0, 1200.0), Some(12));
}

/// Each HUD selection state the parity milestones capture has its own golden: one unit (`hud-one-unit`), several
/// units (`hud-selected`: the group's icon bar), a building (`hud-building`) and a building's training queue
/// (`hud-training-queue`: the count on the trained unit's button).
#[test]
fn pixels_one_unit_several_units_building_and_training_queue() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let assets = Assets::synthetic();

    let one = Snapshot::read(&mut FakeHudHost::with_unit_selected(), sim_world);
    assert!(one.unit_icon_bar.slots.is_empty());
    let one_hash = golden::check(&mut sim_of(&HudScreen::new(assets.clone(), one), DESIGN), "hud_one_unit");

    // the group's icon bar (control 222) from the committed form 11 tables: the built-in layout leaves it out
    let tables = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .expect("the committed form 11 tables");
    let bar_def = tables.controls.into_iter().find(|c| c.control == Control::UnitIcons).expect("control 222");
    let mut group_assets = assets.clone();
    group_assets.db.controls.push(bar_def);
    let mut several_host = FakeHudHost::with_unit_selected();
    several_host.visible_ctls.insert(Control::UnitIcons);
    let mut several = Snapshot::read_with_db(&mut several_host, &group_assets.db, sim_world);
    several.unit_icon_bar = UnitIconBarSnapshot {
        icon_w: 36.0,
        icon_h: 36.0,
        spacing: 1.0,
        slots: (0..5)
            .map(|i| LiveUnitIcon { button_id: 0, health: 1.0 - 0.1 * i as f32, marked: false, number: None })
            .collect(),
    };
    let several_screen = HudScreen::new(group_assets, several);
    let probes = collect_probes(&several_screen, DESIGN);
    assert!(
        probes.iter().any(|p| p.key == "hud_unit_icon_bar"),
        "the group's icon bar: {:?}",
        probes.iter().map(|p| (p.key, p.bounds)).collect::<Vec<_>>()
    );
    let several_hash = golden::check(&mut sim_of(&several_screen, DESIGN), "hud_several_units");

    let mut building_host = FakeHudHost::with_building_selected();
    let building = Snapshot::read(&mut building_host, sim_world);
    assert_eq!(
        building.controls.iter().find(|c| c.control == Control::UNIT_NAME).map(|c| c.text.as_str()),
        Some("Capitol")
    );
    assert!(building.controls.iter().all(|c| c.queue_count == 0));
    let building_hash = golden::check(&mut sim_of(&HudScreen::new(assets.clone(), building), DESIGN), "hud_building");

    building_host.queue_counts.insert(Control::Action(0), 1);
    let queue = Snapshot::read(&mut building_host, sim_world);
    assert_eq!(queue.controls.iter().find(|c| c.control == Control::Action(0)).map(|c| c.queue_count), Some(1));
    let queue_hash = golden::check(&mut sim_of(&HudScreen::new(assets, queue), DESIGN), "hud_training_queue");

    let hashes = [("one", &one_hash), ("several", &several_hash), ("building", &building_hash), ("queue", &queue_hash)];
    for (i, (na, a)) in hashes.iter().enumerate() {
        for (nb, b) in &hashes[i + 1..] {
            assert_ne!(a, b, "the HUD's {na} and {nb} states drew the same pixels");
        }
    }
}

#[test]
fn a_portrait_swaps_the_icon_and_both_bars_together_and_hides_them_on_deselection() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_building_selected();
    let icon = |snapshot: &Snapshot| {
        snapshot.controls.iter().find(|c| c.control == Control::PORTRAIT).and_then(|c| c.button_icon_id)
    };
    host.portrait = PortraitFace {
        icon_id: Some(42),
        progress: PortraitProgress { training: Some(0.75), improvement: Some(0.25) },
    };
    let building = Snapshot::read(&mut host, sim_world);
    assert_eq!(icon(&building), Some(42));
    assert_eq!(building.portrait_progress, host.portrait.progress);

    host.visible_ctls.remove(&Control::PORTRAIT);
    let hidden = Snapshot::read(&mut host, sim_world);
    assert_eq!(icon(&hidden), None);
    assert_eq!(hidden.portrait_progress, PortraitProgress::default());

    host.visible_ctls.insert(Control::PORTRAIT);
    host.portrait = PortraitFace { icon_id: Some(7), ..Default::default() };
    let next = Snapshot::read(&mut host, sim_world);
    assert_eq!(icon(&next), Some(7));
    assert_eq!(next.portrait_progress, PortraitProgress::default());
}

#[test]
fn portrait_accepts_cancel_from_the_first_frame_of_either_bar() {
    let sim_world = &mut ee_sim::World::new();
    let base = Snapshot::read(&mut FakeHudHost::with_building_selected(), sim_world);
    for (training, improvement, active) in [(None, None, false), (Some(0.0), None, true), (None, Some(0.0), true)] {
        let mut snapshot = base.clone();
        snapshot.portrait_progress = PortraitProgress { training, improvement };
        assert_eq!(snapshot.portrait_progress.active(), active);
        let screen = HudScreen::new(Assets::synthetic(), snapshot);
        let probes = collect_probes(&screen, DESIGN);
        for key in ["hud_portrait_top", "hud_portrait_bottom"] {
            assert_eq!(probes.iter().any(|probe| probe.key == key), active);
        }
    }
}

#[test]
fn portrait_halves_dispatch_and_update_help_independently() {
    let sim_world = &mut ee_sim::World::new();
    assert!(crate::iced_ui::hud_model::owns_control(Control::PORTRAIT));
    let mut snapshot = Snapshot::read(&mut FakeHudHost::with_building_selected(), sim_world);
    snapshot.portrait_progress = PortraitProgress { training: Some(0.7), improvement: Some(0.3) };
    snapshot.portrait_help = ["Cancel training".into(), "Cancel improvement".into()];
    let mut screen = HudScreen::new(Assets::synthetic(), snapshot);
    for (key, top, expected) in
        [("hud_portrait_top", true, "Cancel training"), ("hud_portrait_bottom", false, "Cancel improvement")]
    {
        let point = collect_probes(&screen, DESIGN).into_iter().find(|p| p.key == key).unwrap().bounds.center();
        screen.set_pointer(point, true, DESIGN, 1);
        screen.set_pointer(point, true, DESIGN, 2);
        assert_eq!(screen.button_help.as_ref().map(|label| label.text.as_str()), Some(expected));
        let event = Message::PortraitClicked { top };
        assert!(click_key(&screen, DESIGN, key).contains(&event));
        assert_eq!(screen.update(event), Some(Action::CancelPortrait { top }));
    }
}

fn render_hud_rgba(assets: Assets, snap: Snapshot) -> Vec<u8> {
    render_screen_rgba(&HudScreen::new(assets, snap))
}

fn render_screen_rgba(screen: &HudScreen) -> Vec<u8> {
    use iced_core::renderer::Headless;
    let mut renderer = iced_tiny_skia::Renderer::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let mut elem = screen.view::<iced_tiny_skia::Renderer>(DESIGN);
    let mut tree = iced_core::widget::Tree::new(&elem);
    let node = elem.as_widget_mut().layout(&mut tree, &renderer, &iced_core::layout::Limits::new(Size::ZERO, DESIGN));
    let viewport = Rectangle::with_size(DESIGN);
    elem.as_widget().draw(
        &tree,
        &mut renderer,
        &iced_core::Theme::Dark,
        &iced_core::renderer::Style { text_color: Color::WHITE },
        iced_core::Layout::new(&node),
        iced_core::mouse::Cursor::Unavailable,
        &viewport,
    );
    renderer.screenshot(iced_core::Size::new(DESIGN.width as u32, DESIGN.height as u32), 1.0, Color::BLACK)
}

#[test]
fn only_panel_frame_sprites_composite_their_edge_shadows_twice() {
    theme::load_test_fonts();
    let mut assets = Assets::synthetic();
    let mut snapshot = Snapshot::default();
    let frames = [
        Background::UnitInfoTopEdge,
        Background::UnitInfoTopRight,
        Background::UnitInfoBottomRight,
        Background::MinimapBottomLeft,
        Background::MinimapTopLeft,
        Background::MinimapTopEdge,
    ];
    // Draw one half-opaque white sample of each sprite over black. The epoch
    // bookend is also a bitmap but belongs to a single-pass part of the HUD.
    // The opaque resource bar covers the first pass of the bottom frame corners.
    let bar = assets.db.backgrounds.iter().find(|b| b.id == Background::ResourceBar).unwrap();
    let BgFillSpec::Tiled { cut, .. } = &bar.fill else { panic!("expected a tiled resource bar") };
    assets
        .sprites
        .insert(cut.clone(), Rgba { width: 8, height: 8, pixels: [0, 0, 0, 255].repeat(64), scale: 1 }.handle());
    snapshot.backgrounds.push(LiveBackground {
        id: Background::ResourceBar,
        rect_frac: [0.25, 0.55, 0.5, 0.65],
        across: None,
    });
    let white = Rgba { width: 8, height: 8, pixels: [255, 255, 255, 128].repeat(64), scale: 1 }.handle();
    for (i, id) in frames.into_iter().chain([Background::EpochLeftEnd]).enumerate() {
        let bg = assets.db.backgrounds.iter().find(|b| b.id == id).unwrap();
        let BgFillSpec::Bitmap(cut) = &bg.fill else { panic!("expected a frame sprite") };
        assets.sprites.insert(cut.clone(), white.clone());
        let x = i as f32 / 8.0;
        snapshot.backgrounds.push(LiveBackground { id, rect_frac: [x, 0.35, x + 0.1, 0.65], across: None });
    }
    let pixels = render_hud_rgba(assets, snapshot);
    for i in 0..=frames.len() {
        let x = (DESIGN.width * (i as f32 / 8.0 + 0.05)) as usize;
        let offset = 4 * (DESIGN.height as usize / 2 * DESIGN.width as usize + x);
        let expected = if i == frames.len() { 128 } else { 192 };
        assert_eq!(pixels[offset], expected, "sprite {i}");
        if i == 2 || i == 3 {
            let y = (DESIGN.height * 0.6) as usize;
            let over_bar = 4 * (y * DESIGN.width as usize + x);
            assert_eq!(pixels[over_bar], 128, "sprite {i} over resource bar");
        }
    }
}

#[test]
fn scenario_lines_scroll_inside_the_retail_panel_and_clip_under_a_dialog() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut assets = Assets::synthetic();
    let mut db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    db.resolve_fonts(&UiDb::repo());
    db.controls.retain(|c| c.control == Control::DialogMessage);
    db.backgrounds.clear();
    assets.db = db;
    let mut host = FakeHudHost::idle();
    host.visible_ctls.insert(Control::DialogMessage);
    let mut snap = Snapshot::read_with_db(&mut host, &assets.db, sim_world);
    assert_eq!(snap.controls.len(), 1);
    snap.dialog = DialogFrame {
        lines: vec!["First line".into(), "A different second line".into()].into(),
        line_height: 18,
        offset: 0,
    };
    let render = |snap: &Snapshot| render_hud_rgba(assets.clone(), snap.clone());
    let first = render(&snap);
    snap.dialog.offset = 18;
    assert!(first != render(&snap));
    snap.text_clip_rects.push([0.0, 0.0, 1.0, 1.0]);
    let covered = render(&snap);
    snap.dialog.offset = 0;
    assert!(covered == render(&snap));
}

#[test]
fn portrait_training_progress_overlay_renders_only_when_active() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let idle_snap = Snapshot::read(&mut FakeHudHost::with_unit_selected(), sim_world);
    assert_eq!(idle_snap.portrait_progress, PortraitProgress::default());

    let mut active_snap = idle_snap.clone();
    active_snap.portrait_progress = PortraitProgress { training: Some(0.5), improvement: None };

    let idle_rgba = render_hud_rgba(Assets::synthetic(), idle_snap);
    let active_rgba = render_hud_rgba(Assets::synthetic(), active_snap);
    assert_ne!(idle_rgba, active_rgba, "active training progress must paint over the unit portrait");

    // Sample the portrait region (`Control::PORTRAIT` = 42) in the active render: left side greener, right side redder.
    let db = Form11Db::builtin();
    let portrait = db.controls.iter().find(|c| c.control == Control::PORTRAIT).expect("portrait control");
    let x0 = (portrait.rect_frac[0] * DESIGN.width).round() as usize;
    let x1 = (portrait.rect_frac[2] * DESIGN.width).round() as usize;
    let y0 = (portrait.rect_frac[1] * DESIGN.height).round() as usize;
    let y1 = (portrait.rect_frac[3] * DESIGN.height).round() as usize;
    let cy = (y0 + y1) / 2;
    let lx = x0 + (x1 - x0) / 4;
    let rx = x0 + 3 * (x1 - x0) / 4;
    let stride = DESIGN.width as usize * 4;
    let left_off = cy * stride + lx * 4;
    let right_off = cy * stride + rx * 4;
    let (lr, lg) = (active_rgba[left_off], active_rgba[left_off + 1]);
    let (rr, rg) = (active_rgba[right_off], active_rgba[right_off + 1]);
    assert!(lg > lr, "left half of training portrait must be green-tinted (r={lr}, g={lg})");
    assert!(rr > rg, "right half of training portrait must be red-tinted (r={rr}, g={rg})");
}

#[test]
fn right_click_on_a_market_command_preserves_shift_without_toolkit_redispatch() {
    let sim_world = &mut ee_sim::World::new();
    use crate::hud::status_button::{dispatch_hud_click, tests::FakeButton, ButtonMessage, Trade};

    let mut market = FakeButton { command: Some(0x5dc), ..Default::default() };
    dispatch_hud_click(&mut market, true, true, sim_world);
    dispatch_hud_click(&mut market, true, false, sim_world);
    let trade = Trade { resource: crate::hud::resource::Resource::Wood, sell: true };
    let exchange = |shift| ButtonMessage::Exchange { trade, shift };
    assert_eq!(market.messages, [exchange(true), exchange(false)]);
}

#[test]
fn saved_groups_and_idle_citizens_use_dedicated_hud_actions() {
    let click = ButtonClick { shift: true, right_button: true, ..Default::default() };
    for group in 0..Control::SAVED_GROUPS {
        assert_eq!(
            action_for_control_click(Control::SavedGroup(group), click),
            Some(Action::SavedGroup { group, click })
        );
    }
    assert_eq!(
        action_for_control(Control::Idle(IdleUnit::Citizen)),
        Some(Action::SelectIdle { unit: IdleUnit::Citizen, shift: false })
    );
    assert_eq!(IdleUnit::Citizen.event(), crate::ui_runtime::factories::control_event_for(138, true, false));
    assert_eq!(action_for_control_click(Control::Idle(IdleUnit::Citizen), click), None);
}

#[test]
fn every_visible_form_11_button_up_binding_dispatches_its_database_event() {
    let (controls, rows) = parse_eedata_csv(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
        "dbuicontrols.csv",
    )
    .unwrap();
    let mut by_id = HashMap::new();
    for row in &rows {
        let get = |name| csv_col(&controls, row, name);
        if get("mFormID") == "scott_main_game_form" {
            let control = Control::from_number(get("mFormIndex").parse().unwrap());
            if control_role_for_type(control, get("mControlType").parse().unwrap()) == Some(ControlRole::Button) {
                assert!(action_for_control(control).is_some(), "{control:?} is missing a HUD action");
                by_id.insert(get("id"), control);
            }
        }
    }

    let (events, bindings) = parse_eedata_csv(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrolevents.csv")),
        "dbuicontrolevents.csv",
    )
    .unwrap();
    let mut checked = 0;
    for row in &bindings {
        let get = |name| csv_col(&events, row, name);
        let Some(&control) = by_id.get(get("mOwnerID")) else { continue };
        if get("mEventType") != "1008" {
            continue;
        }
        let expected = crate::ui_runtime::factories::control_event_for(get("mEventID").parse().unwrap(), true, false);
        let action = action_for_control_click(control, ButtonClick { shift: true, ..Default::default() });
        let event = match action.expect("bound button") {
            Action::MainGameEvent(e) => e.number(),
            Action::OptionsEvent(e) => e.number(),
            Action::SelectIdle { unit, shift: true } => unit.event(),
            other => panic!("{control:?} did not route its button-up event: {other:?}"),
        };
        assert_eq!(event, expected, "{control:?}");
        checked += 1;
    }
    assert_eq!(checked, 27);
}

#[test]
fn only_enabled_bars_offer_an_upgrade_action() {
    let sim_world = &mut ee_sim::World::new();
    for enabled in [false, true] {
        let mut snapshot = Snapshot::read(&mut FakeHudHost::with_unit_selected(), sim_world);
        let hp = snapshot.controls.iter_mut().find(|ctl| ctl.control == Control::HP_BAR).unwrap();
        hp.status_detail = Some(StatusBarDetail { enabled, ..Default::default() });
        let screen = HudScreen::new(Assets::synthetic(), snapshot);
        assert_eq!(collect_probes(&screen, DESIGN).iter().any(|p| p.key == "hud_hp_bar"), enabled);
        if enabled {
            assert!(click_key(&screen, DESIGN, "hud_hp_bar")
                .contains(&Message::ControlClicked(Control::HP_BAR, ButtonClick::default())));
        }
    }
}

#[test]
fn upgrade_slots_accept_both_buttons_and_unbound_clicks_are_inert() {
    for right_button in [false, true] {
        let click = ButtonClick { right_button, ..Default::default() };
        for control in (0..Control::ICONS).map(|icon| Control::Box(BoxControl::Icon(icon))).chain([
            Control::HP_BAR,
            Control::MIDDLE_BAR,
            Control::Box(BoxControl::Bar(BoxBar::Fourth)),
            Control::Box(BoxControl::Bar(BoxBar::Third)),
        ]) {
            assert_eq!(action_for_control_click(control, click), Some(Action::Upgrade { control, right_button }));
        }
        assert_eq!(action_for_control_click(Control::from_number(68), click), None);
        assert_eq!(action_for_control_click(Control::from_number(u32::MAX), click), None);
    }
}

#[test]
fn unaffordable_production_allows_shift_right_cancel_only_when_queued() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    for count in [0, 3] {
        let mut snapshot = Snapshot::read(&mut host, sim_world);
        let button = snapshot.controls.iter_mut().find(|c| c.control == Control::Action(0)).unwrap();
        button.disabled = true;
        button.queue_count = count;
        button.number = (count > 0).then_some(count);
        let mut screen = HudScreen::new(Assets::synthetic(), snapshot);
        let probes = collect_probes(&screen, DESIGN);
        let p = probes.iter().find(|p| p.key == "hud_cmd_1").unwrap().bounds.center();
        let mut sim = sim_of(&screen, DESIGN);
        sim.point_at(p);
        sim.simulate([
            Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
        ]);
        let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
        if count == 0 {
            assert!(actions.is_empty());
        } else {
            assert_eq!(actions, [Action::Command { control: Control::Action(0), right_button: true, shift: true }]);
        }
    }
}

#[test]
fn fitted_hud_labels_match_the_game_at_1024_by_640() {
    let sim_world = &mut ee_sim::World::new();
    theme::load_test_fonts();
    let mut db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    db.resolve_fonts(&UiDb::repo());
    let help = db.controls.iter().find(|c| c.control == Control::Help).unwrap();
    let fonts = FontCache::default();
    let clock = db.controls.iter().find(|c| c.control == Control::Clock).unwrap();
    assert!(help.fit_text && clock.fit_text);
    assert_eq!(fitted_label(&fonts, clock, "0", (1023.0, 639.0), 1200.0), Some([830.0, 1.0, 843.0, 15.0]));
    let mut host = FakeHudHost::idle();
    host.visible_ctls.extend([0, 1].map(Control::WonderCountdown));
    let snapshot = Snapshot::read_with_db(&mut host, &db, sim_world);
    let color =
        |row| snapshot.controls.iter().find(|c| c.control == Control::WonderCountdown(row)).unwrap().player_color;
    assert_eq!(color(0), Some([0.2, 0.3, 0.4]));
    assert_eq!(color(1), None);
    // The original form's final label bounds for an idle citizen, a command and cancel.
    for (text, right) in [("Idle Citizen (Tab)", 105.0), ("Populate (G)", 79.0), ("Cancel Action", 87.0)] {
        assert_eq!(fitted_label(&fonts, help, text, (1023.0, 639.0), 1200.0), Some([0.0, 624.0, right, 639.0]));
    }
}

#[test]
fn cancel_mode_binds_both_button_releases_in_iced() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::with_unit_selected();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let probes = collect_probes(&screen, DESIGN);
    let pos = probes.iter().find(|p| p.key == "hud_cancel_mode").unwrap().bounds.center();
    for button in [mouse::Button::Left, mouse::Button::Right] {
        let mut sim = sim_of(&screen, DESIGN);
        sim.point_at(pos);
        sim.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: pos }),
            Event::Mouse(mouse::Event::ButtonPressed(button)),
            Event::Mouse(mouse::Event::ButtonReleased(button)),
        ]);
        let actions: Vec<_> = sim.into_messages().filter_map(|m| screen.update(m)).collect();
        assert_eq!(actions, [Action::MainGameEvent(MainGameEvent::CancelMode)]);
    }
}

#[test]
fn small_alerts_use_the_whole_source_area_without_a_transparent_fringe() {
    // Three texels to two: the shared middle texel contributes half to each result.
    let source = [255, 0, 0, 255, 0, 255, 0, 0, 0, 0, 255, 255];
    let image::Handle::Rgba { pixels, .. } = filter_alert([3, 1], &source, [2, 1]) else { unreachable!() };
    assert_eq!(pixels.as_ref(), &[255, 0, 0, 170, 0, 0, 255, 170]);
    let mut source = [[0, 0, 0, 255]; 16];
    source[0] = [240, 128, 64, 255];
    let image::Handle::Rgba { pixels, .. } = filter_alert([4, 4], source.as_flattened(), [1, 1]) else {
        unreachable!()
    };
    assert_eq!(pixels.as_ref(), &[15, 8, 4, 255]);
}

#[test]
fn minimap_alerts_cache_their_snapped_size_and_keep_native_faces_at_full_resolution() {
    let mut assets = Assets::synthetic();
    let rect = Rectangle { x: 1., y: 2., width: 42., height: 48. };
    let control = Control::CivBuilderAlert;
    let cut = SpriteCut { texture: "mgbevels".into(), uv: [0, 158, 32, 190] };
    let pack = image::Handle::from_rgba(128, 128, vec![255; 128 * 128 * 4]);
    assets.sprites.insert(cut.clone(), pack.clone());
    let face = |control, scale| assets.button_sprite(control, &cut, rect, scale).unwrap();
    let small = face(control, 1.);
    assert!(matches!(small, image::Handle::Rgba { width: 42, height: 48, .. }));
    assert_eq!(small.id(), face(control, 1.).id());
    let large = face(control, 2.);
    assert!(matches!(large, image::Handle::Rgba { width: 84, height: 96, .. }));
    assert_ne!(small.id(), large.id());
    assert_eq!(assets.button_cache.lock().unwrap().alerts.len(), 1);
    assert_eq!(pack.id(), face(control, 4.).id());
    assert_eq!(pack.id(), face(Control::CivBuilder, 1.).id());
    let original = image::Handle::from_rgba(32, 32, vec![255; 32 * 32 * 4]);
    assets.sprites.insert(cut.clone(), original.clone());
    assert_eq!(assets.button_sprite(control, &cut, rect, 0.5).unwrap().id(), original.id());
}

#[test]
fn lag_indicators_take_each_players_colour_and_reuse_their_texture() {
    let assets = Assets::synthetic();
    let source = image::Handle::from_rgba(1, 1, vec![255, 192, 128, 177]);
    let make = |player, rgb| assets.network_icon(Control::LagIcon(player), source.clone(), rgb);
    let blue = make(0, [0.0, 0.5, 1.0]);
    let image::Handle::Rgba { pixels, .. } = &blue else { panic!("missing lag sprite") };
    assert_eq!(pixels.as_ref(), &[0u8, 96, 128, 177]);
    assert_eq!(make(0, [0.0, 0.5, 1.0]).id(), blue.id());
    assert_ne!(make(7, [1.0, 0.0, 0.0]).id(), blue.id());
    assert_ne!(make(0, [1.0, 0.0, 0.0]).id(), blue.id());
    assert_eq!(assets.button_cache.lock().unwrap().network.len(), 2);
    let db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    let icon = |i| db.controls.iter().find(|c| c.control == Control::LagIcon(i)).unwrap();
    for player in 0..16 {
        let control = Control::LagIcon(player);
        assert!(crate::iced_ui::hud_model::owns_control(control));
        assert_eq!(Control::from_number(control.number()), control);
        assert!(!icon(player).default_visible);
        if player >= 8 {
            let first = icon(player - 8);
            let next = icon(player);
            assert_eq!(next.normal, first.normal);
            assert_eq!(next.rect_frac[0], first.rect_frac[0]);
            assert!(next.rect_frac[1] >= first.rect_frac[3]);
            assert!(next.rect_frac[3] <= 1.0);
        }
    }
}

#[test]
fn model_buttons_show_fitted_help_only_after_rest_and_drop_it_on_cover_or_removal() {
    let sim_world = &mut ee_sim::World::new();
    for slot in [0, 1, 2, 206, 207, 208, 209, 210, 225, 227, 244, 253].map(Control::from_number) {
        assert!(crate::iced_ui::hud_model::owns_control(slot));
    }
    let mut host = FakeHudHost::idle();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let point = collect_probes(&screen, DESIGN).into_iter().find(|p| p.key == "hud_diplomacy").unwrap().bounds.center();
    let help = |s: &HudScreen| s.controls().find(|ctl| ctl.control == Control::Help).map(|ctl| ctl.text.clone());
    screen.set_pointer(point, true, DESIGN, 1);
    assert_eq!(help(&screen), None);
    screen.set_pointer(point, true, DESIGN, 2);
    assert_eq!(help(&screen).as_deref(), Some("Diplomacy"));
    // Hover changes restart the delay. Snapshot changes refresh text in place.
    host.improvement_help.insert(Control::Diplomacy, "changed price".into());
    screen.set_snapshot(Snapshot::read(&mut host, sim_world));
    screen.set_pointer(point, true, DESIGN, 2);
    assert_eq!(help(&screen).as_deref(), Some("changed price"));
    host.improvement_help.remove(&Control::Diplomacy);
    screen.set_snapshot(Snapshot::read(&mut host, sim_world));
    screen.set_pointer(point, false, DESIGN, 3);
    assert!(screen.button_help.is_none());
    screen.set_pointer(point, true, DESIGN, 4);
    assert_eq!(help(&screen), None);
    screen.set_pointer(point, true, DESIGN, 5);
    assert!(screen.button_help.is_none());
    let point = Point::new(point.x + 1.0, point.y);
    screen.set_pointer(point, true, DESIGN, 6);
    screen.set_pointer(point, true, DESIGN, 7);
    assert_eq!(help(&screen).as_deref(), Some("Diplomacy"));
    screen.snapshot.controls.retain(|ctl| ctl.control != Control::Diplomacy);
    screen.set_pointer(point, true, DESIGN, 8);
    assert!(screen.button_help.is_none());
}

#[test]
fn action_buttons_can_use_both_sprites_of_a_hidden_menu_item() {
    let mut assets = Assets::synthetic();
    assets.db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    let screen = HudScreen::new(assets, Snapshot::default());
    let action = &screen.assets.db.controls[screen.ctl_by_control[&Control::Action(0)]];
    for slot in [228, 229, 232, 233].into_iter().chain(236..=243).map(Control::from_number) {
        assert!(crate::iced_ui::hud_model::owns_control(slot));
        let live = LiveControl { control: Control::Action(0), sprite_source: Some(slot), ..Default::default() };
        let faces = screen.button_sprites(&live, action);
        assert_eq!(faces.control, slot);
        assert!(faces.normal.is_some() && faces.pressed.is_some());
        assert_ne!(faces.normal, action.normal);
        assert_ne!(faces.pressed, action.pressed);
    }
}

#[test]
fn blink_rates_and_face_opacity_follow_the_hud_table() {
    let mut assets = Assets::synthetic();
    assets.db = Form11Db::parse_bytes(
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuiback.csv")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/db/dbuicontrols.csv")),
    )
    .unwrap();
    let mut screen = HudScreen::new(assets, Snapshot::default());
    for (control, rate) in [
        (Control::Options, 250),
        (Control::CivBuilder, 500),
        (Control::Briefing, 500),
        (Control::CivBuilderAlert, 500),
        (Control::BriefingAlert, 500),
    ] {
        assert!(crate::iced_ui::hud_model::owns_control(control));
        assert_eq!(screen.assets.db.blink_rates.get(&control), Some(&rate));
        let mut ctl = LiveControl { control, blink_start: Some(100), ..Default::default() };
        for (offset, expected) in [(0, 0.0), (rate / 2, std::f32::consts::FRAC_1_SQRT_2), (rate, 1.0), (rate * 2, 0.0)]
        {
            screen.now_ms = 100 + offset;
            assert!((screen.button_opacity(&ctl) - expected).abs() < 1e-5);
        }
        ctl.blink_start = None;
        assert_eq!(screen.button_opacity(&ctl), 1.0);
    }
}

/// The overlay draws the last frame again while the number stays: whatever changes the picture must change it.
#[test]
fn the_revision_changes_with_all_the_view_reads() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeHudHost::idle();
    let mut screen = HudScreen::new(Assets::synthetic(), Snapshot::read(&mut host, sim_world));
    let button =
        collect_probes(&screen, DESIGN).into_iter().find(|p| p.key == "hud_diplomacy").unwrap().bounds.center();
    let away = Point::new(400.0, 300.0);
    let mut last = screen.revision().expect("nothing blinks");
    let mut changed = |screen: &HudScreen, by: &str| {
        let now = screen.revision().expect("nothing blinks");
        let changed = now != last;
        last = now;
        assert!(changed, "{by}");
    };

    screen.set_snapshot(screen.snapshot().clone());
    changed(&screen, "a snapshot");
    let minimap = MinimapSnapshot::from_gpu_readback(1, 1, vec![128; 4], [[0.5; 4]; 4], false);
    screen.set_gpu_minimap(7, minimap.clone());
    changed(&screen, "a minimap");
    screen.set_gpu_minimap(8, minimap);
    changed(&screen, "the next minimap");
    screen.clear_gpu_minimap();
    changed(&screen, "no minimap");
    screen.set_pointer(button, true, DESIGN, 10);
    screen.set_pointer(button, true, DESIGN, 11);
    assert!(screen.button_help.is_some());
    changed(&screen, "a button's help");
    let mut other = screen.snapshot().clone();
    for ctl in &mut other.controls {
        ctl.help.push('!');
    }
    screen.set_snapshot(other);
    changed(&screen, "the snapshot with another help");
    screen.set_pointer(button, true, DESIGN, 12);
    changed(&screen, "the help's new text");
    screen.set_pointer(away, true, DESIGN, 13);
    assert!(screen.button_help.is_none());
    changed(&screen, "the help gone");

    let still = screen.revision();
    screen.set_pointer(away, true, DESIGN, 14);
    screen.clear_gpu_minimap();
    assert_eq!(screen.revision(), still, "nothing changed");

    // a blinking button's face changes with the clock alone
    let control = screen.snapshot.controls.iter().find(|c| model_button(c.control)).expect("a button").control;
    screen.assets.db.blink_rates.insert(control, 500);
    assert_eq!(screen.revision(), still);
    screen.snapshot.controls.iter_mut().find(|c| c.control == control).unwrap().blink_start = Some(10);
    assert_eq!(screen.revision(), None);
}

/// With the same revision the overlay draws what the renderer holds of the last frame: the same pixels, over whatever
/// the world drew since; with another one it asks for the layers.
#[test]
fn the_hud_drawn_again_is_the_same_picture_and_a_new_revision_a_new_one() {
    use ee_iced::overlay::{Backdrop, Layer, Target};
    use ee_iced::wgpu;
    use iced_test::futures::futures::executor::block_on;

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let Ok(adapter) = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else { return };
    let Ok((device, queue)) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())) else { return };
    theme::load_test_fonts();
    let phys = (1024, 768);
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: phys.0, height: phys.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let target = Target {
        adapter: &adapter,
        device: &device,
        queue: &queue,
        view: &view,
        format,
        physical: phys,
        logical: phys,
    };
    let mut overlay = ee_iced::Overlay::<Message, u32>::new(iced_core::Font::DEFAULT, 16.0);
    let fill = |texture: &wgpu::Texture, rgba: [u8; 4]| {
        queue.write_texture(
            texture.as_image_copy(),
            &rgba.repeat(128 * 128),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(128 * 4), rows_per_image: Some(128) },
            texture.size(),
        );
    };
    let mut picture = |screen: &HudScreen, green: f32| {
        // (the world's frame under it)
        let mut world = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        world.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.25, g: f64::from(green), b: 0.5, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        queue.submit(Some(world.finish()));
        let mut asked = false;
        let mut clipboard = iced_core::clipboard::Null;
        overlay.frame(&target, Point::ORIGIN, Backdrop::Keep, screen.revision(), &mut clipboard, |size| {
            asked = true;
            vec![Layer { key: 1, element: screen.view(size), initial_focus: None }]
        });
        (asked, crate::iced_ui::mod_tests::read_back(&device, &queue, &texture, phys))
    };

    let sim_world = &mut ee_sim::World::new();
    let selected = Snapshot::read(&mut FakeHudHost::with_unit_selected(), sim_world);
    let mut screen = HudScreen::new(Assets::synthetic(), selected);
    let (asked, _) = picture(&screen, 0.75);
    assert!(asked, "the first frame");
    let (asked, drawn) = picture(&screen, 0.75);
    assert!(asked, "the pointer had come with the first frame");
    for _ in 0..3 {
        let (asked, again) = picture(&screen, 0.75);
        assert!(!asked);
        assert!(again == drawn, "the same picture");
    }
    let (asked, dark) = picture(&screen, 0.0);
    assert!(!asked && dark != drawn, "over the world as it is now");

    // The minimap's texture: its first drawing asks, new texels in it do not and still show; another texture asks.
    let minimap = |rgba: [u8; 4]| {
        let size = wgpu::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        fill(&texture, rgba);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    };
    let (map, map_view) = minimap([255, 0, 0, 255]);
    let mut show = |screen: &mut HudScreen, view: &wgpu::TextureView, revision: u64| {
        screen.set_gpu_minimap(revision, MinimapSnapshot::from_gpu_view(view.clone(), revision, [[0.5; 4]; 4], true));
        picture(screen, 0.75)
    };
    let (asked, red) = show(&mut screen, &map_view, 1);
    assert!(asked && red != drawn, "the minimap came");
    fill(&map, [0, 0, 255, 255]);
    let (asked, blue) = show(&mut screen, &map_view, 2);
    assert!(!asked && blue != red, "the texture's new texels");
    assert_eq!(screen.gpu_minimap_revision(), 2);
    let (_other, other_view) = minimap([255, 0, 0, 255]);
    let (asked, red_again) = show(&mut screen, &other_view, 3);
    assert!(asked && red_again == red, "another texture");

    screen.set_snapshot(Snapshot::default());
    let (asked, other) = picture(&screen, 0.75);
    assert!(asked && other != drawn, "another state");
}

#[test]
fn editor_refresh_updates_and_clears_ping_while_keeping_last_image_and_camera() {
    let mut mm = MinimapSnapshot::from_gpu_readback(1, 1, vec![128; 4], [[0.5; 4]; 4], false);
    let original = mm.clone();
    let ping = ee_iced::hud_widgets::MinimapFlare {
        image: image::Handle::from_rgba(1, 1, vec![255; 4]),
        bounds: [0.4, 0.4, 0.1, 0.1],
    };
    mm.refresh(MinimapSnapshot { flare: Some(ping.clone()), ..Default::default() });
    assert_eq!(mm.flare, Some(ping));
    assert_eq!(mm.source, original.source);
    mm.refresh(MinimapSnapshot::default());
    assert_eq!(mm, original);
}
