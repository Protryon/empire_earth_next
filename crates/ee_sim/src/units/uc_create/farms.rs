//! Farms, laid out and planted again.

use super::*;

/// Resolve the robotic farm upgrade in the session that owns the placement.
pub(in crate::units) fn farm_type_in(world: &crate::World, player: Option<PlayerHandle>) -> Option<ClassId> {
    let robotic = known::tech::ROBOTIC_FARM_UPGRADE;
    // (without the upgrade in the tables a farm stays a farm)
    let researched = || {
        let tree = world.player_by_handle(player)?.objects.technologies?;
        Some(world.tech().tree_get(tree, robotic).is_some_and(|node| world.tech().fields(node).is_researched))
    };
    match researched() {
        Some(true) => Some(known::unit::B_ROBOTIC_FARM),
        Some(false) => Some(known::unit::B_FARM),
        None => None,
    }
}

/// Read the dispatch class and original plot before production checks can
/// change the player's upgrades or move the unit.
pub(crate) struct FarmPlot {
    pub(super) kind: ClassId,
    pub(super) class: Option<UnitClassHandle>,
    pub(super) center: [i32; 2],
    pub(super) size: i32,
    pub(super) owner: crate::ids::PlayerId,
    pub(super) technology: Option<TechnologyId>,
}

impl FarmPlot {
    #[cfg(not(test))]
    pub(crate) fn approved(&self, world: &mut crate::World, player: PlayerHandle) -> bool {
        super::super::player_kind::can_produce_in(
            world,
            player,
            (self.technology, Some(known::unit::CITIZEN), 1),
            false,
            3,
            None,
        )
    }

    /// Keep the original 3x3 indices for robotic farm orientations, even
    /// when an edge or a previous building prevents some placements.
    pub(super) fn positions(&self) -> impl Iterator<Item = (i64, [i32; 2])> {
        let [cx, cy] = self.center.map(i64::from);
        let size = i64::from(self.size);
        let offset = match size {
            1..=4 => size,
            5 => 10,
            _ => 0,
        };
        let left = i64::from((cx - offset) as i32);
        let top = i64::from((cy + offset) as i32);
        (0..9).filter_map(move |index| {
            let x = left + (index % 3) * size;
            let y = top - (index / 3) * size;
            (x != cx || y != cy).then_some((index, [x as i32, y as i32]))
        })
    }

    /// Each cell of a farm needs all four neighbours (uu_place::check_site).
    /// Count even occupied and currently unbuildable plots, since an earlier
    /// spawn can change their eligibility but cannot grow the tile grid.
    #[cfg(not(test))]
    fn registration_bound(&self, map: &crate::world::Map) -> u32 {
        self.positions()
            .filter(|&(_, [x, y])| {
                (0..self.size).all(|dx| {
                    (0..self.size).all(|dy| {
                        let x = i64::from(x) + i64::from(dx);
                        let y = i64::from(y) + i64::from(dy);
                        [(x, y), (x + 1, y), (x - 1, y), (x, y - 1), (x, y + 1)]
                            .into_iter()
                            .all(|(tx, ty)| map.tile(tx, ty).is_some())
                    })
                })
            })
            .count() as u32
    }

    /// Check the complete registration budget before admitting an installed order.
    #[cfg(not(test))]
    pub(crate) fn installed(world: &crate::World, unit: Option<UnitHandle>, player: Option<PlayerHandle>) -> bool {
        use crate::scenario::create::{installed_class, installed_roster};
        let Some(plot) = Self::resolve(world, unit, player) else { return false };
        let seat = plot.owner;
        let Some(owner) = world.player(seat).filter(|p| Some(p.handle()) == player) else {
            return false;
        };
        let Some(class) = world.unit_classes().by_handle(plot.class) else { return false };
        let Some(map) = super::super::rec::MapSource::Order.select(world) else { return false };
        matches!(plot.kind, known::unit::B_FARM | known::unit::B_ROBOTIC_FARM)
            && (1..=5).contains(&plot.size)
            && map.terrain.is_valid_tile(plot.center[0] as u32, plot.center[1] as u32)
            && owner.objects.technologies.and_then(|tree| world.tech().tree_get(tree, plot.technology?)).is_some()
            && installed_class(world, owner, class)
            && (installed_roster(world, seat, owner, 8)
                || installed_roster(world, seat, owner, plot.registration_bound(map)))
    }

    pub(crate) fn resolve(
        world: &crate::World,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
    ) -> Option<Self> {
        Self::read(world, (unit, player), farm_type_in(world, player).unwrap_or_default())
    }

    pub(super) fn read(
        world: &crate::World,
        (unit, player): (Option<UnitHandle>, Option<PlayerHandle>),
        kind: ClassId,
    ) -> Option<Self> {
        let center = super::super::rec::unit_in(world, unit).map_or([0, 0], |u| u.rts.tile_or_far());
        Self::at(world, player, kind, center)
    }

    fn at(world: &crate::World, player: Option<PlayerHandle>, kind: ClassId, center: [i32; 2]) -> Option<Self> {
        let class = super::super::rec::ClassRef::Slot(kind).resolve(world)?;
        let owner = crate::world::PlayerView::from_world_handle(world, player)
            .map_or(crate::ids::PlayerId::GAIA, |p| p.player_id());
        Some(Self {
            kind,
            class: Some(class.as_handle()),
            center,
            size: class.fields.tile_size,
            owner,
            technology: class.fields.technology,
        })
    }

    /// Preview the same farm footprints and occupancy checks as plant_grid.
    /// Never probe an unexplored plot to infer whether it is clear.
    #[cfg(not(test))]
    pub(crate) fn available(
        world: &crate::World,
        player: Option<PlayerHandle>,
        center: [i32; 2],
        explored: impl Fn(i32, i32) -> bool,
    ) -> usize {
        let Some(kind) = farm_type_in(world, player) else { return 0 };
        let Some(plot) = Self::at(world, player, kind, center) else { return 0 };
        plot.count_available(explored, |at| {
            super::super::uu_ffi::block_takes_at(world, player, kind, at, [plot.size; 2])
        })
    }

    pub(super) fn count_available(
        &self,
        explored: impl Fn(i32, i32) -> bool,
        mut clear: impl FnMut([i32; 2]) -> bool,
    ) -> usize {
        if !(1..=5).contains(&self.size) {
            return 0;
        }
        self.positions()
            .filter(|&(_, [x, y])| {
                (0..self.size).all(|dy| (0..self.size).all(|dx| explored(x + dx, y + dy))) && clear([x, y])
            })
            .count()
    }
}

pub trait FarmHost: UcCreateRust + PlacementHost {
    #[cfg(test)]
    fn farm_type(&mut self, player: Option<PlayerHandle>) -> Option<ClassId>;
    fn block_takes(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        at: [i32; 2],
        size: i32,
        sim_world: &crate::World,
    ) -> bool;
    #[cfg(test)]
    fn farm_owner(
        &mut self,
        player: Option<PlayerHandle>,
        class: Option<UnitClassHandle>,
    ) -> Option<crate::ids::PlayerId>;
}

/// `ReplantFarm(unit, player)`: the player's farms planted on the free plots of the 3x3 grid around the unit, each
/// with one hit point (a wall farm's pieces turned to their places).
#[cfg(test)]
pub(super) fn replant_farm<H: FarmHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) {
    let kind = h.farm_type(player).unwrap_or_default();
    let (class, farm) = h.class_by_type(kind, sim_world);
    let center = h.tile_coords(unit, sim_world);
    let Some(owner) = h.farm_owner(player, class) else { return };
    plant_grid(
        h,
        player,
        FarmPlot { kind, class, center, size: farm.tile_size, owner, technology: Some(TechnologyId::new(0)) },
        sim_world,
    );
}

pub(super) fn plant_grid<H: FarmHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    plot: FarmPlot,
    sim_world: &mut crate::World,
) {
    let mut planted = 0;
    for (index, at) in plot.positions() {
        if !h.block_takes(player, plot.kind, at, plot.size, sim_world) {
            continue;
        }
        let wall = h.spawn_on_tile(plot.class, None, at, plot.owner, sim_world);
        planted += 1;
        h.set_unit_hit_points(wall, 1, sim_world);
        h.move_unit_to(wall, at, sim_world);
        if plot.kind == known::unit::B_ROBOTIC_FARM {
            let (piece, corner) = crate::units::ucb_release::wall_piece_part(index);
            if corner {
                let complex = h.complex_handle(wall, sim_world);
                h.play_animation(complex, 0xb, sim_world);
            }
            let yaw = WALL_ROTATIONS[piece as usize];
            #[cfg(not(test))]
            h.edit_unit(wall, UnitEdit::TurnFarmPiece(yaw), sim_world);
            #[cfg(test)]
            {
                let mut t = GeTransformation::IDENTITY;
                let complex = h.complex_handle(wall, sim_world);
                h.read_transform(complex, &mut t.m, sim_world);
                t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
                h.edit_unit(complex, UnitEdit::Transform(t.m), sim_world);
            }
        }
    }
    if sim_world.shared.log.is_open() {
        let time = sim_world.game_time_ms();
        let [x, y] = plot.center;
        let owner = plot.owner.raw();
        sim_world
            .shared
            .log
            .line(format!("EE-GAME {time} p{owner} granary x={x} y={y} planted={planted}\n").as_bytes());
    }
}
