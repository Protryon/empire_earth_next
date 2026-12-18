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

use std::ffi::c_void;

use ee_base::fs::FileHandle;
use ee_sim::ai::next_game::schedule;
use ee_sim::astar::cm_file;
use ee_sim::astar::cm_io;
use ee_sim::astar::pm::{CFile, LoadedPaths, SavedPart};
use ee_sim::cp::player_game::{experiment_timers, resource_state};
use ee_sim::save_versions::*;
use ee_sim::units::group_host::{ee_units_groups_save_active, read_active_groups};
use ee_sim::units::world_save::*;
#[cfg(test)]
use ee_sim::world::game_hooks::LoadQueue;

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

/// The file, version and session for one load or save.
#[derive(Default)]
struct PwCtx<'a> {
    owner: Option<&'a crate::sim_world::WorldCell>,
    file: FileHandle,
    major: u32,
    minor: u32,
}

impl<'a> PwCtx<'a> {
    fn new(file: FileHandle, major: u32, minor: u32, owner: &'a crate::sim_world::WorldCell) -> Self {
        Self { file, major, minor, owner: Some(owner) }
    }

    fn owner(&self) -> &'a crate::sim_world::WorldCell {
        self.owner.expect("a live world block needs its source or destination")
    }
}

use super::persistent::{set_world_scenario, with_world_fields, world_scenario};

fn unit_id(u: P, sim_world: &ee_sim::World) -> u32 {
    crate::gamecpp::records::with_unit(u, |rec| rec.rts.mUnitID, sim_world)
}

fn world_unit(id: u32, sim_world: &ee_sim::World) -> P {
    crate::gamecpp::gameops_direct::world_unit(0, &[id as i64], &[], sim_world) as usize
}

/// `EEPWorldHelper()`: no teams, improvements, team lock and cheats allowed.
pub(super) fn ee_gamecpp_pwh_init(helper: *mut c_void) {
    let helper = helper as P;
    set_world_scenario(helper, 0);
    super::teams::helper_new(helper);
    with_world_fields(helper, |f| {
        *f = EePWorldHelperFields {
            mUnitImprovementsAllowed: true,
            mTeamsLocked: true,
            mCheatsEnabled: true,
            ..Default::default()
        }
    });
}

/// `EEPWorldHelper(EEWorld&)`: the world's teams, time of day, zoom, speed, limits, victory and cheat settings and id
/// counters.
pub(super) fn ee_gamecpp_pwh_from_world(
    owner: &crate::sim_world::WorldCell,
    helper: *mut c_void,
    world: *mut c_void,
    camera: &ee_sim::world::camera_targets::CameraTargets,
    sim_world: &ee_sim::World,
) {
    let helper = helper as P;
    let _ = world;
    set_world_scenario(helper, 0);
    let (world, rts, zoom) = (
        crate::gamecpp::records::world_fields(&sim_world.shared),
        crate::gamecpp::records::world_rts(&sim_world.shared),
        camera.zoom(),
    );
    with_world_fields(helper, |f| {
        f.mTimeOfDay = world.mTimeOfDay;
        f.mZoom = zoom;
        f.mGameSpeed = rts.mGameSpeed;
        f.mPopulationLimit = rts.mPopulationLimit as u32;
        f.mNumberOfWondersToWin = world.mNumberOfWondersToWin;
        f.mC36 = 0;
    });
    let ids = super::teams::helper_from_world(owner, helper, sim_world);
    let world = crate::gamecpp::records::world_fields(&sim_world.shared);
    with_world_fields(helper, |f| {
        f.mVictoryEnabled = world.mVictoryEnabled;
        f.mUnitImprovementsAllowed = world.mUnitImprovementsAllowed;
        f.mTeamsLocked = world.mTeamsLocked;
        f.mCheatsEnabled = world.mCheatsEnabled;
        f.mTownIDCounter = ids.town;
        f.mHerdIDCounter = ids.herd;
        f.mUsingCarbon = world.mUsingCarbon;
    });
}

/// `EEPWorldHelper::Load`: the teams, world settings and id counters (the Carbon flag from 0.239 on), the running
/// state (from 0.254: world_save.rs), then the chat log and the main game form; only the form's error.
pub(super) fn ee_gamecpp_pwh_load(
    helper: *mut c_void,
    major: u32,
    minor: u32,
    file: FileHandle,
    destination: super::persistent::LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let (helper, file) = (helper as P, Pf(file));
    super::teams::helper_load(helper, major, minor, file);
    with_world_fields(helper, |f| load_fields(f, major, minor, file));
    if EESaveHasLiveState(major, minor) {
        let mut ctx = PwCtx::new(file.0, major, minor, destination.owner);
        load_live(&mut ctx, sim_world);
    }
    chat_log_io(file, false);
    main_form_io(file, major, minor, false)
}

/// The helper's plain members as Load reads them (the Carbon flag from 0.239 on).
fn load_fields(f: &mut EePWorldHelperFields, major: u32, minor: u32, file: Pf) {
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
pub(super) fn ee_gamecpp_pwh_save(
    helper: *mut c_void,
    major: u32,
    minor: u32,
    file: FileHandle,
    source: Option<&'static crate::sim_world::WorldCell>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let (helper, file) = (helper as P, Pf(file));
    super::teams::helper_save(helper, file);
    let f = with_world_fields(helper, |f| *f);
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
        let Some(source) = source else {
            return super::persistent::PF_FAILED as i32;
        };
        let mut ctx = PwCtx::new(file.0, major, minor, source);
        save_live(&mut ctx, sim_world);
    }
    chat_log_io(file, true);
    main_form_io(file, major, minor, true)
}

/// `EEPWorldHelper::Restore`: the loaded teams, world settings and id counters into the game state (and its scenario
/// manager, if any).
pub fn ee_gamecpp_pwh_restore(
    owner: &crate::sim_world::WorldCell,
    helper: *mut c_void,
    state: *mut c_void,
    sim_world: &mut ee_sim::World,
) {
    let (helper, st) = (helper as P, state as P);
    let scenario = world_scenario(helper);
    if scenario != 0 {
        super::persist_save::set_scenario(owner, st, scenario, sim_world);
    }
    super::teams::helper_to_state(helper);
    let f = with_world_fields(helper, |f| *f);
    crate::gamecpp::records::edit_state_options(st, |o| {
        o.mWondersForVictory = f.mNumberOfWondersToWin;
        o.mUnitLimit = f.mPopulationLimit;
        o.mVictory = f.mVictoryEnabled;
        o.mCheatCodes = f.mCheatsEnabled;
    });
    crate::gamecpp::records::edit_state(st, |t| {
        t.mTimeOfDay = f.mTimeOfDay;
        t.mC4FA = f.mC36;
        t.mZoom = f.mZoom;
        t.mGameSpeed = f.mGameSpeed;
        t.mUnitImprovementsAllowed = f.mUnitImprovementsAllowed;
        t.mTeamsLocked = f.mTeamsLocked;
        t.mTownIDCounter = f.mTownIDCounter;
        t.mHerdIDCounter = f.mHerdIDCounter as i16;
        t.mUsingCarbon = f.mUsingCarbon;
    });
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
        SaveFeature::GhostScale => EESaveHasGhostScale,
    }
}

/// The area effects' part (`EEAELoadRunningState` / `EEAESaveRunningState`: ee_sim area_effect_save.rs); None for
/// another part. A save's result is 0.
fn area_effects_part(
    ctx: &PwCtx<'_>,
    file: FileHandle,
    load: bool,
    which: WorldPart,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    if which != WorldPart::AreaEffects {
        return None;
    }
    #[cfg(not(test))]
    {
        let mut io = ee_base::fs::field_io::FileFieldIo(file);
        if load {
            let decoded = ee_sim::tech::area_effect_save::EeAreaEffectRunning::load_from(&mut io);
            return Some(i64::from(
                decoded.map_or_else(|code| code, |state| WorldBlock::Areas(state).transfer(ctx, sim_world)),
            ));
        }
        // The active list, effects and owner units all belong to the world
        // being serialized, independent of the current graphics manager.
        let saved = {
            let world = &*sim_world;
            world.shared.areas.running(world)
        };
        saved.save_to(&mut io);
    }
    #[cfg(test)]
    let _ = (ctx, file, load);
    Some(0)
}

/// Blocks staged in the destination world while restoring a running game.
/// Groups, areas, ghosts and regions decode before borrowing. Timers
/// and claims use the live computer-player state for their stream format.
enum WorldBlock {
    Paths(LoadedPaths),
    Groups(Vec<Vec<ee_sim::units::group_obj::SavedGroup>>),
    #[cfg(not(test))]
    Areas(ee_sim::tech::area_effect_save::EeAreaEffectRunning),
    Ghosts(Vec<EeUnitsWorldGhost>),
    Regions(Vec<u8>),
    Timers {
        file: ee_base::fs::FileHandle,
        load: bool,
    },
    Resources {
        file: ee_base::fs::FileHandle,
        load: bool,
    },
}
impl WorldBlock {
    fn transfer(self, _ctx: &PwCtx<'_>, sim_world: &mut ee_sim::World) -> i32 {
        (|world: &mut ee_sim::World| {
            let (status, loaded) = match self {
                Self::Paths(paths) => return paths.install(world),
                Self::Groups(lists) => {
                    world.fixups.restore_groups(lists);
                    return 0;
                }
                #[cfg(not(test))]
                Self::Areas(state) => {
                    world.fixups.restore_areas(state);
                    return 0;
                }
                Self::Ghosts(records) => {
                    install_ghost_records(world, records);
                    world.fixups.release_ghosts();
                    return 0;
                }
                Self::Regions(bytes) => {
                    cm_file::stage_regions(world, bytes);
                    return 0;
                }
                Self::Timers { file, load } => experiment_timers(world, file, load),
                Self::Resources { file, load } => resource_state(world, file, load),
            };
            if let Some(block) = loaded {
                world.fixups.restore_computer(block);
            }
            status
        })(sim_world)
    }
}

/// The parts whose load and save are Rust's: the path manager's three (`EEPathManager::LoadRunningState` ..
/// `SaveGraphSearches`), the computer players' two state blocks (`EECPLoad/SaveExperimentTimers`,
/// `EECPLoad/SaveResourceState`), the continent regions (`EELoad/SaveContinentRegions`) and the active groups
/// (`EELoad/SaveActiveGroups`); a save's result is 0, as the C++ calls' was dropped. None for the other parts.
fn rust_part(
    ctx: &PwCtx<'_>,
    mut file: FileHandle,
    load: bool,
    which: WorldPart,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    let path = |part: SavedPart, sim_world: &mut ee_sim::World| {
        if load {
            i64::from(
                LoadedPaths::read(part, file)
                    .map_or_else(|code| code, |paths| WorldBlock::Paths(paths).transfer(ctx, sim_world)),
            )
        } else {
            if let Some(snapshot) = {
                let world = &mut *sim_world;
                part.capture(world)
            } {
                snapshot.write(&mut CFile(file));
            }
            0
        }
    };
    // SAFETY (the calls below): the saved game's file, its primitives and the game's continent record
    Some(match which {
        WorldPart::PathRunning => path(SavedPart::Running, sim_world),
        WorldPart::PathSearches => path(SavedPart::Searches, sim_world),
        WorldPart::GraphSearches => path(SavedPart::GraphSearches, sim_world),
        WorldPart::ContinentRegions if !load => {
            let bytes = cm_file::encode_regions(sim_world);
            let _ = cm_file::save(&mut file, &bytes);
            0
        }
        WorldPart::ContinentRegions => {
            // A short read still replaces the old block with an empty one.
            let loaded = cm_file::load(&mut file);
            let status = ee_base::fs::status_code(&loaded);
            WorldBlock::Regions(loaded.unwrap_or_default()).transfer(ctx, sim_world);
            i64::from(status)
        }
        WorldPart::ExperimentTimers | WorldPart::ResourceState => {
            let block = if which == WorldPart::ExperimentTimers {
                WorldBlock::Timers { file, load }
            } else {
                WorldBlock::Resources { file, load }
            };
            let status = block.transfer(ctx, sim_world);
            if load {
                i64::from(status)
            } else {
                0
            }
        }
        WorldPart::ActiveGroups if load => i64::from(
            read_active_groups(file)
                .map_or_else(|code| code, |lists| WorldBlock::Groups(lists).transfer(ctx, sim_world)),
        ),
        WorldPart::ActiveGroups => {
            ee_units_groups_save_active(ctx.owner(), file, sim_world);
            0
        }
        _ => return None,
    })
}

fn part(ctx: &PwCtx<'_>, load: bool, which: WorldPart, town_areas: bool, sim_world: &mut ee_sim::World) -> i64 {
    #[cfg(test)]
    let _ = town_areas;
    let file = Pf(ctx.file);
    match which {
        WorldPart::TechAllowed => {
            if load {
                return load_tech_allowed(file, ctx.owner(), sim_world);
            }
            save_tech_allowed(file, sim_world);
            0
        }
        WorldPart::TileTypes => {
            if load {
                return load_tile_types(ctx.owner(), file, sim_world);
            }
            save_tile_types(ctx.owner(), file, sim_world);
            0
        }
        // `EELoadTowns` (the pending towns dropped at the loaded game's first tick) / `EESaveTowns` (ee_sim town_save.rs)
        #[cfg(not(test))]
        WorldPart::Towns if load => {
            let (r, pending) = ee_sim::units::town_save::load_file(file.0, town_areas);
            if let Some(towns) = pending {
                ({
                    let world = &mut *sim_world;
                    towns.install(world)
                });
            }
            r as i64
        }
        #[cfg(not(test))]
        WorldPart::Towns => {
            let towns = ee_sim::units::town_save::TownArchive::capture(sim_world);
            towns.save_file(file.0);
            0
        }
        _ => rust_part(ctx, file.0, load, which, sim_world)
            .or_else(|| area_effects_part(ctx, file.0, load, which, sim_world))
            .unwrap_or(0),
    }
}

impl ee_sim::units::save_prim::SaveIo for PwCtx<'_> {
    fn transfer(&mut self, field: ee_sim::units::save_prim::Primitive<'_>) -> i32 {
        ee_sim::units::player_save::SaveCtx::of(self.file).transfer(field)
    }
}
impl WorldHost for PwCtx<'_> {
    fn has(&self, feature: SaveFeature) -> bool {
        predicate(feature)(self.major, self.minor)
    }
    fn load_part(&mut self, section: WorldPart, town_areas: bool, sim_world: &mut ee_sim::World) -> i32 {
        part(self, true, section, town_areas, sim_world) as i32
    }
    fn save_part(&mut self, section: WorldPart, sim_world: &mut ee_sim::World) {
        part(self, false, section, false, sim_world);
    }
    fn after_load(&mut self, pending: Pending, sim_world: &mut ee_sim::World) {
        ({
            let world = &mut *sim_world;
            world.fixups.restore_world(pending)
        });
    }
    fn order(&self, section: OrderSection, sim_world: &ee_sim::World) -> SavedOrder {
        {
            let world = &*sim_world;
            section.capture(world)
        }
    }
    fn timers(&self, sim_world: &ee_sim::World) -> SavedTimers {
        cm_io::saved_timers(sim_world)
    }
    fn after_load_ai_schedule(&mut self, saved: SavedSchedule, sim_world: &mut ee_sim::World) {
        ({
            let world = &mut *sim_world;
            schedule::queue_restore(saved, &mut world.fixups)
        });
    }
    fn ghosts(&self, sim_world: &ee_sim::World) -> (Vec<u64>, usize) {
        let (dead, simple) = gather_ghosts(self.owner(), sim_world);
        let complex = dead.len();
        (dead.into_iter().chain(simple).map(|u| u as u64).collect(), complex)
    }
    fn ghost_fields(&self, unit: u64, complex: bool, sim_world: &ee_sim::World) -> EeUnitsWorldGhost {
        let u = unit as P;
        let r = crate::gamecpp::records::with_unit(u, |rec| rec.rts, sim_world);
        let class = super::records::unit_class(u, sim_world);
        let pl = super::records::unit_player(u, sim_world);
        let f = crate::gamecpp::records::with_unit(u, |rec| rec.unit, sim_world);
        let mut ghost = EeUnitsWorldGhost {
            id: r.mUnitID as u32,
            unit_type: if class != 0 {
                crate::gamecpp::records::with_class(class, |rec| rec.fields.mUnitType, sim_world) as u32
            } else {
                u32::MAX
            },
            player: if pl != 0 { super::records::player_rts(pl, sim_world).mPlayerID as u32 } else { u32::MAX },
            hit_points: f.mHitPoints as i32,
            tile_x: r.mTileX as i32,
            tile_y: r.mTileY as i32,
            resource_type: f.mResourceType as u32,
            resource_amount: f.mResourceAmount as i32,
            is_complex: complex,
            ..Default::default()
        };
        if complex {
            super::records::with_unit_in(
                u,
                |unit| {
                    ghost.is_built = unit.complex.mIsBuilt;
                    ghost.placement = unit.physical_model.location.m;
                    ghost.model_scale = Some(unit.physical_model.scale);
                },
                sim_world,
            );
        }
        ghost
    }
    fn install_ghosts(&mut self, records: Vec<EeUnitsWorldGhost>, sim_world: &mut ee_sim::World) {
        WorldBlock::Ghosts(records).transfer(self, sim_world);
    }
}
fn add_held_ghost(u: P, complex: &mut Vec<P>, simple: &mut Vec<P>, sim_world: &ee_sim::World) {
    if u == 0 || world_unit(unit_id(u, sim_world), sim_world) == u {
        return;
    }
    let cx = super::complex_cast(u, sim_world); // (a removed unit's store fields read 0)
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
fn gather_ghosts(owner: &dyn ee_sim::world::game_hooks::GameWorld, sim_world: &ee_sim::World) -> (Vec<P>, Vec<P>) {
    let mut dead: Vec<P> = Vec::new();
    let mut simple: Vec<P> = Vec::new();
    let roster = super::records::PublishedWorld::from_world(sim_world);
    let players = roster.count;
    for p in 0..players as u64 {
        let pl = roster.at(p as i64);
        let mut u =
            if pl != 0 { super::records::with_player(pl, |p| p.objects.mFirstUnit, sim_world).raw() } else { 0 };
        while u != 0 {
            let cx = crate::gamecpp::records::complex_of(u, sim_world);
            let attacker = if cx != 0 {
                crate::gamecpp::records::unit_handle_opt(
                    crate::gamecpp::records::with_unit(cx, |rec| rec.complex.mLastAttacker, sim_world),
                    sim_world,
                )
            } else {
                0
            };
            if !(attacker == 0
                || world_unit(unit_id(attacker, sim_world), sim_world) == attacker
                || dead.contains(&attacker))
            {
                dead.push(attacker);
            }
            u = crate::gamecpp::records::unit_next(u, sim_world);
        }
    }
    for p in 0..players as u64 {
        let pl = roster.at(p as i64);
        let mut u =
            if pl != 0 { super::records::with_player(pl, |p| p.objects.mFirstUnit, sim_world).raw() } else { 0 };
        while u != 0 {
            let cx = crate::gamecpp::records::complex_of(u, sim_world);
            let queues =
                if cx != 0 { crate::gamecpp::gameops_direct::cx_num_goal_queues(cx, &[], &[], sim_world) } else { 0 };
            for q in 0..queues {
                let goals = super::with_goal_queue(owner, cx, q as usize, |queue| queue.len(), sim_world) as i64;
                for g in 0..goals {
                    let goal = super::with_goal_queue(
                        owner,
                        cx,
                        q as usize,
                        |queue| queue.goal(g as usize).unwrap_or(0),
                        sim_world,
                    ) as P;
                    let attack = super::goal_cast(owner, goal, 2, sim_world);
                    if attack != 0 {
                        add_held_ghost(
                            ee_sim::combat::goal_attack::attack_of_for(owner, attack as u64, sim_world).target as P,
                            &mut dead,
                            &mut simple,
                            sim_world,
                        );
                    } else {
                        let gather = crate::gamecpp::gameops_direct::pw_gather_goal(owner, goal, sim_world);
                        if gather != 0 {
                            let (resource, storage) =
                                crate::gamecpp::gameops_direct::pw_gather_units(owner, gather, sim_world);
                            add_held_ghost(resource, &mut dead, &mut simple, sim_world);
                            add_held_ghost(storage, &mut dead, &mut simple, sim_world);
                        }
                    }
                }
            }
            u = crate::gamecpp::records::unit_next(u, sim_world);
        }
    }
    (dead, simple)
}

/// The ids of a player's tech tree nodes (`GetNodeIDs`), with the tree (0 for none).
fn tree_ids(pl: P, sim_world: &ee_sim::World) -> (P, Vec<i32>) {
    let tree = if pl != 0 { crate::tech_tree::objects::player_tree(pl, sim_world) } else { 0 };
    let ids = if tree != 0 { crate::tech_tree::host::node_ids(tree, sim_world) } else { Vec::new() };
    (tree, ids)
}

/// 0.282 (EESaveHasTechAllowed): per player, the sorted ids of its tech nodes that are not allowed (EETechTreeNode::
/// mIsAllowed false); they go back at the first tick, after the load's own passes.
fn save_tech_allowed(file: Pf, sim_world: &ee_sim::World) -> i64 {
    let roster = super::records::PublishedWorld::from_world(sim_world);
    let players = roster.count;
    let mut r = file.write_ulong(players);
    let mut p = 0;
    while p < players && r == PF_OK {
        let (tree, ids) = tree_ids(roster.at(p as i64), sim_world);
        let mut off: Vec<i32> = Vec::new();
        for &id in &ids {
            let node = crate::tech_tree::objects::get(tree, id as i32, sim_world);
            if node.is_some_and(|n| !crate::tech_tree::objects::allowed(n, sim_world)) {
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

fn load_tech_allowed(file: Pf, _owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> i64 {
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
    ({
        let world = &mut *sim_world;
        world.fixups.restore_technologies(lists)
    });
    PF_OK
}

/// Take the map snapshot before any writes to the file.
fn save_tile_types(_owner: &crate::sim_world::WorldCell, file: Pf, sim_world: &ee_sim::World) -> i64 {
    let map = super::map::map_in(sim_world) as u64;
    let (size, runs) = {
        let world = &*sim_world;
        terrain_runs(world, map)
    };
    let mut r = file.write_long(size);
    for (count, kind) in runs {
        if r != PF_OK {
            break;
        }
        r = file.write_ulong(count);
        if r == PF_OK {
            r = file.write_long(kind);
        }
    }
    r
}

fn load_tile_types(_owner: &crate::sim_world::WorldCell, file: Pf, sim_world: &mut ee_sim::World) -> i64 {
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
    let map = super::map::map_in(sim_world) as u64;
    ({
        let world = &mut *sim_world;
        restore_terrain(world, map, &types);
        world.fixups.restore_terrain(types);
    });
    PF_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_restore_belongs_to_the_session_receiving_the_world_chunk() {
        let destination = crate::sim_world::WorldCell::isolated();
        let other = crate::sim_world::WorldCell::isolated();
        let mut ctx = PwCtx::new(FileHandle::NULL, 0, 283, &destination);
        destination.command(|sim_world| ctx.after_load_ai_schedule(SavedSchedule::default(), sim_world));
        let empty = |owner: &crate::sim_world::WorldCell| {
            owner.inspect(std::panic::Location::caller(), |world| world.fixups.is_empty())
        };
        assert!(empty(&other));
        assert!(!empty(&destination));
        // No player zero exists. The simulation handles the schedule warning
        // before returning, without exposing a resumable edit to the game.
        assert!((&destination as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| LoadQueue::records_for(&destination, sim_world).next().is_none()));
        assert!(empty(&destination));
    }

    #[test]
    fn saving_keeps_the_source_without_scheduling_load_callbacks() {
        let sim_world = &mut ee_sim::World::new();
        let source = crate::sim_world::WorldCell::isolated();
        let ctx = PwCtx::new(FileHandle::NULL, 0, 283, &source);
        assert!(std::ptr::eq(ctx.owner(), &source));
        let _ = ctx.timers(sim_world);
        assert!(source.inspect(std::panic::Location::caller(), |world| world.fixups.is_empty()));
    }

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
            (GhostScale, 285),
        ] {
            let mut ctx = PwCtx { minor: minor - 1, ..Default::default() };
            assert!(!ctx.has(feature), "{feature:?}");
            ctx.minor = minor;
            assert!(ctx.has(feature), "{feature:?}");
        }
    }
    #[test]
    fn area_effects_only_handles_its_own_section() {
        let sim_world = &mut ee_sim::World::new();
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
            assert_eq!(
                area_effects_part(&PwCtx::default(), FileHandle::NULL, true, part, sim_world).is_some(),
                part == AreaEffects
            );
        }
    }
}
