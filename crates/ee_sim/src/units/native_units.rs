//! Allocate in native player-bucket order. Publish the owner chains in
//! the independently saved PlayerUnitOrder order, without charging the
//! population ledger again or issuing any new IDs.
use super::{
    super::{NativeComplex, NativeRoster, NativeUnitBase},
    NativeSetup, Phase,
};
use crate::ids::{PlayerHandle, UnitHandle};
use crate::{
    ids::{ActionHandle, PlayerId, SavedUnitId, StatsHandle},
    save_versions::LoadSource,
    units::{
        cu_life,
        dop_records::{RecordEdit, RecordUpdate},
        eu_more,
        player_objects::EE_UNITS_PLAYER_UNIT_BUCKETS,
        player_roster::{self, PlayerOrder},
        player_units, script, unit_load, us_fill,
    },
    world::Unit,
    World,
};

impl NativeSetup {
    pub fn unit(&self, id: SavedUnitId) -> Option<&Unit> {
        self.world.units().get_by_saved(id)
    }

    pub fn action(&self, id: SavedUnitId) -> Option<u32> {
        script::registered_command(&self.world, self.unit(id)?.complex.mCommand)
    }

    /// Read the global chain and three step lists in native save order.
    pub fn unit_order(&self) -> super::super::SavedOrder {
        super::super::OrderSection::Units.capture(&self.world)
    }

    pub fn owner_order(&self, owner: PlayerId) -> Vec<u32> {
        player_roster::unit_ids(&self.world, u32::from(owner.raw()))
    }

    /// Replay may change the graphic on the owner's upgrade. Use the final
    /// link and the restored animation, without restarting the animation or
    /// replacing serialized scale, frame, and part angles with class defaults.
    pub(super) fn bind_unit_models(&mut self) -> Result<(), &'static str> {
        use crate::units::{cu_records::RecordQuery, host_fwd::ModelSource};

        for (state, _) in &self.pending.players {
            for (base, complex) in &state.staged.units {
                if complex.is_none() {
                    continue;
                }
                let unit = self.world.units().get_by_saved(base.id).ok_or("missing native model owner")?;
                let class = unit.unit.mUnitClass.and_then(|id| self.world.class(id));
                let graphic = crate::units::uu_body::linked_graphic(&self.world, unit, class).raw();
                let mounts = self.world.graphics().lookup(graphic).map(|row| row.turret_mounts().len());
                let source = if unit.complex.mIsFoundation {
                    ModelSource::Foundation
                } else {
                    ModelSource::Part(graphic as u64, unit.complex.mAnimation as usize)
                };
                let target = source.resolve(&self.world, unit.key()).ok_or("missing native model target")?;
                let (id, placement) = target.replace();
                let unit = self.world.units_mut().get_mut(id).ok_or("stale native model owner")?;
                placement.install_restored(unit, mounts);
            }
        }
        Ok(())
    }

    /// EEWorld::NotifyPlayersLoaded works in owner-list order, after
    /// reference repair. The saved fractions occupy the same words as
    /// the resulting amounts, so running this pass twice is invalid.
    pub fn finish_units(mut self) -> Result<Self, &'static str> {
        if self.phase != Phase::Linked {
            return Err("native unit finish requires linked units");
        }
        if self.terrain.is_some() {
            self.restore_unit_sight()?;
        }
        self.retry_pending_paths()?;
        for (state, _) in &self.pending.players {
            let owner = state.staged.player.player;
            let handle = self.world.player_key(owner).ok_or("missing native unit player")?;
            let mut units = crate::units::player_rest::LoadUnits::new(handle, self.version);
            if units.advance(&mut self.world).is_some() {
                return Err("legacy native foundation media required");
            }
        }
        self.elect_herd_leaders()?;
        if self.terrain.is_some() {
            self.restart_units()?;
        }
        self.phase = Phase::Finished;
        Ok(self)
    }

    /// StartGame restarts sight in global placement order, after technology
    /// bonuses and before FinishLoad. Sight can remove remembered images
    /// but cannot alter the placed units supplying these footprints.
    fn restore_unit_sight(&mut self) -> Result<(), &'static str> {
        use crate::units::{player_body, sight_host::PreparedSight};
        use crate::world::game_hooks::WorldStore;

        let reveal = crate::units::tile_sight_host::NativeReveal::prepare(&self.world);
        let mut sights = Vec::new();
        for entry in super::super::placed_units(&self.world) {
            let unit = entry.ok_or("missing native sight source")?;
            if let Some(sight) = PreparedSight::complex(&self.world, unit.as_handle(), None) {
                sights.push(sight);
            }
        }
        let mut candidate = std::mem::take(&mut self.world);
        candidate.native_restore = true;
        let store = WorldStore::new(candidate);
        if let Some(reveal) = reveal {
            store.update(|world| reveal.run(&store, world));
        }
        for (sight, location) in sights {
            store.update(|world| sight.run(&store, location, true, world));
        }
        self.world = store.into_world();
        self.world.native_restore = false;
        let map = self.world.map_mut().ok_or("missing native sight map")?;
        player_body::copy_visibility(map, self.pending.seats.local.index());
        Ok(())
    }

    /// Like StartGame, finish every player's town and patrol work before
    /// removing stranded units. Only pending orders and deaths can reenter.
    /// Keep the common case on the borrowed candidate and recompute planet
    /// membership from the final tile list, before live overrides are applied.
    fn restart_units(&mut self) -> Result<(), &'static str> {
        use crate::units::{group_host::GameGroups, player_body, player_lists::PlayerList, town_split, uu_cloak};
        use crate::world::game_hooks::WorldStore;

        for pass in [PlayerList::Repatrol, PlayerList::Stranded] {
            for (state, _) in &self.pending.players {
                let id = state.staged.player.player;
                let player = self.world.player(id).ok_or("missing native restart player")?;
                let handle = player.handle();
                let pending = !player.lists.as_deref().ok_or("missing native restart lists")?[pass].is_empty();
                if pass == PlayerList::Repatrol {
                    town_split::restart(&mut self.world, handle);
                }
                if !pending {
                    continue;
                }
                let store = WorldStore::new(std::mem::take(&mut self.world));
                let mut groups = GameGroups::for_owner(&store);
                if pass == PlayerList::Repatrol {
                    store.update(|world| player_body::restore_patrols(&mut groups, handle, world));
                } else {
                    store.update(|world| player_body::kill_stranded_units(&mut groups, handle, world));
                }
                self.world = store.into_world();
                if self.world.has_outputs() {
                    return Err("native unit restart requires external delivery");
                }
            }
        }
        uu_cloak::update_land_continents(&mut self.world);
        Ok(())
    }

    /// Replay the first-tick per-unit overrides after FinishLoad. The
    /// owner bucket is the live lookup used by the game's deferred pass.
    /// Copy saved angles only into slots retained by the installed layout.
    pub fn apply_unit_overrides(mut self) -> Result<Self, &'static str> {
        if self.phase != Phase::Finished {
            return Err("native unit overrides require finished units");
        }
        for (state, _) in &self.pending.players {
            let owner = state.staged.player.player;
            for (base, complex) in &state.staged.units {
                let Some(cx) = complex else { continue };
                let player = self.world.player(owner).ok_or("missing native override owner")?;
                let bucket = player.buckets[base.id.sequence() as usize % EE_UNITS_PLAYER_UNIT_BUCKETS];
                let current = player_units::find_bucket_unit(self.world.units(), bucket, base.id.raw());
                let unit = self.world.units().get_by_saved(base.id).ok_or("missing native override unit")?;
                let handle = unit.as_handle();
                let angles = crate::units::dop_load::live_apply(
                    &mut self.world,
                    handle,
                    UnitHandle::opt_u64(current),
                    cx.live.clone(),
                )
                .ok_or("stale native unit override")?;
                angles.apply(&mut self.world);
            }
        }
        self.phase = Phase::Overrides;
        Ok(self)
    }

    /// Stage owner links and center memberships after arena allocation.
    /// Keep action starts, live-state overrides and goal references pending
    /// until the corresponding restore passes. No tick can observe a hit
    /// fraction as hit points.
    pub fn stage_units(mut self, roster: &NativeRoster) -> Result<Self, &'static str> {
        let world = &mut self.world;
        if self.phase != Phase::Players
            || !world.units().is_empty()
            || roster.players.len() != self.pending.players.len()
        {
            return Err("native units require empty matching seats");
        }
        for ((state, _), order) in self.pending.players.iter().zip(&roster.players) {
            let staged = &state.staged;
            let owner = staged.player.player;
            if order.len() != staged.units.len() {
                return Err("native owner count mismatch");
            }
            staged.player.check_chain(order)?;
            for (base, complex) in &staged.units {
                allocate(world, owner, base, complex.as_deref())?;
            }
            link(world, owner, order)?;
        }
        super::native_cp::queue_timers(world, &roster.timers);
        super::super::native_ghosts::install(world, roster)?;
        super::native_cp::queue_resources(world, roster)?;
        // A resource center may name another seat. None are resolved
        // until every arena entry has both its saved ID and live index.
        for (state, computer) in &self.pending.players {
            for (base, complex) in &state.staged.units {
                if let Some(cx) = complex {
                    let key = world.units().id_by_saved(base.id).ok_or("missing native queue owner")?;
                    cx.stage_queues(world, key)?;
                }
            }
            if let Some(ai) = computer {
                ai.stage_centers(world, state.staged.player.player)?;
            }
        }
        // First-tick references name generated slots, which do not exist
        // until the owner's repair tail runs in stage_links.
        world.fixups.restore_areas(roster.areas.clone());
        self.stage_placement(roster)?;
        self.install_images()?;
        self.unit_order.take().ok_or("missing native unit order")?.stage_unit_order(&mut self.world)?;
        self.phase = Phase::Units;
        Ok(self)
    }
}

fn allocate(
    world: &mut World,
    owner: PlayerId,
    base: &NativeUnitBase,
    complex: Option<&NativeComplex>,
) -> Result<(), &'static str> {
    let id = base.id;
    if id.player() != Some(owner) || world.units().id_by_saved(id).is_some() || base.complex != complex.is_some() {
        return Err("invalid native allocation");
    }
    let player = world.player_handle(owner);
    let class = world.class(base.class).ok_or("unknown native unit class")?;
    if class.fields.mUnitType as usize != base.class.index()
        || !crate::units::player_save::class_fits(Some((class.fields.mUnitType, class.fields.mIsComplex)), base.complex)
    {
        return Err("incompatible native unit class");
    }
    // SavedPose starts the action before the remainder of the stream
    // overwrites cloak flags, its timer and mU32C. Bind the command without
    // repeating that transition against the already restored fields.
    let mut command = None;
    if let Some(cx) = complex {
        let find = |id: u32| script::class_action(world, class, id as i32);
        match unit_load::saved_action(cx.action, |id| find(id) != 0) {
            Some(action) => {
                command = ActionHandle::from_u64(find(action as u32));
                if command.is_none() {
                    return Err("missing native idle action");
                }
            }
            None if matches!(cx.action, 0 | u32::MAX) => {}
            None => return Err("unknown saved unit action"),
        }
    }
    let collision = cu_life::CollisionFlags::read(&class.fields);
    let citizen = cu_life::citizen_category(class.fields.mCategory);
    let class = class.as_handle();
    let handle = if complex.is_some() {
        let unit = eu_more::publish_complex(world);
        eu_more::init_complex(world, unit, Some(class), PlayerHandle::from_u64(player));
        unit
    } else {
        eu_more::create_simple(world, Some(class), [-10000; 2], PlayerHandle::from_u64(player))
    };
    let key = world.units().id_of_handle(handle).ok_or("missing native allocation")?;
    let unit = world.units().get(key).ok_or("stale native allocation")?;
    if unit.rts.mPlayer != Some(owner)
        || unit.unit.mUnitClass != Some(base.class)
        || world.upgrade(StatsHandle::opt_u64(unit.unit.mStats)).and_then(|stats| stats.class_id()) != Some(base.class)
    {
        return Err("missing native class binding");
    }
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.rts.mUnitID = id.raw();
    [unit.rts.mTileX, unit.rts.mTileY] = base.tile;
    unit.rts.mIsQueuedForDelete = base.queued_for_delete;
    unit.rts.mIsValid = base.valid;
    unit.unit.mResourceAmount = base.resource_amount;
    unit.unit.mResourceType = base.resource_type;
    unit.unit.mHitPoints = base.hit_fraction.to_bits() as i32;
    if let Some(cx) = complex {
        unit.complex.clone_from(&cx.fields);
        // Live loading constructs the unit before reading its fields.
        // Restore only the omitted flags, never class defaults for saved
        // capacity, radius, or deletability.
        collision.apply(&mut unit.complex);
        unit.complex.mIsCitizen = citizen;
        unit.complex.mCommand = command;
        unit.physical_model.location = cx.location;
        unit.physical_model.frame = cx.frame;
        unit.pending_load_refs = Some(cx.refs.clone());
        unit.waypoints = Some(cx.waypoints.clone());
        RecordEdit::Scale { saved: cx.scale, source: LoadSource::SavedGame }.apply(world, handle);
        RecordEdit::LauncherClass(cx.launcher).apply(world, handle);
        if !matches!(cx.launcher, 0 | u32::MAX) && world.units().get(key).unwrap().complex.mLauncherClass.is_none() {
            return Err("missing native launcher class");
        }
    }
    if base.queued_for_delete {
        Some(handle)
            .and_then(|unit| player_units::queue_kill_in(world, player, unit, true))
            .ok_or("missing native kill queue")?;
    }
    world.unit_ids.register(id.raw(), handle.raw());
    us_fill::insert(world, handle, Some((u32::from(owner.raw()), PlayerHandle::from_u64(player))));
    Ok(())
}

fn link(world: &mut World, owner: PlayerId, order: &[SavedUnitId]) -> Result<(), &'static str> {
    if order.is_empty() {
        return Ok(());
    }
    let mut counts = [0u32; EE_UNITS_PLAYER_UNIT_BUCKETS];
    let mut units = Vec::with_capacity(order.len());
    let mut heads = Vec::new();
    for &id in order {
        let handle = world.units().get_by_saved(id).and_then(|unit| unit.key()).ok_or("missing native owner member")?;
        let bucket = id.sequence() as usize % counts.len();
        if counts[bucket] == 0 {
            heads.push((bucket, handle));
        }
        counts[bucket] += 1;
        units.push(handle);
    }
    let player = world.player_mut(owner).ok_or("missing native owner")?;
    player.rts.mUnitCount = order.len() as u32;
    for (bucket, count) in player.buckets.iter_mut().zip(counts) {
        bucket.count = count;
    }
    let handle = player.handle();
    player_roster::publish_order(world, handle, PlayerOrder { units, heads });
    Ok(())
}
