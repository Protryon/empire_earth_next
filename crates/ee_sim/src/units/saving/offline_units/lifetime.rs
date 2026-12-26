//! A detached tile lookup does not make a retained unit a spatial member.
//! A unit, activity list, terrain image or turn effect must hold its ID.
use super::{worker, EEUnitCategory, ResourceType, Row, SavedUnitId, UnitArchive, World};
use ee_base::fs::{FsFile, FsWrite, MemoryBuffer};
use std::collections::{BTreeMap, BTreeSet};

type Rows = BTreeMap<SavedUnitId, Row>;

/// Optional sparse lists in the order their headers wrap the older format.
/// Each list follows its inner payload and is sorted by saved unit ID.
#[derive(Clone, Copy)]
pub(super) enum Mark {
    /// Dead on the native roster, with a last tile but no deletion request.
    GhostTile,
    Dying,
    /// Deletion already ran, but an activity or resource link still holds the ID.
    Retired,
}

impl Mark {
    fn tag(self) -> u32 {
        u32::from_le_bytes(*match self {
            Self::GhostTile => b"EUGT",
            Self::Dying => b"EUDY",
            Self::Retired => b"EEUX",
        })
    }

    fn ids(self, rows: &Rows) -> impl Iterator<Item = SavedUnitId> + '_ {
        rows.iter().filter_map(move |(&id, row)| {
            let marked = match self {
                Self::GhostTile => row.ghost_tile,
                Self::Dying => row.dying,
                Self::Retired => row.retired,
            };
            marked.then_some(id)
        })
    }

    pub(super) fn header(self, rows: &Rows, file: &mut MemoryBuffer) -> Result<u32, &'static str> {
        let count = self.ids(rows).count() as u32; // bounded by the checked row count
        if count > 0 {
            file.write_u32(self.tag()).map_err(|_| "cannot write unit list header")?;
        }
        Ok(count)
    }

    pub(super) fn write(self, rows: &Rows, count: u32, file: &mut MemoryBuffer) -> Result<(), &'static str> {
        if count > 0 {
            file.write_u32(count).map_err(|_| "cannot write unit list length")?;
            for id in self.ids(rows) {
                file.write_u32(id.raw()).map_err(|_| "cannot write marked unit")?;
            }
        }
        Ok(())
    }

    pub(super) fn prefix(self, first: u32, file: &mut MemoryBuffer) -> Result<(bool, u32), &'static str> {
        if first == self.tag() {
            Ok((true, file.read_u32().map_err(|_| "missing unit list payload")?))
        } else {
            Ok((false, first))
        }
    }

    pub(super) fn read(self, rows: &mut Rows, file: &mut MemoryBuffer) -> Result<(), &'static str> {
        let count = file.read_u32().map_err(|_| "missing unit list length")? as usize;
        if count == 0 || count > rows.len() {
            return Err("invalid unit list length");
        }
        let mut last = None;
        for _ in 0..count {
            let id = SavedUnitId::new(file.read_u32().map_err(|_| "missing marked unit")?);
            if last.is_some_and(|prior| prior >= id) {
                return Err("unordered unit list");
            }
            let row = rows.get_mut(&id);
            match self {
                Self::Dying => row.ok_or("unknown dying unit")?.dying = true,
                Self::Retired => row.ok_or("unknown retired unit")?.retired = true,
                Self::GhostTile => {
                    let row = row.ok_or("unknown ghost tile ID")?;
                    if !row.is_ghost() || row.retired {
                        return Err("invalid ghost tile ID");
                    }
                    row.ghost_tile = true;
                }
            }
            last = Some(id);
        }
        Ok(())
    }
}

/// Removed units with a final motion record. A fallen fighter needs a
/// victim. A gathering order or an old map image can retain the others.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Remains {
    Food,
    Fighter,
    Citizen,
    Building,
    Bird,
}

impl Row {
    fn retired_off_map(&self) -> bool {
        self.retired && self.tile == [crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP; 2]
    }

    fn remains(&self) -> Option<Remains> {
        use EEUnitCategory::*;
        if !self.retired || self.amount != 0 || self.hit_points > 0 {
            return None;
        }
        let idle = self.idle.as_ref()?;
        if idle.status.ghost || !idle.worker.as_deref().is_some_and(worker::Worker::dead) {
            return None;
        }
        let resource = ResourceType::from_saved(self.resource);
        let category = self.binding.class.as_ref()?.category;
        // Fish and hunted land animals can fall below zero health.
        if resource == ResourceType::FOOD && matches!(category, kUnitCategoryLand | kUnitCategoryNaval) {
            return Some(Remains::Food);
        }
        if self.hit_points != 0 {
            return None;
        }
        match category {
            kUnitCategoryLand if resource == ResourceType::NONE && idle.retired_from_combat() => Some(Remains::Fighter),
            // Surface warships can retain the commandable flag until their
            // victim releases its last-attacker handle.
            kUnitCategoryNaval if resource == ResourceType::NONE && idle.retired_paid_unit() => Some(Remains::Fighter),
            // A dead worker keeps the resource type of its last load.
            kUnitCategoryLandCitizen
                if (idle.retired_from_combat()
                    || (self.dying && self.retired_off_map() && idle.retired_paid_unit()))
                    && (resource == ResourceType::NONE || ResourceType::STOCKED.contains(&resource)) =>
            {
                Some(Remains::Citizen)
            }
            // Fishing boats keep their citizen bit and ship motion. They
            // only collect food, and must have emptied the final load.
            kUnitCategoryNavalCitizen
                if idle.retired_from_combat()
                    && idle.retired_paid_unit()
                    && matches!(resource, ResourceType::NONE | ResourceType::FOOD) =>
            {
                Some(Remains::Citizen)
            }
            kUnitCategoryBuilding
                if idle.retired_building()
                    && matches!(resource, ResourceType::NONE | ResourceType::ANY | ResourceType::FOOD) =>
            {
                Some(Remains::Building)
            }
            kUnitCategoryAirAnimal if resource == ResourceType::NONE => Some(Remains::Bird),
            _ => None,
        }
    }

    pub(super) fn can_be_dying(&self) -> bool {
        // A holder can keep a removed arena entry in Dying. The ghost
        // validation also checks its tile, registration and incoming links.
        if self.is_ghost() {
            self.remains().is_some()
        } else {
            self.valid && self.idle.is_some() && self.binding.registered
        }
    }

    pub(super) fn valid_movement_class(&self) -> bool {
        let Some(movement) = self.idle.as_ref().and_then(|cx| cx.worker.as_deref()) else { return true };
        let Some(class) = &self.binding.class else { return false };
        if self.remains().is_some() {
            return movement.dead_motion(class.kind, class.category);
        }
        // A building clears its resources on entry to this countdown.
        // An unfinished foundation can reach it before the final removal.
        if class.category == EEUnitCategory::kUnitCategoryBuilding
            && movement.resources_rotting()
            && (self.amount != 0 || self.hit_points > 0)
        {
            return false;
        }
        movement.accepts_class(class.kind, class.category)
    }
}

impl UnitArchive {
    pub(super) fn check_detached_tiles(&self, world: &World) -> Result<(), &'static str> {
        for row in self.rows.values().filter(|row| row.ghost_tile || (row.retired && !row.retired_off_map())) {
            let [x, y] = row.tile;
            world.map().and_then(|m| m.tile(x.into(), y.into())).ok_or("missing retired unit tile")?;
        }
        Ok(())
    }

    pub(in super::super) fn validate_ghosts(
        &self,
        sources: impl IntoIterator<Item = SavedUnitId>,
    ) -> Result<(), &'static str> {
        let mut ghosts = BTreeSet::new();
        let mut fallen = BTreeSet::new();
        let mut passengers = BTreeSet::new();
        for (&id, row) in self.rows.iter().filter(|(_, row)| row.is_ghost()) {
            let b = &row.binding;
            if self.player.is_some()
                || row.valid
                || row.node_freed
                || b.indexed
                || b.stored
                || b.registered
                || b.first
                || b.last
                || b.next.is_some()
                || b.previous.is_some()
                || row.last_attacker().is_some()
            {
                return Err("invalid retained ghost");
            }
            if row.ghost_tile && (row.retired || row.tile.iter().any(|&v| u16::try_from(v).is_err())) {
                return Err("invalid ghost tile");
            }
            if row.retired {
                use crate::unit_ids::EEUnitCategory::{
                    kUnitCategoryAmbient, kUnitCategoryBomb, kUnitCategoryProjectile, kUnitCategoryResource,
                };
                let category = b.class.as_ref().ok_or("classless retired unit")?.category;
                // A dying worker can be off the map when it is removed.
                // Only the complete sentinel pair denotes an absent tile.
                if row.retired_off_map()
                    && category == EEUnitCategory::kUnitCategoryLandCitizen
                    && row.dying
                    && row.remains() == Some(Remains::Citizen)
                {
                    // A worker removed while boarding can still have its
                    // commandable flag. A live order must account for it.
                    if !row
                        .idle
                        .as_ref()
                        .is_some_and(|idle| idle.retired_from_combat() && self.activity.deactivating(id))
                    {
                        passengers.insert(id);
                    }
                    continue;
                }
                if row.tile.iter().any(|&v| u16::try_from(v).is_err()) {
                    return Err("invalid retired coordinates");
                }
                let remains = row.remains();
                match (category, &row.idle) {
                    (kUnitCategoryProjectile | kUnitCategoryBomb, Some(idle))
                        if !idle.status.ghost && self.activity.deactivating(id) =>
                    {
                        // Deactivation owns a reference until the next list transfer.
                        continue;
                    }
                    (kUnitCategoryResource, None) => {}
                    // Destruction debris can still be visible through a
                    // terrain image but no longer has any live behavior.
                    (kUnitCategoryAmbient, None)
                        if row.amount == 0
                            && row.hit_points == 0
                            && ResourceType::from_saved(row.resource) == ResourceType::NONE => {}
                    _ if remains == Some(Remains::Fighter) => {
                        // A dying combatant can leave the live index one
                        // batch before its update and deactivation holds drain.
                        if row.dying && self.activity.deactivating(id) {
                            continue;
                        }
                        fallen.insert(id);
                        continue;
                    }
                    _ if remains == Some(Remains::Bird) && self.activity.deactivating(id) => continue,
                    // A killed worker can lose its final map image before
                    // the deactivation list releases its own reference.
                    _ if remains == Some(Remains::Citizen) && row.dying && self.activity.deactivating(id) => continue,
                    _ if matches!(remains, Some(Remains::Food | Remains::Citizen | Remains::Building)) => {}
                    _ => return Err("invalid retired unit class"),
                }
            }
            ghosts.insert(id);
        }
        if !passengers.is_empty() {
            // Every member owns its own copy of a garrison order. The
            // last passengers to arrive can still hold earlier arrivals.
            for (owner, order) in self.queued.current_garrisons() {
                let building = &self.rows[&order.container];
                if !self.rows[&owner].is_ghost()
                    && !building.is_ghost()
                    && building
                        .binding
                        .class
                        .as_ref()
                        .is_some_and(|c| c.category == EEUnitCategory::kUnitCategoryBuilding)
                {
                    for id in &order.units {
                        passengers.remove(id);
                    }
                }
            }
            if !passengers.is_empty() {
                return Err("missing live garrison order");
            }
        }
        if ghosts.is_empty() && fallen.is_empty() {
            return Ok(());
        }
        // After deactivation, only a victim's last-attacker link can
        // justify a fallen fighter. A fog image alone is insufficient.
        for target in self.rows.values().filter_map(Row::last_attacker) {
            fallen.remove(&target);
            ghosts.remove(&target);
        }
        if !fallen.is_empty() {
            return Err("unretained retired attacker");
        }
        // An ID lookup alone cannot retain a unit. Every detached row
        // needs a link that the paired archives can reconstruct.
        // Native gather repair can retain a depleted source until the
        // next order. It owns the same reference as a live resource.
        for (owner, target) in self.queued.gather_targets() {
            if !self.rows[&owner].is_ghost() {
                ghosts.remove(&target);
            }
        }
        // The group goal owns both links independently of its members.
        // A pending group can be the last holder of a depleted source.
        for target in self.selections.gather_targets() {
            ghosts.remove(&target);
        }
        for owner in self.rows.values().filter(|r| !r.is_ghost()) {
            for id in [owner.resources.current, owner.resources.last].into_iter().flatten() {
                ghosts.remove(&id);
            }
        }
        for target in self.launches.targets() {
            ghosts.remove(&target);
        }
        for (owner, attack) in self.queued.attacks().chain(self.selections.attacks()) {
            if !self.rows[&owner].is_ghost() {
                ghosts.remove(&attack.target);
            }
        }
        // A fog image can outlive the last order on a tree. A spell
        // can outlive its caster. Each restores its own hold later.
        if ghosts.is_empty() {
            return Ok(());
        }
        for id in sources {
            ghosts.remove(&id);
        }
        if !ghosts.is_empty() {
            return Err("unretained ghost");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::MatchUnits;
    use super::*;
    use crate::{
        game_ids::ResourceType,
        ids::{ClassId, PlayerId, TilePos, UnitId},
        unit_ids::{
            Domains,
            EEUnitActionID::{kActionDead, kActionResourcesRotting},
            EEUnitCategory,
        },
        units::{ffi::UnitLookup, kinds::ObjectKind, pm, script},
        world::{Map, Player, Unit, UnitClass, UnitLife},
    };

    use ee_data::known::unit::{
        B_FARM, B_GUARD_TOWER_PALEO, B_SETTLEMENT, B_TOWN_CENTER, CITIZEN, S02_FISHING_BOAT_STONE as BOAT,
        S02_STONE_FRIGATE_WAR_RAFT as RAFT,
    };
    const FISH: ClassId = ClassId::new(315);

    fn install_class(world: &mut World, kind: ClassId) {
        let mut class = UnitClass::new();
        if kind == CITIZEN {
            class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
            class.fields.domains = Domains::LAND;
            class.links.physics_model = Some(pm::Kind::Land);
        } else if matches!(kind, FISH | RAFT | BOAT) {
            class.fields.category = if kind == BOAT {
                EEUnitCategory::kUnitCategoryNavalCitizen
            } else {
                EEUnitCategory::kUnitCategoryNaval
            };
            class.fields.domains = Domains::SEA;
            class.links.physics_model = Some(pm::Kind::Naval);
        } else {
            class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
            class.links.physics_model = Some(pm::Kind::Building);
        }
        class.fields.unit_type = kind;
        class.fields.is_complex = 1;
        let mut commands = Box::<script::Script>::default();
        for action in [kActionDead, kActionResourcesRotting] {
            commands.actions.insert(action, Box::new(script::Action::new(action)));
        }
        class.links.ai_script = Some(commands.install(world, b"removed"));
        world.unit_classes_mut().insert(kind, class);
    }

    fn coast(owner: PlayerId, kind: ClassId) -> World {
        let mut world = World::new();
        let mut p = Box::new(Player::new());
        p.rts.player_id = owner;
        world.set_player(owner, p);
        install_class(&mut world, kind);
        let mut map = Box::new(Map::new(1.0));
        map.rts.size = 4;
        map.reserve_tiles(1);
        map.reset_grid(16);
        let (index, _) = map.take_next_tile(3.).unwrap();
        map.set_grid_slot(2, 1, Some(index));
        map.init_unit_regions(2, 2);
        world.install_map(map);
        world
    }

    #[test]
    fn only_a_retained_exhausted_fish_can_keep_its_dead_naval_motion() {
        round_trip(FISH, ResourceType::FOOD);
    }

    #[test]
    fn an_unfinished_building_can_be_between_the_two_death_countdowns() {
        let owner = PlayerId::GAIA;
        let id = SavedUnitId::from_parts(owner, 8);
        let mut source = coast(owner, B_SETTLEMENT);
        let mut site = Box::new(Unit::new(true));
        site.rts.player = Some(owner);
        site.rts.unit_id = id.raw();
        site.rts.object_kind = ObjectKind::ComplexUnit;
        site.rts.is_valid = true;
        site.unit.unit_class = Some(B_SETTLEMENT);
        site.complex.is_paid_for = true;
        site.complex.is_deletable = true;
        site.complex.current_physics_action = 6;
        site.complex.command =
            Some(script::class_action(&source, source.class(B_SETTLEMENT).unwrap(), kActionResourcesRotting).unwrap());
        let (key, handle) = source.units_mut().insert(site, false);
        source.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        source.units_mut().register_saved_id(id, key);
        let p = source.player_mut(owner).unwrap();
        p.objects.first_unit = Some(handle);
        p.objects.last_unit = Some(handle);
        p.rts.unit_count = 1;
        p.buckets[8].first = Some(handle);
        p.buckets[8].count = 1;

        let saved = UnitArchive::capture(&source).unwrap();
        let mut broken = saved.clone();
        broken.rows.get_mut(&id).unwrap().amount = 1;
        assert_eq!(broken.validate(), Err("wrong movement class"));
        let mut broken = saved.clone();
        broken.rows.get_mut(&id).unwrap().hit_points = 1;
        assert_eq!(broken.validate(), Err("wrong movement class"));

        let bytes = saved.encode().unwrap();
        let mut target = coast(owner, B_SETTLEMENT);
        UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
        let unit = target.units().get_by_saved(id).unwrap();
        assert!(!unit.complex.is_built);
        assert_eq!(script::registered_command(&target, unit.complex.command), Some(kActionResourcesRotting));
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }

    #[test]
    fn only_a_completed_building_can_leave_this_terrain_image() {
        round_trip(B_TOWN_CENTER, ResourceType::ANY);
        round_trip(B_SETTLEMENT, ResourceType::ANY);
        round_trip(B_GUARD_TOWER_PALEO, ResourceType::NONE);
        round_trip(B_FARM, ResourceType::FOOD);
    }

    #[test]
    fn a_citizen_retains_the_resource_kind_of_the_last_load() {
        for resource in ResourceType::STOCKED {
            round_trip(CITIZEN, resource);
        }
    }

    #[test]
    fn a_fishing_boat_keeps_its_motion_and_empty_load_through_deactivation() {
        for resource in [ResourceType::FOOD, ResourceType::NONE] {
            round_trip(BOAT, resource);
        }
    }

    fn removed_worker(source: &mut World, owner: PlayerId, id: SavedUnitId) -> UnitId {
        let mut removed = Box::new(Unit::new(true));
        removed.rts.player = Some(owner);
        removed.rts.unit_id = id.raw();
        removed.rts.object_kind = ObjectKind::ComplexUnit;
        removed.rts.is_queued_for_delete = true;
        removed.unit.unit_class = Some(CITIZEN);
        removed.complex.is_built = true;
        removed.complex.is_citizen = true;
        removed.complex.is_paid_for = true;
        removed.complex.is_deletable = true;
        removed.complex.is_detached_from_ai = true;
        removed.complex.command = script::class_action(source, source.class(CITIZEN).unwrap(), kActionDead);
        let (key, handle) = source.units_mut().insert(removed, false);
        let unit = source.units_mut().get_mut(key).unwrap();
        unit.unit.complex_unit = Some(key);
        unit.tile_node = Some(Default::default());
        unit.rts.tile_node = Some(key);
        source.unit_ids.register(id.raw(), handle);
        key
    }

    #[test]
    fn a_live_garrison_order_can_keep_an_earlier_passenger_off_the_map() {
        use crate::{
            unit_ids::EEUnitGoalKind::kGoalLoadGarrison,
            units::{goals::grow_unit_goal_queues, load::Load, rust_goal::Held},
            world::GoalKind,
        };
        let owner = PlayerId::new(2).unwrap();
        let world = || {
            let mut w = coast(owner, CITIZEN);
            install_class(&mut w, B_SETTLEMENT);
            w
        };
        let mut source = world();
        let id = SavedUnitId::from_parts(owner, 9);
        let removed = removed_worker(&mut source, owner, id);
        source.units_mut().get_mut(removed).unwrap().complex.is_commandable = true;
        assert!(source.units_mut().mark_dying(removed));
        let mut previous = None;
        let [building, passenger] = [(7, B_SETTLEMENT), (8, CITIZEN)].map(|(seq, class)| {
            let saved = SavedUnitId::from_parts(owner, seq);
            let mut unit = Box::new(Unit::new(true));
            unit.rts.previous = previous;
            unit.rts.player = Some(owner);
            unit.rts.unit_id = saved.raw();
            unit.rts.object_kind = ObjectKind::ComplexUnit;
            unit.rts.is_valid = true;
            unit.unit.unit_class = Some(class);
            unit.unit.hit_points = 100;
            unit.complex.is_built = true;
            let (key, h) = source.units_mut().insert(unit, false);
            source.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            source.units_mut().register_saved_id(saved, key);
            if let Some(prev) = previous {
                source.units_mut().get_mut(prev).unwrap().rts.next = Some(key);
            }
            previous = Some(key);
            let p = source.player_mut(owner).unwrap();
            p.objects.first_unit.get_or_insert(h);
            p.objects.last_unit = Some(h);
            p.rts.unit_count += 1;
            p.buckets[seq as usize].first = Some(h);
            p.buckets[seq as usize].count = 1;
            source.units_mut().add_holder(key).unwrap();
            key
        });
        let mut load = Load::empty(kGoalLoadGarrison);
        load.container = Held::Object(source.units().key_of(building).unwrap());
        load.units = [removed, passenger].map(|key| source.units().key_of(key).unwrap()).to_vec();
        let goal = source.goals_mut().alloc(kGoalLoadGarrison, false, 0);
        source.goals_mut().set_kind_state(goal, GoalKind::Load(load.into()));
        let unit = source.units_mut().get_mut(passenger).unwrap();
        grow_unit_goal_queues(unit, 1);
        unit.owned_goal_queue_mut(0).unwrap().goals.push(Some(goal));
        unit.complex.goal_state = Some(goal);
        unit.complex.active_goal = Some(goal);

        let saved = UnitArchive::capture(&source).unwrap();
        let mut broken = saved.clone();
        broken.queued = Default::default();
        assert_eq!(broken.validate_ghosts([id]), Err("missing live garrison order"));
        let mut broken = saved.clone();
        broken.rows.get_mut(&SavedUnitId::from_parts(owner, 7)).unwrap().binding.class.as_mut().unwrap().category =
            EEUnitCategory::kUnitCategoryLand;
        assert_eq!(broken.validate_ghosts([]), Err("missing live garrison order"));
        let bytes = saved.encode().unwrap();
        let mut target = world();
        UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
        let handle = UnitLookup::Live.resolve_in(&target, id.raw()).unwrap();
        let key = target.units().id_of_handle(handle).unwrap();
        assert_eq!(target.units().life(key), Some(UnitLife::Dying));
        assert_eq!(target.units().holders(key), Some(1));
        let u = target.units().get(key).unwrap();
        assert!(u.complex.is_commandable && u.rts.tile_xy.is_none());
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }

    #[test]
    fn a_dying_off_map_worker_has_no_tile_to_reattach() {
        use crate::world::unit_fields::EeUnitsRtsUnitFields;
        let owner = PlayerId::new(0).unwrap();
        let id = SavedUnitId::from_parts(owner, 9);
        let mut source = coast(owner, CITIZEN);
        let key = removed_worker(&mut source, owner, id);
        source.active_lists.deactivate.push(id.raw());
        assert_eq!(UnitArchive::capture(&source).err(), Some("invalid retired coordinates"));
        assert!(source.units_mut().mark_dying(key));
        source.units_mut().get_mut(key).unwrap().rts.tile_xy = Some([2, 1]);
        assert_eq!(UnitArchive::capture(&source).err(), Some("invalid retired unit"));
        source.units_mut().get_mut(key).unwrap().rts.tile_xy = None;
        let saved = UnitArchive::capture(&source).unwrap();
        let mut broken = saved.clone();
        let far = EeUnitsRtsUnitFields::OFF_MAP;
        for xy in [[far, 1], [1, far], [-1, -1]] {
            broken.rows.get_mut(&id).unwrap().tile = xy;
            assert_eq!(broken.validate_ghosts([]), Err("invalid retired coordinates"));
        }
        let bytes = saved.encode().unwrap();
        let mut target = coast(owner, CITIZEN);
        UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
        let unit = UnitLookup::Live.resolve_in(&target, id.raw()).unwrap();
        let key = target.units().id_of_handle(unit).unwrap();
        assert_eq!(target.units().life(key), Some(UnitLife::Dying));
        assert_eq!(target.units().holders(key), Some(1));
        let u = target.units().get(key).unwrap();
        assert!(u.rts.tile.is_none() && u.rts.tile_xy.is_none());
        assert!(u.rts.is_queued_for_delete && u.tile_node == Some(Default::default()));
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
        target.active_lists.deactivate.clear();
        assert!(UnitArchive::capture(&target).is_err());
    }

    #[test]
    fn a_warship_requires_a_victim_even_if_an_image_names_it() {
        round_trip(RAFT, ResourceType::NONE);
    }

    fn round_trip(kind: ClassId, resource: ResourceType) {
        let owner = PlayerId::new(0).unwrap();
        let id = SavedUnitId::from_parts(owner, 7);
        let mut source = coast(owner, kind);
        let citizen = matches!(kind, CITIZEN | BOAT);
        let mut removed = Box::new(Unit::new(true));
        removed.rts.player = Some(owner);
        removed.rts.unit_id = id.raw();
        removed.rts.object_kind = ObjectKind::ComplexUnit;
        removed.rts.tile_xy = Some([2, 1]);
        removed.rts.tile = Some(TilePos::new(2, 1));
        removed.rts.is_queued_for_delete = true;
        removed.unit.unit_class = Some(kind);
        removed.unit.resource_type = resource;
        if matches!(kind, FISH | RAFT | BOAT) {
            removed.complex.f220 = 1.5;
        }
        if kind != FISH {
            removed.complex.is_paid_for = true;
            removed.complex.is_deletable = true;
        }
        removed.complex.is_commandable = kind == RAFT;
        removed.complex.is_detached_from_ai = kind == RAFT || citizen;
        removed.complex.command = script::class_action(&source, source.class(kind).unwrap(), kActionDead);
        let bob = removed.complex.f220;
        let (key, handle) = source.units_mut().insert(removed, false);
        let unit = source.units_mut().get_mut(key).unwrap();
        unit.unit.complex_unit = Some(key);
        unit.tile_node = Some(Default::default());
        unit.rts.tile_node = Some(key);
        source.unit_ids.register(id.raw(), handle);
        let capture = |w: &World| UnitArchive::capture_for_match(w, MatchUnits::All, [], [], [], Some(vec![id]));
        if kind != FISH {
            assert_eq!(capture(&source).err(), Some("wrong movement class"));
            let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
            cx.is_built = true;
            cx.is_citizen = citizen;
            source.units_mut().get_mut(key).unwrap().unit.hit_points = 1;
            assert_eq!(capture(&source).err(), Some("wrong movement class"));
            source.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
        }
        if kind == BOAT {
            source.units_mut().get_mut(key).unwrap().unit.resource_type = ResourceType::GOLD;
            assert_eq!(capture(&source).err(), Some("wrong movement class"));
            source.units_mut().get_mut(key).unwrap().unit.resource_type = resource;
            source.units_mut().get_mut(key).unwrap().complex.is_citizen = false;
            assert_eq!(capture(&source).err(), Some("wrong movement class"));
            source.units_mut().get_mut(key).unwrap().complex.is_citizen = true;
        }
        source.units_mut().get_mut(key).unwrap().unit.resource_amount = 1;
        assert_eq!(capture(&source).err(), Some("wrong movement class"));
        source.units_mut().get_mut(key).unwrap().unit.resource_amount = 0;
        if kind == RAFT {
            assert_eq!(capture(&source).err(), Some("unretained retired attacker"));
            let victim_id = SavedUnitId::from_parts(owner, 8);
            let mut victim = Box::new(Unit::new(true));
            victim.rts.player = Some(owner);
            victim.rts.unit_id = victim_id.raw();
            victim.rts.object_kind = ObjectKind::ComplexUnit;
            victim.unit.unit_class = Some(kind);
            victim.complex.last_attacker = Some(key);
            let (victim, handle) = source.units_mut().insert(victim, false);
            source.units_mut().get_mut(victim).unwrap().unit.complex_unit = Some(victim);
            source.units_mut().register_saved_id(victim_id, victim);
            source.units_mut().add_holder(key).unwrap();
            let p = source.player_mut(owner).unwrap();
            p.objects.first_unit = Some(handle);
            p.objects.last_unit = Some(handle);
            p.rts.unit_count = 1;
            p.buckets[8].first = Some(handle);
            p.buckets[8].count = 1;
        }
        for life in [UnitLife::Live, UnitLife::Dying] {
            if life == UnitLife::Dying {
                assert!(source.units_mut().mark_dying(key));
            }
            let bytes = capture(&source).unwrap().unwrap().encode().unwrap();
            // Only a victim can retain the warship. The others require an external link.
            if kind != RAFT {
                assert_eq!(UnitArchive::decode(&bytes).err(), Some("unretained ghost"));
            }
            let saved = UnitArchive::decode_for_terrain(&bytes).unwrap();
            let mut target = coast(owner, kind);
            if kind != RAFT {
                assert_eq!(saved.install(&mut target), Err("unretained ghost"));
                assert!(target.units().is_empty());
            }
            if kind == CITIZEN {
                // The only reference can also come from the turn. A
                // controller or an effect outside a paired archive cannot
                // stand in for it, even though the hold counts agree.
                let from_cast =
                    UnitArchive::capture_for_match(&source, MatchUnits::All, [], [id], [], Some(Vec::new()))
                        .unwrap()
                        .unwrap();
                assert_eq!(from_cast, saved);
                for unpaired in [
                    UnitArchive::capture_for_match(&source, MatchUnits::All, [], [], [id], Some(Vec::new())),
                    UnitArchive::capture_for_match(&source, MatchUnits::All, [], [id], [], None),
                ] {
                    assert_eq!(unpaired.err(), Some("unretained ghost"));
                }
            }
            saved.install_with_sources(&mut target, [id]).unwrap();
            if kind == CITIZEN {
                assert_eq!(saved.recapture_before_turn(&target, Vec::new(), []).err(), Some("unretained ghost"));
                assert_eq!(saved.recapture_before_turn(&target, Vec::new(), [id]).unwrap(), saved);
            }
            let handle = UnitLookup::Live.resolve_in(&target, id.raw()).unwrap();
            let restored = target.units().id_of_handle(handle).unwrap();
            assert_eq!(target.units_mut().add_holder(restored), Some(1 + u32::from(kind == RAFT)));
            assert_eq!(target.units().life(restored), Some(life));
            assert!(target.units().id_by_saved(id).is_none());
            assert!(target.map().unwrap().tile(2, 1).unwrap().is_units_empty());
            assert_eq!(target.units().get(restored).unwrap().complex.f220, bob);
            assert_eq!(capture(&target).unwrap().unwrap().encode().unwrap(), bytes);
            if citizen {
                // Exchange the sole image reference for the deactivation
                // reference. Only a dying citizen can use it on its own.
                source.active_lists.deactivate.push(id.raw());
                let pending = UnitArchive::capture_for_match(&source, MatchUnits::All, [], [], [], Some(Vec::new()));
                if life == UnitLife::Live {
                    assert_eq!(pending.err(), Some("unretained ghost"));
                } else {
                    let bytes = pending.unwrap().unwrap().encode().unwrap();
                    let saved = UnitArchive::decode(&bytes).unwrap();
                    let mut fresh = coast(owner, kind);
                    saved.install(&mut fresh).unwrap();
                    assert_eq!(fresh.active_lists.deactivate, [id.raw()]);
                    let unit = UnitLookup::Live.resolve_in(&fresh, id.raw()).unwrap();
                    let key = fresh.units().id_of_handle(unit).unwrap();
                    assert_eq!(fresh.units().holders(key), Some(1));
                    assert_eq!(fresh.units().life(key), Some(UnitLife::Dying));
                    assert_eq!(UnitArchive::capture(&fresh).unwrap().encode().unwrap(), bytes);
                }
                source.active_lists.deactivate.clear();
            }
        }
    }
}
