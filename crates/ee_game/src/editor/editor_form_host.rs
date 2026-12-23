//! The editor form's host in the game: its tabs, camera, view, units, keys and load thread on their Rust owners.

use crate::commands::game_actions::ActionKind;
use crate::editor::editor_events::QuickFile;
use crate::editor::editor_form::stage::{self, EditorStage};
use crate::editor::editor_form::*;
use crate::editor::editor_form_ffi::editor_owner;
use crate::editor::editor_groups::{EditorPage, TabKey};
use crate::editor::editor_groups_ffi;
use crate::editor::editor_selt::queue::Loader;
use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
use crate::editor::editor_whole::SewKind;
use crate::editor::editor_world::current_manager;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::rts::render_objects;
use crate::sim_world::WorldCell;
use crate::ui_host::game_cpp::{Cpp as _, Ffi};
use crate::ui_runtime::game_event::UiEvent;
use crate::ui_runtime::ui_objects;
use crate::ui_runtime::world_form::{self, FormKey};
use ee_base::fs::spec::TempSpec;
use ee_base::fs::{FileHandle, ResultCode as _};
use ee_base::input::entity::Entity;
use ee_base::input::hotkey::{HotKeyEvent, ScanCode};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{GeRectangle, GeTransformation};
use ee_sim::ids::UnitHandle;
use ee_sim::world::camera_targets::CameraTargets;
use ee_sim::world::game_hooks::SharedWorld;

pub(super) struct Host;

fn live_unit(id: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    UnitHandle::from_raw(ee_sim::units::ffi::UnitLookup::Live.resolve_in(sim_world, id))
}

fn mark_unit(owner: &WorldCell, unit: UnitHandle, change: SelectionChange, sim_world: &mut ee_sim::World) {
    let unit = unit.raw();
    crate::gamecpp::records::with_unit_mut_in(
        unit,
        |u| {
            u.rts.mIsEditorSelected = change == SelectionChange::Select;
        },
        sim_world,
    );
    match change {
        SelectionChange::Select => crate::gamecpp::unit_reference(owner, unit, sim_world),
        SelectionChange::Unmark => {}
        SelectionChange::Release => crate::gamecpp::unit_dereference(owner, unit, sim_world),
    }
}

/// The World's part of [`FormCommand::ClearSelection`], for any thread.
pub(crate) fn release_selection(owner: &WorldCell, sim_world: &mut ee_sim::World) {
    while let Some(id) = sim_world.editor.selected.last().copied() {
        if let Some(unit) = live_unit(id.raw(), sim_world) {
            mark_unit(owner, unit, SelectionChange::Release, sim_world);
        }
        sim_world.editor.selected.pop();
    }
}

/// The editor camera's mode and its offset turn (yaw, pitch: the C++'s 0.7853981852531433f, -0.6108652353286743f).
const EDITOR_CAMERA_MODE: i32 = 2;
const EDITOR_YAW: f32 = core::f32::consts::FRAC_PI_4;
const EDITOR_PITCH: f32 = -0.610_865_24;

/// The current editor's owner, or the user interface's.
fn owner_or_ui() -> Option<&'static WorldCell> {
    editor_owner(None).or_else(|| ui_objects::ui().map(|ui| ui.owner))
}

impl TabHost for Host {
    fn group_call(&mut self, tab: TabKey, call: GroupCall, sim_world: &mut ee_sim::World) {
        editor_groups_ffi::dispatch(tab, call, sim_world);
    }
    fn set_full_view(&mut self, full: bool) {
        if full {
            Stage.base_render_list();
        } else {
            crate::gamecpp::render_object::post_render_objects(true);
        }
    }
    fn set_game_view(&mut self, [left, top, right, bottom]: [f32; 4]) {
        crate::ui_host::cpp_direct::set_game_view(left, top, right, bottom);
    }
}

impl EditorFormHost for Host {
    fn release_action(&mut self, action: usize, sim_world: &mut ee_sim::World) {
        crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
    }
    fn make_tab(&mut self, editor: &EditorForm, page: EditorPage, index: &mut u32, sim_world: &mut ee_sim::World) {
        editor_groups_ffi::create(editor, page, index, sim_world);
    }
    fn delete_tab(&mut self, editor: &EditorForm, page: EditorPage, sim_world: &mut ee_sim::World) {
        editor_groups_ffi::remove(editor, page, sim_world);
    }
    fn player_changed(&mut self, sim_world: &mut ee_sim::World) {
        crate::editor::editor_form_ffi::player_changed(sim_world);
    }

    fn unit_id(&mut self, unit: UnitHandle, sim_world: &ee_sim::World) -> u32 {
        if editor_owner(None).is_none() {
            return u32::MAX;
        }
        sim_world.units().get_by_handle(unit.raw_u64()).map_or(u32::MAX, |u| u.rts.mUnitID)
    }
    fn carries_cargo(&mut self, unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
        if editor_owner(None).is_none() {
            return false;
        }
        let units = sim_world.units();
        let Some(unit) = units.get_by_handle(unit.raw_u64()).filter(|u| u.rts.mTileNode.is_some()) else {
            return false;
        };
        let Some(complex) = unit.unit.mComplexUnit.and_then(|id| units.get(id)) else { return false };
        complex.complex.mCargoRoom as i64 > 0 || !complex.complex.mCargo.is_empty()
    }
    fn show_cargo(&mut self, tab: TabKey, shown: bool, sim_world: &mut ee_sim::World) {
        send_unit_event(Some(tab), UnitEvent::ShowCargo(shown), sim_world);
    }
    fn show_status(&mut self, tab: TabKey, unit: Option<UnitHandle>, sim_world: &mut ee_sim::World) {
        send_unit_event(Some(tab), UnitEvent::ShowUnit(unit), sim_world);
    }

    fn post_to_loader(&mut self, loader: Option<Loader>, post: LoadPost) {
        use crate::editor::editor_selt::LoadJob;
        let job = match post {
            LoadPost::Quit => LoadJob::Quit,
            LoadPost::TestFromEditor => LoadJob::TestFromEditor,
            LoadPost::TestFromGame => LoadJob::TestFromGame,
            LoadPost::Event(event) => LoadJob::PostEvent(event),
            LoadPost::LoadedObject(load) => LoadJob::ShowLoaded(load),
        };
        crate::editor::editor_selt_direct::post(loader, job);
    }
    fn in_editor(&mut self) -> bool {
        ui_objects::in_scenario_editor()
    }
    fn open_camera(&mut self, sim_world: &mut ee_sim::World) {
        if let Some(owner) = editor_owner(None) {
            crate::gamecpp::camera_io::set_mode(EDITOR_CAMERA_MODE, sim_world, owner);
        }
        if let Some(owner) = owner_or_ui() {
            crate::gamecpp::world::sight_all(owner, false, sim_world);
        }
        {
            let _guard = crate::gamecpp::WorldReadGuard::acquire();
            if let Some(owner) = owner_or_ui() {
                ee_sim::units::uu_cases::set_sight_updates_in(owner, false, sim_world);
            }
        }
        if let Some(owner) = editor_owner(None) {
            let mut turn = GeTransformation::IDENTITY;
            turn.set_orientation(RotationOrder::Ypr, EDITOR_YAW, EDITOR_PITCH, 0.0);
            crate::gamecpp::camera_io::set_offset_turn(&turn, false, sim_world, owner);
            crate::gamecpp::camera_io::set_changed(owner);
        }
    }
    fn open_form(&mut self, shell: FormKey, sim_world: &mut ee_sim::World) {
        if let Some(manager) = current_manager(sim_world).and_then(|id| sim_world.scenario_mut().manager_mut(id)) {
            manager.fields.mIsMovingCamera = false;
        }
        crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(sim_world);
        if let Some(form) = world_form::get(shell) {
            form.open();
        }
    }
    fn post_exit(&mut self, sim_world: &mut ee_sim::World) {
        let action = crate::gamecpp::editor_actions_host::sea_new(SewKind::Exit, sim_world);
        crate::commands::runtime::post(action);
        crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
    }

    fn edge_scroll(&mut self, scroll: usize, sim_world: &mut ee_sim::World) {
        let [x, y] = self.mouse();
        crate::gamecpp::game_actions_cpp_host::with_fields(scroll, |fields| {
            crate::commands::game_actions_ffi::scroll_update(fields, x, y, sim_world)
        });
    }
    fn key(&mut self, key: EditorKey) -> KeyState {
        let key = Entity::key(ScanCode(key_code(key))).ok().flatten();
        KeyState {
            just_pressed: key.is_some_and(|key| key.test(HotKeyEvent::JustPressed)),
            held: key.is_some_and(|key| key.value() != 0),
        }
    }
    fn step_grid(&mut self, back: bool) {
        render_objects::step_grid_mode(back);
    }
    fn mouse(&mut self) -> [f32; 2] {
        let at = crate::gamecpp::msg_direct::mouse_position();
        [at.x, at.y]
    }

    fn save_triggers(&mut self, sim_world: &mut ee_sim::World) -> i32 {
        let file = triggers_file();
        let _ = file.create();
        let opened = file.open(ee_base::lle_enums::FileAccess::Write as u32);
        if opened.is_ok() {
            let version = crate::tech_tree::objects::save_version();
            let manager = current_manager(sim_world).expect("live scenario manager");
            ee_sim::scenario::entry::manager_save_for(sim_world, manager, file, version);
        }
        finish(file);
        opened.code()
    }

    fn mark(&mut self, form: &EditorForm, unit: UnitHandle, change: SelectionChange, sim_world: &mut ee_sim::World) {
        mark_unit(form.owner, unit, change, sim_world);
    }

    fn new_scroll(&mut self, _sim_world: &mut ee_sim::World) -> usize {
        crate::gamecpp::game_actions_cpp_host::ga_new(ActionKind::Scroll)
    }
    fn preview_placement(&mut self, owner: &'static WorldCell, session: &SharedWorld, sim_world: &mut ee_sim::World) {
        crate::gamecpp::ghost_preview::preview_at(owner, session, crate::rts::mouse::position(), sim_world);
    }
    fn open_world(
        &mut self,
        camera: &CameraTargets,
        players: TabKey,
        scroll: usize,
        sim_world: &mut ee_sim::World,
    ) -> [f32; 4] {
        stage::open_world(&mut Stage, camera, players, scroll, sim_world)
    }
    fn load_thread(
        &mut self,
        owner: &'static WorldCell,
        preview: std::sync::Arc<ee_sim::app::ghosts::GhostPreview>,
        _sim_world: &mut ee_sim::World,
    ) -> Option<Loader> {
        crate::editor::editor_selt_direct::new(owner, preview)
    }
    fn quick_action(&mut self) -> GameAction {
        crate::editor::editor_more_direct::editor_quick_action(false)
    }
    fn unit(&mut self, id: u32, sim_world: &mut ee_sim::World) -> Option<UnitHandle> {
        editor_owner(None)?;
        live_unit(id, sim_world)
    }

    /// Preserve platform text-mode output for the trigger report.
    fn write_trigger_report(&mut self, text: &[u8]) {
        let mut report = TempSpec::startup();
        report.0.file.assign_bytes(b"ScenarioTriggers.txt");
        if report.0.fopen(c"w") == Ok(()) {
            report.0.write_stream(text);
        }
    }

    fn post_initial_tab(&mut self, tab: &EditorTab) -> bool {
        if !crate::ui_runtime::uit_globals::sh_has_user_interface() {
            return false;
        }
        crate::ui_host::ui14a_direct::sh_post_select_tab(tab.flag as u8, tab.page.index() as i32);
        true
    }
    fn shortcut(
        &mut self,
        form: &EditorForm,
        group: u32,
        key: EditorKey,
        modifiers: [Option<EditorKey>; 2],
        [pressed, held, released]: [Option<UiEvent>; 3],
    ) {
        let [first, second] = modifiers.map(|key| key.map_or(ee_base::lle_enums::KeyCode::NoKey as u32, key_code));
        crate::input::hud_shortcuts::live::Owner::Editor(form).register(
            group,
            key_code(key),
            [first, second, ee_base::input::hotkey::KEY_NONE],
            [pressed, held, released, None],
            false,
        );
    }
    fn quick_file(&mut self, command: QuickFile, sim_world: &mut ee_sim::World) {
        crate::editor::editor_form_ffi::quick_file(command, sim_world);
    }
}

fn key_code(key: EditorKey) -> u32 {
    use ee_base::lle_enums::KeyCode as K;
    let code = match key {
        EditorKey::Semicolon => K::Semicolon,
        EditorKey::Slash => K::Slash,
        EditorKey::T => K::T,
        EditorKey::Shift => K::Shift,
        EditorKey::Alt => K::Alt,
        EditorKey::Digit(1) => K::Digit1,
        EditorKey::Digit(2) => K::Digit2,
        EditorKey::Digit(3) => K::Digit3,
        EditorKey::Digit(4) => K::Digit4,
        EditorKey::Digit(5) => K::Digit5,
        EditorKey::Digit(6) => K::Digit6,
        EditorKey::Digit(7) => K::Digit7,
        EditorKey::Digit(8) => K::Digit8,
        EditorKey::Digit(_) => K::NoKey,
        EditorKey::RBracket => K::RBracket,
        EditorKey::LBracket => K::LBracket,
        EditorKey::Grave => K::Grave,
        EditorKey::Home => K::Home,
        EditorKey::S => K::S,
        EditorKey::L => K::L,
        EditorKey::Tab => K::Tab,
        EditorKey::D => K::D,
        EditorKey::Control => K::Control,
    };
    code as u32
}

/// The game's view as opening and closing the editor change it.
pub(super) struct Stage;

impl EditorStage for Stage {
    fn fade_in(&mut self) {
        render_objects::post_fade_in(0);
    }
    fn refresh_players(&mut self, players: TabKey, sim_world: &mut ee_sim::World) {
        crate::editor::editor_calls::with_players(Some(players), |tab, h| tab.refresh(h, sim_world));
    }
    fn pause_sounds(&mut self) {
        if let Some(owner) = owner_or_ui() {
            owner.music.pause();
        }
        crate::gamecpp::ambient_io::stop_sounds();
        crate::gamecpp::ambient_io::pause();
    }
    fn scroll_at_window_edges(&mut self, scroll: usize) {
        let right = crate::ui_host::obj_direct::gb_window_width() - 1.0;
        let bottom = crate::ui_host::obj_direct::gb_window_height() - 1.0;
        crate::gamecpp::game_actions_cpp_host::with_fields(scroll, |fields| {
            fields.data.edges = GeRectangle { left: 0.0, top: 0.0, right, bottom };
        });
    }
    fn set_editor_view(&mut self, camera: &CameraTargets, on: bool) {
        camera.set_counts_own_frames(on);
    }
    fn view(&mut self) -> [f32; 4] {
        let view = crate::gamecpp::rast::game_viewport().view_rectangle;
        [view.left, view.top, view.right, view.bottom]
    }
    fn set_game_view(&mut self, rectangle: [f32; 4]) {
        Host.set_game_view(rectangle);
    }
    fn restart_view(&mut self, camera: &CameraTargets) {
        camera.set_scene_current(false);
        camera.set_following(false);
        camera.set_lists_current(false);
    }
    fn refresh_minimap(&mut self, sim_world: &mut ee_sim::World) {
        if let Some(owner) = owner_or_ui() {
            crate::hud::mini_map_calls::ffi::ee_screens_mm_update(&owner.minimap, sim_world);
        }
    }
    fn restore_camera(&mut self, sim_world: &mut ee_sim::World) {
        let mode = crate::gamecpp::records::with_settings(|s| s.mZoomStyle);
        if let Some(owner) = editor_owner(None) {
            crate::gamecpp::camera_io::set_mode(mode, sim_world, owner);
            crate::gamecpp::camera_io::set_changed(owner);
        }
    }
    fn base_render_list(&mut self) {
        render_objects::post_clear();
        render_objects::post_push(render_objects::RenderObject::UserInterface);
    }
    fn free_mouse(&mut self) {
        let (right, bottom) = (Ffi.game_window_width() as f32, Ffi.game_window_height() as f32);
        crate::rts::mouse::with(|m| m.set_bounds(GeRectangle { left: 0.0, top: 0.0, right, bottom }, true));
    }
}

/// The trigger-only save's file, `ScenarioTriggers.scn` in the startup directory.
fn triggers_file() -> FileHandle {
    use crate::ui_host::fs_direct;
    let file = fs_direct::spec_new();
    fs_direct::set_volume_startup(file);
    fs_direct::set_directory_startup(file, b"");
    file.with(|f| f.spec_mut().file.assign_bytes(b"ScenarioTriggers.scn"));
    file
}

fn finish(file: FileHandle) {
    let _ = file.close();
    file.free();
}

/// `EESMLoadTriggers`: the trigger-only save loaded back into the scenario manager.
pub(super) fn load_triggers(sim_world: &mut ee_sim::World) {
    let file = triggers_file();
    if file.open(ee_base::lle_enums::FileAccess::Read as u32).is_ok() {
        let version = crate::tech_tree::objects::save_version();
        let manager = current_manager(sim_world).expect("live scenario manager");
        crate::gamecpp::persistent::load_scenario_manager(
            manager,
            file,
            version,
            ee_sim::save_versions::LoadSource::SavedGame,
            sim_world,
        );
    }
    finish(file);
}
