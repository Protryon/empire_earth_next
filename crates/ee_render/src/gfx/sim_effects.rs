//! Present ordered simulation requests on the active manager. Retained
//! requests already carry their session handle. Other effects receive one
//! from the same sequence during registration, after their setup runs.

use crate::gfx::effect_reads::EffectScope;
use ee_sim::world::effects::{EffectHandle, EffectPlace, EffectRequest};

use crate::gfx::ffi_manager::{self as fm, EeGfxEffectArgs};
use ee_sim::world::effect_store::EffectEntry;

/// The entry point's arguments for a request, as `EEEffectManager`'s `Create*` method builds them.
pub fn args_of(request: &EffectRequest) -> Option<EeGfxEffectArgs> {
    let mut a = EeGfxEffectArgs { graphic_effect: request.graphic_effect, ..EeGfxEffectArgs::default() };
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
            a.tiles = tiles.as_ptr() as *const i32;
            a.tile_count = tiles.len() as u32;
        }
    }
    Some(a)
}

/// Decals consume the effect RNG and may refresh an existing ambient instead
/// of allocating one. Run them synchronously in the manager's creation order.
fn place_decal(token: EffectScope<'_>, request: &EffectRequest) {
    use crate::gfx::{effect_obj, effect_placement};
    let visibility = (effect_obj::world().answers2d.effect_visibility)();
    if !visibility.battlefield || request.graphic_effect == 0 {
        return;
    }
    let effect = request.graphic_effect as *mut std::ffi::c_void;
    match request.place {
        EffectPlace::ImpactDecal { at } => {
            effect_placement::ee_gfx_decal_impact(&effect_obj::decal_host(token), effect, &at)
        }
        EffectPlace::TrackDecal { at, unit_type, heading: [x, y] } if visibility.blood => {
            effect_placement::ee_gfx_decal_track(
                &effect_obj::decal_host(token),
                effect,
                &at,
                track_kind(unit_type),
                x,
                y,
            );
        }
        _ => {}
    }
}

pub(crate) fn track_kind(unit_type: u32) -> u32 {
    match unit_type {
        0x124 => crate::gfx::effect_placement::EE_GFX_TRACK_GIRAFFE,
        0x175 => crate::gfx::effect_placement::EE_GFX_TRACK_HORSE,
        _ => 0,
    }
}

/// ee_sim's effects on the game's current manager.
pub struct RenderEffects;

impl RenderEffects {
    /// The living effect's record under the handle on the current manager, changed by `f`; `None` without one.
    fn with_record<R>(
        handle: EffectHandle,
        f: impl FnOnce(&mut crate::gfx::effect_state::EeGfxEffectRecord) -> R,
    ) -> Option<R> {
        let e = fm::current().map_or(std::ptr::null_mut(), |m| m.find(handle.0));
        if e.is_null() {
            return None;
        }
        // SAFETY: a living effect's record (no other reference to it is held across this call)
        Some(f(unsafe { &mut *(*e).record }))
    }

    pub fn create(token: EffectScope<'_>, request: &EffectRequest, reserved: Option<EffectHandle>) {
        let Some(args) = args_of(request) else {
            place_decal(token, request);
            return;
        };
        if let Some(m) = fm::current() {
            m.create_in(token, &args, reserved.map(|id| id.0));
        }
    }

    pub fn destroy(handle: EffectHandle) {
        if let Some(m) = fm::current() {
            m.destroy(handle.0)
        }
    }

    pub fn kind(handle: EffectHandle) -> Option<i32> {
        Self::with_record(handle, |r| r.kind)
    }

    // EEEffect::SetLocalTo
    pub fn set_local_to(handle: EffectHandle, player: i32) -> bool {
        Self::with_record(handle, |r| {
            r.saved = false;
            r.local_only = true;
            r.player = player;
        })
        .is_some()
    }

    pub fn finish_damaged(handle: EffectHandle) -> bool {
        Self::with_record(handle, |r| r.damaged.finished = true).is_some()
    }
}
