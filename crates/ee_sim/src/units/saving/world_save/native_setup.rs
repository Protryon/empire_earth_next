//! Native controller and technology setup. A staged game deliberately
//! exposes individual records only. No owner can tick a partially linked
//! roster while units, group members and AI references are pending.
use super::{NativeHeader, NativePlayerState, NativePlayers, NativeResearch};
use crate::save_versions::SaveVersion;
use crate::{
    ids::{ClassId, PlayerId, SavedUnitId, TechTreeId, UnitId},
    tech::nodes::EeTechTreeFields,
    units::{
        dop_repair::links,
        improvement,
        player_body::{game::Construction, InstallPlayer, NewKind, TreeBinding},
        player_objects::CivilizationFile,
        players,
    },
    wide_text::WideText,
    world::{Player, UnitClassUpgrade},
    World,
};

#[path = "native_areas.rs"]
mod native_areas;
#[path = "native_calamities.rs"]
mod native_calamities;
#[path = "native_cp.rs"]
mod native_cp;
#[path = "native_effects.rs"]
mod native_effects;
#[path = "native_images.rs"]
mod native_images;
#[path = "native_paths.rs"]
mod native_paths;
#[path = "native_placement.rs"]
mod native_placement;
#[path = "native_scenario.rs"]
mod native_scenario;
#[path = "native_session.rs"]
mod native_session;
pub use native_session::{NativeSample, NativeSession};
#[path = "native_technologies.rs"]
mod native_technologies;
#[path = "native_terrain.rs"]
mod native_terrain;
pub use native_terrain::NativeTerrain;
#[path = "native_units.rs"]
mod native_units;
#[path = "native_weather.rs"]
mod native_weather;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Players,
    Units,
    Linked,
    Finished,
    Overrides,
    Repaired,
    Verified,
}

pub struct NativeSetup {
    pub(super) footprints: Vec<crate::app::storm::archive::SavedFootprint>,
    terrain: Option<native_terrain::TerrainInputs>,
    counters: [u32; 8],
    phase: Phase,
    calamities_staged: bool,
    version: SaveVersion,
    time_of_day: f32,
    round: Option<crate::scenario::round::OfflineRound>,
    unit_order: Option<super::Pending>,
    pending_trim: Vec<SavedUnitId>,
    pending_event_sight: Vec<(PlayerId, [i32; 2])>,
    weather: Option<crate::units::tick_driver::WeatherManager>,
    world: World,
    pending: NativePlayers,
}

impl Drop for NativeSetup {
    fn drop(&mut self) {
        for vm in crate::ai::next_game::detach_native_strategies(&mut self.world) {
            vm.close();
        }
    }
}

impl NativeSetup {
    /// Install the saved effect counter before any repaired order creates
    /// a new effect. Storm geometry belongs to the later weather pass.
    pub fn stage_projectiles(mut self, bytes: &[u8]) -> Result<Self, &'static str> {
        if self.phase != Phase::Units {
            return Err("native effects require installed units");
        }
        self.footprints = self.world.restore_native_effects(bytes, self.version)?;
        Ok(self)
    }

    /// Restore references only after all saved owners are registered.
    /// Repairs acquire holders, so this pass cannot be repeated. An error
    /// drops the entire private candidate, including earlier acquisitions.
    pub fn stage_links(mut self) -> Result<Self, &'static str> {
        if self.phase != Phase::Units {
            return Err("native links require fresh installed units");
        }
        // StartGame suspends automatic unit sight while it reapplies
        // technologies and repairs links. Active alerts add sight explicitly.
        self.world.sight_updates_enabled = false;
        self.apply_technologies()?;
        for (state, _) in &self.pending.players {
            let player = self.world.player_key(state.staged.player.player).ok_or("missing native player")?;
            let seat = self.world.player_key(state.staged.player.player).ok_or("missing native civilization owner")?;
            native_technologies::reapply(&mut self.world, seat)?;
            let order = self.owner_order(state.staged.player.player);
            let records: std::collections::BTreeMap<_, _> =
                state.staged.units.iter().filter_map(|(base, record)| Some((base.id, record.as_deref()?))).collect();
            for raw in order {
                let saved = SavedUnitId::new(raw);
                let Some(record) = records.get(&saved) else { continue };
                let key = self.world.units().id_by_saved(saved).ok_or("missing native repair owner")?;
                links::stage_cargo(&mut self.world, key)?;
                if super::native_queues::repair_queues(&mut self.world, key, self.version)? {
                    // The live tail trims automatic waypoints after rebuilding effects.
                    self.pending_trim.push(saved);
                }
                links::stage_parts(&mut self.world, key)?;
                super::native_queues::repair_research(&mut self.world, key)?;
                links::Resource::Gathered.stage(&mut self.world, key)?;
                super::native_contacts::repair_contacts(&mut self.world, key, record)?;
                links::stage_owner_and_mine(&mut self.world, key)?;
                links::stage_held(&mut self.world, key)?;
                let unit = self.world.units().get(key).ok_or("missing native behavior owner")?;
                let class = unit.unit.unit_class.and_then(|class| self.world.class(class));
                let behavior = crate::units::dop_repair::restored_behavior(&self.world, unit, class, self.version)
                    .ok_or("missing native unit behavior")?;
                self.world.units_mut().get_mut(key).unwrap().complex.behavior = Some(behavior);
                links::Resource::Last.stage(&mut self.world, key)?;
            }
            state.stage_patrols(&mut self.world)?;
            crate::units::atc::restore_native(&mut self.world, player, &state.air)?;
            state.link_herds(&mut self.world)?;
            state.stage_groups(&mut self.world)?;
            let owner = state.staged.player.player;
            let sight = state.stage_events(&mut self.world)?;
            if self.terrain.is_some() {
                super::native_events::restore_sight(&mut self.world, owner, self.pending.seats.local, &sight)?;
            } else {
                self.pending_event_sight.extend(sight.into_iter().map(|tile| (owner, tile)));
            }
            state.copy_selection(&mut self.world)?;
            crate::units::player_body::repair_town_techs(&mut self.world, player)
                .ok_or("missing native town technologies")?;
        }
        self.restore_effects()?;
        // Controllers may retain other seats' units. Finish every player's
        // own links first, including groups and pending alert records.
        for (state, computer) in &self.pending.players {
            if let Some(ai) = computer {
                ai.stage_controller(&mut self.world, state.staged.player.player)?;
            }
        }
        if self.terrain.is_some() {
            self.restore_cp()?;
            self.restore_paths()?;
        }
        self.apply_deferred()?;
        self.bind_unit_models()?;
        // Generated fields replace the animation model after link repair.
        self.world.install_offline_farms();
        self.world.sight_updates_enabled = true;
        self.phase = Phase::Linked;
        Ok(self)
    }

    pub fn teams(&self) -> &[Vec<PlayerId>] {
        crate::app::teams_ffi::all_in(&self.world)
    }

    pub fn population_rules(&self) -> crate::units::player_econ::PopulationRules {
        self.world.population_rules.expect("staged native match rules")
    }

    /// Staging without terrain defers these counts until a map is available.
    /// Run restore then resolve with the saved seed, before the first input
    /// batch. The candidate remains private even after these phases succeed.
    pub fn apply_first_tick_repairs(mut self) -> Result<Self, &'static str> {
        use crate::world::game_hooks::{LoadQueue, WorldStore};

        if self.phase != Phase::Overrides || self.terrain.is_none() {
            return Err("native repairs require terrain and unit overrides");
        }
        let store = WorldStore::new(std::mem::take(&mut self.world));
        let diagnostic = store.update(|world| LoadQueue::records_for(&store, world).next());
        self.world = store.into_world();
        if diagnostic.is_some() {
            return Err("unexpected host record during native repairs");
        }
        if self.world.loaded_seed.is_some() || !self.world.fixups.is_empty() || !self.world.restorables.is_empty() {
            return Err("incomplete native load repairs");
        }
        // The native links, including deferred repairs, now own their
        // references. Discard only the temporary ID buffers for the staged
        // complex units. A later checkpoint must reject genuinely pending
        // links instead of treating every native unit as mid-load.
        for (state, _) in &self.pending.players {
            for (base, complex) in &state.staged.units {
                if complex.is_none() {
                    continue;
                }
                if let Some(key) = self.world.units().id_by_saved(base.id) {
                    self.world.units_mut().get_mut(key).unwrap().pending_load_refs = None;
                }
            }
        }
        self.phase = Phase::Repaired;
        Ok(self)
    }

    /// Only the complete archive path can authorize a session handoff.
    /// The independently callable diagnostics stop at Repaired.
    pub(super) fn verify(mut self, archive: &super::NativeChunks) -> Result<Self, &'static str> {
        if self.phase != Phase::Repaired
            || !self.pending_trim.is_empty()
            || !self.pending_event_sight.is_empty()
            || !self.footprints.is_empty()
        {
            return Err("unfinished native restore work");
        }
        if self.world.has_outputs() {
            return Err("unexpected native host outputs after repairs");
        }
        if self.save_checksum(archive.seed, archive.checksum.verbose)? != archive.checksum {
            return Err("native save checksum mismatch");
        }
        self.phase = Phase::Verified;
        Ok(self)
    }

    /// EEPChecksum includes the initial UI seed, independent of the saved
    /// physics RNG. Iterate the saved slots, including the neutral seat.
    pub fn save_checksum(
        &self,
        seed: u32,
        verbose: bool,
    ) -> Result<ee_base::error::checksum::ErrorChecksum, &'static str> {
        if !matches!(self.phase, Phase::Repaired | Phase::Verified) {
            return Err("native checksum requires completed repairs");
        }
        let mut checksum = ee_base::error::checksum::ErrorChecksum::new(verbose);
        for (state, _) in &self.pending.players {
            let player = self.player(state.staged.player.player).ok_or("missing native checksum player")?;
            let pending = crate::units::player_rest::checksum(&self.world, player.handle(), &mut checksum);
            for (label, value) in pending.verified() {
                checksum.add(label, value);
            }
        }
        checksum.add(b"RTSWorld", self.pending.seats.count as u32);
        checksum.add(b"EEWorld", seed);
        Ok(checksum)
    }

    pub fn physics_tick(&self) -> u32 {
        self.world.saved_physics().current_tick
    }

    pub fn gameplay_seed(&self) -> u32 {
        self.world.gameplay_seed()
    }

    pub fn pending_event_sight(&self) -> &[(PlayerId, [i32; 2])] {
        &self.pending_event_sight
    }

    pub fn pending_waypoint_trims(&self) -> &[SavedUnitId] {
        &self.pending_trim
    }

    pub fn saved_id(&self, key: UnitId) -> Option<SavedUnitId> {
        self.world.units().get(key).map(|unit| SavedUnitId::new(unit.rts.unit_id))
    }

    pub fn pending(&self) -> &NativePlayers {
        &self.pending
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.world.player(id)
    }

    pub fn upgrade(&self, id: PlayerId, class: ClassId) -> Option<&UnitClassUpgrade> {
        self.world.upgrade(*self.player(id)?.objects.upgrades.get(class.index())?)
    }

    pub fn research(&self, id: PlayerId) -> Option<&EeTechTreeFields> {
        Some(self.world.tech().tree_fields(self.player(id)?.objects.technologies?))
    }
}

impl NativePlayers {
    /// Consume a fresh class world from NativeCatalog::build_world. Discard
    /// the whole candidate on error, including any already registered seats.
    pub fn stage(
        self,
        mut world: World,
        header: &NativeHeader,
        start: &super::NativeStart,
        physics: &[u8],
    ) -> Result<NativeSetup, &'static str> {
        if world.players().next().is_some()
            || world.tech().existing_global_tree().is_none()
            || world.unit_classes().is_empty()
        {
            return Err("native players require a fresh class world");
        }
        if header.maximum != self.seats.maximum || self.seats.count != self.players.len() {
            return Err("native setup seat mismatch");
        }
        // Player installation queues fixups. Load the clock and stream while the
        // candidate is still fresh and before path lookup requires match timing.
        let counters = world.restore_native_clock(physics, start.speed, header.version)?;
        // Research and controller repair both draw before the first input. Replay
        // the seed from the physics chunk when the deferred queue starts.
        world.set_loaded_seed(Some(world.gameplay_seed()));
        world.standalone_options =
            Some(crate::app::options_fields::EeAppOptionsFields { victory: start.victory_enabled, ..header.options });
        let difficulty = header.options.difficulty;
        let classes = world.unit_classes().iter().count();
        let mut seats = Vec::with_capacity(self.seats.count);
        for (index, (state, computer)) in self.players.iter().enumerate() {
            let player = &state.staged.player;
            if player.player.index() != index
                || player.computer != computer.is_some()
                || player.upgrades.len() != classes
            {
                return Err("native setup player mismatch");
            }
            let seat_difficulty = computer.as_ref().and_then(|ai| ai.own_difficulty).map_or(difficulty, u32::from);
            if player.computer
                && (world.data().cp_behaviors[4].index != 4
                    || world.data().rules.game_options.difficulties.get(seat_difficulty as usize).is_none())
            {
                return Err("missing native controller inputs");
            }
            let handle = state.install(&mut world, seat_difficulty)?;
            seats.push(handle);
            if let Some(ai) = computer {
                crate::cp::player_game::stage_current(&mut world, handle, ai.town, &ai.fields, ai.running)?;
                // Preserve the saved AI level, including scenario overrides.
                let cp =
                    world.player_mut(player.player).and_then(|p| p.computer_mut()).ok_or("missing native computer")?;
                cp.objects.own_difficulty = ai.own_difficulty;
                cp.objects.default_name = ai.default_name;
            }
        }
        // EE-SIM resumes the saved local player as the server. Even a
        // directed order for another player's granary passes through the
        // sender's fast-selection state before resolving its target ID.
        let local = world.player_mut(self.seats.local).ok_or("missing native local player")?;
        local.rts.slot = crate::ids::NetSlot::Host.raw();
        // Each new seat opens an alert channel for the connected UI. There is
        // no display during private setup. Preserve the channel IDs for events.
        use crate::world::outputs::{Output, PlayerAlert};
        if world
            .take_outputs()
            .unwrap_or_default()
            .iter()
            .any(|event| !matches!(event, Output::PlayerAlert(PlayerAlert::Open(_))))
        {
            return Err("unexpected native player construction output");
        }
        super::native_limits::install(&mut world, &seats, &start.teams, start.population_limit, start.wonders_to_win)?;
        crate::units::player_diplomacy::restore_shared_sight(&mut world, &seats);
        Ok(NativeSetup {
            world,
            pending: self,
            phase: Phase::Players,
            calamities_staged: false,
            footprints: Vec::new(),
            terrain: None,
            counters,
            version: header.version,
            time_of_day: start.time_of_day,
            round: None,
            unit_order: Some(start.units.clone()),
            pending_trim: Vec::new(),
            pending_event_sight: Vec::new(),
            weather: None,
        })
    }
}

impl NativePlayerState {
    fn install(&self, world: &mut World, difficulty: u32) -> Result<crate::ids::PlayerHandle, &'static str> {
        let saved = &self.staged.player;
        let id = saved.player;
        let mut player = Box::new(Player::new());
        player.rts.slot = u8::MAX;
        player.rts.player_id = id;
        player.names.name = WideText::from_bytes(&saved.name);
        player.names.human_name = WideText::new();
        player.names.civilization_file = CivilizationFile::allocated();
        player.statistics.name = WideText::new();
        let kind = if saved.computer { NewKind::Computer } else { NewKind::Human };
        let handle = Construction::new(player, kind, false).stage_native(world, difficulty)?;
        let (old, tree) =
            InstallPlayer { slot: Some(id), handle: Some(handle), binding: TreeBinding::Bind }.install(world);
        if old.is_some() {
            return Err("duplicate native player");
        }
        let player = world.player_mut(id).ok_or("unregistered native player")?;
        player.rts.save_vis_map = saved.save_visibility;
        player.rts.sees_all = saved.sees_all;
        player.rts.next_unique_id = saved.next_unique_id;
        player.rts.observer_mode = self.staged.observer;
        let [red, green, blue] = saved.color;
        player.objects.color.red = red;
        player.objects.color.green = green;
        player.objects.color.blue = blue;
        player.objects.shade_color.red = red * 0.6;
        player.objects.shade_color.green = green * 0.6;
        player.objects.shade_color.blue = blue * 0.6;
        player.saved = self.saved;
        player.names.civilization_file.assign_bytes(&self.civilization_file);
        player.statistics.name.assign_bytes(&self.statistics_name);
        player.statistics.end_time = self.end_time;
        player.stats_store.as_mut().clone_from(&self.statistics);
        players::load_stances(world, handle, self.saved.enemies, self.saved.send_chat_message);
        world.goals_mut().set_counter(self.staged.goal_counter);

        for (&class, input) in &saved.upgrades {
            let link = world
                .player(id)
                .and_then(|p| p.objects.upgrades.get(class.index()))
                .copied()
                .ok_or("unknown native upgrade class")?;
            let (upgrade, table, data) = world.upgrade_with_data_mut(link).ok_or("missing native upgrade")?;
            let classes = upgrade.linked_classes(table);
            let base = classes.0.ok_or("unbound native upgrade")?;
            input.check_levels(
                base.links.improvements.and_then(|table| table.fields(data)).map_or(0, |row| row.max_level),
            )?;
            upgrade.name_mut().assign_bytes(&input.name);
            upgrade.levels = input.levels;
            // As in Load, discard the saved price and recalculate it using the matched class data.
            improvement::reapply(&mut improvement::Record { data, classes, upgrade, file: () });
        }
        if let Some(research) = &self.research {
            research.stage(world, tree.ok_or("missing native player tree")?)?;
        }
        self.stage_civilization(world)?;
        Ok(handle)
    }
}

impl NativeResearch {
    fn stage(&self, world: &mut World, tree: TechTreeId) -> Result<(), &'static str> {
        let store = world.tech_mut();
        let saved = &self.saved;
        if saved.sols.len() != store.tree_fields(tree).epochs().len()
            || saved
                .researched
                .iter()
                .chain(&saved.obsolete)
                .chain(&saved.editor_obsoleted)
                .any(|&id| store.tree_get(tree, id).is_none())
        {
            return Err("native research catalog mismatch");
        }
        for &(index, sol) in &saved.sols {
            let epoch = store.tree_fields(tree).epoch(i64::from(index.raw())).ok_or("missing native epoch")?;
            let fields = store.fields_mut(epoch);
            fields.current_sol = sol;
            fields.is_counting_sol = false;
        }
        let fields = store.tree_fields_mut(tree);
        fields.is_loaded = true;
        fields.epochs_before_wonders = self.before_wonders;
        fields.start_epoch = self.start;
        fields.end_epoch = self.end;
        fields.current_epoch = self.current;
        // Applying research effects needs the installed units and civilization.
        fields.saved = Some(Box::new(saved.clone()));
        Ok(())
    }
}
