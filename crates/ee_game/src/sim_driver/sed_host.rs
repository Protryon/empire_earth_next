//! Scripted scenario editor operations. Read editor and tab state through the same
//! live models as the UI. The numbered operations below access world objects and actions.

use crate::gamecpp as gc;
use ee_base::fs::FileHandle;
use std::ffi::{CStr, CString};

/// The host operations (`p` the object, `a` and `f` the integer and float arguments, `s` a text).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeSimDriverSed {
    // Preserve fixture operation numbers after retiring form, selection and load thread queries.
    TriggerStoring = 10,
    // The editor owns the placement records directly. Keep the remaining op numbers stable.
    SeaNew = 100,
    PostAction = 103,
    ClickNew,
    TsClickNew,
    ClickSetMessage,
    ClickExecute,
    LassoNew,
    LassoSetSelect,
    LassoSelectInRectangle,
    QuickSaveNew,
    MouseSetPosition,
    // the world
    /// the world's map (0 without one): its terrain for the digest and the ghosts
    WorldMap,
    MapGetTile = Self::WorldMap as u32 + 2,
    TerrainColorType,
    OptionsPlayerColor = Self::TerrainColorType as u32 + 2,
    OptionsPlayerB36,
    PlayerName,
    PlayerCivilizationFile,
    PlayerResourceCap,
    PlayerEnemy,
    NodeUnitPlayer,
    // the scenario manager (retain trace numbers after removing placement operations)
    SmTimedCount = Self::NodeUnitPlayer as u32 + 12,
    SmTimedEffect,
    SmTimedTime,
    SmFindCondition = Self::SmTimedTime as u32 + 2,
    SmFindEffect,
    SmFindObject,
    SmObjectIndex,
    SmGetObject = Self::SmObjectIndex as u32 + 2,
    SmGetArea,
    // (the text export and import, [`transfer_text`], were the two numbers before this one)
    SmClearImportErrors = Self::SmGetArea as u32 + 3,
    SmImportErrorCount,
    SmImportError,
    SmMediaSection,
    SmExportFileName,
    SmAddTimedEffect,
    SmAddPendingCopy,
    SmNewEntry,
    SmSortList,
    SmMoveEntry,
    SmDeleteEntry,
    SmDuplicateEntry,
    TriggerSetIsOn = Self::SmDuplicateEntry as u32 + 11,
    TriggerSetIsLooping,
    TriggerSetConditionDuration,
    TriggerSetName,
    TriggerSetText,
    ConditionName,
    ConditionText,
    ConditionChatText,
    ConditionSetChatText,
    EffectName,
    EffectText,
    EffectMessage,
    EffectNewName,
    EffectFileName,
    EffectDescription,
    EffectSetDescription,
    EffectSetMessage,
    EffectSetNewName,
    EffectObjectCount,
    EffectObjectAt,
    EffectClearObjects,
    EffectPushObject,
    ObjectName,
    ObjectUnitCount,
    ObjectUnitAt,
    AreaName,
    AreaText,
    AreaSelectMode,
    AreaHasRectangle,
    AreaHasAnchor = Self::AreaHasRectangle as u32 + 2,
    AreaAnchorX,
    AreaAnchorY,
    AreaSetRectangle,
    AreaSetAnchor,
    // the files and the save
    StartupPath,
    SaveTextName,
    EditorSaveName,
}

use EeSimDriverSed as O;

/// The condition form reserves this index for the model-owned hour slider.
pub(crate) const CONDITION_HOUR_INDEX: u32 = 173;

// the editor's Rust objects (ee_screens; their declarations with plain pointers)
pub use screens_sys::*;

/// Direct Rust wrappers into the game controllers and `crate::rts::world` (replaces the old `extern "C"` block).
#[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
mod screens_sys {
    use crate::input::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields, Placement};

    macro_rules! fwd {
        ($body:expr) => {{
            #[cfg(not(test))]
            {
                $body
            }
            #[cfg(test)]
            {
                unreachable!("screens_sys is not called in unit tests")
            }
        }};
    }

    pub fn ee_screens_segr_tab(g: usize) -> usize {
        let _ = g;
        fwd!(crate::editor::editor_groups_ffi::initialized(g))
    }
    pub fn ee_screens_segr_parts(g: usize) -> usize {
        let _ = g;
        fwd!(crate::editor::editor_groups_ffi::unit_parts(g))
    }
    pub fn ee_screens_segr_call(g: usize, slot: i32, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        let _ = (g, slot, x, y);
        fwd!(crate::editor::editor_groups_ffi::dispatch(g, slot, x, y, sim_world))
    }
    pub fn ee_screens_sets_call(
        tab: usize,
        what: u32,
        a: u32,
        x: f32,
        y: f32,
        p: usize,
        sim_world: &mut ee_sim::World,
    ) {
        let _ = (tab, what, a, x, y, p);
        fwd!({
            if let Some(tab) = crate::editor::editor_groups_ffi::trigger_tab(tab) {
                tab.call(what, a, x, y, sim_world);
            }
        })
    }
    pub fn ee_screens_sets_sub(tab: usize, k: u32, selection: &mut i32, has: &mut bool) {
        let _ = (tab, k, &selection, &has);
        fwd!({
            if let Some(state) = crate::editor::editor_groups_ffi::trigger_tab(tab).and_then(|tab| tab.sub(k)) {
                (*selection, *has) = state;
            }
        })
    }
    pub fn ee_screens_sets_sub_op(tab: usize, k: u32, what: u32, a: u32, b: u32, sim_world: &mut ee_sim::World) -> u32 {
        let _ = (tab, k, what, a, b);
        fwd!(crate::editor::editor_groups_ffi::trigger_tab(tab).map_or(0, |tab| tab.sub_op(k, what, a, b, sim_world)))
    }
    pub fn ee_screens_sets_sub_call(tab: usize, k: u32, slot: i32, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        let _ = (tab, k, slot, x, y);
        fwd!({
            if let Some(tab) = crate::editor::editor_groups_ffi::trigger_tab(tab) {
                tab.sub_call(k, slot, x, y, sim_world);
            }
        })
    }
    pub fn ee_screens_seun_call(
        tab: usize,
        what: u32,
        a: i32,
        x: f32,
        y: f32,
        p: usize,
        sim_world: &mut ee_sim::World,
    ) {
        let _ = (tab, what, a, x, y, p);
        fwd!({
            use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
            if let Some(event) = UnitEvent::decode(what, a != 0, [x, y], p) {
                send_unit_event(tab, event, sim_world);
            }
        })
    }
    pub fn ee_screens_seun_get(tab: usize, what: u32) -> i32 {
        let _ = (tab, what);
        fwd!(crate::editor::editor_unit_ffi::ee_screens_seun_get(tab, what))
    }
    pub fn ee_screens_seun_angle(tab: usize) -> f32 {
        let _ = tab;
        fwd!(crate::editor::editor_unit_ffi::ee_screens_seun_angle(tab))
    }
    pub fn ee_screens_seun_set_under_mouse(tab: usize, unit: i32) {
        let _ = (tab, unit);
        fwd!(crate::editor::editor_unit_ffi::ee_screens_seun_set_under_mouse(tab, unit))
    }
    pub fn terrain_paint() -> crate::editor::editor_terrain::PaintAction {
        fwd!(crate::editor::editor_terrain_ffi::active_tab()
            .map_or(crate::editor::editor_terrain::PaintAction::None, |t| t.begin_paint()))
    }

    pub fn ee_screens_setn_get(tab: usize, what: u32, k: u32) -> i32 {
        let _ = (tab, what, k);
        fwd!(crate::editor::editor_groups_ffi::terrain_tab(tab)
            .map_or(0, |t| crate::editor::editor_terrain_ffi::ee_screens_setn_get(&t, what, k)))
    }
    #[cfg(not(test))]
    fn sew_ref(action: usize) -> Option<crate::editor::editor_whole::SewActionRef> {
        if action == 0 {
            return None;
        }
        crate::gamecpp::game_actions_cpp_host::with_fields(action, |fields| fields.mAction.clone()).flatten()
    }
    pub fn ee_screens_sew_area_corner(action: usize, x: i32, y: i32, sim_world: &mut ee_sim::World) {
        let _ = (action, x, y);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::editor::editor_whole_ffi::ee_screens_sew_area_corner(&a, x, y, sim_world);
        })
    }
    pub fn ee_screens_sew_place_push(action: usize, player: i32, unit_type: i32, t: &[[f32; 4]; 4], animation: i32) {
        let _ = (action, player, unit_type, t, animation);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::editor::editor_whole_ffi::ee_screens_sew_place_push(&a, player, unit_type, t, animation);
        })
    }
    pub fn ee_screens_sew_rotate(action: usize, yaw: f32, sim_world: &mut ee_sim::World) {
        let _ = (action, yaw);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::editor::editor_whole_ffi::ee_screens_sew_rotate(&a, yaw, sim_world);
        })
    }
    pub(crate) fn ee_screens_sew_pick_up(
        action: usize,
        id: u32,
        session: crate::gamecpp::ghost_preview::PlacementOwner,
        sim_world: &mut ee_sim::World,
    ) {
        let _ = (action, id, &session);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::editor::editor_whole_ffi::ee_screens_sew_pick_up(&a, id, session, sim_world);
        })
    }
    pub(crate) fn ee_screens_sew_put_down(
        action: usize,
        session: crate::gamecpp::ghost_preview::PlacementOwner,
        sim_world: &mut ee_sim::World,
    ) {
        let _ = session;
        let _ = action;
        fwd!(if let Some(a) = sew_ref(action) {
            crate::editor::editor_whole_ffi::ee_screens_sew_put_down(&a, session, sim_world);
        })
    }
    pub fn ee_screens_sew_wall(
        action: usize,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        player: i32,
        technology: i32,
        sim_world: &mut ee_sim::World,
    ) {
        let _ = (action, x0, y0, x1, y1, player, technology);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::editor::editor_whole_ffi::ee_screens_sew_wall(&a, x0, y0, x1, y1, player, technology, sim_world);
        })
    }
    pub(crate) fn ee_screens_sew_gate(
        action: usize,
        x: i32,
        y: i32,
        player: i32,
        technology: i32,
        direction: i32,
        session: crate::gamecpp::ghost_preview::PlacementOwner,
        sim_world: &mut ee_sim::World,
    ) -> u8 {
        let _ = session;
        let _ = (action, x, y, player, technology, direction);
        fwd!(sew_ref(action).map_or(0, |a| {
            crate::editor::editor_whole_ffi::ee_screens_sew_gate(
                &a, x, y, player, technology, direction, session, sim_world,
            )
        }))
    }
    pub(crate) fn ee_screens_sew_place_unit(
        action: usize,
        player: i32,
        session: crate::gamecpp::ghost_preview::PlacementOwner,
        sim_world: &mut ee_sim::World,
    ) -> u8 {
        let _ = session;
        let _ = (action, player);
        fwd!(sew_ref(action)
            .map_or(0, |a| crate::editor::editor_whole_ffi::ee_screens_sew_place_unit(&a, player, session, sim_world)))
    }
    pub fn ee_screens_sew_cancel(action: usize, sim_world: &mut ee_sim::World) {
        let _ = action;
        fwd!(if let Some(a) = sew_ref(action) {
            crate::editor::editor_whole_ffi::ee_screens_sew_cancel(&a, sim_world);
        })
    }
    pub fn ee_screens_cb_civilization_query(what: u32, index: u32, sim_world: &mut ee_sim::World) -> i64 {
        let _ = (what, index);
        fwd!(crate::civilization::civ_whole_ffi::ee_screens_cb_civilization_query(what, index, sim_world))
    }
    pub fn ee_screens_cb_civilization_name(out: &mut [u8]) -> usize {
        let _ = &out;
        fwd!(crate::civilization::civ_whole_ffi::ee_screens_cb_civilization_name(out))
    }
    pub fn ee_screens_cb_last_file(out: &mut [u8]) -> usize {
        let _ = &out;
        fwd!(crate::civilization::civ_whole_ffi::ee_screens_cb_last_file(out))
    }
    pub(crate) fn terrain_tab() -> Option<std::sync::Arc<crate::editor::editor_terrain::TerrainTab>> {
        fwd!(crate::editor::editor_terrain_ffi::active_tab())
    }
    pub(crate) fn pick_terrain(row: u32, colour: bool, sim_world: &mut ee_sim::World) {
        let _ = (row, colour);
        fwd!(crate::editor::editor_terrain_ffi::pick_terrain(row, colour, sim_world))
    }
    pub(crate) fn terrain_mode(mode: crate::editor::editor_terrain::TerrainPaintMode) {
        let _ = mode;
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.terrain.mode = mode))
    }
    pub(crate) fn edit_map(id: u32, value: String) {
        let _ = &(id, &value);
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.map_mut().edit(id, value)))
    }
    pub(crate) fn pick_map(id: u32, row: usize) {
        let _ = (id, row);
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.map_mut().pick(id, row)))
    }
    pub(crate) fn select_map_mode(mode: crate::editor::editor_map::MapMode) {
        let _ = mode;
        fwd!(crate::editor::editor_form_ffi::select_map_mode(super::editor(), mode))
    }
    pub(crate) fn select_elevation_file(name: &str) -> bool {
        let _ = name;
        fwd!(crate::editor::editor_map_ffi::select_elevation_file(name))
    }
    pub(crate) fn create_map(sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_map_ffi::create_from_model(sim_world))
    }
    pub(crate) fn select_elevation_tool(tool: crate::editor::editor_elevation::ElevationTool) {
        let _ = tool;
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.elevation.select(tool)))
    }
    pub(crate) fn set_elevation(tool: crate::editor::editor_elevation::ElevationTool, value: i32) {
        let _ = (tool, value);
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.elevation.set_position(tool, value)))
    }
    pub(crate) fn select_object_mode(mode: crate::editor::editor_object::ObjectMode, sim_world: &mut ee_sim::World) {
        let _ = mode;
        fwd!(crate::editor::scenario_editor_ffi::select_object_mode(super::editor(), mode, sim_world))
    }
    pub(crate) fn select_tech_filter(filter: crate::editor::editor_players::TechFilter, sim_world: &mut ee_sim::World) {
        let _ = filter;
        fwd!(crate::editor::editor_form_ffi::select_tech_filter(super::editor(), filter, sim_world))
    }
    pub(crate) fn copy_first_player_to_all(sim_world: &mut ee_sim::World) {
        fwd!(crate::ui_host::ui15a_direct::copy_first_player_to_all(sim_world))
    }
    pub(crate) fn move_technology(arrow: crate::editor::editor_players::TechArrow, sim_world: &mut ee_sim::World) {
        let _ = arrow;
        fwd!(crate::ui_host::ui15a_direct::move_technology(super::editor(), arrow, sim_world))
    }
    pub(crate) fn pick_civ(row: usize, index: u32) {
        let _ = (row, index);
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.player_civs[row].select(index)))
    }
    pub(crate) fn pick_engine(row: usize, index: u32) {
        let _ = (row, index);
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.player_engines[row].select(index)))
    }
    pub(crate) fn pick_epoch(field: crate::editor::editor_players::epochs::EpochField, index: u32) {
        let _ = (field, index);
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| field
            .select(&mut m.player_epochs, index)))
    }

    pub(crate) fn choose_player(line: usize, sim_world: &mut ee_sim::World) {
        let _ = line;
        fwd!(crate::editor::editor_form_ffi::choose_player(line, sim_world))
    }

    pub(crate) fn toggle_diplomacy(control: u32) {
        let _ = control;
        fwd!(crate::editor::editor_form_ffi::toggle_diplomacy(super::editor(), control))
    }

    pub(crate) fn choose_player_count(line: usize, sim_world: &mut ee_sim::World) {
        let _ = line;
        fwd!(crate::ui_host::ui15a_direct::choose_player_count(line, sim_world))
    }
    pub(crate) fn select_player_page(page: crate::editor::editor_players::PlayerPage, sim_world: &mut ee_sim::World) {
        let _ = page;
        fwd!(crate::ui_host::ui15a_direct::select_player_page(page, sim_world))
    }
    pub(crate) fn select_unit_filter(filter: crate::editor::editor_unit::UnitFilter, sim_world: &mut ee_sim::World) {
        let _ = filter;
        fwd!(crate::editor::editor_form_ffi::select_unit_filter(super::editor(), filter, sim_world))
    }
    // The script can check a palette radio and fire its refresh event in separate steps.
    pub(crate) fn check_palette(palette: crate::editor::editor_unit::UnitPalette) {
        let _ = palette;
        fwd!(crate::editor::editor_form_ffi::update_model(super::editor(), |m| m.unit_palette = palette))
    }
    pub(crate) fn fire_palette(sim_world: &mut ee_sim::World) {
        fwd!(crate::editor::editor_form_ffi::select_unit_palette(
            super::editor(),
            editor_snapshot().unit_palette,
            sim_world
        ))
    }

    pub(crate) fn select_brush(size: u32) {
        let _ = size;
        fwd!(crate::editor::editor_form_ffi::update_brush(|brush| brush.size = size))
    }
    pub(crate) fn brush_highlight(at: [f32; 2], centered: bool) {
        let _ = (at, centered);
        fwd!(crate::editor::editor_form_ffi::update_brush(|brush| brush.highlight(at[0], at[1], centered)))
    }
    pub(crate) fn editor_snapshot() -> crate::editor::editor_form::EditorModel {
        fwd!(crate::editor::editor_form_ffi::editor_snapshot())
    }

    pub fn tab_group(group: u32) -> usize {
        let _ = group;
        fwd!(crate::editor::editor_form_ffi::editor_handle(crate::editor::editor_form::EE_SCREENS_SEFM_GROUP + group))
    }

    pub fn view_rect() -> [f32; 4] {
        fwd!(super::rect(crate::ui_host::obj_direct::view_rect()))
    }

    pub fn selected_units(sim_world: &ee_sim::World) -> impl Iterator<Item = usize> + '_ {
        #[cfg(not(test))]
        {
            use crate::ui_host::ui15a_direct::{sh_editor_selected, sh_editor_selected_count};
            (0..sh_editor_selected_count()).map(move |i| sh_editor_selected(i, sim_world))
        }
        #[cfg(test)]
        std::iter::empty()
    }

    pub fn scroll_edges() -> [f32; 4] {
        fwd!(crate::ui_host::ui15a_direct::editor_scroll_edges())
    }

    pub fn sync_load_thread() {
        fwd!(crate::editor::editor_selt_direct::drain_editor_queue())
    }

    pub(crate) fn form_call(command: crate::editor::editor_form::FormCommand, sim_world: &mut ee_sim::World) {
        #[cfg(test)]
        let _ = (command, sim_world);
        fwd!(crate::editor::editor_form_ffi::run_form_command(command, sim_world))
    }
    pub(crate) fn save_triggers(sim_world: &mut ee_sim::World) -> i32 {
        #[cfg(test)]
        let _ = sim_world;
        fwd!(crate::editor::editor_form_ffi::deliver(
            crate::editor::editor_events::EditorEvent::SaveTriggers,
            sim_world
        ))
    }
    pub fn ee_screens_wall_build(
        owner: &'static crate::sim_world::WorldCell,
        wall: &Placement<EeScreensBuildWallFields>,
        sim_world: &mut ee_sim::World,
    ) {
        let _ = wall;
        fwd!(crate::input::placement_ffi::ee_screens_wall_build(owner, wall, sim_world))
    }
    pub fn ee_screens_wall_cancel(wall: &Placement<EeScreensBuildWallFields>, sim_world: &mut ee_sim::World) {
        let _ = wall;
        fwd!(crate::input::placement_ffi::ee_screens_wall_cancel(wall, sim_world))
    }
    pub fn ee_screens_gate_build(
        owner: &'static crate::sim_world::WorldCell,
        gate: &Placement<EeScreensBuildGateFields>,
        x: f32,
        y: f32,
        direction: i32,
        sim_world: &mut ee_sim::World,
    ) {
        let _ = (gate, x, y, direction);
        fwd!(crate::input::placement_ffi::ee_screens_gate_build(owner, gate, x, y, direction, sim_world))
    }
    pub fn ee_screens_gate_cancel(gate: &Placement<EeScreensBuildGateFields>, sim_world: &mut ee_sim::World) {
        let _ = gate;
        fwd!(crate::input::placement_ffi::ee_screens_gate_cancel(gate, sim_world))
    }
}

fn c_text(text: &[u8]) -> CString {
    CString::new(text.iter().copied().filter(|&b| b != 0).collect::<Vec<u8>>()).expect("no NUL")
}

fn call(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64],
    f: &[f32],
    s: Option<&[u8]>,
    sim_world: &mut ee_sim::World,
) -> i64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 4];
    fi[..f.len()].copy_from_slice(f);
    if let Some(r) = direct(owner, op, p, &ai, &fi, s, sim_world) {
        return r;
    }
    let text = s.map(c_text);
    scenario(owner, op, p, &ai, &fi, text.as_deref(), sim_world).unwrap_or(0)
}

/// A single editor command can change the list, its generated entries and
/// every trigger referring to them. Keep the store borrowed through remapping.
#[track_caller]
fn edit_lists<R>(
    _owner: &'static crate::sim_world::WorldCell,
    manager: ee_sim::ids::ScenarioManagerId,
    edit: impl FnOnce(&mut ee_sim::scenario::lists::LiveLists<'_>) -> R,
    sim_world: &mut ee_sim::World,
) -> R {
    {
        let world = &mut *sim_world;
        edit(&mut ee_sim::scenario::lists::LiveLists::in_world(world, manager))
    }
}

/// The operations whose C++ was a forwarder to Rust or a read of a member in a Rust record: answered here with the
/// same call the C++ made (`None`: the C++ host's, EETestFixture.cpp). The pattern of sim_ops.rs' `direct`.
fn direct(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64; 6],
    f: &[f32; 4],
    s: Option<&[u8]>,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    let _ = f;
    use ee_sim::scenario::lists;
    let manager = || ee_sim::ids::ScenarioManagerId::from_raw(p as u64).expect("live manager id");
    let r = match op {
        // the world, the brush (the Rust bodies the C++ forwarded to)
        O::WorldMap => gc::map::map_in(sim_world) as i64,
        O::NodeUnitPlayer => gc::records::unit_player(p, sim_world) as i64,
        // the scenario manager's lists and texts (ee_sim scenario entry.rs)
        O::SmObjectIndex => {
            let objects = ee_sim::scenario::lists::ScenarioElementKind::Objects;
            let object = ee_sim::ids::ScenarioElementId::from_raw(a[0] as u64);
            edit_lists(owner, manager(), |l| lists::index_of(l, objects, object), sim_world) as i64
        }
        O::SmAddPendingCopy => {
            let effect = ee_sim::ids::ScenarioElementId::from_raw(a[0] as u64);
            ({
                let world = &mut *sim_world;
                world.scenario_mut().add_pending_copy(manager(), effect)
            });
            0
        }
        O::SmSortList => {
            edit_lists(
                owner,
                manager(),
                |l| lists::sort(l, lists::ScenarioElementKind::from_slot(a[0] as u32)),
                sim_world,
            );
            0
        }
        O::SmMoveEntry => {
            edit_lists(
                owner,
                manager(),
                |l| lists::move_entry(l, lists::ScenarioElementKind::from_slot(a[0] as u32), a[1] as u32, a[2] != 0),
                sim_world,
            );
            0
        }
        _ => return crate::test_fixture::sed_direct(owner, op, p, a, f, s, sim_world),
    };
    Some(r)
}

/// The scenario manager's and its elements' members (were EETestFixture.cpp cases; the manager's lists, data and
/// timed queue and the elements are Rust's): read and written on the records (`None`: not one of them).
fn scenario(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64; 6],
    f: &[f32; 4],
    s: Option<&CStr>,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    use crate::editor::editor_records::{Edit, Fields, RecordText};
    use ee_sim::ids::ScenarioElementId;
    use ee_sim::scenario::lists::{self, ScenarioElementKind};
    let index = a[0] as usize;
    let elem_id = || ScenarioElementId::from_raw(p as u64).expect("live scenario element id");
    let bytes = || s.map_or(&[][..], CStr::to_bytes);
    let commit = |edit: Edit<'_>, sim_world: &mut ee_sim::World| {
        edit.commit(owner, elem_id(), sim_world);
        0
    };
    let mgr_id = || ee_sim::ids::ScenarioManagerId::from_raw(p as u64).expect("live manager id");
    let at = |list, sim_world: &mut ee_sim::World| {
        let world = &*sim_world;
        world
            .scenario()
            .manager(mgr_id())
            .and_then(|mgr| mgr.lists.list(list).get(a[0] as u32 as usize))
            .map_or(0, |id| id.to_raw() as i64)
    };
    let find = |list, sim_world: &mut ee_sim::World| {
        edit_lists(owner, mgr_id(), |l| lists::find(l, list, a[0] as i32), sim_world).map_or(0, |id| id.to_raw() as i64)
    };
    Some(match op {
        O::SmTimedCount | O::SmTimedEffect | O::SmTimedTime | O::SmImportErrorCount => (|world: &ee_sim::World| {
            let Some(mgr) = world.scenario().manager(mgr_id()) else { return 0 };
            match op {
                O::SmTimedCount => mgr.timed.entries.len() as u32 as i64,
                O::SmTimedEffect => mgr.timed.entries[a[0] as u32 as usize].mEffectIndex as i64,
                O::SmTimedTime => mgr.timed.entries[a[0] as u32 as usize].mTime as i64,
                _ => mgr.data.mImportErrors.items.len() as i64,
            }
        })(sim_world),
        O::SmAddTimedEffect | O::SmClearImportErrors => {
            (|world: &mut ee_sim::World| {
                let Some(mgr) = world.scenario_mut().manager_mut(mgr_id()) else { return };
                if op == O::SmAddTimedEffect {
                    mgr.timed.add(a[0] as i32, a[1] as u32, false);
                } else {
                    mgr.data.mImportErrors.clear();
                }
            })(sim_world);
            0
        }
        O::SmFindCondition => find(ScenarioElementKind::Conditions, sim_world),
        O::SmFindEffect => find(ScenarioElementKind::Effects, sim_world),
        O::SmFindObject => find(ScenarioElementKind::Objects, sim_world),
        O::SmGetObject => at(ScenarioElementKind::Objects, sim_world),
        O::SmGetArea => at(ScenarioElementKind::Areas, sim_world),
        O::SmNewEntry | O::SmDeleteEntry | O::SmDuplicateEntry => edit_lists(
            owner,
            mgr_id(),
            |l| {
                let kind = ScenarioElementKind::from_slot(a[0] as u32);
                match op {
                    O::SmNewEntry => {
                        lists::new(l, kind);
                    }
                    O::SmDeleteEntry => return lists::delete(l, kind, a[1] as u32) as i64,
                    _ => {
                        lists::duplicate(l, kind, a[1] as u32);
                    }
                }
                0
            },
            sim_world,
        ),
        O::TriggerSetIsOn => commit(Edit::Enabled(a[0] != 0), sim_world),
        O::TriggerSetIsLooping => commit(Edit::Looping(a[0] != 0), sim_world),
        O::TriggerSetConditionDuration => commit(Edit::Duration(a[0] as u32), sim_world),
        O::TriggerSetName => commit(Edit::Text(RecordText::TriggerName, bytes()), sim_world),
        O::TriggerSetText => commit(Edit::Text(RecordText::TriggerText, bytes()), sim_world),
        O::ConditionSetChatText => commit(Edit::Text(RecordText::ConditionChat, bytes()), sim_world),
        O::EffectSetDescription => commit(Edit::Text(RecordText::EffectDescription, bytes()), sim_world),
        O::EffectSetMessage => commit(Edit::Text(RecordText::EffectMessage, bytes()), sim_world),
        O::EffectSetNewName => commit(Edit::Text(RecordText::EffectNewName, bytes()), sim_world),
        O::EffectClearObjects => commit(Edit::Objects(&[]), sim_world),
        O::EffectPushObject => commit(Edit::AddObject(a[0] as u32), sim_world),
        O::EffectObjectCount | O::EffectObjectAt | O::ObjectUnitCount | O::ObjectUnitAt => (|world: &ee_sim::World| {
            let Some(row) = world.scenario().element(elem_id()) else { return 0 };
            let ids = match op {
                O::EffectObjectCount | O::EffectObjectAt => row.as_effect().map(|e| &e.mObjects.items),
                _ => row.as_object().map(|o| &o.mUnits.items),
            };
            let Some(ids) = ids else { return 0 };
            if matches!(op, O::EffectObjectCount | O::ObjectUnitCount) {
                ids.len() as i64
            } else {
                ids[index] as i64
            }
        })(sim_world),
        O::AreaSelectMode | O::AreaHasRectangle | O::AreaHasAnchor | O::AreaAnchorX | O::AreaAnchorY => {
            let Some(fields) = Fields::read(owner, elem_id(), sim_world).and_then(Fields::area) else { return Some(0) };
            match op {
                O::AreaSelectMode => fields.mSelectMode as i64,
                O::AreaHasRectangle => fields.mHasRectangle as i64,
                O::AreaHasAnchor => fields.mHasAnchor as i64,
                O::AreaAnchorX => fields.mAnchor.mX as i64,
                _ => fields.mAnchor.mY as i64,
            }
        }
        O::AreaSetRectangle => commit(Edit::Rectangle(*f), sim_world),
        O::AreaSetAnchor => commit(Edit::Anchor([a[0] as i32, a[1] as i32]), sim_world),
        _ => return None,
    })
}

/// Finish reading text before any fallback to another fixture operation.
fn scenario_text(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: i64,
    sim_world: &ee_sim::World,
) -> Option<Vec<u8>> {
    use crate::editor::editor_records::RecordText;
    use ee_sim::ids::{ScenarioElementId, ScenarioManagerId};
    let text = match op {
        O::SmImportError | O::SmExportFileName => {
            return (|world: &ee_sim::World| {
                let manager = world.scenario().manager(ScenarioManagerId::from_raw(p as u64)?)?;
                Some(if op == O::SmImportError {
                    manager.data.mImportErrors.items[a as usize].bytes_vec()
                } else {
                    manager.data.mExportFileName.bytes_vec()
                })
            })(sim_world)
        }
        O::ConditionName => RecordText::ConditionName,
        O::ConditionText => RecordText::ConditionText,
        O::ConditionChatText => RecordText::ConditionChat,
        O::EffectName => RecordText::EffectName,
        O::EffectText => RecordText::EffectText,
        O::EffectMessage => RecordText::EffectMessage,
        O::EffectNewName => RecordText::EffectNewName,
        O::EffectFileName => RecordText::EffectFile,
        O::EffectDescription => RecordText::EffectDescription,
        O::ObjectName => RecordText::ObjectName,
        O::AreaName => RecordText::AreaName,
        O::AreaText => RecordText::AreaText,
        _ => return None,
    };
    text.read(owner, ScenarioElementId::from_raw(p as u64)?, sim_world)
}

/// An operation with integer arguments.
pub fn h(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64],
    sim_world: &mut ee_sim::World,
) -> i64 {
    call(owner, op, p, a, &[], None, sim_world)
}

/// An operation with integer and float arguments.
pub fn hf(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64],
    f: &[f32],
    sim_world: &mut ee_sim::World,
) -> i64 {
    call(owner, op, p, a, f, None, sim_world)
}

/// An operation with a text.
pub fn hs(owner: &'static crate::sim_world::WorldCell, op: O, p: usize, s: &str, sim_world: &mut ee_sim::World) -> i64 {
    call(owner, op, p, &[], &[], Some(s.as_bytes()), sim_world)
}

/// An operation with integer arguments and a text.
pub fn hsa(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64],
    s: &str,
    sim_world: &mut ee_sim::World,
) -> i64 {
    call(owner, op, p, a, &[], Some(s.as_bytes()), sim_world)
}

/// A text the object holds (its bytes).
pub fn htb_s(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: i64,
    s: Option<&str>,
    sim_world: &ee_sim::World,
) -> Vec<u8> {
    scenario_text(owner, op, p, a, sim_world)
        .or_else(|| crate::test_fixture::sed_direct_text(op, p, a, s, sim_world))
        .unwrap_or_default()
}

/// A text the object holds (its bytes).
pub fn htb(owner: &'static crate::sim_world::WorldCell, op: O, p: usize, a: i64, sim_world: &ee_sim::World) -> Vec<u8> {
    htb_s(owner, op, p, a, None, sim_world)
}

/// A text the object holds.
pub fn ht(owner: &'static crate::sim_world::WorldCell, op: O, p: usize, a: i64, sim_world: &ee_sim::World) -> String {
    String::from_utf8_lossy(&htb(owner, op, p, a, sim_world)).into_owned()
}

/// A text the host makes of `s`.
pub fn hts(
    owner: &'static crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: i64,
    s: &str,
    sim_world: &ee_sim::World,
) -> String {
    String::from_utf8_lossy(&htb_s(owner, op, p, a, Some(s), sim_world)).into_owned()
}

/// The C++'s `Num`: an unsigned long printed as a long.
pub fn num(v: u32) -> String {
    (v as i32).to_string()
}

fn rect(r: ee_base::math::types::GeRectangle) -> [f32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

// ------------------------------------------------------------------------------------------------ the editor

/// The editor form (`gUIManager->GetScenarioEditorForm()`).
pub fn editor() -> usize {
    gc::editor_form()
}

/// A tab's Rust object (`GetTab`).
pub fn tab(g: u32) -> usize {
    // SAFETY: the group's Rust object
    ee_screens_segr_tab(tab_group(g))
}

/// kEditorTabTriggers, kEditorTabUnits, kEditorTabPlayers.
pub fn trigger_tab() -> usize {
    tab(4)
}
pub fn unit_tab() -> usize {
    tab(3)
}
pub(crate) fn tech_filter(word: &str) -> Option<crate::editor::editor_players::TechFilter> {
    use crate::editor::editor_players::TechFilter;
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_filter_at(strtoul_0(n)),
        None => TechFilter::from_id(strtoul_0(word)),
    }
}

pub(crate) fn tech_side(word: &str) -> Option<crate::editor::editor_players::tech::Side> {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_side_at(strtoul_0(n)),
        None => crate::editor::editor_players::tech::Side::from_id(strtoul_0(word)),
    }
}

pub(crate) fn game_option(word: &str) -> Option<u32> {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().game_options.control_at(strtoul_0(n)),
        None => {
            let id = strtoul_0(word);
            (0x15f..=0x17c).contains(&id).then_some(id).filter(|&id| editor_snapshot().game_options.has_control(id))
        }
    }
}

pub(crate) fn diplomacy_control(word: &str) -> Option<u32> {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().diplomacy.control_at(strtoul_0(n)),
        None => {
            let id = strtoul_0(word);
            crate::editor::editor_players::DiplomacyGrid::position(id).map(|_| id)
        }
    }
}

pub(crate) fn display_epochs(word: &str) -> bool {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.is_display_epochs(strtoul_0(n)),
        None => strtoul_0(word) == 0x15e,
    }
}

pub(crate) fn player_selector(word: &str) -> bool {
    use crate::editor::editor_form::{PLAYER_ID, PLAYER_INDEX};
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => strtoul_0(n) == PLAYER_INDEX,
        None => strtoul_0(word) == PLAYER_ID,
    }
}

pub(crate) fn player_row_id(word: &str) -> Option<u32> {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.player_row_id(strtoul_0(n)),
        None => Some(strtoul_0(word)),
    }
}

pub(crate) fn player_check(word: &str) -> Option<crate::editor::editor_players::PlayerCheck> {
    crate::editor::editor_players::PlayerCheck::by_id(player_row_id(word)?)
}

pub(crate) fn max_players(word: &str) -> bool {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.is_max_players(strtoul_0(n)),
        None => strtoul_0(word) == 0x15c,
    }
}

pub(crate) fn set_all_players(word: &str) -> bool {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.is_set_all(strtoul_0(n)),
        None => strtoul_0(word) == 0x144,
    }
}

pub(crate) fn tech_arrow(word: &str) -> Option<crate::editor::editor_players::TechArrow> {
    use crate::editor::editor_players::TechArrow;
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_arrow_at(strtoul_0(n)),
        None => TechArrow::from_id(strtoul_0(word)),
    }
}

pub(crate) fn player_page(word: &str) -> Option<crate::editor::editor_players::PlayerPage> {
    use crate::editor::editor_players::PlayerPage;
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tab_at(strtoul_0(n)),
        None => PlayerPage::from_id(strtoul_0(word)),
    }
}

pub(crate) fn toolbar_row(word: &str) -> Option<crate::editor::editor_form::ToolbarRow> {
    use crate::editor::editor_form::{ToolbarRow, TOOLBAR_ROWS};
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().toolbar_start?;
    match word.strip_prefix('%') {
        Some(n) => ToolbarRow::at(first, strtoul_0(n)),
        None => {
            let id = strtoul_0(word);
            (0..TOOLBAR_ROWS).filter_map(|i| ToolbarRow::at(0, i)).find(|row| row.id() == id)
        }
    }
}

pub(crate) fn unit_list_control(word: &str) -> Option<u32> {
    use ee_render::gx::cformat::strtoul_0;
    if let Some(slot) = word.strip_prefix('%') {
        let first = editor_snapshot().unit_start?;
        return match strtoul_0(slot).checked_sub(first)? {
            0 => Some(0x3f3),
            10 => Some(0x3f1),
            14 => Some(0x3f2),
            15 => Some(0x3f4),
            _ => None,
        };
    }
    let id = strtoul_0(word);
    (0x3f1..=0x3f4).contains(&id).then_some(id)
}

pub(crate) fn unit_filter(word: &str) -> Option<crate::editor::editor_unit::UnitFilter> {
    use crate::editor::editor_unit::UnitFilter;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().unit_start?;
    match word.strip_prefix('%') {
        Some(n) => UnitFilter::at(first, strtoul_0(n)),
        None => UnitFilter::from_id(strtoul_0(word)),
    }
}

pub(crate) fn unit_palette(word: &str) -> Option<crate::editor::editor_unit::UnitPalette> {
    use crate::editor::editor_unit::UnitPalette;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().unit_start?;
    match word.strip_prefix('%') {
        Some(n) => UnitPalette::at(first, strtoul_0(n)),
        None => UnitPalette::from_id(strtoul_0(word)),
    }
}

pub(crate) fn terrain_row(word: &str) -> Option<crate::editor::editor_terrain::TerrainRow> {
    use crate::editor::editor_terrain::TerrainRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().terrain_start?;
    match word.strip_prefix('%') {
        Some(n) => TerrainRow::at(first, strtoul_0(n)),
        None => TerrainRow::from_id(strtoul_0(word)),
    }
}
pub(crate) fn map_row(word: &str) -> Option<crate::editor::editor_map::MapRow> {
    use crate::editor::editor_map::MapRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().map_start?;
    match word.strip_prefix('%') {
        Some(n) => MapRow::at(first, strtoul_0(n)),
        None => MapRow::from_id(strtoul_0(word)),
    }
}

pub(crate) fn elevation_row(word: &str) -> Option<crate::editor::editor_elevation::ElevationRow> {
    use crate::editor::editor_elevation::ElevationRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().elevation_start?;
    match word.strip_prefix('%') {
        Some(n) => ElevationRow::at(first, strtoul_0(n)),
        None => ElevationRow::from_id(strtoul_0(word)),
    }
}

/// Resolve script references to the logical brush rows without a toolkit handle.
pub(crate) fn brush_row(word: &str) -> Option<crate::editor::editor_brush::BrushRow> {
    use crate::editor::editor_brush::BrushRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().brush_start?;
    match word.strip_prefix('%') {
        Some(n) => BrushRow::at(first, strtoul_0(n)),
        None => BrushRow::from_id(strtoul_0(word)),
    }
}

/// `TriggerCall`.
pub fn trigger_call(what: u32, a: u32, sim_world: &mut ee_sim::World) {
    ee_screens_sets_call(trigger_tab(), what, a, 0.0, 0.0, 0, sim_world)
}

/// `TriggerSubOp`.
pub fn trigger_sub_op(k: u32, what: u32, sim_world: &mut ee_sim::World) -> u32 {
    ee_screens_sets_sub_op(trigger_tab(), k, what, 0, 0, sim_world)
}

/// `TriggerSubSlot`.
pub fn trigger_sub_slot(k: u32, slot: i32, sim_world: &mut ee_sim::World) {
    ee_screens_sets_sub_call(trigger_tab(), k, slot, 0.0, 0.0, sim_world)
}

/// `UnitCall`.
pub fn unit_call(what: u32, sim_world: &mut ee_sim::World) {
    ee_screens_seun_call(unit_tab(), what, 0, 0.0, 0.0, 0, sim_world)
}

// ------------------------------------------------------------------------------------------------ the actions

/// `new EESEARust(kind, object, a...)` (an EEAction*).
pub fn sea_new(
    owner: &'static crate::sim_world::WorldCell,
    kind: u32,
    object: usize,
    a: &[i32],
    sim_world: &mut ee_sim::World,
) -> usize {
    let mut v = [kind as i64, 0, 0, 0, 0];
    for (k, x) in a.iter().enumerate() {
        v[k + 1] = *x as i64;
    }
    h(owner, O::SeaNew, object, &v, sim_world) as usize
}

/// An EESEARust action handle (passed to `ee_screens_sew_*` which reads its typed `mAction`).
pub fn sea_action(action: usize) -> usize {
    action
}

/// `gUserInterface->PostAction`.
pub fn post_action(owner: &'static crate::sim_world::WorldCell, action: usize, sim_world: &mut ee_sim::World) {
    h(owner, O::PostAction, action, &[], sim_world);
}

/// An action's `Dereference`.
pub fn deref(action: usize, sim_world: &mut ee_sim::World) {
    gc::game_actions_cpp_host::release(action, sim_world);
}

/// `new EEMRecord(kind, {id})` (or without a value).
#[allow(clippy::unnecessary_cast)] // (c_ulong is 64-bit on LP64)
pub fn record(kind: i64, id: Option<u32>) -> usize {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    match id {
        Some(id) => new_record(kind as u8, &[V::integer(id as u32 as i64)]),
        None => new_record(kind as u8, &[]),
    }
}

// ------------------------------------------------------------------------------------------------ the scenario

/// The scenario manager.
pub fn sm(sim_world: &ee_sim::World) -> usize {
    crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager as usize
}

/// The scenario manager's name list `which` (GetNames).
pub fn sm_names(
    store: &mut ee_sim::scenario::store::ScenarioStore,
    manager: ee_sim::ids::ScenarioManagerId,
    which: ee_sim::scenario::lists::NameList,
) -> Vec<String> {
    #[cfg(test)]
    {
        let _ = (store, manager, which);
        Vec::new()
    }
    #[cfg(not(test))]
    {
        ee_sim::scenario::lists::names_in(store, manager, which)
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect()
    }
}

// ------------------------------------------------------------------------------------------------ the files

/// A file spec in the startup directory's `dir` (its volume and directory set).
pub fn spec_in(dir: &str) -> FileHandle {
    let spec = gc::file_spec_new();
    gc::set_volume_startup(spec);
    spec.with(|file| {
        if let ee_base::fs::spec::FsFileMut::Spec(spec) = file.as_file_mut() {
            spec.directory.assign(&ee_base::ustring::startup_path(true));
            spec.directory.append_bytes(dir.as_bytes());
        }
    });
    spec
}

/// data\Scenarios\`name`.
pub fn scenario_spec(name: &str) -> FileHandle {
    let spec = spec_in("data\\Scenarios\\");
    gc::server_direct::file_set_file(spec, name.as_bytes());
    spec
}

/// The trigger text file `index` (data\Scenarios\smtext<index>.lcl).
pub fn text_spec(index: i64) -> FileHandle {
    scenario_spec(&format!("smtext{index}.lcl"))
}

/// The spec's `FOpen(mode)` ("r", "w").
pub fn spec_fopen(spec: FileHandle, mode: &str) -> ee_base::fs::Result<()> {
    let mode = CString::new(mode).unwrap_or_default();
    spec.with(|f| f.as_file_mut().fopen(&mode))
}

/// Read the text-mode stream through the file object that owns it.
pub fn spec_text(spec: FileHandle) -> Vec<u8> {
    spec.with(|file| match file.as_file_mut() {
        ee_base::fs::spec::FsFileMut::Spec(s) => s.read_stream(),
        ee_base::fs::spec::FsFileMut::Mem(_) => Vec::new(),
    })
}

/// `fputs` to an FOpen'ed spec.
pub fn spec_puts(spec: FileHandle, text: &[u8]) {
    let first = text.split(|&b| b == 0).next().unwrap_or_default();
    spec.try_with(|f| f.spec_mut().write_stream(first));
}

/// The scenario manager `manager`'s trigger texts exported to (`ExportTriggerText`) or imported from
/// (`ImportTriggerText`) an FOpen'ed spec: the export's or import's result.
pub fn transfer_text(
    owner: &'static crate::sim_world::WorldCell,
    manager: usize,
    file: FileHandle,
    action: ee_sim::scenario::text_file::Action,
    sim_world: &mut ee_sim::World,
) -> i64 {
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        file.with(|file| {
            gc::scenario_text::transfer_text(
                owner,
                scope.view(),
                Some(ee_sim::ids::ScenarioManagerId::from_raw(manager as u64).expect("live text manager")),
                file.spec_mut(),
                action,
                sim_world,
            )
        }) as i64
    })
}

/// A memory file's position (0 when it has none).
pub fn mem_position(file: FileHandle) -> i32 {
    file.position().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        let r = ee_base::math::types::GeRectangle { bottom: 4.0, left: 1.0, right: 3.0, top: 2.0 };
        assert_eq!(rect(r), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(num(u32::MAX), "-1");
        assert_eq!(c_text(b"a\0b").as_bytes(), b"ab");
    }
}
