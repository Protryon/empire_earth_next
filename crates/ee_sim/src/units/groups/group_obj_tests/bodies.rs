//! The player's lists and what they tell the groups.

use super::*;
use crate::save_versions::SaveVersion;

// ---- the player's bodies (player_body.rs) over the same world

impl World {
    fn world_long(&mut self, row: u32) -> i32 {
        self.log.push(format!("body world_long 0x0 {} 0", row));
        self.answer("world_long") as i32
    }
    fn answer(&mut self, name: &str) -> i64 {
        self.body_answers.get_mut(name).and_then(|q| q.pop_front()).unwrap_or_default()
    }
}

fn raw_pairs(swaps: &[(UnitHandle, UnitHandle)]) -> Vec<(usize, usize)> {
    swaps.iter().map(|(old, new)| (old.raw(), new.raw())).collect()
}

impl World {
    fn reset_groups(&mut self, player: PlayerHandle) {
        use crate::units::player::PlayerMutation;
        let groups = self.update_world(|world| ResetGroups(player).apply_in(world));
        self.set_active(player, groups.active);
        self.set_selected(player, groups.selected);
        for (slot, group) in groups.hot_keys.into_iter().enumerate() {
            self.set_hot_key(player, group, slot);
        }
    }
    fn set_active(&mut self, _player: PlayerHandle, group: Option<GroupId>) {
        self.log.push(format!("body set_active {:#x} 0 0", group.unwrap().to_raw()));
        self.selections[0] = group;
    }
    fn set_selected(&mut self, _player: PlayerHandle, group: Option<GroupId>) {
        self.log.push(format!("body set_selected {:#x} 0 0", group.unwrap().to_raw()));
        self.selections[1] = group;
    }
    fn set_hot_key(&mut self, _player: PlayerHandle, group: Option<GroupId>, slot: usize) {
        self.log.push(format!("body set_hot_key {:#x} {} 0", group.unwrap().to_raw(), slot));
        if self.hot_keys.len() <= slot {
            self.hot_keys.resize(slot + 1, None);
        }
        self.hot_keys[slot] = group;
    }
}

impl crate::units::player_body::PlayerBodyHost for World {
    fn delete_town(&mut self, town: TownHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("delete town {:#x}", town.raw()));
    }
    fn delete_herd(&mut self, herd: HerdHandle, _sim_world: &mut crate::World) {
        self.log.push(format!("delete herd {:#x}", herd.raw()));
    }
    fn next_complex(
        &mut self,
        player: PlayerHandle,
        walk: &mut super::super::player_body::SwapWalk,
    ) -> Option<UnitHandle> {
        let previous = walk.previous;
        if previous.is_none() {
            walk.active = self.selection_pair(player).active;
        }
        self.log.push(format!("body next_complex {:#x} 0 0", UnitHandle::opt_u64(previous)));
        let i = previous
            .map_or(0, |previous| self.complex_order.iter().position(|&u| u == previous).map_or(usize::MAX, |i| i + 1));
        self.complex_order.get(i).copied()
    }
    fn swap_player_lists(&mut self, swap: super::super::player_lists::PlayerListSwap, _sim_world: &mut crate::World) {
        let super::super::player_lists::PlayerListSwap { old, new, .. } = swap;
        self.log.push(format!("body unbuilt_wall {:#x} 0 0", new.raw()));
        if self.answer("unbuilt_wall") != 0 && !self.player_lists.sites.contains(&new) {
            self.edit_units(HeldUnits::Sites, ListOp::Add(new));
        }
        self.edit_units(HeldUnits::Wonders, ListOp::Replace(old, new));
    }
    fn unregister_doppelgangers(&mut self, _player: PlayerHandle, _sim_world: &mut crate::World) {
        self.log.push("body doppelgangers 0x0 0 0".to_owned());
    }
    fn clear_events(&mut self, _player: PlayerHandle, owned: bool, _sim_world: &mut crate::World) {
        self.log.push(format!("body events_clear 0x0 {} 0", i64::from(owned)));
    }
    fn herd_repair(&mut self, herd: HerdHandle, version: SaveVersion, _sim_world: &mut crate::World) {
        self.log.push(format!("body herd_repair {:#x} {} {}", herd.raw(), version.major as i32, version.minor as i32));
    }
    fn register_herds(&mut self, _player: PlayerHandle, _sim_world: &mut crate::World) {
        self.log.push("body register_herds 0x0 0 0".to_owned());
    }
    fn repair_events_and_selection(
        &mut self,
        player: PlayerHandle,
        version: SaveVersion,
        sim_world: &mut crate::World,
    ) -> i32 {
        self.log.push(format!("body events_repair 0x0 {} {}", version.major as i32, version.minor as i32));
        let result = self.answer("events_repair") as i32;
        self.log.push("body requeue 0x0 0 0".to_owned());
        copy_player_selection(self, player, sim_world);
        result
    }
    fn lists(&mut self) -> &mut EeUnitsPlayerLists {
        &mut self.player_lists
    }
    fn keep_mobile(&mut self, group: crate::ids::GroupId, _sim_world: &mut crate::World) {
        self.log.push(format!("body keep_mobile {:#x} 0 0", group.to_raw()));
    }
    fn plan_patrol(&mut self, group: crate::ids::GroupId, _sim_world: &mut crate::World) {
        self.log.push(format!("body plan {:#x} 0 0", group.to_raw()));
    }
    fn apply_camouflage(&mut self, player: PlayerHandle, on: bool, _sim_world: &mut crate::World) {
        self.log.push("body has_camouflage 0x0 0 0".to_owned());
        if self.answer("has_camouflage") == 0 {
            return;
        }
        self.log.push("body camouflage_set 0x0 0 0".to_owned());
        if self.answer("camouflage_set") == 0 {
            return;
        }
        let mut previous = None;
        loop {
            previous = self.next_player_unit(player, previous);
            if previous.is_none() {
                break;
            }
            let unit = self.answer("complex_of") as u64;
            if unit == 0 || self.answer("set_has") == 0 || (on && self.answer("command_type") != 5000) {
                continue;
            }
            let timer = if on {
                self.world_long(crate::units::player_body::WORLD_CAMOUFLAGE_TIMING) as u32
            } else {
                self.log.push(format!("body cloakable_off {:#x} 0 0", unit));
                self.log.push(format!("body cloaked_off {:#x} 0 0", unit));
                0
            };
            self.log.push(format!("body set_camouflage_timer {:#x} {} 0", unit, timer));
            if !on {
                self.log.push(format!("body clear_u32c {:#x} 0 0", unit));
            }
        }
    }
    fn replace_complex(&mut self, unit: UnitHandle, swaps: &[(UnitHandle, UnitHandle)]) {
        self.log.push(format!("swaps complex {:#x} {:x?}", unit.raw(), raw_pairs(swaps)));
    }
    fn replace_air_traffic(
        &mut self,
        player: PlayerHandle,
        swaps: &[(UnitHandle, UnitHandle)],
        _sim_world: &mut crate::World,
    ) {
        self.log.push(format!("swaps traffic {:#x} {:x?}", player.raw(), raw_pairs(swaps)));
    }
    fn clear_units(&mut self, _player: PlayerHandle, list: HeldUnits, _sim_world: &mut crate::World) {
        self.edit_units(list, ListOp::Clear);
    }
    fn clear_routes(&mut self, _player: PlayerHandle, _sim_world: &mut crate::World) {
        self.log.push("clear off map".to_string());
        self.log.push("list clear Patrols".to_string());
        self.player_lists.clear_patrols(&mut Vec::new());
    }
}

impl World {
    fn edit_units(&mut self, list: HeldUnits, op: ListOp) {
        self.log.push(format!("list {list:?} {op:?}"));
        self.player_lists.apply(&mut Vec::new(), list, op);
    }
    pub(super) fn repair_links(
        &mut self,
        repair: &mut crate::units::player_body::PlayerRepair,
        _sim_world: &mut crate::World,
    ) -> crate::units::player_body::RepairCallback<TownHandle> {
        use crate::units::player_body::RepairCallback;
        loop {
            self.log.push("repair borrow".into());
            match repair.advance_links(self) {
                RepairCallback::Relink { unit, group } => {
                    self.log.push(format!("relink {} {}", unit.raw(), group.to_raw()))
                }
                RepairCallback::AddBuilding(unit) => self.log.push(format!("body add_to_town {:#x} 0 0", unit.raw())),
                RepairCallback::Refresh(town) => self.log.push(format!("body town_refresh {:#x} 0 0", town.raw())),
                RepairCallback::Diagnostic(text) => self.log.push(text),
                end => return end,
            }
        }
    }
}

impl crate::units::player_body::RepairRecords for World {
    type Patrol = TownHandle;
    fn next_repair(
        &mut self,
        _: PlayerHandle,
        _: Option<UnitHandle>,
        _: SaveVersion,
    ) -> Option<crate::units::dop_repair::PendingRepair> {
        None
    }

    fn restore_placements(&mut self, _player: PlayerHandle) {
        let ids = [
            (std::mem::take(&mut self.player_lists.site_ids), HeldUnits::Sites),
            (std::mem::take(&mut self.player_lists.wonder_ids), HeldUnits::Wonders),
        ];
        for (ids, destination) in ids {
            for id in ids {
                let unit = self.member_by_id(id);
                if unit.is_some() && self.snapshot(unit).has_tile_node {
                    let complex = self.snapshot(unit).complex.expect("a placed unit's complex part");
                    self.edit_units(destination, ListOp::Add(complex));
                }
            }
        }
        self.log.push("body recount_population 0x0 0 0".to_owned());
    }

    fn patrols(
        &mut self,
        _player: PlayerHandle,
        _routes: &mut crate::units::player_body::Routes,
    ) -> Option<(UnitHandle, crate::ids::PatrolGroupId)> {
        for group in &self.player_lists.patrols {
            self.log.push(format!("patrol repair {:#x}", group.to_raw()));
        }
        None
    }
    fn saved_towns(&mut self, _player: PlayerHandle, apply: bool) -> (bool, Option<String>) {
        if apply {
            self.log.push("body apply_saved_towns 0x0 0 0".to_owned());
            (true, None)
        } else {
            self.log.push("body make_saved_towns 0x0 0 0".to_owned());
            (self.answer("make_saved_towns") != 0, None)
        }
    }
    fn repair_traffic(&mut self, player: PlayerHandle) -> crate::units::player_body::TrafficRepair {
        let mut status = 0;
        for index in 0..4 {
            self.log.push(format!("body atc_repair 0x0 {} 0", index));
            status = self.answer("atc_repair") as i32;
        }
        self.player_lists.loaded_ids.clear();
        crate::units::player_body::TrafficRepair {
            status,
            restore_towns: self.player_id(player) != crate::ids::PlayerId::GAIA,
        }
    }
    fn next_player_unit(&mut self, _player: PlayerHandle, previous: Option<UnitHandle>) -> Option<UnitHandle> {
        self.log.push(format!("body next_unit {:#x} 0 0", UnitHandle::opt_u64(previous)));
        UnitHandle::from_u64(self.answer("next_unit") as u64)
    }
    fn has_civ_points(&mut self, _player: PlayerHandle) -> bool {
        self.log.push("body civ_points 0x0 0 0".to_owned());
        self.answer("civ_points") != 0
    }
    fn restore_town_techs(&mut self, _player: PlayerHandle) {
        self.log.push("body restore_town_techs".to_owned());
    }
    fn finish_unit_repair(&mut self, player: PlayerHandle, legacy: bool) {
        if legacy {
            let mut unit = self.next_player_unit(player, None);
            while unit.is_some() {
                if self.answer("tile_x") == -10000 {
                    self.log.push(format!("body add_off_map {:#x} 0 0", UnitHandle::opt_u64(unit)));
                }
                unit = self.next_player_unit(player, unit);
            }
        } else {
            self.log.push("repair off map".to_string());
        }
        self.log.push("body recount_heroes 0x0 0 0".to_owned());
    }
    fn next_refresh(
        &mut self,
        _player: PlayerHandle,
        adopt: bool,
        scan: &mut crate::units::player_rest::PatrolScan,
    ) -> Option<TownHandle> {
        let cursor = scan.remaining.get_or_insert(self.player_lists.towns.len());
        while *cursor != 0 {
            *cursor -= 1;
            let Some(town) = self.player_lists.towns[*cursor] else { continue };
            self.log.push(format!("body town_patrol {:#x} 0 0", town.raw()));
            if self.answer("town_patrol") != 0 {
                continue;
            }
            if adopt {
                self.log.push(format!("adopt {:#x}", town.raw()));
            }
            return Some(town);
        }
        None
    }
}

fn bodies(log: &[String]) -> Vec<String> {
    const KEPT: [&str; 6] = ["body ", "swaps ", "record", "fields", "list ", "post"];
    log.iter().filter(|l| KEPT.iter().any(|k| l.starts_with(k))).cloned().collect()
}

#[test]
fn swapping_rechecks_later_slots_and_local_player_after_button_notifications() {
    let mut w = World::default();
    let old = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let replacement = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let active = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let first = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 1, sim_world));
    let second = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), 2, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, first, old, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, second, old, sim_world));
    w.hot_keys = vec![Some(first), None];
    w.current = Some(PLAYER);
    w.switch_on_notice = Some((1, second));
    w.log.clear();
    w.arena.clone().edit(|sim_world| swap_selection(&mut w, PLAYER, active, (old, replacement), sim_world));
    assert_eq!(w.log, ["post saved 1", "post saved 1", "post saved 2", "post saved 2"]);
    assert_eq!(w.refs(old), 0);
    assert_eq!(w.refs(replacement), 2);
    for g in [active, first, second] {
        w.arena.clone().edit(|sim_world| dereference(&mut w, g, sim_world));
    }
    assert_eq!(w.refs(replacement), 0);
}

#[test]
fn swapped_units_move_through_the_selection_and_hot_keys() {
    use crate::units::player_body::*;
    let mut w = World::default();
    let old = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let new_unit = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let foreign = w.unit(UnitHandle::fixture(0x30), 3, ClassId::new(7), 0);
    w.u(old).player = Some(PLAYER);
    w.u(new_unit).player = Some(PLAYER);
    w.u(foreign).player = Some(OTHER_PLAYER);
    let active = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let selected = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.selections = [Some(active), Some(selected)];
    w.hot_keys = (0..20)
        .map(|i| Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), i + 1, sim_world))))
        .collect();
    let (h3, h4, h5) =
        (w.hot_keys[3].expect("group key"), w.hot_keys[4].expect("group key"), w.hot_keys[5].expect("group key"));
    {
        w.arena.clone().edit(|sim_world| add(&mut w, active, old, sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, h3, old, sim_world));
        w.arena.clone().edit(|sim_world| add(&mut w, h5, old, sim_world));
    }
    w.complex_order = vec![old, new_unit];
    w.current = Some(PLAYER);
    w.log.clear();
    w.arena.clone().edit(|sim_world| units_swapped(&mut w, PLAYER, &[(old, new_unit)], sim_world));
    {
        assert!(
            !w.inspect(|world, _| contains(world, active, old))
                && w.inspect(|world, _| contains(world, active, new_unit))
        );
        assert!(w.inspect(|world, _| contains(world, selected, new_unit)));
        assert!(
            w.inspect(|world, _| contains(world, h3, new_unit)) && w.inspect(|world, _| contains(world, h5, new_unit))
        );
        assert!(!w.inspect(|world, _| contains(world, h4, new_unit)));
    }
    let b = bodies(&w.log);
    assert_eq!(
        b[..6],
        [
            "body next_complex 0x0 0 0".to_owned(),
            "swaps complex 0x10 [(10, 20)]".to_string(),
            "body next_complex 0x10 0 0".to_owned(),
            "swaps complex 0x20 [(10, 20)]".to_string(),
            "body next_complex 0x20 0 0".to_owned(),
            format!("swaps traffic {:#x} [(10, 20)]", PLAYER.raw()),
        ]
    );
    // the groups' own posts: the selection's removal and add, the two hot-key
    // groups); the local player's post; the wall test answered 0: no site
    let tail = b[6..].to_vec();
    assert_eq!(
        tail,
        vec![
            "post selection".to_string(),
            "post selection".to_string(),
            "post saved 4".to_string(),
            "post saved 4".to_string(),
            "post saved 6".to_string(),
            "post saved 6".to_string(),
            "post selection".to_string(),
            "body unbuilt_wall 0x20 0 0".to_owned(),
            format!(
                "list {:?} {:?}",
                HeldUnits::Wonders,
                ListOp::Replace(UnitHandle::fixture(0x10), UnitHandle::fixture(0x20))
            ),
        ]
    );
    // a foreign new unit leaves the groups without joining them; an unbuilt wall becomes a site
    w.body_answers.insert("unbuilt_wall", [1].into());
    w.log.clear();
    w.arena.clone().edit(|sim_world| units_swapped(&mut w, PLAYER, &[(new_unit, foreign)], sim_world));
    {
        assert!(
            !w.inspect(|world, _| contains(world, active, new_unit))
                && !w.inspect(|world, _| contains(world, active, foreign))
        );
        assert!(!w.inspect(|world, _| contains(world, h3, foreign)));
    }
    assert!(w.log.contains(&format!("list {:?} {:?}", HeldUnits::Sites, ListOp::Add(UnitHandle::fixture(0x30)))));
}

#[test]
fn reset_releases_the_viewed_unit_after_registration() {
    use crate::units::player_body::*;
    let mut w = World::default();
    w.viewed = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0).raw_u64();
    w.refs.insert(0x10, 1);
    w.reset_groups(PLAYER);
    w.arena.clone().edit(|sim_world| clear_reset_groups(&mut w, PLAYER, sim_world));
    assert_eq!(w.hot_keys.len(), 20);
    assert_ne!(w.selections[0], w.selections[1]);
    assert_eq!(w.viewed, 0);
    assert_eq!(w.refs[&0x10], 0);
    let hot = "body set_hot_key ".to_owned();
    let ops: Vec<String> = bodies(&w.log).into_iter().filter(|l| !l.starts_with(&hot)).collect();
    let (a, s) = (w.selections[0], w.selections[1]);
    assert_eq!(
        ops,
        vec![
            format!("body set_active {:#x} 0 0", a.unwrap().to_raw()),
            format!("body set_selected {:#x} 0 0", s.unwrap().to_raw()),
            "body unit_dereference 0x10 0 0".to_owned(),
            "body set_viewed 0x0 0 0".to_owned(),
        ]
    );
}

#[test]
fn repair_pointers_answers_the_air_traffic_then_the_events() {
    use crate::units::player_body::*;
    let mut w = World::default();
    let active = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let selected = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.selections = [Some(active), Some(selected)];
    w.hot_keys = (0..20)
        .map(|i| Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), i + 1, sim_world))))
        .collect();
    let site = w.unit(UnitHandle::fixture(0x40), 9, ClassId::new(7), 0);
    w.u(site).has_tile_node = true;
    w.u(site).complex = Some(UnitHandle::fixture(0x40));
    w.player_lists.site_ids = vec![9, 77];
    w.body_answers.insert("atc_repair", [0, 0, 0, 3].into());
    w.body_answers.insert("events_repair", [7].into());
    w.player_lists.towns = [0x50, 0x60].map(|town| Some(TownHandle::fixture(town))).to_vec();
    w.body_answers.insert("town_patrol", [0, 1].into());
    // the player's id (PLAYER >> 8) is past 0: its towns come back as saved
    w.body_answers.insert("make_saved_towns", [1].into());
    let mut repair = begin_repair(PLAYER, SaveVersion::minor(0x100));
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Groups));
    w.arena.clone().edit(|sim_world| set_saved_group_in(&w, active, HotKeyLink::Slot(2), sim_world));
    assert_eq!(w.arena.clone().edit(|sim_world| repair.repair_groups(&mut w, sim_world)), 7);
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Done));
    assert_eq!(
        w.inspect(|world, _| saved_group_of(world, active)),
        HotKeyLink::Slot(2),
        "last air traffic failure skips active selection repair"
    );
    let b = bodies(&w.log);
    assert!(b.contains(&format!("list {:?} {:?}", HeldUnits::Sites, ListOp::Add(UnitHandle::fixture(0x40)))));
    // the second town (0x60) is asked first and refreshed; the first answered patrolled
    assert!(b.contains(&"body town_refresh 0x60 0 0".to_owned()));
    assert!(!b.contains(&"body town_refresh 0x50 0 0".to_owned()));
    // a newer save repairs the off-map records instead of rescanning the units
    assert!(w.log.contains(&"repair off map".to_string()));
    assert!(b.contains(&"body restore_town_techs".to_owned()));
    assert_eq!(b.last().unwrap(), &"body recount_heroes 0x0 0 0".to_owned());
}

#[test]
fn civ_blink_is_requested_before_site_repair_when_points_are_available() {
    use crate::units::player_body::*;
    let mut w = World::default();
    w.body_answers.insert("atc_repair", [0, 0, 0, 3].into());
    w.body_answers.insert("civ_points", [1].into());
    w.body_answers.insert("make_saved_towns", [1].into());
    let mut repair = begin_repair(PLAYER, SaveVersion::minor(0x100));
    assert!(matches!(
        w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)),
        crate::units::player_body::RepairCallback::Blink
    ));
    let b = bodies(&w.log);
    assert_eq!(b.last().unwrap(), &"body civ_points 0x0 0 0".to_owned());
    assert!(!b.contains(&"body recount_population 0x0 0 0".to_owned()));
    let active = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    let selected = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.selections = [Some(active), Some(selected)];
    w.hot_keys = (0..20)
        .map(|i| Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Saved, Some(PLAYER), i + 1, sim_world))))
        .collect();
    w.body_answers.insert("events_repair", [9].into());
    w.arena.clone().edit(|sim_world| set_saved_group_in(&w, active, HotKeyLink::Slot(2), sim_world));
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Groups));
    assert_eq!(w.arena.clone().edit(|sim_world| repair.repair_groups(&mut w, sim_world)), 9);
    assert!(matches!(w.arena.clone().edit(|sim_world| w.repair_links(&mut repair, sim_world)), RepairCallback::Done));
    assert_eq!(
        w.inspect(|world, _| saved_group_of(world, active)),
        HotKeyLink::Group(w.hot_keys[2].unwrap()),
        "blink success overrides air traffic failure"
    );
}

impl crate::units::player_body::MapRules for World {
    fn is_local(&mut self, _player: PlayerHandle) -> bool {
        self.log.push("body is_local 0x0 0 0".to_owned());
        self.answer("is_local") != 0
    }
    fn restrict_docks(&mut self, _player: PlayerHandle, dock: crate::units::player_body::Dock) -> bool {
        use crate::units::player_body::Dock;
        let name = match dock {
            Dock::Water => "waterless",
            Dock::Space => "not_space",
        };
        self.log.push(format!("body {name} 0x0 0 0"));
        if self.answer(name) == 0 {
            return false;
        }
        for tech in dock.technologies() {
            self.log.push(format!("body tech_allow 0x0 {} 0", tech.raw()));
        }
        true
    }
}

fn apply_map_restrictions(w: &mut World, player: PlayerHandle) -> impl Iterator<Item = Option<ClassId>> + '_ {
    let mut pass = crate::units::player_body::MapRestrictions::new(player);
    std::iter::from_fn(move || pass.apply(w).break_value())
}

#[test]
fn restrictions_resume_after_a_shortcut_changes_the_local_player() {
    let mut w = World::default();
    w.body_answers.insert("is_local", [1, 1, 0].into());
    let mut pass = crate::units::player_body::MapRestrictions::new(PLAYER);
    assert_eq!(pass.apply(&mut w).break_value(), Some(None));
    assert_eq!(pass.apply(&mut w).break_value(), Some(Some(ClassId::new(36))));
    assert!(pass.apply(&mut w).is_continue());
    assert!(pass.apply(&mut w).is_continue());
}

#[test]
fn a_waterless_map_forbids_the_water_techs_and_a_space_map_adds_the_hot_key() {
    let mut w = World::default();
    w.body_answers.insert("is_local", [1, 1].into());
    w.body_answers.insert("waterless", [1].into());
    assert_eq!(apply_map_restrictions(&mut w, PLAYER).collect::<Vec<_>>(), [None, Some(ClassId::new(728))]);
    let b = bodies(&w.log);
    assert_eq!(b[1], "body waterless 0x0 0 0".to_owned());
    for t in [2023, 10007, 3047, 1022] {
        assert!(b.contains(&format!("body tech_allow 0x0 {t} 0")));
    }
    // a space map (NOT_SPACE answered 0): the local player's Ctrl+D selects the space docks
    assert_eq!(b.last().unwrap(), &"body is_local 0x0 0 0".to_owned());
}

#[test]
fn both_docks_bind_in_order_and_remote_players_only_apply_tech_restrictions() {
    let mut w = World::default();
    w.body_answers.insert("is_local", [1, 1, 1].into());
    assert_eq!(
        apply_map_restrictions(&mut w, PLAYER).collect::<Vec<_>>(),
        [None, Some(ClassId::new(36)), Some(ClassId::new(728))]
    );
    w.log.clear();
    w.body_answers.insert("not_space", [1].into());
    assert_eq!(apply_map_restrictions(&mut w, PLAYER).count(), 0);
    let b = bodies(&w.log);
    for t in [15000, 15009, 1089, 15029] {
        assert!(b.contains(&format!("body tech_allow 0x0 {t} 0")));
    }
}

#[test]
fn the_camouflage_power_times_the_idle_units_of_its_set() {
    let sim_world = &mut crate::World::new();
    use crate::units::player_body::*;
    let mut w = World::default();
    w.body_answers.insert("has_camouflage", [1, 1].into());
    w.body_answers.insert("camouflage_set", [0x77, 0x77].into());
    // two units: 0x10 (complex 0x11, in the set, idle), 0x20 (no complex unit)
    w.body_answers.insert("next_unit", [0x10, 0x20, 0, 0x10, 0x20, 0].into());
    w.body_answers.insert("complex_of", [0x11, 0, 0x11, 0].into());
    w.body_answers.insert("set_has", [1, 1].into());
    w.body_answers.insert("command_type", [5000].into());
    w.body_answers.insert("world_long", [12].into());
    camouflage(&mut w, PLAYER, true, sim_world);
    assert!(w.log.contains(&"body set_camouflage_timer 0x11 12 0".to_owned()));
    w.log.clear();
    camouflage(&mut w, PLAYER, false, sim_world);
    let b = bodies(&w.log);
    let n = b.iter().position(|l| l.starts_with("body cloakable_off ")).unwrap();
    assert_eq!(
        b[n..n + 4],
        [
            "body cloakable_off 0x11 0 0".to_owned(),
            "body cloaked_off 0x11 0 0".to_owned(),
            "body set_camouflage_timer 0x11 0 0".to_owned(),
            "body clear_u32c 0x11 0 0".to_owned(),
        ]
    );
    // without the power nothing is asked past it
    w.log.clear();
    camouflage(&mut w, PLAYER, true, sim_world);
    assert_eq!(bodies(&w.log).len(), 1);
}
