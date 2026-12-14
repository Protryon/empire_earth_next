//! Compound action changes. Calls that can re-enter the game operate on handles,
//! and the next part is resolved again after every such call.
use super::{ActionNote, ActionReads};
#[cfg(not(test))]
use crate::units::{
    audio::{self, Playback},
    rec::{self, with_unit, with_unit_mut},
    uai_fwd_view::{self as live, p},
    ucn_noted,
};
use ee_base::math::{
    types::{Ge3DPoint, GeTransformation, GeVector},
    um::um_arctan2,
};

fn remember_contact(at: &GeTransformation, position: &mut Ge3DPoint, heading: &mut f32) {
    let d = at.apply_vector(GeVector { x: 0., y: 1., z: 0. });
    let yaw = um_arctan2(-d.x, d.y);
    // Both the setter and the inline version keep the old signed zero on equality.
    if [position.x, position.y, position.z] != [at.x(), at.y(), 0.] {
        *position = Ge3DPoint { x: at.x(), y: at.y(), z: 0. };
    }
    if *heading != yaw {
        *heading = yaw;
    }
}

#[cfg(not(test))]
fn next_part(unit: u64) -> u64 {
    rec::with_units(|units| units.get_by_handle(unit).map_or(0, |u| units.handle_of_opt(u.complex.mNextPart)))
}

fn start_doors(gate: u64, next: impl Fn(u64) -> u64, mut start: impl FnMut(u64)) {
    let part = next(gate);
    if part == 0 {
        return;
    }
    start(part);
    let part = next(gate);
    if part == 0 {
        return;
    }
    let second = next(part);
    if second != 0 {
        start(second);
    }
}

fn kill_chain(unit: u64, next: impl Fn(u64) -> u64, mut kill: impl FnMut(u64)) {
    let mut current = unit;
    loop {
        kill(current);
        current = next(current);
        if current == 0 {
            return;
        }
    }
}

#[cfg(not(test))]
impl ActionReads<'_> {
    fn remember_contact(&self) {
        with_unit_mut(self.host.unit, |u| {
            remember_contact(
                &u.physical_model.location,
                &mut u.complex.mInitialContactLocation,
                &mut u.complex.mInitialContactHeading,
            )
        });
    }
    fn sound_parameters(&self, sound: u64) -> [f32; 3] {
        let mut params = [0.; 3];
        let [x, y, z] = &mut params;
        crate::units::uck_dispatch::game::ee_units_uck_sound(p(self.host.class), p(self.host.unit), p(sound), x, y, z);
        params
    }
    fn set_height_at(&self, [x, y, z]: [f32; 3]) {
        let h = ucn_noted::ee_units_ucn_height_at(self.host.class, self.host.unit, x, y, z);
        with_unit_mut(self.host.unit, |u| {
            if u.complex.mHeight != h {
                u.complex.mHeight = h;
            }
        });
    }
}

impl ActionReads<'_> {
    pub(super) fn contact_check_range(&mut self) {
        self.note(ActionNote::ContactCheckRange, 0, 0);
        #[cfg(not(test))]
        self.remember_contact();
    }
    pub(super) fn contact_follow(&mut self) {
        self.note(ActionNote::ContactFollow, 0, 0);
        #[cfg(not(test))]
        self.remember_contact();
    }
    pub(super) fn return_to_contact(&mut self, mode: i64) {
        self.note(ActionNote::ReturnToContact, mode, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            if let Some((at, heading)) =
                with_unit(unit, |u| (u.complex.mInitialContactLocation, u.complex.mInitialContactHeading))
            {
                let goal = crate::units::goal_calls::ee_units_goal_new_location(
                    false, at.x, at.y, at.z, false, true, heading, false, 0,
                );
                crate::units::goals::ee_units_unit_set_goal(unit, goal, mode != 0, 0);
            }
        }
    }
    pub(super) fn next_part_action(&mut self, action: i64) {
        self.note(ActionNote::NextPartAction, action, 0);
        #[cfg(not(test))]
        {
            live::start_action(next_part(self.host.unit), action);
            let part = next_part(self.host.unit);
            live::action_changed(live::class_of(part), part);
        }
    }
    pub(super) fn kill_unit_and_parts(&mut self) {
        self.note(ActionNote::KillUnitAndParts, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            kill_chain(unit, next_part, |part| {
                crate::units::player_units::kill_unit(rec::unit_player_handle(unit), part, false)
            });
        }
    }
    pub(super) fn start_idle(&mut self) {
        self.note(ActionNote::StartIdle, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            live::start_action(unit, super::ACTION_IDLE);
            live::action_changed(live::class_of(unit), unit);
        }
    }
    pub(super) fn find_healee(&mut self) -> Option<u64> {
        self.note(ActionNote::FindHealee, 0, 0);
        #[cfg(test)]
        {
            self.host.healee
        }
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let sight = rec::with_unit_stats(unit, |s| s.mLineOfSight).unwrap_or(0.).to_bits() as i64;
            let mut healee = 0;
            crate::units::uc_rest::game::find_target_near((self.host.class, unit), sight, &mut healee).then_some(healee)
        }
    }
    pub(super) fn set_heal_goal(&mut self, healee: u64, mode: i64) {
        self.note(ActionNote::SetHealGoal, mode, 0);
        #[cfg(test)]
        let _ = healee;
        #[cfg(not(test))]
        {
            let op = crate::combat::goal_dispatch::EE_COMBAT_GOAL_NEW_HEAL;
            let goal = crate::units::goal_calls::ee_units_goal_new_io(15, false, op, healee, 0, None);
            crate::units::goals::ee_units_unit_set_goal(self.host.unit, goal, mode != 0, 0);
        }
    }
    pub(super) fn play_death_sound(&mut self) {
        self.note(ActionNote::DeathSound, 0, 0);
        #[cfg(not(test))]
        {
            let sound = rec::with_unit_upgrade(self.host.unit, |u| u.links.mDeathSound.raw() as u64).unwrap_or(0);
            audio::play(sound, Playback::Spatial(self.sound_parameters(sound)));
        }
    }
    pub(super) fn find_storage_goal(&mut self, any: bool) {
        self.note(ActionNote::FindStorageGoal, i64::from(any), 0);
        #[cfg(not(test))]
        {
            let storage = ucn_noted::ee_units_ucn_find_storage(self.host.class, self.host.unit, any);
            if storage != 0 {
                let op = crate::units::rust_goal::EE_UNITS_GOAL_NEW_GATHER;
                let goal = crate::units::goal_calls::ee_units_goal_new_io(6, false, op, 0, storage, None);
                crate::units::goals::ee_units_unit_set_goal(self.host.unit, goal, false, 0);
            }
        }
    }
    pub(super) fn retarget_nearest_building(&mut self) {
        self.note(ActionNote::RetargetNearestBuilding, 0, 0);
        #[cfg(not(test))]
        {
            let state =
                with_unit(self.host.unit, |u| u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw) as usize)
                    .unwrap_or(0);
            let goal = live::goal_of_kind(state, 2) as u64;
            let target = || crate::combat::goal_attack::ee_combat_attack_of(goal).target as u64;
            if goal != 0 && target() != 0 {
                let building = ucn_noted::ee_units_ucn_nearest_target_building(self.host.class, target());
                if building != 0 {
                    crate::units::goal_obj::invoke(
                        goal,
                        crate::combat::goal_dispatch::EE_COMBAT_GOAL_SET_TARGET,
                        (building, 0),
                    );
                }
            }
        }
    }
    pub(super) fn queue_takeoff(&mut self) {
        self.note(ActionNote::QueueTakeoff, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let exiting = with_unit(unit, |u| u.complex.mExitingUnitID as u32).unwrap_or(0);
            let airport = live::find_passenger(unit, exiting) as u64;
            if airport == 0 {
                return;
            }
            let controller = crate::units::host_fwd::with_unit_and_class(airport, |world, u, class| {
                let owner = world.player_handle(u.rts.mPlayer?);
                let idx = class.map_or(1, |c| c.fields.mAirTrafficType as usize) - 1;
                world.player_by_handle(owner)?.objects.mAirTraffic[idx]
            })
            .flatten();
            if let Some(atc) = controller {
                crate::units::atc::host_queue_request(atc, p(unit), p(airport), 0);
            }
        }
    }
    pub(super) fn gate_sound(&mut self) {
        self.note(ActionNote::GateSound, 0, 0);
        #[cfg(not(test))]
        {
            let sound = crate::world::game_hooks::shared().sounds.handle(crate::game_ids::EESoundID::kSoundGate as u32);
            if sound != 0 {
                audio::one_shot(sound as usize, self.sound_parameters(sound as u64));
            }
        }
    }
    pub(super) fn gate_parts_action(&mut self, action: i64) {
        self.note(ActionNote::GatePartsAction, action, 0);
        #[cfg(not(test))]
        start_doors(self.host.unit, next_part, |part| {
            live::start_action(part, action);
        });
    }
    pub(super) fn height_here(&mut self) {
        self.note(ActionNote::HeightHere, 0, 0);
        #[cfg(not(test))]
        {
            let point = with_unit(self.host.unit, |u| {
                let m = &u.physical_model.location.m;
                [m[0][3], m[1][3], m[2][3]]
            })
            .unwrap_or_default();
            self.set_height_at(point);
        }
    }
    pub(super) fn height_at_next_waypoint(&mut self) {
        self.note(ActionNote::HeightAtNextWaypoint, 0, 0);
        #[cfg(not(test))]
        {
            let mut point = [0.; 3];
            if live::next_waypoint_point(self.host.unit, &mut point) == 0 {
                self.set_height_at(point);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn starting_one_door_can_remove_or_replace_its_neighbor() {
        let first = Cell::new(2);
        let next = |id| match id {
            1 => first.get(),
            2 => 3,
            4 => 5,
            _ => 0,
        };
        let mut started = vec![];
        start_doors(1, next, |id| {
            started.push(id);
            first.set(4);
        });
        assert_eq!(started, [2, 5]);
        started.clear();
        start_doors(1, next, |id| {
            started.push(id);
            first.set(0);
        });
        assert_eq!(started, [4]);
        start_doors(1, next, |_| panic!("missing gate door"));
    }
    #[test]
    fn kill_follows_links_after_each_callback() {
        let part = Cell::new(2);
        let mut killed = vec![];
        kill_chain(
            1,
            |id| if id == 1 { part.get() } else { 0 },
            |id| {
                killed.push(id);
                part.set(3);
            },
        );
        assert_eq!(killed, [1, 3]);
    }
    #[test]
    fn contact_is_flat_and_keeps_equal_signed_zeros() {
        let mut at = GeTransformation::default();
        at.m[1][1] = 1.;
        at.m[2][3] = 5.;
        let mut pos = Ge3DPoint { x: -0., y: 0., z: 0. };
        let mut yaw = 0.;
        remember_contact(&at, &mut pos, &mut yaw);
        assert!(pos.x.is_sign_negative());
        at.m[0][3] = 2.;
        remember_contact(&at, &mut pos, &mut yaw);
        assert_eq!([pos.x, pos.y, pos.z], [2., 0., 0.]);
    }
}
