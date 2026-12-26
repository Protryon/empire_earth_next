//! Rebuild units in owner-list order, then attach the saved spatial lists. UnitId and upgrade handles
//! are local to the destination and never cross the archive boundary.
use super::{ObjectKind, Row, UnitArchive};
use crate::{
    ids::{PlayerId, SavedUnitId, StatsHandle},
    units::player_objects::EE_UNITS_PLAYER_UNIT_BUCKETS,
    world::{Unit, WorldView},
    World,
};

impl UnitArchive {
    /// Allocate all saved units on empty seats after installing the roster,
    /// classes and per-player upgrade tables. The roster owns the population
    /// ledger and next ID, so insertion must not charge or advance them.
    /// For externally constructed identities use [Self::restore] instead.
    pub fn install(&self, world: &mut World) -> Result<(), &'static str> {
        self.install_with_images(world, [])
    }

    pub(in super::super) fn install_with_images(
        &self,
        world: &mut World,
        image_sources: impl IntoIterator<Item = SavedUnitId>,
    ) -> Result<(), &'static str> {
        self.validate_ghosts(image_sources)?;
        if WorldView::from_world(world).is_some() || !world.fixups.is_empty() {
            return Err("expected an unpublished world without pending repairs");
        }
        if self.player.is_some_and(|id| world.player(id).is_none()) {
            return Err("missing unit seat");
        }
        for (id, seat) in world.players().filter(|(id, _)| self.player.is_none_or(|slot| slot == *id)) {
            if seat.player_id() != id
                || seat.rts.unit_count != 0
                || seat.lists.as_deref().is_some_and(|lists| {
                    !lists.off_map.is_empty() || !lists.sites.is_empty() || !lists.site_ids.is_empty()
                })
                || seat.objects.first_unit.is_some()
                || seat.objects.last_unit.is_some()
                || seat.buckets.iter().any(|bucket| bucket.count != 0 || bucket.first.is_some())
            {
                return Err("expected empty unit roster");
            }
        }
        if world.units().entries().any(|(_, entry)| {
            if self.roster_only && Self::detached(world, entry) {
                return entry.pooled || self.rows.contains_key(&SavedUnitId::new(entry.unit.rts.unit_id));
            }
            let r = &entry.unit.rts;
            self.player.is_none_or(|slot| r.player == Some(slot) || SavedUnitId::new(r.unit_id).player() == Some(slot))
        }) {
            return Err("unit seat already populated");
        }
        if self.player.is_none() && !world.goals().is_empty() {
            return Err("destination has live goals");
        }
        if self.player.is_none() && world.units().active_resource_users().next().is_some() {
            return Err("destination has resource claims");
        }
        if self.player.is_none() {
            self.herds.preflight(world, self, None)?;
        }
        self.check_detached_tiles(world)?;
        let flight_controls = self.flight_controls(world, true)?;
        let locks = self.production_locks(world)?;
        if self.patrols.present() {
            self.patrols.preflight(world)?;
        }
        self.sites.check_content(world, self)?;
        self.launches.check_content(world, self)?;
        self.queued.check_content(world, self, None)?;
        self.past_attacks.check_empty(world)?;
        self.cargo.check_content(world, self)?;
        self.selections.check_content(world, self)?;
        let prior = super::Selections::capture(
            world,
            &crate::world::unit::UnitsById::read(world),
            self.player,
            &mut Default::default(),
            false,
        )?;
        if !prior.is_empty() {
            return Err("destination has live selections");
        }
        if !super::Activity::capture(world, self.player)?.is_empty() {
            return Err("destination has pending unit activity");
        }
        if let Some(order) = &self.placement {
            order.check_empty(world)?;
            order.check_footprints(world, &self.rows)?;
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
                    || crate::units::ffi::UnitLookup::Held.resolve_in(world, id.raw()).is_some()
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
        for (&id, row) in self.rows.iter().filter(|(_, row)| row.is_ghost()) {
            if world.unit_store.contains(id.raw())
                || crate::units::ffi::UnitLookup::Held.resolve_in(world, id.raw()).is_some()
                || world.units().id_by_saved(id).is_some()
            {
                return Err("conflicting ghost registration");
            }
            plan.push((id, row, row.stats(world)?, row.command(world)?));
        }
        if plan.len() != self.rows.len() {
            return Err("missing owner list head");
        }

        let mut models = super::models::Plan::resolve(world, &self.rows)?;

        // All recoverable errors precede publication. Each new node links
        // directly to the previous allocation, even if IDs are unordered.
        let mut dying = Vec::new();
        let mut previous = None;
        for (id, row, stats, command) in plan {
            let b = &row.binding;
            let complex = row.idle.is_some();
            let mut u = Box::new(Unit::new(complex));
            u.rts.unit_id = id.raw();
            u.rts.player = Some(b.owner);
            u.rts.object_kind = if complex { ObjectKind::ComplexUnit } else { ObjectKind::Unit };
            u.rts.previous = previous;
            u.unit.unit_class = b.class.as_ref().map(|c| c.id);
            u.unit.stats = stats;
            // The goal queues it rebuilds name their unit.
            world.units_mut().name(&mut u);
            row.apply(&mut u, command);
            models.apply(id, &mut u);
            let units = world.units_mut();
            let (key, _) = units.insert(u, false);
            // Retired attackers are deliberately absent from the live ID index.
            if row.dying {
                dying.push(key);
            }
            let handle = units.key_of(key).expect("a new unit has a handle");
            if complex {
                units.get_mut(key).unwrap().unit.complex_unit = Some(key);
            }
            if row.is_ghost() {
                // The base reference was temporary during native load.
                // Rebuild only the incoming references validated above.
                units.set_holders(key, 0);
                if complex {
                    let unit = units.get_mut(key).unwrap();
                    unit.rts.tile_node = Some(key);
                    unit.tile_node = Some(Default::default());
                }
                world.unit_ids.register(id.raw(), handle);
                continue;
            }
            if b.registered {
                units.register_saved_id(id, key);
            }
            if let Some(prev) = previous {
                units.get_mut(prev).unwrap().rts.next = Some(key);
            }
            previous = (!b.last).then_some(key);
            let seat = world.player_mut(b.owner).unwrap();
            if b.first {
                seat.objects.first_unit = Some(handle);
            }
            if b.last {
                seat.objects.last_unit = Some(handle);
            }
            seat.rts.unit_count += 1;
            let bucket = &mut seat.buckets[id.sequence() as usize & 0x7f];
            if bucket.count == 0 {
                bucket.first = Some(handle);
            }
            bucket.count += 1;
        }
        if self.player.is_none() || self.placement.is_some() {
            let ids = crate::world::unit::UnitsById::read(world);
            if let Some(order) = &self.placement {
                order.attach(world, &ids);
            }
            if self.player.is_none() {
                if self.patrols.present() {
                    self.patrols.apply(world, &ids);
                }
                self.past_attacks.install(world);
                self.selections.restore(world, &ids, &prior);
                self.cargo.restore(world, &ids, None);
                self.restore_unit_links(world, &ids, None);
                self.restore_resources(world, &ids, None);
                self.queued.apply(world, &ids);
                self.pool.restore(world.units_mut());
            }
        }
        for (key, weight) in flight_controls {
            world.atcs_mut().get_mut(key).expect("validated air controller").used_cargo = weight;
        }
        for node in locks {
            world.tech_mut().fields_mut(node).is_allowed = false;
        }
        // Pool and holder restoration can reset an entry to Live.
        // Apply saved death state only after rebuilding those links.
        for key in dying {
            world.units_mut().mark_dying(key);
        }
        self.publish_units(world);
        if !self.activity.is_empty() {
            self.activity.restore(world);
        }
        Ok(())
    }

    // Rebuild live lookup and refresh the pinned record only after the
    // owner lists, handles, coordinates and spatial links are final.
    pub(super) fn publish_units(&self, world: &mut World) {
        for (&id, row) in &self.rows {
            if !row.binding.stored {
                continue;
            }
            let handle =
                world.units().id_by_saved(id).and_then(|key| world.units().key_of(key)).expect("registered unit");
            let owner = row.binding.owner;
            let player = world.player_key(owner);
            world.unit_ids.register(id.raw(), handle);
            crate::units::us_fill::insert(world, handle, Some((u32::from(owner.raw()), player)));
        }
    }
}

impl Row {
    pub(super) fn stats(&self, world: &World) -> Result<Option<StatsHandle>, &'static str> {
        let seat = world.player(self.binding.owner).ok_or("missing unit seat")?;
        let Some(class) = &self.binding.class else { return Ok(None) };
        let fields = &world.class(class.id).ok_or("missing unit class")?.fields;
        if fields.unit_type != class.kind
            || fields.category != class.category
            || (super::requires_complex_class(self.idle.as_ref(), fields) && fields.is_complex == 0)
        {
            return Err("unit class mismatch");
        }
        let Some(max_hp) = class.max_hp else { return Ok(None) };
        let &handle = seat.objects.upgrades.get(class.kind.index()).ok_or("missing upgrade slot")?;
        let stats = world.upgrade(handle).ok_or("missing unit upgrade")?;
        if stats.links.unit_class != Some(class.id) || stats.fields.max_hit_points != max_hp {
            return Err("unit upgrade mismatch");
        }
        Ok(handle)
    }
}
