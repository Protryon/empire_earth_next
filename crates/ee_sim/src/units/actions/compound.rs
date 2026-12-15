//! Compound action changes. Calls that can re-enter the game operate on handles,
//! and the next part is resolved again after every such call.
use super::{ActionNote, ActionReads};
#[cfg(not(test))]
use crate::units::rust_goal::GoalAction;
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

fn next_part<'a>(world: &'a crate::World, part: Option<&crate::world::Unit>) -> Option<&'a crate::world::Unit> {
    world.units().get(part?.complex.mNextPart?)
}

fn door(world: &crate::World, gate: Option<&crate::world::Unit>, second: bool) -> u64 {
    let first = next_part(world, gate);
    (if second { next_part(world, first) } else { first }).map_or(0, crate::world::Unit::as_handle)
}

fn start_doors(select: impl Fn(bool) -> u64, mut start: impl FnMut(u64)) {
    for second in [false, true] {
        let part = select(second);
        if part == 0 {
            break;
        }
        start(part);
    }
}

/// Both the outgoing link and the original unit's owner can change on a kill.
fn kill_chain(select: impl Fn(Option<u64>) -> Option<(u64, u64)>, mut kill: impl FnMut(u64, u64)) {
    let mut previous = None;
    while let Some((owner, current)) = select(previous) {
        kill(owner, current);
        previous = Some(current);
    }
}

fn takeoff(world: &crate::World, unit: &crate::world::Unit) -> Option<(crate::ids::AtcId, u64)> {
    let saved = i64::from(unit.complex.mExitingUnitID as u32);
    let (_, airport) = crate::units::cu_records::passenger(world.units(), unit, saved)?;
    let u = world.units().get_by_handle(airport)?;
    let owner = world.player_handle(u.rts.mPlayer?);
    let class = u.unit.mUnitClass.and_then(|id| world.class(id));
    let idx = class.map_or(1, |c| c.fields.mAirTrafficType as usize) - 1;
    Some((world.player_by_handle(owner)?.objects.mAirTraffic[idx]?, airport))
}

impl crate::units::step::UnitStep<'_> {
    pub(super) fn capture_contact(mut self, tag: ActionNote) {
        self.note_action(tag);
        if let Some(u) = self.key.and_then(|key| self.world.units_mut().get_mut(key)) {
            remember_contact(
                &u.physical_model.location,
                &mut u.complex.mInitialContactLocation,
                &mut u.complex.mInitialContactHeading,
            );
        }
    }
}

#[cfg(not(test))]
impl ActionReads<'_> {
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
    fn remember_contact(&mut self, tag: ActionNote) {
        #[cfg(test)]
        self.note(tag, 0, 0);
        #[cfg(not(test))]
        crate::units::step::UnitStep::live(self.host.unit, |step| step.capture_contact(tag));
    }
    pub(super) fn contact_check_range(&mut self) {
        self.remember_contact(ActionNote::ContactCheckRange);
    }
    pub(super) fn contact_follow(&mut self) {
        self.remember_contact(ActionNote::ContactFollow);
    }
    pub(super) fn return_to_contact(&mut self, queue: bool) {
        self.note(ActionNote::ReturnToContact, i64::from(queue), 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            if let Some((at, heading)) =
                with_unit(unit, |u| (u.complex.mInitialContactLocation, u.complex.mInitialContactHeading))
            {
                let goal = crate::units::goal_calls::ee_units_goal_new_location(
                    false, at.x, at.y, at.z, false, true, heading, false, 0,
                );
                crate::units::goals::ee_units_unit_set_goal(unit, goal, queue, 0);
            }
        }
    }
    pub(super) fn next_part_action(&mut self, action: u32) {
        self.note(ActionNote::NextPartAction, i64::from(action), 0);
        #[cfg(not(test))]
        {
            let part = self.host.inspect_link(|world, unit| door(world, unit, false));
            live::start_action(part, i64::from(action));
            let (part, class) = self
                .host
                .inspect_link(|world, unit| {
                    let next = next_part(world, unit)?;
                    let class = next.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| c.as_handle());
                    Some((next.as_handle(), class))
                })
                .unwrap_or_default();
            live::action_changed(class, part);
        }
    }
    pub(super) fn kill_unit_and_parts(&mut self) {
        self.note(ActionNote::KillUnitAndParts, 0, 0);
        #[cfg(not(test))]
        {
            kill_chain(
                |previous| {
                    self.host.inspect_link(|world, source| {
                        let part = match previous {
                            Some(handle) => next_part(world, world.units().get_by_handle(handle))?.as_handle(),
                            None => self.host.unit,
                        };
                        Some((rec::player_handle_in(world, source.and_then(|u| u.rts.mPlayer)), part))
                    })
                },
                |owner, part| crate::units::player_units::kill_unit(owner, part, false),
            );
        }
    }
    pub(super) fn start_idle(&mut self) {
        self.note(ActionNote::StartIdle, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            live::start_action(unit, i64::from(super::ACTION_IDLE));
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
            let sight = rec::with_unit_stats(unit, |s| s.mLineOfSight).unwrap_or(0.);
            crate::units::uc_rest::find_target_near(&mut crate::units::uc_body::game::Game::default(), unit, sight)
        }
    }
    pub(super) fn set_heal_goal(&mut self, healee: u64, queue: bool) {
        self.note(ActionNote::SetHealGoal, i64::from(queue), 0);
        #[cfg(test)]
        let _ = healee;
        #[cfg(not(test))]
        {
            let goal = crate::units::goal_calls::heal(false, healee);
            crate::units::goals::ee_units_unit_set_goal(self.host.unit, goal, queue, 0);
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
                let goal = crate::units::goal_calls::gather(false, 0, storage);
                crate::units::goals::ee_units_unit_set_goal(self.host.unit, goal, false, 0);
            }
        }
    }
    pub(super) fn retarget_nearest_building(&mut self) {
        self.note(ActionNote::RetargetNearestBuilding, 0, 0);
        #[cfg(not(test))]
        {
            let attack = self.host.inspect_link(|world, unit| {
                let id = unit?.complex.mGoalState?;
                let goal = world.goals().get(id)?;
                if goal.kind != crate::combat::goal_dispatch::GOAL_ATTACK_UNIT {
                    return None;
                }
                let crate::world::GoalKind::AttackUnit(attack) = &goal.state else { return None };
                (attack.target != 0).then_some((id.to_raw(), attack.target))
            });
            if let Some((goal, target)) = attack {
                let building = ucn_noted::ee_units_ucn_nearest_target_building(self.host.class, target);
                if building != 0 {
                    crate::units::goal_obj::invoke(goal, GoalAction::SetTarget, (building, 0));
                }
            }
        }
    }
    pub(super) fn queue_takeoff(&mut self) {
        self.note(ActionNote::QueueTakeoff, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            if let Some((atc, airport)) = self.host.inspect_link(|world, u| takeoff(world, u?)) {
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
    pub(super) fn gate_parts_action(&mut self, action: u32) {
        self.note(ActionNote::GatePartsAction, i64::from(action), 0);
        #[cfg(not(test))]
        start_doors(
            |second| self.host.inspect_link(|world, unit| door(world, unit, second)),
            |part| {
                live::start_action(part, i64::from(action));
            },
        );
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
            let point = with_unit(self.host.unit, |u| u.waypoints.as_deref()?.front().map(|wp| wp.location)).flatten();
            if let Some(point) = point {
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
        let mut world = crate::World::new();
        let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (head, _) = insert();
        let (first, a) = insert();
        let (next, _) = insert();
        let (replacement, b) = insert();
        let (last, c) = insert();
        world.units_mut().get_mut(head).unwrap().complex.mNextPart = Some(first);
        world.units_mut().get_mut(first).unwrap().complex.mNextPart = Some(next);
        world.units_mut().get_mut(replacement).unwrap().complex.mNextPart = Some(last);
        let world = std::cell::RefCell::new(world);
        let select = |second| {
            let w = world.borrow();
            door(&w, w.units().get(head), second)
        };
        let mut started = vec![];
        start_doors(select, |id| {
            started.push(id);
            world.borrow_mut().units_mut().get_mut(head).unwrap().complex.mNextPart = Some(replacement);
        });
        assert_eq!(started, [a, c]);
        started.clear();
        start_doors(select, |id| {
            started.push(id);
            world.borrow_mut().units_mut().get_mut(head).unwrap().complex.mNextPart = None;
        });
        assert_eq!(started, [b]);
        start_doors(select, |_| panic!("missing gate door"));
    }

    #[test]
    fn kill_follows_links_after_each_callback() {
        let part = Cell::new((5, 2));
        let mut killed = vec![];
        kill_chain(
            |previous| match previous {
                None => Some((4, 1)),
                Some(1) => Some(part.get()),
                _ => None,
            },
            |owner, id| {
                killed.push((owner, id));
                part.set((6, 3));
            },
        );
        assert_eq!(killed, [(4, 1), (6, 3)]);
    }

    #[test]
    fn takeoff_resolves_a_high_saved_id_to_its_owners_control() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let control = world.atcs_mut().insert(Default::default());
        let mut p = Box::new(crate::world::Player::new());
        p.objects.mAirTraffic[0] = Some(control);
        world.set_player(player, p);
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mPlayer = Some(player);
        u.rts.mUnitID = 0xffff_1234;
        let (id, object) = world.units_mut().insert(u, true);
        let mut carrier = crate::world::Unit::new(true);
        carrier.complex.mExitingUnitID = 0xffff_1234u32 as _;
        carrier.complex.mCargo.push(Some(id));
        assert_eq!(takeoff(&world, &carrier), Some((control, object)));
        world.units_mut().remove(id);
        assert!(takeoff(&world, &carrier).is_none());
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
