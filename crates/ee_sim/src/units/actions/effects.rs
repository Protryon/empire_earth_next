//! Action side effects. Capture tags are only serialized to the USST
//! digest, and never select which operation runs.
use super::{ActionNote, ActionReads};
#[cfg(not(test))]
use crate::ids::GoalId;
#[cfg(not(test))]
use crate::units::{
    cls_dispatch::EE_UNITS_BODY_CALL_PARATROOP_PLANE,
    cu_body::{game::run_body, *},
    cu_life::EE_UNITS_CU_DO_CLEAR_GOALS,
    cu_misc::{EE_UNITS_CU_DO_FLEE_AFTER_CALAMITY, EE_UNITS_CU_DO_UPDATE_WATER_STATE},
    cu_small::EE_UNITS_CU_S_DO_RELEASE_HEAL_EFFECT,
    cu_view::game_time,
    cu_world::EE_UNITS_CU_DO_RELEASE_CONVERSION_EFFECT,
    rec::{with_unit, with_unit_mut},
    uai_fwd_view::{action_changed, goal_state_call, p},
    uc_create::{game::call as uc, *},
    uca_air::{game::call as uca, *},
    ucb_release::{game::ee_units_ucb_call as ucb, *},
};
impl ActionReads<'_> {
    pub(super) fn note(&mut self, tag: ActionNote, a: i64, b: i64) {
        #[cfg(test)]
        self.host.log.push((tag as i32, a, b));
        #[cfg(not(test))]
        crate::units::notes::action(tag as i32, a, b);
    }
    pub(super) fn unit_died(&mut self) {
        self.note(ActionNote::UnitDied, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            uc(EE_UNITS_UC_DO_UNIT_DIED, [class, unit, 0], [0, 0], None, None);
        }
    }
    pub(super) fn find_safe_location(&mut self) {
        self.note(ActionNote::FindSafeLocation, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            uc(EE_UNITS_UC_DO_FIND_SAFE_LOCATION, [class, unit, 0], [0, 0], None, None);
        }
    }
    pub(super) fn release_unit(&mut self) {
        self.note(ActionNote::ReleaseUnit, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            ucb(EE_UNITS_UCB_DO_RELEASE_UNIT, [class, unit, 0], [0, 0], None);
        }
    }
    pub(super) fn attacked(&mut self) {
        self.note(ActionNote::Attacked, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::ucn_noted::ee_units_ucn_attacked(class, unit);
        }
    }
    pub(super) fn flee_attacker(&mut self) {
        self.note(ActionNote::FleeAttacker, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::cls_move_host::ee_units_mv_flee_attacker(class, unit);
        }
    }
    pub(super) fn path_to_goal(&mut self) {
        self.note(ActionNote::PathToGoal, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::cls_move_host::ee_units_mv_path_to_goal(class, unit);
        }
    }
    pub(super) fn call_paratroop_plane(&mut self) {
        self.note(ActionNote::CallParatroopPlane, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::uck_dispatch::game::run_dispatch(
                EE_UNITS_BODY_CALL_PARATROOP_PLANE,
                (class, unit),
                (0, 0, 0),
                None,
            );
        }
    }
    pub(super) fn return_to_airport(&mut self) {
        self.note(ActionNote::ReturnToAirport, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            uca(EE_UNITS_UCA_DO_AIR_ANIMAL_RETURN, [class, unit], 0);
        }
    }
    pub(super) fn air_animal_path(&mut self) {
        self.note(ActionNote::AirAnimalPath, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            uca(EE_UNITS_UCA_DO_AIR_ANIMAL_PATH, [class, unit], 0);
        }
    }
    pub(super) fn fly_off_map(&mut self) {
        self.note(ActionNote::FlyOffMap, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::uca_air::game::depart(class, unit);
        }
    }
    pub(super) fn circle_side(&mut self) {
        self.note(ActionNote::CircleSide, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cls_carrier_host::ee_units_cr_circle_side(unit);
        }
    }
    pub(super) fn unit_goal_done(&mut self) {
        self.note(ActionNote::UnitGoalDone, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::player_kind::unit_goal_done(crate::units::cu_fwd_view::owner(unit), unit);
        }
    }
    pub(super) fn deselect(&mut self) {
        self.note(ActionNote::Deselect, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::group_host::selection_call(
                crate::units::cu_fwd_view::owner(unit),
                7,
                (unit, 0),
                &[],
                (false, false),
            );
        }
    }
    pub(super) fn kill(&mut self, visible: bool) {
        self.note(ActionNote::Kill, i64::from(visible), 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            use crate::units::unit_calls::{game::ee_units_unit_call, EE_UNITS_VC_KILL};
            ee_units_unit_call(EE_UNITS_VC_KILL, p(unit), i64::from(visible), 0, 0, 0);
        }
    }
    pub(super) fn place_track_decal(&mut self) {
        self.note(ActionNote::PlaceTrackDecal, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            if let Some(request) = crate::units::rec::with_unit_class(unit, |u, c| {
                let t = &u.physical_model.location;
                EffectRequest {
                    graphic_effect: c.links.mBloodStainEffect.raw() as u64,
                    place: EffectPlace::TrackDecal {
                        at: ee_base::math::types::Ge3DPoint { x: t.x(), y: t.y(), z: t.z() },
                        unit_type: c.fields.mUnitType,
                        heading: [t.m[0][0], t.m[1][0]],
                    },
                }
            })
            .filter(|r| r.graphic_effect != 0)
            {
                effects().create(&request);
            }
        }
    }
    pub(super) fn random_animation_time(&mut self) {
        self.note(ActionNote::RandomAnimationTime, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let model = crate::units::host_fwd::unit_stats_model(unit) as u64;
            let anim = with_unit(unit, |u| u.complex.mAnimation as usize).unwrap_or(0);
            let hold = crate::units::rec::with_graphic_fields(model, |g| g.mHoldTimes[anim] as i32).unwrap_or(0);
            let t = crate::units::uc_view::physics_random_range(0, hold) as u32;
            with_unit_mut(unit, |u| u.complex.mAnimationTime = t);
        }
    }
    pub(super) fn cloak_chain(&mut self) {
        self.note(ActionNote::CloakChain, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::player_rest::game::ee_units_cloak_chain(unit, 1, true);
        }
    }
    pub(super) fn move_to_tile_centre(&mut self) {
        self.note(ActionNote::MoveToTileCentre, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            let w = crate::units::uc_create::EE_UNITS_UC_DO_MOVE_TO_TILE_CENTRE;
            crate::units::uc_create::game::call(w, [class, unit, 0], [0, 0], None, None);
        }
    }
    pub(super) fn flee(&mut self) {
        self.note(ActionNote::Flee, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::cls_move_host::ee_units_mv_flee(class, unit);
        }
    }
    pub(super) fn find_path(&mut self) {
        self.note(ActionNote::FindPath, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::cls_move_host::ee_units_mv_find_path(class, unit);
        }
    }
    pub(super) fn next_waypoint(&mut self) {
        self.note(ActionNote::NextWaypoint, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::cls_move_host::ee_units_mv_next_waypoint(class, unit);
        }
    }
    pub(super) fn heal(&mut self) {
        self.note(ActionNote::Heal, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::uc_body::game::ee_units_uc_body(
                crate::units::uc_body::EE_UNITS_UC_DO_HEAL,
                p(class),
                p(unit),
            );
        }
    }
    pub(super) fn hide_conversion_effects(&mut self) {
        self.note(ActionNote::HideConversionEffects, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            crate::units::ucp_people::game::ee_units_ucp_call(
                crate::units::ucp_people::EE_UNITS_UCP_DO_HIDE_CONVERSION,
                p(class),
                p(unit),
                0,
                0,
            );
        }
    }
    pub(super) fn class_action_changed(&mut self) {
        self.note(ActionNote::ClassActionChanged, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.host.class;
            action_changed(class, unit);
        }
    }
    pub(super) fn goal_step(&mut self) {
        self.note(ActionNote::GoalStep, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            goal_state_call(unit, crate::units::rust_goal::EE_UNITS_GOAL_STEP);
        }
    }
    pub(super) fn face_yaw(&mut self) -> bool {
        self.note(ActionNote::FaceYaw, 0, 0);
        #[cfg(test)]
        {
            self.host.face_yaw
        }
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            goal_state_call(unit, crate::units::rust_goal::EE_UNITS_GOAL_FACE_YAW) != 0
        }
    }
    pub(super) fn goal_start_time(&mut self) {
        self.note(ActionNote::GoalStartTime, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::goal_obj::goal_set_start_time(
                with_unit(unit, |x| x.complex.mGoalState.map_or(0, GoalId::to_raw)).unwrap_or(0),
                game_time() as u32,
            );
        }
    }
    pub(super) fn drop_path(&mut self) {
        self.note(ActionNote::DropPath, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::waypoints::ee_units_waypoints_drop(unit);
        }
    }
    pub(super) fn release_heal_effect(&mut self) {
        self.note(ActionNote::ReleaseHealEffect, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cu_small::game::ee_units_cu_small(
                EE_UNITS_CU_S_DO_RELEASE_HEAL_EFFECT,
                unit as usize as _,
                std::ptr::null_mut(),
                0,
            );
        }
    }
    pub(super) fn opaque_chain(&mut self) {
        self.note(ActionNote::OpaqueChain, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::uca_air::game::run_uca(
                crate::units::uca_air::EE_UNITS_UCA_DO_OPACITY_CHAIN,
                (0, unit),
                &mut [1.0, 0.0, 0.0],
            );
        }
    }
    pub(super) fn animation(&mut self, animation: i64, flag: i64) {
        self.note(ActionNote::SetAnimation, animation, flag);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            run_body(EE_UNITS_CU_DO_SET_ANIMATION, unit, (animation as i32 as i64, -1, i64::from(flag != 0)));
        }
    }
    pub(super) fn clear_goals(&mut self) {
        self.note(ActionNote::ClearGoals, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            run_body(EE_UNITS_CU_DO_CLEAR_GOALS, unit, (0, 0, 0));
        }
    }
    pub(super) fn start_action(&mut self, command: i64) {
        self.note(ActionNote::StartAction, command, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            run_body(EE_UNITS_CU_DO_START_ACTION, unit, (command as i32 as i64, 0, 0));
        }
    }
    pub(super) fn release_conversion_effect(&mut self) {
        self.note(ActionNote::ReleaseConversionEffect, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            run_body(EE_UNITS_CU_DO_RELEASE_CONVERSION_EFFECT, unit, (0, 0, 0));
        }
    }
    pub(super) fn update_water_state(&mut self) {
        self.note(ActionNote::UpdateWaterState, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            run_body(EE_UNITS_CU_DO_UPDATE_WATER_STATE, unit, (0, 0, 0));
        }
    }
    pub(super) fn flee_after_calamity(&mut self) {
        self.note(ActionNote::FleeAfterCalamity, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            run_body(EE_UNITS_CU_DO_FLEE_AFTER_CALAMITY, unit, (0, 0, 0));
        }
    }
}
