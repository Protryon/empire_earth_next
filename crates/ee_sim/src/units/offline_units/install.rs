//! Rebuild units in owner-list order, then attach the saved spatial lists. UnitId and upgrade handles
//! are local to the destination and never cross the archive boundary.
use super::{Row, UnitArchive, EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT};
use crate::{
    ids::{PlayerId, SavedUnitId, StatsHandle},
    units::player_objects::{UnitPtrHandle, EE_UNITS_PLAYER_UNIT_BUCKETS},
    world::{Unit, WorldView},
    World,
};

impl UnitArchive {
    /// Allocate all saved units on empty seats after installing the roster,
    /// classes and per-player upgrade tables. The roster owns the population
    /// ledger and next ID, so insertion must not charge or advance them.
    /// For externally constructed identities use [Self::restore] instead.
    pub fn install(&self, world: &mut World) -> Result<(), &'static str> {
        if WorldView::from_world(world).is_some() || !world.shared.fixups.is_empty() {
            return Err("expected an unpublished world without pending repairs");
        }
        if self.player.is_some_and(|id| world.player(id).is_none()) {
            return Err("missing unit seat");
        }
        for (id, seat) in world.players().filter(|(id, _)| self.player.is_none_or(|slot| slot == *id)) {
            if seat.raw_id() != u32::from(id.raw())
                || seat.rts.mUnitCount != 0
                || !seat.objects.mFirstUnit.is_null()
                || !seat.objects.mLastUnit.is_null()
                || seat.buckets.iter().any(|bucket| bucket.count != 0 || bucket.first != 0)
            {
                return Err("expected empty unit roster");
            }
        }
        if world.units().entries().any(|(_, entry)| {
            let r = &entry.unit.rts;
            self.player.is_none_or(|slot| r.mPlayer == Some(slot) || SavedUnitId::new(r.mUnitID).player() == Some(slot))
        }) {
            return Err("unit seat already populated");
        }
        if let Some(order) = &self.placement {
            order.check_empty(world)?;
        }
        // Validation at capture/decode has already ruled out cycles and
        // cross-seat links. Require a single fully indexed chain per owner,
        // with each bucket occupying one contiguous run in that chain.
        let mut owners = [false; PlayerId::MAX_SLOTS];
        let mut plan = Vec::with_capacity(self.rows.len());
        for (&head, first) in self.rows.iter().filter(|(_, r)| r.binding.first) {
            let owner = first.binding.owner;
            if std::mem::replace(&mut owners[owner.index()], true) {
                return Err("multiple unit lists for one seat");
            }
            let mut seen = [false; EE_UNITS_PLAYER_UNIT_BUCKETS];
            let mut prior = None;
            let mut next = Some(head);
            while let Some(id) = next {
                let row = &self.rows[&id];
                next = row.binding.next;
                let bucket = id.sequence() as usize & 0x7f;
                if prior != Some(bucket) && std::mem::replace(&mut seen[bucket], true) {
                    return Err("split unit bucket");
                }
                prior = Some(bucket);
                if world.unit_store.contains(id.raw())
                    || crate::units::ffi::UnitLookup::Held.resolve_in(world, id.raw()) != 0
                {
                    return Err("conflicting live registration");
                }
                if !row.binding.indexed || row.binding.last != next.is_none() || world.units().id_by_saved(id).is_some()
                {
                    return Err("incomplete or conflicting unit index");
                }
                plan.push((id, row, row.stats(world)?, row.command(world)?));
            }
        }
        if plan.len() != self.rows.len() {
            return Err("missing owner list head");
        }

        // All recoverable errors precede publication. Each new node links
        // directly to the previous allocation, even if IDs are unordered.
        let mut previous = None;
        for (id, row, stats, command) in plan {
            let b = &row.binding;
            let complex = row.idle.is_some();
            let mut u = Box::new(Unit::new(complex));
            u.rts.mUnitID = id.raw();
            u.rts.mPlayer = Some(b.owner);
            u.rts.mObjectKind.mValue = if complex { EE_OBJECT_COMPLEX_UNIT } else { EE_OBJECT_UNIT };
            u.rts.mPrevious = previous;
            u.unit.mUnitClass = b.class.as_ref().map(|c| c.id);
            u.unit.mStats = stats;
            row.apply(&mut u, command);
            let units = world.units_mut();
            let (key, handle) = units.insert(u, false);
            if complex {
                units.get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            }
            if b.registered {
                units.register_saved_id(id, key);
            }
            if let Some(prev) = previous {
                units.get_mut(prev).unwrap().rts.mNext = Some(key);
            }
            previous = (!b.last).then_some(key);
            let seat = world.player_mut(b.owner).unwrap();
            if b.first {
                seat.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
            }
            if b.last {
                seat.objects.mLastUnit = UnitPtrHandle::from_raw(handle as usize);
            }
            seat.rts.mUnitCount += 1;
            let bucket = &mut seat.buckets[id.sequence() as usize & 0x7f];
            if bucket.count == 0 {
                bucket.first = handle as usize;
            }
            bucket.count += 1;
        }
        if let Some(order) = &self.placement {
            let ids = crate::world::unit::UnitsById::read(world);
            order.attach(world, &ids);
        }
        self.publish_units(world);
        Ok(())
    }

    // Rebuild live lookup and refresh the pinned record only after the
    // owner lists, addresses, coordinates and spatial links are final.
    pub(super) fn publish_units(&self, world: &mut World) {
        for (&id, row) in &self.rows {
            if !row.binding.stored {
                continue;
            }
            let handle =
                world.units().id_by_saved(id).and_then(|key| world.units().handle_of(key)).expect("registered unit");
            let owner = row.binding.owner;
            let player = world.player_handle(owner);
            world.unit_ids.register(id.raw(), handle as usize);
            crate::units::us_fill::insert(world, handle, Some((u32::from(owner.raw()), player)));
        }
    }
}

impl Row {
    fn stats(&self, world: &World) -> Result<Option<StatsHandle>, &'static str> {
        let seat = world.player(self.binding.owner).ok_or("missing unit seat")?;
        let Some(class) = &self.binding.class else { return Ok(None) };
        let fields = &world.class(class.id).ok_or("missing unit class")?.fields;
        if fields.mUnitType != class.kind
            || fields.mCategory != class.category
            || (self.idle.as_ref().is_some_and(|cx| cx.ambient.is_none()) && fields.mIsComplex == 0)
        {
            return Err("unit class mismatch");
        }
        let Some(max_hp) = class.max_hp else { return Ok(None) };
        let &handle = seat.objects.upgrades.get(class.kind as usize).ok_or("missing upgrade slot")?;
        let stats = world.upgrade(handle).ok_or("missing unit upgrade")?;
        if stats.links.mUnitClass != Some(class.id) || stats.fields.mMaxHitPoints != max_hp {
            return Err("unit upgrade mismatch");
        }
        StatsHandle::from_u64(handle).map(Some).ok_or("invalid unit upgrade")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::{ffi::UnitLookup, player_objects::UnitPtrHandle};
    use crate::world::Player;

    #[test]
    fn a_stored_unit_is_republished_with_the_destination_handle() {
        let seat = PlayerId::new(2).unwrap();
        let id = SavedUnitId::from_parts(seat, 9);
        let empty = || {
            let mut world = World::new();
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = u32::from(seat.raw());
            world.set_player(seat, player);
            world
        };
        let mut source = empty();
        let mut u = Box::new(Unit::new(false));
        u.rts.mPlayer = Some(seat);
        u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        u.rts.mUnitID = id.raw();
        let (_, handle) = source.units_mut().insert(u, false);
        let p = source.player_mut(seat).unwrap();
        p.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
        p.objects.mLastUnit = p.objects.mFirstUnit;
        p.buckets[9].count = 1;
        p.buckets[9].first = handle as usize;
        p.rts.mUnitCount = 1;
        let owner = p.as_handle();
        crate::units::us_fill::insert(&mut source, handle, Some((2, owner)));
        assert!(UnitArchive::capture(&source).is_err());
        source.unit_ids.register(id.raw(), handle as usize);
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut target = empty();
        archive.install(&mut target).unwrap();
        archive.restore(&mut target).unwrap();
        let live = UnitLookup::Live.resolve_in(&target, id.raw()) as u64;
        assert_ne!(live, handle);
        assert_eq!(target.unit_store.object_of(id.raw()), Some(live));
        assert!(target.units().get_by_handle(live).unwrap().rts.mInUnitStore);
        assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    }
}
