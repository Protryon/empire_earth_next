//! The player's selection.

use super::*;

impl crate::units::selection::SelectionRecords for World {
    fn selection_candidate(&self, unit: impl UnitHandleKey) -> Option<GroupUnit> {
        Some(self.snapshot(unit))
    }
    fn has_doppelganger(&self, _player: PlayerHandle, unit: UnitHandle) -> bool {
        self.hidden == Some(unit.raw_u64())
    }
    fn sees_all(&self, _player: impl PlayerKey) -> bool {
        self.sees_all
    }
}

impl crate::units::selection::SelectionHost for World {
    fn edit_members(
        &mut self,
        player: PlayerHandle,
        requests: crate::units::selection::SelectionMembers<'_>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use crate::units::selection::{MemberChange, SelectionMembers};
        let picked: Vec<u32>;
        let requests = match requests {
            SelectionMembers::Pick { group, ids } => {
                picked = ids.iter().copied().filter(|i| i % 2 == 1).collect();
                SelectionMembers::Pick { group, ids: &picked }
            }
            other => other,
        };
        let mut last = None;
        for i in 0..requests.count() {
            match (|world: &crate::World, records: &World| requests.resolve(i, world, records, player))(sim_world, self)
            {
                Some(MemberChange::Add(group, unit)) => {
                    last = unit;
                    if let Some(unit) = unit {
                        add(self, group, unit, sim_world);
                    }
                }
                Some(MemberChange::Remove(group, unit)) => remove_unit(self, group, unit, sim_world),
                None => (),
            }
        }
        last
    }
    fn replace_view(
        &mut self,
        player: PlayerHandle,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<GroupId> {
        let group = self.selection_pair(player).active;
        if self.viewed != 0 {
            self.log.push(format!("body unit_dereference {:#x} 0 0", self.viewed));
            self.dereference_unit(UnitHandle::from_u64(self.viewed).unwrap(), sim_world);
            self.log.push(format!("body set_viewed {:#x} 0 0", UnitHandle::opt_u64(unit)));
        }
        self.viewed = UnitHandle::opt_u64(unit);
        if let Some(unit) = unit {
            self.reference_unit(unit, sim_world);
        }
        group
    }
    fn play_sound(
        &mut self,
        player: PlayerHandle,
        speaker: crate::units::selection::Speaker,
        cue: crate::units::selection::Sound,
        sim_world: &mut crate::World,
    ) {
        if cue == crate::units::selection::Sound::Acknowledgement {
            let (change, now) = (|world: &crate::World, records: &World| {
                (
                    change_time_of(world, records.selection_pair(player).active.unwrap()),
                    world.shared.clock.presentation_ms(),
                )
            })(sim_world, self);
            if !crate::units::selection::acknowledgement_due(self.acks, change, now, 5) {
                return;
            }
            self.acks = (change, now as i32);
        }
        let unit = (|world: &crate::World, _: &World| speaker.resolve(world))(sim_world, self);
        self.log.push(format!("sound {cue:?} {:#x}", UnitHandle::opt_u64(unit)));
    }
}

#[test]
fn foreign_units_require_visibility_and_ignore_a_missing_deselection_id() {
    let sim_world = &mut crate::World::new();
    use crate::units::selection as sel;
    let mut w = World::default();
    let foreign = w.unit(UnitHandle::fixture(0x40), 4, ClassId::new(7), 0);
    w.u(foreign).player = Some(OTHER_PLAYER);
    w.hidden = Some(foreign.raw_u64());
    w.selections = [
        Some(new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world)),
        Some(new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world)),
    ];
    sel::select_unit(&mut w, PLAYER, 4, true, false, sim_world);
    assert_eq!(w.viewed, 0);
    w.sees_all = true;
    sel::select_unit(&mut w, PLAYER, 4, true, false, sim_world);
    assert_eq!(w.viewed, foreign.raw_u64());
    assert_eq!(w.refs(foreign), 1);
    sel::remove_unit_from_selected(&mut w, PLAYER, 99, sim_world);
    assert_eq!(w.viewed, foreign.raw_u64());
    sel::remove_unit_from_selected(&mut w, PLAYER, 4, sim_world);
    assert_eq!(w.refs(foreign), 0);
    assert_eq!(w.viewed, 0);
}

#[test]
fn a_missing_add_preserves_the_view_but_a_missing_replacement_clears_it() {
    let sim_world = &mut crate::World::new();
    use crate::units::selection as sel;
    let mut w = World::default();
    let foreign = w.unit(UnitHandle::fixture(0x40), 4, ClassId::new(7), 0);
    w.u(foreign).player = Some(OTHER_PLAYER);
    w.selections[0] = Some(new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    sel::select_unit(&mut w, PLAYER, 4, true, false, sim_world);
    assert_eq!(w.viewed, foreign.raw_u64());
    sel::add_unit_to_selected(&mut w, PLAYER, 99, true, sim_world);
    assert_eq!((w.viewed, w.refs(foreign)), (foreign.raw_u64(), 1));
    sel::select_unit(&mut w, PLAYER, 99, true, true, sim_world);
    assert_eq!((w.viewed, w.refs(foreign)), (0, 0));
}

#[test]
fn a_resource_can_still_be_viewed_after_its_hit_points_run_out() {
    let sim_world = &mut crate::World::new();
    use crate::units::selection as sel;
    let mut w = World::default();
    let resource = w.unit(UnitHandle::fixture(0x40), 4, ClassId::new(7), 0);
    w.u(resource).player = Some(OTHER_PLAYER);
    w.u(resource).hit_points = 0;
    w.u(resource).resource_amount = 5;
    w.selections[0] = Some(new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.hidden = Some(resource.raw_u64());
    sel::select_unit(&mut w, PLAYER, 4, true, false, sim_world);
    assert_eq!(w.viewed, 0);
    w.hidden = None;
    sel::select_unit(&mut w, PLAYER, 4, true, false, sim_world);
    assert_eq!((w.viewed, w.refs(resource)), (resource.raw_u64(), 1));
    w.u(resource).unit_type = ClassId::new(0x2a);
    sel::select_unit(&mut w, PLAYER, 4, true, false, sim_world);
    assert_eq!((w.viewed, w.refs(resource)), (0, 0));
}

#[test]
fn an_empty_group_does_not_consume_the_acknowledgement_delay() {
    fn acknowledge(w: &mut World, group: crate::ids::GroupId, sim_world: &mut crate::World) {
        let speaker = sel::acknowledgement_member(w.arena.as_ref(), group, |_, speaker| speaker, sim_world);
        if let Some(speaker) = speaker {
            speaker.play(w, PLAYER, sim_world);
        }
    }

    use crate::units::selection as sel;
    let mut w = World::default();
    let unit = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.selections[0] = Some(group);
    w.arena.clone().edit(|sim_world| acknowledge(&mut w, group, sim_world));
    assert!(w.log.is_empty());
    w.arena.clone().edit(|sim_world| add(&mut w, group, unit, sim_world));
    w.log.clear();
    w.inspect(|world, _| world.shared.clock.set_presentation_ms(42));
    w.arena.clone().edit(|world| world.restore_gameplay_seed(42));
    w.arena.clone().edit(|sim_world| acknowledge(&mut w, group, sim_world));
    w.arena.clone().edit(|sim_world| acknowledge(&mut w, group, sim_world));
    let mut expected = ee_base::random::URandom::new(42);
    expected.generate();
    expected.generate();
    assert_eq!(w.inspect(|world, _| world.gameplay_seed()), expected.seed);
    assert_eq!(w.log, ["sound Acknowledgement 0x10"]);
}

#[test]
fn group_acknowledgement_cancels_when_a_draw_observer_replaces_the_world() {
    let mut w = World::default();
    let unit = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.arena.clone().edit(|sim_world| add(&mut w, group, unit, sim_world));
    let owner = w.arena;
    owner.0.lock().unwrap().observe_draws(|_, world| *world = crate::World::new());
    assert!((owner.as_ref() as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| crate::units::selection::acknowledgement_member(
            owner.as_ref(),
            group,
            |_, _| (),
            sim_world
        ))
        .is_none());
}

#[test]
fn batch_selection_rechecks_duplicates_and_plays_only_the_last_addition() {
    use crate::units::selection as sel;
    let mut w = World::default();
    let unit = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    w.u(unit).built = true;
    let path = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(0xdf), 0);
    w.u(path).built = true;
    let group = w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world));
    w.selections[0] = Some(group);
    w.arena.clone().edit(|sim_world| sel::add_units(&mut w, PLAYER, &[1, 1, 2, 99], false, sim_world));
    assert_eq!(w.inspect(|world, _| units(world, group)), UnitHandle::known([unit.raw_u64()]));
    assert_eq!(w.log.last().unwrap(), "sound Selection 0x10");
    w.arena.clone().edit(|sim_world| sel::add_units(&mut w, PLAYER, &[1, 1, 1], true, sim_world));
    assert!(w.inspect(|world, _| units(world, group)).is_empty());
    assert_eq!(w.refs(unit), 0);
    assert_eq!(w.log.last().unwrap(), "sound Selection 0x10");
}

#[test]
fn the_selection_members_select_view_toggle_and_acknowledge() {
    use crate::units::selection as sel;
    let mut w = World::default();
    let a = w.unit(UnitHandle::fixture(0x10), 1, ClassId::new(7), 0);
    let b = w.unit(UnitHandle::fixture(0x20), 2, ClassId::new(7), 0);
    let c = w.unit(UnitHandle::fixture(0x30), 3, ClassId::new(7), 0);
    for u in [a, b, c] {
        w.u(u).has_tile_node = true;
        w.u(u).built = true;
    }
    let foreign = w.unit(UnitHandle::fixture(0x40), 4, ClassId::new(7), 0);
    w.u(foreign).player = Some(OTHER_PLAYER);
    w.selections = [
        Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world))),
        Some(w.arena.clone().edit(|sim_world| new(&mut w, GroupKind::Selected, Some(PLAYER), 0, sim_world))),
    ];
    let g = w.selections[0].expect("group key");
    {
        // the pick keeps the odd ids; the last plays its sound
        w.arena.clone().edit(|sim_world| sel::select_units(&mut w, PLAYER, &[1, 2, 3], sim_world));
        assert_eq!(w.inspect(|world, _| units(world, g)), [a, c]);
        assert_eq!(w.log.last().unwrap(), &format!("sound Selection {c:#x}"));
        // Neither a missing ID nor a foreign bucket entry can join this selection.
        w.u(foreign).built = true;
        w.arena.clone().edit(|sim_world| sel::add_units(&mut w, PLAYER, &[4, 999], false, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, g)), [a, c]);
        // toggling removes the selected ones and adds the others
        w.arena.clone().edit(|sim_world| sel::add_units(&mut w, PLAYER, &[1, 2], true, sim_world));
        assert_eq!(w.inspect(|world, _| units(world, g)), [c, b]);
        // a foreign unit is refused while own units are selected, and only viewed when none are
        assert!(!w.arena.clone().edit(|sim_world| sel::try_select_unit(&mut w, PLAYER, foreign, true, sim_world)));
        w.arena.clone().edit(|sim_world| clear(&mut w, g, sim_world));
        assert!(w.arena.clone().edit(|sim_world| sel::try_select_unit(&mut w, PLAYER, foreign, true, sim_world)));
        assert_eq!(w.viewed, foreign.raw_u64());
        assert_eq!(w.refs(foreign), 1);
        // selecting own units again drops the viewed one
        w.arena.clone().edit(|sim_world| sel::select_unit(&mut w, PLAYER, 1, true, true, sim_world));
        assert_eq!(w.viewed, 0);
        assert_eq!(w.refs(foreign), 0);
        assert_eq!(w.inspect(|world, _| units(world, g)), [a]);
        // a new selection for another player's unit
        w.arena.clone().edit(|sim_world| sel::add_unit_to_selected(&mut w, PLAYER, 4, true, sim_world));
        assert!(w.inspect(|world, _| units(world, g)).is_empty());
        assert_eq!(w.viewed, foreign.raw_u64());
        w.arena.clone().edit(|sim_world| sel::deselect_unit(&mut w, PLAYER, Some(foreign), sim_world));
        assert_eq!(w.viewed, 0);
        // a unit that is gone also closes an open view
        w.viewed = foreign.raw_u64();
        w.arena.clone().edit(|sim_world| sel::deselect_unit(&mut w, PLAYER, None, sim_world));
        assert_eq!(w.viewed, 0);
        // the acknowledgement: once per delay for the same selection
        w.log.clear();
        let change = w.inspect(|world, _| change_time_of(world, g));
        w.inspect(|world, _| world.shared.clock.set_presentation_ms(42));
        w.acks = (change, 42);
        w.arena.clone().edit(|sim_world| sel::play_acknowledgement(&mut w, PLAYER, a, sim_world));
        assert!(w.log.is_empty(), "within the delay");
        w.acks = (change - 1, 0);
        w.arena.clone().edit(|sim_world| sel::play_acknowledgement(&mut w, PLAYER, a, sim_world));
        assert_eq!(w.log, vec![format!("sound Acknowledgement {a:#x}")]);
        assert_eq!(w.acks, (change, 42));
        // Equal to the delay is still suppressed across a clock rollover.
        w.acks = (change, -3);
        w.inspect(|world, _| world.shared.clock.set_presentation_ms(2));
        w.arena.clone().edit(|sim_world| sel::play_acknowledgement(&mut w, PLAYER, a, sim_world));
        assert_eq!(w.acks, (change, -3));
        assert_eq!(w.log.len(), 1);
        w.inspect(|world, _| world.shared.clock.set_presentation_ms(3));
        w.arena.clone().edit(|sim_world| sel::play_acknowledgement(&mut w, PLAYER, a, sim_world));
        assert_eq!(w.acks, (change, 3));
        assert_eq!(w.log.len(), 2);
        for s in w.selections {
            w.arena.clone().edit(|sim_world| dereference(&mut w, s.expect("group key"), sim_world));
        }
    }
}

#[test]
fn a_unit_type_only_change_does_not_refresh_members() {
    use crate::units::selection::{UpgradeBatch, UpgradeValues};
    let w = World::default();
    let before = UpgradeValues { unit_type: ClassId::new(4), ..Default::default() };
    let after = UpgradeValues { unit_type: ClassId::new(7), ..before };
    assert!(UpgradeBatch::prepare(&w, PLAYER, before, after).is_none());
    assert!(UpgradeBatch::prepare(&w, PLAYER, before, UpgradeValues { area_effect: AreaEffectId::new(1), ..after })
        .is_some());
}

#[test]
fn the_player_group_lists_keep_the_vectors_order() {
    use crate::units::group_obj::EeUnitsPlayerGroups;
    let mut l = EeUnitsPlayerGroups::default();
    l.pending.extend([GroupId::from_parts(0x10, 1), GroupId::from_parts(0x20, 1)]);
    l.running.push(GroupId::from_parts(0x30, 1));
    l.start_pending();
    assert_eq!(l.running, [GroupId::from_parts(0x30, 1), GroupId::from_parts(0x10, 1), GroupId::from_parts(0x20, 1)]);
    assert_eq!(l.pending, [GroupId::from_parts(0x10, 1), GroupId::from_parts(0x20, 1)]);
    l.running.push(GroupId::from_parts(0x10, 1));
    l.erase_first(GroupList::Running, GroupId::from_parts(0x10, 1));
    assert_eq!(l.running, [GroupId::from_parts(0x30, 1), GroupId::from_parts(0x20, 1), GroupId::from_parts(0x10, 1)]);
    l.erase_first(GroupList::Running, GroupId::from_parts(0x99, 1));
    assert_eq!(l.running.len(), 3);
    l.get_mut(GroupList::Finished).push(GroupId::from_parts(0x40, 1));
    assert_eq!(l.finished.first(), Some(&GroupId::from_parts(0x40, 1)));
    assert_eq!(l.finished.get(1), None);
    l.pending.clear();
    assert!(l.pending.is_empty());
    assert_eq!(l.running, [GroupId::from_parts(0x30, 1), GroupId::from_parts(0x20, 1), GroupId::from_parts(0x10, 1)]);
}
