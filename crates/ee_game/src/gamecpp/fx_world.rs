//! The game's effect manager: its slot, its saves, and the entry points that make effects from the UI, the editor and the
//! storms. What the effects ask of the game is in [`super::effect_host`].

use ee_base::fs::{GameFile, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_render::gfx::effect_arena::LiveEffects;
use ee_render::gfx::effect_reads::GraphicEffectId;
use ee_render::gfx::effect_state::SaveVersion;
use ee_render::gfx::manager_obj::{EeGfxEffectArgs, EeGfxEffectManager};
use ee_sim::ids::{EffectManagerHandle, PlayerId, UnitHandle};
use ee_sim::world::effect_store::EffectEntry;
use ee_sim::world::game_hooks::SharedWorld;
use std::sync::Arc;

use super::effect_host;
use crate::sim_world::{WorldCell, WorldScope};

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

/// No effects yet, in the game that is played.
pub(crate) fn live_effects() -> LiveEffects {
    LiveEffects::new(Box::new(effect_host::GameAroundEffects))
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
