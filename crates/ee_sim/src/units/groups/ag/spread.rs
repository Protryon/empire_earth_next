//! Units spread around a target, a resource or a tile.

use super::*;

/// The split-off group's move to `point` facing from its first unit to the tile (x, y).
fn launch_move<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    ng: crate::ids::GroupId,
    point: [f32; 2],
    aim: [f32; 2],
    sim_world: &mut crate::World,
) {
    let goal = SplitGoal::Move { point, aim };
    h.launch(
        g,
        SplitOrder { group: ng, goal, action: EEUnitActionID::kActionPrepareToMove, marker: PlannerMarker::Move(None) },
        sim_world,
    );
}

/// `SpreadAroundUnit`: keeps the attackers able to hit the target (ranged ones only if they see it); the other
/// mobile non-priests split off into a group moving to the target's tile.
pub fn spread_around_unit<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    target: SpreadTarget,
    [x, y]: [i32; 2],
    sim_world: &mut crate::World,
) {
    let ng = filter_members(h, g, Filter::AroundUnit(target), sim_world).moving;
    let Some(ng) = ng else {
        return;
    };
    let (fx, fy) = (x as f32, y as f32);
    launch_move(h, g, ng, [fx, fy], [fx, fy], sim_world);
}

/// A split may produce both a moving group and an attacking group. Resolve
/// membership after removal, in the same edit that admits the unit.
pub enum SplitRoute {
    Move,
    Animal(Option<UnitClassHandle>),
    Tile { tile: (i32, i32), on_map: bool },
    Attacker,
}

pub struct SplitGroups {
    pub(super) cast: Option<(Option<crate::ids::TechNodeId>, Option<UnitHandle>)>,
    pub(in crate::units) parent: crate::ids::GroupId,
    pub(super) moving: Option<crate::ids::GroupId>,
    attacking: Option<crate::ids::GroupId>,
    pub(super) point: [f32; 2],
}

impl SplitGroups {
    pub(super) fn new(parent: crate::ids::GroupId) -> Self {
        Self { cast: None, parent, moving: None, attacking: None, point: [0.; 2] }
    }
    pub(in crate::units) fn destination(
        &mut self,
        records: &impl AgRecords,
        unit: UnitHandle,
        route: SplitRoute,
    ) -> Option<&mut Option<crate::ids::GroupId>> {
        match route {
            SplitRoute::Move => Some(&mut self.moving),
            SplitRoute::Animal(class) if records.can_attack_class(unit, class) => Some(&mut self.attacking),
            SplitRoute::Animal(_) => Some(&mut self.moving),
            SplitRoute::Tile { tile, on_map } => {
                self.point = spread_point(records, unit, on_map, tile);
                Some(&mut self.moving)
            }
            SplitRoute::Attacker => {
                let s = records.unit(unit);
                (s.hit_points > 0 && s.attack > 0.).then_some(&mut self.attacking)
            }
        }
    }
}

/// `SpreadAroundResource`: the citizens stay; the other mobile units split off to attack the resource (an animal
/// they can attack) or into a group moving next to it.
pub fn spread_around_resource<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let SplitGroups { moving: others, attacking: attackers, point: [x, y], .. } =
        filter_members(h, g, Filter::Resource(target), sim_world);
    if let Some(others) = others {
        launch_move(h, g, others, [x + 0.5, y + 0.5], [x, y], sim_world);
    }
    let Some(attackers) = attackers else {
        return;
    };
    let goal = SplitGoal::Attack { target, inherit: false };
    h.launch(
        g,
        SplitOrder {
            group: attackers,
            goal,
            action: EEUnitActionID::kActionAttackEnemyUnit,
            marker: PlannerMarker::Attack(target),
        },
        sim_world,
    );
}

/// Traverse tile occupants in map order while the unit and footprints are stable.
fn spread_point(records: &impl AgRecords, unit: UnitHandle, on_map: bool, (x, y): (i32, i32)) -> [f32; 2] {
    if records.has_tile(x, y) && on_map {
        for on in records.tile_units(x, y) {
            if records.unit(on).tile_size <= 1 || records.passable_by(on, unit) {
                continue;
            }
            let (tx, ty) = records.nearest_footprint(unit, on);
            if records.has_tile(tx, ty) {
                return [tx as f32, ty as f32];
            }
        }
    }
    [x as f32, y as f32]
}

/// `SpreadAroundTile` (the citizens stay) and `SpreadForUnload` (the transports stay): the other mobile units
/// split off into a group moving to the tile, or beside a building on it.
pub fn spread_around_tile<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    [x, y]: [i32; 2],
    for_unload: bool,
    sim_world: &mut crate::World,
) {
    let SplitGroups { moving: ng, point, .. } =
        filter_members(h, g, Filter::Tile { tile: (x, y), unload: for_unload }, sim_world);
    let Some(ng) = ng else {
        return;
    };
    launch_move(h, g, ng, point, [x as f32, y as f32], sim_world);
}

/// `SplitCalamityCasters`: the units able to cast the calamity stay; the other living attackers split off into a
/// group attacking the target.
pub fn split_calamity_casters<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    order: CastOrder,
    sim_world: &mut crate::World,
) {
    let groups = filter_members(h, g, Filter::Calamity(order), sim_world);
    let ng = groups.attacking;
    let Some(ng) = ng else {
        return;
    };
    let (_, target) = groups.cast.expect("resolved cast order");
    let goal = SplitGoal::Attack { target, inherit: true };
    h.launch(
        g,
        SplitOrder {
            group: ng,
            goal,
            action: EEUnitActionID::kActionAttackEnemyUnit,
            marker: PlannerMarker::Move(None),
        },
        sim_world,
    );
}

/// `IsReserved`: a reserved destination at the point, or one whose unit's half inner radius reaches it.
pub(in crate::units) fn is_reserved(world: &crate::World, group: &crate::world::Group, p: [f32; 3]) -> bool {
    reserved_by(group, p, |id| {
        let unit = world.units().get_by_saved(crate::ids::SavedUnitId::new(id))?;
        Some(world.class(unit.unit.unit_class?)?.fields.inner_collision_sphere)
    })
}

pub(super) fn reserved_by(group: &crate::world::Group, p: [f32; 3], sphere: impl Fn(u32) -> Option<f32>) -> bool {
    let mut result = false;
    for (&id, &d) in &group.destinations {
        if d == p {
            return true;
        }
        let Some(radius) = sphere(id) else { continue };
        let point = Ge3DPoint { x: p[0], y: p[1], z: p[2] };
        let half = radius * 0.5;
        if point.distance_to_squared(Ge3DPoint { x: d[0], y: d[1], z: d[2] }) < half * (radius * 0.5) {
            result = true;
        }
    }
    result
}

/// `IsCellTaken`: a reserved destination at the point or in its unit region cell.
pub(in crate::units) fn is_cell_taken(world: &crate::World, group: &crate::world::Group, p: [f32; 3]) -> bool {
    let size = super::super::rec::order_map(world).and_then(|m| m.unit_regions_ref()).map_or(0, |r| r.size());
    cell_taken_by(group, p, size)
}

pub(super) fn cell_taken_by(group: &crate::world::Group, p: [f32; 3], size: i32) -> bool {
    let mut result = false;
    for &d in group.destinations.values() {
        if d == p {
            return true;
        }
        let (x, y) = (d[0] as i32, d[1] as i32);
        let (px, py) = (p[0] as i32, p[1] as i32);
        if size > 0 && (x.wrapping_div(size), y.wrapping_div(size)) == (px.wrapping_div(size), py.wrapping_div(size)) {
            result = true;
        }
    }
    result
}
