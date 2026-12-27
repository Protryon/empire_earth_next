//! Compound action changes. Calls that can re-enter the game operate on handles,
//! and the next part is resolved again after every such call.
use super::{ActionNote, ActionReads};
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitActionID;
#[cfg(not(test))]
use crate::units::rust_goal::GoalAction;
#[cfg(not(test))]
use crate::units::{uai_fwd_view as live, ucn_noted};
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
    world.units().get(part?.complex.next_part?)
}

fn door(world: &crate::World, gate: Option<&crate::world::Unit>, second: bool) -> Option<UnitHandle> {
    let first = next_part(world, gate);
    (if second { next_part(world, first) } else { first }).and_then(crate::world::Unit::key)
}

fn start_doors(
    sim_world: &mut crate::World,
    select: impl Fn(bool, &crate::World) -> Option<UnitHandle>,
    mut start: impl FnMut(UnitHandle, &mut crate::World),
) {
    for second in [false, true] {
        let Some(part) = select(second, sim_world) else { break };
        start(part, sim_world);
    }
}

/// Enqueueing sets the delete flag and appends a handle. Destructors run
/// later, during roster cleanup. Use the original owner's queue for every
/// part, even if a linked part has a different player.
pub(super) fn kill_chain(step: &mut crate::units::step::UnitStep<'_>) {
    use crate::units::player_units::{queue_kill_key, Roster};
    let world = &mut *step.world;
    let player = Roster::OwnerOf(step.handle).resolve_key(world);
    let mut current = step.key;
    while let Some(key) = current {
        current = world.units().get(key).and_then(|unit| unit.complex.next_part);
        queue_kill_key(world, player, key, false);
    }
}

fn takeoff(world: &crate::World, unit: &crate::world::Unit) -> Option<(crate::ids::AtcId, crate::ids::UnitId)> {
    let saved = i64::from(unit.complex.exiting_unit_id as u32);
    let (_, plane) = crate::units::cu_records::passenger(world.units(), unit, saved)?;
    let plane = world.units().id_of_handle(plane)?;
    let u = world.units().get(plane)?;
    let class = u.unit.unit_class.and_then(|id| world.class(id));
    let slot = crate::units::atc::ControllerSlot::for_class_or_first(class)?;
    Some((slot.for_unit(world, u)?, plane))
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
    fn return_goal(self) -> Option<crate::ids::GoalId> {
        let contact = &self.world.units().get(self.key?)?.complex;
        let at = contact.initial_contact_location;
        let order = crate::units::location::EeUnitsLocationGoal {
            location: [at.x, at.y, at.z],
            yaw: contact.initial_contact_heading,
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
            if u.complex.height != value {
                u.complex.height = value;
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
                &mut u.complex.initial_contact_location,
                &mut u.complex.initial_contact_heading,
            );
        }
    }
}

impl ActionReads<'_> {
    fn remember_contact(&mut self, tag: ActionNote, sim_world: &mut crate::World) {
        #[cfg(test)]
        self.note(tag, 0, 0, sim_world);
        #[cfg(not(test))]
        self.host.step(|step| step.capture_contact(tag), sim_world);
    }
    pub(super) fn contact_check_range(&mut self, sim_world: &mut crate::World) {
        self.remember_contact(ActionNote::ContactCheckRange, sim_world);
    }
    pub(super) fn contact_follow(&mut self, sim_world: &mut crate::World) {
        self.remember_contact(ActionNote::ContactFollow, sim_world);
    }
    pub(super) fn return_to_contact(&mut self, queue: bool, sim_world: &mut crate::World) {
        self.note(ActionNote::ReturnToContact, i64::from(queue), 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            if let Some(goal) = self.host.step(|step| step.return_goal(), sim_world) {
                crate::units::goals::set_goal(
                    unit,
                    Some(goal),
                    queue,
                    0,
                    &mut crate::units::goals::ScopedGoals(self.owner),
                    sim_world,
                );
            }
        }
    }
    pub(super) fn next_part_action(&mut self, action: EEUnitActionID, sim_world: &mut crate::World) {
        #[cfg(test)]
        if self.host.has_next_part() {
            self.note(ActionNote::NextPartAction, action as i64, 0, sim_world);
        }
        #[cfg(not(test))]
        {
            let part = self
                .host
                .inspect_target(
                    |t| {
                        t.inspect_class(|world, unit, _| {
                            Some(world.units().key_of_opt(unit.complex_fields().next_part))
                        })
                    },
                    sim_world,
                )
                .flatten();
            let Some(part) = part else { return };
            self.note(ActionNote::NextPartAction, action as i64, 0, sim_world);
            live::start_action(self.owner, Some(part), action, sim_world);
            // Starting the part can replace its link or class.
            self.host
                .inspect_link(
                    |world, unit| {
                        let part = door(world, unit, false);
                        crate::units::uck_kinds::ActionChange::for_unit(world, part)
                    },
                    sim_world,
                )
                .deliver(self.owner, sim_world);
        }
    }
    pub(super) fn give_up_path(&mut self, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        if self.host.step(|mut step| step.defer_fishing(), sim_world) {
            return;
        }
        self.note(ActionNote::StartIdle, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            live::start_action(self.owner, unit, EEUnitActionID::kActionIdle, sim_world);
            crate::units::uck_kinds::game::current_action(self.owner, unit, false, sim_world);
        }
    }
    pub(super) fn find_healee(&mut self, sim_world: &mut crate::World) -> Option<Option<UnitHandle>> {
        self.note(ActionNote::FindHealee, 0, 0, sim_world);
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
                sim_world,
            )
        }
    }
    pub(super) fn set_heal_goal(&mut self, healee: Option<UnitHandle>, queue: bool, sim_world: &mut crate::World) {
        self.note(ActionNote::SetHealGoal, i64::from(queue), 0, sim_world);
        #[cfg(test)]
        let _ = healee;
        #[cfg(not(test))]
        {
            let goal = crate::units::goal_calls::heal_in(self.owner, false, healee, sim_world);
            crate::units::goals::set_goal(
                self.host.unit,
                Some(goal),
                queue,
                0,
                &mut crate::units::goals::ScopedGoals(self.owner),
                sim_world,
            );
        }
    }
    pub(super) fn find_storage_goal(&mut self, any: bool, sim_world: &mut crate::World) {
        self.note(ActionNote::FindStorageGoal, i64::from(any), 0, sim_world);
        #[cfg(not(test))]
        {
            let storage = crate::units::rust_goal::StorageRequest::Dispatched { class: self.host.class, any }.find(
                self.owner,
                self.host.unit,
                sim_world,
            );
            if storage.is_some() {
                let goal = crate::units::goal_calls::gather_in(self.owner, false, None, storage, sim_world);
                crate::units::goals::set_goal(
                    self.host.unit,
                    Some(goal),
                    false,
                    0,
                    &mut crate::units::goals::ScopedGoals(self.owner),
                    sim_world,
                );
            }
        }
    }
    pub(super) fn retarget_nearest_building(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::RetargetNearestBuilding, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let attack = self.host.inspect_link(
                |world, unit| {
                    let id = unit?.complex.goal_state?;
                    let goal = world.goals().get(id)?;
                    if goal.kind != crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit {
                        return None;
                    }
                    let crate::world::GoalKind::AttackUnit(attack) = &goal.state else { return None };
                    let target = attack.target?;
                    Some((id, ucn_noted::nearest_target_building(world, self.host.class, Some(target))))
                },
                sim_world,
            );
            if let Some((goal, building)) = attack {
                if building.is_some() {
                    crate::units::goal_obj::invoke_in(
                        self.owner,
                        goal,
                        GoalAction::SetTarget,
                        crate::units::rust_goal::GoalArgs::Unit(building),
                        sim_world,
                    );
                }
            }
        }
    }
    pub(super) fn queue_takeoff(&mut self, sim_world: &mut crate::World) {
        #[cfg(test)]
        if self.host.exiting_unit() != -1 {
            self.note(ActionNote::QueueTakeoff, 0, 0, sim_world);
        }
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let Some(request) = self.host.inspect_target(
                |order| {
                    let exiting =
                        order.inspect_class(|_, u, _| Some(u.complex_fields().exiting_unit_id)).unwrap_or_default();
                    (exiting != -1).then(|| order.unit().and_then(|u| takeoff(order.world, u)))
                },
                sim_world,
            ) else {
                return;
            };
            self.note(ActionNote::QueueTakeoff, 0, 0, sim_world);
            let units = sim_world.units();
            if let (Some((atc, plane)), Some(airport)) = (request, units.id_of_handle(unit)) {
                crate::units::atc::host_queue_request(
                    self.owner,
                    atc,
                    airport,
                    plane,
                    crate::units::atc::RequestKind::TAKEOFF,
                    sim_world,
                );
            }
        }
    }
    pub(super) fn gate_parts_action(&mut self, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.note(ActionNote::GatePartsAction, action as i64, 0, sim_world);
        #[cfg(not(test))]
        start_doors(
            sim_world,
            |second, sim_world| self.host.inspect_link(|world, unit| door(world, unit, second), sim_world),
            |part, sim_world| {
                live::start_action(self.owner, Some(part), action, sim_world);
            },
        );
    }
    pub(super) fn set_height(&mut self, height: Height, sim_world: &mut crate::World) {
        #[cfg(test)]
        {
            self.note(height.note(), 0, 0, sim_world);
            if height == Height::HereAndClearHeading {
                self.clear_heading(sim_world);
            }
        }
        #[cfg(not(test))]
        {
            self.host.step(
                |mut step| {
                    if let Some(point) = step.height_point(height) {
                        let value = ucn_noted::height_at_in(step.world, self.host.class, step.handle, point);
                        step.finish_height(height, value);
                    }
                },
                sim_world,
            );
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
        u.complex.initial_contact_location = Ge3DPoint { x: 2., y: 3., z: 4. };
        u.complex.initial_contact_heading = -0.0;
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
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.complex.height = -0.;
        u.complex.initial_contact_heading = 3.;
        u.physical_model.location.m[0][3] = 4.;
        let (id, handle) = w.units_mut().insert(u, true);
        let mut expected = crate::units::notes::Notes::default();
        expected.action_begin(10);
        w.unit_notes().action_begin(10);
        assert_eq!(UnitStep::new(&mut w, handle, true).height_point(Height::NextWaypoint), None);
        let mode = Height::HereAndClearHeading;
        assert_eq!(UnitStep::new(&mut w, handle, true).height_point(mode).unwrap()[0], 4.);
        UnitStep::new(&mut w, handle, true).finish_height(mode, 0.);
        let u = w.units().get(id).unwrap();
        assert!(u.complex.height.is_sign_negative());
        assert_eq!(u.complex.initial_contact_heading, -10000.);
        for note in [ActionNote::HeightAtNextWaypoint, ActionNote::HeightHere, ActionNote::ClearHeading] {
            expected.action(note, 0, 0);
        }
        expected.action_end();
        w.unit_notes().action_end();
        assert_eq!(w.unit_notes().commit(8), expected.commit(8));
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
        world.units_mut().get_mut(head).unwrap().complex.next_part = Some(first);
        world.units_mut().get_mut(first).unwrap().complex.next_part = Some(next);
        world.units_mut().get_mut(replacement).unwrap().complex.next_part = Some(last);
        let select = |second, w: &crate::World| door(w, w.units().get(head), second);
        let mut started = vec![];
        start_doors(&mut world, select, |id, sim_world| {
            started.push(id);
            sim_world.units_mut().get_mut(head).unwrap().complex.next_part = Some(replacement);
        });
        assert_eq!(started, [a, c]);
        started.clear();
        start_doors(&mut world, select, |id, sim_world| {
            started.push(id);
            sim_world.units_mut().get_mut(head).unwrap().complex.next_part = None;
        });
        assert_eq!(started, [b]);
        start_doors(&mut world, select, |_, _sim_world| panic!("missing gate door"));
    }

    #[test]
    fn kill_chain_queues_each_link_once_with_the_original_player() {
        use crate::units::step::UnitStep;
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
        u.rts.player = Some(player);
        u.complex.next_part = Some(part);
        world.units_mut().get_mut(part).unwrap().complex.next_part = Some(tail);
        kill_chain(&mut UnitStep::for_tick(&mut world, a));
        kill_chain(&mut UnitStep::for_tick(&mut world, a));
        assert_eq!(world.player(player).unwrap().lists.as_deref().unwrap().killed, [a, b, c]);
        assert!([root, part, tail].iter().all(|&id| world.units().get(id).unwrap().rts.is_queued_for_delete));
    }

    #[test]
    fn takeoff_resolves_a_high_saved_id_to_its_owners_control() {
        let mut world = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let control = world.atcs_mut().insert(Default::default());
        let mut p = Box::new(crate::world::Player::new());
        p.objects.air_traffic[0] = Some(control);
        world.set_player(player, p);
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.player = Some(player);
        u.rts.unit_id = 0xffff_1234;
        let (id, _) = world.units_mut().insert(u, true);
        let mut carrier = crate::world::Unit::new(true);
        carrier.complex.exiting_unit_id = 0xffff_1234u32 as _;
        carrier.complex.cargo.push(Some(id));
        assert_eq!(takeoff(&world, &carrier), Some((control, id)));
        let slot = crate::ids::ClassId::new(11);
        world.unit_classes_mut().insert(slot, crate::world::UnitClass::new());
        world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(slot);
        for invalid in [0, -1, 5, i32::MIN, i32::MAX] {
            world.class_mut(slot).unwrap().fields.air_traffic_type = invalid;
            assert!(takeoff(&world, &carrier).is_none());
        }
        world.class_mut(slot).unwrap().fields.air_traffic_type = 1;
        assert_eq!(takeoff(&world, &carrier), Some((control, id)));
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
