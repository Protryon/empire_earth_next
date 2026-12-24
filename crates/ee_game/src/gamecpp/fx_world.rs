//! Assemble the renderer services, effect manager and save-file adapters.
//! Per-effect queries and goal projections live in [`super::effect_host`].
//!
//! The session token supplies clock and display fields. Every map query
//! borrows the world that issued the operation, including during load.
//! Queueing samples ground positions while that borrow is live so replay
//! can draw marching icons without retaining a borrow of the map.

use ee_base::fs::{GameFile, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_render::gfx::effect_arena::LiveEffects;
use ee_render::gfx::effect_obj::{EeGfxEffectTick, EeGfxEffectWorld};
use ee_render::gfx::effect_reads::GraphicEffectId;
use ee_render::gfx::effect_state::SaveVersion;
use ee_render::gfx::manager_obj::{EeGfxEffectArgs, EeGfxEffectManager, EeGfxManagerWorld};
use ee_sim::ids::{EffectManagerHandle, GraphicObjectHandle, PlayerId, UnitHandle};
use ee_sim::world::effect_store::EffectEntry;
use std::sync::Arc;

use super::effect_host;
use crate::sim_world::{WorldCell, WorldScope};

use ee_sim::world::game_hooks::{GameWorld, SharedWorld};

fn regions(world: &ee_sim::World) -> Option<ee_render::gfx::effect_obj::EffectRegionsId> {
    ee_sim::world::WorldView::from_world(world)?.map()?.as_map().effect_regions()
}
fn in_view(scope: ee_render::gfx::effect_reads::EffectScope<'_>, point: &Ge3DPoint, radius: f32) -> bool {
    let (viewport, orthographic) = scope.graphics.media().camera.projection();
    ee_render::gfx::view::effect_in_view(&viewport, orthographic, *point, radius)
}

// Creation and queue construction run outside the admitted update. The manager reads the clock of its own session's
// World, including while a staged game loads. One that outlives its session has no time left.
fn tick(scope: ee_render::gfx::effect_reads::EffectScope<'_>, world: &ee_sim::World) -> EeGfxEffectTick {
    let own = std::ptr::eq(&**world.shared.effect_resources(), scope.session);
    if own {
        with_display(world.effect_tick(), world)
    } else {
        Default::default()
    }
}

pub(crate) fn with_display(timing: EeGfxEffectTick, world: &ee_sim::World) -> EeGfxEffectTick {
    let (w, viewer) = {
        let fields = world.world_record;
        (fields.wind_direction, usize::try_from(fields.current_player).ok().and_then(PlayerId::from_index))
    };
    let wind = Ge3DPoint { x: w.x, y: w.y, z: w.z };
    let world_speed = world.rts_record.game_speed;
    effect_frame(timing, viewer, wind, world_speed)
}

/// The admitted timing and any projectile deadlines remain frozen even
/// when a presentation callback changes speed or advances another frame.
fn effect_frame(
    timing: EeGfxEffectTick,
    viewer: Option<PlayerId>,
    wind: Ge3DPoint,
    world_speed: f32,
) -> EeGfxEffectTick {
    EeGfxEffectTick { viewer, world_speed, wind, ..timing }
}
fn screen(preferences: bool) -> u32 {
    let _ = preferences;
    super::rast::screen_index()
}
pub(super) fn terrain(world: &ee_sim::World) -> &ee_sim::terrain::TerrainField {
    &ee_sim::world::WorldView::from_world(world).and_then(|view| view.map()).expect("effect map").as_map().terrain
}
fn unit_graphic(
    _owner: &dyn GameWorld,
    u: Option<UnitHandle>,
    sim_world: &ee_sim::World,
) -> Option<GraphicObjectHandle> {
    crate::gamecpp::gameops_direct::unit_model_in(u, sim_world)
}

fn world() -> EeGfxEffectWorld {
    EeGfxEffectWorld {
        sound_release: effect_host::sound_release,
        regions,
        tile_seen: effect_host::tile_seen,
        doppelganger: effect_host::doppelganger,
        in_view,
        tick,
        screen,
        raster: super::ro_raster::raster_table(),
        unit_graphic,
        storm: effect_host::storms(),
        answers3d: effect_host::effects_3d(),
        answers2d: effect_host::effects_2d(),
    }
}

// ---- the manager's world (ee_gfx manager_obj.rs EeGfxManagerWorld)

/// An empty manager for a new or a loaded game. The session's live effects keep it.
pub(super) fn new_manager(owner: &'static WorldCell, session: &SharedWorld) -> EffectManagerHandle {
    let graphics = owner.graphics();
    let manager = EeGfxEffectManager::new(owner, graphics.clone(), session.effect_resources().clone());
    graphics.media().effects.add_manager(manager)
}
/// The manager of the world's or the staged game's handle. A caller keeps it across what it calls.
pub(crate) fn manager(owner: &WorldCell, manager: EffectManagerHandle) -> Option<Arc<EeGfxEffectManager>> {
    owner.graphics().media().effects.manager(manager)
}
/// The game's manager (`gWorld.effect_manager`'s; none between games).
pub(crate) fn current(owner: &WorldCell, sim_world: &ee_sim::World) -> Option<Arc<EeGfxEffectManager>> {
    owner.graphics().media().effects.current_manager(sim_world)
}
/// The end of a game's manager and its effects. An effect that something else holds lives on without it.
pub(super) fn delete_manager(owner: &WorldCell, manager: EffectManagerHandle, sim_world: &mut ee_sim::World) {
    let manager = owner.graphics().media().effects.take_manager(manager).expect("live effect manager");
    let manager = Arc::into_inner(manager).expect("an effect manager that nobody uses");
    WorldScope::outputs(sim_world).apply(|scope| manager.free(scope.token(), sim_world));
}
/// The world takes the staged game's manager in place of its own.
pub(super) fn install_manager(owner: &WorldCell, manager: Option<EffectManagerHandle>, sim_world: &mut ee_sim::World) {
    if let Some(old) = sim_world.world_record.effect_manager {
        delete_manager(owner, old, sim_world);
    }
    sim_world.world_record.effect_manager = manager;
    if let Some(active) = current(owner, sim_world) {
        active.activate();
    }
}

fn manager_world() -> EeGfxManagerWorld {
    EeGfxManagerWorld {
        damaged_tick: effect_host::damaged_tick,
        goals: &effect_host::Markers,
        save_version: SaveVersion::new(
            super::global_objects::kSaveGameMajorVersion as u32,
            super::global_objects::kSaveGameMinorVersion as u32,
        ),
    }
}

/// No effects yet, answered by the game's adapters here.
pub(crate) fn live_effects() -> LiveEffects {
    LiveEffects::new(world(), manager_world())
}

fn manager_io(
    m: Option<&EeGfxEffectManager>,
    file: &mut GameFile,
    version: SaveVersion,
    save: Option<&dyn ee_sim::world::game_hooks::GameWorld>,
    sim_world: &mut ee_sim::World,
) -> Result<()> {
    let Some(m) = m else { return Ok(()) };
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        if let Some(owner) = save {
            m.save(scope.token(), file, version, super::weather::missing_storms(owner, m, sim_world), sim_world)
        } else {
            m.load(scope.token(), file, version, sim_world)
        }
    })
}

/// EEEffectManager::Load: the manager's effects from the file.
pub fn load_effects(
    m: Option<&EeGfxEffectManager>,
    file: &mut GameFile,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> Result<()> {
    manager_io(m, file, version, None, sim_world)
}

/// EEEffectManager::Save: the manager's effects to the file.
pub fn save_effects(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: Option<&EeGfxEffectManager>,
    file: &mut GameFile,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> Result<()> {
    manager_io(m, file, version, Some(owner), sim_world)
}

// ---- the manager's entry points (EEEffectManager's Create methods: the entry's arguments)

/// An entry's arguments: the graphic effect, everything else zero (the C++'s `= {}`).
fn args<'a>(entry: EffectEntry, graphic: Option<GraphicEffectId>) -> EeGfxEffectArgs<'a> {
    EeGfxEffectArgs {
        entry,
        graphic_effect: graphic,
        transformation: GeTransformation { m: [[0.0; 4]; 4] },
        ..Default::default()
    }
}

/// Where an entry puts its effect (EEEffectManager's `Create*` methods).
#[derive(Clone, Copy, Debug)]
pub enum EffectSite<'a> {
    /// CreateUnitEffect: on a unit (`keeps_unit`: the light glow's; `goal_index`: the confirmation's goal queue).
    Unit { unit: Option<UnitHandle>, keeps_unit: bool, goal_index: u32 },
    /// CreateEffectBetweenUnits: from a unit to a unit.
    BetweenUnits { from: Option<UnitHandle>, to: Option<UnitHandle> },
    /// CreateEffect: from a unit to a point.
    UnitToPoint { unit: Option<UnitHandle>, at: Ge3DPoint, goal_index: u32 },
    /// CreatePlacedEffect: at a point.
    Placed(Ge3DPoint),
    /// Weather over tile pairs (copied synchronously).
    Weather(&'a [[i32; 2]]),
}

/// The entry for the graphic effect `graphic` at `site` on the game's manager: the new effect's handle, none when none
/// was made.
pub(crate) fn create(
    owner: &WorldCell,
    graphic: Option<GraphicEffectId>,
    site: EffectSite<'_>,
    sim_world: &mut ee_sim::World,
) -> Option<u32> {
    let a = match site {
        EffectSite::Unit { unit, keeps_unit, goal_index } => {
            EeGfxEffectArgs { unit, keeps_unit, goal_index, ..args(EffectEntry::Unit, graphic) }
        }
        EffectSite::BetweenUnits { from, to } => {
            EeGfxEffectArgs { unit: from, to_unit: to, ..args(EffectEntry::BetweenUnits, graphic) }
        }
        EffectSite::UnitToPoint { unit, at, goal_index } => {
            EeGfxEffectArgs { unit, at, goal_index, ..args(EffectEntry::UnitToPoint, graphic) }
        }
        EffectSite::Placed(at) => EeGfxEffectArgs { at, ..args(EffectEntry::Placed, graphic) },
        EffectSite::Weather(tiles) => weather_args(tiles, graphic),
    };
    let m = current(owner, sim_world)?;
    let (_, handle) =
        crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| m.create(scope.token(), &a, None, sim_world));
    handle
}

/// DestroyEffect: the effect with `handle` (none without a manager).
pub fn destroy(owner: &WorldCell, handle: u32, sim_world: &ee_sim::World) {
    if let Some(m) = current(owner, sim_world) {
        m.destroy(handle);
    }
}

/// Attach presentation to a slot already reserved by the storm simulation.
/// A low-detail session leaves the slot without a visual effect.
pub(super) fn create_storm(
    owner: &WorldCell,
    shape: &ee_sim::app::storm::StormFootprint,
    graphic: Option<GraphicEffectId>,
    sim_world: &mut ee_sim::World,
) -> Option<ee_render::gfx::effect_obj::EffectLink> {
    let manager = current(owner, sim_world)?;
    let args = weather_args(&shape.tiles, Some(graphic?));
    let slot = ee_sim::world::effects::EffectHandle(shape.handle);
    let (_, made) = crate::sim_world::WorldScope::outputs(sim_world)
        .apply(|scope| manager.create(scope.token(), &args, Some(slot), sim_world));
    manager.visual(made?)
}

fn weather_args(tiles: &[[i32; 2]], graphic: Option<GraphicEffectId>) -> EeGfxEffectArgs<'_> {
    EeGfxEffectArgs {
        tiles,
        entry: EffectEntry::Weather,
        graphic_effect: graphic,
        transformation: GeTransformation { m: [[0.0; 4]; 4] },
        ..Default::default()
    }
}

/// EEEffect::SetLocalTo on the live effect with `handle`: shown only to `player`, not saved.
pub(crate) fn set_local(owner: &WorldCell, handle: u32, player: PlayerId, sim_world: &ee_sim::World) {
    if let Some(manager) = current(owner, sim_world) {
        manager.set_local(handle, player);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admitted_effect_time_is_independent_of_later_creation_and_both_display_rates() {
        use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
        let mut world = ee_sim::World::new();
        world.install_legacy_physics(EeUnitsPhysicsSaved {
            game_time: -1,
            game_clock: 50.25,
            tick_seconds: 0.125,
            ..Default::default()
        });
        assert_eq!(world.effect_tick().speed, 1.);
        world.shared.clock.set_timer_seconds(1.5);
        let admitted = world.effect_tick();
        world.shared.clock.set_timer_seconds(2.);
        world.install_legacy_physics(EeUnitsPhysicsSaved {
            game_time: 201,
            game_clock: 201.5,
            tick_seconds: 0.25,
            ..Default::default()
        });
        let wind = Ge3DPoint::new(1., 2., 3.);
        let [two, three] = [2, 3].map(PlayerId::new);
        let frame = effect_frame(admitted, two, wind, 1.25);
        let created = effect_frame(world.effect_tick(), three, Ge3DPoint::default(), 1.);
        assert_eq!((created.speed, created.world_speed), (2., 1.));
        assert_eq!((frame.game_time, frame.game_time_bits, frame.game_clock), (-1, u32::MAX, 50.25));
        assert_eq!(
            (frame.tick_seconds, frame.viewer, frame.wind, frame.speed, frame.world_speed),
            (0.125, two, wind, 1.5, 1.25)
        );
        assert_eq!(
            (created.game_time, created.game_clock, created.tick_seconds, created.viewer),
            (201, 201.5, 0.25, three)
        );
    }

    #[test]
    fn the_tiles_are_pairs_of_32_bits_and_the_arguments_start_at_zero() {
        let tiles = [[1, 2], [-3, 4]];
        let a = weather_args(&tiles, GraphicEffectId::from_handle(0x10));
        assert_eq!(a.tiles, tiles);
        assert!(weather_args(&[], None).tiles.is_empty());
        assert_eq!(a.graphic_effect, ee_render::gfx::effect_reads::GraphicEffectId::from_handle(0x10));
        assert_eq!(a.transformation.m, [[0.0; 4]; 4]);
        assert!(a.unit.is_none() && !a.keeps_unit);
    }
}
