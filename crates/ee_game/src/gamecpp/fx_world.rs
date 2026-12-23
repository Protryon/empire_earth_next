//! The game's effect manager: its slot, its saves, and the entry points that make effects from the UI, the editor and the
//! storms. What the effects ask of the game is in [`super::effect_host`].

use ee_base::fs::{FileHandle, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_render::gfx::effect_arena::LiveEffects;
use ee_render::gfx::effect_reads::GraphicEffectId;
use ee_render::gfx::effect_state::SaveVersion;
use ee_render::gfx::manager_obj::{EeGfxEffectArgs, EeGfxEffectManager};
use ee_sim::ids::UnitHandle;
use ee_sim::world::effect_store::EffectEntry;

use super::effect_host;
use super::P;

static MANAGERS: super::slots::Slots<EeGfxEffectManager> = super::slots::Slots::new();
pub(crate) fn new_slot(manager: EeGfxEffectManager) -> P {
    MANAGERS.insert(manager)
}
pub(crate) fn manager_in(slot: P) -> Option<std::sync::Arc<EeGfxEffectManager>> {
    MANAGERS.get(slot)
}
pub(crate) fn free_slot(world: &ee_sim::world::WorldRead, slot: P, sim_world: &mut ee_sim::World) {
    if slot != 0 {
        MANAGERS.take(slot).free(world, sim_world);
    }
}
/// The game's manager (`gWorld.mEffectManager`'s; none between games).
pub(crate) fn current(sim_world: &ee_sim::World) -> Option<std::sync::Arc<EeGfxEffectManager>> {
    manager_in(sim_world.world_record.mEffectManager as P)
}

/// No effects yet, in the game that is played.
pub(crate) fn live_effects() -> LiveEffects {
    LiveEffects::new(Box::new(effect_host::GameAroundEffects))
}

fn manager_io(
    m: Option<&EeGfxEffectManager>,
    mut file: FileHandle,
    version: SaveVersion,
    save: Option<&dyn ee_sim::world::game_hooks::GameWorld>,
    sim_world: &mut ee_sim::World,
) -> Result<()> {
    let Some(m) = m else { return Ok(()) };
    crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
        if let Some(owner) = save {
            m.save(scope.token(), &mut file, version, super::weather::missing_storms(owner, m, sim_world), sim_world)
        } else {
            m.load(scope.token(), &mut file, version, sim_world)
        }
    })
}

/// EEEffectManager::Load: the manager's effects from the file.
pub fn load_effects(
    m: Option<&EeGfxEffectManager>,
    file: FileHandle,
    version: SaveVersion,
    sim_world: &mut ee_sim::World,
) -> Result<()> {
    manager_io(m, file, version, None, sim_world)
}

/// EEEffectManager::Save: the manager's effects to the file.
pub fn save_effects(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    m: Option<&EeGfxEffectManager>,
    file: FileHandle,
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
pub fn create(graphic: Option<GraphicEffectId>, site: EffectSite<'_>, sim_world: &mut ee_sim::World) -> Option<u32> {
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
    let m = current(sim_world)?;
    let (_, handle) =
        crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| m.create(scope.token(), &a, None, sim_world));
    handle
}

/// DestroyEffect: the effect with `handle` (none without a manager).
pub fn destroy(handle: u32, sim_world: &ee_sim::World) {
    if let Some(m) = current(sim_world) {
        m.destroy(handle);
    }
}

/// Attach presentation to a slot already reserved by the storm simulation.
/// A low-detail session leaves the slot without a visual effect.
pub(super) fn create_storm(
    shape: &ee_sim::app::storm::StormFootprint,
    graphic: Option<GraphicEffectId>,
    sim_world: &mut ee_sim::World,
) -> Option<ee_render::gfx::effect_obj::EffectLink> {
    let manager = current(sim_world)?;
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
pub fn set_local(handle: u32, player: i32, sim_world: &ee_sim::World) {
    if let Some(manager) = current(sim_world) {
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
