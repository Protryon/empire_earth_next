//! Compound action changes. Calls that can re-enter the game operate on handles,
//! and the next part is resolved again after every such call.
use super::{ActionNote, ActionReads};
#[cfg(not(test))]
use crate::units::rust_goal::GoalAction;
#[cfg(not(test))]
use crate::units::{
    audio::{self, Playback},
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

/// Enqueueing sets the delete flag and appends a handle. Destructors run
/// later, during roster cleanup. Use the original owner's queue for every
/// part, even if a linked part has a different player.
fn kill_chain(step: crate::units::step::UnitStep<'_>) {
    use crate::units::player_units::{queue_kill_key, Roster};
    let world = step.world;
    let player = Roster::OwnerOf(step.handle).resolve(world);
    let mut current = step.key;
    while let Some(key) = current {
        current = world.units().get(key).and_then(|unit| unit.complex.mNextPart);
        queue_kill_key(world, player, key, false);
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Height {
    Here,
    HereAndClearHeading,
    NextWaypoint,
}

impl Height {
    fn note(self) -> ActionNote {
        match self {
            Self::Here | Self::HereAndClearHeading => ActionNote::HeightHere,
            Self::NextWaypoint => ActionNote::HeightAtNextWaypoint,
        }
    }
}

impl crate::units::step::UnitStep<'_> {
    /// Read the contact and allocate its waypoint before handing the new
    /// order to SetGoal, which can release the previous goal and re-enter.
    fn return_goal(self) -> Option<u64> {
        let contact = &self.world.units().get(self.key?)?.complex;
        let at = contact.mInitialContactLocation;
        let order = crate::units::location::EeUnitsLocationGoal {
            location: [at.x, at.y, at.z],
            yaw: contact.mInitialContactHeading,
            forced_move: false,
            should_face: true,
            auto_waypoint: false,
            group_path_state: 0,
            group_movement: false,
        };
        crate::units::goal_obj::GoalSeed::Location(order).insert_in(self.world, false)
    }

    fn height_point(&mut self, height: Height) -> Option<[f32; 3]> {
        self.note_action(height.note());
        let unit = self.key.and_then(|id| self.world.units().get(id));
        match height {
            Height::Here | Height::HereAndClearHeading => Some(unit.map_or([0.; 3], |u| {
                let m = &u.physical_model.location.m;
                [m[0][3], m[1][3], m[2][3]]
            })),
            Height::NextWaypoint => unit?.waypoints.as_deref()?.front().map(|wp| wp.location),
        }
    }

    fn finish_height(mut self, height: Height, value: f32) {
        if let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
            if u.complex.mHeight != value {
                u.complex.mHeight = value;
            }
        }
        if height == Height::HereAndClearHeading {
            self.note_action(ActionNote::ClearHeading);
            crate::units::update_views::UnitStore::ClearHeading.apply_in(self.world, self.handle);
        }
    }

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

impl ActionReads<'_> {
    fn remember_contact(&mut self, tag: ActionNote) {
        #[cfg(test)]
        self.note(tag, 0, 0);
        #[cfg(not(test))]
        self.host.step(|step| step.capture_contact(tag));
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
            if let Some(goal) = self.host.step(|step| step.return_goal()) {
                crate::units::goals::set_goal(unit, goal, queue, 0, &mut crate::units::goals::ScopedGoals(self.owner));
            }
        }
    }
    pub(super) fn next_part_action(&mut self, action: u32) {
        #[cfg(test)]
        if self.host.has_next_part() {
            self.note(ActionNote::NextPartAction, i64::from(action), 0);
        }
        #[cfg(not(test))]
        {
            let part = self
                .host
                .inspect_target(|t| {
                    t.inspect_class(|world, unit, _, _| {
                        Some(world.units().handle_of_opt(unit.complex_fields().mNextPart))
                    })
                })
                .unwrap_or_default();
            if part == 0 {
                return;
            }
            self.note(ActionNote::NextPartAction, i64::from(action), 0);
            live::start_action(self.owner, part, i64::from(action));
            // Starting the part can replace its link or class.
            self.host
                .inspect_link(|world, unit| {
                    let part = door(world, unit, false);
                    crate::units::uck_kinds::ActionChange::for_unit(world, part)
                })
                .deliver(self.owner);
        }
    }
    pub(super) fn kill_unit_and_parts(&mut self) {
        self.note(ActionNote::KillUnitAndParts, 0, 0);
        #[cfg(not(test))]
        crate::units::step::UnitStep::for_owner(self.owner, self.host.unit, kill_chain);
    }
    pub(super) fn start_idle(&mut self) {
        self.note(ActionNote::StartIdle, 0, 0);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            live::start_action(self.owner, unit, i64::from(super::ACTION_IDLE));
            crate::units::uck_kinds::game::current_action(self.owner, unit, false);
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
            crate::units::uc_rest::find_target_near(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                unit,
                crate::units::uc_rest::HealingRange::FromStats,
            )
        }
    }
    pub(super) fn set_heal_goal(&mut self, healee: u64, queue: bool) {
        self.note(ActionNote::SetHealGoal, i64::from(queue), 0);
        #[cfg(test)]
        let _ = healee;
        #[cfg(not(test))]
        {
            let goal = crate::units::goal_calls::heal_in(self.owner, false, healee);
            crate::units::goals::set_goal(
                self.host.unit,
                goal,
                queue,
                0,
                &mut crate::units::goals::ScopedGoals(self.owner),
            );
        }
    }
    pub(super) fn death_sound(&mut self) {
        #[cfg(test)]
        if self.host.death_sound() {
            self.note(ActionNote::DeathSound, 0, 0);
        }
        #[cfg(not(test))]
        {
            use crate::units::cu_records::RecordQuery;
            crate::units::step::UnitStep::for_owner(self.owner, self.host.unit, |step| {
                let world = step.world;
                let cue = audio::UnitCue::Death.resolve(world, self.host.unit);
                if cue.handle == 0 {
                    return;
                }
                self.note(ActionNote::DeathSound, 0, 0);
                let params = crate::units::uck_dispatch::SoundClass(Some(self.host.class), cue.handle)
                    .resolve(world, self.host.unit);
                cue.queue(world, Playback::Spatial(params));
            });
        }
    }
    pub(super) fn find_storage_goal(&mut self, any: bool) {
        self.note(ActionNote::FindStorageGoal, i64::from(any), 0);
        #[cfg(not(test))]
        {
            let storage = ucn_noted::ee_units_ucn_find_storage(self.owner, self.host.class, self.host.unit, any);
            if storage != 0 {
                let goal = crate::units::goal_calls::gather_in(self.owner, false, 0, storage);
                crate::units::goals::set_goal(
                    self.host.unit,
                    goal,
                    false,
                    0,
                    &mut crate::units::goals::ScopedGoals(self.owner),
                );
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
                (attack.target != 0)
                    .then(|| (id.to_raw(), ucn_noted::nearest_target_building(world, self.host.class, attack.target)))
            });
            if let Some((goal, building)) = attack {
                if building != 0 {
                    crate::units::goal_obj::invoke_in(self.owner, goal, GoalAction::SetTarget, (building, 0));
                }
            }
        }
    }
    pub(super) fn queue_takeoff(&mut self) {
        #[cfg(test)]
        if self.host.exiting_unit() != -1 {
            self.note(ActionNote::QueueTakeoff, 0, 0);
        }
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let Some(request) = self.host.inspect_target(|order| {
                let exiting =
                    order.inspect_class(|_, u, _, _| Some(u.complex_fields().mExitingUnitID)).unwrap_or_default();
                (exiting != -1).then(|| order.unit().and_then(|u| takeoff(order.world, u)))
            }) else {
                return;
            };
            self.note(ActionNote::QueueTakeoff, 0, 0);
            if let Some((atc, airport)) = request {
                crate::units::atc::host_queue_request(self.owner, atc, p(unit), p(airport), 0);
            }
        }
    }
    pub(super) fn gate_sound(&mut self) {
        self.note(ActionNote::GateSound, 0, 0);
        #[cfg(not(test))]
        {
            use crate::units::cu_records::RecordQuery;
            crate::units::step::UnitStep::for_owner(self.owner, self.host.unit, |step| {
                let world = step.world;
                let sound = world.shared.sounds.handle(crate::game_ids::EESoundID::kSoundGate as u32) as u64;
                if sound != 0 {
                    let params = crate::units::uck_dispatch::SoundClass(Some(self.host.class), sound)
                        .resolve(world, self.host.unit);
                    audio::Cue::new(world, sound).queue_once(world, params);
                }
            });
        }
    }
    pub(super) fn gate_parts_action(&mut self, action: u32) {
        self.note(ActionNote::GatePartsAction, i64::from(action), 0);
        #[cfg(not(test))]
        start_doors(
            |second| self.host.inspect_link(|world, unit| door(world, unit, second)),
            |part| {
                live::start_action(self.owner, part, i64::from(action));
            },
        );
    }
    pub(super) fn set_height(&mut self, height: Height) {
        #[cfg(test)]
        {
            self.note(height.note(), 0, 0);
            if height == Height::HereAndClearHeading {
                self.clear_heading();
            }
        }
        #[cfg(not(test))]
        {
            self.host.step(|mut step| {
                if let Some(point) = step.height_point(height) {
                    let value = ucn_noted::height_at_in(step.world, self.host.class, step.handle, point);
                    step.finish_height(height, value);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_goal_copies_the_contact_before_replacing_orders() {
        use crate::units::step::UnitStep;
        let mut w = crate::World::new();
        w.goals_mut().enable_fixture_orders();
        let mut u = Box::new(crate::world::Unit::new(true));
        u.complex.mInitialContactLocation = Ge3DPoint { x: 2., y: 3., z: 4. };
        u.complex.mInitialContactHeading = -0.0;
        let (id, unit) = w.units_mut().insert(u, false);
        let goal = UnitStep::for_tick(&mut w, unit).return_goal().unwrap();
        w.units_mut().remove(id).unwrap();
        let order = crate::units::goal_calls::location_goal_of_in(&w, goal);
        assert_eq!(order.location, [2., 3., 4.]);
        assert_eq!(order.yaw.to_bits(), (-0.0f32).to_bits());
        assert!(order.should_face && !order.forced_move && !order.group_movement);
        assert!(UnitStep::for_tick(&mut w, unit).return_goal().is_none());
    }

    #[test]
    fn height_action_records_before_sampling_and_preserves_signed_zero() {
        use crate::units::step::UnitStep;
        let mut w = crate::World::new();
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.complex.mHeight = -0.;
        u.complex.mInitialContactHeading = 3.;
        u.physical_model.location.m[0][3] = 4.;
        let (id, handle) = w.units_mut().insert(u, true);
        let mut expected = crate::units::notes::Notes::default();
        expected.action_begin(10);
        w.shared.recording.unit_notes().action_begin(10);
        assert_eq!(UnitStep::new(&mut w, handle, true).height_point(Height::NextWaypoint), None);
        let mode = Height::HereAndClearHeading;
        assert_eq!(UnitStep::new(&mut w, handle, true).height_point(mode).unwrap()[0], 4.);
        UnitStep::new(&mut w, handle, true).finish_height(mode, 0.);
        let u = w.units().get(id).unwrap();
        assert!(u.complex.mHeight.is_sign_negative());
        assert_eq!(u.complex.mInitialContactHeading, -10000.);
        for note in [ActionNote::HeightAtNextWaypoint, ActionNote::HeightHere, ActionNote::ClearHeading] {
            expected.action(note as i32, 0, 0);
        }
        expected.action_end();
        w.shared.recording.unit_notes().action_end();
        assert_eq!(w.shared.recording.unit_notes().commit(8), expected.commit(8));
    }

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
    fn kill_chain_queues_each_link_once_with_the_original_player() {
        use crate::units::{player_lists::PlayerList, step::UnitStep};
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut owner = Box::new(crate::world::Player::new());
        owner.lists = Some(Box::default());
        world.set_player(player, owner);
        let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (root, a) = insert();
        let (part, b) = insert();
        let (tail, c) = insert();
        let u = world.units_mut().get_mut(root).unwrap();
        u.rts.mPlayer = Some(player);
        u.complex.mNextPart = Some(part);
        world.units_mut().get_mut(part).unwrap().complex.mNextPart = Some(tail);
        kill_chain(UnitStep::for_tick(&mut world, a));
        kill_chain(UnitStep::for_tick(&mut world, a));
        assert_eq!(world.player(player).unwrap().lists.as_deref().unwrap()[PlayerList::Killed], [a, b, c]);
        assert!([root, part, tail].iter().all(|&id| world.units().get(id).unwrap().rts.mIsQueuedForDelete));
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
