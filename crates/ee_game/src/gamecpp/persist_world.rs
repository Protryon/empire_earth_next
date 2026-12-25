//! The saved world's chunk (was EEPWorldHelper.cpp, 0x14bd64..0x14c6b1): the helper's constructors, `Load`, `Save`
//! and `Restore`, the teams' load and save, and the host of ee_sim's world_save.rs (the running state from save
//! 0.254 on: the unit chain, the stepped units, the forests, the computer players' schedule, the tiles', regions' and
//! players' units, the ghosts the goals hold, the other systems' parts), with its two parts of this file (the tech
//! nodes not allowed, 0.282; the tiles' terrain types, 0.283) and the loaded ghosts' making.
//!
//! The helper's plain members from `time_of_day` to `using_carbon` are read in place ([`EePWorldHelperFields`]).

// the C++'s `inMajorVersion <= 0` on unsigned versions, kept as written
#![allow(clippy::unnecessary_cast, clippy::missing_safety_doc, clippy::absurd_extreme_comparisons)]

use ee_base::fs::{self, Error, FsFile as _, FsWrite as _, GameFile, ResultCode as _};
use ee_sim::ai::next_game::schedule;
use ee_sim::astar::cm_file;
use ee_sim::astar::cm_io;
use ee_sim::astar::pm::{CFile, LoadedPaths, SavedPart};
use ee_sim::cp::player_game::{experiment_timers, resource_state};
use ee_sim::ids::{MapHandle, PlayerHandle, TechnologyId, UnitHandle, UnitId};
use ee_sim::save_versions::*;
use ee_sim::unit_ids::EEUnitGoalKind;
use ee_sim::units::group_host::{groups_save_active, read_active_groups};
use ee_sim::units::world_save::*;
#[cfg(test)]
use ee_sim::world::game_hooks::LoadQueue;

/// World snapshot fields. The save codec determines their wire order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EePWorldHelperFields {
    pub time_of_day: f32,
    pub zoom: f32,
    pub game_speed: f32,
    pub population_limit: u32,
    pub number_of_wonders_to_win: u32,
    pub town_id_counter: i32,
    pub herd_id_counter: u16,
    pub c36: i8,
    pub victory_enabled: bool,
    pub unit_improvements_allowed: bool,
    pub teams_locked: bool,
    pub cheats_enabled: bool,
    pub using_carbon: bool,
}

/// The file, version and session for one load or save.
struct PwCtx<'a> {
    owner: &'a crate::sim_world::WorldCell,
    file: &'a mut GameFile,
    major: u32,
    minor: u32,
    tile_types: Option<Vec<i32>>,
    /// A scenario file has these records too, but its players start with the rules of the civilizations chosen for them.
    saved_game: bool,
}

impl<'a> PwCtx<'a> {
    fn new(file: &'a mut GameFile, major: u32, minor: u32, owner: &'a crate::sim_world::WorldCell) -> Self {
        Self { file, major, minor, owner, tile_types: None, saved_game: true }
    }
}

fn unit_id(u: UnitHandle, sim_world: &ee_sim::World) -> u32 {
    crate::gamecpp::records::with_unit(u, |rec| rec.rts.unit_id, sim_world)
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
                unit_improvements_allowed: true,
                teams_locked: true,
                cheats_enabled: true,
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
                time_of_day: world.time_of_day,
                zoom,
                game_speed: rts.game_speed,
                population_limit: rts.population_limit as u32,
                number_of_wonders_to_win: world.number_of_wonders_to_win,
                c36: 0,
                victory_enabled: world.victory_enabled,
                unit_improvements_allowed: world.unit_improvements_allowed,
                teams_locked: world.teams_locked,
                cheats_enabled: world.cheats_enabled,
                town_id_counter: snapshot.area_ids.town,
                herd_id_counter: snapshot.area_ids.herd,
                using_carbon: world.using_carbon,
            },
        }
    }
}

/// `EEPWorldHelper::Load`: the teams, world settings and id counters (the Carbon flag from 0.239 on), the running
/// state (from 0.254: world_save.rs), then the chat log and the main game form; the running state's error or the form's.
pub(super) fn load(
    saved: &mut SavedWorld,
    major: u32,
    minor: u32,
    file: &mut GameFile,
    destination: super::persistent::LoadDestination<'_>,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let _ = super::teams::load(std::sync::Arc::make_mut(&mut saved.teams), major, minor, file);
    load_fields(&mut saved.fields, major, minor, file);
    if EESaveHasLiveState(major, minor) {
        let mut ctx = PwCtx::new(file, major, minor, destination.owner);
        ctx.saved_game = matches!(destination.source, ee_sim::save_versions::LoadSource::SavedGame);
        saved.pending_replants = match read_replants(&mut ctx, (major, minor)) {
            Ok(ids) => ids,
            Err(status) => return Error::check(status),
        };
        load_live(&mut ctx, sim_world).or_else(Error::check)?;
        saved.tile_types = ctx.tile_types;
    }
    chat_log_io(destination.owner, file, false);
    main_form_io(&destination.owner.ui.blinking, file, major, minor, false)
}

fn save_fields(f: EePWorldHelperFields, file: &mut GameFile) {
    let _ = file.write_u32(f.number_of_wonders_to_win);
    let _ = file.write_f32(f.time_of_day);
    let _ = file.write_u8(f.c36 as u8);
    let _ = file.write_f32(f.zoom);
    let _ = file.write_u32(f.population_limit);
    let _ = file.write_f32(f.game_speed);
    let _ = file.write_bool(f.victory_enabled);
    let _ = file.write_bool(f.unit_improvements_allowed);
    let _ = file.write_bool(f.teams_locked);
    let _ = file.write_bool(f.cheats_enabled);
    let _ = file.write_i32(f.town_id_counter);
    let _ = file.write_u16(f.herd_id_counter);
    let _ = file.write_bool(f.using_carbon);
}

/// The helper's plain members as Load reads them (the Carbon flag from 0.239 on).
fn load_fields(f: &mut EePWorldHelperFields, major: u32, minor: u32, file: &mut GameFile) {
    file.read_u32().store_in(&mut f.number_of_wonders_to_win);
    file.read_f32().store_in(&mut f.time_of_day);
    file.read_u8().map(|byte| byte as i8).store_in(&mut f.c36);
    file.read_f32().store_in(&mut f.zoom);
    file.read_u32().store_in(&mut f.population_limit);
    file.read_f32().store_in(&mut f.game_speed);
    file.read_bool().store_in(&mut f.victory_enabled);
    file.read_bool().store_in(&mut f.unit_improvements_allowed);
    file.read_bool().store_in(&mut f.teams_locked);
    file.read_bool().store_in(&mut f.cheats_enabled);
    file.read_i32().store_in(&mut f.town_id_counter);
    file.read_u16().store_in(&mut f.herd_id_counter);
    if major <= 0 && minor < 0xef {
        f.using_carbon = false;
    } else {
        file.read_bool().store_in(&mut f.using_carbon);
    }
}

#[cfg(not(test))]
fn chat_log_io(owner: &crate::sim_world::WorldCell, file: &mut GameFile, save: bool) {
    crate::menu::chat_log_ffi::chat_log_io(owner, file, save);
}

#[cfg(test)]
fn chat_log_io(_owner: &crate::sim_world::WorldCell, _file: &mut GameFile, _save: bool) {}

/// `gUIManager->GetMainGameForm()->Load` / `Save`: its two blinking flags (hud_more.rs).
fn main_form_io(
    blinking: &crate::ui_runtime::ui_posts::Blinking,
    file: &mut GameFile,
    major: u32,
    minor: u32,
    save: bool,
) -> fs::Result<()> {
    #[cfg(not(test))]
    {
        let (mut info, mut button) = blinking.get();
        Error::check(if save {
            crate::hud::hud_more::main_save(info, button, file)
        } else {
            let result = crate::hud::hud_more::main_load(&mut info, &mut button, major, minor, file);
            blinking.set(info, button);
            result
        })
    }
    #[cfg(test)]
    {
        let _ = (blinking, file, major, minor, save);
        Ok(())
    }
}

/// `EEPWorldHelper::Save`: as Load's order (the Carbon flag always), the running state, the chat log and the main game
/// form; only the form's error.
pub(super) fn save(
    saved: &SavedWorld,
    major: u32,
    minor: u32,
    file: &mut GameFile,
    source: Option<&'static crate::sim_world::WorldCell>,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let _ = super::teams::save(&saved.teams, file);
    save_fields(saved.fields, file);
    if EESaveHasLiveState(major, minor) {
        let Some(source) = source else {
            return Err(Error::Failed);
        };
        let mut ctx = PwCtx::new(file, major, minor, source);
        if EESaveHasPendingReplants(major, minor) {
            Error::check(write_replants(&mut ctx, &source.farms.pending_replants()))?;
        }
        save_live(&mut ctx, sim_world);
    }
    let Some(source) = source else {
        return Err(Error::Failed);
    };
    chat_log_io(source, file, true);
    main_form_io(&source.ui.blinking, file, major, minor, true)
}

/// Install world settings now. Teams travel with the launch until startup
/// has installed the players and cleared the previous world.
pub(super) fn restore_world(saved: SavedWorld, sim_world: &mut ee_sim::World) -> ee_sim::app::teams::Teams {
    let f = saved.fields;
    let options = &mut sim_world.staged_game.options.fields;
    options.wonders_for_victory = f.number_of_wonders_to_win;
    options.unit_limit = f.population_limit;
    options.victory = f.victory_enabled;
    options.cheat_codes = f.cheats_enabled;
    let staged = &mut sim_world.staged_game.fields;
    staged.time_of_day = f.time_of_day;
    staged.c4fa = f.c36;
    staged.zoom = f.zoom;
    staged.game_speed = f.game_speed;
    staged.unit_improvements_allowed = f.unit_improvements_allowed;
    staged.teams_locked = f.teams_locked;
    staged.town_id_counter = f.town_id_counter;
    staged.herd_id_counter = f.herd_id_counter as i16;
    staged.using_carbon = f.using_carbon;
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
        SaveFeature::SharedMessages => EESaveHasSharedMessages,
    }
}

/// The area effects' part (`EEAELoadRunningState` / `EEAESaveRunningState`: ee_sim area_effect_save.rs); None for
/// another part. A save's result is 0.
fn area_effects_part(file: &mut GameFile, load: bool, which: WorldPart, sim_world: &mut ee_sim::World) -> Option<i32> {
    if which != WorldPart::AreaEffects {
        return None;
    }
    #[cfg(not(test))]
    {
        let mut io = ee_base::fs::field_io::FileFieldIo(file);
        if load {
            let decoded = ee_sim::tech::area_effect_save::EeAreaEffectRunning::load_from(&mut io);
            return Some(decoded.map_or_else(|code| code, |state| WorldBlock::Areas(state).transfer(sim_world)));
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
    let _ = (file, load);
    Some(0)
}

/// Blocks staged in the destination world while restoring a running game.
/// Groups, areas, ghosts and regions decode before borrowing. Timers
/// and claims use the live computer-player state for their stream format.
enum WorldBlock<'f> {
    Paths(LoadedPaths),
    Groups(Vec<Vec<ee_sim::units::group_obj::SavedGroup>>),
    #[cfg(not(test))]
    Areas(ee_sim::tech::area_effect_save::EeAreaEffectRunning),
    Ghosts(Vec<EeUnitsWorldGhost>),
    Regions(Vec<u8>),
    Timers {
        file: &'f mut GameFile,
        load: bool,
    },
    Resources {
        file: &'f mut GameFile,
        load: bool,
    },
}
impl WorldBlock<'_> {
    fn transfer(self, sim_world: &mut ee_sim::World) -> i32 {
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
    owner: &crate::sim_world::WorldCell,
    file: &mut GameFile,
    load: bool,
    which: WorldPart,
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    let path = |part: SavedPart, file: &mut GameFile, sim_world: &mut ee_sim::World| {
        if load {
            LoadedPaths::read(part, file).map_or_else(|code| code, |paths| WorldBlock::Paths(paths).transfer(sim_world))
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
        WorldPart::PathRunning => path(SavedPart::Running, file, sim_world),
        WorldPart::PathSearches => path(SavedPart::Searches, file, sim_world),
        WorldPart::GraphSearches => path(SavedPart::GraphSearches, file, sim_world),
        WorldPart::ContinentRegions if !load => {
            let bytes = cm_file::encode_regions(sim_world);
            let _ = cm_file::save(file, &bytes);
            0
        }
        WorldPart::ContinentRegions => {
            // A short read still replaces the old block with an empty one.
            let loaded = cm_file::load(file);
            let status = ee_base::fs::status_code(&loaded);
            WorldBlock::Regions(loaded.unwrap_or_default()).transfer(sim_world);
            status
        }
        WorldPart::ExperimentTimers | WorldPart::ResourceState => {
            let block = if which == WorldPart::ExperimentTimers {
                WorldBlock::Timers { file, load }
            } else {
                WorldBlock::Resources { file, load }
            };
            let status = block.transfer(sim_world);
            if load {
                status
            } else {
                0
            }
        }
        WorldPart::ActiveGroups if load => {
            read_active_groups(file).map_or_else(|code| code, |lists| WorldBlock::Groups(lists).transfer(sim_world))
        }
        WorldPart::ActiveGroups => {
            groups_save_active(owner, file, sim_world);
            0
        }
        _ => return None,
    })
}

fn part(ctx: &mut PwCtx<'_>, load: bool, which: WorldPart, town_areas: bool, sim_world: &mut ee_sim::World) -> i32 {
    #[cfg(test)]
    let _ = town_areas;
    let file = &mut *ctx.file;
    match which {
        WorldPart::TechAllowed => {
            if load {
                return load_tech_allowed(file, ctx.owner, sim_world).code();
            }
            let _ = save_tech_allowed(file, sim_world);
            0
        }
        WorldPart::TileTypes => {
            if load {
                // The map's own chunk comes first.
                let map = sim_world.staged_game.fields.map.and_then(|map| sim_world.map_by_handle(map));
                return load_tile_types(file, map.map(|map| map.rts.size), &mut ctx.tile_types).code();
            }
            let _ = save_tile_types(ctx.owner, file, sim_world);
            0
        }
        // `EELoadTowns` (the pending towns dropped at the loaded game's first tick) / `EESaveTowns` (ee_sim town_save.rs)
        #[cfg(not(test))]
        WorldPart::Towns if load => {
            let (r, pending) = ee_sim::units::town_save::load_file(file, town_areas);
            if let Some(towns) = pending {
                ({
                    let world = &mut *sim_world;
                    towns.install(world)
                });
            }
            r
        }
        #[cfg(not(test))]
        WorldPart::Towns => {
            let towns = ee_sim::units::town_save::TownArchive::capture(sim_world);
            towns.save_file(file);
            0
        }
        _ => rust_part(ctx.owner, file, load, which, sim_world)
            .or_else(|| area_effects_part(file, load, which, sim_world))
            .unwrap_or(0),
    }
}

impl ee_sim::units::save_prim::SaveIo for PwCtx<'_> {
    fn remaining_bytes(&self) -> Option<usize> {
        ee_sim::units::save_prim::SaveIo::remaining_bytes(&*self.file)
    }

    fn transfer(&mut self, field: ee_sim::units::save_prim::Primitive<'_>) -> i32 {
        ee_sim::units::save_prim::SaveIo::transfer(self.file, field)
    }
}
impl WorldHost for PwCtx<'_> {
    fn has(&self, feature: SaveFeature) -> bool {
        predicate(feature)(self.major, self.minor)
    }
    fn load_part(&mut self, section: WorldPart, town_areas: bool, sim_world: &mut ee_sim::World) -> i32 {
        part(self, true, section, town_areas, sim_world)
    }
    fn save_part(&mut self, section: WorldPart, sim_world: &mut ee_sim::World) {
        part(self, false, section, false, sim_world);
    }
    fn after_load(&mut self, pending: Pending, sim_world: &mut ee_sim::World) {
        if matches!(pending, Pending::PlayerRules(_) | Pending::Mods(_) | Pending::SharedMessages(_))
            && !self.saved_game
        {
            return;
        }
        // The game that goes on from the save takes it as it begins, before its first tick.
        if let Pending::Mods(saved) = pending {
            sim_world.mods.stage(saved);
            return;
        }
        if let Pending::SharedMessages(saved) = pending {
            sim_world.scenario_mut().stage_messages(saved);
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
        let r = crate::gamecpp::records::with_unit(unit, |rec| rec.rts, sim_world);
        let unit_type = super::records::try_with_unit_class_in(unit, |class| class.fields.unit_type, sim_world);
        let pl = super::records::owner_of(unit, sim_world);
        let f = crate::gamecpp::records::with_unit(unit, |rec| rec.unit, sim_world);
        let [tile_x, tile_y] = r.tile_or_far();
        let mut ghost = EeUnitsWorldGhost {
            id: r.unit_id as u32,
            unit_type,
            player: pl.map_or(u32::MAX, |pl| super::records::player_id(pl, sim_world).raw().into()),
            hit_points: f.hit_points as i32,
            tile_x,
            tile_y,
            resource_type: f.resource_type.saved(),
            resource_amount: f.resource_amount as i32,
            is_complex: complex,
            ..Default::default()
        };
        if complex {
            super::records::with_unit_in(
                unit,
                |unit| {
                    ghost.is_built = unit.complex.is_built;
                    ghost.placement = unit.physical_model.location.m;
                    ghost.model_scale = Some(unit.physical_model.scale);
                },
                sim_world,
            );
        }
        ghost
    }
    fn install_ghosts(&mut self, records: Vec<EeUnitsWorldGhost>, sim_world: &mut ee_sim::World) {
        WorldBlock::Ghosts(records).transfer(sim_world);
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
    let list = if super::complex_cast(unit, sim_world).is_some() { complex } else { simple };
    if !list.contains(&unit) {
        list.push(unit);
    }
}

/// Whether the unit's saved id still names it.
fn in_the_world(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    super::map::unit_by_id(unit_id(unit, sim_world), sim_world) == Some(unit)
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
        let mut next = super::records::first_unit(pl, sim_world);
        while let Some(u) = next {
            if let Some(cx) = crate::gamecpp::records::complex_unit(u, sim_world) {
                let attacker = super::records::with_unit(cx, |rec| rec.complex.last_attacker, sim_world);
                if let Some(attacker) = key_of(attacker).filter(|&unit| !in_the_world(unit, sim_world)) {
                    if !dead.contains(&attacker) {
                        dead.push(attacker);
                    }
                }
            }
            next = super::records::next_unit(u, sim_world);
        }
    }
    for p in 0..players as u64 {
        let pl = roster.at(p as i64);
        let mut next = super::records::first_unit(pl, sim_world);
        while let Some(u) = next {
            if let Some(cx) = crate::gamecpp::records::complex_unit(u, sim_world) {
                let launcher = super::records::with_unit(cx, |rec| rec.complex.owner, sim_world);
                add_held_ghost(key_of(launcher), &mut dead, &mut simple, sim_world);
                // the exhausted resource whose load a citizen still carries home: the drop site's bonus asks for it
                let last = super::records::with_unit(cx, |rec| rec.complex.last_resource, sim_world);
                add_held_ghost(key_of(last), &mut dead, &mut simple, sim_world);
                for q in 0..crate::gamecpp::gameops_direct::cx_num_goal_queues(cx, sim_world) {
                    let goals = super::with_goal_queue(owner, cx, q, |queue| queue.len(), sim_world);
                    for g in 0..goals {
                        let goal = super::with_goal_queue(owner, cx, q, |queue| queue.goal(g).flatten(), sim_world);
                        let attack = super::goal_cast(owner, goal, EEUnitGoalKind::kGoalAttackUnit, sim_world);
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
                                add_held_ghost(resource, &mut dead, &mut simple, sim_world);
                                add_held_ghost(storage, &mut dead, &mut simple, sim_world);
                            }
                        }
                    }
                }
            }
            next = super::records::next_unit(u, sim_world);
        }
    }
    for cast in sim_world.active_casts.iter() {
        add_held_ghost(cast.links.caster_unit, &mut dead, &mut simple, sim_world);
        add_held_ghost(cast.links.target_unit, &mut dead, &mut simple, sim_world);
    }
    (dead, simple)
}

/// The ids of a player's tech tree nodes (`GetNodeIDs`), with the tree.
fn tree_ids(
    pl: Option<PlayerHandle>,
    sim_world: &ee_sim::World,
) -> (Option<ee_sim::ids::TechTreeId>, Vec<TechnologyId>) {
    let tree = crate::tech_tree::objects::player_tree(pl, sim_world);
    let ids = tree.map_or_else(Vec::new, |tree| crate::tech_tree::host::node_ids(tree, sim_world));
    (tree, ids)
}

/// 0.282 (EESaveHasTechAllowed): per player, the sorted ids of its tech nodes that are not allowed (EETechTreeNode::
/// is_allowed false); they go back at the first tick, after the load's own passes.
fn save_tech_allowed(file: &mut GameFile, sim_world: &ee_sim::World) -> fs::Result<()> {
    let roster = super::records::PublishedWorld::from_world(sim_world);
    let players = roster.count;
    file.write_u32(players)?;
    for p in 0..players {
        let (tree, ids) = tree_ids(roster.at(p as i64), sim_world);
        let mut off: Vec<TechnologyId> = Vec::new();
        for &id in &ids {
            let node = crate::tech_tree::objects::get(tree, id, sim_world);
            if node.is_some_and(|n| !crate::tech_tree::objects::allowed(n, sim_world)) {
                off.push(id);
            }
        }
        off.sort();
        file.write_u32(off.len() as u32)?;
        for id in off {
            file.write_i32(id.raw())?;
        }
    }
    Ok(())
}

fn load_tech_allowed(
    file: &mut GameFile,
    _owner: &crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> fs::Result<()> {
    let mut lists: Vec<Vec<i32>> = Vec::new();
    for _ in 0..file.read_u32()? {
        let mut list = Vec::new();
        for _ in 0..file.read_u32()? {
            list.push(file.read_i32()?);
        }
        list.sort();
        lists.push(list);
    }
    ({
        let world = &mut *sim_world;
        world.fixups.restore_technologies(lists)
    });
    Ok(())
}

/// Take the map snapshot before any writes to the file.
fn save_tile_types(
    _owner: &crate::sim_world::WorldCell,
    file: &mut GameFile,
    sim_world: &ee_sim::World,
) -> fs::Result<()> {
    let map = super::map::map_in(sim_world);
    let (size, runs) = {
        let world = sim_world;
        terrain_runs(world, map)
    };
    file.write_i32(size)?;
    for (count, kind) in runs {
        file.write_u32(count)?;
        file.write_i32(kind)?;
    }
    Ok(())
}

/// The kinds of a grid that is no larger than the `map`'s.
fn load_tile_types(file: &mut GameFile, map: Option<i32>, grid: &mut Option<Vec<i32>>) -> fs::Result<()> {
    let size = file.read_i32()?;
    if !(0..=map.unwrap_or(0x4000)).contains(&size) {
        return Err(Error::BeyondEnd);
    }
    let total = (size * size) as usize;
    let mut types: Vec<i32> = Vec::with_capacity(total);
    while types.len() < total {
        let (run, kind) = (file.read_u32()?, file.read_i32()?);
        if run == 0 || run as usize > total - types.len() {
            return Err(Error::BeyondEnd);
        }
        types.extend(std::iter::repeat_n(kind, run as usize));
    }
    *grid = Some(types);
    Ok(())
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
    use ee_sim::game_ids::EECalamityEnum as Calamity;
    use ee_sim::game_ids::TerrainType;

    #[test]
    fn saved_tile_types_reach_the_staged_map_before_stranded_unit_checks() {
        let mut world = ee_sim::World::new();
        let mut map = || {
            let mut m = Box::new(ee_sim::world::Map::new(1.0));
            m.rts.size = 1;
            m.reserve_tiles(1);
            m.reset_grid(1);
            let (i, _) = m.take_next_tile(0.0).unwrap();
            m.set_grid_slot(0, 0, Some(i));
            m.tile_by_grid_index_mut(0).unwrap().set_terrain_type(TerrainType::CLIFF);
            Some(world.install_map(m))
        };
        let staged = map();
        let other = map();
        let mut file = super::super::persistent::MemFile::new(32, 1);
        let io = file.file();
        assert_eq!(io.write_i32(1), Ok(()));
        assert_eq!(io.write_u32(1), Ok(()));
        assert_eq!(io.write_i32(3), Ok(()));
        file.with_state(|f| f.set_position(0, 0).unwrap());
        let mut ctx = PwCtx::new(file.file(), 0, 283, crate::sim_world::cell());
        assert_eq!(ctx.load_part(WorldPart::TileTypes, false, &mut world), 0);
        assert_eq!(terrain_runs(&world, staged).1, [(1, 9)]);
        assert!(world.fixups.is_empty());
        install_tile_types(&mut world, staged, ctx.tile_types.unwrap());
        assert_eq!(terrain_runs(&world, staged).1, [(1, 3)]);
        assert_eq!(terrain_runs(&world, other).1, [(1, 9)]);
        assert!(!world.fixups.is_empty());
    }

    #[test]
    fn a_grid_of_tile_types_larger_than_the_map_does_not_load() {
        let mut world = ee_sim::World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        map.rts.size = 2;
        world.staged_game.fields.map = Some(world.install_map(map));
        for (size, loaded) in [(2, Ok(())), (3, Err(Error::BeyondEnd)), (-1, Err(Error::BeyondEnd))] {
            let mut file = super::super::persistent::MemFile::new(32, 1);
            let io = file.file();
            assert_eq!((io.write_i32(size), io.write_i32(size * size), io.write_i32(3)), (Ok(()), Ok(()), Ok(())));
            file.with_state(|f| f.set_position(0, 0).unwrap());
            let mut ctx = PwCtx::new(file.file(), 0, 283, crate::sim_world::cell());
            assert_eq!(ctx.load_part(WorldPart::TileTypes, false, &mut world), loaded.code(), "{size}");
            assert_eq!(ctx.tile_types.is_some(), loaded.is_ok(), "{size}");
        }
    }

    #[test]
    fn schedule_restore_belongs_to_the_session_receiving_the_world_chunk() {
        let destination = crate::sim_world::WorldCell::isolated();
        let other = crate::sim_world::WorldCell::isolated();
        let mut file = super::super::persistent::MemFile::new(1, 1);
        let mut ctx = PwCtx::new(file.file(), 0, 283, &destination);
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
        let mut file = super::super::persistent::MemFile::new(1, 1);
        let ctx = PwCtx::new(file.file(), 0, 283, &source);
        assert!(std::ptr::eq(ctx.owner, &source));
        let _ = ctx.timers(sim_world);
        assert!(source.inspect(std::panic::Location::caller(), |world| world.fixups.is_empty()));
    }

    #[test]
    fn the_dead_units_of_a_cast_are_saved_the_complex_ones_first() {
        use ee_sim::units::kinds::ObjectKind;
        let sim_world = &mut ee_sim::World::new();
        let mut dead = |id, complex| {
            let mut unit = Box::new(ee_sim::world::Unit::new(complex));
            unit.rts.unit_id = id;
            unit.rts.object_kind = if complex { ObjectKind::ComplexUnit } else { ObjectKind::Unit };
            unit.unit.hit_points = -5;
            unit.complex.is_built = complex;
            unit.physical_model.scale = 1.25;
            sim_world.units_mut().insert(unit, false).1
        };
        let (tree, caster) = (dead(41, false), dead(40, true));
        let fields = ee_sim::tech::calamity_class::EeCalamityClassFields {
            class_enum: Some(Calamity::kCalamityMorale),
            ..Default::default()
        };
        let class = crate::gamecpp::calamity_objects::install_test_class(fields, sim_world);
        // A second cast at the same tree does not save it twice.
        for caster in [Some(caster), None] {
            let mut record = Box::new(ee_sim::world::heads::CalamityHead::empty());
            record.links.class = class.handle;
            record.links.caster_unit = caster;
            record.links.target_unit = Some(tree);
            sim_world.active_casts.activate_order(record, &class);
        }
        let mut file = super::super::persistent::MemFile::new(1, 1);
        let ctx = PwCtx::new(file.file(), 0, 301, crate::sim_world::cell());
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
            number_of_wonders_to_win: 2,
            time_of_day: 1.0,
            c36: -1,
            victory_enabled: true,
            town_id_counter: -2,
            herd_id_counter: 0x1234,
            using_carbon: true,
            ..Default::default()
        };
        save_fields(fields, memory.file());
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
            load_fields(&mut loaded, 0, minor, memory.file());
            assert_eq!(loaded, EePWorldHelperFields { using_carbon: minor >= 239, ..fields });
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
            let mut file = super::super::persistent::MemFile::new(1, 1);
            let mut ctx = PwCtx::new(file.file(), 0, minor - 1, crate::sim_world::cell());
            assert!(!ctx.has(feature), "{feature:?}");
            ctx.minor = minor;
            assert!(ctx.has(feature), "{feature:?}");
        }
    }
    #[test]
    fn area_effects_only_handles_its_own_section() {
        let sim_world = &mut ee_sim::World::new();
        use WorldPart::*;
        let mut file = super::super::persistent::MemFile::new(1, 1);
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
            assert_eq!(area_effects_part(file.file(), true, part, sim_world).is_some(), part == AreaEffects);
        }
    }
}
