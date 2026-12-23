//! Pure reference restoration. Adding a holder only increments the arena's
//! count. Releasing a holder, creating a ghost or updating a goal may reenter
//! and cannot run here.

use super::{carries, UnitEdit, UnitId};
use crate::ids::UnitHandle;
use crate::units::player_lists::PlayerList;
use crate::units::world_save::{self, GhostInit, GhostRequest};
use crate::units::{dop_records::RecordUpdate, kinds, uu_cases};
use crate::World;
use std::ops::ControlFlow;

fn saved_unit(world: &World, saved: u32) -> Option<UnitId> {
    if let Some(header) = crate::world::WorldView::header_of(world) {
        world.units().id_of_handle(uu_cases::world_unit_in_view(world, header, saved))
    } else {
        world.units().id_by_saved(crate::ids::SavedUnitId::new(saved))
    }
}

fn complex(world: &World, saved: u32) -> Option<UnitId> {
    let id = saved_unit(world, saved)?;
    let kind = world.units().get(id)?.rts.mObjectKind.mValue;
    (kinds::object_kinds_of(kind) & kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0).then_some(id)
}

/// A native import has no stand-ins. Fail before the first holder if any
/// required member is missing, instead of erasing the saved ID as the game
/// does for a removed class. The whole candidate is private until linked.
pub(in crate::units) fn stage_cargo(world: &mut World, id: UnitId) -> Result<(), &'static str> {
    let unit = world.units().get(id).ok_or("missing native carrier")?;
    let refs = unit.pending_load_refs().ok_or("missing native unit links")?;
    if refs.citizen_build_queue.len() != unit.complex.mCitizenBuildQueue.len()
        || refs.citizen_build_queue.iter().any(|&saved| saved_unit(world, saved).is_none())
        || refs.cargo.iter().any(|&saved| complex(world, saved).is_none())
    {
        return Err("invalid native cargo or citizen queue");
    }
    let handle = unit.key().ok_or("missing native unit")?;
    CitizensAndCargo.apply(world, handle);
    Ok(())
}

/// Runs after goal repair. The carrier's cargo can still be in its
/// serialized form if the passenger occurred earlier in the owner chain.
pub(in crate::units) fn stage_parts(world: &mut World, id: UnitId) -> Result<(), &'static str> {
    let unit = world.units().get(id).ok_or("missing native unit")?;
    let refs = unit.pending_load_refs().ok_or("missing native unit links")?;
    if [refs.previous_part, refs.next_part, refs.home_base, refs.container]
        .into_iter()
        .any(|saved| saved != u32::MAX && complex(world, saved).is_none())
    {
        return Err("missing native part or carrier");
    }
    let handle = unit.key().ok_or("missing native unit")?;
    if Parts.apply(world, handle) {
        return Err("invalid native carrier membership");
    }
    Ok(())
}

pub(in crate::units) fn stage_held(world: &mut World, id: UnitId) -> Result<(), &'static str> {
    let unit = world.units().get(id).ok_or("missing native unit")?;
    let refs = unit.pending_load_refs().ok_or("missing native unit links")?;
    if refs.held_units.len() != unit.complex.mHeldUnits.len()
        || refs.held_units.iter().any(|&saved| complex(world, saved).is_none())
        || (refs.holder != u32::MAX && complex(world, refs.holder).is_none())
    {
        return Err("missing native holder or held unit");
    }
    let handle = unit.key().ok_or("missing native unit")?;
    Held.apply(world, handle);
    Ok(())
}

pub(super) struct CitizensAndCargo;

impl RecordUpdate for CitizensAndCargo {
    type Output = ();
    fn apply(self, world: &mut World, target: UnitHandle) {
        let Some(id) = world.units().id_of_handle(target) else { return };
        let count = world.units().get(id).unwrap().complex.mCitizenBuildQueue.len();
        for i in 0..count {
            let saved = world
                .units()
                .get(id)
                .unwrap()
                .pending_load_refs()
                .and_then(|p| p.citizen_build_queue.get(i))
                .copied()
                .unwrap_or(0);
            let peer = saved_unit(world, saved);
            world.units_mut().get_mut(id).unwrap().complex.mCitizenBuildQueue[i] = peer;
            if let Some(peer) = peer {
                world.units_mut().add_holder(peer);
            }
        }
        let unit = world.units().get(id).unwrap();
        let saved = unit.pending_load_refs().map_or(&[][..], |p| p.cargo.as_slice());
        let mut cargo = Vec::with_capacity(saved.len());
        if !saved.is_empty() {
            // A player can still be staged during load. Use the transitional
            // handle just as the player-list accessor does.
            let player = crate::units::rec::player_handle_in(world, unit.rts.mPlayer);
            let lists =
                world.player_by_handle(player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
            for &saved_id in saved {
                if !lists.has(PlayerList::LoadedIds, saved_id.into()) {
                    cargo.push(complex(world, saved_id));
                }
            }
        }
        let units = world.units_mut();
        for peer in cargo.iter().flatten() {
            units.add_holder(*peer);
        }
        UnitEdit::RestoreCargo(cargo).apply(units.get_mut(id).unwrap());
    }
}

pub(super) struct Parts;

impl RecordUpdate for Parts {
    type Output = bool;
    fn apply(self, world: &mut World, target: UnitHandle) -> bool {
        let Some(id) = world.units().id_of_handle(target) else { return false };
        let pending = world.units().get(id).unwrap().pending_load_refs();
        let [previous, next, home, carrier] = pending
            .map(|p| [p.previous_part, p.next_part, p.home_base, p.container])
            .unwrap_or_default()
            .map(|saved| complex(world, saved));
        let units = world.units_mut();
        let c = &mut units.get_mut(id).unwrap().complex;
        (c.mPreviousPart, c.mNextPart, c.mHomeBase) = (previous, next, home);
        for peer in [previous, next, home].into_iter().flatten() {
            units.add_holder(peer);
        }
        restore_container(world, id, carrier)
    }
}

/// A missing carrier is not a broken link. An existing carrier with no
/// matching passenger leaves the passenger stranded.
fn restore_container(world: &mut World, passenger: UnitId, carrier: Option<UnitId>) -> bool {
    let valid = carrier.filter(|id| {
        let Some(unit) = world.units().get(*id) else { return false };
        let class = unit.unit.mUnitClass.and_then(|id| world.class(id));
        class.is_some_and(|c| c.fields.mTransportCapacity >= 1)
            && carries(unit, passenger, world.units().get(passenger).unwrap().rts.mUnitID)
    });
    let units = world.units_mut();
    units.get_mut(passenger).unwrap().complex.mContainer = valid;
    if let Some(id) = valid {
        units.add_holder(id);
    }
    carrier.is_some() && valid.is_none()
}

pub(super) struct Held;

impl RecordUpdate for Held {
    type Output = ();
    fn apply(self, world: &mut World, target: UnitHandle) {
        let Some(id) = world.units().id_of_handle(target) else { return };
        let unit = world.units_mut().get_mut(id).unwrap();
        UnitEdit::Herd(None).apply(unit);
        for i in (0..unit.complex.mHeldUnits.len()).rev() {
            let saved = world
                .units()
                .get(id)
                .unwrap()
                .pending_load_refs()
                .and_then(|p| p.held_units.get(i))
                .copied()
                .unwrap_or(0);
            let peer = complex(world, saved);
            let u = world.units_mut().get_mut(id).unwrap();
            if let Some(peer) = peer {
                u.complex.mHeldUnits[i] = Some(peer);
                world.units_mut().add_holder(peer);
            } else {
                UnitEdit::EraseHeld(i).apply(u);
            }
        }
        let holder = world.units().get(id).unwrap().pending_load_refs().map_or(0, |p| p.holder);
        let peer = (holder != u32::MAX).then(|| complex(world, holder)).flatten();
        world.units_mut().get_mut(id).unwrap().complex.mHolder = peer;
        if let Some(peer) = peer {
            world.units_mut().add_holder(peer);
        }
    }
}

/// Current saves encode an absent owner as zero or all ones. A missing
/// non-null owner would trigger the game's stranded-unit repair; a staged
/// candidate must not silently accept a different set of live links.
pub(in crate::units) fn stage_owner_and_mine(world: &mut World, id: UnitId) -> Result<(), &'static str> {
    let unit = world.units().get(id).ok_or("missing native unit")?;
    let refs = unit.pending_load_refs().ok_or("missing native unit links")?;
    if refs.mine != u32::MAX && (unit.unit.mUnitClass.is_none() || ee_unit(world, refs.mine).is_none()) {
        return Err("missing native mine");
    }
    let handle = unit.key().ok_or("missing native unit")?;
    let owner = refs.owner;
    if owner != 0 && owner != u32::MAX && complex(world, owner).is_none() {
        world_save::native_target(world, crate::ids::SavedUnitId::new(owner), true)?;
    }
    if owner_and_mine(world, handle) {
        return Err("missing native owner");
    }
    Ok(())
}

/// An in-flight projectile holds its launcher even after the launcher leaves
/// the player's roster. Resolve the archived owner before binding any links.
/// The temporary ghost hold lasts until the first tick.
#[cfg(not(test))]
pub(super) fn missing_owner(world: &World, target: UnitHandle) -> Option<u32> {
    let owner = world.units().get_by_handle(target)?.pending_load_refs()?.owner;
    (owner != 0 && owner != u32::MAX && complex(world, owner).is_none()).then_some(owner)
}

fn owner_and_mine(world: &mut World, target: UnitHandle) -> bool {
    let Some(unit) = world.units().get_by_handle(target) else { return false };
    let (owner, mine) = unit.pending_load_refs().map(|p| (p.owner, p.mine)).unwrap_or_default();
    let expected = owner != 0 && owner != u32::MAX;
    let owner = expected
        .then(|| {
            complex(world, owner).or_else(|| {
                let ghost = world_save::made_ghost(world, owner)?;
                world.units().id_of_handle(ghost.complex)
            })
        })
        .flatten();
    let mine = if mine == u32::MAX || unit.unit.mUnitClass.is_none() { None } else { ee_unit(world, mine) };
    // A collision can be with a resource or another player. Resolve it
    // after the rosters have loaded, before the first target check.
    let blocker = unit
        .pending_load_refs()
        .and_then(|p| p.blocking_unit)
        .and_then(|saved| ee_unit(world, saved.raw()))
        .filter(|&id| Some(id) != world.units().id_of_handle(target));
    let units = world.units_mut();
    let c = &mut units.get_by_handle_mut(target).unwrap().complex;
    (c.mOwner, c.mMine, c.mBlockingUnit) = (owner, mine, blocker);
    for id in [owner, mine, blocker].into_iter().flatten() {
        units.add_holder(id);
    }
    expected && owner.is_none()
}
fn ee_unit(world: &World, saved: u32) -> Option<UnitId> {
    let id = saved_unit(world, saved)?;
    let kind = world.units().get(id)?.rts.mObjectKind.mValue;
    (kinds::object_kinds_of(kind) & kinds::EE_OBJECT_KIND_UNIT != 0).then_some(id)
}

pub(in crate::units) enum Resource {
    Gathered,
    Last,
}

impl Resource {
    pub(in crate::units) fn stage(self, world: &mut World, id: UnitId) -> Result<(), &'static str> {
        let unit = world.units().get(id).ok_or("missing native gatherer")?;
        let refs = unit.pending_load_refs().ok_or("missing native unit links")?;
        let saved = match self {
            Self::Gathered => refs.gathered_resource,
            Self::Last => refs.last_resource,
        };
        let handle = unit.key().ok_or("missing native unit")?;
        if saved != u32::MAX && ee_unit(world, saved).is_none() {
            // The save can still contain a worker's reference to an exhausted
            // resource no longer on its owner's list. Without a ghost of it
            // (older saves), drop that link without acquiring a holder.
            // Unknown owners, future IDs and wrong-kind entries remain errors.
            let resource = crate::ids::SavedUnitId::new(saved);
            if matches!(self, Self::Last) && world_save::has_ghost_record(world, saved) {
                world_save::native_target(world, resource, false)?;
            }
            let owner = resource.player().and_then(|id| world.player(id)).ok_or("missing native resource owner")?;
            if resource.sequence() >= owner.rts.mNextUniqueID || saved_unit(world, saved).is_some() {
                return Err("missing native resource");
            }
        }
        self.apply(world, handle);
        Ok(())
    }
}

impl RecordUpdate for Resource {
    type Output = ();
    fn apply(self, world: &mut World, target: UnitHandle) {
        let Some(unit) = world.units_mut().get_by_handle_mut(target) else { return };
        // Discard the serialized link, never release it as a live holder.
        let saved = match self {
            Self::Gathered => {
                unit.complex.mGatheredResource = None;
                unit.pending_load_refs().map_or(0, |p| p.gathered_resource)
            }
            Self::Last => {
                unit.complex.mLastResource = None;
                unit.pending_load_refs().map_or(0, |p| p.last_resource)
            }
        };
        let live = ee_unit(world, saved);
        let id = match self {
            Self::Gathered => live,
            // A citizen carries its load home after the resource is used up. The drop site's bonus still asks for it.
            Self::Last => live.or_else(|| {
                let ghost = world_save::held_ghost(world, saved);
                world.units().id_of_handle(ghost)
            }),
        };
        let Some(id) = id else { return };
        let resource = world.units().get(id).expect("resolved resource");
        if resource.rts.mUnitID == 0 && resource.unit.mResourceType == 0 {
            return;
        }
        match self {
            Self::Gathered => {
                let handle = resource.key();
                crate::units::step::UnitStep::for_tick(world, target).acquire_resource(handle);
            }
            Self::Last => {
                let units = world.units_mut();
                units.get_by_handle_mut(target).unwrap().complex.mLastResource = Some(id);
                units.add_holder(id);
            }
        }
    }
}

fn bind_attacker(world: &mut World, target: UnitHandle, peer: Option<UnitId>) {
    let units = world.units_mut();
    let Some(unit) = units.get_by_handle_mut(target) else { return };
    unit.complex.mLastAttacker = peer;
    if let Some(peer) = peer {
        units.add_holder(peer);
    }
}

/// Resolve all three links in order. Yield only if a constructor must reenter.
/// In that case the constructor must see the unresolved attacker cleared.
pub(super) struct References {
    pub allow_ghosts: bool,
}

impl RecordUpdate for References {
    type Output = ControlFlow<GhostInit, bool>;
    fn apply(self, world: &mut World, target: UnitHandle) -> Self::Output {
        let Some(unit) = world.units().get_by_handle(target) else { return ControlFlow::Continue(false) };
        let saved = unit.pending_load_refs().map_or(0, |p| p.last_attacker);
        let peer = complex(world, saved);
        bind_attacker(world, target, peer);
        if peer.is_none() && self.allow_ghosts {
            match world_save::request_ghost(world, saved) {
                GhostRequest::Ready(ghost) => {
                    let peer = world.units().id_of_handle(ghost.complex);
                    bind_attacker(world, target, peer);
                }
                GhostRequest::Create(init) => return ControlFlow::Break(init),
            }
        }
        ControlFlow::Continue(owner_and_mine(world, target))
    }
}

pub(super) struct CreatedAttacker {
    pub unit: UnitHandle,
    pub init: GhostInit,
}

impl RecordUpdate for CreatedAttacker {
    type Output = bool;
    fn apply(self, world: &mut World, target: UnitHandle) -> bool {
        let ghost = self.init.apply(world, self.unit);
        let peer = world.units().id_of_handle(ghost.complex);
        bind_attacker(world, target, peer);
        owner_and_mine(world, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{unit_class::UnitClass, Unit};

    #[test]
    fn staged_passenger_can_precede_carrier_and_keeps_each_distinct_holder() {
        let mut world = World::new();
        let owner = crate::ids::PlayerId::new(0).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.lists = Some(Box::default());
        world.set_player(owner, player);
        let class = crate::ids::ClassId::new(1);
        let mut transport = UnitClass::new();
        transport.fields.mTransportCapacity = 1;
        world.unit_classes_mut().insert(class, transport);
        let mut add = |saved| {
            let mut unit = Box::new(Unit::new(true));
            unit.unit.mUnitClass = Some(class);
            unit.rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mPlayer = Some(owner);
            unit.rts.mUnitID = saved;
            let refs = unit.pending_load_refs_mut();
            refs.holder = u32::MAX;
            refs.container = u32::MAX;
            refs.next_part = u32::MAX;
            refs.previous_part = u32::MAX;
            refs.home_base = u32::MAX;
            let (key, _) = world.units_mut().insert_unit(unit, false);
            world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(saved), key);
            key
        };
        let passenger = add(0);
        let carrier = add(1);
        let unit = world.units_mut().get_mut(passenger).unwrap();
        unit.pending_load_refs_mut().container = 1;
        unit.pending_load_refs_mut().holder = 1;
        let unit = world.units_mut().get_mut(carrier).unwrap();
        unit.pending_load_refs_mut().cargo.push(0);
        unit.pending_load_refs_mut().held_units.push(0);
        unit.complex.mHeldUnits.push(None);
        unit.pending_load_refs_mut().citizen_build_queue.push(3);
        unit.complex.mCitizenBuildQueue.push(None);
        assert!(stage_cargo(&mut world, carrier).is_err());
        assert_eq!(world.units().holders(passenger), Some(1));
        world.units_mut().get_mut(carrier).unwrap().pending_load_refs_mut().citizen_build_queue[0] = 0;
        for key in [passenger, carrier] {
            stage_cargo(&mut world, key).unwrap();
            stage_parts(&mut world, key).unwrap();
            stage_held(&mut world, key).unwrap();
        }
        assert_eq!(world.units().holders(passenger), Some(4));
        assert_eq!(world.units().holders(carrier), Some(3));
        let unit = world.units().get(passenger).unwrap();
        assert_eq!(unit.complex.mContainer, Some(carrier));
        assert_eq!(unit.complex.mHolder, Some(carrier));
        let unit = world.units().get(carrier).unwrap();
        assert_eq!(unit.complex.mCargo, [Some(passenger)]);
        assert_eq!(unit.complex.mCitizenBuildQueue, [Some(passenger)]);
        assert_eq!(unit.complex.mHeldUnits, [Some(passenger)]);
    }

    #[test]
    fn loaded_ids_are_omitted_from_cargo_and_pending_ids_are_consumed() {
        let mut world = World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut owner = Box::new(crate::world::player::Player::new());
        let mut lists = Box::<crate::units::player_lists::EeUnitsPlayerLists>::default();
        lists[PlayerList::LoadedIds].push(57);
        owner.lists = Some(lists);
        world.set_player(player, owner);
        let mut source = Box::new(Unit::new(true));
        source.rts.mPlayer = Some(player);
        source.pending_load_refs_mut().cargo.extend([57, 57]);
        source.complex.mCargo.push(None);
        let (id, handle) = world.units_mut().insert_unit(source, false);
        CitizensAndCargo.apply(&mut world, handle);
        let restored = world.units().get(id).unwrap();
        assert!(restored.complex.mCargo.is_empty());
        assert!(restored.pending_load_refs().unwrap().cargo.is_empty());
    }

    #[test]
    fn a_carrier_needs_capacity_and_a_live_or_pending_passenger() {
        let mut world = World::new();
        let (passenger, _) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(passenger).unwrap().rts.mUnitID = 17;
        let mut transport = Box::new(Unit::new(true));
        let class = crate::ids::ClassId::new(2);
        transport.unit.mUnitClass = Some(class);
        transport.pending_load_refs_mut().cargo.push(17);
        let (carrier, _) = world.units_mut().insert_unit(transport, false);
        let count = world.units().holders(carrier).unwrap();
        assert!(!restore_container(&mut world, passenger, None));
        assert!(restore_container(&mut world, passenger, Some(carrier)));
        assert_eq!(world.units().holders(carrier), Some(count));
        let mut c = UnitClass::new();
        c.fields.mTransportCapacity = 1;
        world.unit_classes_mut().insert(class, c);
        assert!(!restore_container(&mut world, passenger, Some(carrier)));
        assert_eq!(world.units().get(passenger).unwrap().complex.mContainer, Some(carrier));
        assert_eq!(world.units().holders(carrier), Some(count + 1));
        let unit = world.units_mut().get_mut(carrier).unwrap();
        unit.pending_load_refs_mut().cargo.clear();
        assert!(restore_container(&mut world, passenger, Some(carrier)));
        assert!(world.units().get(passenger).unwrap().complex.mContainer.is_none());
        world.units_mut().get_mut(carrier).unwrap().complex.mCargo.push(Some(passenger));
        assert!(!restore_container(&mut world, passenger, Some(carrier)));
        assert_eq!(world.units().holders(carrier), Some(count + 2));
    }

    #[test]
    fn native_resources_retain_both_links_and_a_mine_but_register_one_worker() {
        let mut world = World::new();
        let mut source = Box::new(Unit::new(false));
        source.rts.mUnitID = 0;
        source.rts.mObjectKind.mValue = kinds::EE_OBJECT_UNIT;
        source.unit.mResourceType = 2;
        let (resource, _) = world.units_mut().insert_unit(source, false);
        world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(0), resource);
        let mut owner = Box::new(Unit::new(true));
        owner.rts.mUnitID = 1;
        owner.rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
        let (building, _) = world.units_mut().insert_unit(owner, false);
        world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(1), building);
        let mut worker = Box::new(Unit::new(true));
        worker.unit.mUnitClass = Some(crate::ids::ClassId::new(32));
        let refs = worker.pending_load_refs_mut();
        refs.owner = 1;
        refs.mine = 0;
        refs.gathered_resource = 0;
        refs.last_resource = 99;
        let (id, _) = world.units_mut().insert_unit(worker, false);
        assert!(Resource::Last.stage(&mut world, id).is_err());
        let mut gaia = Box::new(crate::world::Player::new());
        gaia.rts.mNextUniqueID = 99;
        world.set_player(crate::ids::PlayerId::new(0).unwrap(), gaia);
        assert!(Resource::Last.stage(&mut world, id).is_err());
        world.units_mut().get_mut(id).unwrap().pending_load_refs_mut().last_resource = 98;
        Resource::Last.stage(&mut world, id).unwrap();
        assert!(world.units().get(id).unwrap().complex.mLastResource.is_none());
        world.units_mut().get_mut(id).unwrap().pending_load_refs_mut().last_resource = 0;
        Resource::Gathered.stage(&mut world, id).unwrap();
        stage_owner_and_mine(&mut world, id).unwrap();
        Resource::Last.stage(&mut world, id).unwrap();
        let unit = &world.units().get(id).unwrap().complex;
        assert_eq!(unit.mGatheredResource, Some(resource));
        assert_eq!(unit.mLastResource, Some(resource));
        assert_eq!(unit.mMine, Some(resource));
        assert_eq!(unit.mOwner, Some(building));
        assert_eq!(world.units().holders(resource), Some(4));
        assert_eq!(world.units().holders(building), Some(2));
        assert_eq!(world.units().active_resource_users().collect::<Vec<_>>(), [(0, 1)]);
    }

    #[test]
    fn a_blocker_is_retained_once_if_it_survived_the_save() {
        use crate::units::unit_load::Link;
        for saved in [0x0200_00ed, 0x0200_00ee, u32::MAX, 0x0100_0042] {
            let mut world = World::new();
            let mut actor = Box::new(Unit::new(true));
            actor.rts.mUnitID = 0x0100_0042;
            actor.rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
            Link::BlockingUnit.save_id(&mut actor, saved);
            let (id, target) = world.units_mut().insert_unit(actor, true);
            world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(0x0100_0042), id);
            let mut other = Box::new(Unit::new(true));
            other.rts.mUnitID = 0x0200_00ed;
            other.rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
            let (peer, _) = world.units_mut().insert_unit(other, true);
            world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(0x0200_00ed), peer);
            let count = world.units().holders(peer).unwrap();
            assert!(!owner_and_mine(&mut world, target));
            let found = saved == 0x0200_00ed;
            assert_eq!(world.units().get(id).unwrap().complex.mBlockingUnit, found.then_some(peer));
            assert_eq!(world.units().holders(peer), Some(count + u32::from(found)));
        }
    }

    #[test]
    fn post_goal_repair_retains_both_resource_links_but_counts_only_one_worker() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut world = World::new();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.mPlayerID = 1;
        let mut header = FakeWorld::default();
        header.rts.mNumPlayers = 2;
        header.rts.mPlayers[1] = world.name_player(&mut player).raw();
        let saved = 0x0100_0001;
        let mut resource = Box::new(Unit::new(true));
        resource.rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
        resource.rts.mUnitID = saved;
        let (id, handle) = world.units_mut().insert_unit(resource, true);
        player.buckets[1].first = handle.raw();
        player.buckets[1].count = 1;
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        let mut worker = Box::new(Unit::new(true));
        let links = worker.pending_load_refs_mut();
        links.patrol_group = u32::MAX;
        links.gathered_resource = saved;
        links.last_resource = saved;
        links.owner = 42;
        let (_, target) = world.units_mut().insert_unit(worker, true);
        let count = world.units().holders(id).unwrap();
        let repair = super::super::AfterGoals { status: 0, allow_ghosts: false };
        assert!(matches!(repair.apply(&mut world, target), (false, ControlFlow::Continue(true))));
        assert_eq!(world.units().holders(id), Some(count + 1));
        Resource::Last.apply(&mut world, target);
        let worker = &world.units().get_by_handle(target).unwrap().complex;
        assert_eq!((worker.mGatheredResource, worker.mLastResource), (Some(id), Some(id)));
        assert_eq!(world.units().holders(id), Some(count + 2));
        assert_eq!(world.units_mut().resource_users(handle.raw_u64()), 1);
    }

    #[test]
    fn missing_attacker_clears_old_link_before_reporting_missing_owner() {
        let mut world = World::new();
        let (id, target) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let unit = world.units_mut().get_mut(id).unwrap();
        unit.complex.mLastAttacker = Some(id);
        unit.pending_load_refs_mut().last_attacker = 81;
        unit.pending_load_refs_mut().owner = 82;
        assert!(matches!(References { allow_ghosts: true }.apply(&mut world, target), ControlFlow::Continue(true)));
        assert_eq!(world.units().get(id).unwrap().complex.mLastAttacker, None);
    }

    #[test]
    fn projectile_keeps_its_removed_launcher_alive_across_restore() {
        let mut world = World::new();
        let (owner, handle) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let (id, target) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(owner).unwrap().rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
        let record = world_save::EeUnitsWorldGhost { id: 42, is_complex: true, ..Default::default() };
        GhostInit::new(
            record,
            Some(crate::ids::UnitClassHandle::fixture(12)),
            Some(crate::ids::PlayerHandle::fixture(7)),
        )
        .unwrap()
        .apply(&mut world, handle);
        world.units_mut().get_mut(id).unwrap().pending_load_refs_mut().owner = 42;
        let count = world.units().holders(owner).unwrap();
        assert!(!owner_and_mine(&mut world, target));
        assert_eq!(world.units().get(id).unwrap().complex.mOwner, Some(owner));
        assert_eq!(world.units().holders(owner), Some(count + 1));
    }

    #[test]
    fn ghost_attacker_acquires_one_reference_and_late_repairs_ignore_stale_targets() {
        let mut world = World::new();
        let (attacker, handle) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let (id, target) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let count = world.units().holders(attacker).unwrap();
        world.units_mut().get_mut(attacker).unwrap().rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
        let record = world_save::EeUnitsWorldGhost { id: 42, is_complex: true, ..Default::default() };
        let init = GhostInit::new(
            record,
            Some(crate::ids::UnitClassHandle::fixture(12)),
            Some(crate::ids::PlayerHandle::fixture(7)),
        )
        .unwrap();
        assert!(!CreatedAttacker { unit: handle, init }.apply(&mut world, target));
        assert_eq!(world.units().get(id).unwrap().complex.mLastAttacker, Some(attacker));
        let missing = UnitHandle::fixture(999_999);
        assert!(matches!(References { allow_ghosts: true }.apply(&mut world, missing), ControlFlow::Continue(false)));
        assert_eq!(world.units().holders(attacker), Some(count + 1));
        CitizensAndCargo.apply(&mut world, missing);
        Held.apply(&mut world, missing);
        assert!(!Parts.apply(&mut world, missing));
        assert!(!owner_and_mine(&mut world, missing));
        Resource::Gathered.apply(&mut world, missing);
        Resource::Last.apply(&mut world, missing);
    }
}
