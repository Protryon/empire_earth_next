//! Choose the most specific unit class behavior before invoking any simulation callbacks.
use crate::units::{actions::*, kinds::*, update::*};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Action {
    Sequence(i32),
    Missile,
    Projectile,
}
fn action_for(k: u64) -> Action {
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        Action::Sequence(EE_UNITS_ACTION_AIR_ANIMAL)
    } else if k & EE_CLASS_KIND_AIRPLANE != 0 {
        Action::Sequence(EE_UNITS_ACTION_AIRPLANE)
    } else if k & EE_CLASS_KIND_BUILDING_PRIEST != 0 {
        Action::Sequence(EE_UNITS_ACTION_BUILDING_PRIEST)
    } else if k & EE_CLASS_KIND_GATE != 0 {
        Action::Sequence(EE_UNITS_ACTION_GATE)
    } else if k & EE_CLASS_KIND_HELICOPTER_PRIEST != 0 {
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER_PRIEST)
    } else if k & EE_CLASS_KIND_HELICOPTER_TRANSPORT != 0 {
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER_TRANSPORT)
    } else if k & EE_CLASS_KIND_MINING_BUILDING != 0 {
        Action::Sequence(EE_UNITS_ACTION_MINING_BUILDING)
    } else if k & EE_CLASS_KIND_PLANET_SPACESHIP != 0 {
        Action::Sequence(EE_UNITS_ACTION_PLANET_SPACESHIP)
    } else if k & EE_CLASS_KIND_BASIC_CITIZEN != 0 {
        Action::Sequence(EE_UNITS_ACTION_CITIZEN)
    } else if k & EE_CLASS_KIND_BASIC_PRIEST != 0 {
        Action::Sequence(EE_UNITS_ACTION_BASIC_PRIEST)
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        Action::Sequence(EE_UNITS_ACTION_BUILDING)
    } else if k & EE_CLASS_KIND_HELICOPTER != 0 {
        Action::Sequence(EE_UNITS_ACTION_HELICOPTER)
    } else if k & EE_CLASS_KIND_LAND != 0 {
        Action::Sequence(EE_UNITS_ACTION_LAND)
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        Action::Sequence(EE_UNITS_ACTION_LANDABLE)
    } else if k & EE_CLASS_KIND_MISSILE != 0 {
        Action::Missile
    } else if k & EE_CLASS_KIND_NAVAL != 0 {
        Action::Sequence(EE_UNITS_ACTION_NAVAL)
    } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
        Action::Projectile
    } else if k & EE_CLASS_KIND_SPACESHIP != 0 {
        Action::Sequence(EE_UNITS_ACTION_SPACESHIP)
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        Action::Sequence(EE_UNITS_ACTION_SUBMERGED_NAVAL)
    } else {
        Action::Sequence(EE_UNITS_ACTION_BASE)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Update {
    Sequence(i32),
    Bomb,
    Priest,
    Torpedo,
    Citizen,
    Missile,
    Projectile,
    None,
}
fn update_for(k: u64) -> Update {
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        Update::Sequence(EE_UNITS_UPDATE_AIR_ANIMAL)
    } else if k & EE_CLASS_KIND_FORTRESS != 0 {
        Update::Sequence(EE_UNITS_UPDATE_FORTRESS)
    } else if k & EE_CLASS_KIND_BOMB != 0 {
        Update::Bomb
    } else if k & EE_CLASS_KIND_BUILDING_PRIEST != 0 {
        Update::Priest
    } else if k & EE_CLASS_KIND_GATE != 0 {
        Update::Sequence(EE_UNITS_UPDATE_GATE)
    } else if k & EE_CLASS_KIND_HELICOPTER_TRANSPORT != 0 {
        Update::Sequence(EE_UNITS_UPDATE_HELICOPTER_TRANSPORT)
    } else if k & EE_CLASS_KIND_LAND_CITIZEN != 0 {
        Update::Sequence(EE_UNITS_UPDATE_LAND_CITIZEN)
    } else if k & EE_CLASS_KIND_LAND_TRANSPORT != 0 {
        Update::Sequence(EE_UNITS_UPDATE_LAND_TRANSPORT)
    } else if k & EE_CLASS_KIND_MINING_BUILDING != 0 {
        Update::Sequence(EE_UNITS_UPDATE_MINING_BUILDING)
    } else if k & EE_CLASS_KIND_NAVAL_BUILDING != 0 {
        Update::Sequence(EE_UNITS_UPDATE_NAVAL_BUILDING)
    } else if k & EE_CLASS_KIND_NAVAL_CITIZEN != 0 {
        Update::Sequence(EE_UNITS_UPDATE_NAVAL_CITIZEN)
    } else if k & EE_CLASS_KIND_SPACE_BUILDING != 0 {
        Update::Sequence(EE_UNITS_UPDATE_SPACE_BUILDING)
    } else if k & EE_CLASS_KIND_TORPEDO != 0 {
        Update::Torpedo
    } else if k & EE_CLASS_KIND_AMBIENT != 0 {
        Update::Sequence(EE_UNITS_UPDATE_AMBIENT)
    } else if k & EE_CLASS_KIND_BASIC_CITIZEN != 0 {
        Update::Citizen
    } else if k & EE_CLASS_KIND_BASIC_PRIEST != 0 {
        Update::Sequence(EE_UNITS_UPDATE_BASIC_PRIEST)
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        Update::Sequence(EE_UNITS_UPDATE_BUILDING)
    } else if k & EE_CLASS_KIND_HELICOPTER != 0 {
        Update::Sequence(EE_UNITS_UPDATE_HELICOPTER)
    } else if k & EE_CLASS_KIND_LAND != 0 {
        Update::Sequence(EE_UNITS_UPDATE_LAND)
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        Update::Sequence(EE_UNITS_UPDATE_LANDABLE)
    } else if k & EE_CLASS_KIND_MISSILE != 0 {
        Update::Missile
    } else if k & EE_CLASS_KIND_NAVAL != 0 {
        Update::Sequence(EE_UNITS_UPDATE_NAVAL)
    } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
        Update::Projectile
    } else if k & EE_CLASS_KIND_SPACESHIP != 0 {
        Update::Sequence(EE_UNITS_UPDATE_SPACESHIP)
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        Update::Sequence(EE_UNITS_UPDATE_SUBMERGED_NAVAL)
    } else if k & EE_CLASS_KIND_TRANSPORT != 0 {
        Update::Sequence(EE_UNITS_UPDATE_TRANSPORT)
    } else {
        Update::None
    }
}

/// The AI can change the class and animation. Capture the live unit's
/// identity, initial frame and update body together after the AI returns.
struct ClassUpdate {
    target: crate::units::upd_entry::UpdateTarget,
    class: u64,
    update: Update,
}

impl ClassUpdate {
    fn read(unit: &crate::world::Unit, class: &crate::world::UnitClass) -> Self {
        Self {
            target: crate::units::upd_entry::UpdateTarget::from_unit(unit),
            class: class.as_handle(),
            update: match update_for(class_kinds_of(class.fields.mCategory)) {
                Update::Priest
                    if unit.complex.mIsFoundation
                        && unit.unit.mHitPoints > 0
                        && unit.complex.mCurrentPhysicsAction != 2 =>
                {
                    Update::None
                }
                update => update,
            },
        }
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Effect {
    None,
    Catalina,
    Naval,
    Dock,
    Land,
    Trail,
    Projectile,
}
fn effect_for(k: u64) -> Effect {
    if k & (EE_CLASS_KIND_AIR_ANIMAL
        | EE_CLASS_KIND_FORTRESS
        | EE_CLASS_KIND_HELICOPTER_PRIEST
        | EE_CLASS_KIND_HELICOPTER_TRANSPORT
        | EE_CLASS_KIND_SPACE_BUILDING)
        != 0
    {
        return Effect::None;
    }
    if k & EE_CLASS_KIND_AIRPLANE != 0 {
        Effect::Catalina
    } else if k
        & (EE_CLASS_KIND_NAVAL_BUILDING
            | EE_CLASS_KIND_SEA_ANIMAL
            | EE_CLASS_KIND_TORPEDO
            | EE_CLASS_KIND_BASIC_CITIZEN
            | EE_CLASS_KIND_BASIC_PRIEST
            | EE_CLASS_KIND_NAVAL
            | EE_CLASS_KIND_TRANSPORT)
        != 0
    {
        Effect::Naval
    } else if k & EE_CLASS_KIND_BUILDING != 0 {
        Effect::Dock
    } else if k & EE_CLASS_KIND_LAND != 0 {
        Effect::Land
    } else if k & EE_CLASS_KIND_MISSILE != 0 {
        Effect::Trail
    } else if k & EE_CLASS_KIND_PROJECTILE != 0 {
        Effect::Projectile
    } else {
        Effect::None
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Arrival {
    Landing(bool),
    OffshoreBuilding,
    Transport,
    Naval,
    Submerged,
    Base,
}
fn arrival_for(k: u64) -> Arrival {
    if k & EE_CLASS_KIND_AIR_ANIMAL != 0 {
        Arrival::Landing(true)
    } else if k & (EE_CLASS_KIND_NAVAL_BUILDING | EE_CLASS_KIND_SPACE_BUILDING) != 0 {
        Arrival::OffshoreBuilding
    } else if k & EE_CLASS_KIND_NAVAL_TRANSPORT != 0 {
        Arrival::Transport
    } else if k & EE_CLASS_KIND_LANDABLE != 0 {
        Arrival::Landing(false)
    } else if k & EE_CLASS_KIND_NAVAL != 0 {
        Arrival::Naval
    } else if k & EE_CLASS_KIND_SUBMERGED_NAVAL != 0 {
        Arrival::Submerged
    } else {
        Arrival::Base
    }
}

fn room_for(k: u64, fortress: impl FnOnce() -> bool) -> bool {
    if k & EE_CLASS_KIND_FORTRESS != 0 {
        return fortress();
    }
    k & (EE_CLASS_KIND_HELICOPTER_TRANSPORT
        | EE_CLASS_KIND_LAND_TRANSPORT
        | EE_CLASS_KIND_NAVAL_TRANSPORT
        | EE_CLASS_KIND_SPACE_TRANSPORT)
        != 0
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::combat::{
        cg_query::*,
        shots::{shot_step_of, EE_COMBAT_SHOT_MISSILE, EE_COMBAT_SHOT_PROJECTILE, EE_COMBAT_SHOT_TORPEDO},
    };
    use crate::units::{
        cls_host, uc_body::game::Game, ucb_release, uck_dispatch::game::kinds, ucs_shots, ucx_transports, upd_entry,
    };

    pub(crate) fn collect_surrounding(objects: (u64, u64), corners: i64, append: bool, tiles: &mut Vec<[i32; 2]>) {
        let k = kinds(objects.0);
        let collect = if k & EE_CLASS_KIND_GATE != 0 {
            crate::units::ucb_gate::game::collect_surrounding
        } else if k & EE_CLASS_KIND_BUILDING != 0 {
            ucb_release::game::collect_surrounding
        } else {
            crate::units::uc_rest::game::collect_surrounding
        };
        collect(objects, corners as i32 as i64, append, tiles)
    }
    pub fn action_changed(class: u64, unit: u64) {
        action_in_scope(CaptureScope::default(), class, unit);
    }
    pub(crate) fn action_in_scope(scope: CaptureScope, class: u64, unit: u64) {
        match action_for(kinds(class)) {
            Action::Missile => {
                shot_step_of(scope, EE_COMBAT_SHOT_MISSILE, false, EE_COMBAT_SO_MISSILE_ACTION, class, unit)
            }
            Action::Projectile => {
                shot_step_of(scope, EE_COMBAT_SHOT_PROJECTILE, false, EE_COMBAT_SO_PROJECTILE_ACTION, class, unit)
            }
            Action::Sequence(kind) => {
                upd_entry::ee_units_class_action_changed(kind, class, upd_entry::UpdateTarget::of(unit))
            }
        }
    }

    /// Snapshot after AI, then drop the world borrow before running class logic.
    pub fn update_after_ai(unit: u64, commands: impl FnMut(crate::units::uu_body::UnitAction)) {
        let Some(update) = crate::units::host_fwd::with_unit_and_class(unit, |_, u, class| {
            class.map(|class| ClassUpdate::read(u, class))
        })
        .flatten() else {
            return;
        };
        let class = update.class;
        let shot = |kind, func| shot_step_of(CaptureScope::default(), kind, true, func, class, unit);
        let convert = match update.update {
            Update::Sequence(kind) => upd_entry::ee_units_class_update(kind, class, update.target),
            Update::Priest => ucb_release::priest_update(&mut Game::default(), class, unit),
            Update::Bomb => return ucs_shots::bomb_update(&mut Game::default(), class, unit),
            Update::Torpedo => return shot(EE_COMBAT_SHOT_TORPEDO, EE_COMBAT_SO_TORPEDO_UPDATE),
            Update::Missile => return shot(EE_COMBAT_SHOT_MISSILE, EE_COMBAT_SO_MISSILE_UPDATE),
            Update::Projectile => return shot(EE_COMBAT_SHOT_PROJECTILE, EE_COMBAT_SO_PROJECTILE_UPDATE),
            Update::Citizen => return crate::units::ucp_people::game::citizen(class, unit),
            Update::None => return,
        };
        if convert {
            crate::units::ucp_people::game::convert_due(class, unit, commands);
        }
    }

    pub(crate) fn update_effects(class: u64, unit: u64) {
        use crate::units::rec;
        use crate::units::uc_view::effect_detailed;
        // Read unit state only after the class has a relevant effect.
        let effect = crate::units::uu_host::read(|token| {
            let cls = rec::class_view(token, class)?;
            let effect = effect_for(class_kinds_of(cls.category() as u32));
            let links = cls.links();
            match effect {
                Effect::None => return None,
                Effect::Projectile => return Some(effect),
                Effect::Trail => {
                    let trail = links.mTrailEffect;
                    if trail.is_null() {
                        return None;
                    }
                    let u = rec::unit_view(token, unit)?;
                    return (u.hit_points() > 0
                        && u.complex_fields().mVelocity != 0.0
                        && effect_detailed(trail.raw() as u64))
                    .then_some(effect);
                }
                Effect::Dock if !matches!(cls.unit_type(), 36 | 65) => return None,
                _ => {}
            }
            let ripple = links.mRippleEffect;
            if ripple.is_null() {
                return None;
            }
            let u = rec::unit_view(token, unit)?;
            let hp = u.hit_points();
            let due = match effect {
                Effect::Catalina => u.class()?.unit_type() == 731 && hp != 0,
                Effect::Land => hp > 0,
                _ => hp != 0,
            };
            (due && effect_detailed(ripple.raw() as u64)).then_some(effect)
        });
        match effect {
            Some(Effect::Projectile) => ucs_shots::projectile_effects(&mut Game::default(), class, unit),
            Some(Effect::Trail) => crate::units::uc_anim::update_trail(&mut Game::default(), class, unit),
            Some(_) => crate::units::uc_anim::update_ripples(&mut Game::default(), class, unit),
            None => {}
        }
    }

    pub(crate) fn has_arrived(class: u64, unit: u64, value: f32) -> bool {
        match arrival_for(kinds(class)) {
            Arrival::Landing(animal) => cls_host::ee_units_cls_landing_has_arrived(class, unit, value, animal),
            Arrival::OffshoreBuilding => {
                crate::units::ucb_gate::space_arrived(&mut crate::units::ucb_gate::game::GameG, class, unit, value)
            }
            Arrival::Transport => cls_host::ee_units_tr_naval_has_arrived(unit, value),
            Arrival::Naval => crate::units::ucg_ground::naval_arrived(&mut Game::default(), class, unit, value),
            Arrival::Submerged => {
                crate::units::ucg_sea::submerged_has_arrived(&mut Game::default(), class, unit, value)
            }
            Arrival::Base => crate::units::cls_move_host::ee_units_mv_has_arrived(class, unit, value) != 0,
        }
    }
    pub(crate) fn has_room(class: u64, unit: u64, cargo: u64) -> bool {
        room_for(kinds(class), || ucx_transports::fortress_has_room(&mut Game::default(), class, unit, cargo))
    }
    pub(crate) fn select_to_release(class: u64, unit: u64) -> bool {
        let k = kinds(class);
        if k & (EE_CLASS_KIND_NAVAL_BUILDING | EE_CLASS_KIND_SPACE_BUILDING) != 0 {
            ucb_release::naval_select_to_release(&mut Game::default(), class, unit)
        } else {
            k & EE_CLASS_KIND_BUILDING != 0 && ucb_release::select_to_release(&mut Game::default(), class, unit)
        }
    }
    /// `FindBoardingLocation` with typed `at` and `out` points (`objs = [class, unit, transport]`).
    pub(crate) fn boarding_location_at(objs: [u64; 3], at: [f32; 3], out: &mut [f32; 3]) -> bool {
        let [class, unit, transport] = objs;
        if kinds(class) & EE_CLASS_KIND_TRANSPORT != 0 {
            return crate::units::ucx_transports::boarding_location(
                &mut crate::units::uc_body::game::Game::default(),
                class,
                unit,
                transport,
                at,
                out,
            );
        }
        false
    }
}
#[cfg(test)]
#[path = "uck_kinds_tests.rs"]
mod tests;
