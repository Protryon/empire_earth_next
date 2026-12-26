//! Resolve a captured selection in an offline session without changing its
//! active group. Only executing the resulting records changes the world.
use super::*;
use crate::ids::SavedUnitId;
use crate::units::{eu_body, uu_ffi, uu_fill, uu_reads};

pub struct Selection<'a> {
    pub player: PlayerId,
    pub units: &'a [UnitHandle],
}

impl TargetHost for Selection<'_> {
    fn group_size(&mut self, _: &World) -> usize {
        self.units.len()
    }
    fn group_count_of(&mut self, category: EEUnitCategory, world: &World) -> usize {
        self.units.iter().filter(|&&u| self.category(u, world) == Some(category)).count()
    }
    fn group_first_of(&mut self, category: EEUnitCategory, world: &World) -> Option<UnitHandle> {
        self.units.iter().copied().find(|&u| self.category(u, world) == Some(category))
    }
    fn group_first_with(&mut self, kinds: UnitKinds, world: &World) -> Option<UnitHandle> {
        self.units.iter().copied().find(|&u| of_class(u, world, |c| c.fields.kind_flags.has_any(kinds)))
    }
    fn group_contains(&mut self, unit: Option<UnitHandle>, _: &World) -> bool {
        unit.is_some_and(|u| self.units.contains(&u))
    }
    fn first_selected(&mut self, _: &World) -> Option<UnitHandle> {
        self.units.first().copied()
    }
    fn is_enemy(&mut self, player: PlayerId, world: &World) -> bool {
        world.player(self.player).and_then(|p| p.saved.enemies.get(player.index())).is_some_and(|&v| v != 0)
    }
    fn world_unit(&mut self, id: i32, world: &World) -> Option<UnitHandle> {
        world.units().get_by_saved(SavedUnitId::new(id as u32))?.key()
    }
    fn valid_tile(&mut self, [x, y]: [i32; 2], world: &World) -> bool {
        world.map().is_some_and(|m| m.terrain.is_valid_tile(x as u32, y as u32))
    }
    fn unit_id(&mut self, unit: UnitHandle, world: &World) -> u32 {
        unit_view(unit, world).map_or(0, |u| u.id())
    }
    fn can_gather(&mut self, worker: UnitHandle, target: UnitHandle, world: &World) -> bool {
        let Some(unit) = world.units().get_by_handle(target) else { return false };
        let tile = unit.rts.tile_or_far().map(i64::from).into();
        eu_body::gather_class_in(world, (Some(worker), Some(target)), tile, (false, false)).is_some()
    }
    fn can_heal(&mut self, healer: Option<UnitHandle>, patient: Option<UnitHandle>, world: &World) -> bool {
        uu_fill::can_heal_in(world, healer, patient, Default::default()).0
    }
    fn only_drop_site(&mut self, farm: Option<UnitHandle>, world: &World) -> Option<u32> {
        match uu_ffi::farm_drop_sites_in(world, farm)[..] {
            [site] => Some(self.unit_id(site, world)),
            _ => None,
        }
    }
}

impl Selection<'_> {
    /// The screen has picked and visibility-checked the target. Recheck that
    /// the live unit is targetable and use the same order as a desktop click.
    pub fn click(mut self, click: Click, target: Option<UnitHandle>, world: &World) -> Option<Command> {
        let first = self.first_selected(world)?;
        let player = world.player(self.player)?.key();
        let kinds = self.units.iter().fold(UnitKinds::NONE, |acc, &u| {
            acc | class_view(u, world).map_or(UnitKinds::NONE, |c| c.unit_class().fields.kind_flags)
        });
        let group = Group { size: self.units.len(), kinds };
        if click.force {
            return click.moves.then(|| Command::path(PathTo { force: true, ..PathTo::from_click(&click, click.at) }));
        }
        if group.has(UnitKinds::BUILDING)
            && self.group_count_of(EEUnitCategory::kUnitCategoryBuilding, world) == group.size
        {
            return of_class(first, world, |c| c.fields.can_set_rally_point).then(|| {
                Command::rally(
                    click.at,
                    target.map(|u| self.unit_id(u, world)),
                    self.unit_id(first, world),
                    click.shift(),
                )
            });
        }
        let target = target.filter(|&u| {
            let disabled = complex_view(u, world)
                .is_some_and(|v| v.complex_fields().is_disabled && !v.complex_fields().is_in_a_spell());
            !(self.on_tile(u, world) && disabled)
        });
        if let Some(unit) = target {
            if !of_class(unit, world, uu_reads::targetable_class) {
                return None;
            }
            let tower =
                of_class(first, world, |c| c.fields.is_tower || c.fields.unit_type == known::unit::CP_MISSILE_BASE);
            match Targeting(self).order_on(unit, player, &click, group, tower, world) {
                Order::Send(cmd) => return Some(cmd),
                Order::Nothing => return None,
                Order::Move => {}
            }
        }
        click.moves.then(|| Command::path(PathTo::from_click(&click, click.at)))
    }
}
