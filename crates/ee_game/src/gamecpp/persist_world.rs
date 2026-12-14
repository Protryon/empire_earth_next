//! The saved world's chunk (was EEPWorldHelper.cpp, 0x14bd64..0x14c6b1): the helper's constructors, `Load`, `Save`
//! and `Restore`, the teams' load and save, and the host of ee_sim's world_save.rs (the running state from save
//! 0.254 on: the unit chain, the stepped units, the forests, the computer players' schedule, the tiles', regions' and
//! players' units, the ghosts the goals hold, the other systems' parts), with its two parts of this file (the tech
//! nodes not allowed, 0.282; the tiles' terrain types, 0.283) and the loaded ghosts' making.
//!
//! The helper's plain members from `mTimeOfDay` to `mUsingCarbon` are read in place ([`EePWorldHelperFields`]).

#![allow(non_snake_case)]
// the C++'s `inMajorVersion <= 0` on unsigned versions, kept as written
#![allow(clippy::unnecessary_cast, clippy::missing_safety_doc, clippy::absurd_extreme_comparisons)]

use crate::gamecpp::pobj;
use std::ffi::c_void;

use ee_base::fs::CppFile;
use ee_sim::ai::next_game::schedule;
use ee_sim::app::active_ffi::{active_list, active_set_list, ee_app_active_set};
use ee_sim::astar::cm_file::ee_astar_cm_load_regions;
use ee_sim::astar::cm_io;
use ee_sim::astar::pm::{load_part, save_part, SavedPart};
use ee_sim::combat::regions::{regions_order, regions_restore};
use ee_sim::cp::player_game::{apply_loaded_zones, cp_state_block, LoadedCpBlock};
use ee_sim::save_versions::*;
use ee_sim::units::group_host::{ee_units_groups_load_active, ee_units_groups_save_active};
use ee_sim::units::player_save::EeUnitsPlayerSaveIo;
use ee_sim::units::save_prim::game::ee_units_save_primitive;
use ee_sim::units::world_save::*;
use ee_sim::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use ee_sim::world::view::MapView;

use super::persistent::{Pf, PF_BEYOND_END, PF_OK};
use super::P;

/// `EEPWorldHelper`'s members from `mTimeOfDay` (+0x1c) to `mUsingCarbon` (+0x3b), in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePWorldHelperFields {
    pub mTimeOfDay: f32,
    pub mZoom: f32,
    pub mGameSpeed: f32,
    pub mPopulationLimit: u32,
    pub mNumberOfWondersToWin: u32,
    pub mTownIDCounter: i32,
    pub mHerdIDCounter: u16,
    pub mC36: i8,
    pub mVictoryEnabled: bool,
    pub mUnitImprovementsAllowed: bool,
    pub mTeamsLocked: bool,
    pub mCheatsEnabled: bool,
    pub mUsingCarbon: bool,
}

/// The host's context: the file and its version (null at the first tick's restore).
#[derive(Default)]
struct PwCtx {
    file: P,
    major: u32,
    minor: u32,
}

/// `EEPWorldHelper::mScenarioManager` (after the tag; EESaveLoad.cpp's static_assert).
fn scenario_of<'a>(helper: P) -> &'a mut P {
    super::records::at_head_mut(helper, core::mem::size_of::<P>())
}

/// `&EEPWorldHelper::mTimeOfDay`: the plain members after the tag and the scenario manager (EESaveLoad.cpp's
/// static_assert).
fn fields(helper: P) -> *mut EePWorldHelperFields {
    (helper + 2 * std::mem::size_of::<P>()) as *mut EePWorldHelperFields
}

fn rts<'a>(u: P) -> &'a mut EeUnitsRtsUnitFields {
    // SAFETY: a live unit's RTSUnit record, used before the next C++ call that changes it
    crate::gamecpp::records::un_rts_mut(u)
}

fn unf<'a>(u: P) -> &'a mut EeUnitsUnitFields {
    crate::gamecpp::records::un(u)
}

fn cxf<'a>(cx: P) -> &'a mut EeUnitsComplexUnitFields {
    crate::gamecpp::records::cx(cx)
}

fn num_players() -> u32 {
    super::message::num_players()
}

/// `gWorld.mMap` (0: none).
fn map() -> P {
    super::map::world_map()
}

/// The map's `mSize` (tiles per side).
fn map_size(map: P) -> i64 {
    // SAFETY: the world's map, read on the thread that holds the world
    let token = crate::gamecpp::records::world_read();
    // SAFETY: as above
    { MapView::of(&token, map as u64) }.map_or(0, |m| m.size())
}

/// The map's `mTiles[i]`.
fn map_tile_at(map: P, i: i64) -> P {
    if map == 0 {
        return 0;
    }
    super::map::map_rts_tile(map, i)
}

fn player(i: u64) -> P {
    crate::gamecpp::records::g_player(i as usize)
}

/// `EEPlayer::GetUnit(id)` (rts units.rs, through the shims' FFI).
#[cfg(not(test))]
fn player_unit(pl: P, id: u32) -> P {
    ee_sim::units::player_units::player_unit(pl as u64, id) as usize
}
#[cfg(test)]
fn player_unit(_: P, _: u32) -> P {
    0
}

fn unit_id(u: P) -> u32 {
    rts(u).mUnitID
}

fn world_unit(id: u32) -> P {
    crate::gamecpp::gameops_direct::world_unit(0, &[id as i64], &[]) as usize
}

/// `EEPWorldHelper()`: no teams, improvements, team lock and cheats allowed.
pub(super) fn ee_gamecpp_pwh_init(helper: *mut c_void) {
    let helper = helper as P;
    *scenario_of(helper) = 0;
    super::teams::helper_new(helper);
    *super::records::at_head_mut::<EePWorldHelperFields>(fields(helper) as P, 0) = EePWorldHelperFields {
        mUnitImprovementsAllowed: true,
        mTeamsLocked: true,
        mCheatsEnabled: true,
        ..Default::default()
    };
}

/// `EEPWorldHelper(EEWorld&)`: the world's teams, time of day, zoom, speed, limits, victory and cheat settings and id
/// counters.
pub(super) fn ee_gamecpp_pwh_from_world(helper: *mut c_void, world: *mut c_void) {
    let (helper, w) = (helper as P, world as P);
    *scenario_of(helper) = 0;
    let f = super::records::at_head_mut::<EePWorldHelperFields>(fields(helper) as P, 0);
    f.mTimeOfDay = crate::gamecpp::records::world(w).mTimeOfDay;
    f.mZoom = super::camera_io::zoom();
    f.mGameSpeed = crate::gamecpp::records::world_rts(w).mGameSpeed;
    f.mPopulationLimit = crate::gamecpp::records::world_rts(w).mPopulationLimit as u32;
    f.mNumberOfWondersToWin = crate::gamecpp::records::world(w).mNumberOfWondersToWin;
    f.mC36 = 0;
    super::teams::helper_from_world(helper);
    let f = super::records::at_head_mut::<EePWorldHelperFields>(fields(helper) as P, 0);
    f.mVictoryEnabled = crate::gamecpp::records::world(w).mVictoryEnabled;
    f.mUnitImprovementsAllowed = crate::gamecpp::records::world(w).mUnitImprovementsAllowed;
    f.mTeamsLocked = crate::gamecpp::records::world(w).mTeamsLocked;
    f.mCheatsEnabled = crate::gamecpp::records::world(w).mCheatsEnabled;
    f.mTownIDCounter = crate::gamecpp::records::world(w).mTownIDCounter;
    f.mHerdIDCounter = crate::gamecpp::records::world(w).mHerdIDCounter;
    f.mUsingCarbon = crate::gamecpp::records::world(w).mUsingCarbon;
}

/// `EEPWorldHelper::Load`: the teams, world settings and id counters (the Carbon flag from 0.239 on), the running
/// state (from 0.254: world_save.rs), then the chat log and the main game form; only the form's error.
pub fn ee_gamecpp_pwh_load(helper: *mut c_void, major: u32, minor: u32, file: *mut c_void) -> i32 {
    let (helper, file) = (helper as P, Pf(file as P));
    super::teams::helper_load(helper, major, minor, file);
    let f = super::records::at_head_mut::<EePWorldHelperFields>(fields(helper) as P, 0);
    file.read_ulong(&mut f.mNumberOfWondersToWin);
    file.read_f32(&mut f.mTimeOfDay);
    file.read_i8(&mut f.mC36);
    file.read_f32(&mut f.mZoom);
    file.read_ulong(&mut f.mPopulationLimit);
    file.read_f32(&mut f.mGameSpeed);
    file.read_bool(&mut f.mVictoryEnabled);
    file.read_bool(&mut f.mUnitImprovementsAllowed);
    file.read_bool(&mut f.mTeamsLocked);
    file.read_bool(&mut f.mCheatsEnabled);
    file.read_long(&mut f.mTownIDCounter);
    file.read_u16(&mut f.mHerdIDCounter);
    if major <= 0 && minor < 0xef {
        f.mUsingCarbon = false;
    } else {
        file.read_bool(&mut f.mUsingCarbon);
    }
    if EESaveHasLiveState(major, minor) {
        let mut ctx = PwCtx { file: file.0, major, minor };
        load_live(&mut ctx);
    }
    chat_log_io(file, false);
    main_form_io(file, major, minor, false)
}

#[cfg(not(test))]
fn chat_log_io(file: Pf, save: bool) {
    crate::screens::chat_log_ffi::chat_log_io(file, save);
}

#[cfg(test)]
fn chat_log_io(_file: Pf, _save: bool) {}

/// `gUIManager->GetMainGameForm()->Load` / `Save`: its two blinking flags (screens hud_more_ffi.rs).
fn main_form_io(file: Pf, major: u32, minor: u32, save: bool) -> i32 {
    #[cfg(not(test))]
    {
        let (mut info, mut button) =
            crate::gamecpp::records::with_main_form(|f| (f.mInfoBlinking, f.mIsButtonBlinking))
                .expect("the main game form");
        if save {
            crate::screens::hud_more_ffi::ee_screens_mff_save(info, button, file.0) as i32
        } else {
            let result = crate::screens::hud_more_ffi::ee_screens_mff_load(
                &mut info,
                &mut button,
                major as u32,
                minor as u32,
                file.0,
            );
            crate::gamecpp::records::with_main_form(|f| (f.mInfoBlinking, f.mIsButtonBlinking) = (info, button));
            result as i32
        }
    }
    #[cfg(test)]
    {
        let _ = (file, major, minor, save);
        0
    }
}

/// `EEPWorldHelper::Save`: as Load's order (the Carbon flag always), the running state, the chat log and the main game
/// form; only the form's error.
pub fn ee_gamecpp_pwh_save(helper: *mut c_void, major: u32, minor: u32, file: *mut c_void) -> i32 {
    let (helper, file) = (helper as P, Pf(file as P));
    super::teams::helper_save(helper, file);
    let f = *super::records::at_head_mut::<EePWorldHelperFields>(fields(helper) as P, 0);
    file.write_ulong(f.mNumberOfWondersToWin);
    file.write_f32(f.mTimeOfDay);
    file.write_i8(f.mC36);
    file.write_f32(f.mZoom);
    file.write_ulong(f.mPopulationLimit);
    file.write_f32(f.mGameSpeed);
    file.write_bool(f.mVictoryEnabled);
    file.write_bool(f.mUnitImprovementsAllowed);
    file.write_bool(f.mTeamsLocked);
    file.write_bool(f.mCheatsEnabled);
    file.write_long(f.mTownIDCounter);
    file.write_u16(f.mHerdIDCounter);
    file.write_bool(f.mUsingCarbon);
    if EESaveHasLiveState(major, minor) {
        let mut ctx = PwCtx { file: file.0, major, minor };
        save_live(&mut ctx);
    }
    chat_log_io(file, true);
    main_form_io(file, major, minor, true)
}

/// `EEPWorldHelper::Restore`: the loaded teams, world settings and id counters into the game state (and its scenario
/// manager, if any).
pub fn ee_gamecpp_pwh_restore(helper: *mut c_void, state: *mut c_void) {
    let (helper, st) = (helper as P, state as P);
    let scenario = *scenario_of(helper);
    if scenario != 0 {
        super::persist_save::set_scenario(st, scenario);
    }
    super::teams::helper_to_state(helper);
    let f = *super::records::at_head_mut::<EePWorldHelperFields>(fields(helper) as P, 0);
    let t = crate::gamecpp::records::state_mut(st);
    let o = crate::gamecpp::records::at_head_mut::<ee_sim::app::options_fields::EeAppOptionsFields>(
        crate::gamecpp::records::state_options_ptr(st),
        0,
    );
    o.mWondersForVictory = f.mNumberOfWondersToWin;
    t.mTimeOfDay = f.mTimeOfDay;
    t.mC4FA = f.mC36;
    t.mZoom = f.mZoom;
    o.mUnitLimit = f.mPopulationLimit;
    t.mGameSpeed = f.mGameSpeed;
    o.mVictory = f.mVictoryEnabled;
    t.mUnitImprovementsAllowed = f.mUnitImprovementsAllowed;
    o.mCheatCodes = f.mCheatsEnabled;
    t.mTeamsLocked = f.mTeamsLocked;
    t.mTownIDCounter = f.mTownIDCounter;
    t.mHerdIDCounter = f.mHerdIDCounter as i16;
    t.mUsingCarbon = f.mUsingCarbon;
}

fn predicate(feature: SaveFeature) -> fn(u32, u32) -> bool {
    match feature {
        SaveFeature::RunningState => EESaveHasRunningState,
        SaveFeature::RegionOrder => EESaveHasRegionOrder,
        SaveFeature::ExperimentTimers => EESaveHasExperimentTimers,
        SaveFeature::Towns => EESaveHasTowns,
        SaveFeature::TownAreas => EESaveHasTownAreas,
        SaveFeature::Ghosts => EESaveHasGhosts,
        SaveFeature::GhostResources => EESaveHasGhostResources,
        SaveFeature::GoalGhosts => EESaveHasGoalGhosts,
        SaveFeature::ContinentRegions => EESaveHasContinentRegions,
        SaveFeature::ResourceState => EESaveHasResourceState,
        SaveFeature::PlayerUnitOrder => EESaveHasPlayerUnitOrder,
        SaveFeature::PathSearches => EESaveHasPathSearches,
        SaveFeature::ActiveGroups => EESaveHasActiveGroups,
        SaveFeature::GraphSearches => EESaveHasGraphSearches,
        SaveFeature::TechAllowed => EESaveHasTechAllowed,
        SaveFeature::TileTypes => EESaveHasTileTypes,
    }
}

/// The area effects' part (`EEAELoadRunningState` / `EEAESaveRunningState`: screens civ_whole_ffi.rs); None for
/// another part. A save's result is 0.
fn area_effects_part(file: *mut c_void, load: bool, which: WorldPart) -> Option<i64> {
    if which != WorldPart::AreaEffects {
        return None;
    }
    #[cfg(not(test))]
    {
        if load {
            return Some(crate::screens::civ_whole_ffi::ee_screens_aes_load(file) as i64);
        }
        crate::screens::civ_whole_ffi::ee_screens_aes_save(file);
    }
    #[cfg(test)]
    let _ = (file, load);
    Some(0)
}

/// `EESaveFilePrimitive`: the file primitives on the saved game's `FSFile` (the index unused).
fn file_primitive(
    file: ee_sim::units::player_save::SaveCtx,
    op: i32,
    _index: u32,
    io: &mut EeUnitsPlayerSaveIo,
) -> i32 {
    ee_units_save_primitive(file, op, io)
}

/// The parts whose load and save are Rust's: the path manager's three (`EEPathManager::LoadRunningState` ..
/// `SaveGraphSearches`), the computer players' two state blocks (`EECPLoad/SaveExperimentTimers`,
/// `EECPLoad/SaveResourceState`), the continent regions (`EELoad/SaveContinentRegions`) and the active groups
/// (`EELoad/SaveActiveGroups`); a save's result is 0, as the C++ calls' was dropped. None for the other parts.
fn rust_part(file: *mut c_void, load: bool, which: WorldPart) -> Option<i64> {
    let path = |part: SavedPart| {
        if load {
            i64::from(load_part(part, CppFile(file)).err().unwrap_or(0))
        } else {
            save_part(part, CppFile(file));
            0
        }
    };
    let state = |what: u32| {
        // SAFETY: the saved game's file and its primitives
        let (r, loaded) = crate::sim_world::with_world_mut(|world| {
            cp_state_block(world, file as u64, what + load as u32, file_primitive)
        });
        if let Some(block) = loaded {
            ee_sim::world::game_hooks::after_load_world(Box::new(move |w| match block {
                LoadedCpBlock::Timers => w.cp_timers.apply_loaded_timers(),
                LoadedCpBlock::Claims(zones) => {
                    w.cp_timers.apply_loaded_claims();
                    apply_loaded_zones(w, zones);
                }
            }));
        }
        if load {
            i64::from(r)
        } else {
            0
        }
    };
    // SAFETY (the calls below): the saved game's file, its primitives and the game's continent record
    Some(match which {
        WorldPart::PathRunning => path(SavedPart::Running),
        WorldPart::PathSearches => path(SavedPart::Searches),
        WorldPart::GraphSearches => path(SavedPart::GraphSearches),
        WorldPart::ExperimentTimers => state(0),
        WorldPart::ResourceState => state(2),
        WorldPart::ContinentRegions if load => ({ ee_astar_cm_load_regions(file) }) as i64,
        WorldPart::ContinentRegions => {
            ee_sim::astar::world_view::registered().save_regions(file);
            0
        }
        WorldPart::ActiveGroups if load => ({ ee_units_groups_load_active(file, file_primitive) }) as i64,
        WorldPart::ActiveGroups => {
            ee_units_groups_save_active(file, file_primitive);
            0
        }
        _ => return None,
    })
}

fn part(ctx: &PwCtx, load: bool, which: WorldPart, town_areas: bool) -> i64 {
    #[cfg(test)]
    let _ = town_areas;
    let file = Pf(ctx.file);
    match which {
        WorldPart::TechAllowed => {
            if load {
                return load_tech_allowed(file);
            }
            save_tech_allowed(file);
            0
        }
        WorldPart::TileTypes => {
            if load {
                return load_tile_types(file);
            }
            save_tile_types(file);
            0
        }
        // `EELoadTowns` (the pending towns dropped at the loaded game's first tick) / `EESaveTowns` (ee_sim town_save.rs)
        #[cfg(not(test))]
        WorldPart::Towns if load => {
            let (r, pending) = ee_sim::units::town_save::load_file(file.0, town_areas);
            if pending {
                crate::physics::after_load_rust(Box::new(ee_sim::units::town_save::ee_units_towns_clear));
            }
            r as i64
        }
        #[cfg(not(test))]
        WorldPart::Towns => {
            ee_sim::units::town_save::save_file(file.0);
            0
        }
        _ => rust_part(file.0 as *mut c_void, load, which)
            .or_else(|| area_effects_part(file.0 as *mut c_void, load, which))
            .unwrap_or(0),
    }
}

impl ee_sim::units::player_save::PlayerSaveHost for PwCtx {
    fn call(&mut self, op: i32, _index: u32, io: &mut EeUnitsPlayerSaveIo) -> i32 {
        ee_units_save_primitive(ee_sim::units::player_save::SaveCtx(self.file), op, io)
    }
}
impl WorldHost for PwCtx {
    fn has(&self, feature: SaveFeature) -> bool {
        predicate(feature)(self.major, self.minor)
    }
    fn load_part(&mut self, section: WorldPart, town_areas: bool) -> i32 {
        part(self, true, section, town_areas) as i32
    }
    fn save_part(&mut self, section: WorldPart) {
        part(self, false, section, false);
    }
    fn after_load(&mut self, pending: Pending) {
        // Only the owned record survives until the first tick. The file has closed.
        ee_sim::world::game_hooks::after_load(
            ee_sim::world::game_hooks::LoadPhase::Restore,
            Box::new(move || restore(&mut PwCtx::default(), &pending)),
        );
    }
    fn debug(&mut self, text: &str) {
        ee_base::error::debug_out(text.as_bytes());
    }
    fn unit_id(&self, unit: u64) -> u32 {
        unit_id(unit as P)
    }
    fn chain(&self) -> Vec<u64> {
        let mut chain = Vec::new();
        let mut c = super::records::world_units_first();
        while c != 0 {
            chain.push(c as u64);
            c = super::records::unit_tile_next(c);
        }
        chain
    }
    fn unit(&self, id: u32) -> u64 {
        world_unit(id) as u64
    }
    fn in_chain(&self, unit: u64) -> bool {
        let u = unit as P;
        super::records::try_with_unit(u, |unit| unit.tile_node)
            .flatten()
            .is_some_and(|l| l.prev != 0 || super::records::world_units_first() == u)
    }
    fn tile_x(&self, unit: u64) -> i32 {
        rts(unit as P).mTileX as i32
    }
    fn link(&mut self, unit: u64, previous: u64) {
        let to = if previous != 0 { previous as P } else { ee_sim::units::placement::HEAD };
        ee_sim::units::placement::link(unit, to);
    }
    fn complex(&self, id: u32) -> u64 {
        let u = world_unit(id);
        if u != 0 && rts(u).mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT {
            u as u64
        } else {
            0
        }
    }
    fn step_list(&self, list: u32) -> Vec<u64> {
        active_list(list).into_iter().map(|id| crate::rts::units::ee_rts_unit_resolve(id) as u64).collect()
    }
    fn set_step_list(&mut self, list: u32, units: &[u64]) {
        let ids: Vec<_> = units.iter().map(|&u| super::unit_id(u as P) as u32).collect();
        active_set_list(list, &ids);
    }
    // The stepped list holds a second reference. Pending changes hold just one.
    fn drop_step(&mut self, list: u32, unit: u64) {
        let cx = unit as P;
        super::unit_dereference(cx);
        if list == 0 {
            super::unit_dereference(cx);
            ee_app_active_set(unit_id(cx), false);
        }
    }
    fn add_step(&mut self, list: u32, unit: u64) {
        let cx = unit as P;
        super::unit_reference(cx);
        if list == 0 {
            super::unit_reference(cx);
            ee_app_active_set(unit_id(cx), true);
        }
    }
    fn forests(&self) -> Vec<u64> {
        cm_io::forests()
    }
    fn renewal(&self, forest: u64) -> u32 {
        cm_io::forest_next_renewal(forest)
    }
    fn forest_tiles(&self, forest: u64) -> Vec<(i32, i32)> {
        cm_io::area_tile_points(forest).iter().map(|p| (p.x as i32, p.y as i32)).collect()
    }
    fn forest_at(&self, x: i32, y: i32) -> u64 {
        ee_sim::astar::world_view::registered().area_at(ee_sim::astar::cm_queries::CmArea::Forest, x, y)
    }
    fn set_renewal(&mut self, forest: u64, time: u32) {
        cm_io::set_forest_next_renewal(forest, time);
    }
    fn forest_size(&self, forest: u64) -> usize {
        cm_io::area_tile_count(forest) as usize
    }
    fn ai_schedule(&self) -> (u32, u32, u32) {
        schedule::snapshot()
    }
    fn set_ai_schedule(&mut self, next: u32, time: u32) {
        schedule::restore(next, time);
    }
    fn tile_count(&self) -> u32 {
        let m = map();
        if m == 0 {
            return 0;
        }
        let size = map_size(m);
        (size * size) as u32
    }
    fn tile_units(&self, index: u32) -> Vec<u64> {
        let t = map_tile_at(map(), i64::from(index));
        if t == 0 {
            return Vec::new();
        }
        super::records::at_head_mut::<ee_sim::world::Tile>(t, 0).units().to_vec()
    }
    fn set_tile_units(&mut self, index: u32, units: &[u64]) {
        let t = map_tile_at(map(), i64::from(index));
        if t != 0 {
            let tile = super::records::at_head_mut::<ee_sim::world::Tile>(t, 0);
            for (slot, &unit) in units.iter().enumerate() {
                tile.set_unit_at(slot, unit);
            }
        }
    }
    fn region_order(&self) -> Vec<u32> {
        let m = map();
        regions_order((m != 0).then(|| crate::rts::map::map(m)).and_then(|m| m.unit_regions_ref()))
    }
    fn restore_region(&mut self, index: u32, ids: &[u32]) -> i32 {
        let m = map();
        regions_restore((m != 0).then(|| crate::rts::map::map_mut(m)).and_then(|m| m.unit_regions_mut()), index, ids)
    }
    fn ghosts(&self) -> (Vec<u64>, usize) {
        let (dead, simple) = gather_ghosts();
        let complex = dead.len();
        (dead.into_iter().chain(simple).map(|u| u as u64).collect(), complex)
    }
    fn ghost_fields(&self, unit: u64, complex: bool) -> EeUnitsWorldGhost {
        let u = unit as P;
        let r = *rts(u);
        let class = super::records::unit_class(u);
        let pl = super::records::unit_player(u);
        let f = *unf(u);
        let mut ghost = EeUnitsWorldGhost {
            id: r.mUnitID as u32,
            unit_type: if class != 0 { super::records::uc(class).mUnitType as u32 } else { u32::MAX },
            player: if pl != 0 { super::records::pl_rts_mut(pl).mPlayerID as u32 } else { u32::MAX },
            hit_points: f.mHitPoints as i32,
            tile_x: r.mTileX as i32,
            tile_y: r.mTileY as i32,
            resource_type: f.mResourceType as u32,
            resource_amount: f.mResourceAmount as i32,
            is_complex: complex,
            ..Default::default()
        };
        if complex {
            ghost.is_built = cxf(u).mIsBuilt;
            ghost.placement = super::gameops_direct::cx_location(u).m;
        }
        ghost
    }
    fn dereference(&mut self, unit: u64) {
        super::unit_dereference(unit as P);
    }
    fn player_count(&self) -> u32 {
        num_players()
    }
    fn player_unit(&self, index: u32, id: u32) -> u64 {
        let pl = player(u64::from(index));
        if pl != 0 {
            player_unit(pl, id) as u64
        } else {
            0
        }
    }
    fn player_units(&self, index: u32) -> Vec<u64> {
        let pl = player(u64::from(index));
        let mut units = Vec::new();
        let mut owned = if pl != 0 { pobj(pl).mFirstUnit.raw() } else { 0 };
        while owned != 0 {
            units.push(owned as u64);
            owned = super::records::unit_next(owned);
        }
        units
    }
    fn set_player_buckets(&mut self, index: u32, heads: &[(usize, u64)]) {
        use ee_sim::units::player_objects::{buckets_of, EeRtsUnitBucket};
        let pl = player(u64::from(index));
        let buckets = buckets_of(pl) as P;
        for &(bucket, first) in heads {
            super::records::at_head_mut::<EeRtsUnitBucket>(buckets, bucket * core::mem::size_of::<EeRtsUnitBucket>())
                .first = first as usize;
        }
    }
    fn set_player_list(&mut self, index: u32, order: &[u64]) {
        let pl = player(u64::from(index));
        let n = order.len();
        crate::gamecpp::records::with_units_mut(|units| {
            let ids: Vec<Option<ee_sim::ids::UnitId>> = order.iter().map(|&h| units.id_of_handle(h as u64)).collect();
            for i in 0..n {
                if let Some(id) = ids[i] {
                    if let Some(u) = units.get_mut(id) {
                        u.rts.mPrevious = if i > 0 { ids[i - 1] } else { None };
                        u.rts.mNext = if i + 1 < n { ids[i + 1] } else { None };
                    }
                }
            }
        });
        let ends = pobj(pl);
        ends.mFirstUnit =
            ee_sim::units::player_objects::UnitPtrHandle::from_raw(if n == 0 { 0 } else { order[0] as P });
        ends.mLastUnit =
            ee_sim::units::player_objects::UnitPtrHandle::from_raw(if n == 0 { 0 } else { order[n - 1] as P });
    }
}
fn add_held_ghost(u: P, complex: &mut Vec<P>, simple: &mut Vec<P>) {
    if u == 0 || world_unit(unit_id(u)) == u {
        return;
    }
    let cx = super::complex_cast(u); // (a removed unit's store fields read 0)
    if cx != 0 {
        if !complex.contains(&cx) {
            complex.push(cx);
        }
    } else if !simple.contains(&u) {
        simple.push(u);
    }
}

/// 0.262: the dead attackers the units hold, then (0.272, 0.275) the goals' resources, drop sites and attack targets
/// out of the world: the complex ones first, then the simple ones.
fn gather_ghosts() -> (Vec<P>, Vec<P>) {
    let mut dead: Vec<P> = Vec::new();
    let mut simple: Vec<P> = Vec::new();
    let players = num_players();
    for p in 0..players as u64 {
        let pl = player(p);
        let mut u = if pl != 0 { pobj(pl).mFirstUnit.raw() } else { 0 };
        while u != 0 {
            let cx = crate::gamecpp::records::complex_of(u);
            let attacker = if cx != 0 { crate::gamecpp::records::unit_handle_opt(cxf(cx).mLastAttacker) } else { 0 };
            if !(attacker == 0 || world_unit(unit_id(attacker)) == attacker || dead.contains(&attacker)) {
                dead.push(attacker);
            }
            u = crate::gamecpp::records::unit_next(u);
        }
    }
    for p in 0..players as u64 {
        let pl = player(p);
        let mut u = if pl != 0 { pobj(pl).mFirstUnit.raw() } else { 0 };
        while u != 0 {
            let cx = crate::gamecpp::records::complex_of(u);
            let queues = if cx != 0 { crate::gamecpp::gameops_direct::cx_num_goal_queues(cx, &[], &[]) } else { 0 };
            for q in 0..queues {
                let goals = super::goal_queue(cx, q as usize).len() as i64;
                for g in 0..goals {
                    let goal = super::goal_queue(cx, q as usize).goal(g as usize).unwrap_or(0) as P;
                    let attack = super::goal_cast(goal, 2);
                    if attack != 0 {
                        add_held_ghost(
                            ee_sim::combat::goal_attack::ee_combat_attack_of(attack as u64).target as P,
                            &mut dead,
                            &mut simple,
                        );
                    } else {
                        let gather = crate::gamecpp::gameops_direct::pw_gather_goal(goal);
                        if gather != 0 {
                            let (resource, storage) = crate::gamecpp::gameops_direct::pw_gather_units(gather);
                            add_held_ghost(resource, &mut dead, &mut simple);
                            add_held_ghost(storage, &mut dead, &mut simple);
                        }
                    }
                }
            }
            u = crate::gamecpp::records::unit_next(u);
        }
    }
    (dead, simple)
}

/// The ids of a player's tech tree nodes (`GetNodeIDs`), with the tree (0 for none).
fn tree_ids(pl: P) -> (P, Vec<i32>) {
    let tree = if pl != 0 { crate::tech_tree::objects::player_tree(pl) } else { 0 };
    let ids = if tree != 0 { crate::tech_tree::host::node_ids(tree) } else { Vec::new() };
    (tree, ids)
}

/// 0.282 (EESaveHasTechAllowed): per player, the sorted ids of its tech nodes that are not allowed (EETechTreeNode::
/// mIsAllowed false); they go back at the first tick, after the load's own passes.
fn save_tech_allowed(file: Pf) -> i64 {
    let players = num_players();
    let mut r = file.write_ulong(players);
    let mut p = 0;
    while p < players && r == PF_OK {
        let (tree, ids) = tree_ids(player(p as u64));
        let mut off: Vec<i32> = Vec::new();
        for &id in &ids {
            let node = crate::tech_tree::objects::get(tree, id as i32);
            if node.is_some_and(|n| !crate::tech_tree::objects::allowed(n)) {
                off.push(id);
            }
        }
        off.sort();
        r = file.write_ulong(off.len() as u32);
        let mut k = 0;
        while k < off.len() && r == PF_OK {
            r = file.write_long(off[k]);
            k += 1;
        }
        p += 1;
    }
    r
}

fn apply_tech_allowed(lists: &[Vec<i32>]) {
    let players = num_players() as usize;
    for (p, off) in lists.iter().enumerate().take(players) {
        let (tree, ids) = tree_ids(player(p as u64));
        if tree == 0 {
            continue;
        }
        for &id in &ids {
            if let Some(node) = crate::tech_tree::objects::get(tree, id as i32) {
                crate::tech_tree::objects::set_allowed(node, off.binary_search(&id).is_err());
            }
        }
    }
}

fn load_tech_allowed(file: Pf) -> i64 {
    let mut lists: Vec<Vec<i32>> = Vec::new();
    let mut players: u32 = 0;
    let mut r = file.read_ulong(&mut players);
    let mut p = 0;
    while p < players && r == PF_OK {
        let mut count: u32 = 0;
        r = file.read_ulong(&mut count);
        let mut list = Vec::new();
        let mut k = 0;
        while k < count && r == PF_OK {
            let mut id: i32 = 0;
            r = file.read_long(&mut id);
            list.push(id);
            k += 1;
        }
        list.sort();
        lists.push(list);
        p += 1;
    }
    if r != PF_OK {
        return r;
    }
    crate::physics::after_load_rust(Box::new(move || apply_tech_allowed(&lists)));
    PF_OK
}

/// 0.283 (EESaveHasTileTypes): the saved terrain types back on the map's tiles (row by row; -1 leaves a tile).
fn apply_tile_types(types: &[i32]) {
    let map = map();
    if map == 0 {
        return;
    }
    let size = map_size(map) as i32;
    if types.len() as i32 != size.wrapping_mul(size) {
        return;
    }
    for y in 0..size {
        for x in 0..size {
            let tile = crate::gamecpp::gameops_direct::map_tile(0, &[x as i64, y as i64], &[]) as usize;
            let t = types[(y * size + x) as usize];
            if tile != 0 && t >= 0 {
                super::map::tile_set_terrain_type(tile, t);
            }
        }
    }
}

/// 0.283: every map tile's terrain type, row by row (y outer, x inner), as runs of a count and a type (-1: no tile).
fn save_tile_types(file: Pf) -> i64 {
    let map = map();
    let size: i32 = if map != 0 { map_size(map) as i32 } else { 0 };
    let mut r = file.write_long(size);
    let mut run: u32 = 0;
    let mut run_type: i32 = -1;
    let mut i: i32 = 0;
    while i < size * size && r == PF_OK {
        let tile = crate::gamecpp::gameops_direct::map_tile(0, &[(i % size) as i64, (i / size) as i64], &[]) as usize;
        let t: i32 = if tile != 0 { super::map::tile_terrain_type(tile) as i32 } else { -1 };
        if run != 0 && t != run_type {
            r = file.write_ulong(run);
            if r == PF_OK {
                r = file.write_long(run_type);
            }
            run = 0;
        }
        run_type = t;
        run += 1;
        i += 1;
    }
    if run != 0 && r == PF_OK {
        r = file.write_ulong(run);
        if r == PF_OK {
            r = file.write_long(run_type);
        }
    }
    r
}

fn load_tile_types(file: Pf) -> i64 {
    let mut size: i32 = 0;
    let mut r = file.read_long(&mut size);
    if r != PF_OK {
        return r;
    }
    if !(0..=0x4000).contains(&size) {
        return PF_BEYOND_END;
    }
    let total = (size * size) as usize;
    let mut types: Vec<i32> = Vec::with_capacity(total);
    while types.len() < total && r == PF_OK {
        let mut run: u32 = 0;
        let mut t: i32 = -1;
        r = file.read_ulong(&mut run);
        if r == PF_OK {
            r = file.read_long(&mut t);
        }
        if r == PF_OK && (run == 0 || run as usize > total - types.len()) {
            r = PF_BEYOND_END;
        }
        if r == PF_OK {
            types.extend(std::iter::repeat_n(t, run as usize));
        }
    }
    if r != PF_OK {
        return r;
    }
    apply_tile_types(&types);
    crate::physics::after_load_rust(Box::new(move || apply_tile_types(&types)));
    PF_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helper_fields_mirror_the_class() {
        // +0x1c..+0x3b on the 32-bit original: 0x20 bytes from mTimeOfDay
        let l = std::mem::size_of::<u32>();
        let f = EePWorldHelperFields::default();
        let base = &f as *const _ as usize;
        assert_eq!(&f.mUsingCarbon as *const _ as usize - base, if l == 4 { 0x1f } else { 0x2f });
        assert_eq!(&f.mHerdIDCounter as *const _ as usize - base, if l == 4 { 0x18 } else { 0x28 });
    }

    #[test]
    fn version_predicates_start_on_the_first_supported_minor() {
        use SaveFeature::*;
        for (feature, minor) in [
            (RunningState, 256),
            (RegionOrder, 257),
            (ExperimentTimers, 258),
            (Towns, 260),
            (Ghosts, 262),
            (ContinentRegions, 263),
            (ResourceState, 265),
            (TownAreas, 268),
            (PlayerUnitOrder, 270),
            (GhostResources, 272),
            (GoalGhosts, 275),
            (PathSearches, 276),
            (GraphSearches, 278),
            (ActiveGroups, 279),
            (TechAllowed, 282),
            (TileTypes, 283),
        ] {
            let mut ctx = PwCtx { minor: minor - 1, ..Default::default() };
            assert!(!ctx.has(feature), "{feature:?}");
            ctx.minor = minor;
            assert!(ctx.has(feature), "{feature:?}");
        }
    }
    #[test]
    fn area_effects_only_handles_its_own_section() {
        use WorldPart::*;
        for part in [
            PathRunning,
            AreaEffects,
            ExperimentTimers,
            Towns,
            ContinentRegions,
            ResourceState,
            PathSearches,
            ActiveGroups,
            GraphSearches,
            TechAllowed,
            TileTypes,
        ] {
            assert_eq!(area_effects_part(std::ptr::null_mut(), true, part).is_some(), part == AreaEffects);
        }
    }
}
