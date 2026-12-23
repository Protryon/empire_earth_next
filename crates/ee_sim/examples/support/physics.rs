//! Replay a small, fixed scenario through the same tick phases as ee_game.
//! The connected driver consumes batches immediately. The standalone driver
//! drains the World at tick boundaries, without a game, renderer or device.
use ee_data::tables::{EeDataWorldEntry, SimulationData};
use ee_data::world_constants::EEWorldConstant;
use ee_sim::app::{
    active::StepList,
    active_ffi::{active_list_in, queue_unit_in},
};
use ee_sim::ids::{ActionHandle, ClassId, PlayerHandle, PlayerId, SavedUnitId, StatsHandle, TechNodeId, UnitHandle};
use ee_sim::message_ids::EEMessageID;
use ee_sim::netmsg::{
    batch::TickHeader,
    bodies::{
        replay::{Cursor, Message, Rules},
        Record,
    },
    records::EE_NETMSG_RECORD_BYTES,
};
use ee_sim::tech::calamity_class::EE_CALAMITY_FUNCTOR_FIRE;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor, EeContagionFunctorFields};
use ee_sim::tech::{contagion, contagion_store};
use ee_sim::unit_ids::{EEUnitActionID, EEUnitCategory};
use ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_sim::units::physics_save::{self, EeUnitsPhysicsSaved, PhysicsSave};
use ee_sim::units::physics_tick::{CivTimer, Weather};
use ee_sim::units::save_prim::{Primitive, SaveIo};
use ee_sim::units::sync_checksum::ChecksumParts;
use ee_sim::units::tick::{CollisionCommand, CollisionSettings};
use ee_sim::units::tick_driver::{offline, CivilizationInputs, TickDriver, WeatherManager};
use ee_sim::units::{player, script, world_save::OrderSection};
use ee_sim::world::effect_store::EffectStore;
use ee_sim::world::effects::{EffectHandle, EffectPlace};
use ee_sim::world::game_hooks::{Access, GameWorld, LocalHost, TickHost, WorldStore};
use ee_sim::world::graphic_effects::EffectRow;
use ee_sim::world::outputs::Output;
use ee_sim::world::preload::PreloadPost;
use ee_sim::world::ui_posts::UiPost;
use ee_sim::world::{Player, Unit, UnitClass};
use ee_sim::World;
use std::collections::VecDeque;
use std::sync::Mutex;

pub(super) const TICKS: u32 = 66;
pub(super) const WORKER: SavedUnitId = SavedUnitId::new(0x0100_0067);
pub(super) const AMBIENT: [u32; 2] = [0x0100_0065, 0x0100_0066];
pub(super) const DECAY_MS: [i32; 2] = [40_000, 75_000];

/// The match supplies the same citizen script, land model and movement
/// stats to both processes. Only the parent constructs the worker itself.
pub(super) fn worker_definition(world: &mut World, slot: PlayerId) -> (ClassId, StatsHandle) {
    use ee_sim::units::{group::EE_MOVEMENT_LAND, pm};
    use ee_sim::world::UnitClassUpgrade;
    let id = ClassId::new(17);
    let mut script = Box::<script::Script>::default();
    let mut transition = |from: &[u8], event: &[u8], yes: &[u8], no: &[u8]| {
        let id = script::action_id(from);
        let action = script.actions.entry(id).or_insert_with(|| Box::new(script::Action::new(id as u32)));
        action.push_trigger(script::Trigger {
            conditions: vec![i64::from(script::trigger_id(event))],
            any_of: true,
            true_id: script::action_id(yes),
            false_id: script::action_id(no),
            ..Default::default()
        });
    };
    let battle = world.player(slot).unwrap().saved.mEnemies[2] != 0;
    if battle {
        // A group attack on a point starts at PrepareToMove. The guard
        // is already in range, so take that branch before advancing.
        transition(b"PrepareToMove", b"GoalIsAttackLocation", b"AttackLocation", b"");
        transition(b"InitialAttackState", b"AlwaysTrue", b"AttackEnemyUnit", b"");
    }
    transition(b"PrepareToMove", b"MovePreparationComplete", b"Advance", b"");
    transition(b"Advance", b"ArrivedAtMoveWaypoint", b"GetNextMoveWaypoint", b"");
    transition(b"GetNextMoveWaypoint", b"NextWaypointRetrieved", b"Advance", b"Idle");
    script::link(&mut script);
    let mut class = UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryLandCitizen as u32;
    class.fields.mIsComplex = 1;
    class.fields.mIsDeletable = true;
    class.fields.mUnitType = u32::from(id.raw());
    class.fields.mDomains = EE_MOVEMENT_LAND;
    class.fields.mTileSize = 1;
    class.fields.mTerrainTypes[0] = true;
    class.fields.mMaxVelocity = 0.25;
    class.fields.mInnerCollisionSphere = 0.25;
    class.links.mAIScript = script.install(world, b"worker");
    class.links.mPhysicsModel = Some(pm::Kind::Land);
    let mut stats = UnitClassUpgrade::new(Some(id));
    stats.fields.mMaxVelocity = class.fields.mMaxVelocity;
    stats.fields.mAcceleration = 2.;
    stats.fields.mMaxAngularVelocity = 8.;
    stats.fields.mAngularAcceleration = 8.;
    stats.fields.mTerrainMask = 1;
    stats.fields.mMaxHitPoints = 50;
    stats.fields.mScale = 1.;
    if battle {
        use ee_sim::combat::{damage_table::DamageTables, DAMAGE_COLUMNS};
        class.fields.mAttack = 4;
        class.fields.mCanAttackGround = true;
        class.fields.mAreaEffect = 1.5;
        stats.fields.mAreaEffect = class.fields.mAreaEffect;
        class.fields.mRange = 1.;
        stats.fields.mAttack = 4.;
        stats.fields.mRange = 1.;
        let mut data = world.data().as_ref().clone();
        data.hit_factors[0][0] = 1.;
        // A zero high-ground threshold treats level ground as elevated,
        // so a default zero height multiplier collapses hits to minimum damage.
        for row in [EEWorldConstant::kWorldHighGroundHeight, EEWorldConstant::kWorldLowGroundHeight] {
            data.world_entries[row as usize].mFloatValue = 1.;
        }
        world.install_data(data.into());
        DamageTables::build(&[[100; DAMAGE_COLUMNS]], 0.01, 1., 1.).apply_in(world);
        let mut other = UnitClassUpgrade::new(Some(id));
        other.fields = stats.fields;
        let upgrade = world.register_upgrade(other);
        let upgrades = &mut world.player_mut(PlayerId::new(2).unwrap()).unwrap().objects.upgrades;
        upgrades.resize(id.index() + 1, 0);
        upgrades[id.index()] = upgrade.raw_u64();
    }
    world.unit_classes_mut().insert(id, class);
    let upgrade = world.register_upgrade(stats);
    let upgrades = &mut world.player_mut(slot).unwrap().objects.upgrades;
    let index = usize::from(id.raw());
    upgrades.resize(index + 1, 0);
    upgrades[index] = upgrade.raw_u64();
    (id, upgrade)
}

/// Use the same record members and admission sequence as the server.
/// The first child starts after a selection and must retain its ID.
fn messages_for(tick: u32, commands: &[CollisionCommand]) -> Vec<Message<'static>> {
    let mut messages = Vec::new();
    let empty = Message {
        slot: 1,
        target: u8::MAX,
        kind: EEMessageID::kMessageUnselectAllUnits as u8,
        fast: 7,
        fields: [0; EE_NETMSG_RECORD_BYTES],
        list: &[],
    };
    // The worker keeps walking while the network selection is saved,
    // cleared and recalled. These orders also travel to child processes.
    match tick {
        7 => {
            const ID: [u8; 4] = WORKER.raw().to_le_bytes();
            messages.push(Message { kind: EEMessageID::kMessageSelectTheseUnits as u8, list: &ID, ..empty });
        }
        9 | 14 => {
            let kind =
                if tick == 9 { EEMessageID::kMessageSavedGroupCreate } else { EEMessageID::kMessageSavedGroupSelect };
            let mut order = Message { kind: kind as u8, ..empty };
            order.fields[ee_sim::netmsg::records::record_member(order.kind, 1).offset as usize] = 3;
            messages.push(order);
        }
        10 => messages.push(Message { fast: 8, ..empty }),
        15 | 25 => {
            let mut order = Message { kind: EEMessageID::kMessageChangeFormation as u8, ..empty };
            Record::new(order.kind, &mut order.fields).set_i32(1, if tick == 15 { 6 } else { 2 });
            messages.push(order);
        }
        _ => {}
    }
    // The server posts these to the next physics boundary. Tick eight
    // saves while the snap is pending.
    if tick == 8 || tick == 9 {
        let kind = if tick == 8 { EEMessageID::kMessageSnapToDaylight } else { EEMessageID::kMessageToggleDayNight };
        messages.push(Message { kind: kind as u8, ..empty });
    }
    for command in commands {
        let mut msg = Message {
            kind: EEMessageID::kMessageToggleCollisionDetection as u8,
            fast: if tick < 7 { 0 } else { 7 },
            ..empty
        };
        let mut record = Record::new(msg.kind, &mut msg.fields);
        record.set_i32(1, command.unit);
        record.set_i32(2, command.mode);
        messages.push(msg);
    }
    messages
}

pub(super) fn checkpoint_batch(
    tick: u32,
    commands: &[CollisionCommand],
    dialog: Option<ee_sim::scenario::round::DialogCompletion>,
    shift: Option<bool>,
) -> Vec<u8> {
    let mut messages = messages_for(tick, commands);
    if let Some(enabled) = shift {
        let kind = if enabled { EEMessageID::kMessageEnterShiftMode } else { EEMessageID::kMessageExitShiftMode };
        messages.push(Message {
            slot: 1,
            target: u8::MAX,
            kind: kind as u8,
            fast: 7,
            fields: [0; EE_NETMSG_RECORD_BYTES],
            list: &[],
        });
    }
    let batch = offline::Batch {
        header: tick_header(messages.len()),
        messages: &mut messages,
        ticks_per_second: 1,
        cheats_enabled: false,
    };
    let turn = offline::Turn { dialog, local: PlayerId::new(1), scenario_game: true, ..Default::default() };
    batch.checkpoint(&turn).expect("fixture batch")
}

fn tick_header(count: usize) -> TickHeader {
    TickHeader { inputs: count as u32, ticks: 1, speed_divisor: 1 }
}

pub(super) struct Driver {
    pub(super) store: std::rc::Rc<WorldStore>,
    delivered: Mutex<Vec<Output>>,
    processed: u32,
    reservations: u32,
    player: u64,
    passengers: Option<[u64; 2]>,
    ambient: [u64; 2],
    technology: TechNodeId,
    effects: EffectStore,
    pub(super) time_of_day: f32,
    pub(super) yaw: f32,
    next_environment: u32,
}

/// A connected session as the host of a tick's stages.
pub(super) struct Connected<'a>(pub(super) &'a dyn GameWorld);

impl TickHost for Connected<'_> {
    fn commit(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut World)) {
        let Access::Connected(host) = self.0.access(caller) else { panic!("expected a connected session") };
        host.commit(caller, edit);
    }
}

impl GameWorld for Driver {
    fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
        Access::Connected(self)
    }
}

impl LocalHost for Driver {
    fn store(&self) -> &WorldStore {
        &self.store
    }
    fn deliver(&self, batch: Vec<Output>) {
        let records = batch;
        self.delivered.lock().unwrap().extend(records);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Event {
    Ignite(usize, EffectHandle),
    Finish(EffectHandle),
    SeatOut(u32),
    LocalPlayerOut,
    /// Requests to the host's media loader and interface, which the fixture does not have.
    Preload(PreloadPost),
    SavedGroup(i64),
}

#[derive(Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) checksum: u32,
    pub(super) processed: u32,
    pub(super) collision: CollisionSettings,
    pub(super) period: u32,
    pub(super) clock: EeUnitsPhysicsSaved,
    pub(super) civ: CivTimer,
    pub(super) weather: Weather,
    pub(super) time_of_day: f32,
    pub(super) next_environment: u32,
    pub(super) last_effect: u32,
    pub(super) heal_ms: f32,
    pub(super) resources_due: bool,
    pub(super) area_due: bool,
    pub(super) shift_due: bool,
    pub(super) seed: u32,
    pub(super) stock: i32,
    pub(super) reservations: u32,
    pub(super) purchase: Option<bool>,
    pub(super) passengers: Option<[(i32, bool, u32); 2]>,
    pub(super) events: Vec<Event>,
    pub(super) order: Vec<u32>,
    pub(super) timers: [i32; 2],
    pub(super) holders: [u32; 2],
}

impl Driver {
    pub(super) fn new(seed: u32) -> Self {
        Self::with_ticks(seed, TICKS)
    }

    pub(super) fn with_ticks(seed: u32, ticks: u32) -> Self {
        Self::build(seed, ticks, None, true).expect("valid fixture definitions")
    }

    /// A match has no external fire fixture. Require the archive to account
    /// for every allocated unit, including any detached actors.
    pub(super) fn match_driver(
        seed: u32,
        ticks: u32,
        archive: Option<&mut offline::MatchArchive<'_>>,
    ) -> Result<Self, &'static str> {
        Self::build(seed, ticks, archive, false)
    }

    fn build(
        seed: u32,
        ticks: u32,
        archive: Option<&mut offline::MatchArchive<'_>>,
        fire_fixture: bool,
    ) -> Result<Self, &'static str> {
        let mut world = World::new();
        world.collision_settings.set_unit(16);
        let mut world_entries =
            vec![EeDataWorldEntry::default(); EEWorldConstant::kWorldDeathmatchJitManufacturingDelay as usize + 1];
        world_entries[EEWorldConstant::kWorldDeathmatchJitManufacturingDelay as usize].mLongValue = 264;
        world_entries[EEWorldConstant::kWorldWonderHealEpochStep as usize].mLongValue = 3;
        world_entries[EEWorldConstant::kWorldWonderHealAmount as usize].mLongValue = 10;
        world.install_data(SimulationData { world_entries, ..Default::default() }.into());
        let slot = PlayerId::new(1).unwrap();
        let mut pl = Box::new(Player::new());
        pl.rts.mPlayerID = 1;
        pl.saved.mResourceCaps[2] = 24;
        pl.fields.mHealsUnits = true;
        pl.saved.mHealTimer = 10_000.;
        pl.lists = Some(Box::default());
        let player = world.name_player(&mut pl);
        world.set_player(slot, pl);
        world.initialize_player_groups(slot);
        let tree = world.tech_mut().new_tree();
        world.player_mut(slot).unwrap().objects.mTechnologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let technology = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(technology).unwrap().fields.mID =
            ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as i32;
        world.tech_mut().index_database_node(epoch, 0, technology);
        world.tech_mut().node_data_mut(technology).unwrap().fields.mCosts[2] = 12;

        let passengers = fire_fixture.then(|| {
            // An unrestricted fire set. The spread candidate still needs a
            // matching owner and a passing chance and range check.
            use ee_sim::app::unit_sets::{DbUnitSet, ReplaceSets};
            ReplaceSets(&[DbUnitSet::default(), DbUnitSet { mID: 1, ..Default::default() }]).apply_in(&mut world);
            let class_id = ClassId::new(3);
            let mut class = UnitClass::new();
            class.fields.mIsDeletable = true;
            world.unit_classes_mut().insert(class_id, class);
            let (carrier, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            [101, 102].map(|id| {
                let mut unit = Box::new(Unit::new(true));
                unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
                unit.rts.mUnitID = id;
                unit.rts.mPlayer = Some(slot);
                unit.unit.mUnitClass = Some(class_id);
                unit.unit.mHitPoints = 100;
                unit.complex.mIsDeletable = true;
                unit.complex.mPreviousPart = Some(carrier);
                let (key, handle) = world.units_mut().insert(unit, false);
                world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
                handle
            })
        });

        let action = EEUnitActionID::kActionUnitRotting as u32;
        let mut script = Box::<script::Script>::default();
        script.actions.insert(action as i32, Box::new(script::Action::new(action)));
        let mut ambient_class = UnitClass::new();
        ambient_class.fields.mCategory = EEUnitCategory::kUnitCategoryAmbient as u32;
        ambient_class.links.mAIScript = script.install(&mut world, b"ambient");
        let command = ActionHandle::from_u64(script::class_action(&world, &ambient_class, action as i32)).unwrap();
        let ambient_id = ClassId::new(4);
        world.unit_classes_mut().insert(ambient_id, ambient_class);
        let fresh = archive.is_none();
        let ambient = if let Some(archive) = archive {
            archive.roster.install_with_human(&mut world, slot)?;
            worker_definition(&mut world, slot);
            archive.install_terrain_and_units(&mut world)?;
            if world.player(slot).is_none_or(|p| p.rts.mUnitCount != 3)
                || world.player(PlayerId::new(2).unwrap()).is_none_or(|p| p.rts.mUnitCount != 1)
            {
                return Err("expected both restored unit lists");
            }
            let resolve = |id| {
                let unit = world.units().get_by_saved(SavedUnitId::new(id)).ok_or("missing ambient unit")?;
                if unit.rts.mPlayer != Some(slot)
                    || unit.unit.mUnitClass != Some(ambient_id)
                    || unit.complex.mCommand != Some(command)
                {
                    return Err("wrong restored ambient unit");
                }
                Ok(unit.as_handle())
            };
            [resolve(AMBIENT[0])?, resolve(AMBIENT[1])?]
        } else {
            [0, 1].map(|i| {
                let mut unit = Box::new(Unit::new(true));
                unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
                unit.rts.mUnitID = AMBIENT[i];
                unit.rts.mIsValid = true;
                unit.tile_node = Some(Default::default());
                unit.rts.mTileX = 1;
                unit.rts.mTileY = 1;
                unit.rts.mPlayer = Some(slot);
                unit.unit.mUnitClass = Some(ambient_id);
                unit.complex.mCommand = Some(command);
                // Keep one timer active throughout long runs. The other reaches
                // zero while the fixture is still adding and removing effects.
                unit.complex.mRottingAwayTime =
                    if i == 1 { DECAY_MS[i].max(i32::try_from(ticks * 1000).unwrap()) } else { DECAY_MS[i] };
                let (key, handle) = world.units_mut().insert(unit, false);
                let actor = world.units_mut().get_mut(key).unwrap();
                actor.unit.mComplexUnit = Some(key);
                actor.rts.mTileNode = ee_sim::ids::TileNodeHandle::from_u64(key.to_raw());
                // Real tile-chain membership makes both actors contribute to the
                // normal network checksum once registered in the player roster.
                ee_sim::units::placement::link_in(
                    &mut world,
                    UnitHandle::from_u64(handle).unwrap(),
                    ee_sim::world::unit::Before::Head,
                );
                handle
            })
        };
        let shared = &world.shared;
        shared.graphic_effects.replace(vec![Some(EffectRow {
            fields: ee_data::tables::EeDataGraphicEffectFields { mKind: 0x3e, ..Default::default() },
            object: 0,
            linked: [0; 3],
        })]);
        let mut effects = EffectStore::new();
        effects.activate(&shared.effect_handles);
        if fresh {
            world.restore_gameplay_seed(seed);
            world.set_physics_rate(1, 1.0);
            let mut s = world.saved_physics();
            s.mGameClock = 238_000.;
            s.mTicksToProcess = ticks;
            s.mCivTimerRuns = true;
            s.mTimeOfDayRuns = true;
            s.mTimeOfDayStep = -0.002;
            s.mResourceTimerPending = true;
            world.install_legacy_physics(s);
            world.publish_clock();
        }
        let store = WorldStore::new(world);
        if fresh {
            let refs = player::refs_of(&store, Some(player)).unwrap();
            for unit in ambient {
                player::with_ref(&refs, |p| {
                    store.update(|sim_world| {
                        p.add_unit(&store, ee_sim::ids::UnitHandle::from_u64(unit).unwrap(), true, sim_world)
                    })
                });
            }
        }
        Ok(Self {
            store: std::rc::Rc::new(store),
            ambient,
            delivered: Mutex::default(),
            processed: 0,
            reservations: 0,
            player: player.raw_u64(),
            passengers,
            technology,
            effects,
            time_of_day: 0.999,
            yaw: 0.,
            next_environment: 239_000,
        })
    }

    pub(super) fn step(&mut self, connected: bool) -> Frame {
        self.step_with_commands(connected, &[])
    }

    pub(super) fn step_with_commands(&mut self, connected: bool, commands: &[CollisionCommand]) -> Frame {
        self.step_round(connected, commands, None, None)
    }

    pub(super) fn step_round(
        &mut self,
        connected: bool,
        commands: &[CollisionCommand],
        mut round: Option<(offline::Inputs<'_>, &mut super::climate::Climate, &mut Cursor)>,
        restored: Option<offline::RestoredBatch<'_>>,
    ) -> Frame {
        // Finish the destination session's deferred edits before reading inputs
        // or drawing the first random value. This fixture has no file services.
        let shared = self.store.shared();
        // Restore the active list before the fixture queues its own edits.
        // Otherwise the repair overwrites the tick-nine activation.
        assert!(restored.is_none() || round.is_some());
        assert!(
            self.store.update(|sim_world| ee_sim::world::game_hooks::LoadQueue::records_for(
                self.store.as_ref(),
                sim_world
            )
            .next()
            .is_none()),
            "unexpected host restore record"
        );
        // Every fixture command is a broadcast input, including ignored modes.
        // Account for it in the same order as the game's server queue.
        let n = self.store.inspect(|world| world.saved_physics()).mNumTicksDone + 1;
        if let Some((_, _, cursor)) = round.as_mut() {
            assert_eq!(cursor.processed as u32, self.processed);
            if restored.is_none() {
                if !cursor.pending_daylight.is_empty() {
                    if let Some(hour) = self.store.update(|world| world.apply_daylight(&cursor.pending_daylight)) {
                        self.time_of_day = hour;
                    }
                    cursor.pending_daylight.clear();
                }
                let mut messages = messages_for(n, commands);
                let rules = Rules { ticks_per_second: 1, cheats_enabled: false, victory: None };
                cursor
                    .play(&self.store, rules, tick_header(messages.len()), &mut messages)
                    .expect("accepted input batch");
                self.processed = cursor.processed as u32;
            }
        } else if !commands.is_empty() {
            self.store.update(|world| {
                for &command in commands {
                    self.processed = self.processed.wrapping_add(1);
                    world.collision_settings.apply(command);
                }
            });
        }
        // One citizen reservation request every other tick. Cancel the
        // batch every eight ticks. The player's ledger decides which
        // requests succeed and how much to debit and refund.
        let purchase = if n.is_multiple_of(2) || (n > 1 && n % 8 == 1) {
            self.processed = self.processed.wrapping_add(1);
            let owner: &dyn GameWorld = if connected { &*self } else { self.store.as_ref() };
            let refs = player::refs_of(owner, PlayerHandle::from_u64(self.player)).unwrap();
            let node = self.technology.to_raw();
            let mut pending = self.reservations;
            let result = player::with_ref(&refs, |account| {
                if n.is_multiple_of(2) {
                    let accepted = self.store.update(|sim_world| account.try_pay(node, 3, sim_world));
                    if accepted {
                        pending += 1;
                    }
                    Some(accepted)
                } else {
                    for _ in 0..pending {
                        self.store.update(|sim_world| account.refund_technology(owner, node, 3, 1., sim_world));
                    }
                    pending = 0;
                    None
                }
            });
            self.reservations = pending;
            result
        } else {
            None
        };
        let owner: &dyn GameWorld = if connected { &*self } else { self.store.as_ref() };
        // Restart the first unit at the back of the active list. This
        // differs from creation order across the mid-fire checkpoint.
        if n == 6 || n == 9 {
            self.store.update(|world| queue_unit_in(world, self.ambient[0], n == 9));
        }
        // This fixture tracks deadlines without a published map. A seven-second
        // interval puts the following deadline just beyond the checkpoint.
        let has_round = round.is_some();
        let manager = (n > 1).then_some(WeatherManager::ClockOnly { deadline: self.next_environment });
        let mut delivered = None;
        let (civ, weather, time_of_day, resources_due, area_due, shift_due) =
            if let Some((mut inputs, climate, cursor)) = round {
                assert!(!connected);
                cursor.processed = self.processed as i32;
                let result = if let Some(mut saved) = restored {
                    // Synthetic ledger reservations and active-list restarts are
                    // independent of the collision, selection and daylight messages.
                    let mut server = offline::Server {
                        cursor: std::mem::take(cursor),
                        time_of_day: self.time_of_day,
                        yaw: self.yaw,
                        weather: Some(climate.manager()),
                    };
                    let turn = offline::Turn {
                        local: inputs.local,
                        scenario_game: inputs.scenario_game,
                        scripts: inputs.scripts,
                        scenario: inputs.scenario,
                        round: inputs.round,
                        message_fields: &[],
                        dialog: None,
                    };
                    let (batch, turn) = saved.resume(turn);
                    let step = server.step(&self.store, Some(batch), turn);
                    assert!(step.skipped_dumps.is_empty());
                    delivered = Some(step.outputs);
                    *cursor = server.cursor;
                    self.processed = cursor.processed as u32;
                    step.tick.expect("restored server turn").expect("admitted tick")
                } else {
                    inputs.time_of_day = self.time_of_day;
                    inputs.yaw = self.yaw;
                    inputs.weather = Some(climate.manager());
                    inputs.processed = self.processed as i32;
                    offline::advance(&self.store, inputs).expect("offline replay").expect("admitted tick")
                };
                climate.advance(&result);
                let WeatherManager::Installed { schedule, .. } = climate.manager() else { unreachable!() };
                self.next_environment = schedule.next_step;
                (
                    result.civilization,
                    result.weather,
                    result.time_of_day,
                    result.resources_due,
                    result.area_due,
                    result.shift_due,
                )
            } else {
                let start = n * 1000;
                let driver = TickDriver::begin(owner, start).unwrap();
                let inputs = self.store.inspect(|world| {
                    CivilizationInputs { server: true, ..Default::default() }
                        .with_local(world.player_by_handle(self.player))
                });
                let (resources, civ) = self.store.update(|sim_world| driver.civilization(inputs, sim_world));
                let weather_step = self.store.update(|sim_world| resources.after_civilization(sim_world));
                let resources_due = weather_step.resources_due;
                let (storms, weather) =
                    self.store.update(|sim_world| weather_step.weather(self.time_of_day, self.yaw, manager, sim_world));
                let (paths, update) = self.store.update(|sim_world| storms.advance_storms(sim_world));
                assert!(update.is_none());
                let area = self.store.update(|sim_world| paths.after_weather(sim_world));
                let area_due = area.area_due;
                let players = self.store.update(|sim_world| area.after_area(sim_world));
                let shift_due = players.shift_due;
                let (units, capture) = self.store.update(|sim_world| players.update_units(None, sim_world));
                capture.unwrap();
                let calamities = self.store.inspect(|world| units.after_effects(world));
                // A scripted ignition targets the first passenger. The second
                // passenger is exposed to the same spread test as a live helper.
                let passengers = self.passengers.expect("physics fire fixture");
                let passengers = passengers.map(|unit| UnitHandle::from_u64(unit).expect("a passenger"));
                let fire = ContagionFunctor {
                    fields: EeContagionFunctorFields {
                        mKind: EE_CALAMITY_FUNCTOR_FIRE,
                        mUpdates: 1,
                        mUnitSet: 1,
                        mChance: 0.75,
                        mRadius: 2.,
                        ..Default::default()
                    },
                    effects: [shared.graphic_effects.get(0), 0, 0],
                };
                if n.is_multiple_of(8) {
                    let [source, near] = passengers;
                    self.store.update(|sim_world| fire.infect(owner, source, Cast::default(), sim_world));
                    let params = fire.fields.params(false);
                    let spread = self.store.update(|world| {
                        let player = |handle| world.units().get_by_handle(handle).unwrap().rts.mPlayer;
                        let allied = player(source) == player(near);
                        let can_infect = fire.can_infect_in(world, near);
                        // The distance is read only after a lucky draw.
                        let world = std::cell::RefCell::new(world);
                        contagion::infects(
                            can_infect,
                            allied,
                            params.chance,
                            params.radius * params.radius,
                            || world.borrow_mut().draw(),
                            || contagion_store::held_distance_in(&world.borrow(), Some(source), near),
                        )
                    });
                    if spread.takes {
                        self.store.update(|sim_world| fire.infect(owner, near, Cast::default(), sim_world));
                    }
                } else if n % 8 == 1 && n > 1 {
                    let burning = self.store.inspect(|world| {
                        passengers
                            .map(|handle| world.units().get_by_handle(handle).unwrap().complex.mFireEffect.mValue != 0)
                    });
                    for (unit, active) in passengers.into_iter().zip(burning).rev() {
                        if active {
                            self.store.update(|sim_world| fire.cure(owner, unit, sim_world));
                        }
                    }
                }
                let log = self.store.update(|sim_world| calamities.after_calamities(sim_world));
                let (completion, ai) =
                    self.store.inspect(|sim_world| log.after_log(false, &(self.processed as i32), sim_world));
                assert!(ai.is_none(), "fixture has no computer seats");
                let time_of_day = weather.daylight.unwrap_or(self.time_of_day);
                if connected {
                    completion.finish_connected(start + 9, &Connected(self));
                } else {
                    self.store.update(|sim_world| completion.finish(start + 9, sim_world));
                }
                (civ, weather, time_of_day, resources_due, area_due, shift_due)
            };
        self.time_of_day = time_of_day;
        self.yaw = weather.yaw;
        if let Some(time) = weather.environment_ms.filter(|_| !has_round) {
            self.next_environment = time + 7000;
        }

        let queued = delivered.or_else(|| self.store.update(World::take_outputs));
        let records = if connected {
            assert!(queued.is_none());
            std::mem::take(&mut *self.delivered.lock().unwrap())
        } else {
            assert!(self.delivered.lock().unwrap().is_empty());
            queued.unwrap_or_default()
        };
        // Normalize only arena addresses. Keep event order and saved IDs exact.
        let events = records
            .into_iter()
            .map(|output| match output {
                Output::Effect { request, reserved: Some(handle) } => {
                    assert_eq!(request.graphic_effect, shared.graphic_effects.get(0) as u64);
                    let EffectPlace::Unit { unit, .. } = request.place else { panic!("unexpected effect placement") };
                    Event::Ignite(
                        self.passengers.iter().flatten().position(|&h| UnitHandle::from_u64(h) == unit).unwrap(),
                        handle,
                    )
                }
                Output::FinishFire(handle) => Event::Finish(handle),
                Output::ScenarioNotice(ee_sim::world::outputs::ScenarioNotice::SeatOut(id)) => Event::SeatOut(id),
                Output::ScenarioNotice(ee_sim::world::outputs::ScenarioNotice::LocalPlayerOut) => Event::LocalPlayerOut,
                Output::Preload(post) => Event::Preload(post),
                Output::Ui(UiPost::SavedGroup(index)) => Event::SavedGroup(index),
                other => panic!("unexpected output {other:?}"),
            })
            .collect();
        self.store.inspect(|world| Frame {
            checksum: ChecksumParts::read(world, 1, self.processed).finish(0, 0, 0),
            processed: self.processed,
            collision: world.collision_settings,
            period: world.collision_period(),
            clock: world.saved_physics(),
            civ,
            weather,
            time_of_day: self.time_of_day,
            next_environment: self.next_environment,
            last_effect: self.effects.last_handle(),
            heal_ms: world.player_by_handle(self.player).unwrap().saved.mHealTimer,
            resources_due,
            area_due,
            shift_due,
            seed: world.gameplay_seed(),
            stock: world.player_by_handle(self.player).unwrap().saved.mResourceCaps[2],
            reservations: self.reservations,
            purchase,
            passengers: self.passengers.map(|pair| {
                pair.map(|handle| {
                    let u = world.units().get_by_handle(handle).unwrap();
                    (u.unit.mHitPoints, u.complex.mIsDeletable, u.complex.mFireEffect.mValue)
                })
            }),
            events,
            order: active_list_in(world, StepList::Update),
            holders: self.ambient.map(|handle| world.unit_holders(world.unit_id_of_handle(handle).unwrap()).unwrap()),
            timers: self.ambient.map(|handle| world.units().get_by_handle(handle).unwrap().complex.mRottingAwayTime),
        })
    }

    /// A device-free consumer of the ordered fire notifications. Each passenger
    /// has a stable presentation key. A reservation from simulation must be
    /// reused even if the matching finish has already been emitted.
    pub(super) fn present(&mut self, now_ms: u32, events: impl IntoIterator<Item = Event>) -> usize {
        self.store.shared().clock.set_presentation_ms(now_ms);
        let reserved = self.effects.last_handle();
        for event in events {
            match event {
                Event::Ignite(slot, handle) => {
                    let key = slot + 1;
                    assert_eq!(self.effects.find(handle.0), 0);
                    self.effects.add(key, false, handle.0);
                    assert_eq!(self.effects.find(handle.0), key);
                }
                Event::SeatOut(_) | Event::LocalPlayerOut | Event::Preload(_) | Event::SavedGroup(_) => {}
                Event::Finish(handle) => {
                    let key = self.effects.find(handle.0);
                    assert_ne!(key, 0, "finish must follow ignition");
                    self.effects.unlink(key);
                    assert!(self.effects.erase(handle.0));
                }
            }
        }
        assert_eq!(self.effects.last_handle(), reserved, "presentation allocated an authoritative ID");
        assert_eq!(self.effects.list_len(), self.effects.count());
        self.effects.count()
    }

    pub(super) fn checkpoint(&self, frame: &Frame) -> Archive {
        let mut archive = Archive::clock(frame);
        assert_eq!(self.store.inspect(|world| world.saved_physics()).mNumTicksDone, frame.clock.mNumTicksDone);
        archive.write_ulong(frame.processed);
        archive.write_ulong(frame.collision.unit());
        archive.write_ulong(frame.collision.flags());
        archive.write_ulong(frame.period);
        let order = self.store.inspect(|world| OrderSection::Units.capture(world));
        assert_eq!(order.write(&mut archive), 0);
        for timer in frame.timers {
            archive.write_long(timer);
        }
        archive.write_float(frame.time_of_day);
        archive.write_float(frame.weather.yaw);
        archive.write_ulong(frame.next_environment);
        archive.write_float(frame.heal_ms);
        archive.write_long(frame.stock);
        archive.write_ulong(frame.reservations);
        archive.write_ulong(frame.last_effect);
        for (hp, deletable, handle) in frame.passengers.expect("physics fire fixture") {
            archive.write_long(hp);
            archive.write_bool(deletable);
            archive.write_ulong(handle);
        }
        archive
    }

    pub(super) fn restore(mut archive: Archive) -> Self {
        let driver = Self::new(1);
        let mut clock = EeUnitsPhysicsSaved::default();
        assert_eq!(physics_save::load(&mut archive, &mut clock, 0, 285), 0);
        archive.read_float(&mut clock.mShiftModeClock);
        archive.read_long(&mut clock.mTickRandom);
        driver.store.update(|world| {
            world.install_legacy_physics(clock);
            world.fixups.restore_tick(clock.mCurrentTick, archive.seed);
        });
        driver.restore_state(archive)
    }

    /// Purchases are scripted outside the match. Fire targets belong
    /// only to the separate physics fixture and stay dormant here.
    pub(super) fn restore_match(mut self, reservations: u32, server: &offline::Server) -> std::io::Result<Self> {
        let Some(WeatherManager::Installed { schedule, .. }) = server.weather else {
            return Err(std::io::ErrorKind::InvalidData.into());
        };
        if reservations > 2 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        self.reservations = reservations;
        self.next_environment = schedule.next_step;
        self.processed = server.cursor.processed as u32;
        self.time_of_day = server.time_of_day;
        self.yaw = server.yaw;
        Ok(self)
    }

    fn restore_state(self, mut archive: Archive) -> Self {
        let mut driver = self;
        archive.read_ulong(&mut driver.processed);
        let (mut budget, mut flags, mut period) = (0, 0, 0);
        archive.read_ulong(&mut budget);
        archive.read_ulong(&mut flags);
        archive.read_ulong(&mut period);
        let settings = CollisionSettings::from_saved(budget, flags).expect("four collision flags");
        let period = std::num::NonZeroU32::new(period).expect("positive collision period");
        driver.store.update(|world| world.restore_collision(settings, period));
        // The legacy physics stream defers the three step lists to the
        // first tick. The match archive already installed those holds.
        let order = OrderSection::Units.read(&mut archive).unwrap();
        driver.store.update(|world| {
            world.fixups.restore_world(order);
            for handle in driver.ambient {
                archive.read_long(&mut world.units_mut().get_by_handle_mut(handle).unwrap().complex.mRottingAwayTime);
            }
        });
        archive.read_float(&mut driver.time_of_day);
        archive.read_float(&mut driver.yaw);
        archive.read_ulong(&mut driver.next_environment);
        let mut last = 0;
        driver.store.update(|world| {
            let saved = &mut world.player_by_handle_mut(driver.player).unwrap().saved;
            archive.read_float(&mut saved.mHealTimer);
            archive.read_long(&mut saved.mResourceCaps[2]);
            archive.read_ulong(&mut driver.reservations);
            archive.read_ulong(&mut last);
            for passenger in driver.passengers.expect("physics fire fixture") {
                let u = world.units_mut().get_by_handle_mut(passenger).unwrap();
                archive.read_long(&mut u.unit.mHitPoints);
                archive.read_bool(&mut u.complex.mIsDeletable);
                archive.read_ulong(&mut u.complex.mFireEffect.mValue);
            }
        });
        driver.effects.set_last_handle(last);
        assert!(archive.words.is_empty());
        driver
    }
}

/// In-memory primitive stream for the production physics codec.
pub(super) struct Archive {
    pub(super) words: VecDeque<u32>,
    pub(super) seed: u32,
}

impl Archive {
    pub(super) fn clock(frame: &Frame) -> Self {
        let mut archive = Self { seed: frame.seed, words: VecDeque::new() };
        assert_eq!(physics_save::save(&mut archive, &frame.clock), 0);
        // Fixture extension only. The game's codec omits shift polling debt
        // and the current tick's draw. Allow checkpoints between polls.
        archive.write_float(frame.clock.mShiftModeClock);
        archive.write_long(frame.clock.mTickRandom);
        archive
    }
}

impl PhysicsSave for Archive {
    fn save_rts(&mut self) -> i32 {
        self.write_ulong(self.seed)
    }
    fn load_rts(&mut self) -> i32 {
        self.seed = self.words.pop_front().unwrap();
        0
    }
}

impl SaveIo for Archive {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        use Primitive::*;
        match field {
            WriteU32(value) => self.words.push_back(value),
            WriteI32(value) => self.words.push_back(value as u32),
            WriteF32(value) => self.words.push_back(value.to_bits()),
            WriteBool(value) => self.words.push_back(value.into()),
            ReadU32(value) => *value = self.words.pop_front().unwrap(),
            ReadI32(value) => *value = self.words.pop_front().unwrap() as i32,
            ReadF32(value) => *value = f32::from_bits(self.words.pop_front().unwrap()),
            ReadBool(value) => *value = self.words.pop_front().unwrap() != 0,
            ReadU16(_) | WriteU16(_) => unreachable!(),
        }
        0
    }
}
