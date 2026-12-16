//! Scripted scenario editor operations. Read editor and tab state through the same
//! live models as the UI. The numbered operations below access world objects and actions.

use crate::gamecpp as gc;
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
    SmExportText,
    SmImportText,
    SmClearImportErrors,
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
    SpecNew,
    SpecSetDirectoryStartup,
    SpecSetFile,
    SpecOpenWrite,
    /// the spec's FOpen(s): its open mode ("r", "w") -> 0 opened
    SpecFOpen,
}

use EeSimDriverSed as O;

/// The condition form reserves this index for the model-owned hour slider.
pub(crate) const CONDITION_HOUR_INDEX: u32 = 173;

// the editor's Rust objects (ee_screens; their declarations with plain pointers)
pub use screens_sys::*;

/// Direct Rust wrappers into `crate::screens::*` and `crate::rts::world` (replaces the old `extern "C"` block).
#[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
mod screens_sys {
    use crate::screens::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields, Placement};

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
        fwd!(crate::screens::editor_groups_ffi::initialized(g))
    }
    pub fn ee_screens_segr_parts(g: usize) -> usize {
        let _ = g;
        fwd!(crate::screens::editor_groups_ffi::unit_parts(g))
    }
    pub fn ee_screens_segr_call(g: usize, slot: i32, x: f32, y: f32) {
        let _ = (g, slot, x, y);
        fwd!(crate::screens::editor_groups_ffi::dispatch(g, slot, x, y))
    }
    pub fn ee_screens_sets_call(tab: usize, what: u32, a: u32, x: f32, y: f32, p: usize) {
        let _ = (tab, what, a, x, y, p);
        fwd!({
            if let Some(tab) = crate::screens::editor_groups_ffi::trigger_tab(tab) {
                tab.call(what, a, x, y);
            }
        })
    }
    pub fn ee_screens_sets_sub(tab: usize, k: u32, selection: &mut i32, has: &mut bool) {
        let _ = (tab, k, &selection, &has);
        fwd!({
            if let Some(state) = crate::screens::editor_groups_ffi::trigger_tab(tab).and_then(|tab| tab.sub(k)) {
                (*selection, *has) = state;
            }
        })
    }
    pub fn ee_screens_sets_sub_op(tab: usize, k: u32, what: u32, a: u32, b: u32) -> u32 {
        let _ = (tab, k, what, a, b);
        fwd!(crate::screens::editor_groups_ffi::trigger_tab(tab).map_or(0, |tab| tab.sub_op(k, what, a, b)))
    }
    pub fn ee_screens_sets_sub_call(tab: usize, k: u32, slot: i32, x: f32, y: f32) {
        let _ = (tab, k, slot, x, y);
        fwd!({
            if let Some(tab) = crate::screens::editor_groups_ffi::trigger_tab(tab) {
                tab.sub_call(k, slot, x, y);
            }
        })
    }
    pub fn ee_screens_seun_call(tab: usize, what: u32, a: i32, x: f32, y: f32, p: usize) {
        let _ = (tab, what, a, x, y, p);
        fwd!({
            use crate::screens::editor_unit_ffi::{send_unit_event, UnitEvent};
            if let Some(event) = UnitEvent::decode(what, a != 0, [x, y], p) {
                send_unit_event(tab, event);
            }
        })
    }
    pub fn ee_screens_seun_get(tab: usize, what: u32) -> i32 {
        let _ = (tab, what);
        fwd!(crate::screens::editor_unit_ffi::ee_screens_seun_get(tab, what))
    }
    pub fn ee_screens_seun_angle(tab: usize) -> f32 {
        let _ = tab;
        fwd!(crate::screens::editor_unit_ffi::ee_screens_seun_angle(tab))
    }
    pub fn ee_screens_seun_set_under_mouse(tab: usize, unit: i32) {
        let _ = (tab, unit);
        fwd!(crate::screens::editor_unit_ffi::ee_screens_seun_set_under_mouse(tab, unit))
    }
    pub fn terrain_paint() -> crate::screens::editor_terrain::PaintAction {
        fwd!(crate::screens::editor_terrain_ffi::active_tab()
            .map_or(crate::screens::editor_terrain::PaintAction::None, |t| t.begin_paint()))
    }

    pub fn ee_screens_setn_get(tab: usize, what: u32, k: u32) -> i32 {
        let _ = (tab, what, k);
        fwd!(crate::screens::editor_groups_ffi::terrain_tab(tab)
            .map_or(0, |t| crate::screens::editor_terrain_ffi::ee_screens_setn_get(&t, what, k)))
    }
    #[cfg(not(test))]
    fn sew_ref(action: usize) -> Option<crate::screens::editor_whole::SewActionRef> {
        if action == 0 {
            return None;
        }
        crate::gamecpp::game_actions_cpp_host::with_fields(action, |fields| fields.mAction.clone()).flatten()
    }
    pub fn ee_screens_sew_area_corner(action: usize, x: i32, y: i32) {
        let _ = (action, x, y);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_area_corner(&a, x, y);
        })
    }
    pub fn ee_screens_sew_place_push(action: usize, player: i32, unit_type: i32, t: &[[f32; 4]; 4], animation: i32) {
        let _ = (action, player, unit_type, t, animation);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_place_push(&a, player, unit_type, t, animation);
        })
    }
    pub fn ee_screens_sew_rotate(action: usize, yaw: f32) {
        let _ = (action, yaw);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_rotate(&a, yaw);
        })
    }
    pub(crate) fn ee_screens_sew_pick_up(
        action: usize,
        id: u32,
        session: crate::gamecpp::ghost_preview::PlacementOwner,
    ) {
        let _ = (action, id, &session);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_pick_up(&a, id, session);
        })
    }
    pub(crate) fn ee_screens_sew_put_down(action: usize, session: crate::gamecpp::ghost_preview::PlacementOwner) {
        let _ = session;
        let _ = action;
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_put_down(&a, session);
        })
    }
    pub fn ee_screens_sew_wall(action: usize, x0: f32, y0: f32, x1: f32, y1: f32, player: i32, technology: i32) {
        let _ = (action, x0, y0, x1, y1, player, technology);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_wall(&a, x0, y0, x1, y1, player, technology);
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
    ) -> u8 {
        let _ = session;
        let _ = (action, x, y, player, technology, direction);
        fwd!(sew_ref(action).map_or(0, |a| {
            crate::screens::editor_whole_ffi::ee_screens_sew_gate(&a, x, y, player, technology, direction, session)
        }))
    }
    pub(crate) fn ee_screens_sew_place_unit(
        action: usize,
        player: i32,
        session: crate::gamecpp::ghost_preview::PlacementOwner,
    ) -> u8 {
        let _ = session;
        let _ = (action, player);
        fwd!(sew_ref(action)
            .map_or(0, |a| crate::screens::editor_whole_ffi::ee_screens_sew_place_unit(&a, player, session)))
    }
    pub fn ee_screens_sew_cancel(action: usize) {
        let _ = action;
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_cancel(&a);
        })
    }
    pub fn ee_screens_cb_civilization_query(what: u32, index: u32) -> i64 {
        let _ = (what, index);
        fwd!(crate::screens::civ_whole_ffi::ee_screens_cb_civilization_query(what, index))
    }
    pub fn ee_screens_cb_civilization_name(out: &mut [u8]) -> usize {
        let _ = &out;
        fwd!(crate::screens::civ_whole_ffi::ee_screens_cb_civilization_name(out))
    }
    pub fn ee_screens_cb_last_file(out: &mut [u8]) -> usize {
        let _ = &out;
        fwd!(crate::screens::civ_whole_ffi::ee_screens_cb_last_file(out))
    }
    pub(crate) fn terrain_tab() -> Option<std::sync::Arc<crate::screens::editor_terrain::TerrainTab>> {
        fwd!(crate::screens::editor_terrain_ffi::active_tab())
    }
    pub(crate) fn pick_terrain(row: u32, colour: bool) {
        let _ = (row, colour);
        fwd!(crate::screens::editor_terrain_ffi::pick_terrain(row, colour))
    }
    pub(crate) fn terrain_mode(mode: crate::screens::editor_terrain::TerrainPaintMode) {
        let _ = mode;
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.terrain.mode = mode))
    }
    pub(crate) fn edit_map(id: u32, value: String) {
        let _ = &(id, &value);
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.map_mut().edit(id, value)))
    }
    pub(crate) fn pick_map(id: u32, row: usize) {
        let _ = (id, row);
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.map_mut().pick(id, row)))
    }
    pub(crate) fn select_map_mode(mode: crate::screens::editor_map::MapMode) {
        let _ = mode;
        fwd!(crate::screens::editor_form_ffi::select_map_mode(super::editor(), mode))
    }
    pub(crate) fn select_elevation_file(name: &str) -> bool {
        let _ = name;
        fwd!(crate::screens::editor_map_ffi::select_elevation_file(name))
    }
    pub(crate) fn create_map() {
        fwd!(crate::screens::editor_map_ffi::create_from_model())
    }
    pub(crate) fn select_elevation_tool(tool: crate::screens::editor_elevation::ElevationTool) {
        let _ = tool;
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.elevation.select(tool)))
    }
    pub(crate) fn set_elevation(tool: crate::screens::editor_elevation::ElevationTool, value: i32) {
        let _ = (tool, value);
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.elevation.set_position(tool, value)))
    }
    pub(crate) fn select_object_mode(mode: crate::screens::editor_object::ObjectMode) {
        let _ = mode;
        fwd!(crate::screens::scenario_editor_ffi::select_object_mode(super::editor(), mode))
    }
    pub(crate) fn select_tech_filter(filter: crate::screens::editor_players::TechFilter) {
        let _ = filter;
        fwd!(crate::screens::editor_form_ffi::select_tech_filter(super::editor(), filter))
    }
    pub(crate) fn copy_first_player_to_all() {
        fwd!(crate::screens::ui15a_direct::copy_first_player_to_all())
    }
    pub(crate) fn move_technology(arrow: crate::screens::editor_players::TechArrow) {
        let _ = arrow;
        fwd!(crate::screens::ui15a_direct::move_technology(super::editor(), arrow))
    }
    pub(crate) fn pick_civ(row: usize, index: u32) {
        let _ = (row, index);
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.player_civs[row].select(index)))
    }
    pub(crate) fn pick_engine(row: usize, index: u32) {
        let _ = (row, index);
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.player_engines[row].select(index)))
    }
    pub(crate) fn pick_epoch(field: crate::screens::editor_players::epochs::EpochField, index: u32) {
        let _ = (field, index);
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| field
            .select(&mut m.player_epochs, index)))
    }

    pub(crate) fn choose_player(line: usize) {
        let _ = line;
        fwd!(crate::screens::editor_form_ffi::choose_player(line))
    }

    pub(crate) fn toggle_diplomacy(control: u32) {
        let _ = control;
        fwd!(crate::screens::editor_form_ffi::toggle_diplomacy(super::editor(), control))
    }

    pub(crate) fn choose_player_count(line: usize) {
        let _ = line;
        fwd!(crate::screens::ui15a_direct::choose_player_count(line))
    }
    pub(crate) fn select_player_page(page: crate::screens::editor_players::PlayerPage) {
        let _ = page;
        fwd!(crate::screens::ui15a_direct::select_player_page(page))
    }
    pub(crate) fn select_unit_filter(filter: crate::screens::editor_unit::UnitFilter) {
        let _ = filter;
        fwd!(crate::screens::editor_form_ffi::select_unit_filter(super::editor(), filter))
    }
    // The script can check a palette radio and fire its refresh event in separate steps.
    pub(crate) fn check_palette(palette: crate::screens::editor_unit::UnitPalette) {
        let _ = palette;
        fwd!(crate::screens::editor_form_ffi::update_model(super::editor(), |m| m.unit_palette = palette))
    }
    pub(crate) fn fire_palette() {
        fwd!(crate::screens::editor_form_ffi::select_unit_palette(super::editor(), editor_snapshot().unit_palette))
    }

    pub(crate) fn select_brush(size: u32) {
        let _ = size;
        fwd!(crate::screens::editor_form_ffi::update_brush(|brush| brush.size = size))
    }
    pub(crate) fn brush_highlight(at: [f32; 2], centered: bool) {
        let _ = (at, centered);
        fwd!(crate::screens::editor_form_ffi::update_brush(|brush| brush.highlight(at[0], at[1], centered)))
    }
    pub(crate) fn editor_snapshot() -> crate::screens::editor_form::EditorModel {
        fwd!(crate::screens::editor_form_ffi::editor_snapshot())
    }

    pub fn tab_group(group: u32) -> usize {
        let _ = group;
        fwd!(crate::screens::editor_form_ffi::editor_handle(crate::screens::editor_form::EE_SCREENS_SEFM_GROUP + group))
    }

    pub fn view_rect() -> [f32; 4] {
        fwd!(super::rect(crate::screens::obj_direct::view_rect()))
    }

    pub fn selected_units() -> impl Iterator<Item = usize> {
        #[cfg(not(test))]
        {
            use crate::screens::ui15a_direct::{sh_editor_selected, sh_editor_selected_count};
            (0..sh_editor_selected_count()).map(sh_editor_selected)
        }
        #[cfg(test)]
        std::iter::empty()
    }

    pub fn scroll_edges() -> [f32; 4] {
        fwd!(crate::screens::ui15a_direct::editor_scroll_edges())
    }

    pub fn sync_load_thread() {
        fwd!(crate::screens::editor_selt_direct::drain_editor_queue())
    }

    pub fn form_call(what: u32, a: i32, p: usize, r: Option<&[f32; 4]>) -> i32 {
        let _ = (what, a, p, r);
        fwd!(crate::screens::editor_form_ffi::sefm_call(what, a, p, r))
    }
    pub fn ee_screens_wall_build(wall: &Placement<EeScreensBuildWallFields>) {
        let _ = wall;
        fwd!(crate::screens::placement_ffi::ee_screens_wall_build(wall))
    }
    pub fn ee_screens_wall_cancel(wall: &Placement<EeScreensBuildWallFields>) {
        let _ = wall;
        fwd!(crate::screens::placement_ffi::ee_screens_wall_cancel(wall))
    }
    pub fn ee_screens_gate_build(gate: &Placement<EeScreensBuildGateFields>, x: f32, y: f32, direction: i32) {
        let _ = (gate, x, y, direction);
        fwd!(crate::screens::placement_ffi::ee_screens_gate_build(gate, x, y, direction))
    }
    pub fn ee_screens_gate_cancel(gate: &Placement<EeScreensBuildGateFields>) {
        let _ = gate;
        fwd!(crate::screens::placement_ffi::ee_screens_gate_cancel(gate))
    }
}

fn c_text(text: &[u8]) -> CString {
    CString::new(text.iter().copied().filter(|&b| b != 0).collect::<Vec<u8>>()).expect("no NUL")
}

fn call(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: &[i64], f: &[f32], s: Option<&[u8]>) -> i64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 4];
    fi[..f.len()].copy_from_slice(f);
    if let Some(r) = direct(owner, op, p, &ai, &fi, s) {
        return r;
    }
    let text = s.map(c_text);
    scenario(owner, op, p, &ai, &fi, text.as_deref()).unwrap_or(0)
}

/// A single editor command can change the list, its generated entries and
/// every trigger referring to them. Keep the store borrowed through remapping.
#[track_caller]
fn edit_lists<R>(
    owner: &crate::sim_world::WorldCell,
    manager: ee_sim::ids::ScenarioManagerId,
    edit: impl FnOnce(&mut ee_sim::scenario::lists::LiveLists<'_>) -> R,
) -> R {
    owner.update(std::panic::Location::caller(), |world| {
        edit(&mut ee_sim::scenario::lists::LiveLists::in_world(world, manager))
    })
}

/// The operations whose C++ was a forwarder to Rust or a read of a member in a Rust record: answered here with the
/// same call the C++ made (`None`: the C++ host's, EETestFixture.cpp). The pattern of sim_ops.rs' `direct`.
fn direct(
    owner: &crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64; 6],
    f: &[f32; 4],
    s: Option<&[u8]>,
) -> Option<i64> {
    use ee_sim::scenario::entry as en;
    let _ = f;
    use ee_sim::scenario::lists;
    let manager = || ee_sim::ids::ScenarioManagerId::from_raw(p as u64).expect("live manager id");
    let r = match op {
        // the world, the brush (the Rust bodies the C++ forwarded to)
        O::WorldMap => gc::map::world_map() as i64,
        O::NodeUnitPlayer => gc::records::unit_player(p) as i64,
        // the scenario manager's lists and texts (ee_sim scenario entry.rs)
        O::SmObjectIndex => {
            let objects = ee_sim::scenario::lists::ScenarioElementKind::Objects;
            let object = ee_sim::ids::ScenarioElementId::from_raw(a[0] as u64);
            edit_lists(owner, manager(), |l| lists::index_of(l, objects, object)) as i64
        }
        O::SmExportText | O::SmImportText => crate::sim_world::WorldScope::with_current(|scope| {
            let export = matches!(op, O::SmExportText);
            ee_base::fs::FileHandle::from_raw(a[0] as usize).with(|file| {
                en::transfer_text::<gc::scenario_text::Language>(
                    owner,
                    scope.view(),
                    Some(ee_sim::ids::ScenarioManagerId::from_raw(p as u64).expect("live text manager")),
                    file.spec_mut(),
                    export,
                    if export { 0 } else { a[1] as u32 },
                    !export && a[2] != 0,
                )
            }) as i64
        }),
        O::SmAddPendingCopy => {
            let effect = ee_sim::ids::ScenarioElementId::from_raw(a[0] as u64);
            owner.update(std::panic::Location::caller(), |world| {
                world.scenario_mut().add_pending_copy(manager(), effect)
            });
            0
        }
        O::SmSortList => {
            edit_lists(owner, manager(), |l| lists::sort(l, lists::ScenarioElementKind::from_slot(a[0] as u32)));
            0
        }
        O::SmMoveEntry => {
            edit_lists(owner, manager(), |l| {
                lists::move_entry(l, lists::ScenarioElementKind::from_slot(a[0] as u32), a[1] as u32, a[2] != 0)
            });
            0
        }
        _ => return crate::test_fixture::sed_direct(op, p, a, f, s),
    };
    Some(r)
}

/// The scenario manager's and its elements' members (were EETestFixture.cpp cases; the manager's lists, data and
/// timed queue and the elements are Rust's): read and written on the records (`None`: not one of them).
fn scenario(
    owner: &crate::sim_world::WorldCell,
    op: O,
    p: usize,
    a: &[i64; 6],
    f: &[f32; 4],
    s: Option<&CStr>,
) -> Option<i64> {
    use ee_sim::ids::ScenarioElementId;
    use ee_sim::scenario::lists::{self, ScenarioElementKind};
    use ee_sim::world::unit_arrays::VecMember;
    let index = a[0] as usize;
    let elem_id = || ScenarioElementId::from_raw(p as u64).expect("live scenario element id");
    let bytes = || s.map_or(&[][..], CStr::to_bytes);
    let mgr_id = || ee_sim::ids::ScenarioManagerId::from_raw(p as u64).expect("live manager id");
    let at = |list| {
        owner.inspect(std::panic::Location::caller(), |world| {
            world
                .scenario()
                .manager(mgr_id())
                .and_then(|mgr| mgr.lists.list(list).get(a[0] as u32 as usize))
                .map_or(0, |id| id.to_raw() as i64)
        })
    };
    let find =
        |list| edit_lists(owner, mgr_id(), |l| lists::find(l, list, a[0] as i32)).map_or(0, |id| id.to_raw() as i64);
    Some(match op {
        O::SmTimedCount | O::SmTimedEffect | O::SmTimedTime | O::SmImportErrorCount => {
            owner.inspect(std::panic::Location::caller(), |world| {
                let Some(mgr) = world.scenario().manager(mgr_id()) else { return 0 };
                match op {
                    O::SmTimedCount => mgr.timed.entries.len() as u32 as i64,
                    O::SmTimedEffect => mgr.timed.entries[a[0] as u32 as usize].mEffectIndex as i64,
                    O::SmTimedTime => mgr.timed.entries[a[0] as u32 as usize].mTime as i64,
                    _ => mgr.data.mImportErrors.items.len() as i64,
                }
            })
        }
        O::SmAddTimedEffect | O::SmClearImportErrors => {
            owner.update(std::panic::Location::caller(), |world| {
                let Some(mgr) = world.scenario_mut().manager_mut(mgr_id()) else { return };
                if op == O::SmAddTimedEffect {
                    mgr.timed.add(a[0] as i32, a[1] as u32, false);
                } else {
                    mgr.data.mImportErrors.clear();
                }
            });
            0
        }
        O::SmFindCondition => find(ScenarioElementKind::Conditions),
        O::SmFindEffect => find(ScenarioElementKind::Effects),
        O::SmFindObject => find(ScenarioElementKind::Objects),
        O::SmGetObject => at(ScenarioElementKind::Objects),
        O::SmGetArea => at(ScenarioElementKind::Areas),
        O::SmNewEntry | O::SmDeleteEntry | O::SmDuplicateEntry => edit_lists(owner, mgr_id(), |l| {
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
        }),
        O::TriggerSetIsOn
        | O::TriggerSetIsLooping
        | O::TriggerSetConditionDuration
        | O::TriggerSetName
        | O::TriggerSetText => {
            owner.update(std::panic::Location::caller(), |world| {
                let Some(tr) = world.scenario_mut().element_mut(elem_id()).and_then(|e| e.as_trigger_mut()) else {
                    return;
                };
                match op {
                    O::TriggerSetIsOn => tr.mFields.mIsOn = a[0] != 0,
                    O::TriggerSetIsLooping => tr.mFields.mIsLooping = a[0] != 0,
                    O::TriggerSetConditionDuration => tr.mFields.mConditionDuration = a[0] as u32,
                    O::TriggerSetName => tr.mName.assign_bytes(bytes()),
                    _ => tr.mText.assign_bytes(bytes()),
                }
            });
            0
        }
        O::ConditionSetChatText => {
            owner.update(std::panic::Location::caller(), |world| {
                if let Some(c) = world.scenario_mut().element_mut(elem_id()).and_then(|e| e.as_condition_mut()) {
                    c.mChatText.assign_bytes(bytes());
                }
            });
            0
        }
        O::EffectSetDescription
        | O::EffectSetMessage
        | O::EffectSetNewName
        | O::EffectClearObjects
        | O::EffectPushObject => {
            owner.update(std::panic::Location::caller(), |world| {
                let Some(ef) = world.scenario_mut().element_mut(elem_id()).and_then(|e| e.as_effect_mut()) else {
                    return;
                };
                match op {
                    O::EffectSetDescription => ef.mDescription.assign_bytes(bytes()),
                    O::EffectSetMessage => ef.mMessage.assign_bytes(bytes()),
                    O::EffectSetNewName => ef.mNewName.assign_bytes(bytes()),
                    O::EffectClearObjects => ef.mObjects.assign(&[]),
                    _ => ef.mObjects.push(a[0] as u32),
                }
            });
            0
        }
        O::EffectObjectCount | O::EffectObjectAt | O::ObjectUnitCount | O::ObjectUnitAt => {
            owner.inspect(std::panic::Location::caller(), |world| {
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
            })
        }
        O::AreaSelectMode | O::AreaHasRectangle | O::AreaHasAnchor | O::AreaAnchorX | O::AreaAnchorY => {
            owner.inspect(std::panic::Location::caller(), |world| {
                let Some(area) = world.scenario().element(elem_id()).and_then(|e| e.as_area()) else { return 0 };
                let fields = &area.mFields;
                match op {
                    O::AreaSelectMode => fields.mSelectMode as i64,
                    O::AreaHasRectangle => fields.mHasRectangle as i64,
                    O::AreaHasAnchor => fields.mHasAnchor as i64,
                    O::AreaAnchorX => fields.mAnchor.mX as i64,
                    _ => fields.mAnchor.mY as i64,
                }
            })
        }
        O::AreaSetRectangle | O::AreaSetAnchor => {
            owner.update(std::panic::Location::caller(), |world| {
                let area =
                    world.scenario_mut().element_mut(elem_id()).and_then(|e| e.as_area_mut()).expect("live area");
                if op == O::AreaSetRectangle {
                    area.set_rectangle(*f);
                } else {
                    area.set_anchor(a[0] as i32, a[1] as i32);
                }
            });
            0
        }
        _ => return None,
    })
}

/// Finish reading text before any fallback to another fixture operation.
fn scenario_text(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: i64) -> Option<Vec<u8>> {
    use ee_sim::ids::{ScenarioElementId, ScenarioManagerId};
    match op {
        O::SmImportError | O::SmExportFileName => owner.inspect(std::panic::Location::caller(), |world| {
            let manager = world.scenario().manager(ScenarioManagerId::from_raw(p as u64)?)?;
            Some(if op == O::SmImportError {
                manager.data.mImportErrors.items[a as usize].bytes_vec()
            } else {
                manager.data.mExportFileName.bytes_vec()
            })
        }),
        O::ConditionName
        | O::ConditionText
        | O::ConditionChatText
        | O::EffectName
        | O::EffectText
        | O::EffectMessage
        | O::EffectNewName
        | O::EffectFileName
        | O::EffectDescription
        | O::ObjectName
        | O::AreaName
        | O::AreaText => owner.inspect(std::panic::Location::caller(), |world| {
            let row = world.scenario().element(ScenarioElementId::from_raw(p as u64)?)?;
            let text = match op {
                O::ConditionName => &row.as_condition()?.mName,
                O::ConditionText => &row.as_condition()?.mText,
                O::ConditionChatText => &row.as_condition()?.mChatText,
                O::EffectName => &row.as_effect()?.mName,
                O::EffectText => &row.as_effect()?.mText,
                O::EffectMessage => &row.as_effect()?.mMessage,
                O::EffectNewName => &row.as_effect()?.mNewName,
                O::EffectFileName => &row.as_effect()?.mFileName,
                O::EffectDescription => &row.as_effect()?.mDescription,
                O::ObjectName => &row.as_object()?.mName,
                O::AreaName => &row.as_area()?.mName,
                _ => &row.as_area()?.mText,
            };
            Some(text.bytes_vec())
        }),
        _ => None,
    }
}

/// An operation with integer arguments.
pub fn h(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: &[i64]) -> i64 {
    call(owner, op, p, a, &[], None)
}

/// An operation with integer and float arguments.
pub fn hf(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: &[i64], f: &[f32]) -> i64 {
    call(owner, op, p, a, f, None)
}

/// An operation with a text.
pub fn hs(owner: &crate::sim_world::WorldCell, op: O, p: usize, s: &str) -> i64 {
    call(owner, op, p, &[], &[], Some(s.as_bytes()))
}

/// An operation with integer arguments and a text.
pub fn hsa(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: &[i64], s: &str) -> i64 {
    call(owner, op, p, a, &[], Some(s.as_bytes()))
}

/// A text the object holds (its bytes).
pub fn htb_s(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: i64, s: Option<&str>) -> Vec<u8> {
    scenario_text(owner, op, p, a)
        .or_else(|| crate::test_fixture::sed_direct_text(owner, op, p, a, s))
        .unwrap_or_default()
}

/// A text the object holds (its bytes).
pub fn htb(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: i64) -> Vec<u8> {
    htb_s(owner, op, p, a, None)
}

/// A text the object holds.
pub fn ht(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: i64) -> String {
    String::from_utf8_lossy(&htb(owner, op, p, a)).into_owned()
}

/// A text the host makes of `s`.
pub fn hts(owner: &crate::sim_world::WorldCell, op: O, p: usize, a: i64, s: &str) -> String {
    String::from_utf8_lossy(&htb_s(owner, op, p, a, Some(s))).into_owned()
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
pub(crate) fn tech_filter(word: &str) -> Option<crate::screens::editor_players::TechFilter> {
    use crate::screens::editor_players::TechFilter;
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_filter_at(strtoul_0(n)),
        None => TechFilter::from_id(strtoul_0(word)),
    }
}

pub(crate) fn tech_side(word: &str) -> Option<crate::screens::editor_players::tech::Side> {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_side_at(strtoul_0(n)),
        None => crate::screens::editor_players::tech::Side::from_id(strtoul_0(word)),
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
            crate::screens::editor_players::DiplomacyGrid::position(id).map(|_| id)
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
    use crate::screens::editor_form::{PLAYER_ID, PLAYER_INDEX};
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

pub(crate) fn player_check(word: &str) -> Option<crate::screens::editor_players::PlayerCheck> {
    crate::screens::editor_players::PlayerCheck::by_id(player_row_id(word)?)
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

pub(crate) fn tech_arrow(word: &str) -> Option<crate::screens::editor_players::TechArrow> {
    use crate::screens::editor_players::TechArrow;
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tech_arrow_at(strtoul_0(n)),
        None => TechArrow::from_id(strtoul_0(word)),
    }
}

pub(crate) fn player_page(word: &str) -> Option<crate::screens::editor_players::PlayerPage> {
    use crate::screens::editor_players::PlayerPage;
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => editor_snapshot().player_headings.tab_at(strtoul_0(n)),
        None => PlayerPage::from_id(strtoul_0(word)),
    }
}

pub(crate) fn toolbar_row(word: &str) -> Option<crate::screens::editor_form::ToolbarRow> {
    use crate::screens::editor_form::{ToolbarRow, TOOLBAR_ROWS};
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

pub(crate) fn unit_filter(word: &str) -> Option<crate::screens::editor_unit::UnitFilter> {
    use crate::screens::editor_unit::UnitFilter;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().unit_start?;
    match word.strip_prefix('%') {
        Some(n) => UnitFilter::at(first, strtoul_0(n)),
        None => UnitFilter::from_id(strtoul_0(word)),
    }
}

pub(crate) fn unit_palette(word: &str) -> Option<crate::screens::editor_unit::UnitPalette> {
    use crate::screens::editor_unit::UnitPalette;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().unit_start?;
    match word.strip_prefix('%') {
        Some(n) => UnitPalette::at(first, strtoul_0(n)),
        None => UnitPalette::from_id(strtoul_0(word)),
    }
}

pub(crate) fn terrain_row(word: &str) -> Option<crate::screens::editor_terrain::TerrainRow> {
    use crate::screens::editor_terrain::TerrainRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().terrain_start?;
    match word.strip_prefix('%') {
        Some(n) => TerrainRow::at(first, strtoul_0(n)),
        None => TerrainRow::from_id(strtoul_0(word)),
    }
}
pub(crate) fn map_row(word: &str) -> Option<crate::screens::editor_map::MapRow> {
    use crate::screens::editor_map::MapRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().map_start?;
    match word.strip_prefix('%') {
        Some(n) => MapRow::at(first, strtoul_0(n)),
        None => MapRow::from_id(strtoul_0(word)),
    }
}

pub(crate) fn elevation_row(word: &str) -> Option<crate::screens::editor_elevation::ElevationRow> {
    use crate::screens::editor_elevation::ElevationRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().elevation_start?;
    match word.strip_prefix('%') {
        Some(n) => ElevationRow::at(first, strtoul_0(n)),
        None => ElevationRow::from_id(strtoul_0(word)),
    }
}

/// Resolve script references to the logical brush rows without a toolkit handle.
pub(crate) fn brush_row(word: &str) -> Option<crate::screens::editor_brush::BrushRow> {
    use crate::screens::editor_brush::BrushRow;
    use ee_render::gx::cformat::strtoul_0;
    let first = editor_snapshot().brush_start?;
    match word.strip_prefix('%') {
        Some(n) => BrushRow::at(first, strtoul_0(n)),
        None => BrushRow::from_id(strtoul_0(word)),
    }
}

/// `TriggerCall`.
pub fn trigger_call(what: u32, a: u32) {
    ee_screens_sets_call(trigger_tab(), what, a, 0.0, 0.0, 0)
}

/// `TriggerSubOp`.
pub fn trigger_sub_op(k: u32, what: u32) -> u32 {
    ee_screens_sets_sub_op(trigger_tab(), k, what, 0, 0)
}

/// `TriggerSubSlot`.
pub fn trigger_sub_slot(k: u32, slot: i32) {
    ee_screens_sets_sub_call(trigger_tab(), k, slot, 0.0, 0.0)
}

/// `UnitCall`.
pub fn unit_call(what: u32) {
    ee_screens_seun_call(unit_tab(), what, 0, 0.0, 0.0, 0)
}

// ------------------------------------------------------------------------------------------------ the actions

/// `new EESEARust(kind, object, a...)` (an EEAction*).
pub fn sea_new(owner: &crate::sim_world::WorldCell, kind: u32, object: usize, a: &[i32]) -> usize {
    let mut v = [kind as i64, 0, 0, 0, 0];
    for (k, x) in a.iter().enumerate() {
        v[k + 1] = *x as i64;
    }
    h(owner, O::SeaNew, object, &v) as usize
}

/// An EESEARust action handle (passed to `ee_screens_sew_*` which reads its typed `mAction`).
pub fn sea_action(action: usize) -> usize {
    action
}

/// `gUserInterface->PostAction`.
pub fn post_action(owner: &crate::sim_world::WorldCell, action: usize) {
    h(owner, O::PostAction, action, &[]);
}

/// An action's `Dereference`.
pub fn deref(action: usize) {
    gc::game_actions_cpp_host::release(action);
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
pub fn sm() -> usize {
    gc::records::g_fields().mScenarioManager as usize
}

/// The scenario manager's name list `which` (GetNames).
pub fn sm_names(owner: &crate::sim_world::WorldCell, which: ee_sim::scenario::lists::NameList) -> Vec<String> {
    #[cfg(test)]
    {
        let _ = (owner, which);
        Vec::new()
    }
    #[cfg(not(test))]
    {
        use ee_sim::scenario::lists::names_in;
        let mid = ee_sim::ids::ScenarioManagerId::from_raw(sm() as u64).expect("live manager");
        let names = owner.update(std::panic::Location::caller(), |world| names_in(world.scenario_mut(), mid, which));
        names.iter().map(|n| String::from_utf8_lossy(n).into_owned()).collect()
    }
}

// ------------------------------------------------------------------------------------------------ the files

/// A file spec in the startup directory's `dir` (its volume and directory set).
pub fn spec_in(owner: &crate::sim_world::WorldCell, dir: &str) -> usize {
    let spec = h(owner, O::SpecNew, 0, &[]) as usize;
    gc::h(gc::O::FileSpecSetVolumeStartup, spec, &[]);
    hs(owner, O::SpecSetDirectoryStartup, spec, dir);
    spec
}

/// data\Scenarios\`name`.
pub fn scenario_spec(owner: &crate::sim_world::WorldCell, name: &str) -> usize {
    let spec = spec_in(owner, "data\\Scenarios\\");
    hs(owner, O::SpecSetFile, spec, name);
    spec
}

/// The trigger text file `index` (data\Scenarios\smtext<index>.lcl).
pub fn text_spec(owner: &crate::sim_world::WorldCell, index: i64) -> usize {
    scenario_spec(owner, &format!("smtext{index}.lcl"))
}

/// Read the text-mode stream through the file object that owns it.
pub fn spec_text(spec: usize) -> Vec<u8> {
    if spec == 0 {
        return Vec::new();
    }
    ee_base::fs::FileHandle::from_raw(spec).with(|file| match file.as_file_mut() {
        ee_base::fs::spec::FsFileMut::Spec(s) => s.read_stream(),
        ee_base::fs::spec::FsFileMut::Mem(_) => Vec::new(),
    })
}

/// `fputs` to an FOpen'ed spec.
pub fn spec_puts(spec: usize, text: &[u8]) {
    if spec == 0 {
        return;
    }
    let first = text.split(|&b| b == 0).next().unwrap_or_default();
    ee_base::fs::FileHandle::from_raw(spec).try_with(|f| f.spec_mut().write_stream(first));
}

/// A memory file's position.
pub fn mem_position(file: usize) -> i32 {
    let mut n: i32 = 0;
    ee_base::fs::FileHandle::from_raw(file).position(&mut n);
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        assert!(spec_text(0).is_empty());
        let r = ee_base::math::types::GeRectangle { bottom: 4.0, left: 1.0, right: 3.0, top: 2.0 };
        assert_eq!(rect(r), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(num(u32::MAX), "-1");
        assert_eq!(c_text(b"a\0b").as_bytes(), b"ab");
    }
}
