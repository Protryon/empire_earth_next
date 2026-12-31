//! Replay accepted input records without network queues. Selection IDs and
//! removal notices belong to the session. Gameplay edits must land in its World.
use ee_data::known;
use ee_sim::astar::kinds::{ContinentCategory, MachineType, TileKind};
use ee_sim::game_ids::EEImprovementKind::{kImprovementArrowArmor, kImprovementHitPoints};
use ee_sim::game_ids::{ResourceType, TerrainType};
use ee_sim::ids::TechnologyId;
use ee_sim::ids::{ClassId, PlayerId, UnitHandle, UnitId};
use ee_sim::message_ids::{EngineMessageKind, GameMessageKind, MessageKind};
use ee_sim::netmsg::batch::{FastSelection, Framing, Removal, SelectionStep, Step, TickHeader};
use ee_sim::netmsg::bodies::{AcceptedCommand, AcceptedSelection, Record};
use ee_sim::netmsg::records::{record_member, EE_NETMSG_RECORD_BYTES};
use ee_sim::unit_ids::Domains;
use ee_sim::units::kinds::ObjectKind;
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::{Player, Unit, UnitClass};
use ee_sim::World;

const CLEAR: GameMessageKind = GameMessageKind::UnselectAllUnits;
const STOCK: GameMessageKind = GameMessageKind::AddRemoveResources;
const COLLISION: GameMessageKind = GameMessageKind::ToggleCollisionDetection;
const REMOVE: MessageKind = MessageKind::Engine(EngineMessageKind::RemovePlayer);
/// A type that no batch executes.
const NO_COMMAND: MessageKind = MessageKind::Engine(EngineMessageKind::ServerIsAlive);
const BROADCAST: u8 = 0xff;

type Fields = [u8; EE_NETMSG_RECORD_BYTES];

fn stock(amount: u32, add: bool) -> Fields {
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(STOCK, &mut fields);
    record.set_u32(1, amount);
    record.set_i32(2, 1);
    record.set_i32(3, ResourceType::WOOD.raw());
    fields[record_member(STOCK, 4).unwrap().offset] = u8::from(add);
    fields
}

fn collision(unit: i32) -> Fields {
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(COLLISION, &mut fields);
    record.set_i32(1, unit);
    record.set_i32(2, -1);
    fields
}

struct Session {
    store: WorldStore,
    last_selection: u8,
    counted: i32,
    removed: Option<Removal>,
}

impl Session {
    fn new() -> Self {
        Self::after(0)
    }

    /// Two worlds number their records alike, so the second of two leaves out the first serials: a handle of one is
    /// then foreign to the other.
    fn after(serial: u32) -> Self {
        let mut world = World::new();
        world.skip_handles(serial);
        let mut player = Box::new(Player::new());
        player.rts.player_id = PlayerId::new(1).unwrap();
        player.rts.slot = 1;
        player.saved.resource_caps[ResourceType::WOOD.index()] = 5;
        player.lists = Some(Box::default());
        player.fields.jit_manufacturing = true;
        // An open diplomacy form: enough for the stock edits' credits and the tribute below.
        player.fields.tribute_held = [100; 5];
        world.set_player(PlayerId::new(1).unwrap(), player);
        world.initialize_player_groups(PlayerId::new(1).unwrap());
        let mut peer = Box::new(Player::new());
        peer.rts.player_id = PlayerId::new(2).unwrap();
        peer.rts.slot = 2;
        peer.rts.observer_mode = false;
        peer.lists = Some(Box::default());
        world.set_player(PlayerId::new(2).unwrap(), peer);
        world.initialize_player_groups(PlayerId::new(2).unwrap());
        Self { store: WorldStore::new(world), last_selection: 0, counted: 0, removed: None }
    }

    fn wood(&self) -> i32 {
        self.store
            .inspect(|w| w.player(PlayerId::new(1).unwrap()).unwrap().saved.resource_caps[ResourceType::WOOD.index()])
    }

    fn collision_unit(&self) -> u32 {
        self.store.inspect(|w| w.collision_settings.unit())
    }

    // One remote sender, no client-side preview or competing network thread.
    fn execute(&mut self, frame: Framing, kind: GameMessageKind, fast: u8, mut fields: Fields, list: &[u8]) {
        use SelectionStep::*;
        let sender = self.store.inspect(|world| world.player(PlayerId::new(1).unwrap()).unwrap().handle());
        let mut sequence = FastSelection::new(frame, kind.into(), fast, true, false);
        while let Some(step) = sequence.next_step() {
            match step {
                CurrentId => sequence.provide_id(0),
                LastId => sequence.provide_id(self.last_selection),
                Decision(d) => d.record(&self.store.shared().recording),
                Run { mark_local } => {
                    assert!(!mark_local);
                    if frame == Framing::Selection {
                        self.store.update(|sim_world| {
                            AcceptedSelection::decode(1, kind, &mut fields, list, false)
                                .unwrap()
                                .apply(&self.store, sim_world)
                        });
                    } else {
                        let command = AcceptedCommand::decode(1, kind, &mut fields).unwrap();
                        self.store.update(|world| command.apply_in(world));
                    }
                }
                Remember(id) => self.last_selection = id,
                Copy => panic!("remote selection copied to the local preview"),
                Reset => self.store.update(|sim_world| FastSelection::reset(&self.store, sender, sim_world)),
                DisableJit => {
                    let _ = self.store.update(|world| FastSelection::disable_jit(world, sender));
                }
            }
        }
    }
}

/// The weather manager a test numbers so.
fn weather_key(number: u64) -> ee_sim::ids::EnvironmentHandle {
    ee_sim::ids::EnvironmentHandle::from_raw(number).expect("0 is no handle")
}

#[test]
fn interleaved_sessions_apply_commands_at_their_own_selection_and_tick() {
    let mut first = Session::new();
    let mut second = Session::new();
    let mut replay = Session::new();
    let empty = [0; EE_NETMSG_RECORD_BYTES];
    let mut removal = empty;
    removal[..4].copy_from_slice(&[2, 1, 0, 1]);
    // The debit initially exceeds stock. Exchanging the order with the
    // credit changes the outcome. The targeted edit still executes.
    let inputs = [
        (CLEAR.into(), BROADCAST, 7, empty),
        (STOCK.into(), BROADCAST, 7, stock(8, false)),
        (STOCK.into(), 1, 7, stock(10, true)),
        (COLLISION.into(), BROADCAST, 6, collision(99)),
        (COLLISION.into(), BROADCAST, 7, collision(16)),
        (REMOVE, BROADCAST, 0, removal),
    ];
    // Select ID 6 in the second session and reverse the two stock edits.
    // The same pair of collision commands now accepts the earlier command.
    let mut alternate = inputs;
    alternate.swap(1, 2);
    for message in &mut alternate[..3] {
        message.2 = 6;
    }
    let streams = [&inputs, &alternate, &inputs];
    let mut traces = [Vec::new(), Vec::new(), Vec::new()];
    let mut batches =
        [(&mut first, 2, 1), (&mut second, 4, 2), (&mut replay, 2, 1)].map(|(session, ticks, speed_divisor)| {
            let receiver = session.store.shared();
            let batch = session.store.update(|world| {
                let advance = world.admit_live_batch(ticks);
                let batch = advance.batch(speed_divisor, inputs.len() as u32);
                world.admit_timer_rate(&receiver, 2, batch.speed);
                batch
            });
            (session, batch)
        });
    for (index, _) in inputs.iter().enumerate() {
        for (lane, (session, batch)) in batches.iter_mut().enumerate() {
            let input = batch.next().unwrap();
            assert_eq!(input.index, index as u32);
            let (kind, target, fast, fields) = streams[lane][index];
            input.record(target, &mut session.counted);
            for step in input.steps(kind) {
                match step {
                    Step::Log(frame) => {
                        traces[lane].push((frame, session.last_selection, session.wood(), session.collision_unit()))
                    }
                    Step::Execute(frame) => session.execute(frame, kind.game().unwrap(), fast, fields, &[]),
                    Step::RemovePlayer => {
                        let flags: [u8; 4] = fields[..4].try_into().unwrap();
                        let removal = Removal::from(flags);
                        session.store.update(|world| {
                            let peer = PlayerId::new(2).unwrap();
                            assert_eq!(world.player(peer).unwrap().rts.slot, 2);
                            assert!(removal.apply_in(world));
                            let departed = world.player(peer).unwrap();
                            assert!(departed.saved.disconnected);
                            assert!(departed.rts.observer_mode);
                            assert_eq!(departed.rts.slot, u8::MAX);
                            assert_eq!(world.player(PlayerId::new(1).unwrap()).unwrap().rts.slot, 1);
                        });
                        session.removed = Some(removal);
                        assert_eq!(session.collision_unit(), if lane == 1 { 99 } else { 16 });
                    }
                }
            }
        }
    }
    for (session, mut batch) in batches {
        assert!(batch.next().is_none());
        assert_eq!(session.counted, 5);
        assert_eq!(session.removed, Some(Removal { player: 2, out_of_sync: true, exiting: false, booted: true }));
        assert!(session.store.update(World::take_outputs).is_none());
    }
    assert_eq!((first.wood(), second.wood(), replay.wood()), (15, 7, 15));
    for (session, ticks, ms) in [(&first, 2, 500.), (&second, 4, 250.), (&replay, 2, 500.)] {
        let clock = session.store.inspect(|world| world.saved_physics());
        assert_eq!((clock.current_tick, clock.ticks_to_process, clock.tick_time), (ticks, ticks, ms));
    }
    // Selection is logged after applying its ID, commands before their
    // edits. Neither a rejected command nor a targeted command skips logging.
    use Framing::{Command, Selection};
    assert_eq!(
        traces[0],
        [
            (Selection, 7, 5, 2000),
            (Command, 7, 5, 2000),
            (Command, 7, 5, 2000),
            (Command, 7, 15, 2000),
            (Command, 7, 15, 2000),
        ]
    );
    assert_eq!(traces[0], traces[2]);
    assert_eq!(traces[1][2], (Command, 6, 15, 2000));
    assert_eq!(traces[1][3], (Command, 6, 7, 2000));
    assert_eq!(traces[1][4], (Command, 6, 7, 99));
}

const FIRST: u32 = 0x0100_0001;
const SECOND: u32 = 0x0100_0002;
const SELECT: GameMessageKind = GameMessageKind::SelectTheseUnits;
const LOCK: GameMessageKind = GameMessageKind::LockUnlock;

impl Session {
    fn gates(&self) -> [UnitId; 2] {
        self.store.update(|world| {
            let owner = PlayerId::new(1).unwrap();
            let class = ClassId::new(1);
            world.unit_classes_mut().insert(class, UnitClass::new());
            [FIRST, SECOND].map(|id| {
                let mut gate = Box::new(Unit::new(true));
                gate.rts.player = Some(owner);
                gate.rts.object_kind = ObjectKind::ComplexUnit;
                gate.rts.unit_id = id;
                gate.rts.is_valid = true;
                gate.rts.tile_xy = Some([0, 0]);
                gate.rts.tile_node = Some(UnitId::from_parts(1, u32::MAX));
                gate.unit.hit_points = 50;
                gate.unit.unit_class = Some(class);
                let (key, handle) = world.units_mut().insert(gate, false);
                world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
                let bucket = &mut world.player_mut(owner).unwrap().buckets[(id & 127) as usize];
                bucket.first = Some(handle);
                bucket.count = 1;
                key
            })
        })
    }

    fn check_selection(&self, gates: [UnitId; 2], ids: &[u32], locked: [bool; 2]) {
        self.store.inspect(|world| {
            let sender = world.player(PlayerId::new(1).unwrap()).unwrap();
            assert!(!sender.fields.jit_manufacturing);
            let active = sender.objects.active_group;
            let group = world.groups().get(active).unwrap();
            let actual: Vec<_> =
                group.units.iter().map(|&member| world.units().get_by_handle(member).unwrap().rts.unit_id).collect();
            assert_eq!(actual, ids);
            assert_eq!(gates.map(|key| world.units().get(key).unwrap().complex.is_locked), locked);
            for key in gates {
                let id = world.units().get(key).unwrap().rts.unit_id;
                assert_eq!(world.units().holders(key), Some(1 + u32::from(ids.contains(&id))));
            }
        });
    }
}

#[test]
fn selected_members_receive_commands_only_in_their_own_session() {
    let mut a = Session::new();
    let mut b = Session::new();
    let left = a.gates();
    let right = b.gates();
    let empty = [0; EE_NETMSG_RECORD_BYTES];
    let mut lock = empty;
    lock[record_member(LOCK, 1).unwrap().offset] = 1;
    // A missing ID in the middle and a duplicate cannot add phantom references.
    let list: Vec<_> = [SECOND, FIRST + 99, FIRST, SECOND].into_iter().flat_map(u32::to_le_bytes).collect();
    a.execute(Framing::Selection, SELECT, 17, empty, &list);
    b.execute(Framing::Selection, SELECT, 18, empty, &FIRST.to_le_bytes());
    a.check_selection(left, &[SECOND, FIRST], [false, false]);
    b.check_selection(right, &[FIRST], [false, false]);

    a.execute(Framing::Command, LOCK, 17, lock, &[]);
    b.execute(Framing::Command, LOCK, 17, lock, &[]);
    a.check_selection(left, &[SECOND, FIRST], [true, true]);
    b.check_selection(right, &[], [false, false]);

    b.execute(Framing::Selection, SELECT, 19, empty, &SECOND.to_le_bytes());
    a.execute(Framing::Selection, CLEAR, 20, empty, &[]);
    b.execute(Framing::Command, LOCK, 19, lock, &[]);
    a.check_selection(left, &[], [true, true]);
    b.check_selection(right, &[SECOND], [false, true]);
    assert_eq!((a.last_selection, b.last_selection), (20, 19));
}

#[test]
fn saved_recall_restores_members_and_formation_before_the_next_command() {
    const SAVE: GameMessageKind = GameMessageKind::SavedGroupCreate;
    const RECALL: GameMessageKind = GameMessageKind::SavedGroupSelect;
    let mut world = World::new();
    let slot = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = PlayerId::new(1).unwrap();
    player.rts.slot = 1;
    player.lists = Some(Box::default());
    world.set_player(slot, player);
    world.initialize_player_groups(slot);
    let mut session = Session { store: WorldStore::new(world), last_selection: 0, counted: 0, removed: None };
    let [first, second] = session.gates();
    let empty = [0; EE_NETMSG_RECORD_BYTES];
    session.execute(Framing::Selection, SELECT, 17, empty, &SECOND.to_le_bytes());
    let mut save = empty;
    save[record_member(SAVE, 1).unwrap().offset] = 3;
    session.store.update(|sim_world| {
        AcceptedSelection::decode(1, SAVE, &mut save, &[], false).unwrap().apply(&session.store, sim_world)
    });
    session.execute(Framing::Selection, SELECT, 18, empty, &FIRST.to_le_bytes());

    let mut recall = empty;
    recall[record_member(RECALL, 1).unwrap().offset] = 3;
    recall[record_member(RECALL, 2).unwrap().offset] = 1;
    let projection = AcceptedSelection::decode(1, RECALL, &mut recall, &[], false).unwrap().recall().unwrap();
    assert_eq!(projection.slot, 1);
    assert!(projection.center_camera);
    session.execute(Framing::Selection, RECALL, 19, recall, &[]);
    let mut lock = empty;
    lock[record_member(LOCK, 1).unwrap().offset] = 1;
    session.execute(Framing::Command, LOCK, 19, lock, &[]);
    session.store.inspect(|world| {
        let groups = &world.player(slot).unwrap().objects;
        let active = world.groups().get(groups.active_group).unwrap();
        let key = groups.groups[3];
        let saved = world.groups().get(key).unwrap();
        assert_eq!(active.saved_group, ee_sim::world::group::HotKeyLink::Group(key.unwrap()));
        assert!(active.formation.is_some());
        assert_eq!(active.formation, saved.formation);
        assert_eq!(active.units, saved.units);
        assert_eq!(active.units, [world.units().get(second).unwrap().key().unwrap()]);
        assert!(!world.units().get(first).unwrap().complex.is_locked);
        assert!(world.units().get(second).unwrap().complex.is_locked);
        assert_eq!(world.units().holders(first), Some(1));
        assert_eq!(world.units().holders(second), Some(3));
    });
}

#[test]
fn immediate_unload_releases_a_dead_passenger_only_once_from_a_live_enabled_carrier() {
    use ee_sim::netmsg::bodies::AcceptedUnload;
    let session = Session::new();
    let [carrier, cargo] = session.gates();
    session.store.update(|world| {
        let passenger = world.units_mut().get_mut(cargo).unwrap();
        passenger.unit.hit_points = 0;
        passenger.complex.container = Some(carrier);
        let hold = &mut world.units_mut().get_mut(carrier).unwrap().complex;
        hold.cargo.push(Some(cargo));
        assert_eq!(world.units_mut().add_holder(cargo), Some(2));
        assert_eq!(world.units_mut().add_holder(carrier), Some(2));
    });
    let unload = || {
        let kind = GameMessageKind::ImmediateCargoUnload;
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        let mut record = Record::new(kind, &mut fields);
        record.set_u32(1, FIRST);
        record.set_u32(2, SECOND);
        fields[record_member(kind, 3).unwrap().offset] = 1;
        session
            .store
            .update(|sim_world| AcceptedUnload::decode(kind, &mut fields).unwrap().apply(&session.store, sim_world));
    };
    for (hp, disabled, aboard) in [(0, false, true), (1, true, true), (1, false, false), (1, false, false)] {
        session.store.update(|world| {
            let unit = world.units_mut().get_mut(carrier).unwrap();
            unit.unit.hit_points = hp;
            unit.complex.is_disabled = disabled;
        });
        unload();
        session.store.inspect(|world| {
            assert_eq!(world.units().get(carrier).unwrap().complex.cargo.len(), usize::from(aboard));
            assert_eq!(world.units().get(cargo).unwrap().complex.container, aboard.then_some(carrier));
            for unit in [carrier, cargo] {
                assert_eq!(world.units().holders(unit), Some(1 + u32::from(aboard)));
            }
        });
    }
}

const HEALTH: usize = 9;

fn prepare_health_improvement(world: &mut World, buyer: PlayerId) {
    use ee_data::tables::{upgrade_default, SimulationData};
    use ee_data::world_constants::EEWorldConstant::kWorldUnitImprovementPointsMax;
    use ee_sim::ids::UpgradeDataHandle;
    use ee_sim::world::UnitClassUpgrade;

    let mut data = SimulationData::default();
    let limit = kWorldUnitImprovementPointsMax as usize;
    data.world_entries.resize(limit + 1, Default::default());
    data.world_entries[limit].long_value = 10;
    let mut row = upgrade_default();
    row.max_level = 3;
    row.factors[HEALTH].offset = 0.1;
    data.upgrades.push(Some((1, row)));
    world.install_data(data.into());

    let tech = world.tech_mut();
    let tree = tech.new_tree();
    let epoch = tech.prepare_epoch(tree, 0);
    let node = tech.prepare_node(epoch);
    let fields = &mut tech.node_data_mut(node).unwrap().fields;
    fields.id = TechnologyId::new(120);
    fields.costs[ResourceType::WOOD.index()] = 7;
    tech.index_database_node(epoch, 0, node);

    let class = ClassId::new(1);
    let kind = world.class_mut(class).unwrap();
    kind.fields.unit_type = ClassId::new(1);
    kind.fields.technology = Some(TechnologyId::new(120));
    kind.fields.hit_points = 50;
    kind.links.improvements = UpgradeDataHandle::from_raw(1);
    let upgrade = world.register_upgrade(UnitClassUpgrade::new(Some(class)));
    let player = world.player_mut(buyer).unwrap();
    player.objects.technologies = Some(tree);
    player.objects.upgrades = vec![None, Some(upgrade)];
    player.saved.resource_caps[ResourceType::WOOD.index()] = 40;
}

#[test]
fn accepted_improvement_charges_the_current_owner_and_rechecks_life_on_replay() {
    use ee_sim::netmsg::bodies::AcceptedImprovement;

    let session = Session::new();
    let [target, _] = session.gates();
    let new_owner = PlayerId::new(2).unwrap();
    let mut bytes = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(GameMessageKind::ImproveUnit, &mut bytes);
    record.set_u32(1, FIRST);
    record.set_i32(2, HEALTH as i32);
    let input = AcceptedImprovement::decode(&record).unwrap();
    let purchase = || session.store.update(|world| input.apply_in(world));

    session.store.update(|world| {
        prepare_health_improvement(world, new_owner);
        // The saved ID still belongs to player one's lookup bucket.
        world.units_mut().get_mut(target).unwrap().rts.player = Some(new_owner);
        world.player_mut(new_owner).unwrap().saved.resource_caps[ResourceType::WOOD.index()] = 6;
    });
    // Do not charge or enqueue a rejected quote. The same wire order
    // must see a later deposit before evaluating affordability again.
    let _ = purchase();
    session.store.update(|world| {
        let buyer = world.player_mut(new_owner).unwrap();
        assert_eq!(buyer.saved.resource_caps[ResourceType::WOOD.index()], 6);
        assert!(!buyer.fields.queued.map.contains_key(&ClassId::new(1)));
        buyer.saved.resource_caps[ResourceType::WOOD.index()] = 40;
    });
    assert_eq!(purchase(), Some(()));
    session.store.update(|world| {
        let buyer = world.player_mut(new_owner).unwrap();
        assert_eq!(buyer.saved.resource_caps[ResourceType::WOOD.index()], 33);
        assert_eq!(buyer.fields.queued.map[&ClassId::new(1)].1, [kImprovementHitPoints]);
        // Level two costs twice as much. Reject just below that price,
        // then allow the exact balance, without charging level three.
        buyer.saved.resource_caps[ResourceType::WOOD.index()] = 13;
    });
    let _ = purchase();
    session.store.update(|world| {
        let buyer = world.player_mut(new_owner).unwrap();
        assert_eq!(buyer.saved.resource_caps[ResourceType::WOOD.index()], 13);
        assert_eq!(buyer.fields.queued.map[&ClassId::new(1)].1, [kImprovementHitPoints]);
        buyer.saved.resource_caps[ResourceType::WOOD.index()] = 14;
    });
    assert_eq!(purchase(), Some(()));
    session.store.update(|world| world.units_mut().get_mut(target).unwrap().unit.hit_points = 0);
    assert_eq!(purchase(), None);
    assert_eq!(session.wood(), 5);
    session.store.inspect(|world| {
        let buyer = world.player(new_owner).unwrap();
        assert_eq!(buyer.saved.resource_caps[ResourceType::WOOD.index()], 0);
        assert_eq!(buyer.fields.queued.map[&ClassId::new(1)].1, [kImprovementHitPoints; 2]);
    });
}

#[test]
fn remove_improvement_refunds_per_matching_member_and_prefers_waiting_orders() {
    let mut session = Session::new();
    let [first, second] = session.gates();
    let sender = PlayerId::new(1).unwrap();
    let list: Vec<_> = [FIRST, SECOND].into_iter().flat_map(u32::to_le_bytes).collect();
    session.execute(Framing::Selection, SELECT, 17, [0; EE_NETMSG_RECORD_BYTES], &list);
    session.store.update(|world| {
        prepare_health_improvement(world, sender);
        let queue = &mut world.player_mut(sender).unwrap().fields.queued;
        queue.map.insert(
            ClassId::new(1),
            (23., vec![kImprovementHitPoints, kImprovementHitPoints, kImprovementHitPoints, kImprovementArrowArmor]),
        );
        world.units_mut().get_mut(second).unwrap().unit.hit_points = 0;
    });
    let kind = GameMessageKind::RemoveImprovement;
    let mut fields = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(kind, &mut fields);
    record.set_u32(1, FIRST);
    record.set_i32(2, HEALTH as i32);

    // The dead member cannot cancel a second order. Refund at level three
    // after removal and leave the running timer alone.
    session.execute(Framing::Command, kind, 17, fields, &[]);
    session.store.update(|world| {
        let player = world.player(sender).unwrap();
        assert_eq!(player.saved.resource_caps[ResourceType::WOOD.index()], 40 + 3 * 7);
        assert_eq!(
            player.fields.queued.map[&ClassId::new(1)],
            (23., vec![kImprovementHitPoints, kImprovementHitPoints, kImprovementArrowArmor])
        );
        world.units_mut().get_mut(second).unwrap().unit.hit_points = 50;
        world.units_mut().get_mut(first).unwrap().unit.hit_points = 0;
    });
    // A dead click target suppresses the whole selection.
    session.execute(Framing::Command, kind, 17, fields, &[]);
    assert_eq!(session.wood(), 61);
    session.store.update(|world| world.units_mut().get_mut(first).unwrap().unit.hit_points = 50);
    // Two live members now remove the waiting and then running orders.
    session.execute(Framing::Command, kind, 17, fields, &[]);
    session.store.inspect(|world| {
        let player = world.player(sender).unwrap();
        assert_eq!(player.saved.resource_caps[ResourceType::WOOD.index()], 61 + 2 * 7 + 7);
        assert_eq!(player.fields.queued.map[&ClassId::new(1)], (0., vec![kImprovementArrowArmor]));
    });
}

#[test]
fn server_batch_tracks_player_ids_through_slot_changes_and_skips_departed_senders() {
    use ee_sim::netmsg::bodies::replay::{Cursor, Error, Message, Rules};
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    let session = Session::new();
    let mut cursor = Cursor::default();
    let message = |slot, kind, fast, fields| Message { slot, target: BROADCAST, kind, fast, fields, list: &[] };
    let header = |inputs| TickHeader { inputs, ticks: 2, speed_divisor: 1 };
    let empty = [0; EE_NETMSG_RECORD_BYTES];
    let mut first = [
        message(1, CLEAR.into(), 7, empty),
        message(1, STOCK.into(), 7, stock(8, false)),
        Message { target: 1, ..message(1, STOCK.into(), 7, stock(10, true)) },
        message(1, COLLISION.into(), 6, collision(99)),
        message(1, COLLISION.into(), 7, collision(16)),
    ];
    assert_eq!(cursor.play(&session.store, rules, header(4), &mut first), Err(Error::Count));
    assert_eq!(cursor.processed, 0);
    assert_eq!(session.store.inspect(|world| world.saved_physics()).current_tick, 0);
    cursor.play(&session.store, rules, header(5), &mut first).unwrap();
    assert_eq!((cursor.processed, cursor.selection[1], session.wood(), session.collision_unit()), (4, 7, 15, 16));
    session.store.update(|world| world.player_mut(PlayerId::new(1).unwrap()).unwrap().rts.slot = 9);
    let mut flags = empty;
    flags[..4].copy_from_slice(&[2, 1, 0, 1]);
    let mut next = [
        message(1, COLLISION.into(), 7, collision(33)),
        message(9, COLLISION.into(), 7, collision(42)),
        message(9, REMOVE, 0, flags),
        message(2, COLLISION.into(), 0, collision(55)),
    ];
    cursor.play(&session.store, rules, header(4), &mut next).unwrap();
    assert_eq!((cursor.processed, session.collision_unit()), (8, 42));
    let saved = session.store.inspect(|world| world.saved_physics());
    assert_eq!((saved.current_tick, saved.ticks_to_process, saved.tick_time_ms), (4, 2, 500));
    let mut bad = [
        message(9, COLLISION.into(), 7, collision(19)),
        message(9, NO_COMMAND, 7, empty),
        message(9, COLLISION.into(), 7, collision(22)),
    ];
    assert_eq!(
        cursor.play(&session.store, rules, header(3), &mut bad),
        Err(Error::Unsupported { index: 1, kind: NO_COMMAND })
    );
    assert_eq!((cursor.processed, session.collision_unit()), (10, 19));
}

#[test]
fn removal_after_a_selection_callback_precedes_the_next_command_and_stops_at_an_error() {
    use ee_sim::netmsg::bodies::replay::{Cursor, Error, Message, Rules};
    let session = Session::new();
    let mut cursor = Cursor::default();
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    let header = TickHeader { inputs: 6, ticks: 1, speed_divisor: 1 };
    let mut leave = [0; EE_NETMSG_RECORD_BYTES];
    leave[0] = 2;
    let empty = [0; EE_NETMSG_RECORD_BYTES];
    let message = |slot, kind, fast, fields| Message { slot, target: BROADCAST, kind, fast, fields, list: &[] };
    let mut commands = [
        message(1, CLEAR.into(), 4, empty),
        message(1, REMOVE, 0, leave),
        message(2, NO_COMMAND, 0, empty), // The departed player cannot execute even what is no command.
        message(1, COLLISION.into(), 4, collision(31)),
        message(1, NO_COMMAND, 4, empty),
        message(1, COLLISION.into(), 4, collision(99)),
    ];
    assert_eq!(
        cursor.play(&session.store, rules, header, &mut commands),
        Err(Error::Unsupported { index: 4, kind: NO_COMMAND })
    );
    assert_eq!((cursor.processed, cursor.selection[1], session.collision_unit()), (5, 4, 31));
    assert!(!session.store.inspect(|world| world.player(PlayerId::new(1).unwrap()).unwrap().fields.jit_manufacturing));
}

#[test]
fn cursor_rejects_partial_or_unknown_state_and_preserves_pending_order() {
    use ee_sim::netmsg::bodies::{
        replay::Cursor,
        DaylightCommand::{Snap, Toggle},
    };
    let cursor = Cursor {
        processed: i32::MIN,
        selection: std::array::from_fn(|i| 255 - i as u8),
        pending_daylight: vec![Toggle, Snap, Toggle, Toggle],
    };
    let mut bytes = cursor.checkpoint().unwrap();
    assert_eq!(Cursor::restore(&bytes).unwrap(), cursor);
    let mut legacy = bytes.clone();
    legacy[4] = 1;
    legacy.remove(9 + 16);
    let mut expected = cursor.clone();
    expected.selection[16] = 0;
    assert_eq!(Cursor::restore(&legacy).unwrap(), expected);
    for end in 0..bytes.len() {
        assert!(Cursor::restore(&bytes[..end]).is_err());
    }
    bytes.push(0);
    assert!(Cursor::restore(&bytes).is_err());
    bytes.pop();
    *bytes.last_mut().unwrap() = 2;
    assert!(Cursor::restore(&bytes).is_err());
    *bytes.last_mut().unwrap() = 0;
    bytes[4] += 1;
    assert!(Cursor::restore(&bytes).is_err());
}

#[test]
fn replay_group_orders_write_back_only_after_fast_selection_admission() {
    use ee_sim::netmsg::bodies::replay::{Cursor, Message, Rules};
    let rules = Rules { ticks_per_second: 2, cheats_enabled: true, victory: None };
    let session = Session::new();
    session.store.update(|world| {
        let player = world.player_mut(PlayerId::new(1).unwrap()).unwrap();
        player.rts.slot = 9;
        // An uninstalled class keeps this focused on the real order's
        // fallback and writeback: nothing is created.
        player.fields.hack_unit_class = Some(ee_sim::ids::ClassId::new(73));
    });
    // The order is refused when its place is outside the map.
    install_order_terrain(&session.store);
    let mut cursor = Cursor::default();
    cursor.selection[1] = 7;
    let mut hack = Message {
        slot: 9,
        target: BROADCAST,
        kind: GameMessageKind::HackANewUnit.into(),
        fast: 7,
        fields: [0; EE_NETMSG_RECORD_BYTES],
        list: &[],
    };
    hack.record().unwrap().set_i32(1, -1);
    let mut path = Message { kind: GameMessageKind::PathTo.into(), fields: [0; EE_NETMSG_RECORD_BYTES], ..hack };
    let mut record = path.record().unwrap();
    record.set_f32(2, 1.25);
    record.set_f32(3, 2.5);
    let mut messages = [Message { fast: 6, ..hack }, Message { slot: 1, ..hack }, hack, path];
    let header = TickHeader { inputs: 4, ticks: 1, speed_divisor: 1 };
    cursor.play(&session.store, rules, header, &mut messages).unwrap();
    assert_eq!(messages[0].fields, hack.fields);
    assert_eq!(messages[1].fields, hack.fields);
    hack.record().unwrap().set_i32(1, 73);
    assert_eq!(messages[2].fields, hack.fields);
    assert_eq!(messages[3].fields, path.fields, "empty selection retains the requested destination");
    assert_eq!(cursor.processed, 4);
}

#[test]
fn headerless_path_replay_projects_onto_installed_terrain_and_writes_only_the_destination() {
    use ee_sim::netmsg::bodies::replay::{Cursor, Message, Rules};
    let session = Session::new();
    session.store.update(|world| world.set_standalone_rate(2, 1.));
    let [gate, _] = session.gates();
    install_order_terrain(&session.store);
    let mut cursor = Cursor::default();
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    let list = FIRST.to_le_bytes();
    let mut select = Message {
        slot: 1,
        target: BROADCAST,
        kind: SELECT.into(),
        fast: 9,
        fields: [0; EE_NETMSG_RECORD_BYTES],
        list: &list,
    };
    cursor.execute(&session.store, rules, 0, Framing::Selection, &mut select).unwrap();
    // The address still sets the destination, but the dead member doesn't
    // join any newly created group or start pathfinding.
    session.store.update(|world| world.units_mut().get_mut(gate).unwrap().unit.hit_points = 0);
    let mut path = Message { kind: GameMessageKind::PathTo.into(), list: &[], ..select };
    let mut record = path.record().unwrap();
    record.set_f32(1, 0.75);
    record.set_f32(2, -1.7);
    record.set_f32(3, 2.5);
    let mut expected = path.fields;
    cursor.execute(&session.store, rules, 1, Framing::Command, &mut path).unwrap();
    let record = path.record().unwrap();
    let (x, y) = (record.f32(2), record.f32(3));
    assert_ne!(x, -1.7);
    assert_eq!((x.fract().abs(), y.fract().abs()), (0.5, 0.5));
    let mut mapped = Record::new(path.kind.game().unwrap(), &mut expected);
    mapped.set_f32(2, x);
    mapped.set_f32(3, y);
    assert_eq!(path.fields, expected);
}

#[test]
fn replay_tribute_uses_the_recipient_seat_and_preserves_the_senders_paid_stock() {
    use ee_sim::netmsg::bodies::replay::{Cursor, Message, Rules};
    let session = Session::new();
    session.store.update(|world| world.player_mut(PlayerId::new(2).unwrap()).unwrap().rts.slot = 9);
    let kind = GameMessageKind::PayTribute;
    let mut pay = Message {
        slot: 1,
        fast: 0,
        target: BROADCAST,
        kind: kind.into(),
        fields: [0; EE_NETMSG_RECORD_BYTES],
        list: &[],
    };
    let mut record = Record::new(kind, &mut pay.fields);
    for (index, amount) in (1..=5).zip([21, 52, 63, 44, 35]) {
        record.set_u32(index, amount);
    }
    pay.fields[record_member(kind, 6).unwrap().offset] = 2;
    let jit = Message { kind: GameMessageKind::JitManufacturing.into(), fields: [0; EE_NETMSG_RECORD_BYTES], ..pay };
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    Cursor::default()
        .play(&session.store, rules, TickHeader { inputs: 2, ticks: 1, speed_divisor: 1 }, &mut [pay, jit])
        .unwrap();
    session.store.inspect(|world| {
        let sender = world.player(PlayerId::new(1).unwrap()).unwrap();
        let receiver = world.player(PlayerId::new(2).unwrap()).unwrap();
        assert!(!sender.fields.jit_manufacturing);
        assert_eq!(sender.saved.resource_caps[ResourceType::WOOD.index()], 5);
        assert_eq!(&sender.saved.tributes[..5], &[21, 35, 44, 52, 63]);
        assert_eq!(&receiver.saved.resource_caps[2..7], &[21, 35, 44, 52, 63]);
    });
}

fn install_order_terrain(store: &WorldStore) {
    store.update(|world| {
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        map.rts.size = 8;
        map.terrain.create_flat_mesh(4, 4);
        map.reserve_tiles(64);
        map.reset_grid(64);
        for y in 0..8 {
            for x in 0..8 {
                let (index, _) = map.take_next_tile(2.).unwrap();
                map.set_grid_slot(x, y, Some(index));
            }
        }
        world.install_map(map);
    });
}

fn register_citizen(store: &WorldStore) -> UnitHandle {
    use ee_sim::units::player::{refs_of, with_ref};
    let player_id = PlayerId::new(1).unwrap();
    let (player, worker) = store.update(|world| {
        // Roster registration checks the citizen node before updating
        // capitol permissions. The requested building remains unavailable.
        let tree = world.tech_mut().new_tree();
        world.player_mut(player_id).unwrap().objects.technologies = Some(tree);
        let epoch = world.tech_mut().prepare_epoch(tree, 0);
        let citizen = world.tech_mut().prepare_node(epoch);
        world.tech_mut().node_data_mut(citizen).unwrap().fields.id = known::tech::CITIZEN;
        world.tech_mut().index_database_node(epoch, 0, citizen);
        let class = ClassId::new(17);
        let mut row = UnitClass::new();
        row.fields.category = ee_sim::unit_ids::EEUnitCategory::kUnitCategoryLandCitizen;
        row.fields.unit_type = ClassId::new(17);
        world.unit_classes_mut().insert(class, row);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(player_id);
        unit.rts.object_kind = ObjectKind::ComplexUnit;
        unit.rts.unit_id = FIRST;
        unit.rts.is_valid = true;
        unit.unit.hit_points = 50;
        unit.unit.unit_class = Some(class);
        unit.complex.is_commandable = true;
        let (key, worker) = world.units_mut().insert(unit, false);
        world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
        (world.player(player_id).unwrap().key(), worker)
    });
    with_ref(&refs_of(store, player).unwrap(), |p| {
        store.update(|sim_world| p.add_unit(store, worker, true, sim_world))
    });
    worker
}

#[test]
fn server_replays_ground_attack_and_build_with_a_registered_citizen() {
    use ee_sim::netmsg::bodies::replay::{Cursor, Message, Rules};
    let session = Session::new();
    let store = &session.store;
    install_order_terrain(store);
    let player_id = PlayerId::new(1).unwrap();
    let worker = register_citizen(store);
    let id = FIRST.to_le_bytes();
    let select = Message {
        slot: 1,
        target: BROADCAST,
        kind: SELECT.into(),
        fast: 3,
        fields: [0; EE_NETMSG_RECORD_BYTES],
        list: &id,
    };
    let mut attack = Message { kind: GameMessageKind::AttackGround.into(), list: &[], ..select };
    let mut record = attack.record().unwrap();
    record.set_f32(1, 2.5);
    record.set_f32(2, 2.5);
    let mut build = Message { kind: GameMessageKind::BuildUnit.into(), list: &[], ..select };
    let at = record_member(build.kind.game().unwrap(), 1).unwrap().offset;
    build.fields[at..at + 8].copy_from_slice(&[2.5_f32.to_le_bytes(), 2.5_f32.to_le_bytes()].concat());
    build.record().unwrap().set_i32(2, 31);
    let mut cursor = Cursor::default();
    let rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };
    let header = TickHeader { inputs: 3, ticks: 1, speed_divisor: 1 };
    cursor.play(store, rules, header, &mut [select, attack, build]).unwrap();
    // The worker cannot attack. The build prepares its group before it
    // discovers that the requested building has no technology node.
    store.inspect(|world| {
        let p = world.player(player_id).unwrap();
        let pending = &p.group_lists.as_ref().unwrap().pending;
        let group = world.groups().get(*pending.last().expect("pending construction")).unwrap();
        assert_eq!(group.units, [worker]);
        assert_eq!(world.groups().get(p.objects.active_group).unwrap().units, [worker]);
    });
}

fn land_session() -> (Session, UnitHandle) {
    land_session_after(0)
}

fn land_session_after(serial: u32) -> (Session, UnitHandle) {
    land_session_at(serial, (8, 32))
}

fn land_session_at(serial: u32, from: (i32, i32)) -> (Session, UnitHandle) {
    use ee_sim::app::storm::{StormContinent, StormSector, StormTerrain};
    use ee_sim::app::{active::StepList, active_ffi::active_set_list_in};
    use ee_sim::astar::continent_grid::TilePoint;
    let session = Session::after(serial);
    let store = &session.store;
    store.update(|world| {
        world.set_standalone_rate(2, 1.);
        let mut map = Box::new(ee_sim::world::Map::new(1.));
        map.rts.size = 64;
        map.rts.l195608 = 32;
        map.rts.l19560c = 94;
        map.rts.l195610 = 31;
        map.rts.f1955f4 = 1.;
        map.terrain.create_flat_mesh(32, 32);
        map.reserve_tiles(4096);
        map.reset_grid(4096);
        for y in 0..64 {
            for x in 0..64 {
                let (index, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(index));
                map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(TerrainType::LAND);
            }
        }
        world.install_map(map);
        // Two columns of 64 graph sectors share the land queue's map.
        let links: Vec<_> = (2u16..=129).map(|n| [n]).collect();
        let sectors: Vec<_> = links
            .iter()
            .enumerate()
            .map(|(index, next)| {
                let at = [(index / 64) as i32, (index % 64) as i32];
                StormSector {
                    center: at,
                    location: at,
                    kind: TileKind::Land,
                    neighbors: if index == 127 { &[] } else { next },
                }
            })
            .collect();
        let grid: Vec<_> = (1u16..=4096).map(|id| id.min(128)).collect();
        StormTerrain {
            continents: &[StormContinent { category: ContinentCategory::Land, tiles: &[TilePoint { x: 8, y: 32 }] }],
            sectors: &sectors,
            grid: &grid,
        }
        .install(world)
        .unwrap();
    });
    let unit = register_citizen(store);
    store.update(|world| {
        // Keep the unit out of the class/AI sweep so only path delivery
        // can change its waypoint deque during this test.
        active_set_list_in(world, StepList::Activate, &[]);
        let walker = world.units_mut().get_by_handle_mut(unit).unwrap();
        walker.rts.tile_xy = Some([from.0, from.1]);
        walker.physical_model.location.m[0][3] = from.0 as f32 + 0.5;
        walker.physical_model.location.m[1][3] = from.1 as f32 + 0.5;
        walker.waypoints = Some(Box::default());
        let class = walker.unit.unit_class.unwrap();
        let row = world.unit_classes_mut().get_mut(class).unwrap();
        row.fields.terrain_types[0] = true;
        row.fields.domains = Domains::LAND;
    });
    (session, unit)
}

fn queue_land(store: &WorldStore, unit: UnitHandle) {
    queue_route(store, unit, false);
}

fn queue_route(store: &WorldStore, unit: UnitHandle, graph: bool) {
    use ee_sim::astar::pm::{call, PathCall, PathReply};
    let (from, to) = if graph { ((0, 0), (1, 63)) } else { ((8, 32), (54, 32)) };
    queue_route_between(store, unit, graph, from, to);
    assert_eq!(
        store.update(|sim_world| call(store, PathCall::PathGoal { unit: Some(unit) }, sim_world)),
        PathReply::Goal((!graph).then_some(to))
    );
}

fn queue_route_between(store: &WorldStore, unit: UnitHandle, graph: bool, from: (i32, i32), to: (i32, i32)) {
    use ee_sim::astar::pm::{call, PathCall};
    store.update(|sim_world| {
        call(
            store,
            PathCall::RequestUnitPath {
                unit: Some(unit),
                from,
                to,
                unlimited: false,
                revs: 1024,
                graph,
                modifier: None,
                arg8: false,
            },
            sim_world,
        )
    });
}

fn advance_land(store: &WorldStore, unit: UnitHandle) {
    use ee_sim::astar::pm::{call, PathCall};
    use ee_sim::units::tick_driver::{CivilizationInputs, TickDriver};
    store.update(|world| {
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            ticks_to_process: 8,
            ..world.saved_physics()
        })
    });
    let pending_graph = || store.update(|w| call(store, PathCall::HasAutoPath { unit: Some(unit) }, w).flag());
    for n in 0..8 {
        let tick = TickDriver::begin(store, n).unwrap();
        let (resources, _) = store.update(|sim_world| tick.civilization(CivilizationInputs::default(), sim_world));
        let (storms, _) =
            store.update(|sim_world| resources.after_civilization(sim_world).weather(0., 0., None, sim_world));
        let (paths, update) = store.update(|sim_world| storms.advance_storms(sim_world));
        assert!(update.is_none());
        let (units, capture) = store
            .update(|sim_world| paths.after_weather(sim_world).after_area(sim_world).update_units(None, sim_world));
        capture.unwrap();
        let (completion, _) = store.update(|sim_world| {
            units.after_effects(sim_world).after_calamities(sim_world).after_log(false, &0, sim_world)
        });
        store.update(|sim_world| completion.finish(n + 1, sim_world));
        if !pending_graph()
            && store.update(|sim_world| call(store, PathCall::IsPathDone { unit: Some(unit) }, sim_world).flag())
        {
            break;
        }
    }
    assert!(!pending_graph());
    assert!(store.update(|sim_world| call(store, PathCall::IsPathDone { unit: Some(unit) }, sim_world).flag()));
}

#[test]
fn land_detours_keep_the_only_shallow_exit_after_a_blocked_diagonal_step() {
    use ee_sim::{
        unit_ids::{EEUnitCategory, EEUnitGoalKind},
        units::{
            cls_move_host::class_find_path, cu_body::game::Game, cu_world::set_blocking_unit,
            location::EeUnitsLocationGoal,
        },
        world::GoalKind,
    };

    enum Exit {
        Open,
        DeepWater,
        Occupied,
    }

    // Continental seed 472394349. The shallow pocket at (93, 84) beside
    // the raft has one walkable side at (94, 84). Translate it to the
    // test map and rotate it to check each exit direction.
    for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        let tile = |x: i32, y: i32| [32 + x * dx - y * dy, 32 + x * dy + y * dx];
        let point = |x, y| {
            let [x, y] = tile(x, y);
            [x as f32 + 0.5, y as f32 + 0.5, 0.]
        };
        for exit in [Exit::Open, Exit::DeepWater, Exit::Occupied] {
            let (session, unit) = land_session_at(0, (32, 32));
            let store = &session.store;
            let destination = point(4, 1);
            let (goal, class) = store.update(|world| {
                let map = world.map_mut().unwrap();
                for x in -1..=1 {
                    for y in -1..=1 {
                        let terrain = match (x, y) {
                            (0, 0) | (1, _) => TerrainType::SHALLOW_WATER,
                            _ => TerrainType::DEEP_WATER,
                        };
                        let [x, y] = tile(x, y);
                        map.tile_mut(x.into(), y.into()).unwrap().set_terrain_type(terrain);
                    }
                }

                let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, true, 0);
                world.goals_mut().set_kind_state(
                    goal,
                    GoalKind::Location(EeUnitsLocationGoal {
                        location: destination,
                        forced_move: true,
                        ..Default::default()
                    }),
                );
                let walker = world.units_mut().get_by_handle_mut(unit).unwrap();
                walker.complex.goal_state = Some(goal);
                walker.complex.active_goal = Some(goal);
                let id = walker.unit.unit_class.unwrap();
                let class = world.class_mut(id).unwrap();
                class.fields.category = EEUnitCategory::kUnitCategoryLand;
                class.fields.terrain_types[TerrainType::SHALLOW_WATER.index()] = true;
                (goal, class.as_handle())
            });

            // A forced move toward (97, 85) starts on the diagonal at (94, 85).
            queue_route_between(store, unit, false, (32, 32), tile(4, 1).into());
            advance_land(store, unit);
            store.update(|world| {
                let walker = world.units().get_by_handle(unit).unwrap();
                let original = walker.waypoints.as_deref().unwrap().locations();
                assert_eq!(original[0], point(1, 1));
                // A real obstacle or deep water at the side must still prevent escape.
                match exit {
                    Exit::Open => {}
                    Exit::DeepWater => {
                        let [x, y] = tile(1, 0);
                        let map = world.map_mut().unwrap();
                        map.tile_mut(x.into(), y.into()).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
                    }
                    Exit::Occupied => {
                        let mut blocker = Box::new(Unit::new(true));
                        blocker.rts.tile_xy = Some(tile(1, 0));
                        let (_, other) = world.units_mut().insert(blocker, false);
                        set_blocking_unit(&mut Game::for_owner(store), Some(unit), Some(other), world);
                    }
                }
                class_find_path(store, Some(class), Some(unit), world);

                let walker = world.units().get_by_handle(unit).unwrap();
                let path = walker.waypoints.as_deref().unwrap().locations();
                assert_eq!(walker.complex.goal_state, Some(goal));
                assert_eq!(path.last(), Some(&destination));
                if matches!(exit, Exit::Open) {
                    assert_eq!(walker.complex.collision_state, 1);
                    assert_eq!(path[0], point(1, 0));
                    assert!(!path.contains(&point(1, 1)));
                    for &[x, y, _] in &path {
                        let terrain = world.map().unwrap().tile(x as i64, y as i64).unwrap().terrain_type();
                        assert_ne!(terrain, TerrainType::DEEP_WATER);
                    }
                } else {
                    assert_eq!(walker.complex.collision_state, 2);
                    assert_eq!(path, original);
                }
            });
        }
    }
}

#[test]
fn standalone_ticks_complete_a_queued_land_route_and_release_the_walker() {
    let (session, unit) = land_session();
    let store = &session.store;
    let holders = store.inspect(|w| w.units().holders(w.units().id_of_handle(unit).unwrap()));
    queue_land(store, unit);
    advance_land(store, unit);
    let to = (54, 32);
    store.inspect(|world| {
        let walker = world.units().get_by_handle(unit).unwrap();
        assert_eq!(world.units().holders(world.units().id_of_handle(unit).unwrap()), holders);
        assert_eq!(walker.complex.num_path_requests, 1);
        assert!(walker.complex.is_path_done);
        let last = walker.waypoints.as_ref().unwrap().back().expect("delivered route");
        assert_eq!((last.location[0] as i32, last.location[1] as i32), to);
    });
}

#[test]
fn pending_land_route_checks_the_unit_detours_before_acquiring_references() {
    use ee_sim::astar::pm::land;
    use ee_sim::world::unit_fields::EeUnitsTilePoint;
    let (source, first) = land_session();
    let (target, second) = land_session_after(9);
    let blocked = [(10, 32), (11, 32), (10, 32)].map(|(x, y)| EeUnitsTilePoint { x, y });
    let edit = |store: &WorldStore, unit, tiles: &[EeUnitsTilePoint]| {
        store.update(|world| {
            let walker = world.units_mut().get_by_handle_mut(unit).unwrap();
            walker.complex.bounded_path_tiles = tiles.to_vec();
            walker.reference_count
        })
    };
    queue_land(&source.store, first);
    edit(&source.store, first, &blocked);
    let bytes = source.store.inspect(land::checkpoint).unwrap();
    let count = edit(&target.store, second, &[]);
    let mut changed = blocked;
    changed.swap(0, 1);
    for wrong in [&[][..], &blocked[..2], &changed[..]] {
        assert_eq!(edit(&target.store, second, wrong), count);
        let before = target.store.inspect(land::checkpoint).unwrap();
        assert!(target.store.update(|w| land::restore(w, &bytes)).is_err());
        assert_eq!(target.store.inspect(land::checkpoint).unwrap(), before);
    }
    assert_eq!(edit(&target.store, second, &blocked), count);
    target.store.update(|w| land::restore(w, &bytes)).unwrap();
    assert_eq!(target.store.inspect(land::checkpoint).unwrap(), bytes);
    advance_land(&source.store, first);
    advance_land(&target.store, second);
    assert_eq!(source.store.inspect(land::checkpoint).unwrap(), target.store.inspect(land::checkpoint).unwrap());
}

#[test]
fn standalone_land_checkpoint_rebinds_queued_and_delivered_routes() {
    use ee_sim::astar::pm::{call, land, PathCall, PathReply};
    let (a, first) = land_session();
    let (b, second) = land_session_after(9);
    assert_ne!(first, second);
    queue_land(&a.store, first);
    let pending = a.store.inspect(land::checkpoint).unwrap();
    let mut bad = pending.clone();
    bad[17] ^= 1;
    assert!(b.store.update(|world| land::restore(world, &bad)).is_err());
    assert_eq!(
        b.store.update(|sim_world| call(&b.store, PathCall::PathGoal { unit: Some(second) }, sim_world)),
        PathReply::Goal(None)
    );
    b.store.update(|world| land::restore(world, &pending)).unwrap();
    assert_eq!(b.store.inspect(land::checkpoint).unwrap(), pending);
    assert!(b.store.update(|world| land::restore(world, &pending)).is_err());
    for (store, unit) in [(&a.store, first), (&b.store, second)] {
        assert_eq!(
            store.update(|sim_world| call(store, PathCall::PathGoal { unit: Some(unit) }, sim_world)),
            PathReply::Goal(Some((54, 32)))
        );
        advance_land(store, unit);
    }
    let done = a.store.inspect(land::checkpoint).unwrap();
    assert_eq!(b.store.inspect(land::checkpoint).unwrap(), done);
    let (c, third) = land_session();
    c.store.update(|world| land::restore(world, &done)).unwrap();
    assert_eq!(c.store.inspect(land::checkpoint).unwrap(), done);
    let waypoints = |store: &WorldStore, unit| {
        store.inspect(|w| {
            let walker = w.units().get_by_handle(unit).unwrap();
            (walker.reference_count, walker.waypoints.as_ref().unwrap().locations())
        })
    };
    assert_eq!(waypoints(&a.store, first), waypoints(&b.store, second));
    assert_eq!(waypoints(&a.store, first), waypoints(&c.store, third));
}

#[test]
fn surface_ship_search_restores_its_water_modifier_and_releases_both_holders() {
    use ee_sim::unit_ids::EEUnitCategory::{kUnitCategoryNaval, kUnitCategoryNavalCitizen};
    surface_route(kUnitCategoryNaval, kUnitCategoryNavalCitizen);
    surface_route(kUnitCategoryNavalCitizen, kUnitCategoryNaval);
}

fn surface_route(category: ee_sim::unit_ids::EEUnitCategory, other: ee_sim::unit_ids::EEUnitCategory) {
    use ee_sim::astar::pm::{call, land, PathCall, PathReply};
    let ship = |serial| {
        let (session, handle) = land_session_after(serial);
        session.store.update(|world| {
            let map = world.map_mut().unwrap();
            map.init_unit_regions(8, 8);
            for y in 0..64 {
                for x in 0..64 {
                    map.tile_mut(x, y).unwrap().set_terrain_type(TerrainType::DEEP_WATER);
                }
            }
            let class = world.units().get_by_handle(handle).unwrap().unit.unit_class.unwrap();
            let fields = &mut world.unit_classes_mut().get_mut(class).unwrap().fields;
            fields.category = category;
            fields.domains = Domains::SEA;
            fields.terrain_types[0] = false;
            fields.terrain_types[1] = true;
        });
        (session, handle)
    };
    let (source, first) = ship(0);
    let (target, second) = ship(9);
    assert_ne!(first, second);
    let holders = |store: &WorldStore, unit| store.inspect(|w| w.units().get_by_handle(unit).unwrap().reference_count);
    let before = holders(&target.store, second);
    queue_land(&source.store, first);
    let pending = source.store.inspect(land::checkpoint).unwrap();
    target.store.update(|world| {
        let class = world.units().get_by_handle(second).unwrap().unit.unit_class.unwrap();
        world.class_mut(class).unwrap().fields.category = other;
        assert!(land::restore(world, &pending).is_err());
        world.class_mut(class).unwrap().fields.category = category;
        world.units_mut().get_by_handle_mut(second).unwrap().complex.water_state = 3;
        assert!(land::restore(world, &pending).is_err());
        world.units_mut().get_by_handle_mut(second).unwrap().complex.water_state = 0;
    });
    assert_eq!(holders(&target.store, second), before);
    assert_eq!(
        target.store.update(|sim_world| call(&target.store, PathCall::PathGoal { unit: Some(second) }, sim_world)),
        PathReply::Goal(None)
    );
    target.store.update(|world| land::restore(world, &pending)).unwrap();
    assert_eq!(target.store.inspect(land::checkpoint).unwrap(), pending);
    assert_eq!(holders(&target.store, second), before + 2);
    for (store, unit) in [(&source.store, first), (&target.store, second)] {
        advance_land(store, unit);
        assert_eq!(holders(store, unit), before);
        store.inspect(|w| {
            let route = w.units().get_by_handle(unit).unwrap().waypoints.as_ref().unwrap();
            let end = route.back().expect("delivered ship route");
            assert_eq!((end.location[0] as i32, end.location[1] as i32), (54, 32));
        });
    }
    let delivered = source.store.inspect(land::checkpoint).unwrap();
    assert_eq!(target.store.inspect(land::checkpoint).unwrap(), delivered);
    let (resumed, third) = ship(9);
    resumed.store.update(|world| land::restore(world, &delivered)).unwrap();
    assert_eq!(resumed.store.inspect(land::checkpoint).unwrap(), delivered);
    assert_eq!(holders(&resumed.store, third), before);
}

#[test]
fn weather_and_land_publish_together_without_graph_requests() {
    use ee_sim::app::storm::StormSchedule;
    use ee_sim::astar::pm::{call, PathCall, PathReply};

    let (source, walker) = land_session();
    source.store.update(|world| world.storms.install_manager(weather_key(1)));
    queue_land(&source.store, walker);
    let schedule = StormSchedule::default();
    let bytes = schedule.checkpoint_with_routes(&source.store, weather_key(1), &[]).unwrap();
    let (target, restored) = land_session();
    let mut damaged = bytes.clone();
    damaged[20] ^= 1;
    assert!(target.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &target.store,
        weather_key(2),
        schedule.max_storms,
        &damaged,
        sim_world
    )
    .is_err()));
    assert_eq!(
        target.store.update(|sim_world| call(&target.store, PathCall::PathGoal { unit: Some(restored) }, sim_world)),
        PathReply::Goal(None)
    );
    let loaded = target.store.update(|sim_world| {
        StormSchedule::restore_checkpoint(&target.store, weather_key(2), schedule.max_storms, &bytes, sim_world)
            .unwrap()
    });
    assert_eq!(loaded.checkpoint_with_routes(&target.store, weather_key(2), &[]).unwrap(), bytes);
    assert_eq!(
        target.store.update(|sim_world| call(&target.store, PathCall::PathGoal { unit: Some(restored) }, sim_world)),
        PathReply::Goal(Some((54, 32)))
    );

    let (occupied, other) = land_session();
    occupied.store.update(|world| world.storms.install_manager(weather_key(3)));
    assert!(occupied.store.update(|sim_world| StormSchedule::restore_checkpoint(
        &occupied.store,
        weather_key(2),
        schedule.max_storms,
        &bytes,
        sim_world
    )
    .is_err()));
    assert_eq!(
        occupied.store.update(|sim_world| call(&occupied.store, PathCall::PathGoal { unit: Some(other) }, sim_world)),
        PathReply::Goal(None)
    );
}

#[test]
fn mixed_graph_and_land_routes_resume_under_separate_budgets() {
    use ee_sim::app::storm::StormSchedule;
    use ee_sim::astar::{
        pm::{self, PathCall},
        request::{take_completed, EePathAsgFlags},
    };
    let (a, first) = land_session();
    let (b, second) = land_session_after(9);
    a.store.update(|world| world.storms.install_manager(weather_key(1)));
    let schedule = StormSchedule::default();
    assert_eq!(
        schedule.checkpoint(&a.store, weather_key(1)).unwrap(),
        schedule.checkpoint_with_routes(&a.store, weather_key(1), &[]).unwrap()
    );
    let graph = a.store.update(|sim_world| {
        pm::call(
            &a.store,
            PathCall::RequestPath {
                from: (0, 0),
                to: (1, 63),
                player: ee_sim::ids::PlayerId::new(1).unwrap().into(),
                flags: EePathAsgFlags { player: 1, flags: [true; 17] },
                kind: MachineType::LAND,
                revs: 500,
                modifier: None,
                unlimited: false,
            },
            sim_world,
        )
        .request()
        .unwrap()
    });
    queue_land(&a.store, first);
    let requests = [(99, graph)];
    assert!(schedule.checkpoint_with_requests(&a.store, weather_key(1), &requests).is_err());
    let bytes = schedule.checkpoint_with_routes(&a.store, weather_key(1), &requests).unwrap();
    let mut damaged = bytes.clone();
    damaged[20] ^= 1;
    assert!(b.store.update(|sim_world| StormSchedule::restore_checkpoint_with_requests(
        &b.store,
        weather_key(2),
        schedule.max_storms,
        &damaged,
        sim_world
    )
    .is_err()));
    let (loaded, handles) = b.store.update(|sim_world| {
        StormSchedule::restore_checkpoint_with_requests(
            &b.store,
            weather_key(2),
            schedule.max_storms,
            &bytes,
            sim_world,
        )
        .unwrap()
    });
    assert_eq!(loaded.checkpoint_with_routes(&b.store, weather_key(2), &[(99, handles[&99])]).unwrap(), bytes);
    for (store, walker) in [(&a.store, first), (&b.store, second)] {
        advance_land(store, walker);
        for _ in 0..12 {
            let mut tick = store.update(|sim_world| pm::PathUpdate::begin(store, sim_world).unwrap());
            assert!(store.update(|sim_world| tick.run(sim_world).is_none()), "isolated routes need no sector repair");
        }
    }
    let route = a.store.update(|world| take_completed(world, graph)).unwrap();
    assert!(route.len() > 90);
    assert_eq!(b.store.update(|world| take_completed(world, handles[&99])).unwrap(), route);
    assert_eq!(a.store.inspect(pm::land::checkpoint).unwrap(), b.store.inspect(pm::land::checkpoint).unwrap());
}

#[test]
fn full_match_restores_pending_tile_search_holders_only_with_the_turn() {
    match_with_pending_route(false, &[]);
}

#[test]
fn full_match_rebuilds_the_ordered_detours_before_restoring_a_search() {
    match_with_pending_route(false, &[(9, 32), (10, 32), (9, 32)]);
}

#[test]
fn full_match_restores_pending_unit_graph_without_reissuing_the_route() {
    match_with_pending_route(true, &[]);
}

fn match_with_pending_route(graph: bool, tiles: &[(i32, i32)]) {
    let blocked = tiles.iter().map(|&(x, y)| ee_sim::world::unit_fields::EeUnitsTilePoint { x, y }).collect::<Vec<_>>();
    use ee_sim::{
        astar::pm::land,
        units::{
            pm,
            tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Server, UnitArchive},
        },
    };

    let setup = |serial| -> (Session, UnitHandle, UnitId) {
        let (session, handle) = land_session_at(serial, if graph { (0, 0) } else { (8, 32) });
        let key = session.store.update(|world| {
            let key = world.units().id_of_handle(handle).unwrap();
            // land_session keeps a fixture reference and clears the activation
            // list directly. Leave just the player list before requesting a path.
            assert!(world.units_mut().set_holders(key, 1));
            for seat in [1, 2] {
                world.player_mut(PlayerId::new(seat).unwrap()).unwrap().kind.kind =
                    ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human;
            }
            let class = world.class_mut(ClassId::new(17)).unwrap();
            class.fields.is_complex = 1;
            class.links.physics_model = Some(pm::Kind::Land);
            drop(world.take_outputs());
            key
        });
        (session, handle, key)
    };

    let save = |session: &Session, server: &Server| {
        MatchArchive::save(
            &session.store,
            server,
            MatchSections { units: MatchUnits::All, ai: false, round: None, terrain: false },
        )
    };
    let (source, first, a) = setup(0);
    let (target, second, b) = setup(9);
    let server = Server::default();
    source.store.update(World::start_offline_projectiles);
    assert_ne!(first, second);
    queue_route(&source.store, first, graph);
    source.store.update(|world| world.units_mut().get_mut(a).unwrap().complex.bounded_path_tiles.clone_from(&blocked));
    let holds = 3;
    source.store.update(|world| {
        drop(world.take_outputs());
        assert_eq!(world.units().holders(a), Some(holds));
        assert!(UnitArchive::capture(world).is_err());
        world.units_mut().release_holder(a);
    });
    assert!(save(&source, &server).is_err());
    source.store.update(|w| w.units_mut().add_holder(a));
    let bytes = save(&source, &server).unwrap();
    let saved = MatchArchive::decode(&bytes).unwrap();
    let units = saved.units.as_ref().unwrap();
    let mut corrupt = units.encode().unwrap();
    assert_eq!(&corrupt[..4], b"EEUW");
    let last = corrupt.len() - 4;
    corrupt[last..].copy_from_slice(&(FIRST + 1).to_le_bytes());
    assert!(UnitArchive::decode(&corrupt).is_err());

    target.store.update(|world| {
        units.restore(world).unwrap();
        assert_eq!(world.units().get(b).unwrap().complex.bounded_path_tiles, blocked);
        assert_eq!(world.units().holders(b), Some(1));
    });
    if graph {
        let offset = bytes.windows(4).position(|b| b == b"LR04").expect("unit graph queued");
        let mut truncated = bytes.clone();
        // Suppress the graph section. Reject the leftover frontier before
        // reserving either the tile machine or the graph's references.
        truncated[offset + 3] = b'3';
        if let Ok(invalid) = MatchArchive::decode(&truncated) {
            assert!(invalid.restore_turn(&target.store, None).is_err());
        }
        assert_eq!(target.store.inspect(|world| world.units().holders(b)), Some(1));
    }
    let resumed = saved.restore_turn(&target.store, None).unwrap();
    assert_eq!(target.store.inspect(|world| world.units().holders(b)), Some(holds));
    assert_eq!(save(&target, &resumed).unwrap(), bytes);
    for (session, unit, key) in [(&source, first, a), (&target, second, b)] {
        advance_land(&session.store, unit);
        assert_eq!(session.store.inspect(|w| w.units().holders(key)), Some(1));
    }
    assert_eq!(source.store.inspect(land::checkpoint).unwrap(), target.store.inspect(land::checkpoint).unwrap());
}
