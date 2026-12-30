use super::*;
use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
use crate::units::player_stats::Statistic;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitField {
    HitPoints,
    Type,
    Category,
    MaxHitPoints,
    CanDisband,
    IsPacked,
    PackedClass,
    FlightTime,
    DeathSpawn,
    Complex,
    TileNode,
    Owner,
    PaidFor,
    Built,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayerField {
    Observer,
    CivChosen,
    Slot,
    ChatType,
    Enemy,
    SendsChat,
    Id,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NetworkField {
    ExecutingSelection,
    IsServer,
    CollisionSphereMode,
    LoadedHumans,
    LoadResponses,
    Humans,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Question {
    Unit(UnitField),
    Player(PlayerField),
    Network(NetworkField),
    Sender,
    Current,
    ByIndex,
    Group,
    Count,
    At(u32),
    FindUnit,
    CanPlace,
}
/// The sender's group: slot 0x60 in its first generation.
const SELECTED: i64 = 1 << 32 | 0x60;
fn selected() -> Option<GroupId> {
    GroupId::from_raw(SELECTED as u64)
}

#[derive(Default)]
struct Script {
    owner: Box<crate::world::game_hooks::TestOwner>,
    inspections: usize,
    commands: Vec<(Option<UnitHandle>, UnitCommand)>,
    player_commands: Vec<(u64, PlayerCommand)>,
    killed: Vec<Option<UnitHandle>>,
    after_kill: Vec<(Question, i64)>,
    after_jit: Vec<(Question, i64)>,
    quote: Option<DeleteRefund>,
    refunds: Vec<(DeleteRefund, usize)>,
    deletable: Vec<UnitHandle>,
    replies: LoadingReplies,
    answers: Vec<(Question, i64)>,
    reads: Vec<Question>,
    world: Vec<WorldCommand>,
    orders: Vec<(u64, Option<GroupId>, Order)>,
    options: Vec<(LobbyOption, i64)>,
    disbands: Vec<(u64, Option<UnitHandle>, f32)>,
    sounds: Vec<MessageSound>,
    decisions: Vec<(DecisionKind, Vec<i64>)>,
}
impl Script {
    fn on(mut self, q: Question, v: i64) -> Self {
        self.answers.push((q, v));
        self
    }
    fn answer(&mut self, q: Question) -> i64 {
        self.reads.push(q);
        self.answers.iter().rev().find(|a| a.0 == q).map_or(0, |a| a.1)
    }
}
impl Simulation for Script {
    fn is_complex(&mut self, _unit: Option<UnitHandle>) -> bool {
        true
    }
    fn can_delete(&mut self, unit: Option<UnitHandle>) -> bool {
        unit.is_some_and(|unit| self.deletable.contains(&unit))
    }
    fn delete_quote(&mut self, _unit: Option<UnitHandle>) -> Option<DeleteRefund> {
        self.quote.take()
    }
    fn unit_by_id(&mut self, _id: u32) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.answer(Question::FindUnit) as u64)
    }
    fn in_set(&mut self, _unit: Option<UnitHandle>, _set: usize) -> bool {
        false
    }
    fn land_building(&mut self, _unit: Option<UnitHandle>) -> bool {
        self.quote.is_some()
    }
    fn group_count(&mut self, _group: Option<GroupId>) -> u32 {
        self.answer(Question::Count) as u32
    }
    fn group_unit(&mut self, _group: Option<GroupId>, index: u32) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.answer(Question::At(index)) as u64)
    }
    fn group_contains(&mut self, _group: Option<GroupId>, _unit: Option<UnitHandle>) -> bool {
        false
    }
    fn hp(&mut self, _unit: Option<UnitHandle>) -> i32 {
        self.answer(Question::Unit(UnitField::HitPoints)) as i32
    }
    fn unit_type(&mut self, _unit: Option<UnitHandle>) -> ClassId {
        ClassId::new(self.answer(Question::Unit(UnitField::Type)) as u16)
    }
    fn category(&mut self, _unit: Option<UnitHandle>) -> Option<EEUnitCategory> {
        EEUnitCategory::from_id(self.answer(Question::Unit(UnitField::Category)) as u32)
    }
    fn max_hp(&mut self, _unit: Option<UnitHandle>) -> i32 {
        self.answer(Question::Unit(UnitField::MaxHitPoints)) as i32
    }
    fn disband_source(&mut self, _player: Option<PlayerHandle>, _unit: Option<UnitHandle>) -> Option<DisbandSource> {
        (self.answer(Question::Unit(UnitField::CanDisband)) != 0)
            .then_some(DisbandSource { technology: None, class: None })
    }
    fn packed(&mut self, _unit: Option<UnitHandle>) -> bool {
        self.answer(Question::Unit(UnitField::IsPacked)) != 0
    }
    fn packed_class(&mut self, _unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
        UnitClassHandle::from_u64(self.answer(Question::Unit(UnitField::PackedClass)) as u64)
    }
    fn flight_time(&mut self, _unit: Option<UnitHandle>) -> i32 {
        self.answer(Question::Unit(UnitField::FlightTime)) as i32
    }
    fn death_spawn(&mut self, _unit: Option<UnitHandle>) -> bool {
        self.answer(Question::Unit(UnitField::DeathSpawn)) != 0
    }
    fn complex(&mut self, _unit: Option<UnitHandle>) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.answer(Question::Unit(UnitField::Complex)) as u64)
    }
    fn has_tile(&mut self, _unit: Option<UnitHandle>) -> bool {
        self.answer(Question::Unit(UnitField::TileNode)) != 0
    }
    fn owner(&mut self, _unit: Option<UnitHandle>) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(self.answer(Question::Unit(UnitField::Owner)) as u64)
    }
    fn paid(&mut self, _unit: Option<UnitHandle>) -> bool {
        self.answer(Question::Unit(UnitField::PaidFor)) != 0
    }
    fn built(&mut self, _unit: Option<UnitHandle>) -> bool {
        self.answer(Question::Unit(UnitField::Built)) != 0
    }
    fn can_unpack(&mut self, player: Option<PlayerHandle>, request: &Replacement, map: PlacementMap) -> bool {
        assert!(matches!(map, PlacementMap::Published));
        assert_eq!(
            (player, request.unit, request.class),
            (
                Some(PlayerHandle::fixture(0x50)),
                Some(crate::ids::UnitHandle::fixture(0x11)),
                Some(UnitClassHandle::fixture(0x33))
            )
        );
        self.answer(Question::CanPlace) != 0
    }
    fn observer(&mut self, _handle: Option<PlayerHandle>) -> bool {
        self.answer(Question::Player(PlayerField::Observer)) != 0
    }
    fn civ_chosen(&mut self, _handle: Option<PlayerHandle>) -> bool {
        self.answer(Question::Player(PlayerField::CivChosen)) != 0
    }
    fn slot(&mut self, _handle: Option<PlayerHandle>) -> u8 {
        self.answer(Question::Player(PlayerField::Slot)) as u8
    }
    fn chat_type(&mut self, _handle: Option<PlayerHandle>) -> u32 {
        self.answer(Question::Player(PlayerField::ChatType)) as u32
    }
    fn enemy(&mut self, _handle: Option<PlayerHandle>, _index: usize) -> u32 {
        self.answer(Question::Player(PlayerField::Enemy)) as u32
    }
    fn sends_chat(&mut self, _handle: Option<PlayerHandle>, _index: usize) -> bool {
        self.answer(Question::Player(PlayerField::SendsChat)) != 0
    }
    fn player_id(&mut self, _handle: Option<PlayerHandle>) -> PlayerId {
        PlayerId::from_index(self.answer(Question::Player(PlayerField::Id)) as usize).expect("a player number")
    }
}
impl MsgHost for Script {
    fn simulation_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.owner.as_ref()
    }
    type Server = ();
    fn loading_server(&mut self) {}
    fn with_replies<R>(&mut self, _: (), edit: impl FnOnce(&mut LoadingReplies) -> R) -> Option<R> {
        Some(edit(&mut self.replies))
    }

    fn inspect<R>(&mut self, read: impl FnOnce(&mut dyn Simulation) -> R, _sim_world: &crate::World) -> R {
        self.inspections += 1;
        read(self)
    }
    fn executing_selection(&mut self) -> bool {
        self.answer(Question::Network(NetworkField::ExecutingSelection)) != 0
    }
    fn is_server(&mut self) -> bool {
        self.answer(Question::Network(NetworkField::IsServer)) != 0
    }
    fn collision_mode(&mut self) -> i32 {
        self.answer(Question::Network(NetworkField::CollisionSphereMode)) as i32
    }
    fn loaded_humans(&mut self) -> i16 {
        self.answer(Question::Network(NetworkField::LoadedHumans)) as i16
    }
    fn load_responses(&mut self) -> u8 {
        self.answer(Question::Network(NetworkField::LoadResponses)) as u8
    }
    fn humans(&mut self) -> u8 {
        self.answer(Question::Network(NetworkField::Humans)) as u8
    }

    fn sender(&mut self, _sim_world: &crate::World) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(self.answer(Question::Sender) as u64)
    }
    fn player(&mut self, _player: PlayerId, _sim_world: &crate::World) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(self.answer(Question::ByIndex) as u64)
    }
    fn current(&mut self, _sim_world: &crate::World) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(self.answer(Question::Current) as u64)
    }
    fn group(&mut self, _player: Option<PlayerHandle>, _sim_world: &crate::World) -> Option<GroupId> {
        GroupId::from_raw(self.answer(Question::Group) as u64)
    }

    fn decision(&mut self, kind: DecisionKind, values: &[i64]) {
        self.decisions.push((kind, values.to_vec()));
    }
    fn chat_text(&mut self, _text: ChatText, _unless_empty: bool) {}
    fn sound(&mut self, sound: MessageSound) {
        self.sounds.push(sound);
    }
    fn game_message(&mut self, _body: GameMessage, _sim_world: &mut crate::World) {}
    fn refund(&mut self, quote: DeleteRefund) {
        self.refunds.push((quote, self.killed.len()));
    }
    fn unit_command(&mut self, unit: Option<UnitHandle>, command: UnitCommand) {
        match command {
            UnitCommand::Jit => {
                self.commands.push((unit, command));
                self.answers.append(&mut self.after_jit);
            }
            UnitCommand::Kill => {
                self.killed.push(unit);
                self.answers.append(&mut self.after_kill);
            }
            UnitCommand::Disband { player, fraction, .. } => {
                self.disbands.push((PlayerHandle::opt_u64(player), unit, fraction))
            }
            _ => self.commands.push((unit, command)),
        }
    }
    fn player_command(&mut self, player: Option<PlayerHandle>, command: PlayerCommand, _sim_world: &mut crate::World) {
        // Feedback may synchronously reenter simulation code.
        assert!(self.owner.0.try_lock().is_ok());
        self.player_commands.push((PlayerHandle::opt_u64(player), command));
    }
    fn world_command(&mut self, command: WorldCommand, _sim_world: &mut crate::World) {
        self.world.push(command);
    }
    fn option(&mut self, option: LobbyOption, value: i64, _: &mut crate::World) {
        self.options.push((option, value));
    }
    fn order(&mut self, player: Option<PlayerHandle>, group: Option<GroupId>, order: Order) -> OrderResult {
        self.orders.push((PlayerHandle::opt_u64(player), group, order));
        match order {
            Order::PathTo { x, y, .. } => OrderResult::Moved { x: x + 1.0, y: y - 1.0 },
            Order::HackNewUnit { .. } => OrderResult::Created(ClassId::new(77)),
            _ => OrderResult::Done,
        }
    }
}
fn record(message_type: Kind, members: &[(u32, &[u8])]) -> [u8; EE_NETMSG_RECORD_BYTES] {
    let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
    for &(i, bytes) in members {
        let field = record_member(message_type, i).unwrap();
        assert_eq!(field.size, bytes.len());
        r[field.offset..field.offset + bytes.len()].copy_from_slice(bytes);
    }
    r
}

fn run(
    h: &mut Script,
    message_type: Kind,
    r: &mut [u8; EE_NETMSG_RECORD_BYTES],
    list: &[u8],
    sim_world: &mut crate::World,
) {
    if let Some(AcceptedEdit::Player(PlayerEdit::Record(edit))) = execute(h, message_type, 3, r, list, sim_world) {
        if let Some(notice) = h.simulation_owner().update(|world| edit.apply_in(world)) {
            notice.deliver(h, sim_world);
        }
    }
}

#[test]
fn cinematic_end_is_an_accepted_edit_before_any_game_dispatch() {
    let sim_world = &mut crate::World::new();
    let mut host = Script::default();
    let mut bytes = record(Kind::EndCinematic, &[]);
    assert!(matches!(
        execute(&mut host, Kind::EndCinematic, 3, &mut bytes, &[], sim_world),
        Some(AcceptedEdit::EndCinematic)
    ));
    assert!(host.world.is_empty());
}

#[test]
fn daylight_messages_wait_for_physics_without_dispatching_a_world_command() {
    let sim_world = &mut crate::World::new();
    let mut host = Script::default();
    let clock = host.simulation_owner().inspect(|world| world.shared.clock.clone());
    for (kind, expected, running, hour) in [
        (Kind::ToggleDayNight, DaylightCommand::Toggle, true, None),
        (Kind::SnapToDaylight, DaylightCommand::Snap, false, Some(0.35)),
    ] {
        let prior = host.simulation_owner().inspect(|world| world.saved_physics());
        let mut bytes = record(kind, &[]);
        let Some(AcceptedEdit::Daylight(input)) = execute(&mut host, kind, 3, &mut bytes, &[], sim_world) else {
            panic!("expected a queued daylight change")
        };
        assert_eq!(input, expected);
        assert_eq!(host.simulation_owner().inspect(|world| world.saved_physics()), prior);
        assert_eq!(clock.deliver_daylight(input), hour);
        assert_eq!(host.simulation_owner().inspect(|world| world.saved_physics()).time_of_day_runs, running);
    }
    assert!(host.world.is_empty());
}

#[test]
fn snap_remains_visible_before_projection_and_a_later_cycle_change() {
    use DaylightCommand::{Snap, Toggle};
    let mut world = crate::World::new();
    let clock = world.shared.clock.clone();
    world.publish_clock();
    let mut saved = world.physics_snapshot(None);
    saved.time_of_day_step = 0.007;
    saved.time_of_day_runs = true;
    world.install_legacy_physics(saved);
    let hour = clock.deliver_daylight(Snap);
    assert!(!world.published_physics().unwrap().time_of_day_runs);
    // Scenario startup can run while the worker waits to project the hour.
    world.set_time_of_day_running(true);
    assert_eq!(hour, Some(0.35));
    assert!(world.saved_physics().time_of_day_runs);
    assert_eq!(world.apply_daylight(&[Toggle, Snap, Toggle]), Some(0.35));
    assert!(world.saved_physics().time_of_day_runs);
    assert_eq!(world.saved_physics().time_of_day_step, 0.007);
}

#[test]
fn a_locked_speed_stays() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let mut header = FakeWorld::default();
    for locked in [false, true] {
        header.options.lock_speed = locked;
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let mut bytes = record(Kind::GameSpeed, &[(1, &2f32.to_le_bytes())]);
        let edit = execute(&mut Script::default(), Kind::GameSpeed, 3, &mut bytes, &[], &mut world);
        assert_eq!(matches!(edit, Some(AcceptedEdit::Speed(_))), !locked);
    }
}

#[test]
fn speed_message_updates_header_and_matches_standalone_clock_at_the_supplied_rate() {
    let sim_world = &mut crate::World::new();
    let mut host = Script::default();
    let mut game = crate::World::new();
    let receiver = game.shared.clone();
    let mut world = crate::World::new();
    for world in [&mut game, &mut world] {
        world.install_data(speed_table());
    }
    let kind = Kind::GameSpeed;
    let before = game.rts_record.game_speed;
    GameSpeed(2.).apply_live(&mut game, &world.shared, 16);
    assert_eq!(game.rts_record.game_speed, before);
    assert_eq!(game.saved_physics(), Default::default());
    for speed in [1.5f32, 0.875] {
        let mut bytes = record(kind, &[(1, &speed.to_le_bytes())]);
        let Some(AcceptedEdit::Speed(input)) = execute(&mut host, kind, 3, &mut bytes, &[], sim_world) else {
            panic!("expected speed command")
        };
        input.apply_live(&mut game, &receiver, 23);
        GameSpeed::decode(&Record::new(kind, &mut bytes)).unwrap().apply_in(&mut world, 23);
        assert_eq!(game.rts_record.game_speed, speed);
        assert_eq!(game.standalone_speed(), None);
        assert_eq!(world.standalone_speed(), Some(speed));
        assert_eq!(game.saved_physics().ticks_per_game_second, 23.0 / speed);
        assert_eq!(world.saved_physics().tick_time, game.saved_physics().tick_time);
        assert_eq!(world.saved_physics().tick_time_ms, game.saved_physics().tick_time_ms);
    }
    assert!(host.world.is_empty());
}

#[test]
fn collision_commands_replay_in_order_without_a_game_world() {
    let sim_world = &mut crate::World::new();
    let mut live = Script::default();
    let mut replay = crate::World::new();
    let untouched = crate::World::new();
    let kind = Kind::ToggleCollisionDetection;
    for (unit, mode, expected) in [
        (1_i32, 0_i32, (2000, 15)),
        (3, -1, (3, 15)),
        (0, -1, (3, 0)),
        (-1, -2, (3, 1)),
        (4, 1, (3, 1)),
        (8, -1, (8, 1)),
    ] {
        let mut bytes = record(kind, &[(1, &unit.to_le_bytes()), (2, &mode.to_le_bytes())]);
        run(&mut live, kind, &mut bytes, &[], sim_world);
        let settings = live.owner.0.lock().unwrap().collision_settings;
        assert_eq!((settings.unit(), settings.flags()), expected);
        assert!(Record::new(kind, &mut bytes).apply_local(&mut replay, None));
        assert_eq!(replay.collision_settings, settings);
        assert_eq!(untouched.collision_settings, Default::default());
    }
    assert!(live.world.is_empty());
    replay.clear();
    assert_eq!(replay.collision_settings, untouched.collision_settings);
}

#[test]
fn a_formation_order_without_a_player_or_a_known_kind_changes_no_group() {
    let mut world = crate::World::new();
    let group = world.groups_mut().alloc(crate::world::Group::default());
    install_selection(&mut world, Some(group));
    let player = accepted::sender(&world, 3).unwrap().handle();
    let kind = Kind::ChangeFormation;
    let mut bytes = record(kind, &[(1, &5_i32.to_le_bytes()), (2, &[1])]);
    let order = Record::new(kind, &mut bytes);
    assert!(order.apply_local(&mut world, None));
    assert!(world.groups().get(group).unwrap().formation.is_none());
    assert!(order.apply_local(&mut world, Some(player)));
    let formation = world.groups().get(group).unwrap().formation;
    assert!(formation.is_some());
    assert!(order.apply_local(&mut world, None));
    assert_eq!(world.groups().get(group).unwrap().formation, formation);
    // A number that names no formation keeps the group's.
    for number in [i32::MIN, -1, 8, i32::MAX] {
        let mut bytes = record(kind, &[(1, &number.to_le_bytes()), (2, &[0])]);
        assert!(Record::new(kind, &mut bytes).apply_local(&mut world, Some(player)));
        assert_eq!(world.groups().get(group).unwrap().formation, formation);
    }
}

#[test]
fn every_record_type_runs_on_an_empty_world() {
    let sim_world = &mut crate::World::new();
    for kind in Kind::ALL {
        let mut h = Script::default();
        let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
        run(&mut h, kind, &mut r, &[], sim_world);
    }
}

#[test]
fn build_gate_uses_the_record_player_and_truncates_tile_coordinates() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default().on(Question::Sender, 0x50);
    let point = [7.9_f32.to_le_bytes(), (-2.75_f32).to_le_bytes()].concat();
    let mut r = record(
        Kind::BuildGate,
        &[(1, &point), (2, &91_i32.to_le_bytes()), (3, &4_i32.to_le_bytes()), (4, &2_i32.to_le_bytes())],
    );
    run(&mut h, Kind::BuildGate, &mut r, &[], sim_world);
    assert!(h.reads.is_empty());
    assert_eq!(
        h.orders,
        [(
            0,
            None,
            Order::BuildGate(GateOrder {
                tile: [7, -2],
                technology: TechnologyId::new(91),
                direction: 4,
                player: PlayerId::new(2)
            })
        )]
    );
}

#[test]
fn smart_farmers_forwards_the_shift_bit_to_the_units_lane() {
    for queued in [false, true] {
        let mut h = Script::default().on(Question::Sender, 0x50).on(Question::Group, SELECTED);
        let mut r = record(Kind::SmartFarmers, &[(1, &71_i32.to_le_bytes()), (2, &[u8::from(queued)])]);
        run(&mut h, Kind::SmartFarmers, &mut r, &[], &mut crate::World::new());
        let order = Order::SmartFarmers { target: SavedUnitId::new(71), queued };
        assert_eq!(h.orders, [(0x50, selected(), order)]);
    }
}

#[test]
fn the_orders_go_to_the_units_lane_with_the_members() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default().on(Question::Sender, 0x50).on(Question::Group, SELECTED);
    let x = 3.5f32.to_le_bytes();
    let y = (-2.25f32).to_le_bytes();
    let mut r = record(Kind::PathTo, &[(1, &1.0f32.to_le_bytes()), (2, &x), (3, &y), (4, &[1]), (7, &[1])]);
    run(&mut h, Kind::PathTo, &mut r, &[], sim_world);
    let path = Order::PathTo {
        x: 3.5,
        y: -2.25,
        facing: 1.0,
        forced: true,
        rotating: false,
        queued: false,
        group_movement: true,
    };
    assert_eq!(h.orders[0], (0x50, selected(), path));
    // the moved point back in the record
    let m = Record::new(Kind::PathTo, &mut r);
    assert_eq!((m.f32(2), m.f32(3)), (4.5, -3.25));
    // the cheat's unit: the sender alone, the class made kept
    let mut h = Script::default().on(Question::Sender, 0x50);
    let mut r = record(Kind::HackANewUnit, &[(1, &9i32.to_le_bytes()), (3, &[2])]);
    run(&mut h, Kind::HackANewUnit, &mut r, &[], sim_world);
    assert_eq!(h.orders[0].1, None);
    assert_eq!(Record::new(Kind::HackANewUnit, &mut r).i32(1), 77);
    assert!(!h.reads.contains(&Question::Group));
    // the build: the tile through (long)
    let mut h = Script::default();
    let mut p = [0u8; 8];
    p[..4].copy_from_slice(&7.9f32.to_le_bytes());
    p[4..].copy_from_slice(&(-0.5f32).to_le_bytes());
    let mut r = record(Kind::BuildUnit, &[(1, &p), (2, &5i32.to_le_bytes()), (3, &[2])]);
    run(&mut h, Kind::BuildUnit, &mut r, &[], sim_world);
    assert_eq!(h.orders[0].2, Order::BuildUnit { technology: TechnologyId::new(5), x: 7, y: 0, queued: true });
}

#[test]
fn decoding_preserves_the_record_and_network_routing_is_separate() {
    let sim_world = &mut crate::World::new();
    let point = |x: f32, y: f32| {
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&x.to_le_bytes());
        bytes[4..].copy_from_slice(&y.to_le_bytes());
        bytes
    };
    let mut wall = record(
        Kind::BuildWall,
        &[(1, &point(2.5, -3.0)), (2, &point(4.0, 9.25)), (3, &7i32.to_le_bytes()), (4, &2i32.to_le_bytes())],
    );
    let build = Order::BuildWall { technology: TechnologyId::new(7), start: (2.5, -3.0), end: (4.0, 9.25) };
    assert_eq!(decode_order(&Record::new(Kind::BuildWall, &mut wall), Kind::BuildWall), Some(build));
    let mut host = Script::default().on(Question::ByIndex, 0x40).on(Question::Group, SELECTED);
    run(&mut host, Kind::BuildWall, &mut wall, &[], sim_world);
    assert_eq!(host.reads, [Question::ByIndex, Question::Group]);
    assert_eq!(host.orders, [(0x40, selected(), build)]);

    let mut rally = record(
        Kind::SetRallyGoal,
        &[(1, &point(5.0, 7.0)), (2, &(-1i32).to_le_bytes()), (3, &11i32.to_le_bytes()), (4, &[2])],
    );
    let mut host = Script::default().on(Question::Sender, 0x50);
    run(&mut host, Kind::SetRallyGoal, &mut rally, &[], sim_world);
    assert_eq!(host.reads, [Question::Sender]);
    assert_eq!(
        host.orders,
        [(
            0x50,
            None,
            Order::SetRallyGoal { building: SavedUnitId::new(11), x: 5.0, y: 7.0, target: None, queued: true }
        )]
    );

    let mut hack = record(Kind::HackANewUnit, &[(1, &9i32.to_le_bytes()), (2, &point(1.0, 2.5)), (3, &[5])]);
    let original = hack;
    let command = Order::HackNewUnit { unit_type: Some(ClassId::new(9)), x: 1.0, y: 2.5, player: PlayerId::new(5) };
    assert_eq!(decode_order(&Record::new(Kind::HackANewUnit, &mut hack), Kind::HackANewUnit), Some(command));
    assert_eq!(hack, original);
    let mut host = Script::default().on(Question::Sender, 0x70);
    run(&mut host, Kind::HackANewUnit, &mut hack, &[], sim_world);
    assert_eq!(host.reads, [Question::Sender]);
    assert_eq!(host.orders, [(0x70, None, command)]);
    assert_eq!(Record::new(Kind::HackANewUnit, &mut hack).i32(1), 77);
    assert_eq!(decode_order(&Record::new(Kind::Disband, &mut []), Kind::Disband), None);
}

/// The number comes from another machine.
#[test]
fn a_number_that_names_no_player_is_read_as_none() {
    let route = |number: i32| {
        let mut wall = record(Kind::BuildWall, &[(4, &number.to_le_bytes())]);
        let m = Record::new(Kind::BuildWall, &mut wall);
        decode_order(&m, Kind::BuildWall).unwrap().route(&m)
    };
    for number in [0u8, 1, 16] {
        assert_eq!(route(number.into()), OrderRoute::NamedGroup(PlayerId::new(number)));
    }
    for number in [-1, 17, 255, 256, i32::MAX, i32::MIN] {
        assert_eq!(route(number), OrderRoute::NamedGroup(None), "player {number}");
    }
}

#[test]
fn only_minus_one_names_no_unit() {
    let order = |number: i32| {
        let mut patrol = record(Kind::Patrol, &[(1, &number.to_le_bytes())]);
        decode_order(&Record::new(Kind::Patrol, &mut patrol), Kind::Patrol)
    };
    assert_eq!(order(-1), Some(Order::Patrol { target: None }));
    for number in [0, 0x0100_0002, -2, i32::MIN] {
        assert_eq!(order(number), Some(Order::Patrol { target: Some(SavedUnitId::new(number as u32)) }));
    }
}

#[test]
fn the_long_cast() {
    assert_eq!(i32(7.9), 7);
    assert_eq!(i32(-7.9), -7);
    assert_eq!(i32(f32::NAN), if cfg!(windows) { i32::MIN as i64 } else { i64::MIN });
    assert_eq!(i32(3e9), if cfg!(windows) { i32::MIN as i64 } else { 3_000_000_000 });
}

#[test]
fn the_load_percent_keeps_its_cap() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default();
    let mut r = record(Kind::LoadPercent, &[(1, &4i32.to_le_bytes()), (2, &250u32.to_le_bytes())]);
    run(&mut h, Kind::LoadPercent, &mut r, &[], sim_world);
    assert_eq!(Record::new(Kind::LoadPercent, &mut r).u32(2), 100);
    assert_eq!(h.world, [WorldCommand::LoadPercent { player: 4, percent: 100 }]);
}

#[test]
fn tribute_transfers_follow_the_ledger_order_and_chat_uses_the_display_order() {
    let sim_world = &mut crate::World::new();
    let (h, from) = market(300, 100);
    let to = h.simulation_owner().update(|world| {
        let mut p = Box::new(crate::world::Player::new());
        let handle = world.name_player(&mut p);
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), p);
        handle
    });
    let mut h = h
        .on(Question::Sender, from.raw_u64() as i64)
        .on(Question::ByIndex, to.raw_u64() as i64)
        .on(Question::Current, to.raw_u64() as i64);
    h.simulation_owner().update(|world| {
        world.player_by_handle_mut(from).unwrap().fields.tribute_held = [21, 35, 44, 52, 63];
    });
    let mut r = record(
        Kind::PayTribute,
        &[
            (1, &21u32.to_le_bytes()),
            (2, &52u32.to_le_bytes()),
            (3, &63u32.to_le_bytes()),
            (4, &44u32.to_le_bytes()),
            (5, &35u32.to_le_bytes()),
            (6, &[2]),
        ],
    );
    let AcceptedEdit::Player(PlayerEdit::Record(edit)) =
        execute(&mut h, Kind::PayTribute, 3, &mut r, &[], sim_world).unwrap()
    else {
        panic!("player edit")
    };
    let notice = h.simulation_owner().update(|world| edit.apply_in(world)).unwrap();
    assert!(!h.reads.contains(&Question::Current));
    assert!(h.world.is_empty());
    notice.deliver(&mut h, sim_world);
    let amounts = [0, 0, 21, 35, 44, 52, 63];
    h.simulation_owner().inspect(|world| {
        let sender = &world.player_by_handle(from).unwrap().saved;
        let receiver = &world.player_by_handle(to).unwrap().saved;
        assert_eq!((sender.resource_caps[2], sender.resource_caps[5]), (300, 100));
        assert_eq!(sender.tributes, [21, 35, 44, 52, 63, 0, 0, 0, 0, 0]);
        assert_eq!(receiver.tributes, [0, 0, 0, 0, 0, 21, 35, 44, 52, 63]);
        assert_eq!(&receiver.resource_caps[2..7], &[21, 35, 44, 52, 63]);
    });
    assert_eq!(h.decisions[0].0, DecisionKind::TributeOrder);
    assert_eq!(&h.decisions[0].1[7..], &[2, 5, 6, 4, 3]);
    assert_eq!(
        h.world,
        [WorldCommand::TributeText {
            from: Some(from),
            to_player: Some(to),
            viewer: 2,
            order: ResourceType::STOCKED.to_vec(),
            amounts
        }]
    );
}

fn market(food: i32, gold: i32) -> (Script, PlayerHandle) {
    let h = Script::default();
    let sender = h.simulation_owner().update(|world| {
        let mut data = ee_data::tables::SimulationData::default();
        let rate = ee_data::world_constants::EEWorldConstant::kWorldTradeRateFoodWood as usize;
        data.world_entries.resize(rate + 1, Default::default());
        data.world_entries[rate].float_value = 1.0;
        world.install_data(std::sync::Arc::new(data));
        let mut player = Box::new(crate::world::Player::new());
        player.rts.slot = 3;
        player.saved.resource_caps[2] = food;
        player.saved.resource_caps[5] = gold;
        let sender = world.name_player(&mut player);
        assert!(world.set_player(crate::ids::PlayerId::new(2).unwrap(), player).is_none());
        sender
    });
    (h, sender)
}

/// Speeds from 0.5 to 2.5.
fn speed_table() -> std::sync::Arc<ee_data::tables::SimulationData> {
    let mut data = ee_data::tables::SimulationData::default();
    let row = ee_data::world_constants::EEWorldConstant::kWorldGameSpeedRange as usize;
    data.world_entries.resize(row + 1, Default::default());
    (data.world_entries[row].float_value, data.world_entries[row].float_value2) = (0.5, 2.5);
    // The rules' last speed goes before the table's end.
    let rules = &mut data.rules.game_options.speeds;
    rules.truncate(1);
    rules[0].factor = ee_data::rules::RuleNumber::constant(4.0);
    assert_eq!(GameSpeed::range(&data), [0.5, 4.0]);
    data.rules.game_options.speeds.clear();
    data.into()
}

#[test]
fn the_game_keeps_its_speed_when_a_message_names_one_the_keys_do_not_offer() {
    // (the game's speed, the message's, the one that holds then)
    let (nan, inf) = (f32::NAN, f32::INFINITY);
    let far = [nan, inf, -inf, 0.0, -0.0, -1.0, 1e-30, 0.4, 2.6, 1e30].map(|v| (1.5, v, 1.5));
    // a scenario may have set a speed outside the range: a step back towards it is offered
    let near = [(1.5, 0.5, 0.5), (1.5, 2.5, 2.5), (4.0, 3.5, 3.5), (4.0, 4.5, 4.0), (0.25, 0.75, 0.75)];
    for (current, speed, kept) in far.into_iter().chain(near) {
        let mut game = crate::World::new();
        game.install_data(speed_table());
        game.rts_record.game_speed = current;
        game.set_physics_rate(20, current);
        let receiver = game.shared.clone();
        GameSpeed(speed).apply_live(&mut game, &receiver, 20);
        assert_eq!(game.rts_record.game_speed, kept, "{speed} at {current}");
        assert_eq!(game.saved_physics().ticks_per_game_second, 20.0 / kept, "{speed} at {current}");
        let mut replay = crate::World::new();
        replay.install_data(speed_table());
        replay.set_standalone_rate(20, current);
        GameSpeed(speed).apply_in(&mut replay, 20);
        assert_eq!(replay.standalone_speed(), Some(kept), "{speed} at {current}");
        assert_eq!(replay.saved_physics().tick_time_ms, game.saved_physics().tick_time_ms);
    }
}

#[test]
fn an_aircraft_is_not_sent_far_beside_the_map() {
    let sim_world = &mut crate::World::new();
    for (v, sent) in [(i32::MIN, 0), (-0x4001, 0), (0x4001, 0), (i32::MAX, 0), (-1, 1), (900, 1)] {
        for field in [1, 2] {
            let mut host = Script::default()
                .on(Question::FindUnit, 0x70)
                .on(Question::Unit(UnitField::Complex), 0x70)
                .on(Question::Unit(UnitField::Category), (EEUnitCategory::kUnitCategoryAirplane as u32).into());
            let mut r = record(Kind::ScrambleAircraft, &[(field, &v.to_le_bytes())]);
            run(&mut host, Kind::ScrambleAircraft, &mut r, &[], sim_world);
            assert_eq!(host.commands.len(), sent, "field {field}, tile {v}");
        }
    }
}

#[test]
fn an_order_far_beside_the_map_is_skipped() {
    let sim_world = &mut crate::World::new();
    let point = |x: f32, y: f32| [x.to_le_bytes(), y.to_le_bytes()].concat();
    let far = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e9, -1e30];
    let orders = |kind, fields: &[(u32, &[u8])], sim_world: &mut crate::World| {
        let mut host = Script::default().on(Question::Sender, 0x50).on(Question::ByIndex, 0x40);
        run(&mut host, kind, &mut record(kind, fields), &[], sim_world);
        host.orders.len()
    };
    for (v, sent) in far.map(|v| (v, 0)).into_iter().chain([(-3.5, 1), (900.0, 1)]) {
        for at in [point(v, 5.0), point(5.0, v)] {
            assert_eq!(orders(Kind::SetRallyGoal, &[(1, &at)], sim_world), sent, "rally point {v}");
            assert_eq!(orders(Kind::SetAirportCommand, &[(1, &at)], sim_world), sent, "airport {v}");
            assert_eq!(orders(Kind::BuildUnit, &[(1, &at)], sim_world), sent, "{v}");
            for wall in [[&at, &point(1.0, 1.0)], [&point(1.0, 1.0), &at]] {
                let fields: [(u32, &[u8]); 2] = [(1, wall[0]), (2, wall[1])];
                assert_eq!(orders(Kind::BuildWall, &fields, sim_world), sent, "wall {v}");
            }
        }
        for fields in [[v, 5.0], [5.0, v]].map(|at| at.map(f32::to_le_bytes)) {
            assert_eq!(orders(Kind::AttackGround, &[(1, &fields[0]), (2, &fields[1])], sim_world), sent, "{v}");
            assert_eq!(orders(Kind::PathTo, &[(2, &fields[0]), (3, &fields[1])], sim_world), sent, "path {v}");
        }
    }
    for (facing, sent) in far.map(|v| (v, 0)).into_iter().chain([(-3.2, 1), (6.3, 1)]) {
        assert_eq!(orders(Kind::PathTo, &[(1, &facing.to_le_bytes())], sim_world), sent, "facing {facing}");
    }
    for (v, sent) in
        [(i32::MIN, 0), (i32::MAX, 0), (-1, 1), (900, 1), (-0x4000, 1), (0x4000, 1), (-0x4001, 0), (0x4001, 0)]
    {
        for (kind, field) in
            [(Kind::UnloadTransport, 2), (Kind::UnloadTransport, 3), (Kind::CastCalamity, 3), (Kind::CastCalamity, 4)]
        {
            assert_eq!(orders(kind, &[(field, &v.to_le_bytes())], sim_world), sent, "message {kind:?}, tile {v}");
        }
    }
}

#[test]
fn the_market_trades_only_the_store_s_resources() {
    let sim_world = &mut crate::World::new();
    let (mut h, sender) = market(250, 400);
    let store = |h: &Script| {
        h.simulation_owner().inspect(|world| {
            let s = &world.player_by_handle(sender).unwrap().saved;
            (s.resource_caps, s.resource_trade)
        })
    };
    let before = store(&h);
    for resource in [i32::MIN, -1, 0, 1, 7, i32::MAX] {
        for sell in [0, 1] {
            let mut r = record(Kind::ExchangeResources, &[(1, &[sell]), (2, &resource.to_le_bytes()), (3, &[1])]);
            run(&mut h, Kind::ExchangeResources, &mut r, &[], sim_world);
            assert_eq!(store(&h), before, "resource {resource}, sell {sell}");
        }
    }
}

#[test]
fn five_sales_reprice_each_lot_and_capture_empty_attempts() {
    let sim_world = &mut crate::World::new();
    let (mut h, sender) = market(250, 0);
    let recording = h.simulation_owner().inspect(|world| world.shared.recording.clone());
    let mut r = record(Kind::ExchangeResources, &[(1, &[1]), (2, &2i32.to_le_bytes()), (3, &[1])]);
    let bytes = crate::app::capture::tests::recorded_on("market", recording, |_| {
        run(&mut h, Kind::ExchangeResources, &mut r, &[], sim_world)
    });
    let expected = [
        [1, 99, 250, 1, 100, 99],
        [1, 98, 150, 1, 100, 98],
        [1, 98, 50, 1, 50, 49],
        [1, 97, 0, 0, 0, 0],
        [1, 97, 0, 0, 0, 0],
    ]
    .into_iter()
    .flat_map(|row| {
        let payload = crate::netmsg::decisions::payload(DecisionKind::ExchangeStep, &row);
        crate::app::capture::record_bytes(u32::from_le_bytes(*b"NMDC"), &payload)
    })
    .collect::<Vec<_>>();
    assert_eq!(bytes, expected);
    h.simulation_owner().inspect(|world| {
        let s = &world.player_by_handle(sender).unwrap().saved;
        assert_eq!((s.resource_caps[2], s.resource_caps[5], s.resource_trade[0]), (0, 246, -250));
    });
}

/// Player 2 sends as slot 3.
#[test]
fn a_player_changes_only_the_own_store() {
    let mut world = crate::World::new();
    for (index, slot) in [(1, 0xfe), (2, 3)] {
        let mut player = Box::new(crate::world::Player::new());
        player.rts.slot = slot;
        player.saved.resource_caps[2] = 300;
        assert!(world.set_player(crate::ids::PlayerId::new(index).unwrap(), player).is_none());
    }
    let stores = |world: &crate::World| {
        [1, 2].map(|i| world.player(crate::ids::PlayerId::new(i).unwrap()).unwrap().saved.resource_caps[2])
    };
    let orders = [
        (1i32, 1, [300, 300]),
        (1, 0, [300, 300]),
        (2, 0, [300, 100]),
        (2, 1, [300, 300]),
        // nothing is held any more
        (2, 1, [300, 300]),
    ];
    for (index, add, left) in orders {
        let fields: [(u32, &[u8]); 4] =
            [(1, &200u32.to_le_bytes()), (2, &index.to_le_bytes()), (3, &2i32.to_le_bytes()), (4, &[add])];
        let mut r = record(Kind::AddRemoveResources, &fields);
        AcceptedCommand::decode(3, Kind::AddRemoveResources, &mut r).unwrap().apply_in(&mut world);
        assert_eq!(stores(&world), left, "player {index}, add {add}");
    }
    for resource in [i32::MIN, -1, 0, 1, 7, i32::MAX] {
        for add in [0, 1] {
            let fields: [(u32, &[u8]); 4] =
                [(1, &1u32.to_le_bytes()), (2, &2i32.to_le_bytes()), (3, &resource.to_le_bytes()), (4, &[add])];
            let mut r = record(Kind::AddRemoveResources, &fields);
            AcceptedCommand::decode(3, Kind::AddRemoveResources, &mut r).unwrap().apply_in(&mut world);
            assert_eq!(stores(&world), [300, 300], "resource {resource}, add {add}");
        }
    }
}

/// A form with a fee of 0.4: 100 food (140 with the fee) taken for a tribute, one of 60 paid, the rest given back.
#[test]
fn a_tribute_pays_and_gives_back_only_what_its_form_holds() {
    let mut world = crate::World::new();
    let [from, to] = [(1, 3), (2, 4)].map(|(index, slot)| {
        let mut player = Box::new(crate::world::Player::new());
        player.rts.slot = slot;
        player.fields.tribute_fee = 0.4;
        player.saved.resource_caps[2] = 300;
        let handle = world.name_player(&mut player);
        assert!(world.set_player(crate::ids::PlayerId::new(index).unwrap(), player).is_none());
        handle
    });
    let food = |world: &crate::World| [from, to].map(|p| world.player_by_handle(p).unwrap().saved.resource_caps[2]);
    fn stock(world: &mut crate::World, resource: ResourceType, amount: u32, add: u8) {
        let fields: [(u32, &[u8]); 4] =
            [(1, &amount.to_le_bytes()), (2, &1i32.to_le_bytes()), (3, &resource.raw().to_le_bytes()), (4, &[add])];
        let mut r = record(Kind::AddRemoveResources, &fields);
        AcceptedCommand::decode(3, Kind::AddRemoveResources, &mut r).unwrap().apply_in(world);
    }
    let pay = |world: &mut crate::World, amount: u32| {
        let amounts = [0, 0, amount, 0, 0, 0, 0];
        let order = PlayerOrder::Tribute { from: Some(from), to: Some(to), amounts, order: vec![ResourceType::FOOD] };
        let mut r = record(Kind::PayTribute, &[]);
        order.apply_in(world, &Record::new(Kind::PayTribute, &mut r)).is_some()
    };
    // nothing is held yet: neither paid nor given back; more than there is: not taken
    assert!(!pay(&mut world, 100));
    stock(&mut world, ResourceType::FOOD, 100, 1);
    stock(&mut world, ResourceType::FOOD, 301, 0);
    stock(&mut world, ResourceType::FOOD, 301, 1);
    assert_eq!(food(&world), [300, 300]);
    stock(&mut world, ResourceType::FOOD, 140, 0);
    assert!(pay(&mut world, 60));
    assert_eq!(food(&world), [160, 360]);
    stock(&mut world, ResourceType::FOOD, 140, 1);
    assert_eq!(food(&world), [216, 360]);
    assert!(!pay(&mut world, 1));
    // Overdraw: at most 36 food plus the truncated 14 fee fit in 50.
    stock(&mut world, ResourceType::FOOD, 50, 0);
    assert!(pay(&mut world, u32::MAX));
    assert_eq!(food(&world), [166, 396]);
    assert!(!pay(&mut world, 1));
    stock(&mut world, ResourceType::FOOD, 138, 0);
    assert!(pay(&mut world, 100));
    assert_eq!(food(&world), [28, 495]);
    stock(&mut world, ResourceType::FOOD, 138, 1);
    assert_eq!(food(&world), [28, 495]);
    // A capped click and a final additional unit have already paid both
    // truncated fees. Charging the total fee again would lose one unit.
    stock(&mut world, ResourceType::FOOD, 27, 0);
    assert!(pay(&mut world, 20));
    assert_eq!(food(&world), [1, 515]);
    assert!(!pay(&mut world, 1));
}

#[test]
fn the_whole_map_is_shown_only_with_cheats() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
    let mut world = crate::World::new();
    let mut header = FakeWorld::default();
    let mut player = Box::new(Player::new());
    (player.rts.player_id, player.rts.slot, player.rts.sees_all) = (PlayerId::new(1).unwrap(), 3, false);
    header.rts.players[1] = Some(world.name_player(&mut player));
    let player = world.register_unplaced_player(player);
    header.rts.num_players = 2;
    for (cheats, sees_all) in [(false, false), (true, true)] {
        header.fields.cheats_enabled = cheats;
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let mut r = record(Kind::MakeWorldVisible, &[]);
        AcceptedCommand::decode(3, Kind::MakeWorldVisible, &mut r).unwrap().apply_in(&mut world);
        assert_eq!(world.player_by_handle(player).unwrap().rts.sees_all, sees_all);
    }
}

#[test]
fn single_purchase_buys_one_lot_and_tallies_food() {
    let sim_world = &mut crate::World::new();
    let (mut h, sender) = market(0, 250);
    let mut r = record(Kind::ExchangeResources, &[(2, &2i32.to_le_bytes())]);
    run(&mut h, Kind::ExchangeResources, &mut r, &[], sim_world);
    h.simulation_owner().inspect(|world| {
        let s = &world.player_by_handle(sender).unwrap().saved;
        assert_eq!((s.resource_caps[2], s.resource_caps[5], s.resource_trade[0]), (100, 149, 100));
    });
}

#[test]
fn a_take_is_tested_and_recorded() {
    let sim_world = &mut crate::World::new();
    let (mut h, player) = market(300, 0);
    let recording = h.simulation_owner().inspect(|world| world.shared.recording.clone());
    let mut r = record(
        Kind::AddRemoveResources,
        &[(1, &200u32.to_le_bytes()), (2, &2i32.to_le_bytes()), (3, &2i32.to_le_bytes())],
    );
    let bytes = crate::app::capture::tests::recorded_on("stock", recording, |_| {
        run(&mut h, Kind::AddRemoveResources, &mut r, &[], sim_world);
        run(&mut h, Kind::AddRemoveResources, &mut r, &[], sim_world);
    });
    let expected = [[0, 200, 300, 2], [0, 200, 100, 0]]
        .into_iter()
        .flat_map(|row| {
            let payload = crate::netmsg::decisions::payload(DecisionKind::AddRemove, &row);
            crate::app::capture::record_bytes(u32::from_le_bytes(*b"NMDC"), &payload)
        })
        .collect::<Vec<_>>();
    assert_eq!(bytes, expected);
    h.simulation_owner().inspect(|world| {
        assert_eq!(world.player_by_handle(player).unwrap().saved.resource_caps[2], 100);
    });
}

fn selected_pair() -> Script {
    Script::default()
        .on(Question::Sender, 0x50)
        .on(Question::Group, SELECTED)
        .on(Question::Count, 2)
        .on(Question::At(0), 0x11)
        .on(Question::At(1), 0x22)
        .on(Question::Unit(UnitField::HitPoints), 1)
}

#[test]
fn cheat_frame_decodes_without_invoking_a_player_callback() {
    let sim_world = &mut crate::World::new();
    let mut host = Script::default();
    let kind = Kind::CheatCode;
    let mut bytes = record(kind, &[(1, &12i32.to_le_bytes()), (2, &4i32.to_le_bytes())]);
    let Some(AcceptedEdit::Cheat(command)) = execute(&mut host, kind, 7, &mut bytes, &[], sim_world) else {
        panic!("expected cheat code")
    };
    assert_eq!((command.slot, command.code, command.parameter), (7, 12, 4));
    assert!(host.player_commands.is_empty());
}

#[test]
fn increment_epic_researches_the_senders_next_epoch_and_stops_at_the_end() {
    let sim_world = &mut crate::World::new();
    let mut host = Script::default();
    let mut record = record(Kind::IncrementEpic, &[]);
    let Some(AcceptedEdit::Player(PlayerEdit::Epoch(order))) =
        execute(&mut host, Kind::IncrementEpic, 7, &mut record, &[], sim_world)
    else {
        panic!("expected increment epic")
    };
    let owner = host.simulation_owner();
    let (tree, next) = owner.update(|world| {
        let store = world.tech_mut();
        let tree = store.new_tree();
        for index in 0..3 {
            let node = store.prepare_epoch(tree, index);
            store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(index as i32);
        }
        store.finish_database(tree, 3);
        let fields = store.tree_fields_mut(tree);
        fields.current_epoch = 0;
        fields.end_epoch = 1;
        let next = fields.epochs()[1];
        let mut player = Box::new(crate::world::Player::new());
        player.rts.slot = 7;
        player.objects.technologies = Some(tree);
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        (tree, next)
    });
    let advance = |order: AcceptedEpoch| {
        if let Some(epoch) = owner.inspect(|world| order.prepare(world)) {
            owner.update(|sim_world| epoch.finish(owner, sim_world));
        }
    };
    advance(AcceptedEpoch { slot: 6 });
    assert_eq!(owner.inspect(|world| world.tech().tree_fields(tree).current_epoch), 0);
    advance(order);
    assert!(owner.inspect(|world| world.tech().fields(next).is_researched));
    advance(AcceptedEpoch { slot: 7 });
    assert_eq!(owner.inspect(|world| world.tech().tree_fields(tree).current_epoch), 1);
}

#[test]
fn kill_first_does_not_search_past_a_protected_unit() {
    let sim_world = &mut crate::World::new();
    let mut h = selected_pair();
    h.deletable.push(UnitHandle::fixture(0x22));
    run(&mut h, Kind::KillUnit, &mut record(Kind::KillUnit, &[(1, &[0])]), &[], sim_world);
    assert!(h.killed.is_empty());
    assert_eq!(h.inspections, 1);
    run(&mut h, Kind::KillUnit, &mut record(Kind::KillUnit, &[(1, &[1])]), &[], sim_world);
    assert_eq!(h.killed, [Some(UnitHandle::fixture(0x22))]);
    assert!(h.refunds.is_empty());
}

#[test]
fn refund_is_quoted_after_permission_and_paid_before_the_kill() {
    let sim_world = &mut crate::World::new();
    let mut h = selected_pair().on(Question::Unit(UnitField::Complex), 0x11).on(Question::Unit(UnitField::PaidFor), 1);
    h.quote = Some(DeleteRefund {
        player: PlayerHandle::fixture(0x55),
        node: crate::ids::TechNodeId::from_raw(1 << 32).unwrap(),
        factor: 0.5,
    });
    let expected = h.quote.unwrap();
    let mut kill = record(Kind::KillUnit, &[(1, &[0])]);
    run(&mut h, Kind::KillUnit, &mut kill, &[], sim_world);
    assert!(h.quote.is_some());
    h.deletable.push(UnitHandle::fixture(0x11));
    run(&mut h, Kind::KillUnit, &mut kill, &[], sim_world);
    assert_eq!(h.refunds, [(expected, 0)]);
    assert_eq!(h.killed, [Some(UnitHandle::fixture(0x11))]);
    assert_eq!(h.inspections, 2);
}

#[test]
fn improvement_resolves_the_published_bucket_but_charges_the_current_unit_owner() {
    let sim_world = &mut crate::World::new();
    use crate::world::{Player, Unit, WorldView};
    let mut world = crate::World::new();
    let id = 0x0100_0007u32;
    let slot = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(slot, Box::new(Player::new()));
    let buyer = world.player_key(slot);
    let class_id = crate::ids::ClassId::new(3);
    let mut class = crate::world::unit_class::UnitClass::new();
    class.fields.unit_type = ClassId::new(55);
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.unit_id = id;
    unit.rts.player = Some(slot);
    unit.unit.hit_points = 1;
    unit.unit.unit_class = Some(class_id);
    let (key, handle) = world.units_mut().insert(unit, false);
    let mut staged = Box::new(Player::new());
    staged.buckets[7].first = Some(handle);
    staged.buckets[7].count = 1;
    let source = world.register_unplaced_player(staged);
    let mut header = crate::world::view_tests::FakeWorld::default();
    header.rts.num_players = 3;
    header.rts.players[1] = Some(source);
    header.rts.players[2] = buyer;
    header.fields.current_player = 2;
    crate::world::game_hooks::GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let mut bytes = record(Kind::ImproveUnit, &[(1, &id.to_le_bytes()), (2, &4i32.to_le_bytes())]);
    let mut h = Script::default();
    let Some(AcceptedEdit::Player(PlayerEdit::Improve(input))) =
        execute(&mut h, Kind::ImproveUnit, 7, &mut bytes, &[], sim_world)
    else {
        panic!("expected an accepted improvement");
    };
    assert_eq!(h.inspections, 0);
    assert_eq!(
        input.resolve(&world),
        Some(Improvement {
            buyer,
            ty: crate::ids::ClassId::new(55),
            kind: Some(crate::game_ids::EEImprovementKind::kImprovementLaserArmor),
            local: true
        })
    );
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
    assert_eq!(input.resolve(&world), None);
}

#[test]
fn deletion_resumes_at_the_next_live_slot_but_keeps_the_initial_count() {
    let sim_world = &mut crate::World::new();
    let mut h = selected_pair();
    h.deletable.extend([0x11, 0x22, 0x33, 0x44].map(UnitHandle::fixture));
    h.after_kill.extend([(Question::Count, 3), (Question::At(1), 0x33), (Question::At(2), 0x44)]);
    run(&mut h, Kind::KillUnit, &mut record(Kind::KillUnit, &[(1, &[1])]), &[], sim_world);
    assert_eq!(h.killed, [0x11, 0x33].map(UnitHandle::from_u64));
    assert_eq!(h.inspections, 2);
}

#[test]
fn selection_keeps_its_length_but_resolves_the_next_member_after_a_kill() {
    let mut h = selected_pair();
    h.deletable.extend([0x11, 0x33].map(UnitHandle::fixture));
    let mut bytes = record(Kind::KillUnit, &[(1, &[1])]);
    let record = Record::new(Kind::KillUnit, &mut bytes);
    let (mut orders, first) = SelectedOrders::start(
        &mut h,
        SelectedInput::decode(&record).unwrap(),
        (Some(PlayerHandle::fixture(0x50)), selected()),
        PlacementMap::Published,
    )
    .unwrap();
    assert!(matches!(first, Some(SelectedAction::Delete(unit, None)) if unit.raw() == 0x11));
    h.answers.extend([(Question::Count, 3), (Question::At(1), 0x33), (Question::At(2), 0x44)]);
    assert!(matches!(orders.next(&mut h), Some(SelectedAction::Delete(unit, None)) if unit.raw() == 0x33));
    assert!(!orders.pending());
    assert!(orders.next(&mut h).is_none());
}

#[test]
fn standalone_civilization_expiry_skips_gaia_and_the_local_seat() {
    let mut world = crate::World::new();
    let seats = [0, 1, 2].map(|slot| {
        let id = crate::ids::PlayerId::new(slot).unwrap();
        world.set_player(id, Box::default());
        world.player_key(id)
    });
    lock_other_civilizations(&mut world, seats[1]);
    assert_eq!(seats.map(|p| world.player_by_handle(p).unwrap().saved.civilization_locked), [false, false, true]);
}

#[test]
fn civilization_expiry_observes_admission_and_the_post_notice_roster() {
    let sim_world = &mut crate::World::new();
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
    let kind = Kind::CivTimerExpired;
    for excluded in [PlayerField::CivChosen, PlayerField::Observer] {
        let mut h = Script::default().on(Question::Player(excluded), 1);
        let mut r = record(kind, &[(1, &[0])]);
        assert!(execute(&mut h, kind, 0, &mut r, &[], sim_world).is_none());
        assert!(h.world.is_empty() && h.sounds.is_empty());
    }
    let mut h = Script::default();
    let mut warning = record(kind, &[(1, &[1])]);
    assert!(execute(&mut h, kind, 0, &mut warning, &[], sim_world).is_none());
    assert_eq!(h.sounds, [MessageSound::ClockTick]);
    assert!(h.world.is_empty());
    let mut world = crate::World::new();
    let mut header = FakeWorld::default();
    let players = [0, 1, 2, 3].map(|slot| {
        let mut p = Box::new(Player::new());
        p.rts.player_id = crate::ids::PlayerId::from_index(slot as usize).unwrap();
        header.rts.players[slot as usize] = Some(world.name_player(&mut p));
        world.register_unplaced_player(p)
    });
    h.answers.push((Question::Current, players[1].raw_u64() as i64));
    let mut r = record(kind, &[(1, &[0])]);
    let Some(AcceptedEdit::Player(PlayerEdit::Record(edit))) = execute(&mut h, kind, 0, &mut r, &[], sim_world) else {
        panic!("expected civilization expiry");
    };
    assert_eq!(h.world, [WorldCommand::TimerExpired]);
    header.rts.num_players = 3;
    header.fields.current_player = 2;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert!(edit.apply_in(&mut world).is_none());
    assert_eq!(
        players.map(|p| world.player_by_handle(p).unwrap().saved.civilization_locked),
        [false, true, false, false]
    );
}

#[test]
fn queued_player_changes_resolve_the_slot_at_execution_and_ignore_missing_seats() {
    let mut world = crate::World::new();
    let [a, b] = [1, 2].map(|index| {
        let id = crate::ids::PlayerId::new(index).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.slot = index;
        player.rts.sees_all = false;
        world.set_player(id, player);
        id
    });
    let decode = |slot, kind| AcceptedCommand::decode(slot, kind, &mut record(kind, &[])).unwrap();
    let shift = decode(1, Kind::EnterShiftMode);
    let visibility = decode(1, Kind::MakeWorldVisible);
    let report = AcceptedCommand::decode(
        1,
        Kind::ReportStatistics,
        &mut record(Kind::ReportStatistics, &[(1, &9i32.to_le_bytes()), (2, &8i32.to_le_bytes())]),
    )
    .unwrap();
    world.player_mut(a).unwrap().rts.slot = 5;
    world.player_mut(b).unwrap().rts.slot = 1;
    shift.apply_in(&mut world);
    visibility.apply_in(&mut world);
    report.apply_in(&mut world);
    decode(2, Kind::ExitShiftMode).apply_in(&mut world);
    let first = world.player(a).unwrap();
    assert!(!first.fields.shift_mode && !first.rts.sees_all);
    let moved = world.player(b).unwrap();
    assert!(moved.fields.shift_mode && moved.rts.sees_all);
    assert_eq!((moved.stats_store.last(Statistic::HotKeys), moved.stats_store.last(Statistic::MouseClicks)), (9, 8));
    decode(1, Kind::ExitShiftMode).apply_in(&mut world);
    assert!(!world.player(b).unwrap().fields.shift_mode);
}

#[test]
fn player_edits_commit_before_feedback_and_jit_visits_units_first() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default();
    let sender = h.simulation_owner().update(|world| {
        let id = crate::ids::PlayerId::new(1).unwrap();
        let mut player = Box::new(crate::world::Player::new());
        player.rts.slot = 3;
        player.fields.jit_manufacturing = false;
        player.rts.sees_all = false;
        player.saved.send_chat_message[2] = false;
        assert!(world.set_player(id, player).is_none());
        world.player_key(id).unwrap()
    });
    h = h
        .on(Question::Sender, sender.raw_u64() as i64)
        .on(Question::Group, SELECTED)
        .on(Question::Count, 1)
        .on(Question::At(0), 12)
        .on(Question::Unit(UnitField::Complex), 13)
        .on(Question::Unit(UnitField::HitPoints), 20);
    for kind in [Kind::EnterShiftMode, Kind::MakeWorldVisible] {
        run(&mut h, kind, &mut record(kind, &[]), &[], sim_world);
    }
    let mut jit = record(Kind::JitManufacturing, &[]);
    assert!(!h.simulation_owner().inspect(|world| world.player_by_handle(sender).unwrap().fields.jit_manufacturing));
    run(&mut h, Kind::JitManufacturing, &mut jit, &[], sim_world);
    assert_eq!(h.commands, [(Some(UnitHandle::fixture(13)), UnitCommand::Jit)]);
    h.simulation_owner().inspect(|world| {
        let player = world.player_by_handle(sender).unwrap();
        assert!(player.fields.shift_mode && player.rts.sees_all && player.fields.jit_manufacturing);
    });
    let kind = Kind::ExitShiftMode;
    run(&mut h, kind, &mut record(kind, &[]), &[], sim_world);
    let kind = Kind::SelectCustomPlayerForChat;
    run(&mut h, kind, &mut record(kind, &[(1, &2_i32.to_le_bytes()), (2, &[1])]), &[], sim_world);
    // (a number that names no player)
    for player in [-1, 17, i32::MAX] {
        run(&mut h, kind, &mut record(kind, &[(1, &player.to_le_bytes()), (2, &[1])]), &[], sim_world);
    }
    let kind = Kind::SelectPlayerChatType;
    run(&mut h, kind, &mut record(kind, &[(1, &4_i32.to_le_bytes())]), &[], sim_world);
    let kind = Kind::ReportStatistics;
    run(&mut h, kind, &mut record(kind, &[(1, &5_i32.to_le_bytes()), (2, &6_i32.to_le_bytes())]), &[], sim_world);
    h.simulation_owner().inspect(|world| {
        let player = world.player_by_handle(sender).unwrap();
        assert!(!player.fields.shift_mode);
        assert_eq!(player.saved.chat_type, 4);
        assert!(player.saved.send_chat_message[2]);
        assert_eq!(
            (player.stats_store.last(Statistic::HotKeys), player.stats_store.last(Statistic::MouseClicks)),
            (5, 6)
        );
    });
    assert_eq!(
        h.player_commands,
        [
            (sender.raw_u64(), PlayerCommand::ShowShiftMode { enabled: true }),
            (sender.raw_u64(), PlayerCommand::RedrawMinimap),
            (sender.raw_u64(), PlayerCommand::UpdateJit),
            (sender.raw_u64(), PlayerCommand::ShowShiftMode { enabled: false }),
        ]
    );
}

fn install_selection(world: &mut crate::World, group: Option<GroupId>) {
    let mut player = Box::new(crate::world::Player::new());
    player.rts.slot = 3;
    player.objects.active_group = group;
    assert!(world.set_player(crate::ids::PlayerId::new(1).unwrap(), player).is_none());
}

#[test]
fn accepted_gate_resolves_the_slot_and_selection_when_applied() {
    let mut bytes = record(Kind::LockUnlock, &[(1, &[1])]);
    let command = AcceptedCommand::decode(3, Kind::LockUnlock, &mut bytes).unwrap();
    bytes.fill(0);
    assert!(AcceptedCommand::decode(3, Kind::PayTribute, &mut bytes).is_none());
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let group = world.groups_mut().alloc(crate::world::Group { units: vec![unit], ..Default::default() });
    install_selection(&mut world, Some(group));
    command.apply_in(&mut world);
    assert!(world.units().get(id).unwrap().complex.is_locked);
    AcceptedCommand::decode(3, Kind::LockUnlock, &mut bytes).unwrap().apply_in(&mut world);
    assert!(!world.units().get(id).unwrap().complex.is_locked);
}

#[test]
fn rally_timers_only_extend_occupied_airport_queues_and_keep_the_first_start() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default();
    let (airport, empty) = h.simulation_owner().update(|world| {
        let id = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.unit_type = known::unit::B_AIRPORT;
        world.unit_classes_mut().insert(id, class);
        let mut airport = Box::new(crate::world::Unit::new(true));
        airport.unit.unit_class = Some(id);
        world.units_mut().name(&mut airport);
        crate::units::goals::grow_unit_goal_queues(&mut airport, 2);
        let mut empty = Box::new(crate::world::Unit::new(true));
        empty.unit.unit_class = Some(id);
        world.units_mut().name(&mut empty);
        crate::units::goals::grow_unit_goal_queues(&mut empty, 2);
        airport.owned_goal_queue_mut(1).unwrap().goals.push(Some(crate::ids::GoalId::fixture(11)));
        let (a, first) = world.units_mut().insert(airport, false);
        let (b, second) = world.units_mut().insert(empty, false);
        let (_, third) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let group = world
            .groups_mut()
            .alloc(crate::world::Group { units: [first, second, third].to_vec(), ..Default::default() });
        install_selection(world, Some(group));
        (a, b)
    });
    let kind = Kind::IncrementRallyTimer;
    for now in [17, 27] {
        h.simulation_owner().update(|world| {
            let mut saved = world.physics_snapshot(None);
            saved.game_time = now;
            world.install_legacy_physics(saved);
            world.publish_clock();
        });
        // (the airports have two queues)
        for queue in [1, 2, u8::MAX] {
            run(&mut h, kind, &mut record(kind, &[(1, &[queue])]), &[], sim_world);
        }
    }
    assert!(h.commands.is_empty());
    h.simulation_owner().inspect(|world| {
        let timer = |id, index| world.units().get(id).unwrap().owned_goal_queue(index).unwrap().timer;
        assert_eq!(timer(airport, 1), crate::units::goals::GoalTimer { start: 17, time: 120_000, started: true });
        assert!(!timer(airport, 0).started);
        assert!(!timer(empty, 1).started);
    });
}

#[test]
fn network_orders_lock_the_group_but_change_only_permitted_behaviors() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default();
    let (a, b) = h.simulation_owner().update(|world| {
        let mut data = ee_data::tables::SimulationData::default();
        data.behaviors.resize(4, None);
        data.behaviors[3] = Some((0x1000, Default::default()));
        world.install_data(data.into());
        let class_id = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.can_change_behavior = true;
        world.unit_classes_mut().insert(class_id, class);
        let mut first = Box::new(crate::world::Unit::new(true));
        first.unit.unit_class = Some(class_id);
        let (a, first) = world.units_mut().insert(first, false);
        let (b, second) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let group =
            world.groups_mut().alloc(crate::world::Group { units: [first, second].to_vec(), ..Default::default() });
        install_selection(world, Some(group));
        (a, b)
    });
    run(&mut h, Kind::LockUnlock, &mut record(Kind::LockUnlock, &[(1, &[1])]), &[], sim_world);
    let mut stance = record(Kind::SetUnitBehavior, &[(1, &3i32.to_le_bytes())]);
    run(&mut h, Kind::SetUnitBehavior, &mut stance, &[], sim_world);
    assert!(h.commands.is_empty());
    h.simulation_owner().inspect(|world| {
        let first = &world.units().get(a).unwrap().complex;
        let second = &world.units().get(b).unwrap().complex;
        assert!(first.is_locked && second.is_locked);
        assert_eq!(first.behavior, Some(crate::ids::BehaviorId::new(3)));
        assert!(second.behavior.is_none());
    });
}

#[test]
fn pack_uses_the_senders_player_id_and_unpack_checks_room() {
    let sim_world = &mut crate::World::new();
    let mut h = selected_pair()
        .on(Question::Count, 1)
        .on(Question::Player(PlayerField::Id), 7)
        .on(Question::Unit(UnitField::PackedClass), 0x33);
    run(&mut h, Kind::PackUnpack, &mut record(Kind::PackUnpack, &[(1, &[1])]), &[], sim_world);
    let mut h = h.on(Question::Unit(UnitField::IsPacked), 1);
    let mut unpack = record(Kind::PackUnpack, &[(1, &[0])]);
    run(&mut h, Kind::PackUnpack, &mut unpack, &[], sim_world);
    assert_eq!(
        h.commands,
        [(
            Some(UnitHandle::fixture(0x11)),
            UnitCommand::Pack {
                class: Some(UnitClassHandle::fixture(0x33)),
                player_id: RecordedPlayer::from(PlayerId::new(7).unwrap())
            }
        )]
    );
    let mut h = h.on(Question::CanPlace, 1);
    run(&mut h, Kind::PackUnpack, &mut unpack, &[], sim_world);
    assert_eq!(
        h.commands[1],
        (
            Some(UnitHandle::fixture(0x11)),
            UnitCommand::Unpack {
                class: Some(UnitClassHandle::fixture(0x33)),
                player_id: RecordedPlayer::from(PlayerId::new(7).unwrap()),
                owner: Some(PlayerHandle::fixture(0x50))
            }
        )
    );
}

#[test]
fn accepted_stance_owns_the_wire_fields_until_the_slot_is_resolved() {
    let sim_world = &mut crate::World::new();
    let kind = Kind::SetDiplomaticStance;
    let mut r = record(kind, &[(1, &2i32.to_le_bytes()), (2, &(-1i32).to_le_bytes())]);
    let mut h = Script::default();
    let Some(AcceptedEdit::Player(PlayerEdit::Stance(input))) = execute(&mut h, kind, 7, &mut r, &[], sim_world) else {
        panic!("missing accepted stance")
    };
    let mut wire = [0; crate::netmsg::records::EE_NETMSG_RECORD_BYTES];
    let mut fields = Record::new(kind, &mut wire);
    fields.set_i32(1, 2);
    fields.set_i32(2, -1);
    assert_eq!(input, AcceptedStance::decode(7, &mut wire));
    assert!(h.reads.is_empty() && h.commands.is_empty() && h.world.is_empty());
}

#[test]
fn accepted_replant_preserves_the_wire_id_without_dispatching_a_proposal() {
    let sim_world = &mut crate::World::new();
    for target in [0x8000_0001u32, u32::MAX] {
        let kind = Kind::ReplantFarms;
        let mut r = record(kind, &[(1, &target.to_le_bytes())]);
        let mut h = Script::default();
        let Some(AcceptedEdit::Replant(input)) = execute(&mut h, kind, 7, &mut r, &[], sim_world) else {
            panic!("missing accepted replant")
        };
        assert_eq!(input, AcceptedReplant::new(7, target));
        assert!(h.reads.is_empty() && h.commands.is_empty() && h.world.is_empty());
    }
}

#[test]
fn research_changes_notify_once_per_member_including_the_last() {
    let sim_world = &mut crate::World::new();
    let mut h = selected_pair().on(Question::FindUnit, 0x11).on(Question::Unit(UnitField::Complex), 0x33);
    let mut r = record(Kind::RemoveTechnology, &[(1, &7i32.to_le_bytes()), (3, &[1])]);
    run(&mut h, Kind::RemoveTechnology, &mut r, &[], sim_world);
    assert_eq!(h.commands, [(Some(UnitHandle::fixture(0x33)), UnitCommand::JitToggle); 2]);
    assert_eq!(h.player_commands, [(0x50, PlayerCommand::UpdateJit); 2]);
}

#[test]
fn removing_five_technologies_takes_precedence_over_jit() {
    let sim_world = &mut crate::World::new();
    let mut h = selected_pair()
        .on(Question::FindUnit, 0x11)
        .on(Question::Count, 1)
        .on(Question::Unit(UnitField::Complex), 0x22);
    let mut r =
        record(Kind::RemoveTechnology, &[(1, &7i32.to_le_bytes()), (2, &42i32.to_le_bytes()), (3, &[1]), (4, &[1])]);
    run(&mut h, Kind::RemoveTechnology, &mut r, &[], sim_world);
    assert_eq!(
        h.commands,
        [(Some(UnitHandle::fixture(0x22)), UnitCommand::RemoveResearch { technology: TechnologyId::new(42) }); 5]
    );
}

#[test]
fn sphere_edit_uses_the_first_member_of_the_borrowed_group() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default().on(Question::Network(NetworkField::CollisionSphereMode), 9);
    let id = crate::ids::ClassId::new(1);
    let group = h.simulation_owner().update(|world| {
        let mut class = crate::world::UnitClass::new();
        class.fields.inner_collision_sphere = 1.0;
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.unit_class = Some(id);
        let (_, handle) = world.units_mut().insert(unit, false);
        world.groups_mut().alloc(crate::world::Group { units: vec![handle], ..Default::default() })
    });
    h.answers.push((Question::Group, group.to_raw() as i64));
    let kind = Kind::ChangeSelectedUnitCollisionSphere;
    run(&mut h, kind, &mut record(kind, &[(1, &[1])]), &[], sim_world);
    assert_eq!(h.inspections, 0);
    assert_eq!(h.simulation_owner().inspect(|world| world.class(id).unwrap().fields.inner_collision_sphere), 1.05);
}

#[test]
fn a_disband_refunds_the_living_scaled_by_health() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default()
        .on(Question::Sender, 0x50)
        .on(Question::Current, 0x50)
        .on(Question::Group, SELECTED)
        .on(Question::Count, 1)
        .on(Question::At(0), 0x80)
        .on(Question::Unit(UnitField::HitPoints), 50)
        .on(Question::Unit(UnitField::MaxHitPoints), 100)
        .on(Question::Unit(UnitField::CanDisband), 1);
    let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
    run(&mut h, Kind::Disband, &mut r, &[], sim_world);
    assert_eq!(h.disbands, [(0x50, Some(UnitHandle::fixture(0x80)), 0.375)]);
    assert_eq!(h.decisions[0], (DecisionKind::DisbandRefund, vec![50, 100, 1, 1, 0.375f32.to_bits() as i64]));
    assert_eq!(h.sounds[0], MessageSound::CashRegister);
}

#[test]
fn one_option_and_one_value_of_a_slot_by_their_numbers() {
    let sim_world = &mut crate::World::new();
    let mut one = |message: Kind, members: [(u32, u32); 3]| {
        let mut h = Script::default();
        let members = members.map(|(member, value)| (member, value.to_le_bytes()));
        let mut r = record(message, &members.each_ref().map(|(member, value)| (*member, &value[..])));
        run(&mut h, message, &mut r, &[], sim_world);
        (h.options, h.world)
    };
    let mut option = |number, value| one(Kind::GameOptions, [(1, number), (2, value), (2, value)]).0;
    assert_eq!(option(4, u32::MAX), [(LobbyOption::EpochStart, i64::from(u32::MAX))]);
    assert_eq!(option(13, 5), [(LobbyOption::RevealMap, 1)]);
    assert!([18, 19, u32::MAX].iter().all(|&number| option(number, 1).is_empty()));
    // the slot's index, the value's number, the value
    let mut slot = |number| one(Kind::PlayerInformation, [(4, 3), (2, number), (1, 7)]).1;
    let seat = LobbySeat::from_index(3).unwrap();
    let taken = |field| [WorldCommand::PlayerInfo { seat, field, raw: 7, ping: 0. }];
    assert_eq!(slot(0), taken(SlotField::Kind));
    assert_eq!(slot(6), taken(SlotField::Engine));
    assert!([7, 8, u32::MAX].iter().all(|&number| slot(number).is_empty()));
    // no seat has that number
    assert!([16, u32::MAX]
        .iter()
        .all(|&seat| { one(Kind::PlayerInformation, [(4, seat), (2, 0), (1, 7)]).1.is_empty() }));
}

#[test]
fn the_full_options_in_the_original_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Script::default();
    let members: [(u32, &[u8]); 4] = [(7, &3i32.to_le_bytes()), (17, &[1]), (4, &(-1i32).to_le_bytes()), (20, &[1])];
    let mut r = record(Kind::FullGameOptions, &members);
    run(&mut h, Kind::FullGameOptions, &mut r, &[], sim_world);
    let o = &h.options;
    assert_eq!(o.len(), 19);
    assert_eq!(o[0], (LobbyOption::LoadType, 3));
    assert_eq!(o[9], (LobbyOption::Difficulty, -1));
    assert_eq!(o[17], (LobbyOption::Victory, 1));
    assert_eq!(o[18], (LobbyOption::LockDifficulty, 1));
    assert_eq!(h.world, [WorldCommand::OptionsChanged]);
}

#[test]
fn an_allies_chat_reaches_allies_only() {
    let sim_world = &mut crate::World::new();
    // the sender 0x50 chats to allies; the local player 0x51 (id 2) is its enemy or not
    let script = |enemy: i64| {
        Script::default()
            .on(Question::Sender, 0x50)
            .on(Question::Current, 0x51)
            .on(Question::Player(PlayerField::Id), 2)
            .on(Question::Player(PlayerField::ChatType), 1)
            .on(Question::Player(PlayerField::Slot), 1)
            .on(Question::Player(PlayerField::Enemy), enemy)
    };
    let mut r = [0u8; EE_NETMSG_RECORD_BYTES];
    let shown = |h: &Script| h.world.iter().any(|c| matches!(c, WorldCommand::ShowChat { .. }));
    let mut h = script(1);
    run(&mut h, Kind::InGameChat, &mut r, &[], sim_world);
    assert!(!shown(&h));
    let mut h = script(0);
    run(&mut h, Kind::InGameChat, &mut r, &[], sim_world);
    assert!(shown(&h));
    assert_eq!(
        h.world,
        [
            WorldCommand::ChatLog { sender: PlayerHandle::fixture(0x50) },
            WorldCommand::ShowChat {
                sender: PlayerHandle::fixture(0x50),
                local: PlayerHandle::fixture(0x51),
                text: Some(ChatText::SetupAllies),
                observers: None
            },
            WorldCommand::LastChat
        ]
    );
}

#[test]
fn the_box_selection_decodes_its_ids() {
    let sim_world = &mut crate::World::new();
    let mut buffer = [0u8; 256];
    let n = units::compress(&[0x0102_0304, 0x0102_0305], 9, &mut buffer);
    let mut h = Script::default();
    let mut r = record(Kind::SelectUnits, &[(1, &[n])]);
    let list = &buffer[..n as usize];
    let expected = AcceptedSelection::decode(0, Kind::SelectUnits, &mut r, list, false).unwrap();
    let Some(AcceptedEdit::Selection(input)) = execute(&mut h, Kind::SelectUnits, 0, &mut r, list, sim_world) else {
        panic!("selection input")
    };
    assert_eq!(input, expected);
    assert!(h.reads.is_empty());
    assert_eq!(box_ids(&buffer[..n as usize]), [0x0902_0304, 0x0902_0305]);
    // an empty list reads nothing past its end
    assert!(box_ids(&[]).len() <= 0x100);
}

#[test]
fn unpack_probes_the_border_without_using_it_to_reject_a_placement() {
    let mut tiles = Vec::new();
    assert!(footprint_fits([10, 10], 1, |tile| {
        tiles.push(tile);
        tile == [10, 10]
    }));
    assert_eq!(tiles, [[10, 10], [10, 11], [11, 10], [11, 11]]);
}

#[test]
fn unpack_probes_after_the_first_failure_even_across_the_map_edge() {
    let mut tiles = Vec::new();
    assert!(!footprint_fits([0, 0], 3, |tile| {
        tiles.push(tile);
        tile != [-1, -1]
    }));
    assert_eq!(tiles.len(), 16);
    assert_eq!((tiles[0], tiles[15]), ([-1, -1], [2, 2]));
}

#[test]
fn jit_keeps_the_initial_count_and_refreshes_the_next_target_after_cancellation() {
    let sim_world = &mut crate::World::new();
    let mut h = selected_pair().on(Question::Unit(UnitField::Complex), 13).on(Question::Unit(UnitField::HitPoints), 20);
    let mut bytes = record(Kind::JitManufacturing, &[]);
    h.after_jit.extend([(Question::Count, 3), (Question::Unit(UnitField::Complex), 17)]);
    run(&mut h, Kind::JitManufacturing, &mut bytes, &[], sim_world);
    assert_eq!(h.commands, [13, 17].map(|unit| (UnitHandle::from_u64(unit), UnitCommand::Jit)));
    assert!(h.player_commands.is_empty(), "no notification for an absent sender");
}

#[test]
fn direct_gate_edit_tracks_the_live_selection_and_ignores_a_retired_group() {
    let mut world = crate::World::new();
    let (a, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let (b, second) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let id = world.groups_mut().alloc(crate::world::Group { units: [first, second].to_vec(), ..Default::default() });
    SelectionEdit::Gate { locked: true }.apply_in(&mut world, Some(id));
    assert!(world.units().get(a).unwrap().complex.is_locked);
    assert!(world.units().get(b).unwrap().complex.is_locked);
    world.groups_mut().get_mut(id).unwrap().units.remove(0);
    SelectionEdit::Gate { locked: false }.apply_in(&mut world, Some(id));
    assert!(world.units().get(a).unwrap().complex.is_locked);
    assert!(!world.units().get(b).unwrap().complex.is_locked);
    world.groups_mut().remove(id);
    SelectionEdit::Gate { locked: true }.apply_in(&mut world, Some(id));
    assert!(!world.units().get(b).unwrap().complex.is_locked);
}

#[test]
fn message_group_lookups_recheck_membership_and_reject_stale_handles() {
    let mut world = crate::World::new();
    let id = world.groups_mut().alloc(crate::world::group::Group {
        units: vec![UnitHandle::fixture(11), UnitHandle::fixture(22)],
        ..Default::default()
    });
    let handle = Some(id);
    assert_eq!(View(&world).group_count(handle), 2);
    assert_eq!(View(&world).group_unit(handle, 1), Some(UnitHandle::fixture(22)));
    assert!(View(&world).group_contains(handle, Some(UnitHandle::fixture(11))));
    world.groups_mut().get_mut(id).unwrap().units.remove(0);
    assert_eq!(View(&world).group_unit(handle, 0), Some(UnitHandle::fixture(22)));
    assert_eq!(View(&world).group_unit(handle, 1), None);
    assert!(!View(&world).group_contains(handle, Some(UnitHandle::fixture(11))));
    world.groups_mut().remove(id);
    assert_eq!(View(&world).group_count(handle), 0);
    assert_eq!(View(&world).group_unit(handle, 0), None);
    assert!(!View(&world).group_contains(handle, Some(UnitHandle::fixture(22))));
}

#[test]
fn message_unit_owner_uses_the_supplied_world() {
    let mut world = crate::World::new();
    let player_id = crate::ids::PlayerId::new(2).unwrap();
    let player = Box::new(crate::world::Player::new());
    assert!(world.set_player(player_id, player).is_none());

    let mut unit = Box::new(crate::world::unit::Unit::new(true));
    unit.rts.player = Some(player_id);
    let (_, handle) = world.units_mut().insert(unit, false);
    assert_eq!(View(&world).owner(Some(handle)), world.player_key(player_id));
    assert_eq!(View(&crate::World::new()).owner(Some(handle)), None);
}

#[test]
fn loading_response_byte_wraps_but_the_completion_check_does_not() {
    let sim_world = &mut crate::World::new();
    let mut host = Script::default()
        .on(Question::Network(NetworkField::IsServer), 1)
        .on(Question::Network(NetworkField::LoadResponses), 255)
        .on(Question::Network(NetworkField::Humans), 0);
    let mut r = record(Kind::StartLoadingResponse, &[(1, &[211]), (2, &[0xff])]);
    run(&mut host, Kind::StartLoadingResponse, &mut r, &[], sim_world);
    assert_eq!(host.world, [WorldCommand::LoadResponses { count: 0 }]);
}

#[test]
fn duplicate_loading_slots_are_ignored_until_the_next_round() {
    let sim_world = &mut crate::World::new();
    let mut host = Script::default()
        .on(Question::Network(NetworkField::IsServer), 1)
        .on(Question::Network(NetworkField::Humans), 2);
    let mut respond = |count| {
        host.answers.push((Question::Network(NetworkField::LoadResponses), count));
        let mut r = record(Kind::StartLoadingResponse, &[(1, &[5]), (2, &[1]), (3, &[2])]);
        run(&mut host, Kind::StartLoadingResponse, &mut r, &[], sim_world);
        std::mem::take(&mut host.world)
    };
    let first = [
        WorldCommand::ClearSendToSlots,
        WorldCommand::LoadResponses { count: 1 },
        WorldCommand::SendToSlot { player: 1, index: 2 },
    ];
    assert_eq!(respond(0), first);
    assert!(respond(1).is_empty());
    assert_eq!(respond(0), first);
}

#[test]
fn the_server_starts_when_every_slot_answered() {
    let sim_world = &mut crate::World::new();
    let script = || {
        Script::default()
            .on(Question::Network(NetworkField::IsServer), 1)
            .on(Question::Network(NetworkField::LoadedHumans), 2)
    };
    let started = |h: &Script| h.world.contains(&WorldCommand::StartGame);
    let mut r = record(Kind::LoadMainScreenResponse, &[(1, &[4]), (2, &[1])]);
    let mut h = script();
    run(&mut h, Kind::LoadMainScreenResponse, &mut r, &[], sim_world);
    assert!(!started(&h));
    // the same slot again counts nothing
    run(&mut h, Kind::LoadMainScreenResponse, &mut r, &[], sim_world);
    assert!(!started(&h));
    let mut r = record(Kind::LoadMainScreenResponse, &[(1, &[5]), (2, &[1])]);
    let mut replacement = script();
    run(&mut replacement, Kind::LoadMainScreenResponse, &mut r, &[], sim_world);
    assert!(!started(&replacement));
    run(&mut h, Kind::LoadMainScreenResponse, &mut r, &[], sim_world);
    assert!(started(&h));
    assert_eq!(h.replies.main_count, 0);
    assert_eq!(replacement.replies.main_count, 1);
}

#[test]
fn only_complete_voice_lengths_from_the_host_take_effect() {
    use crate::ids::NetSlot;
    let host = NetSlot::Host.raw();
    let mut buffer = [0; EE_NETMSG_RECORD_BYTES];
    let record = Record::new(Kind::VoiceLengths, &mut buffer);
    let accept = |slot, bytes: &[u8]| accepted_edit(slot, &record, bytes, || panic!("no selection"));
    let voices = [Voice { effect: 0x12345678, ms: 456 }];
    let bytes = Voice::write_all(&voices);
    assert_eq!(bytes, [0x78, 0x56, 0x34, 0x12, 0xc8, 1, 0, 0]);
    assert!(matches!(accept(host, &bytes), Some(AcceptedEdit::Voices(v)) if v == voices));
    assert!(accept(NetSlot::Client(0).raw(), &bytes).is_none());
    assert!(accept(u8::MAX, &bytes).is_none());
    assert!(accept(host, &[]).is_none());
    assert!(accept(host, &bytes[..7]).is_none());
    assert!(accept(host, &bytes.repeat(Voice::PER_ORDER + 1)).is_none());
}
