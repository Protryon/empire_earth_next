//! The computer player's resource centres and danger zones. Handle resolution
//! uses one borrowed world, including temporary mappings during reload.
use super::CpHandle;
use crate::cp::lists::{EeCpDangerZone, EeCpLists};
use crate::units::ffi::UnitLookup;
use crate::World;

pub(super) struct Center {
    pub main: u64,
    pub active: bool,
    pub units: Vec<u64>,
}

impl CpHandle {
    fn lists(self, world: &World) -> &EeCpLists {
        world.player_by_handle(self.0).and_then(|p| p.computer()).expect("registered computer player").fields.lists()
    }

    pub(super) fn centers(self, world: &World) -> impl ExactSizeIterator<Item = Center> + '_ {
        let resolve = move |&id: &u32| UnitLookup::Live.resolve_in(world, id) as u64;
        self.lists(world).centers.iter().map(move |c| Center {
            main: resolve(&c.main),
            active: c.active,
            units: c.units.iter().map(resolve).collect(),
        })
    }

    pub(super) fn zones_mut(self, world: &mut World) -> &mut Vec<EeCpDangerZone> {
        &mut world
            .player_by_handle_mut(self.0)
            .and_then(|p| p.computer_mut())
            .expect("registered computer player")
            .fields
            .lists_mut()
            .zones
    }

    pub(super) fn in_danger_range(self, world: &World, tile: [i32; 2], range: i32) -> bool {
        self.lists(world).in_danger_range(tile, range)
    }

    pub(super) fn expire_zones(self, world: &mut World, now: u32, lifetime: u32) -> usize {
        let zones = self.zones_mut(world);
        zones.retain(|d| now.wrapping_sub(d.time) <= lifetime);
        zones.len()
    }
}

impl EeCpLists {
    pub(super) fn in_danger_range(&self, [x, y]: [i32; 2], range: i32) -> bool {
        self.zones.iter().any(|d| {
            let (dx, dy) = (d.x.wrapping_sub(x), d.y.wrapping_sub(y));
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= range * range
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cp::lists::CpCenter;

    fn setup(unit: usize) -> (World, CpHandle) {
        let mut world = World::new();
        let mut player = Box::new(crate::world::Player::new_computer());
        let mut lists = EeCpLists::default();
        lists.centers.push(Box::new(CpCenter { main: 7, active: true, units: vec![9, 8, 7] }));
        player.computer_mut().unwrap().fields.mLists = Some(Box::new(lists));
        let me = CpHandle(world.register_unplaced_player(player));
        world.unit_ids.register(7, unit);
        world.unit_ids.register(9, unit + 1);
        (world, me)
    }

    #[test]
    fn centers_keep_member_order_and_resolve_live_ids_in_their_own_world() {
        let (mut first, a) = setup(100);
        let (second, b) = setup(200);
        let center = a.centers(&first).next().unwrap();
        assert!(center.active);
        assert_eq!(center.main, 100);
        assert_eq!(center.units, [101, 0, 100]);
        first.unit_ids.unregister(9, 101);
        assert_eq!(a.centers(&first).next().unwrap().units, [0, 0, 100]);
        assert_eq!(b.centers(&second).next().unwrap().units, [201, 0, 200]);
    }

    #[test]
    fn danger_keeps_the_boundary_and_expires_stably_across_clock_wrap() {
        let (mut first, a) = setup(100);
        let (second, b) = setup(200);
        let now = 5u32;
        for (x, age) in [(3, 30), (40, 31), (70, 32), (90, 2)] {
            a.zones_mut(&mut first).push(EeCpDangerZone { x, y: 4, time: now.wrapping_sub(age) });
        }
        assert!(a.in_danger_range(&first, [0, 0], 5));
        assert!(!a.in_danger_range(&first, [0, 0], 4));
        assert!(!b.in_danger_range(&second, [0, 0], 5));
        assert_eq!(a.expire_zones(&mut first, now, 30), 2);
        assert_eq!(a.lists(&first).zones.iter().map(|z| z.x).collect::<Vec<_>>(), [3, 90]);
    }
}
