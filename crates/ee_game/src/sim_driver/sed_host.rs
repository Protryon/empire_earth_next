//! TEST ONLY: what the scripted scenario editor ([`super::sed_steps`], [`super::sed_digest`]) asks of the game's C++
//! objects: one host operation per C++ call or member. Those whose C++ forwarded to Rust or read a Rust record are
//! answered here ([`direct`]: the toolkit's Rust objects by their C++ pointers, the records, the Rust bodies); the
//! rest are the C++ host's (EETestFixture.cpp `ee_simcpp_sed`, `ee_simcpp_sed_text`: a one-statement case each; was
//! EESimEditor.cpp). Also the step's run on the UI thread ([`super::sed_run`]) and the editor's Rust objects
//! (ee_screens) called directly.

use crate::gamecpp as gc;
use std::ffi::{c_void, CStr, CString};

/// The host operations (`p` the object, `a` and `f` the integer and float arguments, `s` a text). A pointer is
/// answered as an integer (a control as its `UIControl*`, an action as its `EEAction*`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeSimDriverSed {
    // the editor form
    /// `mRust`
    FormRust = 1,
    ControlById,
    FormControl,
    FormControlCount,
    FormGroupCount,
    FormGroup,
    SelectedUnit,
    SelectedUnitId,
    TriggerStoring = Self::SelectedUnitId as u32 + 2,
    GroupIsEnabled,
    GroupEntityCount,
    GroupEntity,
    // the controls
    ShellOp,
    ShellOf,
    DisplayMode,
    ControlId,
    ControlIndex,
    ControlType,
    ControlRect,
    ControlBgColor,
    ControlBgOpacity,
    ControlBorder,
    ControlStringTableId,
    ProcessEvent,
    IsRadio,
    IsCheck,
    IsButton,
    IsCombo,
    IsList,
    IsEdit,
    IsSlider,
    IsTextLabel,
    RadioIsChecked,
    RadioTextLabel,
    RadioCheck,
    CheckIsChecked,
    CheckTextLabel,
    CheckSetChecked,
    ButtonGeText = Self::CheckSetChecked as u32 + 2,
    ButtonUp,
    ComboList,
    ComboSelection,
    ComboSetSelection,
    ComboTextBoxType,
    ComboTextLabel,
    ComboChange,
    ListLineCount = Self::ComboChange as u32 + 2,
    ListData,
    ListSelection,
    ListChangeSelection,
    ListCopyData,
    ListGeText,
    EditGeText,
    EditLineCount,
    EditText,
    EditSetText,
    EditSetNumber,
    EditEnter,
    SliderValue,
    SliderMax,
    SliderSetValue,
    LabelGeText,
    LabelLineCount,
    LabelText,
    TextFgColor,
    TextIsTransparent,
    TextFont,
    TextText,
    FontHeight,
    // The terrain palette and its bitmap are read from the model. Preserve subsequent operation IDs.
    AlignmentHas = Self::FontHeight as u32 + 15,
    AlignmentGet,
    BrushRect,
    BrushHighlight,
    BrushCentered,
    BrushSize,
    EdgeScrollEdges = Self::BrushSize as u32 + 2,
    LoadThreadPostDone,
    LoadThreadWaitDone,
    LoadThreadClearDone,
    /// `&mBuildWall`, `&mBuildGate` (an EESEUnit)
    UnitBuildWall,
    UnitBuildGate,
    // the actions and messages
    SeaNew,
    PaintNew,
    PaintSetArea,
    PostAction,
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
    MapTile,
    MapGetTile,
    TerrainColorType,
    ViewportRect,
    OptionsPlayerColor,
    OptionsPlayerB36,
    PlayerName,
    PlayerCivilizationFile,
    PlayerResourceCap,
    PlayerEnemy,
    NodeUnitPlayer,
    // the ghosts
    GhostsChanged,
    GhostCount,
    GhostAt,
    GhostCreate,
    GhostUnitType,
    GhostTileSize,
    GhostSetFarmSlot,
    GhostSetPosition,
    GhostSetTransformation,
    GhostFillSquare,
    GhostLocationToTile,
    // the scenario manager
    SmTimedCount,
    SmTimedEffect,
    SmTimedTime,
    SmGetNames,
    SmFindCondition,
    SmFindEffect,
    SmFindObject,
    SmObjectIndex,
    SmGetTrigger,
    SmGetObject,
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
    TriggerName,
    TriggerText,
    TriggerConditionCount,
    TriggerConditionAt,
    TriggerEffectCount,
    TriggerEffectAt,
    TriggerGetConditionCount,
    TriggerGetConditionAt,
    TriggerGetEffectCount,
    TriggerGetEffectAt,
    TriggerSetIsOn,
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
    AreaRect,
    AreaHasAnchor,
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
    SpecWrite,
    SpecGets,
    SpecPuts,
    MemNew,
    MemFree,
    MemLoad,
    MemLength,
    ChunkNew,
    ChunkFree,
    ChunkSavePersistent,
    ChunkSaveToFile,
    ChunkLoadFromFile,
    // the civilization builder (sed_civ.rs)
    UiFormById,
    UiFormControlById,
    UiFormShellOf,
    UiFormTypeName,
    UiFormCount,
    UiFormStacked,
    UiPop,
    IsCivList,
    CivListReset,
    CivListTabbedTo,
    CivListCopyData,
    ControlTabable,
    ListAutoSelect,
    ListHasSelection,
    ListSelectionIndex,
    ListCopiedHasSelection,
    ListDrawCount,
    ListDataEquals,
    ProcessEventOn,
    CivEdit,
    CivTimer,
    CivBlink,
    EditorCivilization,
    CivSave,
    WideNew,
    WideText,
    // the steps' action and end (sed_run.rs)
    C12ActionNew,
    C12DoneNew,
    C12Dereference,
}

use EeSimDriverSed as O;

/// `kControlTriggerRangeChanged`, `kControlTriggerSelectionChanged`, `kControlTriggerButtonUp` (lle/UIControl.h).
pub(crate) const TRIGGER_RANGE_CHANGED: u32 = 0x3e8;
pub(crate) const TRIGGER_SELECTION_CHANGED: u32 = 0x3eb;
pub(crate) const TRIGGER_BUTTON_UP: u32 = 0x3f0;

/// cbindgen:ignore
mod sys {
    pub(crate) use ee_sim::units::ghost_body::game::ee_units_ghost_body;
}

// the editor's Rust objects (ee_screens; their declarations with plain pointers)
pub use screens_sys::*;

/// Direct Rust wrappers into `crate::screens::*` and `crate::rts::world` (replaces the old `extern "C"` block).
#[allow(clippy::too_many_arguments, clippy::missing_safety_doc)]
mod screens_sys {
    #[cfg(not(test))]
    use core::ffi::c_void;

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

    macro_rules! fwd_unsafe {
        ($body:expr) => {
            fwd!(unsafe { $body })
        };
    }

    pub fn ee_screens_segr_tab(g: usize) -> usize {
        let _ = g;
        fwd!(crate::screens::editor_groups_ffi::ee_screens_segr_tab(g as *const _) as usize)
    }
    pub fn ee_screens_segr_parts(g: usize) -> usize {
        let _ = g;
        fwd!(crate::screens::editor_groups_ffi::ee_screens_segr_parts(g as *const _) as usize)
    }
    pub fn ee_screens_segr_call(g: usize, slot: i32, x: f32, y: f32, p: usize) {
        let _ = (g, slot, x, y, p);
        fwd!(crate::screens::editor_groups_ffi::ee_screens_segr_call(g as *const _, slot, x, y, p as *mut c_void))
    }
    pub fn ee_screens_sets_call(tab: usize, what: u32, a: u32, x: f32, y: f32, p: usize) {
        let _ = (tab, what, a, x, y, p);
        fwd_unsafe!(crate::screens::editor_tscreen_ffi::ee_screens_sets_call(
            tab as *const _,
            what,
            a,
            x,
            y,
            p as *mut c_void
        ))
    }
    pub fn ee_screens_sets_sub(tab: usize, k: u32, selection: Option<&mut i32>, has: Option<&mut bool>) -> usize {
        let _ = (tab, k, &selection, &has);
        fwd_unsafe!({
            let sel_p = selection.map_or(std::ptr::null_mut(), core::ptr::from_mut);
            let has_p = has.map_or(std::ptr::null_mut(), core::ptr::from_mut);
            crate::screens::editor_tscreen_ffi::ee_screens_sets_sub(tab as *const _, k, sel_p, has_p) as usize
        })
    }
    pub fn ee_screens_sets_sub_op(tab: usize, k: u32, what: u32, a: u32, b: u32) -> u32 {
        let _ = (tab, k, what, a, b);
        fwd_unsafe!(crate::screens::editor_tscreen_ffi::ee_screens_sets_sub_op(tab as *const _, k, what, a, b))
    }
    pub fn ee_screens_sets_sub_call(tab: usize, k: u32, slot: i32, x: f32, y: f32) {
        let _ = (tab, k, slot, x, y);
        fwd_unsafe!(crate::screens::editor_tscreen_ffi::ee_screens_sets_sub_call(tab as *const _, k, slot, x, y))
    }
    pub fn ee_screens_seun_call(tab: usize, what: u32, a: i32, x: f32, y: f32, p: usize) {
        let _ = (tab, what, a, x, y, p);
        fwd_unsafe!(crate::screens::editor_unit_ffi::ee_screens_seun_call(
            tab as *const _,
            what,
            a,
            x,
            y,
            p as *mut c_void
        ))
    }
    pub fn ee_screens_seun_get(tab: usize, what: u32) -> i32 {
        let _ = (tab, what);
        fwd_unsafe!(crate::screens::editor_unit_ffi::ee_screens_seun_get(tab as *const _, what))
    }
    pub fn ee_screens_seun_angle(tab: usize) -> f32 {
        let _ = tab;
        fwd_unsafe!(crate::screens::editor_unit_ffi::ee_screens_seun_angle(tab as *const _))
    }
    pub fn ee_screens_seun_set_under_mouse(tab: usize, unit: i32) {
        let _ = (tab, unit);
        fwd_unsafe!(crate::screens::editor_unit_ffi::ee_screens_seun_set_under_mouse(tab as *const _, unit))
    }
    pub fn ee_screens_secd_handle(screen: usize) -> usize {
        let _ = screen;
        fwd_unsafe!(crate::screens::editor_subscreens_ffi::ee_screens_secd_handle(screen as *const _) as usize)
    }
    pub fn ee_screens_sefx_handle(screen: usize) -> usize {
        let _ = screen;
        fwd_unsafe!(crate::screens::editor_subscreens_ffi::ee_screens_sefx_handle(screen as *const _) as usize)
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
        let f: &crate::screens::game_actions::EeScreensGaFields =
            crate::gamecpp::records::at_head_mut(crate::screens::editor_seax::ga_fields(action) as usize, 0);
        f.mAction.clone()
    }
    pub fn ee_screens_sew_area_corner(action: usize, x: i32, y: i32) {
        let _ = (action, x, y);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_area_corner(&a, x, y);
        })
    }
    pub fn ee_screens_sew_place_push(action: usize, player: i32, unit_type: i32, t: &[[f32; 4]; 4], animation: i32) {
        let _ = (action, player, unit_type, t, animation);
        fwd_unsafe!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_place_push(
                &a,
                player,
                unit_type,
                t.as_ptr().cast(),
                animation,
            );
        })
    }
    pub fn ee_screens_sew_rotate(action: usize, yaw: f32) {
        let _ = (action, yaw);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_rotate(&a, yaw);
        })
    }
    pub fn ee_screens_sew_pick_up(action: usize, id: u32) {
        let _ = (action, id);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_pick_up(&a, id);
        })
    }
    pub fn ee_screens_sew_put_down(action: usize) {
        let _ = action;
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_put_down(&a);
        })
    }
    pub fn ee_screens_sew_wall(action: usize, x0: f32, y0: f32, x1: f32, y1: f32, player: i32, technology: i32) {
        let _ = (action, x0, y0, x1, y1, player, technology);
        fwd!(if let Some(a) = sew_ref(action) {
            crate::screens::editor_whole_ffi::ee_screens_sew_wall(&a, x0, y0, x1, y1, player, technology);
        })
    }
    pub fn ee_screens_sew_gate(action: usize, x: i32, y: i32, player: i32, technology: i32, direction: i32) -> u8 {
        let _ = (action, x, y, player, technology, direction);
        fwd!(sew_ref(action).map_or(0, |a| {
            crate::screens::editor_whole_ffi::ee_screens_sew_gate(&a, x, y, player, technology, direction)
        }))
    }
    pub fn ee_screens_sew_place_unit(action: usize, player: i32) -> u8 {
        let _ = (action, player);
        fwd!(sew_ref(action).map_or(0, |a| crate::screens::editor_whole_ffi::ee_screens_sew_place_unit(&a, player)))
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
        fwd_unsafe!({
            let ptr = if out.is_empty() { std::ptr::null_mut() } else { out.as_mut_ptr() };
            crate::screens::civ_whole_ffi::ee_screens_cb_civilization_name(ptr, out.len())
        })
    }
    pub fn ee_screens_cb_last_file(out: &mut [u8]) -> usize {
        let _ = &out;
        fwd_unsafe!({
            let ptr = if out.is_empty() { std::ptr::null_mut() } else { out.as_mut_ptr() };
            crate::screens::civ_whole_ffi::ee_screens_cb_last_file(ptr, out.len())
        })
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

    /// One of the live editor form's handles.
    pub fn slot(s: u32) -> usize {
        let _ = s;
        fwd!(crate::screens::editor_form_ffi::editor_handle(s))
    }

    pub fn ee_screens_sefm_selected(form: usize, index: isize) -> u32 {
        let _ = (form, index);
        fwd_unsafe!(crate::screens::editor_form_ffi::ee_screens_sefm_selected(form as *const _, index))
    }
    pub fn ee_screens_sefm_call(form: usize, args: (u32, i32, usize), r: Option<&[f32; 4]>) -> i32 {
        let _ = (form, args, r);
        fwd_unsafe!(crate::screens::editor_form_ffi::ee_screens_sefm_call(
            form as *const _,
            args.0,
            args.1,
            args.2 as *mut c_void,
            r.map_or(std::ptr::null(), |r| r.as_ptr()),
        ))
    }
    pub fn ee_screens_wall_build(wall: usize) {
        let _ = wall;
        fwd_unsafe!(crate::screens::placement_ffi::ee_screens_wall_build(wall as *mut _))
    }
    pub fn ee_screens_wall_cancel(wall: usize) {
        let _ = wall;
        fwd_unsafe!(crate::screens::placement_ffi::ee_screens_wall_cancel(wall as *mut _))
    }
    pub fn ee_screens_gate_build(gate: usize, x: f32, y: f32, direction: i32) {
        let _ = (gate, x, y, direction);
        fwd_unsafe!(crate::screens::placement_ffi::ee_screens_gate_build(gate as *mut _, x, y, direction))
    }
    pub fn ee_screens_gate_cancel(gate: usize) {
        let _ = gate;
        fwd_unsafe!(crate::screens::placement_ffi::ee_screens_gate_cancel(gate as *mut _))
    }
    pub fn ee_rts_world_flush_queued_placements(world: usize) {
        let _ = world;
        fwd!(crate::rts::world::ffi::ee_rts_world_flush_queued_placements(world as *mut c_void))
    }
}

fn c_text(text: &[u8]) -> CString {
    CString::new(text.iter().copied().filter(|&b| b != 0).collect::<Vec<u8>>()).expect("no NUL")
}

fn call(op: O, p: usize, a: &[i64], f: &[f32], s: Option<&[u8]>) -> i64 {
    let mut ai = [0i64; 6];
    ai[..a.len()].copy_from_slice(a);
    let mut fi = [0f32; 4];
    fi[..f.len()].copy_from_slice(f);
    if let Some(r) = direct(op, p, &ai, &fi, s) {
        return r;
    }
    let text = s.map(c_text);
    scenario(op, p, &ai, &fi, text.as_deref()).unwrap_or(0)
}

/// The operations whose C++ was a forwarder to Rust or a read of a member in a Rust record: answered here with the
/// same call the C++ made (`None`: the C++ host's, EETestFixture.cpp). The pattern of sim_ops.rs' `direct`.
fn direct(op: O, p: usize, a: &[i64; 6], f: &[f32; 4], s: Option<&[u8]>) -> Option<i64> {
    use ee_sim::scenario::entry as en;
    use ee_ui::buttonobj::EeUiButtonCall as B;
    use ee_ui::direct as ui;
    use ee_ui::formobj::EeUiFormCall as F;
    use ee_ui::groupobj::EeUiEntityGroupCall as G;
    use ee_ui::managerobj::EeUiManagerCall as M;
    let _ = f;
    let cpp = p as *mut c_void;
    let null = std::ptr::null_mut::<c_void>();
    let field = |read: fn(&ee_ui::controlobj::EeUiControlFields) -> i64| ui::with_fields(cpp, |r| read(r)).unwrap_or(0);
    let button = |call: B, x: isize| ui::button_call(cpp, call, x, 0).unwrap_or(0) as i64;
    let r = match op {
        // the editor form and its groups (ee_ui formobj.rs, groupobj.rs: the form is its UIForm base)
        O::ControlById | O::UiFormControlById => ui::form_call(cpp, F::ControlById, a[0] as u32 as isize, 0) as i64,
        O::FormControl => ui::control(cpp, a[0] as u32) as i64,
        O::FormControlCount => ui::form_call(cpp, F::ControlCount, 0, 0) as u32 as i64,
        O::FormGroupCount => ui::form_call(cpp, F::ControlGroupCount, 0, 0) as u32 as i64,
        O::FormGroup => ui::form_call(cpp, F::EntityGroup, a[0] as u32 as isize, 0) as i64,
        O::GroupIsEnabled => i64::from(ui::group_call(cpp, G::IsEnabled, 0) != 0),
        O::GroupEntityCount => ui::group_call(cpp, G::Count, 0) as u32 as i64,
        O::GroupEntity => ui::group_call(cpp, G::Entity, a[0] as u32 as isize) as i64,
        // the controls' records (UIControl's inline getters)
        O::DisplayMode => field(|r| r.mDisplayMode as i64),
        O::ControlId => field(|r| r.mId as i64),
        O::ControlIndex => field(|r| r.mIndex as i64),
        O::ControlBorder => field(|r| r.mBorderThickness as i64),
        O::ControlStringTableId => field(|r| r.mStringTableID as i64),
        O::ControlRect => field(|r| std::ptr::addr_of!(r.mRectangle) as i64),
        // the kind tests (dynamic_cast, by the control's Rust object)
        O::IsRadio => i64::from(ui::is_radio(cpp)),
        O::IsButton => i64::from(ui::is(ui::Kind::Button, cpp)),
        O::IsCheck => i64::from(ui::control_is(cpp, ee_ui::controlobj::EeUiControlKind::CheckBox)),
        O::IsList => i64::from(ui::control_is(cpp, ee_ui::controlobj::EeUiControlKind::LBString)),
        O::IsCivList => i64::from(ui::control_is(cpp, ee_ui::controlobj::EeUiControlKind::CivList)),
        O::IsCombo => i64::from(ui::is(ui::Kind::Combo, cpp)),
        O::IsEdit => i64::from(ui::is(ui::Kind::Edit, cpp)),
        O::IsSlider => i64::from(ui::is(ui::Kind::Slider, cpp)),
        O::IsTextLabel => i64::from(ui::is(ui::Kind::Label, cpp)),
        // the buttons, check boxes and radio buttons (ee_ui buttonobj.rs)
        O::RadioIsChecked => i64::from(button(B::RadioIsChecked, 0) != 0),
        O::RadioTextLabel | O::CheckTextLabel => button(B::TextLabel, 0),
        O::CheckIsChecked => i64::from(button(B::CheckIsChecked, 0) != 0),
        O::CheckSetChecked => {
            button(B::CheckSetChecked, (a[0] != 0) as isize);
            0
        }

        O::ButtonGeText => button(B::Text, 0),
        // the combo boxes, lists, edit boxes, sliders and labels
        O::ComboList => ui::combo_list(cpp) as i64,
        O::ComboSelection | O::ListSelection => {
            // SAFETY: live combo/list box and caller's out number
            unsafe {
                if op == O::ComboSelection {
                    ui::combo_current_selection(cpp, a[0] as *mut u32) as i64
                } else if let Some(l) = ui::list(cpp) {
                    ee_ui::listobj::ee_ui_list_current_selection(&l, a[0] as *mut u32) as i64
                } else {
                    0xd
                }
            }
        }
        O::ComboSetSelection => {
            ui::combo_call(cpp, ee_ui::comboobj::EeUiComboCall::SetCurrentSelection, a[0] as u32 as isize, 0);
            0
        }
        O::ComboTextBoxType => {
            ui::combo_call(cpp, ee_ui::comboobj::EeUiComboCall::TextBoxType, 0, 0).unwrap_or(0) as u32 as i64
        }
        O::ListLineCount => ui::list_op(cpp, ee_ui::obj::EeUiOp::ListLineCount, 0, 0, 0).map_or(0, |r| r.0) as i64,
        O::ListChangeSelection => {
            let (i, fire, scroll) = (a[0] as u32 as isize, (a[1] != 0) as isize, (a[2] != 0) as isize);
            ui::list_op(cpp, ee_ui::obj::EeUiOp::ListChangeSelection, i, fire, scroll);
            0
        }
        O::ListHasSelection => {
            i64::from(ui::list_call(cpp, ee_ui::listobj::EeUiListCall::HasSelection, 0, 0).unwrap_or(0) != 0)
        }
        O::EditGeText => ui::edit_call(cpp, ee_ui::editobj::EeUiEditCall::Text, 0, 0).unwrap_or(0) as i64,
        O::EditLineCount => {
            ui::edit_call(cpp, ee_ui::editobj::EeUiEditCall::LineCount, 0, 0).unwrap_or(0) as u32 as i64
        }
        O::SliderValue | O::SliderMax => {
            use ee_ui::sliderobj::EeUiSliderCall as S;
            let call = if op == O::SliderValue { S::CurrentRangeValue } else { S::MaxRange };
            ui::slider_call(cpp, call, 0, 0).unwrap_or(0) as i32 as i64
        }
        O::SliderSetValue => {
            let v = a[0] as i32 as isize;
            ui::slider_call(cpp, ee_ui::sliderobj::EeUiSliderCall::SetCurrentRangeValue, v, 0);
            0
        }
        O::LabelGeText => ui::label_call(cpp, ee_ui::labelobj::EeUiLabelCall::Text, 0, 0).unwrap_or(0) as i64,
        O::LabelLineCount => {
            ui::label_call(cpp, ee_ui::labelobj::EeUiLabelCall::LineCount, 0, 0).unwrap_or(0) as u32 as i64
        }
        // the UI manager (the game's: gUIManager)
        O::UiFormById => ui::form_by_id(ui::manager_of(null), a[0] as u32) as i64,
        O::UiFormCount => ui::manager_call(ui::manager_of(null), M::FormCount, 0, 0, 0) as u32 as i64,
        O::UiFormStacked => ui::manager_call(ui::manager_of(null), M::StackedForm, a[0] as u32 as isize, 0, 0) as i64,
        O::UiPop => {
            ui::manager_call(ui::manager_of(null), M::Pop, 0, 0, 0);
            0
        }
        // the world, the ghosts, the brush (the Rust bodies the C++ forwarded to)
        O::WorldMap => gc::map::world_map() as i64,
        O::NodeUnitPlayer => gc::records::unit_player(p) as i64,
        O::GhostCount => ee_sim::app::ghosts::ee_app_ghost_count() as u32 as i64,
        // the ghost crosses the answer as its id (`to_raw`, 0 past the end)
        O::GhostAt => ee_sim::app::ghosts::at(a[0] as usize).map_or(0, |g| g.to_raw() as i64),
        O::GhostFillSquare => {
            sys::ee_units_ghost_body(GHOST_DO_FILL_SQUARE, (cpp as usize as u64, 0), None);
            0
        }
        // the scenario manager's lists and texts (ee_sim scenario entry.rs)
        O::SmGetNames => 0,
        O::SmObjectIndex => {
            let objects = ee_sim::scenario::lists::EE_SCENARIO_LIST_OBJECTS;
            en::ee_scenario_en_list(cpp, en::EE_SCENARIO_LS_INDEX_OF, objects, 0, 0, a[0] as *mut c_void) as i32 as i64
        }
        O::SmExportText => en::ee_scenario_en_text(cpp, a[0] as *mut c_void, true, 0, false) as i64,
        O::SmImportText => en::ee_scenario_en_text(cpp, a[0] as *mut c_void, false, a[1] as u32, a[2] != 0) as i64,
        O::SmAddPendingCopy => {
            en::ee_scenario_en_round(cpp, en::EE_SCENARIO_MN_ADD_PENDING, a[0] as *const c_void, 0, 0);
            0
        }
        O::SmSortList => {
            en::ee_scenario_en_list(cpp, en::EE_SCENARIO_LS_SORT, a[0] as u32, 0, 0, null);
            0
        }
        O::SmMoveEntry => {
            let (list, from, up) = (a[0] as u32, a[1] as u32 as i64, (a[2] != 0) as i64);
            en::ee_scenario_en_list(cpp, en::EE_SCENARIO_LS_MOVE, list, from, up, null);
            0
        }
        // the civilization builder (screens civ_whole_ffi.rs)
        #[cfg(not(test))]
        O::CivEdit => crate::screens::civ_whole_ffi::ee_screens_cb_edit_civilization() as i64,
        #[cfg(not(test))]
        O::CivBlink => crate::screens::civ_whole_ffi::ee_screens_cb_set_blinking(a[0] != 0) as i64,
        O::C12ActionNew => crate::won_glue::new_rust_simple_action(2, p) as i64,
        #[cfg(not(test))]
        O::AlignmentHas => i64::from(crate::screens::editor_hosts::seet_alignment_has(p)),
        #[cfg(not(test))]
        O::AlignmentGet => i64::from(crate::screens::editor_hosts::seet_alignment_get(p)),
        _ => return crate::test_fixture::sed_direct(op, p, a, f, s),
    };
    Some(r)
}

/// The scenario manager's and its elements' members (were EETestFixture.cpp cases; the manager's lists, data and
/// timed queue and the elements are Rust's): read and written on the records (`None`: not one of them).
fn scenario(op: O, p: usize, a: &[i64; 6], f: &[f32; 4], s: Option<&CStr>) -> Option<i64> {
    use ee_sim::ids::ScenarioElementId;
    use ee_sim::scenario::entry as en;
    use ee_sim::scenario::lists::*;
    use ee_sim::scenario::store;
    use ee_sim::wide_text::WideText;
    use ee_sim::world::unit_arrays::VecMember;
    let e = p as *mut c_void;
    let null = std::ptr::null_mut::<c_void>();
    let index = a[0] as usize;
    let elem_id = || ScenarioElementId::from_raw(p as u64).expect("live scenario element id");
    let bytes = || s.map_or(&[][..], CStr::to_bytes);
    // `*string = s` (`operator=(const char*)`)
    let set_text = |w: &mut WideText| w.assign_bytes(bytes());
    // `*string = UWideString(s)`
    let set_wide = |w: &mut WideText| w.assign_bytes(bytes());
    let mgr_id = || ee_sim::ids::ScenarioManagerId::from_raw(p as u64).expect("live manager id");
    let at = |list: u32| {
        store::with_manager(mgr_id(), |mgr| {
            mgr.lists.list(list).get(a[0] as u32 as usize).map_or(0, |id| id.to_raw() as i64)
        })
        .unwrap_or(0)
    };
    let find = |list: u32| en::ee_scenario_en_list(e, en::EE_SCENARIO_LS_FIND, list, a[0] as i32 as i64, 0, null);
    Some(match op {
        O::SmTimedCount => store::with_manager(mgr_id(), |mgr| mgr.timed.entries.len() as u32 as i64).unwrap_or(0),
        O::SmTimedEffect => {
            store::with_manager(mgr_id(), |mgr| mgr.timed.entries[a[0] as u32 as usize].mEffectIndex as i64)
                .unwrap_or(0)
        }
        O::SmTimedTime => {
            store::with_manager(mgr_id(), |mgr| mgr.timed.entries[a[0] as u32 as usize].mTime as i64).unwrap_or(0)
        }
        O::SmAddTimedEffect => {
            store::with_manager_mut(mgr_id(), |mgr| mgr.timed.add(a[0] as i32, a[1] as u32, false));
            0
        }
        O::SmFindCondition => find(EE_SCENARIO_LIST_CONDITIONS),
        O::SmFindEffect => find(EE_SCENARIO_LIST_EFFECTS),
        O::SmFindObject => find(EE_SCENARIO_LIST_OBJECTS),
        O::SmGetTrigger => at(EE_SCENARIO_LIST_TRIGGERS),
        O::SmGetObject => at(EE_SCENARIO_LIST_OBJECTS),
        O::SmGetArea => at(EE_SCENARIO_LIST_AREAS),
        O::SmClearImportErrors => {
            store::with_manager_mut(mgr_id(), |mgr| mgr.data.mImportErrors.clear());
            0
        }
        O::SmImportErrorCount => {
            store::with_manager(mgr_id(), |mgr| mgr.data.mImportErrors.items.len() as i64).unwrap_or(0)
        }
        O::SmNewEntry => {
            en::ee_scenario_en_list(e, en::EE_SCENARIO_LS_NEW, a[0] as u32, 0, 0, null);
            0
        }
        O::SmDeleteEntry => {
            let i = a[1] as u32 as i64;
            (en::ee_scenario_en_list(e, en::EE_SCENARIO_LS_DELETE, a[0] as u32, i, 0, null) != 0) as i64
        }
        O::SmDuplicateEntry => {
            let i = a[1] as u32 as i64;
            en::ee_scenario_en_list(e, en::EE_SCENARIO_LS_DUPLICATE, a[0] as u32, i, 0, null);
            0
        }
        O::TriggerConditionCount | O::TriggerGetConditionCount => {
            store::with_trigger(elem_id(), |tr| tr.mConditions.items.len() as i64).unwrap_or(0)
        }
        O::TriggerConditionAt | O::TriggerGetConditionAt => {
            store::with_trigger(elem_id(), |tr| tr.mConditions.items[index].to_raw() as i64).unwrap_or(0)
        }
        O::TriggerEffectCount | O::TriggerGetEffectCount => {
            store::with_trigger(elem_id(), |tr| tr.mEffects.items.len() as i64).unwrap_or(0)
        }
        O::TriggerEffectAt | O::TriggerGetEffectAt => {
            store::with_trigger(elem_id(), |tr| tr.mEffects.items[index].to_raw() as i64).unwrap_or(0)
        }
        O::TriggerSetIsOn => {
            store::with_trigger_mut(elem_id(), |tr| tr.mFields.mIsOn = a[0] != 0);
            0
        }
        O::TriggerSetIsLooping => {
            store::with_trigger_mut(elem_id(), |tr| tr.mFields.mIsLooping = a[0] != 0);
            0
        }
        O::TriggerSetConditionDuration => {
            store::with_trigger_mut(elem_id(), |tr| tr.mFields.mConditionDuration = a[0] as u32);
            0
        }
        O::TriggerSetName => {
            store::with_trigger_mut(elem_id(), |tr| set_wide(&mut tr.mName));
            0
        }
        O::TriggerSetText => {
            store::with_trigger_mut(elem_id(), |tr| set_wide(&mut tr.mText));
            0
        }
        O::ConditionSetChatText => {
            store::with_condition_mut(elem_id(), |c| set_text(&mut c.mChatText));
            0
        }
        O::EffectSetDescription => {
            store::with_effect_mut(elem_id(), |ef| set_text(&mut ef.mDescription));
            0
        }
        O::EffectSetMessage => {
            store::with_effect_mut(elem_id(), |ef| set_text(&mut ef.mMessage));
            0
        }
        O::EffectSetNewName => {
            store::with_effect_mut(elem_id(), |ef| set_text(&mut ef.mNewName));
            0
        }
        O::EffectObjectCount => store::with_effect(elem_id(), |ef| ef.mObjects.items.len() as i64).unwrap_or(0),
        O::EffectObjectAt => store::with_effect(elem_id(), |ef| ef.mObjects.items[index] as i64).unwrap_or(0),
        O::EffectClearObjects => {
            store::with_effect_mut(elem_id(), |ef| ef.mObjects.assign(&[]));
            0
        }
        O::EffectPushObject => {
            store::with_effect_mut(elem_id(), |ef| ef.mObjects.push(a[0] as u32));
            0
        }
        O::ObjectUnitCount => store::with_object(elem_id(), |ob| ob.mUnits.items.len() as i64).unwrap_or(0),
        O::ObjectUnitAt => store::with_object(elem_id(), |ob| ob.mUnits.items[index] as i64).unwrap_or(0),
        O::AreaSelectMode => store::with_area(elem_id(), |ar| ar.mFields.mSelectMode as i64).unwrap_or(0),
        O::AreaHasRectangle => store::with_area(elem_id(), |ar| ar.mFields.mHasRectangle as i64).unwrap_or(0),
        O::AreaRect => p as i64,
        O::AreaHasAnchor => store::with_area(elem_id(), |ar| ar.mFields.mHasAnchor as i64).unwrap_or(0),
        O::AreaAnchorX => store::with_area(elem_id(), |ar| ar.mFields.mAnchor.mX as i64).unwrap_or(0),
        O::AreaAnchorY => store::with_area(elem_id(), |ar| ar.mFields.mAnchor.mY as i64).unwrap_or(0),
        O::AreaSetRectangle => {
            en::ee_scenario_en_area_set_rectangle(e, f[0], f[1], f[2], f[3]);
            0
        }
        O::AreaSetAnchor => {
            en::ee_scenario_en_area_set_anchor(e, a[0] as i32, a[1] as i32);
            0
        }
        _ => return None,
    })
}

/// The scenario manager's and its elements' texts (were EETestFixture.cpp text cases), read on the records.
fn scenario_text(op: O, p: usize, a: i64) -> Option<Vec<u8>> {
    use ee_sim::ids::{ScenarioElementId, ScenarioManagerId};
    use ee_sim::scenario::store;
    match op {
        O::SmImportError => {
            return ScenarioManagerId::from_raw(p as u64)
                .and_then(|mid| store::with_manager(mid, |mgr| mgr.data.mImportErrors.items[a as usize].bytes_vec()));
        }
        O::SmExportFileName => {
            return ScenarioManagerId::from_raw(p as u64)
                .and_then(|mid| store::with_manager(mid, |mgr| mgr.data.mExportFileName.bytes_vec()));
        }
        _ => {}
    }
    let id = ScenarioElementId::from_raw(p as u64)?;
    match op {
        O::TriggerName => store::with_trigger(id, |t| t.mName.bytes_vec()),
        O::TriggerText => store::with_trigger(id, |t| t.mText.bytes_vec()),
        O::ConditionName => store::with_condition(id, |c| c.mName.bytes_vec()),
        O::ConditionText => store::with_condition(id, |c| c.mText.bytes_vec()),
        O::ConditionChatText => store::with_condition(id, |c| c.mChatText.bytes_vec()),
        O::EffectName => store::with_effect(id, |ef| ef.mName.bytes_vec()),
        O::EffectText => store::with_effect(id, |ef| ef.mText.bytes_vec()),
        O::EffectMessage => store::with_effect(id, |ef| ef.mMessage.bytes_vec()),
        O::EffectNewName => store::with_effect(id, |ef| ef.mNewName.bytes_vec()),
        O::EffectFileName => store::with_effect(id, |ef| ef.mFileName.bytes_vec()),
        O::EffectDescription => store::with_effect(id, |ef| ef.mDescription.bytes_vec()),
        O::ObjectName => store::with_object(id, |o| o.mName.bytes_vec()),
        O::AreaName => store::with_area(id, |ar| ar.mName.bytes_vec()),
        O::AreaText => store::with_area(id, |ar| ar.mText.bytes_vec()),
        _ => None,
    }
}

/// ee_sim ghost_body.rs' `EE_UNITS_GHOST_DO_FILL_SQUARE`.
const GHOST_DO_FILL_SQUARE: i32 = 1;

/// An operation with integer arguments.
pub fn h(op: O, p: usize, a: &[i64]) -> i64 {
    call(op, p, a, &[], None)
}

/// An operation with integer and float arguments.
pub fn hf(op: O, p: usize, a: &[i64], f: &[f32]) -> i64 {
    call(op, p, a, f, None)
}

/// An operation with a text.
pub fn hs(op: O, p: usize, s: &str) -> i64 {
    call(op, p, &[], &[], Some(s.as_bytes()))
}

/// An operation with integer arguments and a text.
pub fn hsa(op: O, p: usize, a: &[i64], s: &str) -> i64 {
    call(op, p, a, &[], Some(s.as_bytes()))
}

/// An operation with a text of bytes.
pub fn hsb(op: O, p: usize, s: &[u8]) -> i64 {
    call(op, p, &[], &[], Some(s))
}

/// A text the object holds (its bytes).
pub fn htb_s(op: O, p: usize, a: i64, s: Option<&str>) -> Vec<u8> {
    scenario_text(op, p, a).or_else(|| crate::test_fixture::sed_direct_text(op, p, a, s)).unwrap_or_default()
}

/// A text the object holds (its bytes).
pub fn htb(op: O, p: usize, a: i64) -> Vec<u8> {
    htb_s(op, p, a, None)
}

/// A text the object holds.
pub fn ht(op: O, p: usize, a: i64) -> String {
    String::from_utf8_lossy(&htb(op, p, a)).into_owned()
}

/// A text the host makes of `s`.
pub fn hts(op: O, p: usize, a: i64, s: &str) -> String {
    String::from_utf8_lossy(&htb_s(op, p, a, Some(s))).into_owned()
}

/// A float (a C++ float or double, widened).
pub fn hd(op: O, p: usize, a: i64) -> f64 {
    hdf(op, p, &[a], &[])
}

/// A float with float arguments.
pub fn hdf(op: O, p: usize, a: &[i64], f: &[f32]) -> f64 {
    let _ = (a, f);
    if op != O::ControlBgOpacity {
        return 0.0;
    }
    // UIControl::GetBgOpacity (the control's Rust record)
    let mut out = [0f32; 4];
    ee_ui::direct::control_call_f(p as *mut c_void, ee_ui::controlobj::EeUiControlCall::BgOpacity, 0, 0, &mut out);
    f64::from(out[0])
}

/// The C++'s `Num`: an unsigned long printed as a long.
pub fn num(v: u32) -> String {
    (v as i32).to_string()
}

/// A `GetCurrentSelection(out) == kErrorOK` query: the selection, or None.
pub fn sel(op: O, p: usize) -> Option<u32> {
    let mut v: u32 = 0;
    (h(op, p, &[&mut v as *mut u32 as i64]) == 0).then_some(v)
}

/// A GERectangle's sides at `addr` (left, top, right, bottom; its layout is bottom, left, right, top).
pub fn rect(addr: usize) -> [f32; 4] {
    // SAFETY: a live GERectangle (four floats)
    let r = *gc::records::at_head_mut::<[f32; 4]>(addr, 0);
    [r[1], r[3], r[2], r[0]]
}

/// A GEColor at `addr` (red, green, blue).
pub fn color(addr: usize) -> [f32; 3] {
    // SAFETY: a live GEColor (three floats)
    *gc::records::at_head_mut::<[f32; 3]>(addr, 0)
}

// ------------------------------------------------------------------------------------------------ the editor

/// The editor form (`gUIManager->GetScenarioEditorForm()`).
pub fn editor() -> usize {
    gc::editor_form()
}

/// The editor form `e`'s Rust record (`mRust`).
fn form(e: usize) -> *const c_void {
    h(O::FormRust, e, &[]) as usize as *const c_void
}

/// The form `e`'s selected unit count (`GetSelectedUnitCount`).
pub fn selected_count(e: usize) -> i64 {
    i64::from(ee_screens_sefm_selected(form(e) as usize, -1))
}

/// The form `e`'s call `what` (`EEUIFScenarioEditor::Call`: editor_form.rs EE_SCREENS_SEFM_*) with `a`, the object
/// `p` and the rectangle `r` (left, top, right, bottom).
pub fn form_call(e: usize, what: u32, a: i32, p: usize, r: Option<&[f32; 4]>) -> i32 {
    ee_screens_sefm_call(form(e) as usize, (what, a, p), r)
}

/// A tab group (`GetTabGroup`: kSlotGroup + the group).
pub fn tab_group(g: u32) -> usize {
    slot(12 + g)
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
/// An editor control by its id.
pub fn control_by_id(id: i64) -> usize {
    h(O::ControlById, editor(), &[id]) as usize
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

/// An editor control by its id (decimal or 0x), or "%N": the form's control N (ids repeat on the trigger screens).
pub fn editor_control(word: &str) -> usize {
    use ee_render::gx::cformat::strtoul_0;
    match word.strip_prefix('%') {
        Some(n) => h(O::FormControl, editor(), &[strtoul_0(n) as i64]) as usize,
        None => control_by_id(strtoul_0(word) as i64),
    }
}

/// A trigger tab sub-screen's Rust object (`GetTriggerSub`).
pub fn trigger_sub(k: u32) -> usize {
    ee_screens_sets_sub(trigger_tab(), k, None, None)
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

/// `EEUIShell::Op(control, op, a, b)`.
pub fn shell_op(control: usize, op: u32, a: i64, b: i64) -> i64 {
    h(O::ShellOp, control, &[op as i64, a, b])
}

/// A control's display mode.
pub fn display_mode(control: usize) -> u32 {
    h(O::DisplayMode, control, &[]) as u32
}

/// A string list's line count.
pub fn line_count(list: usize) -> u32 {
    h(O::ListLineCount, list, &[]) as u32
}

/// A control's trigger event (0: none).
pub fn trigger_event(control: usize, trigger: u32) -> usize {
    super::sim_ops::h(super::sim_ops::EeSimDriverSim::ControlTriggerEvent, control, &[trigger as i64]) as usize
}

/// An event processed by the editor form for `control`.
pub fn process_event(event: usize, control: usize) {
    h(O::ProcessEvent, event, &[control as i64]);
}

/// The trigger tab's condition screen's controls (EESETSConditionControls: 20 pointers).
#[repr(C)]
pub struct CondControls {
    pub labels: [usize; 5],
    pub combos: [usize; 3],
    pub scenario: [usize; 4],
    pub checks: [usize; 3],
    pub players: [usize; 2],
    pub radios: [usize; 2],
    pub slider: usize,
}

/// The effect screen's controls (EESETSEffectControls: 46 pointers).
#[repr(C)]
pub struct EffControls {
    pub labels: [usize; 13],
    pub edits: [usize; 2],
    pub edits2: [usize; 2],
    pub text_edit: usize,
    pub edit48: usize,
    pub combos: [usize; 4],
    pub effect_combos: [usize; 2],
    pub scenario: [usize; 4],
    pub players: [usize; 3],
    pub radios: [usize; 6],
    pub sliders: [usize; 4],
    pub checks: [usize; 2],
    pub lists: [usize; 2],
}

/// The condition screen's controls.
pub fn condition_controls() -> &'static CondControls {
    // SAFETY: the screen's shared controls (EESETSConditionControls, pointers only), alive while the editor is
    gc::records::at_head_mut::<CondControls>(ee_screens_secd_handle(trigger_sub(1)), 0)
}

/// The effect screen's controls.
pub fn effect_controls() -> &'static EffControls {
    // SAFETY: as condition_controls
    gc::records::at_head_mut::<EffControls>(ee_screens_sefx_handle(trigger_sub(2)), 0)
}

// ------------------------------------------------------------------------------------------------ the actions

/// `new EESEARust(kind, object, a...)` (an EEAction*).
pub fn sea_new(kind: u32, object: usize, a: &[i32]) -> usize {
    let mut v = [kind as i64, 0, 0, 0, 0];
    for (k, x) in a.iter().enumerate() {
        v[k + 1] = *x as i64;
    }
    h(O::SeaNew, object, &v) as usize
}

/// An EESEARust action handle (passed to `ee_screens_sew_*` which reads its typed `mAction`).
pub fn sea_action(action: usize) -> usize {
    action
}

/// `gUserInterface->PostAction`.
pub fn post_action(action: usize) {
    h(O::PostAction, action, &[]);
}

/// An action's `Dereference`.
pub fn deref(action: usize) {
    gc::release_counted(action);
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
pub fn sm_names(which: i64) -> Vec<String> {
    #[cfg(test)]
    {
        let _ = which;
        Vec::new()
    }
    #[cfg(not(test))]
    {
        let mut names: ee_sim::scenario::entry::EeScenarioNames = Vec::new();
        ee_sim::scenario::entry::ee_scenario_en_list_names(sm() as *mut c_void, which as u32, &mut names);
        names.iter().map(|n| String::from_utf8_lossy(n).into_owned()).collect()
    }
}

// ------------------------------------------------------------------------------------------------ the files

/// A file spec in the startup directory's `dir` (its volume and directory set).
pub fn spec_in(dir: &str) -> usize {
    let spec = h(O::SpecNew, 0, &[]) as usize;
    gc::h(gc::O::FileSpecSetVolumeStartup, spec, &[]);
    hs(O::SpecSetDirectoryStartup, spec, dir);
    spec
}

/// data\Scenarios\`name`.
pub fn scenario_spec(name: &str) -> usize {
    let spec = spec_in("data\\Scenarios\\");
    hs(O::SpecSetFile, spec, name);
    spec
}

/// The trigger text file `index` (data\Scenarios\smtext<index>.lcl).
pub fn text_spec(index: i64) -> usize {
    scenario_spec(&format!("smtext{index}.lcl"))
}

/// `fgets` of an FOpen'ed spec (at most `size` - 1 bytes): the line, or None at the end.
pub fn spec_gets(spec: usize, size: usize) -> Option<Vec<u8>> {
    let mut buffer = vec![0u8; size];
    if h(O::SpecGets, spec, &[buffer.as_mut_ptr() as i64, size as i64]) == 0 {
        return None;
    }
    let n = buffer.iter().position(|&b| b == 0).unwrap_or(size);
    buffer.truncate(n);
    Some(buffer)
}

/// `fputs` to an FOpen'ed spec.
pub fn spec_puts(spec: usize, text: &[u8]) {
    hsb(O::SpecPuts, spec, text);
}

/// A memory file's written length.
pub fn mem_length(file: usize) -> u32 {
    let mut n: u32 = 0;
    h(O::MemLength, file, &[&mut n as *mut u32 as i64]);
    n
}

/// A memory file's position.
pub fn mem_position(file: usize) -> i32 {
    let mut n: i32 = 0;
    ee_base::fs::CppFile(file as *mut _).position(&mut n);
    n
}

/// `length` bytes of a memory file's data from `start`.
pub fn mem_bytes(file: usize, start: usize, length: u32) -> Vec<u8> {
    let data = gc::h(gc::O::FxMemoryData, file, &[]) as usize;
    if data == 0 || length == 0 {
        return Vec::new();
    }
    // SAFETY: the memory file's buffer holds the written bytes
    unsafe { std::slice::from_raw_parts((data + start) as *const u8, length as usize) }.to_vec()
}

// ------------------------------------------------------------------------------------------------ the step

/// A step's code: its output lines pushed.
pub type StepCode<'a> = Box<dyn FnMut(&mut Vec<String>) + 'a>;

struct StepContext<'a, 'b> {
    code: &'a mut (dyn FnMut(&mut Vec<String>) + 'b),
    out: &'a mut Vec<String>,
}

fn run_code(ctx: *mut c_void) {
    // SAFETY: the context run_step passed; the driver waits for the step
    let c = gc::records::at_head_mut::<StepContext>(ctx as usize, 0);
    (c.code)(c.out);
}

/// `code` run as a step on the UI thread (its output into `out`); false when it did not finish within a minute.
pub fn run_step(mut code: StepCode<'_>, out: &mut Vec<String>) -> bool {
    let mut ctx = StepContext { code: &mut *code, out };
    // SAFETY: the host runs `run_code` on the UI thread while this thread waits for it
    super::sed_run::run(run_code, core::ptr::from_mut(&mut ctx).cast())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        assert_eq!(std::mem::size_of::<CondControls>(), 20 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<EffControls>(), 46 * std::mem::size_of::<usize>());
        let r = [4.0f32, 1.0, 3.0, 2.0]; // bottom, left, right, top
        assert_eq!(rect(r.as_ptr() as usize), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(num(u32::MAX), "-1");
        assert_eq!(c_text(b"a\0b").as_bytes(), b"ab");
    }
}
