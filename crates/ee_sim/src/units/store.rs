//! The units in the players' lists, by saved id: `gWorld.GetUnit` (`RTSWorld::GetUnit`, `RTSPlayer::GetUnit`).
//!
//! A unit is found here while it is in a player's list: from `RTSPlayer::InsertUnit` to
//! `RTSPlayer::RemoveKilledUnits`, or until its player is reset. A killed unit can still be stepped after that, so
//! this is a smaller set than the arena's live units and than the world's registry of ids (`ffi::UnitIds`).
//! An entry names the unit and the list it is in, nothing else: a unit's state is read from the unit itself.
//! [`World::unit_record`](crate::World::unit_record) copies what the player commands test.
//!
//! Determinism: the game only looks entries up by id. The walks (`clear_player`, the checksums, the checks) are in
//! key order and what they return does not depend on it.

use crate::ids::FamilyId;
use crate::ids::{ClassId, PlayerHandle, SavedUnitId, UnitHandle, UnitId};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::kinds::ObjectKind;
use crate::world::unit::{Unit, Units};
use std::collections::BTreeMap;

/// The id of a unit that has none (`RTSUnit::Reset`'s 0xffffffff): its entry is by object (`Store::unlisted`).
pub const EE_UNIT_ID_UNLISTED: u32 = 0xffff_ffff;

/// A copy of what the player commands and the selection filters read of a listed unit, taken when they ask for it.
/// Fields a unit of its kind does not have (an `EEUnit`'s built flag) are 0 or false.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EeUnitRecord {
    /// `RTSUnit::mUnitID`, the key
    pub id: u32,
    /// the player id of the list the unit is in (`RTSPlayer::mPlayerID` at the insert)
    pub owner: u32,
    /// the player object whose list holds it
    pub player: Option<PlayerHandle>,
    /// the object's class
    pub object_kind: crate::units::kinds::ObjectKind,
    /// whether `EEUnit::mComplexUnit` is the unit itself (`Init` sets it, `ResetEEUnit` clears it)
    pub complex: bool,
    /// `RTSUnit::mIsValid`
    pub valid: bool,
    /// `EEComplexUnit::mIsBuilt`
    pub built: bool,
    /// `EEComplexUnit::mGoalState->mKind`, -1 for none
    pub goal_kind: Option<EEUnitGoalKind>,
    /// `EEUnit::mHitPoints`
    pub hit_points: i64,
    /// `RTSUnit::mTileX`, `tile_y`
    pub tile_x: i64,
    pub tile_y: i64,
    /// `EEUnit::mUnitClass->mCategory`, `->mUnitType` (None: no class)
    pub category: Option<EEUnitCategory>,
    pub unit_type: Option<ClassId>,
    /// `EEUnit::mUnitClass->mDomains`, `->IsLandBuilding()` (none, false: no class)
    pub domains: Domains,
    pub land_building: bool,
    /// `EEUnit::mUnitClass->mCanAttackGround` (false: no class)
    pub can_attack_ground: bool,
    /// `EEComplexUnit::mIsCommandable`
    pub commandable: bool,
    /// `EEComplexUnit::mFormationSlot` (an `unsigned long`)
    pub formation_slot: i64,
    /// `EEUnit::mResourceAmount`
    pub resource_amount: i64,
    /// `mCommand ? mCommand->mType : 0` (an `unsigned long`)
    pub command: EEUnitActionID,
    /// the class's `family` (an `unsigned long`; 0: no class)
    pub family: FamilyId,
    /// the class's `set_roles`
    pub set_roles: Option<ee_data::unit_roles::Roles>,
}

impl EeUnitRecord {
    pub(super) fn is_airplane(&self) -> bool {
        // without a class only the category can tell
        ee_data::unit_roles::Role::Airplane.is_of(self.set_roles, self.unit_type.unwrap_or_default(), self.category)
    }

    fn read(world: &crate::World, id: u32, listing: &Listing, unit: &Unit) -> Self {
        let kind = unit.rts.object_kind;
        let [x, y] = unit.rts.tile_or_far();
        let mut r = Self {
            id,
            owner: listing.owner,
            player: listing.player,
            object_kind: kind,
            valid: unit.rts.is_valid,
            tile_x: x.into(),
            tile_y: y.into(),
            unit_type: None,
            goal_kind: None,
            ..Self::default()
        };
        if kind >= ObjectKind::Unit {
            let p = &unit.unit;
            r.hit_points = p.hit_points.into();
            r.resource_amount = p.resource_amount.into();
            r.complex = p.complex_unit.is_some();
            if let Some(class) = p.unit_class.and_then(|class| world.class(class)) {
                let c = &class.fields;
                r.category = Some(c.category);
                r.unit_type = Some(c.unit_type);
                r.domains = c.domains;
                r.land_building = c.is_land_building_class;
                r.can_attack_ground = c.can_attack_ground;
                r.family = c.family;
                r.set_roles = c.set_roles;
            }
        }
        if kind == ObjectKind::ComplexUnit {
            let p = &unit.complex;
            r.built = p.is_built;
            r.commandable = p.is_commandable;
            r.formation_slot = p.formation_slot.into();
            if let Some(goal) = p.goal_state {
                r.goal_kind = world.goals().kind(goal);
            }
            r.command = crate::units::script::command_kind(world, p.command);
        }
        r
    }
}

/// What a decision reads: a unit's record by id. The world's lists implement it; tests use plain maps.
pub trait UnitView {
    fn unit(&mut self, id: u32) -> Option<&EeUnitRecord>;
}

impl UnitView for BTreeMap<u32, EeUnitRecord> {
    fn unit(&mut self, id: u32) -> Option<&EeUnitRecord> {
        self.get(&id)
    }
}

/// The result of a consistency check (`Store::check`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EeUnitStoreCheck {
    /// the objects compared
    pub compared: u32,
    /// the objects whose entry is missing or differs, plus the entries no object named
    pub mismatches: u32,
    /// the entries in the store
    pub records: u32,
    /// the first mismatch's id (0xffffffff: none, or an entry no object named)
    pub first_id: u32,
}

/// One unit in a player's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Listing {
    /// Its generation in this world's arena, and its address.
    pub unit: UnitId,
    pub object: UnitHandle,
    /// The list's player: its id at the insert and its object (temporary players of the editor's forms may share an
    /// id). They stay the list's even if the unit's own player differs.
    pub owner: u32,
    pub player: Option<PlayerHandle>,
}

/// The entries by saved id.
///
/// `unlisted`: units of id 0xffffffff, which cannot be held by id: shots (in no list until a list takes one or its
/// destructor runs) and a scenario's path points (listed, every one of id 0xffffffff). Nothing looks them up; the
/// checksum's flags 1 and 2 and the check of the map's chain count those on the map.
#[derive(Debug, Default)]
pub(crate) struct Store {
    listed: BTreeMap<u32, Listing>,
    unlisted: BTreeMap<UnitHandle, Listing>,
}

impl Store {
    pub const fn new() -> Self {
        Store { listed: BTreeMap::new(), unlisted: BTreeMap::new() }
    }

    /// The entry replaces any under its id. True when it is held by id.
    fn insert(&mut self, id: u32, listing: Listing) -> bool {
        if id == EE_UNIT_ID_UNLISTED {
            self.unlisted.insert(listing.object, listing);
            return false;
        }
        self.unlisted.remove(&listing.object);
        self.listed.insert(id, listing);
        true
    }

    /// Only the entry of that object goes. True when it was held by id.
    fn remove(&mut self, id: u32, object: UnitHandle) -> bool {
        if self.listed.get(&id).is_some_and(|l| l.object == object) {
            self.listed.remove(&id);
            return true;
        }
        self.unlisted.remove(&object);
        false
    }

    /// Everything (the world's teardown).
    pub fn clear(&mut self) {
        self.listed.clear();
        self.unlisted.clear();
    }

    /// The object of the unit listed under `id`.
    pub fn object_of(&self, id: u32) -> Option<UnitHandle> {
        self.listed.get(&id).map(|l| l.object)
    }

    pub fn contains(&self, id: u32) -> bool {
        self.listed.contains_key(&id)
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.listed.is_empty()
    }

    /// The units of no id, in address order (TEST ONLY: the USCK check reads them again).
    pub fn unlisted_objects(&self) -> Vec<UnitHandle> {
        self.unlisted.keys().copied().collect()
    }

    fn all(&self) -> impl Iterator<Item = &Listing> {
        self.listed.values().chain(self.unlisted.values())
    }

    /// TEST ONLY: the entries against the units of the players' lists.
    pub fn check(&self, objects: &[(u32, Listing)]) -> EeUnitStoreCheck {
        let mut out = EeUnitStoreCheck {
            compared: objects.len() as u32,
            records: self.listed.len() as u32,
            first_id: u32::MAX,
            ..Default::default()
        };
        let mut named = 0usize;
        for (id, object) in objects {
            let stored = if *id == EE_UNIT_ID_UNLISTED {
                self.unlisted.get(&object.object)
            } else {
                let stored = self.listed.get(id);
                named += usize::from(stored.is_some());
                stored
            };
            if stored != Some(object) {
                if out.mismatches == 0 {
                    out.first_id = *id;
                }
                out.mismatches += 1;
            }
        }
        out.mismatches += self.listed.len().saturating_sub(named) as u32;
        out
    }

    /// TEST ONLY: the units of no id against their entries: how many differ.
    pub fn check_unlisted(&self, objects: &[Listing]) -> u32 {
        let differ = objects.iter().filter(|o| self.unlisted.get(&o.object) != Some(o)).count();
        let named = objects.iter().filter(|o| self.unlisted.contains_key(&o.object)).count();
        (differ + self.unlisted.len().saturating_sub(named)) as u32
    }

    /// TEST ONLY: the world's unit chain (its units' ids and objects) against the entries: the chain's units with no
    /// entry of that object, plus the entries on the map the chain does not hold. 0: the two sets are the same.
    pub fn check_on_map(&self, units: &Units, chain: &[(u32, UnitHandle)]) -> u32 {
        let on_map = |l: &Listing| units.get(l.unit).is_some_and(|u| on_map(units, u));
        let found = chain.iter().filter(|(id, object)| {
            self.listed.get(id).is_some_and(|l| l.object == *object && on_map(l))
                || self.unlisted.get(object).is_some_and(on_map)
        });
        let found = found.count();
        let stored = self.all().filter(|l| on_map(l)).count();
        (chain.len() - found + stored.saturating_sub(found)) as u32
    }
}

/// In the world's unit chain.
fn on_map(units: &Units, unit: &Unit) -> bool {
    super::us_fill::tile_link(units, unit).is_some_and(|link| link.prev.is_some())
}

impl crate::World {
    /// A unit enters a player's list, or a shot is made in none.
    pub(crate) fn insert_listing(&mut self, id: u32, listing: Listing) {
        if self.unit_store.insert(id, listing) {
            self.units_mut().register_saved_id(SavedUnitId::new(id), listing.unit);
        }
    }

    fn remove_listing(&mut self, id: u32, object: UnitHandle) {
        if self.unit_store.remove(id, object) {
            self.unregister_listing(id, object);
        }
    }

    fn unregister_listing(&mut self, id: u32, object: UnitHandle) {
        if let Some(unit) = self.units().id_of_handle(object) {
            self.units_mut().unregister_saved_id(SavedUnitId::new(id), unit);
        }
    }

    /// A unit leaves its list, or is destroyed. A removed or replaced saved ID must not clear its replacement.
    pub(super) fn remove_stored_unit(&mut self, object: UnitHandle) {
        let Some(u) = self.units_mut().get_by_handle_mut(object) else { return };
        if std::mem::take(&mut u.rts.in_unit_store) {
            let id = u.rts.unit_id;
            self.remove_listing(id, object);
        }
    }

    /// A player object goes: every entry of its list goes. The count removed.
    pub(super) fn clear_listings(&mut self, player: PlayerHandle) -> usize {
        let gone: Vec<(u32, UnitHandle)> = self
            .unit_store
            .listed
            .iter()
            .filter(|(_, l)| l.player == Some(player))
            .map(|(&id, l)| (id, l.object))
            .collect();
        for &(id, object) in &gone {
            self.unit_store.listed.remove(&id);
            self.unregister_listing(id, object);
        }
        self.unit_store.unlisted.retain(|_, l| l.player != Some(player));
        gone.len()
    }

    /// The unit listed under `id`, as it is now.
    pub(super) fn unit_record(&self, id: u32) -> Option<EeUnitRecord> {
        let listing = self.unit_store.listed.get(&id)?;
        Some(EeUnitRecord::read(self, id, listing, self.units().get(listing.unit)?))
    }

    /// The checksum's flags 1 and 2: each complex unit on the map adds to both.
    pub(super) fn listed_checksums(&self) -> [u32; 2] {
        let units = self.units();
        self.unit_store
            .all()
            .filter_map(|l| units.get(l.unit))
            .filter(|u| u.rts.object_kind.is_complex() && on_map(units, u))
            .map(|u| super::cu_life::tile_physics_parts(self, u.key()))
            .fold([0; 2], |sum, part| std::array::from_fn(|i| u32::wrapping_add(sum[i], part[i])))
    }

    /// Store contributions wrap at 32 bits. Flags 8 and 0x20 require a separate
    /// traversal of the live chain, including units absent from this store.
    pub fn checksum_inputs(&self, flags: u32) -> (u32, Option<UnitHandle>) {
        let sum = if flags & 3 == 0 {
            0
        } else {
            let [first, second] = self.listed_checksums();
            let position = if flags & 1 != 0 { first } else { 0 };
            position.wrapping_add(if flags & 2 != 0 { second } else { 0 })
        };
        let head = if flags & (8 | 0x20) != 0 { super::placement::first_in(self.units()) } else { None };
        (sum, head)
    }
}

/// Put a unit with `r`'s state, of a class of its own, in the list `r` names. The unit already under its id takes
/// the new state instead. A goal kind of 0 gives no goal, so that a default record stages a unit at rest.
#[cfg(test)]
pub(crate) fn stage(world: &mut crate::World, r: EeUnitRecord) -> UnitHandle {
    let listed = world.unit_store.listed.get(&r.id).map(|l| l.unit).filter(|&unit| world.units().contains(unit));
    let unit = listed.unwrap_or_else(|| world.units_mut().insert(Box::new(Unit::new(true)), false).0);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = r.category.unwrap_or_default();
    class.fields.unit_type = r.unit_type.unwrap_or_default();
    class.fields.domains = r.domains;
    class.fields.is_land_building_class = r.land_building;
    class.fields.can_attack_ground = r.can_attack_ground;
    class.fields.family = r.family;
    let id = crate::ids::ClassId::new(world.unit_classes().len() as u16);
    world.unit_classes_mut().insert(id, class);
    let command =
        (r.command != EEUnitActionID::kActionInvalid).then(|| crate::units::script::fixture_command(world, r.command));
    let goal = r.goal_kind.map(|kind| crate::units::goal_obj::goal_new_in(world, kind, false, 0));
    let u = world.units_mut().get_mut(unit).unwrap();
    u.rts.unit_id = r.id;
    u.rts.object_kind = r.object_kind;
    u.rts.is_valid = r.valid;
    u.rts.tile_xy =
        crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(r.tile_x as i32, r.tile_y as i32);
    u.unit.unit_class = Some(id);
    u.unit.complex_unit = r.complex.then_some(unit);
    u.unit.hit_points = r.hit_points as i32;
    u.unit.resource_amount = r.resource_amount as i32;
    u.complex.is_built = r.built;
    u.complex.is_commandable = r.commandable;
    u.complex.formation_slot = r.formation_slot as u32;
    u.complex.command = command;
    u.complex.goal_state = goal;
    u.rts.in_unit_store = true;
    let object = u.key().expect("a unit in its arena");
    world.insert_listing(r.id, Listing { unit, object, owner: r.owner, player: r.player });
    object
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(slot: u32, object: usize, player: usize) -> Listing {
        let player = crate::units::host::Numbered::numbered(player);
        Listing { unit: UnitId::from_parts(slot, 1), object: UnitHandle::fixture(object), owner: 1, player }
    }

    fn complex(id: u32) -> EeUnitRecord {
        EeUnitRecord {
            id,
            owner: 2,
            player: Some(PlayerHandle::fixture(22)),
            object_kind: ObjectKind::ComplexUnit,
            ..Default::default()
        }
    }

    #[test]
    fn an_entry_is_replaced_by_id_and_removed_only_by_its_own_object() {
        let mut s = Store::new();
        let (first, second) = (listing(1, 100, 5), listing(2, 200, 5));
        assert!(s.insert(7, first));
        assert!(s.insert(7, second));
        assert_eq!(s.object_of(7), Some(UnitHandle::fixture(200)));
        assert!(!s.remove(7, UnitHandle::fixture(100)));
        assert!(s.contains(7));
        assert!(s.remove(7, UnitHandle::fixture(200)));
        assert!(s.is_empty());
        assert_eq!(s.object_of(7), None);
    }

    #[test]
    fn units_of_no_id_are_held_by_object_until_they_get_one() {
        let mut s = Store::new();
        assert!(!s.insert(EE_UNIT_ID_UNLISTED, listing(1, 200, 5)));
        assert!(!s.insert(EE_UNIT_ID_UNLISTED, listing(2, 100, 5)));
        assert_eq!(s.unlisted_objects(), [100, 200].map(UnitHandle::fixture));
        assert!(!s.contains(EE_UNIT_ID_UNLISTED));
        assert!(s.insert(9, listing(1, 200, 5)));
        assert_eq!(s.unlisted_objects(), [100].map(UnitHandle::fixture));
        assert!(!s.remove(EE_UNIT_ID_UNLISTED, UnitHandle::fixture(100)));
        assert!(s.unlisted_objects().is_empty());
        assert!(s.contains(9));
    }

    #[test]
    fn the_checks_count_missing_differing_and_unnamed_entries() {
        let mut s = Store::new();
        let (a, b, shot) = (listing(1, 100, 5), listing(2, 200, 5), listing(3, 300, 0));
        s.insert(7, a);
        s.insert(8, b);
        s.insert(EE_UNIT_ID_UNLISTED, shot);
        let clean = EeUnitStoreCheck { compared: 2, mismatches: 0, records: 2, first_id: u32::MAX };
        assert_eq!(s.check(&[(7, a), (8, b)]), clean);
        assert_eq!(s.check(&[(7, a)]).mismatches, 1);
        let moved = s.check(&[(7, a), (8, Listing { owner: 3, ..b })]);
        assert_eq!((moved.mismatches, moved.first_id), (1, 8));
        assert_eq!(s.check(&[(7, a), (8, b), (9, a)]).first_id, 9);
        assert_eq!(s.check(&[(7, a), (8, b), (EE_UNIT_ID_UNLISTED, shot)]).mismatches, 0);
        assert_eq!(s.check_unlisted(&[shot]), 0);
        assert_eq!(s.check_unlisted(&[]), 1);
        assert_eq!(s.check_unlisted(&[Listing { player: Some(PlayerHandle::fixture(1)), ..shot }]), 1);
    }

    #[test]
    fn a_record_is_the_unit_as_it_is_and_the_list_it_is_in() {
        let mut w = crate::World::new();
        let staged = EeUnitRecord {
            valid: true,
            built: true,
            commandable: true,
            complex: true,
            goal_kind: Some(EEUnitGoalKind::kGoalGather),
            hit_points: 40,
            tile_x: 3,
            tile_y: 4,
            category: Some(EEUnitCategory::kUnitCategoryLand),
            unit_type: Some(ClassId::new(42)),
            domains: Domains::LAND,
            can_attack_ground: true,
            formation_slot: 8,
            resource_amount: 12,
            command: EEUnitActionID::kActionIdle,
            family: FamilyId::new(7),
            ..complex(7)
        };
        let object = stage(&mut w, staged);
        assert_eq!(w.unit_record(7), Some(staged));
        assert_eq!(w.unit_record(8), None);
        let unit = w.units().id_of_handle(object).unwrap();
        w.units_mut().get_mut(unit).unwrap().unit.hit_points = 39;
        assert_eq!(w.unit_record(7), Some(EeUnitRecord { hit_points: 39, ..staged }));
        // A plain unit has none of the complex unit's state, and an object below EEUnit has no class either.
        w.units_mut().get_mut(unit).unwrap().rts.object_kind = ObjectKind::Unit;
        let plain = w.unit_record(7).unwrap();
        assert_eq!(
            (plain.built, plain.goal_kind, plain.command, plain.unit_type),
            (false, None, EEUnitActionID::kActionInvalid, Some(ClassId::new(42)))
        );
        w.units_mut().get_mut(unit).unwrap().rts.object_kind = ObjectKind::RtsUnit;
        let object = w.unit_record(7).unwrap();
        assert_eq!((object.hit_points, object.unit_type, object.category), (0, None, None));
        // The entry of a unit that is gone finds nothing.
        w.units_mut().remove(unit);
        assert_eq!(w.unit_record(7), None);
        assert!(w.unit_store.contains(7));
    }

    #[test]
    fn a_players_entries_go_together_with_their_saved_ids() {
        let mut w = crate::World::new();
        let ours = stage(&mut w, complex(7));
        let theirs = stage(&mut w, EeUnitRecord { player: Some(PlayerHandle::fixture(33)), ..complex(8) });
        stage(&mut w, complex(EE_UNIT_ID_UNLISTED));
        let saved = |w: &crate::World, id| w.units().id_by_saved(SavedUnitId::new(id));
        assert_eq!(saved(&w, 7), w.units().id_of_handle(ours));
        assert_eq!(w.clear_listings(PlayerHandle::fixture(22)), 1);
        assert_eq!((saved(&w, 7), saved(&w, 8)), (None, w.units().id_of_handle(theirs)));
        assert!(!w.unit_store.contains(7) && w.unit_store.unlisted_objects().is_empty());
        w.remove_stored_unit(theirs);
        assert_eq!(saved(&w, 8), None);
        assert!(w.unit_store.is_empty());
    }

    #[test]
    fn removing_a_replaced_unit_keeps_its_replacement() {
        let mut w = crate::World::new();
        let old = stage(&mut w, complex(7));
        let (unit, object) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        w.units_mut().get_mut(unit).unwrap().rts.unit_id = 7;
        w.insert_listing(7, Listing { unit, object, owner: 2, player: Some(PlayerHandle::fixture(22)) });
        w.remove_stored_unit(old);
        assert_eq!(w.unit_store.object_of(7), Some(object));
        assert_eq!(w.units().id_by_saved(SavedUnitId::new(7)), Some(unit));
    }

    #[test]
    fn the_checksums_and_the_chain_check_take_only_units_on_the_map() {
        let mut w = crate::World::new();
        let [on, off] = [7, 8].map(|id| stage(&mut w, complex(id)));
        let shot = stage(&mut w, complex(EE_UNIT_ID_UNLISTED));
        for object in [on, shot] {
            let unit = w.units().id_of_handle(object).unwrap();
            let u = w.units_mut().get_mut(unit).unwrap();
            u.rts.tile_node = Some(unit);
            u.tile_node =
                Some(crate::world::unit::RtsUnitLink { prev: Some(crate::world::unit::Before::Head), next: None });
            u.rts.tile_xy.get_or_insert_default()[0] = 5;
            u.unit.hit_points = 40;
        }
        let part = |w: &crate::World, object| crate::units::cu_life::tile_physics_parts(w, object);
        let [first, second] = [on, shot].map(|object| part(&w, Some(object)));
        let sum: [u32; 2] = std::array::from_fn(|i| u32::wrapping_add(first[i], second[i]));
        assert_eq!(w.listed_checksums(), sum);
        assert_eq!(w.checksum_inputs(1).0, sum[0]);
        assert_eq!(w.checksum_inputs(2).0, sum[1]);
        assert_eq!(w.checksum_inputs(3).0, sum[0].wrapping_add(sum[1]));
        assert_eq!(w.checksum_inputs(0), (0, None));
        let check = |chain: &[(u32, UnitHandle)]| w.unit_store.check_on_map(w.units(), chain);
        assert_eq!(check(&[(7, on), (EE_UNIT_ID_UNLISTED, shot)]), 0);
        assert_eq!(check(&[(7, on)]), 1);
        assert_eq!(check(&[(7, on), (EE_UNIT_ID_UNLISTED, shot), (8, off)]), 1);
    }
}
