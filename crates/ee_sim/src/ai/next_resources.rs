//! The computer player's resource centres and danger zones. Handle resolution
//! uses one borrowed world, including temporary mappings during reload.
use super::CpHandle;
use crate::cp::lists::{EeCpDangerZone, EeCpLists};
use crate::ids::UnitHandle;
use crate::units::ffi::UnitLookup;
use crate::World;

pub(super) struct Center {
    pub main: Option<UnitHandle>,
    pub active: bool,
    pub units: Vec<UnitHandle>,
}

impl CpHandle {
    /// Read the epoch before any escape orders. The strategy clock sets
    /// epoch_start while the published game clock ages the danger zones.
    pub(super) fn begin_strategy(self, world: &mut World, time: u32, now: u32) -> usize {
        let player = world.player_by_handle(self.0).expect("registered player");
        let epoch = player.objects.technologies.map_or(0, |id| world.tech().tree_fields(id).current_epoch);
        super::next_state::LiveNext::for_player(world, self).1.apply(|state| state.note_epoch(epoch, time));
        let player = world.player_by_handle(self.0).expect("registered player");
        if !player.computer().expect("computer player").fields.can_gather {
            return 0;
        }
        self.expire_zones(world, now, 30_000)
    }

    fn lists(self, world: &World) -> &EeCpLists {
        world.player_by_handle(self.0).and_then(|p| p.computer()).expect("registered computer player").fields.lists()
    }

    pub(super) fn centers(self, world: &World) -> impl ExactSizeIterator<Item = Center> + '_ {
        let resolve = move |&id: &u32| UnitLookup::Live.resolve_in(world, id);
        self.lists(world).centers.iter().map(move |c| Center {
            main: resolve(&c.main),
            active: c.active,
            units: c.units.iter().filter_map(resolve).collect(),
        })
    }

    /// Each hit extends danger independently. Only a previously unmarked
    /// area should dispatch defenders.
    pub(super) fn report_danger(self, world: &mut World, [x, y]: [i32; 2], time: u32, range: i32) -> bool {
        let lists = world
            .player_by_handle_mut(self.0)
            .and_then(|p| p.computer_mut())
            .expect("registered computer player")
            .fields
            .lists_mut();
        let new = !lists.in_danger_range([x, y], range);
        lists.zones.push(EeCpDangerZone { x, y, time });
        new
    }

    fn zones_mut(self, world: &mut World) -> &mut Vec<EeCpDangerZone> {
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
        world.skip_handles(unit as u32);
        let mut player = Box::new(crate::world::Player::new_computer());
        let mut lists = EeCpLists::default();
        lists.centers.push(CpCenter { main: 7, active: true, units: vec![9, 8, 7] });
        player.computer_mut().unwrap().fields.lists = Some(Box::new(lists));
        let me = CpHandle(world.register_unplaced_player(player));
        world.unit_ids.register(7, UnitHandle::from_raw(unit));
        world.unit_ids.register(9, UnitHandle::from_raw(unit + 1));
        (world, me)
    }

    #[test]
    fn centers_keep_member_order_and_resolve_live_ids_in_their_own_world() {
        let (mut first, a) = setup(100);
        let (second, b) = setup(200);
        let center = a.centers(&first).next().unwrap();
        assert!(center.active);
        assert_eq!(center.main, Some(UnitHandle::fixture(100)));
        assert_eq!(center.units, [101, 100].map(UnitHandle::fixture));
        first.unit_ids.unregister(9, Some(UnitHandle::fixture(101)));
        assert_eq!(a.centers(&first).next().unwrap().units, [100].map(UnitHandle::fixture));
        assert_eq!(b.centers(&second).next().unwrap().units, [201, 200].map(UnitHandle::fixture));
    }

    #[test]
    fn computer_records_resolve_staged_players_only_in_their_own_world() {
        use crate::cp::Selection;
        let (first, a) = setup(100);
        let (second, b) = setup(200);
        let (player, objects) = a.select_in(&first).unwrap();
        assert!(std::ptr::eq(objects, &player.computer().unwrap().objects));
        assert!(a.select_in(&second).is_none());
        assert!(b.select_in(&first).is_none());
        assert!(CpHandle(crate::ids::PlayerHandle::fixture(0xdead_beef)).select_in(&first).is_none());
    }

    #[test]
    fn strategy_uses_the_tick_for_epochs_and_the_game_clock_for_gatherers() {
        let (mut world, me) = setup(100);
        let tree = world.tech_mut().new_tree();
        world.tech_mut().tree_fields_mut(tree).current_epoch = 3;
        let p = world.player_by_handle_mut(me.0).unwrap();
        p.objects.technologies = Some(tree);
        p.computer_mut().unwrap().fields.can_gather = false;
        let state = crate::ai::next_state::LiveNext::for_player;
        state(&mut world, me).1.apply(|s| s.note_epoch(2, 1));
        me.report_danger(&mut world, [2, 4], 10, 1);
        assert_eq!(me.begin_strategy(&mut world, 7, 30_011), 0);
        assert_eq!(state(&mut world, me).1.apply(|s| (s.epoch, s.epoch_start)), (3, 7));
        assert!(me.in_danger_range(&world, [2, 4], 0));
        world.player_by_handle_mut(me.0).unwrap().computer_mut().unwrap().fields.can_gather = true;
        assert_eq!(me.begin_strategy(&mut world, 8, 30_010), 1);
        assert_eq!(me.begin_strategy(&mut world, 9, 30_011), 0);
        assert!(!me.in_danger_range(&world, [2, 4], 0));
        assert_eq!(state(&mut world, me).1.apply(|s| s.epoch_start), 7);
    }

    #[test]
    fn repeated_hits_extend_the_zone_without_dispatching_twice() {
        let (mut world, me) = setup(100);
        assert!(me.report_danger(&mut world, [10, 20], 1, 5));
        assert!(!me.report_danger(&mut world, [13, 24], 8, 5));
        assert_eq!(me.expire_zones(&mut world, 32, 30), 1);
        assert!(me.in_danger_range(&world, [13, 24], 0));
        assert_eq!(me.expire_zones(&mut world, 39, 30), 0);
        assert!(me.report_danger(&mut world, [10, 20], 39, 5));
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
