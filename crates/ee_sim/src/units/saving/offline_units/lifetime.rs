//! A detached tile lookup does not make a retained unit a spatial member.
//! A live unit, an activity list or a saved terrain image must hold its ID.
use super::{Row, SavedUnitId, UnitArchive, World};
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

impl UnitArchive {
    pub(super) fn check_detached_tiles(&self, world: &World) -> Result<(), &'static str> {
        for row in self.rows.values().filter(|row| row.retired || row.ghost_tile) {
            let [x, y] = row.tile;
            world.map().and_then(|m| m.tile(x.into(), y.into())).ok_or("missing retired unit tile")?;
        }
        Ok(())
    }

    pub(in super::super) fn validate_ghosts(
        &self,
        image_sources: impl IntoIterator<Item = SavedUnitId>,
    ) -> Result<(), &'static str> {
        let mut ghosts = BTreeSet::new();
        let mut fallen = BTreeSet::new();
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
                use crate::unit_ids::EEUnitCategory::{kUnitCategoryProjectile, kUnitCategoryResource};
                let category = b.class.as_ref().ok_or("classless retired unit")?.category;
                if row.tile.iter().any(|&v| u16::try_from(v).is_err()) {
                    return Err("invalid retired coordinates");
                }
                match (category, &row.idle) {
                    (kUnitCategoryProjectile, Some(idle)) if !idle.status.ghost && self.activity.deactivating(id) => {
                        // Deactivation owns a reference until the next list transfer.
                        continue;
                    }
                    (kUnitCategoryResource, None) => {}
                    _ if row.retired_food() => {}
                    _ if row.retired_attacker() => {
                        // A victim may still name the dead attacker after
                        // its removal from the arena's live index.
                        fallen.insert(id);
                        continue;
                    }
                    _ => return Err("invalid retired unit class"),
                }
            }
            ghosts.insert(id);
        }
        if ghosts.is_empty() && fallen.is_empty() {
            return Ok(());
        }
        // Only a victim's last-attacker link can justify a fallen fighter.
        // In particular a resource link or a fog image cannot stand in for it.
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
        // In fog, a viewer's last observation can outlive even the final
        // gather order on a depleted tree. The image restores its own hold.
        if ghosts.is_empty() {
            return Ok(());
        }
        for id in image_sources {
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
        ids::{ClassId, PlayerId, TilePos},
        unit_ids::{Domains, EEUnitActionID::kActionDead, EEUnitCategory},
        units::{ffi::UnitLookup, kinds::ObjectKind, pm, script},
        world::{Map, Player, Unit, UnitClass, UnitLife},
    };

    const FISH: ClassId = ClassId::new(315);

    fn sea(owner: PlayerId) -> World {
        let mut world = World::new();
        let mut p = Box::new(Player::new());
        p.rts.player_id = owner;
        world.set_player(owner, p);
        let mut class = UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryNaval;
        class.fields.unit_type = FISH;
        class.fields.domains = Domains::SEA;
        class.fields.is_complex = 1;
        let mut commands = Box::<script::Script>::default();
        commands.actions.insert(kActionDead, Box::new(script::Action::new(kActionDead)));
        class.links.ai_script = Some(commands.install(&mut world, b"spent fish"));
        class.links.physics_model = Some(pm::Kind::Naval);
        world.unit_classes_mut().insert(FISH, class);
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
        let owner = PlayerId::new(0).unwrap();
        let id = SavedUnitId::from_parts(owner, 7);
        let mut source = sea(owner);
        let mut fish = Box::new(Unit::new(true));
        fish.rts.player = Some(owner);
        fish.rts.unit_id = id.raw();
        fish.rts.object_kind = ObjectKind::ComplexUnit;
        fish.rts.tile_xy = Some([2, 1]);
        fish.rts.tile = Some(TilePos::new(2, 1));
        fish.rts.is_queued_for_delete = true;
        fish.unit.unit_class = Some(FISH);
        fish.unit.resource_type = ResourceType::FOOD;
        fish.complex.command = script::class_action(&source, source.class(FISH).unwrap(), kActionDead);
        fish.complex.f220 = 1.5;
        let (key, handle) = source.units_mut().insert(fish, false);
        let unit = source.units_mut().get_mut(key).unwrap();
        unit.unit.complex_unit = Some(key);
        unit.tile_node = Some(Default::default());
        unit.rts.tile_node = Some(key);
        source.unit_ids.register(id.raw(), handle);
        let capture = |w: &World| UnitArchive::capture_for_match(w, MatchUnits::All, [], [], [], &[id]);
        source.units_mut().get_mut(key).unwrap().unit.resource_amount = 1;
        assert_eq!(capture(&source).err(), Some("wrong movement class"));
        source.units_mut().get_mut(key).unwrap().unit.resource_amount = 0;
        for life in [UnitLife::Live, UnitLife::Dying] {
            if life == UnitLife::Dying {
                assert!(source.units_mut().mark_dying(key));
            }
            let bytes = capture(&source).unwrap().unwrap().encode().unwrap();
            // Only the paired terrain image accounts for the last reference.
            assert_eq!(UnitArchive::decode(&bytes).err(), Some("unretained ghost"));
            let saved = UnitArchive::decode_for_terrain(&bytes).unwrap();
            let mut target = sea(owner);
            assert_eq!(saved.install(&mut target), Err("unretained ghost"));
            assert!(target.units().is_empty());
            saved.install_with_images(&mut target, [id]).unwrap();
            let handle = UnitLookup::Live.resolve_in(&target, id.raw()).unwrap();
            let restored = target.units().id_of_handle(handle).unwrap();
            assert_eq!(target.units_mut().add_holder(restored), Some(1));
            assert_eq!(target.units().life(restored), Some(life));
            assert!(target.units().id_by_saved(id).is_none());
            assert!(target.map().unwrap().tile(2, 1).unwrap().is_units_empty());
            assert_eq!(target.units().get(restored).unwrap().complex.f220, 1.5);
            assert_eq!(capture(&target).unwrap().unwrap().encode().unwrap(), bytes);
        }
    }
}
