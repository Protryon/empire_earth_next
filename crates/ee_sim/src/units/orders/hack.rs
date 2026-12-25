//! The cheat's new unit (RUST_PLAN R5b.4, the game messages lane, round 2): `EEMHackANewUnit::Execute`'s decision
//! over host reads and calls (`src/Empire Earth/Units/EEUnitHost.cpp`): which class (the sender's cheat class when
//! the message names none), which player (the world's for ambient and resource classes), and for a land building
//! whether its four corners are on the map. The creations (the unit at the ground point facing pi, its reload and
//! power; the building at its corner, built; the creation sounds) are host calls.

use crate::ids::{ClassId, PlayerHandle, PlayerId};
use crate::unit_ids::EEUnitCategory;
use crate::units::host::ConstructionHost;

/// Resolve the requested class, its actual owner and any valid footprint
/// together. Creation and completion may reenter, so return only values.
#[derive(Clone, Copy, Debug)]
pub struct Request {
    /// None: the class that the sender set for the cheat.
    pub unit_type: Option<ClassId>,
    pub center: [f32; 2],
    /// None: the message names no player that there is.
    pub player: Option<PlayerId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Unit(PlayerId),
    Building(PlayerId, [i64; 2]),
}

impl Request {
    pub(super) fn placement(
        self,
        category: EEUnitCategory,
        building: bool,
        origin: impl FnOnce(PlayerId) -> Option<[i64; 2]>,
    ) -> Option<Placement> {
        let player = if matches!(category, EEUnitCategory::kUnitCategoryAmbient | EEUnitCategory::kUnitCategoryResource)
        {
            PlayerId::GAIA
        } else {
            self.player?
        };
        if building {
            origin(player).map(|tile| Placement::Building(player, tile))
        } else {
            Some(Placement::Unit(player))
        }
    }
}

#[cfg(not(test))]
impl super::player::PlayerQuery for Request {
    type Output = (Option<ClassId>, Option<Placement>);
    fn read(self, world: &crate::World, sender: Option<PlayerHandle>) -> Self::Output {
        let unit_type = self
            .unit_type
            .or_else(|| crate::world::PlayerView::from_world_handle(world, sender)?.player().fields.hack_unit_class);
        let Some((id, class)) = unit_type.and_then(|id| Some((id, world.unit_classes().at(id.index())?))) else {
            return (unit_type, None);
        };
        let player = self.player.filter(|&player| world.player(player).is_some());
        let placement = Request { player, ..self }.placement(
            class.fields.category,
            class.fields.is_land_building_class,
            |player| {
                super::host_fwd::placement_upgrade(world, player, super::host_fwd::Placement::Origin(id, self.center))
                    .origin
            },
        );
        (unit_type, placement)
    }
}

/// Validate every occupied corner against the same map, in engine order.
/// The class scale is truncated before division, including for odd sizes.
pub(super) fn building_origin(
    [x, y]: [f32; 2],
    scale: f32,
    mut has_tile: impl FnMut(i64, i64) -> bool,
) -> Option<[i64; 2]> {
    let half = (scale as i64 / 2) as f32;
    let (right, top) = (x + half, y + half);
    let (left, bottom) = (x - half, y - half);
    for (cx, cy) in [(right, top), (left, top), (right, bottom), (left, bottom)] {
        if !has_tile(cx as i64, cy as i64) {
            return None;
        }
    }
    Some([left as i64, bottom as i64])
}

/// `EEMHackANewUnit::Execute`: the class (`unit_type`, or the sender's cheat class for none; out of the table or
/// without a class: nothing) makes a unit for the player (`player`; Gaia for an ambient or resource class) at
/// the tile point (x, y): a land building with its footprint (the player's scale of the class over two, a whole
/// number) on the map at its lower left corner, any other unit at the point's ground. Returns the class the message
/// keeps (the sender's cheat class when it named none).
pub fn hack_new_unit(
    host: &mut impl ConstructionHost,
    sender: Option<PlayerHandle>,
    unit_type: Option<ClassId>,
    x: f32,
    y: f32,
    player: Option<PlayerId>,
    sim_world: &mut crate::World,
) -> Option<ClassId> {
    let (unit_type, placement) = host.hack_placement(sender, Request { unit_type, center: [x, y], player }, sim_world);
    match unit_type.zip(placement) {
        Some((class, Placement::Unit(player))) => host.hack_create_unit(class, x, y, player, sim_world),
        Some((class, Placement::Building(player, tile))) => host.hack_create_building(class, tile, player, sim_world),
        None => {}
    }
    unit_type
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::host::tests::{Call, MockHost};

    const P: Option<PlayerHandle> = Some(PlayerHandle::fixture(0x500));

    fn class(row: u16) -> Option<ClassId> {
        Some(ClassId::new(row))
    }

    fn host() -> MockHost {
        let mut h = MockHost { class_count: 100, hack_class: class(6), scale: 3.0, map_size: 50, ..Default::default() };
        h.classes.insert(5, (EEUnitCategory::kUnitCategoryNaval, false));
        h.classes.insert(6, (EEUnitCategory::kUnitCategoryHelicopter, true));
        h.classes.insert(7, (EEUnitCategory::kUnitCategoryResource, false));
        h
    }

    #[test]
    fn a_unit_at_the_point_and_a_resource_for_the_world() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        assert_eq!(hack_new_unit(&mut h, P, class(5), 10.5, 11.5, PlayerId::new(2), sim_world), class(5));
        assert_eq!(h.calls, vec![Call::HackUnit(5, 10.5f32.to_bits(), 11.5f32.to_bits(), 2)]);
        h.calls.clear();
        hack_new_unit(&mut h, P, class(7), 1.0, 1.0, PlayerId::new(2), sim_world);
        assert_eq!(h.calls, vec![Call::HackUnit(7, 1.0f32.to_bits(), 1.0f32.to_bits(), 0)]);
        // out of the table, no class: nothing
        h.calls.clear();
        assert_eq!(hack_new_unit(&mut h, P, class(100), 1.0, 1.0, PlayerId::new(2), sim_world), class(100));
        assert_eq!(hack_new_unit(&mut h, P, class(8), 1.0, 1.0, PlayerId::new(2), sim_world), class(8));
        assert!(h.calls.is_empty());
        // no player: only a resource, which is the world's
        assert_eq!(hack_new_unit(&mut h, P, class(5), 1.0, 1.0, None, sim_world), class(5));
        assert!(h.calls.is_empty());
        hack_new_unit(&mut h, P, class(7), 1.0, 1.0, None, sim_world);
        assert_eq!(h.calls, vec![Call::HackUnit(7, 1.0f32.to_bits(), 1.0f32.to_bits(), 0)]);
    }

    #[test]
    fn a_building_from_the_cheat_class_needs_its_corners_on_the_map() {
        let sim_world = &mut crate::World::new();
        let mut h = host();
        // the scale 3 gives a half of 1 (a whole number): the corners 9..11
        assert_eq!(hack_new_unit(&mut h, P, None, 10.0, 10.0, PlayerId::new(1), sim_world), class(6));
        assert_eq!(h.calls, vec![Call::HackBuilding(6, 9, 9, 1)]);
        h.calls.clear();
        hack_new_unit(&mut h, P, class(6), 49.5, 10.0, PlayerId::new(1), sim_world);
        assert!(h.calls.is_empty());
    }
    #[test]
    fn footprint_probes_sparse_corners_in_order_and_stops_at_first_hole() {
        let mut seen = Vec::new();
        let origin = building_origin([4.2, 6.7], 5.9, |x, y| {
            seen.push([x, y]);
            (x, y) != (6, 4)
        });
        assert_eq!(origin, None);
        assert_eq!(seen, [[6, 8], [2, 8], [6, 4]]);
        assert_eq!(building_origin([4.2, 6.7], 5.9, |_, _| true), Some([2, 4]));
    }
}
