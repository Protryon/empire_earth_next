//! The load orders (RUST_PLAN R5b.4, the game messages lane, round 2): `EEMLoadGarrison::Execute` and
//! `EEMLoadTransport::Execute` over the store and host calls (`src/Empire Earth/Units/EEUnitHost.cpp`). The C++
//! `Execute` hands the sender, its selection and the message's ids; the bodies read the units' plain state from the
//! store (a selected unit already out of its list on the object), pick the units that board, join the carrier's load
//! goal or start one (the load goals are Rust since the core lane's round 18: `load`), give each boarding unit a
//! clone and send the others, by formation slot, to the carrier's tile (the transport's: the pickup tile).
//!
//! Determinism: the goals are created and cloned in the original's order (each `Clone` makes a goal id); a new load
//! goal takes its units sorted by id with no id twice, and the boarding units take their clones in that order
//! (`EEUGRust::NewLoad` sorted the caller's vector in place).

use crate::ids::{PlayerHandle, SavedUnitId};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::group::{in_formation_slot, world_unit};
use crate::units::host::{
    EeGoalSpec, GroupGoal, GroupRef, GroupStart, Host, LoadCarrier, LoadGoalRef, EE_UNIT_ID_NONE,
};
use crate::units::rally::selected;

/// The sender's selection as ids; None when there is none or its first unit is none (`GetFirstUnit() == NULL`).
fn selection_ids(host: &mut impl Host, selection: GroupRef, sim_world: &mut crate::World) -> Option<Vec<u32>> {
    if selection.is_missing() {
        return None;
    }
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    match ids.first() {
        Some(&first) if first != EE_UNIT_ID_NONE => Some(ids),
        _ => None,
    }
}

fn alive(host: &mut impl Host, unit: u32, sim_world: &crate::World) -> bool {
    selected(host, unit, sim_world).is_some_and(|u| u.hit_points > 0)
}

/// `EEUGRust::NewLoad`'s order of the units: sorted by id, no id twice
fn sorted(units: &mut Vec<u32>) {
    units.sort_unstable();
    units.dedup();
}

/// Each boarding unit takes a clone of the load goal and prepares to move (`SetGoal(goal->Clone(), 0, 0)`,
/// `StartAction(kActionPrepareToMove)`, `ActionChanged`).
fn board(host: &mut impl Host, goal: LoadGoalRef, units: &[u32], sim_world: &mut crate::World) {
    for &unit in units {
        if let Some(clone) = host.load_goal_clone(goal, sim_world) {
            host.unit_set_goal(unit, clone, sim_world);
        }
        host.unit_start_action(unit, EEUnitActionID::kActionPrepareToMove, sim_world);
    }
}

/// The units that do not board: for each formation slot 1..5 a new active group of those in the slot keeps its
/// mobile units and, when any is left, moves to the tile (`new EEUGLocation(GE2DPoint(x, y), true, true, false, 0,
/// false, 0)`, unqueued), prepares to move, goes to the player's pending groups and plans; else it is released.
fn send_rejected(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    rejected: &[u32],
    x: f32,
    y: f32,
    sim_world: &mut crate::World,
) {
    if rejected.is_empty() {
        return;
    }
    let mut ids = Vec::new();
    for slot in 1..6 {
        let group = host.active_group_new(player, sim_world);
        for &unit in rejected {
            if selected(host, unit, sim_world).is_some_and(|u| in_formation_slot(&u, slot)) {
                host.group_add_unit(group, unit, sim_world);
            }
        }
        host.group_keep_mobile(group, sim_world);
        host.group_ids(group, &mut ids, sim_world);
        if ids.is_empty() {
            host.group_release(group, sim_world);
            continue;
        }
        let spec = EeGoalSpec::Move { point: [x, y], b1c: true };
        host.group_order(
            group,
            GroupGoal::Create(spec),
            false,
            EEUnitActionID::kActionPrepareToMove,
            GroupStart::Publish(player),
            sim_world,
        );
    }
}

/// `EEMLoadGarrison::Execute`: the garrison (a unit on the map with hit points, whose complex unit's class can hold
/// units) takes the sender's living selected units other than itself that can garrison: they join its load goal
/// when it has one, else it starts one (and, when it is valid, takes it: it prepares to move or, when it cannot
/// move, has picked up its units). When the goal is valid each takes its clone and prepares to move; else the
/// sender hears "cannot garrison there" at the garrison's tile. The units that cannot garrison move to its tile.
pub fn load_garrison(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    garrison: SavedUnitId,
    sim_world: &mut crate::World,
) {
    let Some(target) = world_unit(host, garrison, sim_world) else { return };
    if !host.unit_has_tile_node(target.id, sim_world) || target.hit_points <= 0 {
        return;
    }
    let Some(LoadCarrier { id: garrison, goal: old, .. }) =
        host.load_carrier(target.id, EEUnitGoalKind::kGoalLoadGarrison, sim_world)
    else {
        return;
    };
    let Some(ids) = selection_ids(host, selection, sim_world) else { return };
    if host.unit_garrison_capacity(garrison, sim_world) <= 0 {
        return;
    }
    let (mut units, mut rejected) = (Vec::new(), Vec::new());
    for &unit in &ids {
        if unit == garrison || unit == EE_UNIT_ID_NONE || !alive(host, unit, sim_world) {
            continue;
        }
        if host.unit_load_traits(unit, sim_world).can_garrison {
            units.push(unit);
        } else {
            rejected.push(unit);
        }
    }
    if !units.is_empty() {
        let goal = if !old.is_missing() {
            host.load_goal_add_units(old, &units, sim_world);
            old
        } else {
            sorted(&mut units);
            let goal = host.load_goal_new(EEUnitGoalKind::kGoalLoadGarrison, garrison, &units, false, sim_world);
            if host.load_goal_fields(goal, sim_world).0 {
                host.unit_take_load_goal(garrison, goal, sim_world);
                let moves = host.unit_load_traits(garrison, sim_world).moves;
                host.unit_start_action(
                    garrison,
                    if moves {
                        EEUnitActionID::kActionPrepareToMove
                    } else {
                        EEUnitActionID::kActionPickedUpLoadableUnits
                    },
                    sim_world,
                );
            }
            goal
        };
        if host.load_goal_fields(goal, sim_world).0 {
            board(host, goal, &units, sim_world);
        } else {
            host.order_warning(
                player,
                [target.tile_x, target.tile_y],
                crate::units::host::OrderWarning::Garrison,
                sim_world,
            );
        }
    }
    if !rejected.is_empty() {
        let (x, y) = selected(host, garrison, sim_world).map_or((0, 0), |g| (g.tile_x, g.tile_y));
        send_rejected(host, player, &rejected, x as f32, y as f32, sim_world);
    }
}

/// `EEMLoadTransport::Execute`: the transport (a unit on the map with hit points whose complex unit is a transport)
/// takes the sender's living selected units other than itself (or, with a passenger named, that living
/// unit's complex unit) that it can carry (`FilterLoadable`): they join its load goal when it has one, else it starts
/// one, takes it and prepares to move (or picks up its units when it cannot move); each takes the goal's clone and
/// prepares to move. The others move to the goal's pickup tile (none boarding: the transport's tile); the sender
/// hears the transport's acknowledgement.
pub fn load_transport(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    transport: SavedUnitId,
    passenger: Option<SavedUnitId>,
    sim_world: &mut crate::World,
) {
    let Some(target) = world_unit(host, transport, sim_world) else { return };
    if !host.unit_has_tile_node(target.id, sim_world) || target.hit_points <= 0 {
        return;
    }
    let Some(LoadCarrier { id: transport, goal: old, traits }) =
        host.load_carrier(target.id, EEUnitGoalKind::kGoalLoadTransport, sim_world)
    else {
        return;
    };
    let Some(ids) = selection_ids(host, selection, sim_world) else { return };
    if !traits.transport {
        return;
    }
    let mut units = Vec::new();
    if let Some(passenger) = passenger {
        // the passenger may be gone by the time the order runs
        if let Some(passenger) = world_unit(host, passenger, sim_world) {
            let unit = host.unit_complex_id(passenger.id, sim_world);
            if unit != EE_UNIT_ID_NONE && alive(host, unit, sim_world) {
                units.push(unit);
            }
        }
    } else {
        for &unit in &ids {
            if unit != transport && unit != EE_UNIT_ID_NONE && alive(host, unit, sim_world) {
                units.push(unit);
            }
        }
    }
    let mut rejected = Vec::new();
    host.transport_filter(transport, &mut units, &mut rejected, sim_world);
    let (x, y) = if !units.is_empty() {
        let goal = if !old.is_missing() {
            host.load_goal_add_units(old, &units, sim_world);
            old
        } else {
            sorted(&mut units);
            let goal = host.load_goal_new(EEUnitGoalKind::kGoalLoadTransport, transport, &units, true, sim_world);
            host.unit_take_load_goal(transport, goal, sim_world);
            let moves = host.unit_load_traits(transport, sim_world).moves;
            host.unit_start_action(
                transport,
                if moves { EEUnitActionID::kActionPrepareToMove } else { EEUnitActionID::kActionPickedUpLoadableUnits },
                sim_world,
            );
            goal
        };
        let (_, x, y) = host.load_goal_fields(goal, sim_world);
        board(host, goal, &units, sim_world);
        (i64::from(x), i64::from(y))
    } else {
        selected(host, transport, sim_world).map_or((0, 0), |t| (t.tile_x, t.tile_y))
    };
    send_rejected(host, player, &rejected, x as f32, y as f32, sim_world);
    host.acknowledge_unit(player, transport, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_ids::Domains;
    use crate::units::host::tests::{Call, MockHost};
    use crate::units::host::LoadTraits;
    use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    use crate::units::store::EeUnitRecord;

    const P: usize = 0x500;
    const S: usize = 0x10;
    const CARRIER: u32 = 0x0100_0001;
    const A: u32 = 0x0100_0005;
    const B: u32 = 0x0100_0003;
    const C: u32 = 0x0100_0004;

    fn r<T: crate::units::host::Numbered>(tag: usize) -> T {
        T::numbered(tag)
    }

    fn unit(id: u32, domains: Domains) -> EeUnitRecord {
        EeUnitRecord {
            id,
            owner: id >> 24,
            player: Some(PlayerHandle::fixture(P)),
            object_kind: EE_OBJECT_COMPLEX_UNIT,
            hit_points: 100,
            tile_x: 10,
            tile_y: 20,
            domains,
            goal_kind: None,
            ..Default::default()
        }
    }

    /// a carrier, two land units (A, B) and an air unit (C), all selected after the carrier
    fn host(carrier_traits: LoadTraits) -> MockHost {
        let mut h = MockHost::default();
        h.units.insert(CARRIER, unit(CARRIER, Domains::LAND));
        for (id, d) in [(A, Domains::LAND), (B, Domains::LAND), (C, Domains::AIR)] {
            h.units.insert(id, unit(id, d));
        }
        h.groups.insert(S, vec![CARRIER, A, B, C]);
        h.load_traits.insert(CARRIER, carrier_traits);
        h.garrison_capacity.insert(CARRIER, 10);
        h.new_load = (true, 3, 4);
        h
    }

    fn started(h: &MockHost) -> Vec<(u32, EEUnitActionID)> {
        h.calls
            .iter()
            .filter_map(|c| match c {
                Call::StartAction(u, a) => Some((*u, *a)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn garrison_starts_a_sorted_load_and_sends_the_others_by_slot() {
        let sim_world = &mut crate::World::new();
        let mut h = host(LoadTraits { moves: true, ..Default::default() });
        h.load_traits.insert(A, LoadTraits { can_garrison: true, ..Default::default() });
        h.load_traits.insert(B, LoadTraits { can_garrison: true, ..Default::default() });
        h.mobile = vec![C];
        load_garrison(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), sim_world);
        assert!(h.calls.contains(&Call::NewLoad(EEUnitGoalKind::kGoalLoadGarrison, CARRIER, vec![B, A], false)));
        assert!(h.calls.contains(&Call::TakeLoadGoal(CARRIER, 0x9001)));
        assert_eq!(
            started(&h),
            vec![
                (CARRIER, EEUnitActionID::kActionPrepareToMove),
                (B, EEUnitActionID::kActionPrepareToMove),
                (A, EEUnitActionID::kActionPrepareToMove)
            ]
        );
        // C (air) goes in slot 1's group, which moves; slots 2-5 have none and are released
        assert!(h.calls.contains(&Call::AddUnit(r(0x1001), C)));
        assert!(h.calls.contains(&Call::Plan(r(0x1001))));
        assert_eq!(h.calls.iter().filter(|c| matches!(c, Call::Release(_))).count(), 4);
        assert_eq!(h.live, 0);
    }

    #[test]
    fn garrison_joins_its_goal_or_reports_an_invalid_one() {
        let sim_world = &mut crate::World::new();
        let mut h = host(LoadTraits::default());
        h.load_traits.insert(A, LoadTraits { can_garrison: true, ..Default::default() });
        h.load_traits.insert(C, LoadTraits { can_garrison: true, ..Default::default() });
        h.load_goals.insert(CARRIER, 0x7000);
        h.load_fields.insert(0x7000, (true, 0, 0));
        load_garrison(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), sim_world);
        assert!(h.calls.contains(&Call::AddLoadUnits(0x7000, vec![A, C])));
        assert_eq!(
            started(&h),
            vec![(A, EEUnitActionID::kActionPrepareToMove), (C, EEUnitActionID::kActionPrepareToMove)]
        );
        // a new invalid goal: not taken, the event at the garrison unit's tile, the units do not board
        let mut h = host(LoadTraits::default());
        h.load_traits.insert(A, LoadTraits { can_garrison: true, ..Default::default() });
        h.new_load = (false, 0, 0);
        load_garrison(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), sim_world);
        assert!(!h.calls.iter().any(|c| matches!(c, Call::TakeLoadGoal(..))));
        assert!(h.calls.contains(&Call::Event(r(P), 10, 20, 0x7c3a)));
        assert!(started(&h).is_empty());
        // a stationary garrison has picked up its units
        let mut h = host(LoadTraits::default());
        h.load_traits.insert(A, LoadTraits { can_garrison: true, ..Default::default() });
        load_garrison(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), sim_world);
        assert_eq!(started(&h)[0], (CARRIER, EEUnitActionID::kActionPickedUpLoadableUnits));
    }

    #[test]
    fn garrison_needs_a_capacity_a_tile_and_a_selection() {
        let sim_world = &mut crate::World::new();
        let mut h = host(LoadTraits::default());
        h.garrison_capacity.insert(CARRIER, 0);
        load_garrison(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), sim_world);
        assert_eq!(
            h.calls,
            vec![
                Call::TileNode(CARRIER),
                Call::ComplexOf(CARRIER),
                Call::LoadGoal(CARRIER, EEUnitGoalKind::kGoalLoadGarrison),
                Call::GarrisonCapacity(CARRIER)
            ]
        );
        let mut h = host(LoadTraits::default());
        h.off_tiles.push(CARRIER);
        load_garrison(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), sim_world);
        assert_eq!(h.calls, vec![Call::TileNode(CARRIER)]);
        let mut h = host(LoadTraits::default());
        load_garrison(&mut h, r(P), r(0), SavedUnitId::new(CARRIER), sim_world);
        load_garrison(&mut h, r(P), r(S), SavedUnitId::new(0x0300_0001), sim_world);
        assert!(!h.calls.iter().any(|c| matches!(c, Call::GarrisonCapacity(_))));
    }

    #[test]
    fn transport_boards_what_it_can_carry_and_sends_the_rest_to_the_pickup_tile() {
        let sim_world = &mut crate::World::new();
        let mut h = host(LoadTraits { transport: true, moves: true, ..Default::default() });
        h.unloadable = vec![C];
        h.mobile = vec![C];
        load_transport(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), None, sim_world);
        assert!(h.calls.contains(&Call::Filter(CARRIER, vec![A, B, C])));
        assert!(h.calls.contains(&Call::NewLoad(EEUnitGoalKind::kGoalLoadTransport, CARRIER, vec![B, A], true)));
        assert_eq!(
            started(&h),
            vec![
                (CARRIER, EEUnitActionID::kActionPrepareToMove),
                (B, EEUnitActionID::kActionPrepareToMove),
                (A, EEUnitActionID::kActionPrepareToMove)
            ]
        );
        // the move goes to the pickup tile (3, 4)
        h.specs = true;
        h.calls.clear();
        load_transport(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), None, sim_world);
        let bits = [3.0f32.to_bits(), 4.0f32.to_bits(), 0];
        assert!(h.calls.contains(&Call::Spec(11, EE_UNIT_ID_NONE, EE_UNIT_ID_NONE, bits, 0, 0)));
        assert_eq!(h.calls.last(), Some(&Call::AcknowledgeUnit(r(P), CARRIER)));
        assert_eq!(h.live, 0);
    }

    #[test]
    fn transport_with_a_passenger_or_nothing_to_board() {
        let sim_world = &mut crate::World::new();
        let mut h = host(LoadTraits { transport: true, ..Default::default() });
        h.load_goals.insert(CARRIER, 0x7000);
        h.load_fields.insert(0x7000, (false, 5, 6));
        load_transport(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), Some(SavedUnitId::new(B)), sim_world);
        assert!(h.calls.contains(&Call::Filter(CARRIER, vec![B])));
        assert!(h.calls.contains(&Call::AddLoadUnits(0x7000, vec![B])));
        assert_eq!(started(&h), vec![(B, EEUnitActionID::kActionPrepareToMove)]);
        // a passenger no unit is: nothing boards, the acknowledgement still comes
        h.calls.clear();
        load_transport(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), Some(SavedUnitId::new(0x0100_0077)), sim_world);
        assert!(h.calls.contains(&Call::Filter(CARRIER, vec![])));
        assert!(started(&h).is_empty());
        assert_eq!(h.calls.last(), Some(&Call::AcknowledgeUnit(r(P), CARRIER)));
        // not a transport
        let mut h = host(LoadTraits::default());
        load_transport(&mut h, r(P), r(S), SavedUnitId::new(CARRIER), None, sim_world);
        assert!(!h.calls.iter().any(|c| matches!(c, Call::Filter(..) | Call::AcknowledgeUnit(..))));
    }
}
