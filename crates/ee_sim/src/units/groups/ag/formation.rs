//! The places of a formation, and who takes which.

use super::*;

/// `LayOutFormation`: arranges the formation on the goal, gives every unit a move or unload goal at its slot and
/// requests the paths.
pub(super) fn lay_out_formation<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    gs: EeUnitsAgGroup,
    location: [f32; 3],
    sim_world: &mut crate::World,
) {
    let queued = gs.queued != 0;
    let goal = gs.goal;
    let kind = gs.goal_kind;
    let facing = match kind {
        Some(EEUnitGoalKind::kGoalLocation) => FormationFacing::Location(goal),
        Some(EEUnitGoalKind::kGoalUnloadTransport) => FormationFacing::Unload(goal),
        _ => FormationFacing::Current,
    };
    let mut scan = FormationScan::default();
    let Arrangement { mut slots, members, speed, moves_together } = loop {
        let Some(step) = h.arrange(g, location, facing, &mut scan, sim_world) else { return };
        let (u, has_goal) = match step {
            FormationStep::Ready(formation) => break formation,
            FormationStep::Held { unit, has_goal } => (unit, has_goal),
        };
        let held = scan.held.expect("only move and unload goals scan aircraft");
        if !(queued && has_goal) {
            h.clear_goal_queue(u, 0, sim_world);
            h.clear_goal_queue(u, 1, sim_world);
        }
        for q in 0..2 {
            let l = h.new_location(held, sim_world);
            if kind == Some(EEUnitGoalKind::kGoalLocation) {
                h.queue_add(u, QueueEntry { goal: Some(l), index: q }, sim_world);
            } else {
                h.queue_goal(u, QueueEntry { goal: Some(l), index: q }, sim_world);
            }
        }
        h.add_time(u, sim_world);
        h.remove(g, u, sim_world);
    };
    let num_slots = slots.len();
    let (mut slot_x, mut slot_y) = (0.0f32, 0.0f32);
    for s in &slots {
        slot_x += s.position[0];
        slot_y += s.position[1];
    }
    let slot_count = num_slots as f32;
    slot_x /= slot_count;
    slot_y /= slot_count;
    let num_units = members.len();
    let mut bounds = Rect::default();
    let mut size = 0.0f32;
    let (mut center_x, mut center_y) = (0.0f32, 0.0f32);
    for (i, s) in members.iter().enumerate() {
        let l = s.location;
        if i != 0 {
            bounds.extend(l[0], l[1]);
        } else {
            bounds = Rect { top: l[1], left: l[0], bottom: l[1], right: l[0] };
        }
        if s.inner_sphere >= size {
            size = s.inner_sphere;
        }
        center_x += l[0];
        center_y += l[1];
    }
    center_x /= num_units as f32;
    center_y /= num_units as f32;
    if !moves_together || size >= FULL_SLOT_SIZE || speed <= SLOW_SPEED {
        let target = [location[0], location[1]];
        let closest = h.rect_closest(bounds, target);
        let distance =
            (closest[0] - target[0]) * (closest[0] - target[0]) + (closest[1] - target[1]) * (closest[1] - target[1]);
        let w = bounds.bottom - bounds.top;
        let hgt = bounds.right - bounds.left;
        let size = if w > hgt { w } else { hgt };
        let far = !bounds.contains(target[0], target[1]) && distance > size * size;
        // The formation puts the shorter ranges in front. Shorten the walks
        // only between places of one range, or archers trade places with the
        // melee units that should shield them.
        by_range(&members, &mut slots, |members, slots| {
            if far {
                assign_across(members, slots, [slot_x, slot_y], [center_x, center_y]);
            } else {
                assign_nearest(sim_world, members, slots, location);
            }
        });
    }
    if kind == Some(EEUnitGoalKind::kGoalLocation) {
        if !queued {
            super::super::ag_destinations::fit_fleet(sim_world, &mut slots, location);
        }
        super::super::ag_destinations::adjust_group(sim_world, g, &mut slots);
        if !queued {
            super::super::ag_destinations::keep_berths(sim_world, &mut slots);
        }
    }
    give_slot_goals(h, g, &gs, &slots, scan.tile, sim_world);
}

/// Runs `assign` on the members of each attack range and the slots that the
/// formation gave them, front ranges first. One range takes the whole group.
fn by_range(members: &[FormationMember], slots: &mut [Slot], mut assign: impl FnMut(&[FormationMember], &mut [Slot])) {
    let range_of = |slot: &Slot| members.iter().find(|m| Some(m.unit) == slot.unit).map(|m| m.range);
    let ranges = slots.iter().map(range_of).collect::<Vec<_>>();
    let mut distinct = Vec::new();
    for range in &ranges {
        if !distinct.contains(range) {
            distinct.push(*range);
        }
    }
    if distinct.len() < 2 || distinct.contains(&None) {
        return assign(members, slots);
    }
    for range in distinct {
        let places = (0..slots.len()).filter(|&i| ranges[i] == range).collect::<Vec<_>>();
        let peers = members.iter().filter(|m| Some(m.range) == range).copied().collect::<Vec<_>>();
        let mut own = places.iter().map(|&i| slots[i]).collect::<Vec<_>>();
        assign(&peers, &mut own);
        for (i, slot) in places.into_iter().zip(own) {
            slots[i] = slot;
        }
    }
}

/// The weight of a point across the move direction (`|x dy + y dx| + |x ax + y ay|`).
fn weight(p: [f32; 3], dx: f32, dy: f32, ax: f32, ay: f32) -> f32 {
    let along = (p[0] * dy + p[1] * dx).abs();
    let across = (p[0] * ax + p[1] * ay).abs();
    across + along
}

/// Far from the units: slots and units both in their order across the move direction.
fn assign_across(members: &[FormationMember], slots: &mut [Slot], slot_mean: [f32; 2], center: [f32; 2]) {
    let mut dx = slot_mean[0] - center[0];
    let mut dy = center[1] - slot_mean[1];
    let sum = dx.abs() + dy.abs();
    dx /= sum;
    dy /= sum;
    let ay = dy / 10.0;
    let ax = dx / -10.0;
    let mut slot_order: Vec<(i32, f32)> =
        slots.iter().enumerate().map(|(i, s)| (i as i32, weight(s.position, dx, dy, ax, ay))).collect();
    crate::units::msvc_sort::sort_by(&mut slot_order, |a, b| a.1 < b.1);
    let mut unit_order = Vec::with_capacity(members.len());
    for (j, member) in members.iter().enumerate() {
        unit_order.push((j, weight(member.location, dx, dy, ax, ay)));
    }
    crate::units::msvc_sort::sort_by(&mut unit_order, |a, b| a.1 < b.1);
    for (k, &(slot, _)) in slot_order.iter().enumerate() {
        let Some(&(j, _)) = unit_order.get(k) else { break };
        slots[slot as usize].unit = Some(members[j].unit);
    }
}

/// Near the units: each unit (slower first, then larger, then by index, ascending when most units are ahead)
/// takes the nearest free slot.
fn assign_nearest(world: &crate::World, members: &[FormationMember], slots: &mut [Slot], location: [f32; 3]) {
    let n = members.len();
    // (index, unit, class max velocity, inner sphere)
    let mut order: Vec<(u32, UnitHandle, f32, f32)> =
        members.iter().enumerate().map(|(k, s)| (k as u32, s.unit, s.max_velocity, s.inner_sphere)).collect();
    let mut near = 0usize;
    for s in members.iter().rev() {
        let p = s.position;
        if super::super::uu_note::angle_from_north(world, p, location) <= QUARTER_TURN {
            near += 1;
        }
    }
    let ascending = near >= n / 2;
    crate::units::msvc_sort::sort_by(&mut order, |a, b| {
        if a.2 < b.2 {
            true
        } else if a.2 != b.2 {
            false
        } else if a.3 == b.3 {
            if ascending {
                a.0 < b.0
            } else {
                a.0 > b.0
            }
        } else {
            a.3 > b.3
        }
    });
    let mut free: Vec<usize> = (0..slots.len()).collect();
    for &(i, u, _, _) in &order {
        let p = members[i as usize].position;
        let point = Ge3DPoint { x: p[0], y: p[1], z: p[2] };
        let mut best: Option<usize> = None;
        let mut best_distance = FLT_MAX;
        for f in (0..free.len()).rev() {
            let s = slots[free[f]].position;
            let squared = point.distance_to_squared(Ge3DPoint { x: s[0], y: s[1], z: s[2] });
            if squared < best_distance || best.is_none() {
                best_distance = squared;
                best = Some(f);
            }
        }
        let Some(best) = best else { break };
        slots[free[best]].unit = Some(u);
        free.remove(best);
    }
}

/// LayOutFormation's last part: every slot's unit gets its goal by its kind (a carrier's queues by the goal's
/// tile, an airport's squadron, a navy yard's two queues, the others' first queue), then the paths.
fn give_slot_goals<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    gs: &EeUnitsAgGroup,
    slots: &[Slot],
    tile: Option<(f32, TerrainType)>,
    sim_world: &mut crate::World,
) {
    let queued = gs.queued != 0;
    let kind = gs.goal_kind;
    let slot_count = slots.len() as f32;
    let on_water = match tile {
        None => true,
        Some((height, terrain)) => height < 0.0 || terrain == TerrainType::SPACE,
    };
    let mut queued_units = Vec::new();
    let mut replaced = Vec::new();
    let mut free = 0;
    let mut unloads = false;
    for (i, slot) in slots.iter().enumerate() {
        let Some(u) = slot.unit else { continue };
        let index = i as u32;
        let rank = (index as f32 / slot_count * 4.0) as i32;
        let (FormationPlace { member: s, unload, .. }, location) =
            h.place_member(u, *slot, gs, (index, rank), sim_world);
        if !s.has_work() {
            free += 1;
        }
        let at_slot = NewLocation::plain(slot.position, false);
        let goal = match kind {
            Some(EEUnitGoalKind::kGoalLocation) => location.expect("location goal"),
            Some(EEUnitGoalKind::kGoalUnloadTransport) => {
                if unload {
                    let goal = h.new_unload(u, [um::floor(slot.position[0]), um::floor(slot.position[1])], sim_world);
                    if h.can_unload_at_destination(goal, sim_world) {
                        unloads = true;
                        goal
                    } else {
                        h.delete_goal(goal, sim_world);
                        h.new_location(at_slot, sim_world)
                    }
                } else {
                    h.new_location(at_slot, sim_world)
                }
            }
            _ => continue,
        };
        let behind = queued && s.has_work();
        let carrier_queue = if on_water { 0 } else { 1 };
        let carrier = (queued && s.carrier()).then_some((u, carrier_queue));
        let start_carrier = h.prepare_formation_goal(goal, behind, carrier, sim_world);
        if queued && !behind {
            queued_units.push(u);
        }
        if s.carrier() {
            if queued {
                h.queue_goal(u, QueueEntry { goal: Some(goal), index: carrier_queue as usize }, sim_world);
                if start_carrier {
                    h.act(
                        u,
                        if on_water {
                            EEUnitActionID::kActionPrepareToMove
                        } else {
                            EEUnitActionID::kActionAirportOpen
                        },
                        sim_world,
                    );
                }
            } else if on_water {
                h.clear_goals(u, 0, sim_world);
                h.clear_goal_queue(u, 0, sim_world);
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
            } else {
                h.clear_goal_queue(u, 1, sim_world);
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 1 }, sim_world);
                h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
            }
        } else if s.unit_type == known::unit::B_AIRPORT {
            h.squadron(u, Some(goal), false, queued, sim_world);
            if !queued {
                h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
            }
            replaced.push(u);
        } else if s.unit_type == known::unit::B_NAVY_YARD {
            if queued {
                if s.goal_state.is_some() {
                    h.queue_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                } else {
                    h.clear_goals(u, 0, sim_world);
                    h.clear_goal_queue(u, 0, sim_world);
                    h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                }
                let (c, has_second) = h.clone_for_yard(u, goal, sim_world);
                if has_second {
                    h.queue_goal(u, QueueEntry { goal: c, index: 2 }, sim_world);
                } else {
                    h.set_goal(u, QueueEntry { goal: c, index: 2 }, sim_world);
                }
            } else {
                h.clear_goals(u, 0, sim_world);
                h.clear_goal_queue(u, 0, sim_world);
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                h.clear_goals(u, 2, sim_world);
                h.clear_goal_queue(u, 2, sim_world);
                let c = h.clone_goal(Some(goal), sim_world);
                h.set_goal(u, QueueEntry { goal: c, index: 2 }, sim_world);
                h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
            }
            replaced.push(u);
        } else if behind {
            h.queue_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
        } else {
            h.clear_goals(u, 0, sim_world);
            h.clear_goal_queue(u, 0, sim_world);
            let takeoff = if s.flies() {
                h.set_flight_goal(u, goal, sim_world) == EEUnitActionID::kActionIdle
            } else {
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                false
            };
            h.act(
                u,
                if takeoff { EEUnitActionID::kActionTakeoff } else { EEUnitActionID::kActionPrepareToMove },
                sim_world,
            );
        }
    }
    for u in replaced {
        h.remove(g, u, sim_world);
    }
    if kind == Some(EEUnitGoalKind::kGoalUnloadTransport) {
        h.send_command(g, if unloads { PlannerMarker::Unload } else { PlannerMarker::Move(None) }, sim_world);
    }
    if queued && free == 0 {
        return;
    }
    if !queued {
        h.request_all_paths(g, sim_world);
    } else if !queued_units.is_empty() {
        h.request_paths(g, &queued_units, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_trade_places_only_with_units_of_their_range() {
        let unit = UnitHandle::fixture;
        // The archers (3, 4) stand nearer to the front places than the melee units.
        let member = |id, x: f32, range| FormationMember {
            unit: unit(id),
            location: [x, 0., 0.],
            position: [x, 0., 0.],
            max_velocity: 1.,
            inner_sphere: 0.3,
            range,
        };
        let members = [member(1, 9., 0.), member(2, 8., 0.), member(3, 1., 6.), member(4, 0., 6.)];
        let slot = |id, x: f32, y: f32| Slot { position: [x, y, 0.], unit: Some(unit(id)), heading: 0. };
        // front row first, as the sorted group fills the formation
        let start = [slot(1, 0., 10.), slot(2, 9., 10.), slot(3, 9., 8.), slot(4, 0., 8.)];
        let reverse = |members: &[FormationMember], slots: &mut [Slot]| {
            let order = members.iter().rev().map(|m| Some(m.unit)).collect::<Vec<_>>();
            for (slot, unit) in slots.iter_mut().zip(order) {
                slot.unit = unit;
            }
        };
        let units = |slots: &[Slot]| slots.iter().map(|s| s.unit.unwrap()).collect::<Vec<_>>();
        let mut slots = start;
        by_range(&members, &mut slots, reverse);
        assert_eq!(units(&slots), [2, 1, 4, 3].map(unit));
        // One range takes the whole group, as before.
        let same = members.map(|m| FormationMember { range: 0., ..m });
        let mut slots = start;
        by_range(&same, &mut slots, reverse);
        assert_eq!(units(&slots), [4, 3, 2, 1].map(unit));
    }
}
