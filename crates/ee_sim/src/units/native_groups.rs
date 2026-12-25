//! Restore the network selection and the numbered groups from the player's
//! stream. Running order groups belong to the later world section.
use super::NativeGroup;
use crate::{
    formations::units::{replace_group_in, FormationSource},
    ids::PlayerId,
    units::{
        group_obj::{AddedMember, GroupRecords, MemberSource},
        player::PlayerEdit,
        player_objects::EE_UNITS_PLAYER_HOT_KEY_GROUPS,
        player_units::player_unit_in,
        unit_load::finish_hit_points,
    },
    world::group::{GroupKind, HotKeyLink},
    World,
};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(not(test))]
impl super::NativePlayerState {
    pub(super) fn stage_groups(&self, world: &mut World) -> Result<(), &'static str> {
        install(world, self.staged.player.player, &self.selection, self.selected_slot, &self.groups)
    }

    pub(super) fn copy_selection(&self, world: &mut World) -> Result<(), &'static str> {
        copy_selection(world, self.staged.player.player)
    }
}

/// Live RepairPointers requeues already-paid improvements and copies the
/// active selection only after the player's event pass. The local selection
/// keeps its own formation.
fn copy_selection(world: &mut World, seat: PlayerId) -> Result<(), &'static str> {
    let player = world.player_key(seat).ok_or("missing native selection player")?;
    let selected = world.selection_pair(player).selected;
    if selected.and_then(|id| world.groups().get(id)).is_none_or(|g| !g.units.is_empty()) {
        return Err("expected empty native local selection");
    }
    let mut copy = PlayerEdit { world, player }.repair_selection().ok_or("missing native selection")?;
    if copy.advance(world).is_some() {
        return Err("unexpected native selection release");
    }
    Ok(())
}

fn install(
    world: &mut World,
    seat: PlayerId,
    selection: &NativeGroup,
    selected_slot: Option<usize>,
    hotkeys: &[NativeGroup; EE_UNITS_PLAYER_HOT_KEY_GROUPS],
) -> Result<(), &'static str> {
    let player = world.player(seat).ok_or("missing native selection player")?;
    let active = player.objects.active_group.ok_or("missing native player group")?;
    let keys = player.objects.groups;
    let remembered = match selected_slot {
        None => HotKeyLink::None,
        Some(i) => {
            HotKeyLink::Group(keys.get(i).ok_or("invalid native hotkey index")?.ok_or("missing native player group")?)
        }
    };
    let mut retained = BTreeMap::new();
    let mut plans = Vec::new();
    let groups = std::iter::once((Some(active), selection)).chain(keys.into_iter().zip(hotkeys));
    for (index, (handle, saved)) in groups.enumerate() {
        let handle = handle.ok_or("missing native player group")?;
        let kind = if index == 0 { GroupKind::Selected } else { GroupKind::Saved };
        let group = world.groups().get(handle).ok_or("missing native player group")?;
        if group.player != Some(player.handle())
            || group.kind != kind
            || group.index != index as i32
            || !group.units.is_empty()
            || !group.type_counts.is_empty()
        {
            return Err("invalid native player group");
        }
        let mut members = Vec::new();
        let mut seen = BTreeSet::new();
        let mut selected = BTreeSet::new();
        for &id in &saved.members {
            let owner = id.player().ok_or("invalid native group member")?;
            if !seen.insert(id) || (kind == GroupKind::Saved && owner != seat) {
                return Err("invalid native group membership");
            }
            let unit = world
                .player_key(owner)
                .and_then(|owner| player_unit_in(world, owner, id.raw()))
                .ok_or("missing native group member")?;
            if unit.rts.player != Some(owner) || world.units().get_by_saved(id).and_then(|u| u.key()) != unit.key() {
                return Err("mismatched native group owner");
            }
            // The live loader follows complex_unit and skips an absent link.
            let Some(key) = unit.unit.complex_unit else { continue };
            let target = world.units().get(key).ok_or("missing native complex member")?;
            if !target.is_complex_alloc() || target.rts.player != Some(owner) {
                return Err("invalid native complex member");
            }
            if kind == GroupKind::Selected && !selected.insert(key) {
                continue;
            }
            let unit_handle = target.key().ok_or("unregistered native complex member")?;
            let mut member = world.snapshot(unit_handle);
            if kind == GroupKind::Saved {
                // Load still holds a fraction until the later FinishLoad.
                let mut fields = target.unit;
                let stats = world.upgrade(fields.stats).ok_or("missing native group stats")?;
                if !f32::from_bits(fields.hit_points as u32).is_finite() {
                    return Err("invalid native member health");
                }
                finish_hit_points(&mut fields, stats.fields.max_hit_points);
                member.hit_points = i64::from(fields.hit_points);
            }
            match MemberSource::Unit(unit_handle).prepare_resolved(world, world, handle, unit_handle, member) {
                Ok(add) => {
                    // The local copy will retain each active member once more.
                    let count = retained.entry(key).or_insert(0u32);
                    *count += if index == 0 { 2 } else { 1 };
                    if world.units().holders(key).unwrap().checked_add(*count).is_none() {
                        return Err("native group holder overflow");
                    }
                    members.push(add);
                }
                Err(AddedMember::Done) => {}
                Err(_) => return Err("unsupported native membership callback"),
            }
        }
        plans.push((handle, saved.formation, members));
    }
    for (group, formation, members) in plans {
        if let Some(kind) = formation {
            replace_group_in(world, group, FormationSource::New(kind));
        }
        for member in members {
            // Button notices have no consumer during private staging.
            match member.publish(world, group) {
                AddedMember::Done | AddedMember::Saved(..) => {}
                _ => return Err("unexpected native selection callback"),
            }
        }
    }
    world.groups_mut().get_mut(active).unwrap().saved_group = remembered;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formations::FormationKind;
    use crate::unit_ids::UnitKinds;
    use crate::units::group_obj as go;
    use crate::{
        formations::units::formation_fields_in,
        ids::{ClassId, SavedUnitId},
        units::kinds::ObjectKind,
        world::{Player, Unit, UnitClass, UnitClassUpgrade},
    };

    fn register(world: &mut World, seat: PlayerId, number: u32, hp: f32) -> SavedUnitId {
        let id = SavedUnitId::from_parts(seat, number);
        let mut unit = Box::new(Unit::new(true));
        let class = ClassId::new(2);
        let mut stats = UnitClassUpgrade::new(Some(class));
        stats.fields.max_hit_points = 50;
        unit.unit.stats = Some(world.register_upgrade(stats));
        unit.rts.unit_id = id.raw();
        unit.rts.is_valid = true;
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.rts.player = Some(seat);
        unit.unit.unit_class = Some(class);
        unit.unit.hit_points = hp.to_bits() as i32;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        world.units_mut().register_saved_id(id, key);
        let bucket = &mut world.player_mut(seat).unwrap().buckets[number as usize];
        bucket.first = Some(handle);
        bucket.count = 1;
        id
    }

    #[test]
    fn native_running_and_pending_groups_keep_slot_member_and_path_order_without_a_header() {
        let mut world = World::new();
        world.set_standalone_rate(16, 1.);
        world.install_map(Box::new(crate::world::Map::new(1.)));
        let seat = PlayerId::new(1).unwrap();
        world.set_player(seat, Box::new(Player::new()));
        world.initialize_player_groups(seat);
        let [a, b] = [1, 2].map(|number| register(&mut world, seat, number, 1.));
        let [first, second] = [a, b].map(|id| world.units().get_by_saved(id).unwrap().key().unwrap());
        let mut path = go::SavedRequest { key: 17, ..Default::default() };
        path.request.r.id = 42;
        path.request.r.done = false;
        let running = go::SavedGroup {
            units: vec![(b.raw() as i32, true), (a.raw() as i32, false)],
            requests: vec![path],
            ..Default::default()
        };
        let pending = go::SavedGroup { units: vec![(a.raw() as i32, true)], ..Default::default() };
        let mut groups = go::GroupRestore::new(vec![vec![], vec![], vec![running], vec![pending]]);
        assert!(groups.advance(&mut world).is_none());
        let player = world.player_key(seat).unwrap();
        let running = world.player_groups(player, go::GroupList::Running)[0];
        let pending = world.player_groups(player, go::GroupList::Pending)[0];
        assert_eq!(world.groups().get(running).unwrap().units, [second, first]);
        assert_eq!(world.groups().get(pending).unwrap().units, [first]);
        assert_eq!(world.snapshot(first).active_group, Some(pending));
        assert_eq!(world.snapshot(second).active_group, Some(running));
        use crate::astar::request;
        assert!(
            matches!(request::begin_resolve(&mut world).remove(&42),Some(request::Attach::Group{group,key:17}) if group == running)
        );
    }

    #[test]
    fn native_group_links_retain_both_selections_and_apply_hotkey_health_filter() {
        let mut world = World::new();
        let seat = PlayerId::new(1).unwrap();
        let other = PlayerId::new(2).unwrap();
        let mut class = UnitClass::new();
        class.fields.unit_type = ClassId::new(2);
        class.fields.kind_flags = UnitKinds::PRIEST;
        world.unit_classes_mut().insert(ClassId::new(2), class);
        for owner in [seat, other] {
            world.set_player(owner, Box::new(Player::new()));
            world.initialize_player_groups(owner);
        }
        let slots = world.player_group_slots(world.player_key(seat));
        let own = register(&mut world, seat, 1, 0.001);
        let zero = register(&mut world, seat, 2, 0.);
        let foreign = register(&mut world, other, 1, 1.);
        let key = world.units().id_by_saved(own).unwrap();
        let ids = [foreign, own, zero];
        let handles = ids.map(|id| world.units().get_by_saved(id).unwrap().key().unwrap());
        let selection = NativeGroup { formation: Some(FormationKind::StaggeredLine), members: ids.to_vec() };
        let mut hotkeys = std::array::from_fn(|_| NativeGroup { formation: None, members: vec![] });
        hotkeys[19] = NativeGroup { formation: Some(FormationKind::ShallowWedge), members: vec![foreign] };
        assert!(install(&mut world, seat, &selection, Some(19), &hotkeys).is_err());
        hotkeys[19].members = vec![own, own];
        assert!(install(&mut world, seat, &selection, Some(19), &hotkeys).is_err());
        assert_eq!(world.units().holders(key), Some(1));
        assert!(world.groups().get(slots.active.unwrap()).unwrap().units.is_empty());
        hotkeys[19].members = vec![zero, own];
        install(&mut world, seat, &selection, Some(19), &hotkeys).unwrap();
        assert_eq!(world.units().holders(key), Some(3));
        assert_eq!(world.units().get(key).unwrap().unit.hit_points, 0.001f32.to_bits() as i32);
        assert!(world.groups().get(slots.selected.unwrap()).unwrap().units.is_empty());
        world
            .player_mut(seat)
            .unwrap()
            .fields
            .queued
            .map
            .insert(crate::ids::ClassId::new(5), (0., vec![crate::game_ids::EEImprovementKind::kImprovementAttack]));
        copy_selection(&mut world, seat).unwrap();
        assert!(world.player(seat).unwrap().fields.queued.map.is_empty());
        assert_eq!(world.units().holders(key), Some(4));
        let hotkey = world.groups().get(slots.hot_keys[19].unwrap()).unwrap();
        assert_eq!(hotkey.units, [handles[1]]);
        assert_eq!(formation_fields_in(&world, hotkey.formation).kind, FormationKind::ShallowWedge);
        for (raw, kind) in [(slots.active, FormationKind::StaggeredLine), (slots.selected, FormationKind::ShortLine)] {
            let group = world.groups().get(raw.unwrap()).unwrap();
            assert_eq!(group.units, handles);
            assert_eq!(group.saved_group, HotKeyLink::Group(slots.hot_keys[19].unwrap()));
            assert_eq!(group.type_counts[&ClassId::new(2)], 3);
            assert_eq!(group.kind_flags, UnitKinds::PRIEST);
            assert!(group.needs_sort);
            assert_eq!(formation_fields_in(&world, group.formation).kind, kind);
        }
        assert!(copy_selection(&mut world, seat).is_err());
        assert_eq!(world.units().holders(key), Some(4));
    }
}
