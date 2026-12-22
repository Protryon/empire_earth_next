//! Present ordered simulation requests on the active manager. Retained
//! requests already carry their session handle. Other effects receive one
//! from the same sequence during registration, after their setup runs.

use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_reads::EffectScope;
use ee_sim::world::effects::{EffectHandle, EffectPlace, EffectRequest};

use crate::gfx::manager_obj::{self as fm, EeGfxEffectArgs};
use ee_sim::world::effect_store::EffectEntry;

/// The entry point's arguments for a request, as `EEEffectManager`'s `Create*` method builds them.
pub fn args_of<'a>(request: &EffectRequest<'a>) -> Option<EeGfxEffectArgs<'a>> {
    let mut a = EeGfxEffectArgs { graphic_effect: request.graphic_id(), ..EeGfxEffectArgs::default() };
    match request.place {
        EffectPlace::Unit { unit, keeps_unit, tag_point, goal_index } => {
            a.entry = EffectEntry::Unit;
            a.unit = unit;
            a.keeps_unit = keeps_unit;
            a.tag_point = tag_point;
            a.goal_index = goal_index;
        }
        EffectPlace::BetweenUnits { from, to } => {
            a.entry = EffectEntry::BetweenUnits;
            a.unit = from;
            a.to_unit = to;
        }
        EffectPlace::UnitToPoint { unit, at, goal_index } => {
            a.entry = EffectEntry::UnitToPoint;
            a.unit = unit;
            a.at = at;
            a.goal_index = goal_index;
        }
        EffectPlace::Placed { at } => {
            a.entry = EffectEntry::Placed;
            a.at = at;
        }
        EffectPlace::Transformation(t) => {
            a.entry = EffectEntry::Transformation;
            a.transformation = t;
        }
        EffectPlace::Line(l) => {
            a.entry = EffectEntry::Line;
            a.line = l;
        }
        EffectPlace::Between { from, to } => {
            a.entry = EffectEntry::Between;
            a.at = from;
            a.to = to;
        }
        EffectPlace::ImpactDecal { .. } | EffectPlace::TrackDecal { .. } => return None,
        EffectPlace::Weather { tiles } => {
            a.entry = EffectEntry::Weather;
            a.tiles = tiles;
        }
    }
    Some(a)
}

/// Decals consume the effect RNG and may refresh an existing ambient instead
/// of allocating one. Run them synchronously in the manager's creation order.
fn place_decal(token: EffectScope<'_>, request: &EffectRequest, sim_world: &mut ee_sim::World) {
    use crate::gfx::effect_obj;
    let visibility = (effect_obj::world().answers2d.effect_visibility)();
    let Some(effect) = request.graphic_id() else { return };
    if !visibility.battlefield {
        return;
    }
    match request.place {
        EffectPlace::ImpactDecal { at } => effect_obj::decal_host(token).impact(effect, &at, sim_world),
        EffectPlace::TrackDecal { at, unit_type, heading } if visibility.blood => {
            let animal = crate::gfx::effect_placement::TrackAnimal::of(unit_type);
            effect_obj::decal_host(token).track(effect, &at, animal, heading, sim_world);
        }
        _ => {}
    }
}

/// ee_sim's effects on the game's current manager.
pub struct RenderEffects;

impl RenderEffects {
    /// The living effect's record under the handle on the current manager, changed by `f`; `None` without one.
    fn with_record<R>(
        world: &ee_sim::world::WorldRead<'_>,
        handle: EffectHandle,
        f: impl FnOnce(&mut crate::gfx::effect_state::EeGfxEffectRecord) -> R,
    ) -> Option<R> {
        let manager = fm::current(world)?;
        crate::gfx::effect_obj::with_record(manager.effect(manager.find(handle.0)?), f)
    }

    pub fn create(
        token: EffectScope<'_>,
        request: &EffectRequest,
        reserved: Option<EffectHandle>,
        sim_world: &mut ee_sim::World,
    ) {
        let Some(args) = args_of(request) else {
            place_decal(token, request, sim_world);
            return;
        };
        if let Some(m) = fm::current(token.world) {
            m.create_in(token, &args, reserved.map(|id| id.0), sim_world);
        }
    }

    pub fn create_icon(token: EffectScope<'_>, icon: ee_sim::world::effects::AreaIcon, sim_world: &mut ee_sim::World) {
        if let Some(manager) = fm::current(token.world) {
            manager.create_icon(token, icon, sim_world);
        }
    }

    pub fn destroy(world: &ee_sim::world::WorldRead<'_>, handle: EffectHandle) {
        if let Some(m) = fm::current(world) {
            m.destroy(handle.0)
        }
    }

    pub fn kind(world: &ee_sim::world::WorldRead<'_>, handle: EffectHandle) -> Option<EffectKind> {
        Self::with_record(world, handle, |r| r.kind)
    }

    // EEEffect::SetLocalTo
    pub fn set_local_to(world: &ee_sim::world::WorldRead<'_>, handle: EffectHandle, player: i32) -> bool {
        Self::with_record(world, handle, |r| {
            r.saved = false;
            r.local_only = true;
            r.player = player;
        })
        .is_some()
    }

    pub fn finish_damaged(world: &ee_sim::world::WorldRead<'_>, handle: EffectHandle) -> bool {
        Self::with_record(world, handle, |r| r.damaged.finished = true).is_some()
    }
}
