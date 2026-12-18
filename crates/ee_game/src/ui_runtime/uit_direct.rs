//! Reads and actions on the game UI records.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(dead_code))]

use crate::gamecpp::records::{self, read_unit_in, UnitKey};

type Cpp = *mut core::ffi::c_void;

/// `form->GetMouseLocation()` for the other direct modules.
pub(crate) fn sh_form_mouse(form: Cpp) -> (f32, f32) {
    crate::ui_runtime::world_form::get(form).map_or((0.0, 0.0), |world| {
        let point = world.mouse_location();
        (point.x, point.y)
    })
}

pub(crate) fn mm_redraw_all() {
    crate::frame::request_redraw();
}
pub(crate) fn manager_lock_for_copy() {
    crate::frame::enter();
}
pub(crate) fn manager_unlock_for_copy() {
    crate::frame::leave();
}

use crate::hud::main_form_fields::{with_fields, with_objects};

/// A cancellation must target a living unit on the map.
pub(crate) fn portrait_unit_alive(unit: usize, sim_world: &ee_sim::World) -> bool {
    read_unit_in(
        UnitKey::Handle(unit),
        |w, u| {
            Some(u.unit.mHitPoints > 0 && u.rts.mTileNode.is_some() && w.units().get(u.unit.mComplexUnit?).is_some())
        },
        sim_world,
    )
    .unwrap_or(false)
}

pub(crate) fn um_set_in_editor(manager: usize) {
    if let Some(fields) = crate::ui_runtime::ui_objects::manager_for(manager) {
        fields.set_in_editor(true);
    }
}
pub(crate) fn um_clear_editor(manager: usize) {
    if let Some(fields) = crate::ui_runtime::ui_objects::manager_for(manager) {
        fields.set_editor_form(core::ptr::null_mut());
    }
}

// ---- the improvement button's members, through its call record (`UPB(call)`), its pointer (`UPBB(button)`) or
// the status box's control (`SBX(call, ctl)`)

use crate::hud::hud_direct::BoxCallHead;

use crate::hud::hud_direct::FormCallHead;

// ---- the main game form's (`R(rec)->mForm`, an `EEUIFMainGame*`), its call record's, its actions' (`EEARust`'s
// record), the mini map's action's, the right-drag command's, the user interface's, the status box call's

/// `R(rec)->mForm`.
pub(crate) fn call_form(rec: &FormCallHead) -> usize {
    rec.o.mForm as usize
}

pub(crate) fn mf_current_group(rec: &FormCallHead) -> u32 {
    with_fields(call_form(rec), |r| r.mCurrentGroup as u32).unwrap_or_default()
}
pub(crate) fn mf_picked_clear(rec: &mut FormCallHead) {
    rec.o.mPicked = None
}
pub(crate) fn mf_caster_clear(rec: &mut FormCallHead) {
    rec.o.mCaster = None
}
/// `MF(rec)->mBuild`'s technology (an `EEABuild`: its `EEARust` record's).
pub(crate) fn mf_build_tech(rec: &FormCallHead) -> i64 {
    with_objects(call_form(rec), |r| if r.mBuild.handle() == 0 { 0 } else { r.mBuild.fields().mTechnology as i64 })
        .unwrap_or_default()
}
pub(crate) fn uim_icon_bar_posted_clear(ui: usize) {
    if let Some(rec) = crate::ui_runtime::ui_objects::UI.matching(core::ptr::with_exposed_provenance(ui)) {
        rec.posts.acknowledge_icon_bar();
    }
}
/// The status box call's unit (`(int64_t)mUnit`).
pub(crate) fn status_box_unit(call: &BoxCallHead, sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::unit_handle_opt_in(call.o.mUnit, sim_world) as i64
}
// ---- the engine's subsystems' records (gGraphics', gMouse', gPhysics': each class's plain members, a base the
// RTS class's shim `ee_rts*cpp_fields` upcasts to; the globals are Rust's, gamecpp globals.rs)

use crate::rts::graphics::is_paused as graphics_paused;

pub(crate) fn ug_graphics_paused() -> bool {
    graphics_paused()
}
pub(crate) fn uim_gfx_paused() -> bool {
    graphics_paused()
}
pub(crate) fn gfx_paused() -> bool {
    graphics_paused()
}
/// ResumeGraphics' poll (ui_objects_ffi.rs).
pub(crate) fn ui_graphics_paused() -> bool {
    graphics_paused()
}
/// `gMouse->mPointer = kind` (the cursor's, cursor_ffi.rs).
pub(crate) fn cur_set_pointer(kind: i32) {
    crate::rts::mouse::with(|m| m.set_pointer(kind));
}
pub(crate) fn mouse_shift_off() {
    crate::rts::mouse::with(|m| m.set_shift_mode(false));
}
pub(crate) fn mouse_set_pointer(pointer: i32) {
    crate::rts::mouse::with(|m| m.set_pointer(pointer));
}
pub(crate) fn mm_pointer_clear() {
    crate::rts::mouse::with(|m| m.set_pointer(0));
}
pub(crate) fn mm_pointer() -> i64 {
    i64::from(crate::rts::mouse::with(|m| m.pointer()).unwrap_or_default())
}
/// The simulation thread acknowledges stop requests through this flag.
pub(crate) fn ug_timer_running() -> bool {
    crate::gamecpp::records::with_g_physics(|o| o.rts.timer_running())
}

// Resolve technology IDs in the node store. Unit reads use the arena key directly.
use crate::tech_tree::objects as tt;
use ee_sim::world::ClassView;

fn node_data(node: usize, sim_world: &ee_sim::World) -> Option<ee_sim::tech::nodes::EeTechNodeDataFields> {
    let id = tt::node_of_handle(node)?;
    {
        let world = &*sim_world;
        world.tech().node_data(id).map(|d| d.fields)
    }
}

/// Resolve the class in the same session and generation as the form's node.
fn form_node_class(rec: &FormCallHead, sim_world: &ee_sim::World) -> Option<usize> {
    let node = rec.o.mNode?;
    (|w: &ee_sim::World| {
        let index = w.tech().node_data(node)?.fields.mUnitClass;
        let id = ee_sim::ids::ClassId::new(u16::try_from(index).ok()?);
        Some(w.class(id)?.as_handle() as usize)
    })(sim_world)
}

pub(crate) fn mg_unit_complex(unit: usize, sim_world: &ee_sim::World) -> usize {
    records::complex_of_in(unit, sim_world)
}
pub(crate) fn mg_unit_alive(unit: usize, sim_world: &ee_sim::World) -> bool {
    records::try_with_unit_in(unit, |u| u.unit.mHitPoints != 0, sim_world).unwrap_or(false)
}
pub(crate) fn sh_unit_has_complex(unit: usize, sim_world: &ee_sim::World) -> bool {
    records::complex_of_in(unit, sim_world) != 0
}
pub(crate) fn mg_unit_id(unit: usize, sim_world: &ee_sim::World) -> u32 {
    records::try_with_unit_in(unit, |u| u.rts.mUnitID, sim_world).unwrap_or(0)
}
pub(crate) fn mg_unit_class_type(unit: usize, sim_world: &ee_sim::World) -> u32 {
    records::try_with_unit_class_in(unit, |c| c.fields.mUnitType as u32, sim_world).unwrap_or(0)
}
/// `mUnitClass->mCommands[index]` (0 past the nine).
pub(crate) fn mg_class_command(unit: usize, index: u32, sim_world: &ee_sim::World) -> u64 {
    records::try_with_unit_class_in(unit, |c| c.fields.mCommands.get(index as usize).copied(), sim_world)
        .flatten()
        .map_or(0, |v| v as u64)
}
pub(crate) fn sh_unit_name_id(unit: usize, sim_world: &ee_sim::World) -> i64 {
    records::try_with_unit_class_in(unit, |c| c.fields.mNameStringID as i64, sim_world).unwrap_or(0)
}
pub(crate) fn mf_picked_is_wall(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    rec.o
        .mPicked
        .and_then(|id| {
            read_unit_in(UnitKey::Id(id), |w, u| Some(w.class(u.unit.mUnitClass?)?.fields.mIsWall), sim_world)
        })
        .unwrap_or(false)
}
pub(crate) fn mf_picked_tile_x(rec: &FormCallHead, sim_world: &ee_sim::World) -> i64 {
    rec.o.mPicked.and_then(|id| read_unit_in(UnitKey::Id(id), |_, u| Some(u.rts.mTileX as i64), sim_world)).unwrap_or(0)
}
pub(crate) fn mf_picked_tile_y(rec: &FormCallHead, sim_world: &ee_sim::World) -> i64 {
    rec.o.mPicked.and_then(|id| read_unit_in(UnitKey::Id(id), |_, u| Some(u.rts.mTileY as i64), sim_world)).unwrap_or(0)
}
pub(crate) fn mg_complex_built(complex: usize, sim_world: &ee_sim::World) -> bool {
    records::try_with_unit_in(complex, |u| u.complex.mIsBuilt, sim_world).unwrap_or(false)
}
pub(crate) fn mg_complex_commandable(complex: usize, sim_world: &ee_sim::World) -> bool {
    records::try_with_unit_in(complex, |u| u.complex.mIsCommandable, sim_world).unwrap_or(false)
}
/// `(long)mPower`.
pub(crate) fn sbt_unit_power(unit: usize, sim_world: &ee_sim::World) -> i64 {
    records::try_with_unit_in(unit, |u| u.complex.mPower as i64, sim_world).unwrap_or(0)
}
pub(crate) fn sb_gate_locked(call: &BoxCallHead, sim_world: &ee_sim::World) -> bool {
    call.o
        .mUnit
        .and_then(|id| {
            read_unit_in(
                UnitKey::Id(id),
                |w, u| Some(w.units().get(u.unit.mComplexUnit?)?.complex.mIsLocked),
                sim_world,
            )
        })
        .unwrap_or(false)
}
/// `mStats->mUnitClass->mArmor[index]` of the status box call's unit (0 past the six).
pub(crate) fn sb_stats_class_armor(call: &BoxCallHead, index: i64, sim_world: &ee_sim::World) -> i64 {
    let Some(id) = call.o.mUnit else { return 0 };
    read_unit_in(
        UnitKey::Id(id),
        |world, unit| {
            let stats = world.upgrade(unit.unit.mStats?.raw() as u64)?;
            let class = world.class(stats.class_id()?)?;
            class.fields.mArmor.get(usize::try_from(index).ok()?).copied().map(i64::from)
        },
        sim_world,
    )
    .unwrap_or(0)
}
/// The upgrade's own armor, independent of the base class.
pub(crate) fn sb_stats_armor(call: &BoxCallHead, index: i64, sim_world: &ee_sim::World) -> f32 {
    let Some(id) = call.o.mUnit else { return 0.0 };
    read_unit_in(
        UnitKey::Id(id),
        |world, unit| {
            let stats = world.upgrade(unit.unit.mStats?.raw() as u64)?;
            stats.fields.mArmor.get(usize::try_from(index).ok()?).copied()
        },
        sim_world,
    )
    .unwrap_or(0.)
}
/// The portrait queries the technology and its owner's upgrade in one world snapshot.
/// A zero build scale is distinct from missing data or a non-production technology.
pub(crate) fn portrait_build_scale(unit: usize, node: usize, sim_world: &ee_sim::World) -> Option<f32> {
    let node = tt::node_of_handle(node)?;
    crate::hud::hud_views::unit_owner(
        UnitKey::Handle(unit),
        |w, _, owner| {
            let data = &w.tech().node_data(node)?.fields;
            if !data.mMakesUnit {
                return None;
            }
            let upgrade = *owner.player().objects.upgrades.get(data.mUnitClass as u32 as usize)?;
            Some(w.upgrade(upgrade)?.fields.mBuildTimeScale)
        },
        sim_world,
    )
}

/// The complex unit's `mStats->mButton`.
pub(crate) fn unit_stats_button(unit: usize, sim_world: &ee_sim::World) -> usize {
    read_unit_in(
        UnitKey::Handle(unit),
        |w, u| Some(w.upgrade(u.unit.mStats?.raw() as u64)?.button_handle() as usize),
        sim_world,
    )
    .unwrap_or(0)
}

pub(crate) fn pt_node_makes_unit(node: usize, sim_world: &ee_sim::World) -> bool {
    node_data(node, sim_world).is_some_and(|d| d.mMakesUnit)
}
/// `(int64_t)R(rec)->mNode->mData->mCalamity` (an `unsigned long`).
pub(crate) fn mf_node_calamity(rec: &FormCallHead, sim_world: &ee_sim::World) -> i64 {
    let node = crate::tech_tree::objects::handle_of(rec.o.mNode);
    node_data(node, sim_world).map_or(0, |d| d.mCalamity) as i64
}
pub(crate) fn sbt_node_kind(node: usize, sim_world: &ee_sim::World) -> i64 {
    node_data(node, sim_world).map_or(0, |d| d.mKind) as i64
}
pub(crate) fn sbt_node_class(node: usize, sim_world: &ee_sim::World) -> i64 {
    node_data(node, sim_world).map_or(0, |d| d.mUnitClass) as i64
}
pub(crate) fn sbt_node_makes_unit(node: usize, sim_world: &ee_sim::World) -> i64 {
    node_data(node, sim_world).is_some_and(|d| d.mMakesUnit) as i64
}
pub(crate) fn sbt_node_calamity(node: usize, sim_world: &ee_sim::World) -> i64 {
    node_data(node, sim_world).map_or(0, |d| d.mCalamity) as i64
}
pub(crate) fn sbt_node_name_id(node: usize, sim_world: &ee_sim::World) -> i64 {
    node_data(node, sim_world).map_or(0, |d| d.mNameID) as i64
}
pub(crate) fn mg_node_object(node: usize, sim_world: &ee_sim::World) -> usize {
    tt::node_of_handle(node).map_or(0, |id| tt::nf(id, sim_world).mButton.raw())
}
pub(crate) fn mg_node_allowed(node: usize, sim_world: &ee_sim::World) -> bool {
    tt::node_of_handle(node).is_some_and(|id| tt::nf(id, sim_world).mIsAllowed)
}

pub(crate) fn mg_player_observer(player: usize, sim_world: &ee_sim::World) -> bool {
    crate::ui_runtime::ui_objects::ui().is_some_and(|_ui| {
        let w = &*sim_world;
        ee_sim::units::player::with_player_in(w, player as u64, |p| p.rts.mObserverMode).unwrap_or(false)
    })
}
fn can_rally(world: &ee_sim::World, unit: usize) -> bool {
    use ee_sim::unit_ids::EEUnitCategory::{kUnitCategoryNavalBuilding, kUnitCategorySpaceBuilding};
    use ee_sim::unit_ids::EEUnitTypeID::kUnitTypeCpMissileBase;
    let Some(class) = world
        .units()
        .get_by_handle(unit as u64)
        .and_then(|part| world.units().get(part.unit.mComplexUnit?))
        .and_then(|unit| world.class(unit.unit.mUnitClass?))
    else {
        return false;
    };
    let f = &class.fields;
    let is_land = ee_sim::units::cls_dispatch::is_land_building(f.mCategory as usize);
    (is_land && f.mCanSetRallyPoint)
        || ((f.mCategory == kUnitCategoryNavalBuilding as u32 || f.mCategory == kUnitCategorySpaceBuilding as u32)
            && f.mAirTrafficType != 0)
        || f.mUnitType == kUnitTypeCpMissileBase as u32
}

pub(crate) fn mg_rally_powers(
    player: usize,
    unit: usize,
    sim_world: &ee_sim::World,
) -> crate::ui_host::game_cpp::RallyPowers {
    use crate::ui_host::game_cpp::RallyPowers;
    use ee_sim::tech_consts::EECivPowerID;
    {
        let world = &*sim_world;
        ee_sim::units::player::with_player_in(world, player as u64, |p| {
            let has = |power: EECivPowerID| ee_sim::units::player_civ::has_power(world.data(), p, power as i32);
            RallyPowers {
                fanaticism: has(EECivPowerID::kCivPowerFanaticism)
                    && ee_sim::units::UnitMembership { unit: unit as u64, index: 0x2f }.resolve(world),
                jit: has(EECivPowerID::kCivPowerJustInTimeManufacturing) && can_rally(world, unit),
                jit_on: p.fields.mJITManufacturing,
            }
        })
        .unwrap_or_default()
    }
}

pub(crate) fn select_default_scenario(name: crate::ui_host::game_cpp::EeScreensShimText, sim_world: &ee_sim::World) {
    // The session publishes the address of the static WorldM object.
    let published = ee_sim::world::WorldView::from_world(sim_world).is_some();
    crate::gamecpp::global_objects::with_world_options(&sim_world.shared, |options| {
        options.select_default_scenario(published, name.bytes())
    });
}
/// Clear multiplayer in the game state, separate from the lobby options.
pub(crate) fn um_clear_multiplayer() {
    crate::ui_host::scr_rec::sc_game_state_multiplayer(false)
}
pub(crate) fn ui_mute_in_background() -> bool {
    crate::gamecpp::preferences::mute_in_background()
}

// ---- the button objects', the dialog messages', the selected groups' and the ghosts' records (`EE_REC` rows)

pub(crate) use crate::gamecpp::db_media::button_fields;
use ee_sim::units::obj_fields::GhostKey;

pub(crate) fn mg_object_position(object: usize) -> i64 {
    button_fields(object).map_or(0, |r| r.mPosition as i64)
}
pub(crate) fn mg_object_id(object: usize) -> i64 {
    button_fields(object).map_or(0, |r| r.mID as i64)
}

/// `(int64_t)mDuration` (an `unsigned long`).
pub(crate) fn mf_info_duration(rec: &FormCallHead) -> i64 {
    rec.o.mMessage.as_ref().map_or(0, |m| i64::from(m.mFields.mDuration))
}

use crate::hud::hud_direct::EeScreensCursorRead as CursorRead;

/// `(int32_t)CR(ctx)->mGroup->mKindFlags` (the selected group's).
pub(crate) fn cur_flags(ctx: &CursorRead, sim_world: &ee_sim::World) -> i32 {
    let group = ctx.group as u64;
    ee_sim::world::GroupView::of(&ee_sim::world::WorldRead::borrowed(sim_world), group).map_or(0, |g| g.kind_flags())
}
/// `CR(ctx)->mTarget->mComplexUnit->mIsDisabled`.
pub(crate) fn cur_t_disabled(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    let target = ctx.target as usize;
    read_unit_in(
        UnitKey::Handle(target),
        |w, u| Some(w.units().get(u.unit.mComplexUnit?)?.complex.mIsDisabled),
        sim_world,
    )
    .unwrap_or(false)
}

pub(crate) fn ghost_can_place(rec: &FormCallHead, ghost: u32, sim_world: &ee_sim::World) -> bool {
    rec.owner
        .and_then(|_owner| {
            let world = &*sim_world;
            GhostKey::Index(ghost as usize).snapshot_in(world)
        })
        .is_some_and(|g| g.fields.mCanPlace)
}
pub(crate) fn ghost_tile_x(rec: &FormCallHead, ghost: u32, sim_world: &ee_sim::World) -> i64 {
    rec.owner
        .and_then(|_owner| {
            let world = &*sim_world;
            GhostKey::Index(ghost as usize).snapshot_in(world)
        })
        .map_or(0, |g| i64::from(g.fields.mTileX))
}
pub(crate) fn ghost_tile_y(rec: &FormCallHead, ghost: u32, sim_world: &ee_sim::World) -> i64 {
    rec.owner
        .and_then(|_owner| {
            let world = &*sim_world;
            GhostKey::Index(ghost as usize).snapshot_in(world)
        })
        .map_or(0, |g| i64::from(g.fields.mTileY))
}
pub(crate) fn ghost_type(rec: &FormCallHead, ghost: u32, sim_world: &ee_sim::World) -> u32 {
    rec.owner
        .and_then(|_owner| {
            let world = &*sim_world;
            GhostKey::Index(ghost as usize).snapshot_in(world)
        })
        .map_or(0, |g| g.class.kind as u32)
}

// ---- gWorld's flags and counts, a unit's player and tile node, the form's mouse mode (the world's members the
// layout places; the form's record)

/// Reads a field from `gWorld`'s `WorldView` (`default` without a world).
macro_rules! world_query {
    ($($(#[$meta:meta])* $vis:vis fn $name:ident() -> $ret:ty = $default:expr, |$w:ident| $body:expr;)*) => {
        $(
            $(#[$meta])*
            $vis fn $name(sim_world: &ee_sim::World) -> $ret {
                ee_sim::world::WorldView::from_world(sim_world).map_or($default, |$w| $body)
            }
        )*
    };
}

/// `gWorld.mGameScreenActive = active` (the world's record).
fn set_game_screen_active(active: bool, sim_world: &ee_sim::World) {
    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mGameScreenActive = active);
}

pub(crate) fn ug_screen_active(active: bool, sim_world: &ee_sim::World) {
    set_game_screen_active(active, sim_world)
}
pub(crate) fn uim_screen_active(sim_world: &ee_sim::World) {
    set_game_screen_active(true, sim_world)
}

world_query! {
    pub(crate) fn sbt_game_resources() -> i64 = 0, |w| i64::from(w.game_options().get().mResources);
    pub(crate) fn ug_custom_civs() -> bool = false, |w| w.game_options().get().mAllowCustomCivs;
    pub(crate) fn loading_saved_game() -> bool = false, |w| w.loading_saved_game();
    pub(crate) fn game_screen_active() -> bool = false, |w| w.game_screen_active();
    pub(crate) fn mf_user_paused() -> bool = false, |w| w.user_paused();
    pub(crate) fn mf_using_carbon() -> bool = false, |w| w.using_carbon();
    /// `(int32_t)gWorld.mNumberOfWondersToWin` (the panel groups' value, panel_groups_ffi.rs).
    pub(crate) fn group_wonders_to_win() -> i32 = 0, |w| w.wonders_to_win() as i32;
}

/// Sample the dimensions together before applying the minimap transformation.
pub(crate) fn map_dimensions(sim_world: &ee_sim::World) -> crate::hud::mini_map::EeScreensMiniMapUpdate {
    {
        let Some(map) = ee_sim::world::WorldView::from_world(sim_world).and_then(|world| world.map()) else {
            return Default::default();
        };
        let rts = &map.as_map().rts;
        crate::hud::mini_map::EeScreensMiniMapUpdate {
            width: rts.mL195614,
            height: rts.mL195610,
            size: rts.mSize,
            ..Default::default()
        }
    }
}

/// The unit's `mPlayer`.
pub(crate) fn mg_unit_player(unit: usize, sim_world: &ee_sim::World) -> usize {
    records::unit_player_in(unit, sim_world)
}
/// `CR(ctx)->mTarget->mTileNode != NULL`.
pub(crate) fn cur_t_on_tile(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    let target = ctx.target as usize;
    records::try_with_unit_in(target, |u| u.rts.mTileNode.is_some(), sim_world).unwrap_or(false)
}
/// `(int64_t)mMouseModes[mUIState]` of the call record's form (0 for a state past the modes).
pub(crate) fn mf_mouse_mode(rec: &FormCallHead) -> i64 {
    with_fields(call_form(rec), |r| {
        usize::try_from(r.mUIState).ok().and_then(|s| r.mMouseModes.get(s)).map_or(0, |&m| m as i64)
    })
    .unwrap_or_default()
}

// ---- the call records' pointers (`R(rec)`, `CR(ctx)`, `UMCALL(call)`), the main group's mode, the form's, the
// improvement button's, the status button's and the mini map's records, the camera's zoom (LLE/UI round 4, fork D)

pub(crate) fn mf_has_wall(rec: &FormCallHead) -> bool {
    rec.o.mWall.is_some()
}
pub(crate) fn mf_first_clear(rec: &mut FormCallHead) {
    rec.o.mFirst = None
}
pub(crate) fn mf_has_first(rec: &FormCallHead) -> bool {
    rec.o.mFirst.is_some()
}
pub(crate) fn mf_unit(rec: &FormCallHead, sim_world: &ee_sim::World) -> usize {
    crate::gamecpp::records::unit_handle_opt_in(rec.o.mUnit, sim_world)
}
pub(crate) fn mf_has_caster(rec: &FormCallHead) -> bool {
    rec.o.mCaster.is_some()
}
pub(crate) fn mf_has_node(rec: &FormCallHead) -> bool {
    rec.o.mNode.is_some()
}
pub(crate) fn mf_has_calamity(rec: &FormCallHead) -> bool {
    !rec.o.mCalamity.is_null()
}
pub(crate) fn mf_has_media_old(rec: &FormCallHead) -> bool {
    !rec.o.mOldMedia.is_null()
}
pub(crate) fn mf_has_media(rec: &FormCallHead) -> bool {
    !rec.o.mMedia.is_null()
}
/// `EEDamageFactor(a, b)`: the damage table's checked read (was EEUserInterface.cpp's ee_screenscpp_md_damage).
pub(crate) fn md_damage(rec: &FormCallHead, a: i64, b: i64, sim_world: &ee_sim::World) -> f32 {
    rec.owner.map_or(0.0, |_owner| {
        let world = &*sim_world;
        world.unit_classes().damage_factor(a as i32, b as i32)
    })
}
pub(crate) fn md_has_picked(rec: &FormCallHead) -> bool {
    rec.o.mPicked.is_some()
}
/// `CR(ctx)->mTarget != NULL`.
pub(crate) fn cur_has_target(ctx: &CursorRead) -> bool {
    !ctx.target.is_null()
}
/// `MF(rec)->mBuild->mIsQueued = queued` (an `EEABuild`: its `EEARust` record's).
pub(crate) fn build_set_queued(rec: &FormCallHead, queued: bool) {
    with_objects(call_form(rec), |r| {
        if r.mBuild.handle() != 0 {
            r.mBuild.fields().mIsQueued = queued as u8;
        }
    });
}
/// `R(rec)->mFirst->mUnitID == MF(rec)->mCalamity->mCasterID` (false without a first unit or a calamity action).
pub(crate) fn md_is_caster(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    let Some(first) = rec.o.mFirst else { return false };
    let Some(caster) =
        with_objects(call_form(rec), |r| (r.mCalamity.handle() != 0).then(|| r.mCalamity.fields().mCasterID)).flatten()
    else {
        return false;
    };
    read_unit_in(UnitKey::Id(first), |_, u| Some(u.rts.mUnitID == caster as u32), sim_world).unwrap_or(false)
}

// ---- the unit classes' members (`gUnitClassTable[i]`, a unit's or the call's unit's class: ee_sim's class views),
// the map's size (LLE/UI round 4, fork D). A missing class answers 0 (the C++ would have crashed).

use ee_sim::unit_ids::{EEUnitCategory, EEUnitTypeID};

/// The unit's class's view over `f`.
fn with_unit_class<R>(unit: usize, default: R, f: impl FnOnce(&ClassView<'_>) -> R, sim_world: &ee_sim::World) -> R {
    records::try_with_unit_class_in(unit, |c| f(&ClassView::from_class(c)), sim_world).unwrap_or(default)
}

/// The unit's class turns (`mAngularAcceleration > 0`).
pub(crate) fn sh_unit_turns(unit: usize, sim_world: &ee_sim::World) -> bool {
    with_unit_class(unit, false, |c| c.unit_class().fields.mAngularAcceleration > 0.0, sim_world)
}
pub(crate) fn mg_complex_airport(complex: usize, sim_world: &ee_sim::World) -> bool {
    with_unit_class(complex, false, |c| c.unit_type() == EEUnitTypeID::kUnitTypeAirport as u64, sim_world)
}
/// The status box call's unit is a gate.
pub(crate) fn sb_is_gate_fill(call: &BoxCallHead, sim_world: &ee_sim::World) -> bool {
    call.o
        .mUnit
        .and_then(|id| {
            read_unit_in(
                UnitKey::Id(id),
                |w, u| Some(w.class(u.unit.mUnitClass?)?.fields.mCategory == EEUnitCategory::kUnitCategoryGate as u32),
                sim_world,
            )
        })
        .unwrap_or(false)
}
pub(crate) fn sbt_class_naval_building(rec: &FormCallHead, index: i64, sim_world: &ee_sim::World) -> bool {
    rec.class_at(index, |c| c.fields.mCategory == EEUnitCategory::kUnitCategoryNavalBuilding as u32, sim_world)
        .unwrap_or(false)
}
/// The unit's class's improvement factor of the call's button's attribute (None past the factors or without one).
fn up_factor(attribute: i64, unit: usize, sim_world: &ee_sim::World) -> Option<ee_data::tables::EeDataUpgradeFactor> {
    let attribute = usize::try_from(attribute).ok()?;
    read_unit_in(
        UnitKey::Handle(unit),
        |world, record| {
            let class = world.class(record.unit.mUnitClass?)?;
            let improvements = world.data().upgrade_by_addr(class.links.mImprovements.raw())?;
            improvements.mFactors.get(attribute).copied()
        },
        sim_world,
    )
}
pub(crate) fn improvement_step(unit: usize, attribute: i64, sim_world: &ee_sim::World) -> f32 {
    up_factor(attribute, unit, sim_world).map_or(0.0, |f| f.mOffset)
}
pub(crate) fn improvement_cost_factor(unit: usize, attribute: i64, sim_world: &ee_sim::World) -> f32 {
    up_factor(attribute, unit, sim_world).map_or(0.0, |f| f.mScale)
}
/// `gUnitClassTable[R(rec)->mNode->mData->mUnitClass] != NULL`.
pub(crate) fn mf_node_class_exists(rec: &FormCallHead, sim_world: &ee_sim::World) -> bool {
    form_node_class(rec, sim_world).is_some()
}

// A call may point at the editor's tools instead of the main form's own
// placements. Keep both sources distinct and end each borrow before callbacks.
use crate::input::mouse_modes::Placement;
use crate::input::mouse_modes::{EeScreensBuildGateFields as GateF, EeScreensBuildWallFields as WallF};
#[cfg(not(test))]
use crate::input::placement_ffi as placement;

#[cfg(not(test))]
fn call_wall(rec: &FormCallHead) -> Placement<WallF> {
    rec.o.mWall.clone().expect("active wall placement")
}

#[cfg(not(test))]
fn call_gate(rec: &FormCallHead) -> Placement<GateF> {
    rec.o.mGate.clone().expect("active gate placement")
}

#[cfg(not(test))]
pub(crate) fn mf_wall_cancel(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    placement::ee_screens_wall_cancel(&call_wall(rec), sim_world)
}
#[cfg(not(test))]
pub(crate) fn mf_gate_cancel(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    placement::ee_screens_gate_cancel(&call_gate(rec), sim_world)
}
#[cfg(not(test))]
pub(crate) fn mf_wall_build(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    placement::ee_screens_wall_build(
        rec.owner.or(rec.scope.owner).expect("placement session"),
        &call_wall(rec),
        sim_world,
    )
}
#[cfg(not(test))]
pub(crate) fn mf_gate_build(rec: &FormCallHead, x: f32, y: f32, direction: i32, sim_world: &mut ee_sim::World) {
    placement::ee_screens_gate_build(
        rec.owner.or(rec.scope.owner).expect("placement session"),
        &call_gate(rec),
        x,
        y,
        direction,
        sim_world,
    )
}
#[cfg(not(test))]
pub(crate) fn md_gate_clear(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) {
        placement::ee_screens_gate_clear_ghosts(&call_gate(rec), owner, session, sim_world);
    }
}

fn form_wall(form: usize) -> Placement<WallF> {
    crate::hud::main_form_fields::wall(form).expect("live placement HUD")
}

fn form_gate(form: usize) -> Placement<GateF> {
    crate::hud::main_form_fields::gate(form).expect("live placement HUD")
}

pub(crate) fn mf_wall_start_x(rec: &FormCallHead) -> f32 {
    form_wall(call_form(rec)).get(|w| w.start.x)
}
pub(crate) fn mf_wall_start_y(rec: &FormCallHead) -> f32 {
    form_wall(call_form(rec)).get(|w| w.start.y)
}
pub(crate) fn mf_wall_set_technology(rec: &FormCallHead, technology: i32) {
    form_wall(call_form(rec)).set(|w| w.technology = technology)
}
pub(crate) fn mf_gate_set_technology(rec: &FormCallHead, technology: i32) {
    form_gate(call_form(rec)).set(|g| g.technology = technology)
}
/// `mBuildGate.mUnitClass = gUnitClassTable[R(rec)->mNode->mData->mUnitClass]` (NULL without a node or a class).
pub(crate) fn mf_gate_class_from_node(rec: &FormCallHead, sim_world: &ee_sim::World) {
    let class = form_node_class(rec, sim_world).unwrap_or(0);
    form_gate(call_form(rec)).set(|g| g.unit_class = class)
}
#[cfg(not(test))]
pub(crate) fn mf_wall_initialize(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let player = ee_sim::world::WorldView::from_world(sim_world)
        .and_then(|w| w.current_player())
        .map_or(0, |player| player.id() as i32);
    if let Some(owner) = rec.owner.or(rec.scope.owner) {
        placement::ee_screens_wall_initialize(owner, &form_wall(call_form(rec)), player, sim_world)
    }
}
#[cfg(not(test))]
pub(crate) fn mf_gate_initialize(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    let player = ee_sim::world::WorldView::from_world(sim_world)
        .and_then(|w| w.current_player())
        .map_or(0, |player| player.id() as i32);
    if let Some(owner) = rec.owner.or(rec.scope.owner) {
        placement::ee_screens_gate_initialize(owner, &form_gate(call_form(rec)), player, sim_world)
    }
}
#[cfg(not(test))]
pub(crate) fn mf_wall_terminate(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let Some(owner) = rec.owner.or(rec.scope.owner) {
        placement::ee_screens_wall_terminate(owner, &form_wall(call_form(rec)), sim_world)
    }
}
#[cfg(not(test))]
pub(crate) fn mf_gate_terminate(rec: &FormCallHead, sim_world: &mut ee_sim::World) {
    if let (Some(owner), Some(session)) = (rec.owner, rec.session.as_deref()) {
        placement::ee_screens_gate_terminate(&form_gate(call_form(rec)), owner, session, sim_world);
    }
}
/// `(int64_t)mBuildGate.mDirection`.
pub(crate) fn mf_gate_direction(rec: &FormCallHead) -> i64 {
    form_gate(call_form(rec)).get(|g| g.direction as i64)
}
pub(crate) fn mf_set_gate_direction(rec: &FormCallHead, value: i64) {
    form_gate(call_form(rec)).set(|g| g.direction = value as i32)
}
/// `(int64_t)mBuildWall.mState` (an unsigned 32-bit state).
pub(crate) fn mf_wall_state(rec: &FormCallHead) -> i64 {
    form_wall(call_form(rec)).get(|w| w.state as i64)
}
pub(crate) fn mf_set_wall_state(rec: &FormCallHead, value: i64) {
    form_wall(call_form(rec)).set(|w| w.state = value as u32)
}
/// The form's gate ghosts cleared (`MGF(form)`: the form, its UIForm base first).
#[cfg(not(test))]
pub(crate) fn sc_mg_clear_gate_ghosts(form: usize, sim_world: &mut ee_sim::World) {
    let Some(state) = crate::ui_runtime::world_form::get_by_key(form) else { return };
    let Some(hud) = state.hud.as_ref() else { return };
    placement::ee_screens_gate_clear_ghosts(&hud.gate, hud.owner, &hud.session, sim_world)
}

/// Retain the dispatching HUD through the clear, including the first ghost count.
#[cfg(not(test))]
pub(crate) fn sc_mg_clear_ghosts(form: usize, sim_world: &mut ee_sim::World) {
    let Some(state) = crate::ui_runtime::world_form::get_by_key(form) else { return };
    let Some(hud) = state.hud.as_ref() else { return };
    let _ghosts = hud.session.ghost_units.section.lock();
    crate::gamecpp::world::clear_ghosts(hud.owner, sim_world);
}

/// `ee_units_uu_targetable(0, CR(ctx)->mTarget->mUnitClass, 0)` (false without a target).
pub(crate) fn cur_t_targetable(ctx: &CursorRead, sim_world: &ee_sim::World) -> bool {
    let target = ctx.target as usize;
    ctx.owner
        .and_then(|_owner| {
            records::try_with_unit_class_in(target, ee_sim::units::uu_reads::targetable_class, sim_world)
        })
        .unwrap_or(false)
}

// ---- the actions' and the chat log's Rust functions, called directly (LLE/UI round 4, fork D)

#[cfg(not(test))]
pub(crate) fn chat_log_clear() {
    crate::menu::chat_log_ffi::ee_screens_chat_log_clear()
}

#[cfg(test)]
mod button_tests {
    #[test]
    fn command_metadata_ignores_absent_and_unregistered_buttons() {
        for object in [0, usize::MAX] {
            assert_eq!(super::mg_object_id(object), 0);
            assert_eq!(super::mg_object_position(object), 0);
        }
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;

    #[test]
    fn uninitialized_and_retired_hud_slots_do_not_expose_payloads() {
        let sim_world = &mut ee_sim::World::new();
        use crate::hud::main_form_fields::{register_objects, remove_objects};
        let scope = crate::sim_world::WorldScope::read();
        let mut call = FormCallHead::new(&scope);
        let key = 0x7211;
        call.o.mForm = core::ptr::with_exposed_provenance_mut(key);
        register_objects(key);
        assert_eq!(mf_build_tech(&call), 0);
        assert!(!md_is_caster(&call, sim_world));
        build_set_queued(&call, true);
        remove_objects(key);
        assert_eq!(mf_build_tech(&call), 0);
        assert!(!md_is_caster(&call, sim_world));
        build_set_queued(&call, false);
        assert_eq!(mf_current_group(&call), 0);
        assert_eq!(mf_mouse_mode(&call), 0);
    }
}
