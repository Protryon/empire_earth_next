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

use ee_base::fs::FileHandle;
use ee_sim::ai::next_game::schedule;
use ee_sim::astar::cm_file;
use ee_sim::astar::cm_io;
use ee_sim::astar::pm::{CFile, LoadedPaths, SavedPart};
use ee_sim::cp::player_game::{experiment_timers, resource_state};
use ee_sim::ids::{MapHandle, UnitHandle, UnitId};
use ee_sim::save_versions::*;
use ee_sim::units::group_host::{ee_units_groups_save_active, read_active_groups};
use ee_sim::units::world_save::*;
#[cfg(test)]
use ee_sim::world::game_hooks::LoadQueue;

use super::persistent::{Pf, PF_BEYOND_END, PF_OK};
use super::P;

/// World snapshot fields. The save codec determines their wire order.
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
struct PwCtx<'a> {
    owner: &'a crate::sim_world::WorldCell,
    file: FileHandle,
    major: u32,
    minor: u32,
    tile_types: Option<Vec<i32>>,
    /// A scenario file has these records too, but its players start with the rules of the civilizations chosen for them.
    saved_game: bool,
}

impl<'a> PwCtx<'a> {
    fn new(file: FileHandle, major: u32, minor: u32, owner: &'a crate::sim_world::WorldCell) -> Self {
        Self { file, major, minor, owner, tile_types: None, saved_game: true }
    }
}

fn unit_id(u: P, sim_world: &ee_sim::World) -> u32 {
    crate::gamecpp::records::with_unit(u, |rec| rec.rts.mUnitID, sim_world)
}

fn world_unit(id: u32, sim_world: &ee_sim::World) -> P {
    crate::gamecpp::map::world_unit(id as u32 as i64, sim_world) as usize
}

/// A chunk owns the membership and area counters from a single world snapshot.
/// The scenario manager is restored separately by its own tagged chunk.
#[derive(Clone)]
pub(super) struct SavedWorld {
    pub(super) fields: EePWorldHelperFields,
    pub(super) teams: std::sync::Arc<ee_sim::app::teams::Teams>,
    pub(super) pending_replants: Vec<u32>,
    pub(super) tile_types: Option<Vec<i32>>,
}

impl Default for SavedWorld {
    fn default() -> Self {
        Self {
            fields: EePWorldHelperFields {
                mUnitImprovementsAllowed: true,
                mTeamsLocked: true,
                mCheatsEnabled: true,
                ..Default::default()
            },
            teams: Default::default(),
            pending_replants: Vec::new(),
            tile_types: None,
        }
    }
}

impl SavedWorld {
    pub(super) fn capture(zoom: f32, sim_world: &ee_sim::World) -> Self {
        let snapshot = ee_sim::app::teams_ffi::snapshot_with_wonders(sim_world, 0);
        let world = sim_world.world_record;
        let rts = sim_world.rts_record;
        Self {
            teams: snapshot.teams,
            pending_replants: Vec::new(),
            tile_types: None,
            fields: EePWorldHelperFields {
                mTimeOfDay: world.mTimeOfDay,
                mZoom: zoom,
                mGameSpeed: rts.mGameSpeed,
                mPopulationLimit: rts.mPopulationLimit as u32,
                mNumberOfWondersToWin: world.mNumberOfWondersToWin,
                mC36: 0,
                mVictoryEnabled: world.mVictoryEnabled,
                mUnitImprovementsAllowed: world.mUnitImprovementsAllowed,
                mTeamsLocked: world.mTeamsLocked,
                mCheatsEnabled: world.mCheatsEnabled,
                mTownIDCounter: snapshot.area_ids.town,
                mHerdIDCounter: snapshot.area_ids.herd,
                mUsingCarbon: world.mUsingCarbon,
            },
        }
    }
}

/// `EEPWorldHelper::Load`: the teams, world settings and id counters (the Carbon flag from 0.239 on), the running
/// state (from 0.254: world_save.rs), then the chat log and the main game form; only the form's error.
pub(super) fn load(
    saved: &mut SavedWorld,
    major: u32,
    minor: u32,
    file: FileHandle,
    destination: super::persistent::LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let file = Pf(file);
    super::teams::load(std::sync::Arc::make_mut(&mut saved.teams), major, minor, file);
    load_fields(&mut saved.fields, major, minor, file);
    if EESaveHasLiveState(major, minor) {
        let mut ctx = PwCtx::new(file.0, major, minor, destination.owner);
        ctx.saved_game = matches!(destination.source, ee_sim::save_versions::LoadSource::SavedGame);
        saved.pending_replants = match read_replants(&mut ctx, (major, minor)) {
            Ok(ids) => ids,
            Err(error) => return error,
        };
        load_live(&mut ctx, sim_world);
        saved.tile_types = ctx.tile_types;
    }
    chat_log_io(destination.owner, file, false);
    main_form_io(file, major, minor, false)
}

fn save_fields(f: EePWorldHelperFields, file: Pf) {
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
fn chat_log_io(owner: &crate::sim_world::WorldCell, file: Pf, save: bool) {
    crate::menu::chat_log_ffi::chat_log_io(owner, file, save);
}

#[cfg(test)]
fn chat_log_io(_owner: &crate::sim_world::WorldCell, _file: Pf, _save: bool) {}

/// `gUIManager->GetMainGameForm()->Load` / `Save`: its two blinking flags (screens hud_more_ffi.rs).
fn main_form_io(file: Pf, major: u32, minor: u32, save: bool) -> i32 {
    #[cfg(not(test))]
    {
        let (mut info, mut button) =
            crate::gamecpp::records::with_main_form(|f| (f.mInfoBlinking, f.mIsButtonBlinking))
                .expect("the main game form");
        if save {
            crate::hud::hud_more_ffi::ee_screens_mff_save(info, button, file.0) as i32
        } else {
            let result = crate::hud::hud_more_ffi::ee_screens_mff_load(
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
pub(super) fn save(
    saved: &SavedWorld,
    major: u32,
    minor: u32,
    file: FileHandle,
    source: Option<&'static crate::sim_world::WorldCell>,
    sim_world: &mut ee_sim::World,
) -> i32 {
    let file = Pf(file);
    super::teams::save(&saved.teams, file);
    save_fields(saved.fields, file);
    if EESaveHasLiveState(major, minor) {
        let Some(source) = source else {
            return super::persistent::PF_FAILED as i32;
        };
        let mut ctx = PwCtx::new(file.0, major, minor, source);
        if EESaveHasPendingReplants(major, minor) {
            let result = write_replants(&mut ctx, &source.farms.pending_replants());
            if result != PF_OK as i32 {
                return result;
            }
        }
        save_live(&mut ctx, sim_world);
    }
    let Some(source) = source else {
        return super::persistent::PF_FAILED as i32;
    };
    chat_log_io(source, file, true);
    main_form_io(file, major, minor, true)
}

/// Install world settings now. Teams travel with the launch until startup
/// has installed the players and cleared the previous world.
pub(super) fn restore_world(saved: SavedWorld, sim_world: &mut ee_sim::World) -> ee_sim::app::teams::Teams {
    let f = saved.fields;
    crate::gamecpp::records::edit_state_options(|o| {
        o.mWondersForVictory = f.mNumberOfWondersToWin;
        o.mUnitLimit = f.mPopulationLimit;
        o.mVictory = f.mVictoryEnabled;
        o.mCheatCodes = f.mCheatsEnabled;
    });
    let staged = &mut sim_world.staged_game.fields;
    staged.mTimeOfDay = f.mTimeOfDay;
    staged.mC4FA = f.mC36;
    staged.mZoom = f.mZoom;
    staged.mGameSpeed = f.mGameSpeed;
    staged.mUnitImprovementsAllowed = f.mUnitImprovementsAllowed;
    staged.mTeamsLocked = f.mTeamsLocked;
    staged.mTownIDCounter = f.mTownIDCounter;
    staged.mHerdIDCounter = f.mHerdIDCounter as i16;
    staged.mUsingCarbon = f.mUsingCarbon;
    std::sync::Arc::unwrap_or_clone(saved.teams)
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
        SaveFeature::PlayerRules => EESaveHasPlayerRules,
        SaveFeature::SharedFormations => EESaveHasSharedFormations,
        SaveFeature::ImprovedStats => EESaveHasImprovedStats,
        SaveFeature::TextureLayers => EESaveHasTextureLayers,
        SaveFeature::Mods => EESaveHasModState,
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
            ee_units_groups_save_active(ctx.owner, file, sim_world);
            0
        }
        _ => return None,
    })
}

fn part(ctx: &mut PwCtx<'_>, load: bool, which: WorldPart, town_areas: bool, sim_world: &mut ee_sim::World) -> i64 {
    #[cfg(test)]
    let _ = town_areas;
    let file = Pf(ctx.file);
    match which {
        WorldPart::TechAllowed => {
            if load {
                return load_tech_allowed(file, ctx.owner, sim_world);
            }
            save_tech_allowed(file, sim_world);
            0
        }
        WorldPart::TileTypes => {
            if load {
                return load_tile_types(file, &mut ctx.tile_types);
            }
            save_tile_types(ctx.owner, file, sim_world);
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
        if matches!(pending, Pending::PlayerRules(_) | Pending::Mods(_)) && !self.saved_game {
            return;
        }
        // The game that goes on from the save takes it as it begins, before its first tick.
        if let Pending::Mods(saved) = pending {
            sim_world.mods.stage(saved);
            return;
        }
        ({
            let world = &mut *sim_world;
            world.fixups.restore_world(pending)
        });
    }
    fn order(&self, section: OrderSection, sim_world: &ee_sim::World) -> SavedOrder {
        {
            let world = sim_world;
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
    fn ghosts(&self, sim_world: &ee_sim::World) -> (Vec<UnitHandle>, usize) {
        let (mut units, simple) = gather_ghosts(self.owner, sim_world);
        let complex = units.len();
        units.extend(simple);
        (units, complex)
    }
    fn ghost_fields(&self, unit: UnitHandle, complex: bool, sim_world: &ee_sim::World) -> EeUnitsWorldGhost {
        let u = unit.raw();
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
fn add_held_ghost(
    unit: Option<UnitHandle>,
    complex: &mut Vec<UnitHandle>,
    simple: &mut Vec<UnitHandle>,
    sim_world: &ee_sim::World,
) {
    let Some(unit) = unit.filter(|&unit| !in_the_world(unit, sim_world)) else { return };
    // (a removed unit's store fields read 0)
    let list = if super::complex_cast(unit.raw(), sim_world) != 0 { complex } else { simple };
    if !list.contains(&unit) {
        list.push(unit);
    }
}

/// Whether the unit's saved id still names it.
fn in_the_world(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    world_unit(unit_id(unit.raw(), sim_world), sim_world) == unit.raw()
}

/// 0.262: the dead attackers the units hold, then (0.272, 0.275) the goals' resources, drop sites and attack targets
/// out of the world, then the dead casters and targets of the calamities under way: the complex ones first, then the
/// simple ones. The list has no fixed length, so a new kind of holder needs no new save version.
fn gather_ghosts(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    sim_world: &ee_sim::World,
) -> (Vec<UnitHandle>, Vec<UnitHandle>) {
    let mut dead = Vec::new();
    let mut simple = Vec::new();
    let key_of = |unit: Option<UnitId>| sim_world.units().key_of(unit?);
    let roster = super::records::PublishedWorld::from_world(sim_world);
    let players = roster.count;
    for p in 0..players as u64 {
        let pl = roster.at(p as i64);
        let mut u = if pl != 0 {
            super::records::with_player(pl, |p| ee_sim::ids::UnitHandle::opt_raw(p.objects.mFirstUnit), sim_world)
        } else {
            0
        };
        while u != 0 {
            let cx = crate::gamecpp::records::complex_of(u, sim_world);
            if cx != 0 {
                let attacker = super::records::with_unit(cx, |rec| rec.complex.mLastAttacker, sim_world);
                if let Some(attacker) = key_of(attacker).filter(|&unit| !in_the_world(unit, sim_world)) {
                    if !dead.contains(&attacker) {
                        dead.push(attacker);
                    }
                }
            }
            u = crate::gamecpp::records::unit_next(u, sim_world);
        }
    }
    for p in 0..players as u64 {
        let pl = roster.at(p as i64);
        let mut u = if pl != 0 {
            super::records::with_player(pl, |p| ee_sim::ids::UnitHandle::opt_raw(p.objects.mFirstUnit), sim_world)
        } else {
            0
        };
        while u != 0 {
            let cx = crate::gamecpp::records::complex_of(u, sim_world);
            if cx != 0 {
                let launcher = super::records::with_unit(cx, |rec| rec.complex.mOwner, sim_world);
                add_held_ghost(key_of(launcher), &mut dead, &mut simple, sim_world);
                // the exhausted resource whose load a citizen still carries home: the drop site's bonus asks for it
                let last = super::records::with_unit(cx, |rec| rec.complex.mLastResource, sim_world);
                add_held_ghost(key_of(last), &mut dead, &mut simple, sim_world);
            }
            let queues = if cx != 0 { crate::gamecpp::gameops_direct::cx_num_goal_queues(cx, sim_world) } else { 0 };
            for q in 0..queues {
                let goals = super::with_goal_queue(owner, cx, q, |queue| queue.len(), sim_world);
                for g in 0..goals {
                    let goal = super::with_goal_queue(owner, cx, q, |queue| queue.goal(g).flatten(), sim_world);
                    let attack = super::goal_cast(owner, goal, 2, sim_world);
                    if attack.is_some() {
                        add_held_ghost(
                            ee_sim::combat::goal_attack::attack_of_for(owner, attack, sim_world).target,
                            &mut dead,
                            &mut simple,
                            sim_world,
                        );
                    } else {
                        let gather = crate::gamecpp::gameops_direct::pw_gather_goal(owner, goal, sim_world);
                        if let Some(gather) = gather {
                            let (resource, storage) =
                                crate::gamecpp::gameops_direct::pw_gather_units(owner, gather, sim_world);
                            add_held_ghost(UnitHandle::from_raw(resource), &mut dead, &mut simple, sim_world);
                            add_held_ghost(UnitHandle::from_raw(storage), &mut dead, &mut simple, sim_world);
                        }
                    }
                }
            }
            u = crate::gamecpp::records::unit_next(u, sim_world);
        }
    }
    for cast in sim_world.active_casts.iter() {
        add_held_ghost(cast.links.mCasterUnit, &mut dead, &mut simple, sim_world);
        add_held_ghost(cast.links.mTargetUnit, &mut dead, &mut simple, sim_world);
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
    let map = MapHandle::from_raw(super::map::map_in(sim_world));
    let (size, runs) = {
        let world = sim_world;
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

fn load_tile_types(file: Pf, grid: &mut Option<Vec<i32>>) -> i64 {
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
    *grid = Some(types);
    PF_OK
}

/// The current game may still own the published map while the replacement
/// is being read. Its players need the saved tile types before roster repair
/// tests for stranded units. Reapply them after placement as usual.
pub(super) fn install_tile_types(world: &mut ee_sim::World, map: Option<MapHandle>, types: Vec<i32>) {
    restore_terrain(world, map, &types);
    world.fixups.restore_terrain(types);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_tile_types_reach_the_staged_map_before_stranded_unit_checks() {
        let mut world = ee_sim::World::new();
        let mut map = || {
            let mut m = Box::new(ee_sim::world::Map::new(1.0));
            m.rts.mSize = 1;
            m.reserve_tiles(1);
            m.reset_grid(1);
            let (i, _) = m.take_next_tile(0.0).unwrap();
            m.set_grid_slot(0, 0, Some(i));
            m.tile_by_grid_index_mut(0).unwrap().set_terrain_type(9);
            Some(world.install_map(m))
        };
        let staged = map();
        let other = map();
        let mut file = super::super::persistent::MemFile::new(32, 1);
        let io = Pf(file.handle());
        assert_eq!(io.write_long(1), PF_OK);
        assert_eq!(io.write_ulong(1), PF_OK);
        assert_eq!(io.write_long(3), PF_OK);
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut ctx = PwCtx::new(file.handle(), 0, 283, crate::sim_world::cell());
        assert_eq!(ctx.load_part(WorldPart::TileTypes, false, &mut world), 0);
        assert_eq!(terrain_runs(&world, staged).1, [(1, 9)]);
        assert!(world.fixups.is_empty());
        install_tile_types(&mut world, staged, ctx.tile_types.unwrap());
        assert_eq!(terrain_runs(&world, staged).1, [(1, 3)]);
        assert_eq!(terrain_runs(&world, other).1, [(1, 9)]);
        assert!(!world.fixups.is_empty());
    }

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
        assert!(std::ptr::eq(ctx.owner, &source));
        let _ = ctx.timers(sim_world);
        assert!(source.inspect(std::panic::Location::caller(), |world| world.fixups.is_empty()));
    }

    #[test]
    fn the_dead_units_of_a_cast_are_saved_the_complex_ones_first() {
        use ee_sim::units::kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT};
        let sim_world = &mut ee_sim::World::new();
        let mut dead = |id, complex| {
            let mut unit = Box::new(ee_sim::world::Unit::new(complex));
            unit.rts.mUnitID = id;
            unit.rts.mObjectKind.mValue = if complex { EE_OBJECT_COMPLEX_UNIT } else { EE_OBJECT_UNIT };
            unit.unit.mHitPoints = -5;
            unit.complex.mIsBuilt = complex;
            unit.physical_model.scale = 1.25;
            sim_world.units_mut().insert_unit(unit, false).1
        };
        let (tree, caster) = (dead(41, false), dead(40, true));
        let fields = ee_sim::tech::calamity_class::EeCalamityClassFields { mClassEnum: 13, ..Default::default() };
        let class = crate::gamecpp::calamity_objects::install_test_class(fields, sim_world);
        // A second cast at the same tree does not save it twice.
        for caster in [Some(caster), None] {
            let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
            record.links.mClass = class.handle;
            record.links.mCasterUnit = caster;
            record.links.mTargetUnit = Some(tree);
            sim_world.active_casts.activate_order(record, &class);
        }
        let ctx = PwCtx::new(FileHandle::NULL, 0, 301, crate::sim_world::cell());
        assert_eq!(ctx.ghosts(sim_world), (vec![caster, tree], 1));
        let first = ctx.ghost_fields(caster, true, sim_world);
        assert_eq!((first.id, first.hit_points, first.is_complex, first.is_built), (40, -5, true, true));
        assert_eq!(first.model_scale, Some(1.25));
        let second = ctx.ghost_fields(tree, false, sim_world);
        assert_eq!((second.id, second.hit_points, second.is_complex, second.is_built), (41, -5, false, false));
        assert_eq!(second.model_scale, None);
    }

    #[test]
    fn world_field_bytes_preserve_the_versioned_carbon_flag() {
        let mut memory = super::super::persistent::MemFile::new(64, 1);
        let fields = EePWorldHelperFields {
            mNumberOfWondersToWin: 2,
            mTimeOfDay: 1.0,
            mC36: -1,
            mVictoryEnabled: true,
            mTownIDCounter: -2,
            mHerdIDCounter: 0x1234,
            mUsingCarbon: true,
            ..Default::default()
        };
        save_fields(fields, Pf(memory.handle()));
        assert_eq!(
            memory.contents(),
            [
                2, 0, 0, 0, 0, 0, 128, 63, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 254, 255, 255, 255, 52,
                18, 1
            ]
        );
        for minor in [238, 239] {
            memory.with_state(|f| f.set_position(0, 0).unwrap());
            let mut loaded = EePWorldHelperFields::default();
            load_fields(&mut loaded, 0, minor, Pf(memory.handle()));
            assert_eq!(loaded, EePWorldHelperFields { mUsingCarbon: minor >= 239, ..fields });
        }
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
            (PlayerRules, 298),
            (SharedFormations, 299),
            (ImprovedStats, 300),
            (Mods, 301),
            (TextureLayers, 302),
        ] {
            let mut ctx = PwCtx::new(FileHandle::NULL, 0, minor - 1, crate::sim_world::cell());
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
                area_effects_part(
                    &PwCtx::new(FileHandle::NULL, 0, 0, crate::sim_world::cell()),
                    FileHandle::NULL,
                    true,
                    part,
                    sim_world
                )
                .is_some(),
                part == AreaEffects
            );
        }
    }
}
