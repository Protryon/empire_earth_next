//! The lists of units to be stepped, after a load.

use super::*;

pub(super) fn restored_unit(world: &crate::World, id: u32) -> Option<UnitHandle> {
    if let Some(view) = crate::world::WorldView::from_world(world) {
        return super::super::uu_cases::world_unit_in_view(world, view.header(), id);
    }
    let saved = crate::ids::SavedUnitId::new(id);
    if let Some(player) = saved.player().and_then(|slot| world.player(slot)) {
        let bucket = player.buckets[id as usize & 127];
        return super::super::player_units::find_bucket_unit(world.units(), bucket, id);
    }
    // A standalone arena can load the serialized ID index before
    // installing the owner records. Never override a published roster.
    world.units().get_by_saved(saved).filter(|unit| unit.rts.unit_id == id)?.key()
}

/// A standalone load can have installed owner buckets before registering
/// live IDs. Resolve the previous holders the same way when reloading an
/// already restored list, or each load would retain those entries again.
pub(super) fn stepped_handles(world: &crate::World, list: StepList) -> Vec<Option<UnitHandle>> {
    if crate::world::WorldView::from_world(world).is_some() {
        return active_ffi::active_handles_in(world, list);
    }
    active_ffi::active_list_in(world, list)
        .into_iter()
        .map(|id| {
            let live = super::super::ffi::UnitLookup::Live.resolve_in(world, id);
            live.or_else(|| restored_unit(world, id))
        })
        .collect()
}

/// Diagnostics and last dereferences run after the edit. Only a last
/// dereference needs to resume the unfinished step list.
pub(crate) struct WorldPause {
    pub(super) warnings: String,
    pub(super) resume: Option<(FinalRelease, Box<StepRestore>)>,
}

impl WorldPause {
    pub(super) fn warnings(warnings: String) -> Option<Self> {
        (!warnings.is_empty()).then_some(Self { warnings, resume: None })
    }

    pub(crate) fn finish(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<Box<StepRestore>> {
        for line in self.warnings.split_inclusive('\n') {
            ee_base::error::debug_out(line.as_bytes());
        }
        let (release, steps) = self.resume?;
        #[cfg(not(test))]
        release.finish(owner, sim_world);
        #[cfg(test)]
        {
            let _ = owner;
            panic!("unit fixtures must intercept the final release {release:?} before resuming list {}", steps.index);
        }
        #[cfg(not(test))]
        Some(steps)
    }
}

/// Keep the old list published while a destructor runs. Pending entries
/// own one holder, stepped entries own another for the active set.
struct ListChange {
    list: StepList,
    order: Vec<UnitId>,
    previous: Vec<UnitId>,
    removed: std::vec::IntoIter<UnitId>,
    deactivate: Option<u32>,
}

impl ListChange {
    pub(super) fn begin(world: &crate::World, list: StepList, saved: &[u32], warnings: &mut String) -> Self {
        Self::resolved(world, list, saved, warnings, restored_unit)
    }

    fn resolved(
        world: &crate::World,
        list: StepList,
        saved: &[u32],
        warnings: &mut String,
        resolve: impl Fn(&crate::World, u32) -> Option<UnitHandle>,
    ) -> Self {
        let mut order = Vec::with_capacity(saved.len());
        for &id in saved {
            let key = resolve(world, id)
                .and_then(|handle| world.units().id_of_handle(handle))
                .filter(|&key| world.units().get(key).is_some_and(|unit| unit.rts.object_kind.is_complex()));
            if let Some(key) = key {
                if !order.contains(&key) {
                    order.push(key);
                }
            } else {
                let _ = writeln!(warnings, "EEPWorldHelper: saved stepped unit {id} is not in the loaded game");
            }
        }
        let previous: Vec<_> =
            stepped_handles(world, list).into_iter().filter_map(|unit| world.units().id_of_handle(unit?)).collect();
        let removed = previous.iter().copied().filter(|key| !order.contains(key)).collect::<Vec<_>>().into_iter();
        Self { list, order, previous, removed, deactivate: None }
    }

    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<FinalRelease> {
        let stepped = self.list == StepList::Update;
        loop {
            if let Some(id) = self.deactivate.take() {
                active_ffi::set_active_in(world, id, false);
            }
            let Some(key) = self.removed.next() else { break };
            let Some(unit) = world.units().get(key) else { continue };
            let handle = unit.key();
            self.deactivate = stepped.then_some(unit.rts.unit_id);
            for _ in 0..=usize::from(stepped) {
                if let Some(release) = FinalRelease::take(world, handle) {
                    return Some(release);
                }
            }
        }
        let mut ids = Vec::with_capacity(self.order.len());
        for &key in &self.order {
            // A prior destructor can retire this generation.
            let Some(unit) = world.units().get(key) else { continue };
            let id = unit.rts.unit_id;
            ids.push(id);
            if !self.previous.contains(&key) {
                world.units_mut().add_holder(key);
                if stepped {
                    world.units_mut().add_holder(key);
                    active_ffi::set_active_in(world, id, true);
                }
            }
        }
        active_ffi::active_set_list_in(world, self.list, &ids);
        None
    }
}

pub(crate) struct StepRestore {
    lists: [Vec<u32>; 3],
    index: usize,
    current: Option<ListChange>,
}

impl StepRestore {
    // The portable archive publishes lookup IDs before activity. A just
    // removed projectile still owns active references but has no bucket.
    pub(crate) fn portable(world: &mut crate::World, lists: &[Vec<u32>; 3]) {
        for (kind, ids) in StepList::SAVE_ORDER.into_iter().zip(lists) {
            let mut warnings = String::new();
            let mut change = ListChange::resolved(world, kind, ids, &mut warnings, |w, id| {
                super::super::ffi::UnitLookup::Live.resolve_in(w, id)
            });
            assert!(warnings.is_empty() && change.advance(world).is_none(), "validated portable unit activity");
        }
    }

    pub(crate) fn new(lists: [Vec<u32>; 3]) -> Self {
        Self { lists, index: 0, current: None }
    }

    pub(crate) fn advance(mut self, world: &mut crate::World, mut warnings: String) -> Option<WorldPause> {
        while let Some(&list) = StepList::SAVE_ORDER.get(self.index) {
            let current = self
                .current
                .get_or_insert_with(|| ListChange::begin(world, list, &self.lists[self.index], &mut warnings));
            if let Some(release) = current.advance(world) {
                return Some(WorldPause { warnings, resume: Some((release, Box::new(self))) });
            }
            self.current = None;
            self.index += 1;
        }
        let forgotten = crate::app::active::start_forgotten(world);
        if forgotten != 0 {
            let _ =
                writeln!(warnings, "EEPWorldHelper: {forgotten} placed units were in no saved list: they move again");
        }
        WorldPause::warnings(warnings)
    }
}

impl Pending {
    /// The native candidate has owner buckets and detached complex nodes,
    /// but no initial placement sweep. Validate every row before linking
    /// anything. A chain entry borrows its node and acquires no holder.
    pub(in crate::units) fn stage_unit_order(self, world: &mut crate::World) -> Result<(), &'static str> {
        let Self::UnitOrder(chain, lists) = self else { return Err("missing native unit order") };
        if world.units().first_placed().is_some()
            || !world.update_order.is_empty()
            || !world.active_lists.active.is_empty()
            || !world.active_lists.activate.is_empty()
            || !world.active_lists.deactivate.is_empty()
        {
            return Err("native unit order requires fresh lists");
        }
        let order = checked_chain(&chain, |id| {
            let handle = restored_unit(world, id)?;
            let key = world.units().id_of_handle(handle)?;
            let unit = world.units().get(key)?;
            let node = unit.tile_node?;
            (unit.rts.is_valid && unit.rts.tile_node == Some(key) && node == Default::default())
                .then_some((handle, unit.rts.tile_or_far()[0]))
        })
        .ok_or("invalid native unit chain")?;
        let mut steps = Vec::with_capacity(lists.len());
        for (list, ids) in StepList::SAVE_ORDER.into_iter().zip(&lists) {
            let change = ListChange::begin(world, list, ids, &mut String::new());
            if change.order.len() != ids.len() {
                return Err("invalid native stepped unit");
            }
            steps.push(change);
        }
        link_chain(world, order);
        // No previous members can require a last release or a callback.
        for mut change in steps {
            if change.advance(world).is_some() {
                return Err("unexpected native unit release");
            }
        }
        Ok(())
    }

    pub(crate) fn apply(self, world: &mut crate::World) -> Option<WorldPause> {
        let mut warnings = String::new();
        match self {
            Self::UnitOrder(chain, lists) => {
                if !restore_chain(world, &chain) {
                    warnings.push_str(
                        "EEPWorldHelper: the loaded units are not the saved ones: their order is the load's\n",
                    );
                }
                return StepRestore::new(lists).advance(world, warnings);
            }
            Self::Forests(forests) => {
                let manager = world.continent_record.clone();
                if !restore_forests(world, manager.as_deref(), &forests, ForestLayout::Rebuilt) {
                    warnings.push_str(
                        "EEPWorldHelper: a rebuilt forest is not the saved one: its renewal is the saved forest's\n",
                    );
                }
            }
            Self::TileOrder(tiles) => {
                let map = restore_map(world);
                let other = TileLists::restore(world, map, &tiles);
                if other != 0 {
                    let _ = writeln!(
                        warnings,
                        "EEPWorldHelper: {other} tiles hold other units than the saved ones: their order is the load's"
                    );
                }
            }
            Self::RegionOrder(regions) => {
                let other = restore_regions(world, &regions);
                if other != 0 {
                    let _ = writeln!(warnings,
                            "EEPWorldHelper: {other} map regions hold other units than the saved ones: their order is the load's");
                }
            }
            Self::PlayerRules(rows) => PlayerRules::restore(&rows, world),
            // (its game takes it before the first tick: `ModState::install`)
            Self::Mods(saved) => world.mods.stage(saved),
            Self::SharedMessages(saved) => world.scenario_mut().stage_messages(saved),
            Self::SharedFormations(state) => {
                if !state.restore(world) {
                    warnings.push_str(
                        "EEPWorldHelper: a player's loaded groups are not the saved ones: each keeps its own formation\n",
                    );
                }
            }
            Self::PlayerUnitOrder(orders) => {
                let count = crate::world::WorldView::from_world(world)
                    .map_or(crate::ids::PlayerId::MAX_SLOTS, |view| view.num_players() as usize);
                for (player, ids) in orders.iter().take(count).enumerate() {
                    if !super::super::player_roster::restore_order(world, player as u32, ids) {
                        let _ = writeln!(warnings,
                            "EEPWorldHelper: player {player}'s saved units are not its list's: their order is the load's");
                    }
                }
            }
        }
        WorldPause::warnings(warnings)
    }
}
