use super::*;
use crate::ids::CalamityId;
use crate::world::graphic_effects::GraphicEffectId;

/// A sound the game gave the record.
fn node(number: usize) -> Option<SoundNode> {
    std::num::NonZeroUsize::new(number).map(SoundNode)
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Field {
    ReadUlong,
    ReadLong,
    ReadFloat,
    ReadBool,
    WriteUlong,
    WriteLong,
    WriteFloat,
    WriteBool,
    Rectangle,
    TargetLocation,
    ShakeLocation,
    EffectGeneration,
    Class,
    TargetId,
    CasterId,
    TileX,
    TileY,
    EffectHandle,
}

/// A file of 4-byte words with the C++ parts as tagged words; `fail_at` makes the n-th operation fail.
#[derive(Default)]
struct MockIo {
    words: Vec<(Field, u32)>,
    at: usize,
    ops: Vec<Field>,
    fail_at: Option<usize>,
    loading: bool,
    target_id: u32,
    caster_id: u32,
}

impl MockIo {
    fn record(&mut self, op: Field) -> i32 {
        self.ops.push(op);
        if self.fail_at == Some(self.ops.len() - 1) {
            9
        } else {
            0
        }
    }
}

impl CalamityIo for MockIo {
    fn read_ulong(&mut self, out: &mut u32) -> i32 {
        let r = self.record(Field::ReadUlong);
        if r == 0 {
            *out = self.next();
        }
        r
    }
    fn read_long(&mut self, out: &mut i32) -> i32 {
        let r = self.record(Field::ReadLong);
        if r == 0 {
            *out = self.next() as i32;
        }
        r
    }
    fn read_f32(&mut self, out: &mut f32) -> i32 {
        let r = self.record(Field::ReadFloat);
        if r == 0 {
            *out = f32::from_bits(self.next());
        }
        r
    }
    fn read_bool(&mut self, out: &mut bool) -> i32 {
        let r = self.record(Field::ReadBool);
        if r == 0 {
            *out = self.next() != 0;
        }
        r
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        let r = self.record(Field::WriteUlong);
        if r == 0 {
            self.words.push((Field::WriteUlong, value));
        }
        r
    }
    fn write_long(&mut self, value: i32) -> i32 {
        let r = self.record(Field::WriteLong);
        if r == 0 {
            self.words.push((Field::WriteLong, value as u32));
        }
        r
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        let r = self.record(Field::WriteFloat);
        if r == 0 {
            self.words.push((Field::WriteFloat, value.to_bits()));
        }
        r
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        let r = self.record(Field::WriteBool);
        if r == 0 {
            self.words.push((Field::WriteBool, value as u32));
        }
        r
    }
}
impl MockIo {
    fn linked_field(&mut self, op: Field) -> i32 {
        let r = self.record(op);
        if r == 0 {
            if self.loading {
                self.next();
            } else {
                self.words.push((op, 0));
            }
        }
        r
    }
}
impl CalamityFile for MockIo {
    fn rectangle(&mut self) -> i32 {
        self.linked_field(Field::Rectangle)
    }
    fn target_location(&mut self) -> i32 {
        self.linked_field(Field::TargetLocation)
    }
    fn shake_location(&mut self) -> i32 {
        self.linked_field(Field::ShakeLocation)
    }
    fn effect_generation(&mut self) -> i32 {
        self.linked_field(Field::EffectGeneration)
    }
    fn class(&mut self) -> i32 {
        self.linked_field(Field::Class)
    }
    fn tile_x(&mut self) -> i32 {
        self.linked_field(Field::TileX)
    }
    fn tile_y(&mut self) -> i32 {
        self.linked_field(Field::TileY)
    }
    fn effect_handle(&mut self) -> i32 {
        self.linked_field(Field::EffectHandle)
    }
    fn target_id(&mut self, _sim_world: &crate::World) -> u32 {
        self.record(Field::TargetId);
        self.target_id
    }
    fn caster_id(&mut self, _sim_world: &crate::World) -> u32 {
        self.record(Field::CasterId);
        self.caster_id
    }
}

impl MockIo {
    fn next(&mut self) -> u32 {
        let w = self.words[self.at].1;
        self.at += 1;
        w
    }
}

fn sample() -> EeCalamityFields {
    EeCalamityFields {
        epicenter_factor: 0.75,
        float_place_holder1: 1.5,
        float_place_holder2: -2.0,
        height: 3.25,
        time_alive: 1200.0,
        discrete_update_time: 100.0,
        time_elapsed_since_last_update: 12.5,
        int_place_holder1: 7,
        int_place_holder2: -1,
        target_unit_id: 4321,
        originating_unit_id: 99,
        player_number: 3,
        bool_place_holder1: true,
        bool_place_holder2: false,
        initialized: true,
        has_target_location: false,
        has_target_unit: true,
    }
}

#[test]
fn reset_sets_the_numbers_of_a_new_calamity() {
    let mut f = sample();
    reset(&mut f);
    assert_eq!(
        f,
        EeCalamityFields {
            epicenter_factor: 1.0,
            target_unit_id: !0,
            originating_unit_id: !0,
            ..EeCalamityFields::default()
        }
    );
}

#[test]
fn the_checksum_sums_bits_ids_and_flags() {
    let f = sample();
    let target = [10.5f32, 20.25, 1.0];
    let want = [
        target[0].to_bits() as i32 as i64,
        target[1].to_bits() as i32 as i64,
        target[2].to_bits() as i32 as i64,
        4,
        6,
        7,
        -1,
        4321,
        99,
        3,
        1 + 1 + 1,
        1.5f32.to_bits() as i32 as i64,
        (-2.0f32).to_bits() as i32 as i64,
        3.25f32.to_bits() as i32 as i64,
        100.0f32.to_bits() as i32 as i64,
        12.5f32.to_bits() as i32 as i64,
    ]
    .iter()
    .fold(0i64, |a, b| a.wrapping_add(*b));
    assert_eq!(checksum(&f, target, [4, 6]) as i64 as i32, want as i32);
    // the wrap of a 32-bit long
    let big =
        EeCalamityFields { target_unit_id: 0xffff_fff0, originating_unit_id: 0x20, ..EeCalamityFields::default() };
    assert_eq!(checksum(&big, [0.0; 3], [0, 0]) as i32, 0x10);
}

#[test]
fn save_writes_the_original_order_and_load_reads_it_back() {
    let sim_world = &mut crate::World::new();
    let f = sample();
    let mut io = MockIo { target_id: 4321, caster_id: 99, ..MockIo::default() };
    assert_eq!(save(&mut io, &f, sim_world), 0);
    assert_eq!(
        io.ops,
        [
            Field::Rectangle,
            Field::TargetLocation,
            Field::ShakeLocation,
            Field::EffectGeneration,
            Field::TargetId,
            Field::WriteUlong,
            Field::Class,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::WriteLong,
            Field::WriteLong,
            Field::WriteFloat,
            Field::CasterId,
            Field::WriteUlong,
            Field::WriteUlong,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::TileX,
            Field::TileY,
            Field::EffectHandle,
            Field::WriteBool,
            Field::WriteBool,
            Field::WriteBool,
            Field::WriteBool,
            Field::WriteBool,
        ]
    );
    let mut back = EeCalamityFields::default();
    let mut io = MockIo { words: io.words, loading: true, ..MockIo::default() };
    assert_eq!(load(&mut io, &mut back), 0);
    assert_eq!(back, f);
    assert_eq!(io.ops.len(), 25);
}

#[test]
fn a_failed_read_stops_the_load_with_its_error() {
    let sim_world = &mut crate::World::new();
    let mut io = MockIo { target_id: 1, caster_id: 2, ..MockIo::default() };
    save(&mut io, &sample(), sim_world);
    let mut back = EeCalamityFields { height: 9.0, ..EeCalamityFields::default() };
    // the 10th operation is the height's read
    let mut io = MockIo { words: io.words, fail_at: Some(9), loading: true, ..MockIo::default() };
    assert_eq!(load(&mut io, &mut back), 9);
    assert_eq!(io.ops.len(), 10);
    assert_eq!((back.float_place_holder2, back.height, back.time_alive), (-2.0, 9.0, 0.0));
}

#[test]
fn a_failed_write_stops_the_save_with_its_error() {
    let sim_world = &mut crate::World::new();
    let mut io = MockIo { fail_at: Some(2), ..MockIo::default() };
    assert_eq!(save(&mut io, &sample(), sim_world), 9);
    assert_eq!(io.ops.len(), 3);
    let mut io = MockIo { fail_at: Some(12), ..MockIo::default() };
    assert_eq!(save(&mut io, &sample(), sim_world), 9);
    assert_eq!(io.ops.len(), 13);
}

#[test]
fn location_cast_uses_tile_center_and_only_accepts_explicit_absent_caster() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::map::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (slot, _) = map.take_next_tile(3.25).unwrap();
    map.set_grid_slot(1, 0, Some(slot));
    world.install_map(map);
    let class = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(12)),
        kind: Some(Calamity::kCalamityVolcano),
        ..Default::default()
    };
    let order =
        CastOrder { class: CalamityId::new(9), caster: u32::MAX, player: 5, target: CastTarget::Location(1, 0) };
    let cast = order.resolve(&world, class).unwrap();
    assert_eq!((cast.caster, cast.player), (None, 5));
    let Destination::Location(p) = cast.target else { panic!("expected tile destination") };
    assert_eq!((p.x, p.y, p.z), (1.5, 0.5, 3.25));
    assert!(CastOrder { caster: 123, ..order }.resolve(&world, class).is_none());
    assert!(CastOrder { target: CastTarget::Location(-1, 0), ..order }.resolve(&world, class).is_none());
    assert!(order.resolve(&world, ClassSnapshot { kind: Some(Calamity::kCalamityCloaking), ..class }).is_none());
    let global = CastOrder { target: CastTarget::Global, ..order };
    assert!(global.resolve(&world, ClassSnapshot { kind: Some(Calamity::kCalamityCloaking), ..class }).is_none());
    let unit = CastOrder { target: CastTarget::Unit(19), ..order };
    assert!(unit.resolve(&world, ClassSnapshot { kind: Some(Calamity::kCalamityPlague), ..class }).is_none());
}

#[test]
fn casts_pin_only_the_emitting_database_and_record_creation_after_start() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    use crate::world::outputs::Output;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    map.set_grid_slot(0, 0, Some(0));
    world.install_map(map);
    let db = world.shared.environment.calamities.clone();
    let mut other = CalamityClasses::default();
    let order =
        CastOrder { class: CalamityId::new(2), caster: u32::MAX, player: 5, target: CastTarget::Location(0, 0) };
    assert!(!order.issue(&mut world).accepted());
    assert!(world.take_outputs().is_none());
    for index in [&mut world.calamity_classes, &mut other] {
        let row =
            |handle| Some(ClassSnapshot { handle, kind: Some(Calamity::kCalamityAreaEffect), ..Default::default() });
        index.replace_classes(vec![
            row(Some(CalamityClassHandle::fixture(31))),
            None,
            row(Some(CalamityClassHandle::fixture(11))),
        ]);
    }

    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    struct Session(WorldStore);
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver(&self, batch: Vec<Output>) {
            for output in batch {
                if let Output::ObserveOrder(OrderObservation::Begin { .. }) = output {
                    self.0.shared().recording.commit(u32::from_le_bytes(*b"CALT"), b"start");
                }
            }
        }
    }
    let started = u32::from_le_bytes(*b"CALT");
    let status = u32::from_le_bytes(*b"CALS");
    let bytes = recorded_on("cast", db.recording.clone(), |_| {
        assert!(!CastOrder { class: CalamityId::new(1), ..order }.issue(&mut world).accepted());
        let admission = order.issue(&mut world);
        assert!(admission.accepted());
        let mut events = world.take_outputs().unwrap().into_iter();
        let Some(Output::ObserveCalamity(denied)) = events.next() else { panic!("missing rejected order") };
        assert!(denied.active(&world).is_none());
        denied.finish(&world);
        let start = admission.pending.as_ref().expect("pending area cast");
        assert!(events.next().is_none());
        assert!(start.request(&other).is_none());
        assert_eq!(other.unload(), 3);
        let (row, handle, cast) = start.request(&world.calamity_classes).unwrap();
        assert_eq!((row, handle, cast.player), (CalamityId::new(2), Some(CalamityClassHandle::fixture(11)), 5));
        assert!(matches!(cast.target, Destination::Location(_)));
        assert_eq!(Arc::strong_count(&start.classes), 2);
        let session = Session(WorldStore::new(world));
        assert!((&session as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| admission.finish(&session, sim_world)));
        assert_eq!(session.0.inspect(|w| w.active_casts.active_count()), 0);
        session
            .0
            .update(|world| assert_eq!([world.calamity_classes.unload(), world.calamity_classes.unload()], [3, 0]));
    });
    let calc = |class, created| {
        let fields = [1, class, u32::MAX, 0, 0, 0, 5, created];
        let payload = fields.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
        record_bytes(u32::from_le_bytes(*b"CALC"), &payload)
    };
    let failed =
        [Calamity::kCalamityAreaEffect as i32, 5, 0, 0].into_iter().flat_map(i32::to_le_bytes).collect::<Vec<_>>();
    assert_eq!(
        bytes,
        [calc(1, 0), record_bytes(started, b"start"), record_bytes(status, &failed), calc(2, 1)].concat()
    );
}

fn activate_fixture(db: &mut ActiveCasts, kind: Calamity, class: usize) -> CastHandle {
    let handle = CalamityClassHandle::from_raw(class);
    let class = ClassSnapshot { kind: Some(kind), handle, ..Default::default() };
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = handle;
    db.activate_order(head, &class).0
}

#[test]
fn cast_holds_the_caster_first_and_samples_the_live_target_afterwards() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit, WorldView};
    let mut w = crate::World::new();
    let mut header = FakeWorld::default();
    let mut player = Box::new(Player::new());
    let seat = crate::ids::PlayerId::new(1).unwrap();
    let [caster, target] = [1usize, 2].map(|n| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(seat);
        unit.rts.unit_id = 0x0100_0000 + n as u32;
        let (key, handle) = w.units_mut().insert(unit, false);
        player.buckets[n].first = Some(handle);
        player.buckets[n].count = 1;
        key
    });
    header.rts.num_players = 2;
    header.rts.players[1] = Some(w.name_player(&mut player));
    w.set_player(seat, player);
    GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
    let db = w.shared.environment.calamities.clone();
    w.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(17)),
        kind: Some(Calamity::kCalamityTimeWarp),
        ..Default::default()
    })]);
    let order =
        CastOrder { class: CalamityId::new(0), caster: 0x0100_0001, target: CastTarget::Unit(0x0100_0002), player: 4 };
    let admission = order.issue(&mut w);
    assert!(admission.accepted());
    let start = admission.pending.expect("warp starts in simulation");
    assert!(w.take_outputs().is_none());
    let targeting = start.begin(&mut w).unwrap();
    assert_eq!((targeting.head.links.class, targeting.missing_caster), (Some(CalamityClassHandle::fixture(17)), false));
    assert_eq!((w.units().holders(caster), w.units().holders(target)), (Some(2), Some(1)));
    let unit = w.units_mut().get_mut(target).unwrap();
    unit.rts.tile_xy = Some([5, 6]);
    unit.unit.hit_points = 12;
    unit.unit.complex_unit = Some(target);
    let cast = targeting.bind_target(&mut w);
    let head = w.active_casts.head(cast.handle);
    assert_eq!((head.tail.tile_place_holder1.x, head.tail.tile_place_holder1.y), (5, 6));
    assert_eq!((head.links.target_location.x, head.links.target_location.y), (5., 6.));
    assert_eq!(w.units().holders(target), Some(2));
    assert!(!cast.create_helper);
    let fields = w.active_casts.head(cast.handle).fields;
    assert_eq!((fields.originating_unit_id, fields.target_unit_id), (order.caster, 0x0100_0002));
    assert!(fields.has_target_unit);
    assert_eq!(fields.player_number, 0);
    w.active_casts.head_mut(cast.handle).fields.player_number = start.order.player;
    activate_fixture(&mut w.active_casts, Calamity::kCalamityLeprosy, 71);
    let (handle, slot) = w.active_casts.activate(cast.handle, cast.class);
    assert_eq!(slot, 1);
    assert_eq!(w.active_casts.last_active(Calamity::kCalamityTimeWarp), Some(handle));
    assert_eq!(w.active_casts.order(slot as usize).unwrap().2.player_number, 4);
    start.finish(&w);
}

struct CountEdits(std::sync::Mutex<(crate::World, usize)>);
impl GameWorld for CountEdits {
    fn read(&self, _: &'static std::panic::Location<'static>, read: &mut dyn FnMut(&crate::World)) {
        let state = self.0.try_lock().expect("read outside an edit");
        read(&state.0);
    }
    fn write(&self, _: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
        let mut state = self.0.lock().unwrap();
        state.1 += 1;
        edit(&mut state.0);
    }
}

#[test]
fn fire_reserves_in_target_binding_and_publishes_only_after_infection() {
    struct Probe {
        edits: CountEdits,
    }
    impl GameWorld for Probe {
        fn write(&self, at: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            self.edits.write(at, edit)
        }
        // The test functor reads its target during the initial infection.
        fn read(&self, _: &'static std::panic::Location<'static>, read: &mut dyn FnMut(&crate::World)) {
            let state = self.edits.0.try_lock().expect("release the target borrow before infection");
            assert_eq!(state.1, 1);
            assert_eq!(state.0.contagions.next_id, 1);
            assert!(state.0.contagions.helper(1).is_none());
            read(&state.0);
        }
    }
    for hp in [0, 12] {
        let mut world = crate::World::new();
        let (key, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let row = world.units_mut().get_mut(key).unwrap();
        row.unit.hit_points = hp;
        row.unit.complex_unit = Some(key);
        let db = world.shared.environment.calamities.clone();
        world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
            kind: Some(Calamity::kCalamityFire),
            handle: Some(CalamityClassHandle::fixture(78)),
            functor: Some(Default::default()),
            class_flags: 8,
            ..Default::default()
        })]);
        let start = CalamityStart {
            order: CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 4, target: CastTarget::Unit(1) },
            classes: world.calamity_classes.0.clone().unwrap(),
            cast: Some(ResolvedCast { caster: None, player: 4, target: Destination::Unit(key) }),
        };
        let owner = Probe { edits: CountEdits(std::sync::Mutex::new((world, 0))) };
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert!(matches!(
            cast.launch,
            Some(CastLaunch::Infection(super::super::calamity_disease_fx::Launch::Targeted(true)))
        ));
        let state = owner.edits.0.lock().unwrap();
        let fields = state.0.active_casts.head(cast.handle).fields;
        assert_eq!((fields.player_number, fields.int_place_holder1), (4, 1));
        let helper = state.0.contagions.helper(1).unwrap();
        assert_eq!(helper.calamity, Some(cast.handle));
        assert_eq!(state.1, 1);
        if hp > 0 {
            assert_eq!(helper.units, [target]);
            assert_eq!(state.0.units().holders(key), Some(3));
        } else {
            assert!(helper.units.is_empty());
            assert_eq!(state.0.units().holders(key), Some(2));
        }
    }
}

#[test]
fn location_binding_needs_no_live_target_after_loading_media() {
    use crate::units::audio::SoundRecord;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (slot, _) = map.take_next_tile(3.25).unwrap();
    map.set_grid_slot(0, 0, Some(slot));
    world.install_map(map);
    let sound = Arc::new(SoundRecord::new(Default::default()));
    world.shared.sounds.replace(
        [(crate::ids::SoundObjectHandle::fixture(7), Arc::downgrade(&sound), b"quake.wav".as_slice())].into_iter(),
    );
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityEarthquake),
        handle: Some(CalamityClassHandle::fixture(1)),
        sounds: [Some(crate::ids::SoundObjectHandle::fixture(7)), None],
        ..Default::default()
    })]);
    let order =
        CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 0, target: CastTarget::Location(0, 0) };
    let start = order.issue(&mut world).pending.unwrap();
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
        .unwrap()
    else {
        panic!("expected a pending launch")
    };
    let links = (&owner as &dyn GameWorld).inspect(|w| w.active_casts.head(cast.handle).links);
    assert_eq!(links.target_location, Ge3DPoint::new(0.5, 0.5, 3.25));
    assert!(cast.launch.is_none(), "a casterless quake has no origin to sample");
    // One acquisition and the sound delivery, without a third target edit.
    assert_eq!(owner.0.lock().unwrap().1, 1);
}

#[test]
fn assetless_repair_holds_both_links_in_one_edit_of_the_issuing_session() {
    use crate::world::{Player, Unit};
    let mut world = crate::World::new();
    let seat = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    let keys = [1, 2].map(|n| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(seat);
        unit.rts.unit_id = 0x0100_0000 + n as u32;
        let (id, handle) = world.units_mut().insert(unit, false);
        player.buckets[n].first = Some(handle);
        player.buckets[n].count = 1;
        id
    });
    world.set_player(seat, player);
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityConscription),
        handle: Some(CalamityClassHandle::fixture(27)),
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let saved = || {
        let mut head = CalamityHead::empty();
        head.links.class = Some(CalamityClassHandle::fixture(27));
        head.fields.originating_unit_id = 0x0100_0001;
        head.fields.has_target_unit = true;
        head.fields.target_unit_id = 0x0100_0002;
        head.fields.time_alive = 91.;
        vec![Some(head)]
    };
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let repaired = (&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| RepairedCasts::repair(&owner, saved(), sim_world));
    let head = &repaired.0[0].as_ref().unwrap().head;
    let state = owner.0.lock().unwrap();
    assert_eq!(state.1, 1);
    assert_eq!(head.fields.time_alive, 91.);
    assert_eq!(keys.map(|id| state.0.units().holders(id)), [Some(2), Some(2)]);
    assert_eq!(keys.map(|id| state.0.units().key_of(id)), [head.links.caster_unit, head.links.target_unit]);
}

#[test]
fn admitted_area_effect_without_a_launch_is_never_queued_or_registered() {
    use crate::world::game_hooks::TestOwner;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(1);
    map.reset_grid(4);
    let (slot, _) = map.take_next_tile(3.25).unwrap();
    map.set_grid_slot(1, 0, Some(slot));
    world.install_map(map);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityAreaEffect),
        handle: Some(CalamityClassHandle::fixture(17)),
        ..Default::default()
    })]);
    let order =
        CastOrder { class: CalamityId::new(0), caster: u32::MAX, target: CastTarget::Location(1, 0), player: 5 };
    let admission = order.issue(&mut world);
    assert!(admission.accepted());
    let (_, _, cast) = admission.pending.as_ref().unwrap().request(&world.calamity_classes).unwrap();
    let Destination::Location(point) = cast.target else { panic!("expected location") };
    assert_eq!(point, Ge3DPoint::new(1.5, 0.5, 3.25));
    assert!(world.take_outputs().is_none());
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
    assert!(owner.update(|sim_world| admission.finish(owner, sim_world)));
    assert_eq!(owner.inspect(|w| w.active_casts.active_count()), 0);
    assert!(owner.update(crate::World::take_outputs).is_none());
}

#[test]
fn restored_infection_commits_helper_timers_without_overwriting_live_links() {
    use crate::world::game_hooks::TestOwner;
    for &kind in INFECTIONS {
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
        let db = Calamities::default();
        let mut classes = CalamityClasses::default();
        let class =
            ClassSnapshot { kind: Some(kind), handle: Some(CalamityClassHandle::fixture(39)), ..Default::default() };
        classes.replace_classes(vec![Some(class)]);
        let mut head = CalamityHead::empty();
        head.links.class = Some(CalamityClassHandle::fixture(39));
        head.fields.time_alive = 15.;
        head.fields.int_place_holder1 = 5;
        head.fields.bool_place_holder1 = true;
        let saved = classes.stage_restore(head, (0, 30)).unwrap();
        let (handle, mut step) = owner.update(|w| {
            let (handle, _) = w.active_casts.activate_order(Box::new(saved), &class);
            (handle, db.unit_spell_in(w, owner, &class, 0))
        });
        assert_eq!(step.fields.time_alive, 15.);
        assert_eq!(step.fields.int_place_holder1, 5);
        owner.update(|w| {
            w.active_casts.edit_order(0, handle, |head| {
                head.links.sound = node(77);
                head.links.secondary_sound = node(78);
                head.links.target_location.x = 42.;
            })
        });
        let extra = owner.update(|w| activate_fixture(&mut w.active_casts, Calamity::kCalamityVolcano, 300));
        step.fields.discrete_update_time = 20.;
        step.fields.time_elapsed_since_last_update = 2.;
        step.links.effect_handle.value = 11;
        owner.update(|sim_world| step.commit(sim_world));
        let (_, _, fields, links) = owner.inspect(|w| w.active_casts.order(0).unwrap());
        assert_eq!(fields.time_alive, 15.);
        assert_eq!(fields.discrete_update_time, 20.);
        assert_eq!(fields.time_elapsed_since_last_update, 2.);
        assert_eq!(links.effect_handle.value, 11);
        assert_eq!((links.sound, links.secondary_sound), (node(77), node(78)));
        assert_eq!(links.target_location.x, 42.);
        step.fields.time_alive = 25.;
        owner.update(|sim_world| step.commit(sim_world));
        assert_eq!(owner.inspect(|w| w.active_casts.order(0).unwrap()).2.time_alive, 25.);
        assert_eq!(owner.inspect(|w| w.active_casts.active_handles()), [handle, extra]);
    }
}

#[test]
fn disaster_commit_publishes_geometry_but_keeps_camera_and_sound_changes() {
    let owner: &dyn GameWorld = &crate::world::game_hooks::TestOwner::default();
    let db = Calamities::default();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityEarthquake),
        handle: Some(CalamityClassHandle::fixture(8)),
        ..Default::default()
    };
    let snapshot = owner.update(|world| {
        activate_fixture(&mut world.active_casts, class.kind.unwrap(), 8);
        world.active_casts.order(0).unwrap()
    });
    let handle = snapshot.0;
    let mut step = db.disaster_step(owner, &class, 0, snapshot);
    step.fields.time_alive = 12.;
    step.links.rectangle.left = 4.;
    step.links.target_location.x = 7.;
    step.links.effect_handle.value = 31;
    owner.update(|world| {
        world.active_casts.edit_order(0, handle, |live| {
            live.fields.epicenter_factor = 0.75;
            live.links.shake_location.x = 3.;
            live.links.sound = node(5);
        })
    });
    owner.update(|sim_world| step.commit(sim_world));
    let (_, _, fields, links) = owner.inspect(|world| world.active_casts.order(0).unwrap());
    assert_eq!((fields.time_alive, fields.epicenter_factor), (12., 0.75));
    assert_eq!((links.rectangle.left, links.target_location.x), (4., 7.));
    assert_eq!((links.effect_handle.value, links.shake_location.x, links.sound), (31, 3., node(5)));
}

#[test]
fn warp_commit_keeps_new_sound_nodes_and_the_original_return_tile() {
    use crate::world::game_hooks::TestOwner;
    let owner = TestOwner(std::sync::Mutex::new(crate::World::new()));
    let class = ClassSnapshot { kind: Some(Calamity::kCalamityTimeWarp), ..Default::default() };
    let mut head = CalamityHead::empty();
    head.tail.tile_place_holder1 = EeCalamityTile { x: 2, y: 9 };
    let mut step = UnitSpell::read(&owner, class, CastHandle::fixture(1), &head, true);
    assert_eq!(step.tile, head.tail.tile_place_holder1);
    assert_eq!(step.handle, CastHandle::fixture(1));
    assert!(step.capture);
    head.links.sound = node(7);
    head.links.secondary_sound = node(8);
    step.fields.bool_place_holder1 = true;
    step.links.target_location = Ge3DPoint::new(5., 8., 3.);
    step.links.effect_handle.value = 94;
    step.write(&mut head);
    assert!(head.fields.bool_place_holder1);
    assert_eq!(head.links.effect_handle.value, 94);
    assert_eq!(head.links.target_location, step.links.target_location);
    assert_eq!((head.links.sound, head.links.secondary_sound), (node(7), node(8)));
    assert_eq!(head.tail.tile_place_holder1, step.tile);
}

#[test]
fn expiry_stays_visible_through_stop_and_visits_new_casts_without_skipping_a_slot() {
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let volcano = activate_fixture(&mut world.active_casts, Calamity::kCalamityVolcano, 1);
    let warp = activate_fixture(&mut world.active_casts, Calamity::kCalamityTimeWarp, 2);
    let owner = crate::world::game_hooks::WorldStore::new(world);
    let mut hurricane = None;
    let mut tick = CalamityTick::begin(&db, 50.);
    let mut visits = vec![];
    while let Some(cast) = owner.inspect(|w| tick.current(&w.active_casts)) {
        let handle = cast.handle;
        visits.push((cast.slot(), handle));
        let status = if handle == warp { 0 } else { 7 };
        let fields = EeCalamityFields { time_alive: 50., ..Default::default() };
        if let Some(retiring) = cast.updated(0., &fields, 50., status) {
            assert_eq!(retiring.handle(), handle);
            if handle == volcano {
                assert!(owner.inspect(|w| w.active_casts.is_active(Calamity::kCalamityVolcano)));
                hurricane =
                    Some(owner.update(|w| activate_fixture(&mut w.active_casts, Calamity::kCalamityHurricane, 3)));
            }
            retiring.finish(&owner);
        }
    }
    assert_eq!(visits, [(0, volcano), (0, warp), (1, hurricane.unwrap())]);
    assert_eq!(owner.inspect(|w| w.active_casts.active_handles()), [warp]);
}

#[test]
fn only_the_pre_030_contagion_classes_are_omitted_on_restore() {
    for version in [(0, 29), (0, 30), (1, 0)] {
        let mut classes = CalamityClasses::default();
        let mut active = ActiveCasts::default();
        let rows = [
            Calamity::kCalamityFire,
            Calamity::kCalamityVolcano,
            Calamity::kCalamityPlague,
            Calamity::kCalamityLeprosy,
        ];
        classes.replace_classes(
            rows.into_iter()
                .enumerate()
                .map(|(i, kind)| {
                    Some(ClassSnapshot {
                        handle: CalamityClassHandle::from_u64(i as u64 + 1),
                        kind: Some(kind),
                        ..Default::default()
                    })
                })
                .collect(),
        );
        let handle = CalamityClassHandle::from_u64;
        let slots = [1, 2, 3, 4].map(|class| {
            let mut record = CalamityHead::empty();
            record.links.class = handle(class);
            let saved = classes.stage_restore(record, version)?;
            let restored = saved.links.class;
            let class = classes.class(ClassKey::Handle(restored)).unwrap();
            active.activate_order(Box::new(saved), &class);
            restored
        });
        assert_eq!(slots, if version == (0, 29) { [0, 2, 0, 0] } else { [1, 2, 3, 4] }.map(handle));
        let expected = if version == (0, 29) { vec![handle(2)] } else { [1, 2, 3, 4].map(handle).to_vec() };
        let actual = (0..active.active_count()).map(|i| active.order(i).unwrap().3.class).collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }
}

#[test]
fn update_capture_uses_the_live_slot_and_post_update_time() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    let db = Arc::new(Calamities::default());
    let mut active = ActiveCasts::default();
    activate_fixture(&mut active, Calamity::kCalamityVolcano, 17);
    let bytes = recorded_on("calamity_tick", db.recording.clone(), |_| {
        let mut tick = CalamityTick::begin(&db, 250.);
        let cast = tick.current(&active).unwrap();
        let fields = EeCalamityFields { player_number: 3, time_alive: 5000., ..Default::default() };
        assert!(cast.updated(4750., &fields, 9000., 0).is_none());
    });
    let words = [9, 3, 4750f32.to_bits(), 250f32.to_bits(), 5000f32.to_bits(), 9000f32.to_bits(), 0];
    let payload = words.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    assert_eq!(bytes, record_bytes(u32::from_le_bytes(*b"CALU"), &payload));
}

#[test]
fn destruction_preserves_links_during_release() {
    let mut head = CalamityHead::empty();
    head.links.class = Some(CalamityClassHandle::fixture(77));
    let mut release = Destruction::default();
    assert_eq!(release.advance(&mut head.links), Some(Release::StopSounds));
    assert_eq!(release.advance(&mut head.links), Some(Release::ReleaseSounds));
    assert_eq!(head.links.class, None);
    assert_eq!(release.advance(&mut head.links), None);
    head.links.class = Some(CalamityClassHandle::fixture(77));
    head.links.target_unit = Some(UnitHandle::fixture(31));
    head.links.caster_unit = Some(UnitHandle::fixture(41));
    let mut release = Destruction::default();
    assert_eq!(release.advance(&mut head.links), Some(Release::StopSounds));
    assert_eq!(release.advance(&mut head.links), Some(Release::Unit(UnitHandle::fixture(31))));
    assert_eq!(head.links.target_unit, Some(UnitHandle::fixture(31)));
    assert_eq!(head.links.class, None);
    // A final release can replace the caster before its own release.
    head.links.caster_unit = Some(UnitHandle::fixture(42));
    assert_eq!(release.advance(&mut head.links), Some(Release::Unit(UnitHandle::fixture(42))));
    assert_eq!(head.links.target_unit, None);
    assert_eq!(release.advance(&mut head.links), Some(Release::ReleaseSounds));
    assert_eq!(head.links.caster_unit, None);
    assert_eq!(release.advance(&mut head.links), None);
}

#[test]
fn owned_order_addresses_and_slot_order_survive_growth_and_removal() {
    let mut db = ActiveCasts::default();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamitySpecialAttack),
        handle: Some(CalamityClassHandle::fixture(92)),
        ..Default::default()
    };
    let make = || {
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = Some(CalamityClassHandle::fixture(92));
        head.links.target_unit = Some(UnitHandle::fixture(103));
        head.fields.player_number = 4;
        head
    };
    let first = activate_fixture(&mut db, Calamity::kCalamityHurricane, 17);
    let (address, slot) = db.activate_order(make(), &class);
    assert_eq!(slot, 1);
    for _ in 0..64 {
        db.activate_order(make(), &class);
    }
    assert_eq!(db.active_handle(1), Some(address));
    assert_eq!(db.order(0).unwrap().0, first);
    db.remove_active(0);
    let (handle, kind, fields, links) = db.order(0).unwrap();
    assert_eq!((handle, kind), (address, Calamity::kCalamitySpecialAttack));
    assert_eq!((fields.player_number, links.target_unit), (4, Some(UnitHandle::fixture(103))));
    assert_eq!(db.head(address).links.target_unit, Some(UnitHandle::fixture(103)));
    assert!(db.get(first).is_none());
    db.clear_active();
    assert_eq!(db.active_count(), 0);
}

#[test]
fn teleport_holds_then_jumps_and_ends_with_its_caster() {
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityTeleport),
        lifetime: 5000.,
        teleport_hold_time: 2000,
        ..Default::default()
    };
    assert!(class.owns_media());
    let mut fields = EeCalamityFields { time_alive: 2990., ..Default::default() };
    let age = crate::tech::calamity::update_time_alive(fields.time_alive, 20., class.lifetime);
    assert!(!age.done);
    fields.time_alive = age.time_alive;
    let mut steps = fields.teleport_steps(&class, true).unwrap();
    assert_eq!(steps.next(), Some(TeleportStep::Hold));
    assert!(!fields.bool_place_holder1 && !fields.bool_place_holder2);
    fields.finish_teleport_step(TeleportStep::Hold);
    assert_eq!(steps.next(), Some(TeleportStep::Jump));
    assert!(fields.bool_place_holder1 && !fields.bool_place_holder2);
    fields.finish_teleport_step(TeleportStep::Jump);
    assert!(fields.bool_place_holder1 && fields.bool_place_holder2);
    assert!(steps.next().is_none());
    assert!(fields.teleport_steps(&class, true).unwrap().next().is_none());
    assert!(fields.teleport_steps(&class, false).is_none());
}

#[test]
fn restored_teleport_respects_each_saved_threshold_even_at_expiry() {
    let class = ClassSnapshot { lifetime: 5000., teleport_hold_time: 2000, ..Default::default() };
    let due = |time, held, jumped| {
        let fields = EeCalamityFields {
            time_alive: time,
            bool_place_holder1: held,
            bool_place_holder2: jumped,
            ..Default::default()
        };
        fields.teleport_steps(&class, true).unwrap().collect::<Vec<_>>()
    };
    assert!(due(1999., false, false).is_empty());
    assert_eq!(due(2000., false, false), [TeleportStep::Hold]);
    assert!(due(2999., true, false).is_empty());
    assert_eq!(due(3000., true, false), [TeleportStep::Jump]);
    assert_eq!(due(5000., false, true), [TeleportStep::Hold]);
    assert_eq!(due(5000., false, false), [TeleportStep::Hold, TeleportStep::Jump]);
}

#[test]
fn teleport_does_not_require_a_hold_before_an_early_jump() {
    let class = ClassSnapshot { lifetime: 5000., teleport_hold_time: 4000, ..Default::default() };
    let fields = EeCalamityFields { time_alive: 1000., ..Default::default() };
    assert_eq!(fields.teleport_steps(&class, true).unwrap().collect::<Vec<_>>(), [TeleportStep::Jump]);
}

#[test]
fn drop_launch_uses_the_original_target_position_without_reserving_a_handle() {
    use crate::world::{
        effects::{EffectPlace, EffectRequest},
        game_hooks::TestOwner,
        outputs::Output,
        Unit,
    };
    let mut world = crate::World::new();
    let (_, caster) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
    let at = Ge3DPoint::new(4., 7., 0.);
    let mut links = CalamityHead::empty().links;
    links.target_location = at;
    let graphic = GraphicEffectId::from_handle(151);
    // With no caster or no launch effect the positional sound still plays at the origin.
    assert_eq!(owner.update(|sim_world| links.launch_drop(owner, graphic, false, sim_world)), Ge3DPoint::default());
    links.caster_unit = Some(caster);
    assert_eq!(owner.update(|sim_world| links.launch_drop(owner, None, false, sim_world)), Ge3DPoint::default());
    assert!(owner.update(crate::World::take_outputs).is_none());
    assert_eq!(owner.update(|sim_world| links.launch_drop(owner, graphic, false, sim_world)), at);
    let place = EffectPlace::UnitToPoint { unit: Some(caster), at, goal_index: 0 };
    let request = EffectRequest { graphic_effect: graphic, place };
    assert_eq!(owner.update(crate::World::take_outputs).unwrap(), [Output::Effect { request, reserved: None }]);
    assert_eq!(links.effect_handle.value, 0);
}

#[test]
fn restored_cloak_keeps_its_age_and_media_when_earlier_orders_are_removed() {
    let mut classes = CalamityClasses::default();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityCloaking),
        handle: Some(CalamityClassHandle::fixture(23)),
        lifetime: 750.,
        effects: [84, 0, 0, 0].map(GraphicEffectId::from_handle),
        sounds: [Some(crate::ids::SoundObjectHandle::fixture(12)), None],
        ..Default::default()
    };
    classes.replace_classes(vec![Some(class)]);
    let mut saved = CalamityHead::empty();
    saved.links.class = class.handle;
    saved.links.target_location = Ge3DPoint::new(3., 4., 5.);
    saved.fields.time_alive = 700.;
    let mut repaired = classes.stage_restore(saved, (0, 30)).unwrap();
    repaired.links.caster_unit = Some(UnitHandle::fixture(44));
    let mut active = ActiveCasts::default();
    activate_fixture(&mut active, Calamity::kCalamityVolcano, 17);
    let (address, slot) = active.activate_order(Box::new(repaired), &class);
    assert_eq!(slot, 1);
    active.remove_active(0);
    let (handle, kind, fields, links) = active.order(0).unwrap();
    assert_eq!(address, handle);
    assert_eq!(Some(kind), class.kind);
    assert!(class.owns_media());
    assert_eq!(links.caster_unit, Some(UnitHandle::fixture(44)));
    assert_eq!(links.target_location, Ge3DPoint::new(3., 4., 5.));
    assert_eq!(fields.time_alive, 700.);
    let mut destruction = Destruction::default();
    let mut links = links;
    assert_eq!(destruction.advance(&mut links), Some(Release::StopSounds));
    assert_eq!(destruction.advance(&mut links), Some(Release::Unit(UnitHandle::fixture(44))));
}

#[test]
fn a_saved_special_observation_cannot_expose_the_record_after_clear() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::outputs::Output;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    map.set_grid_slot(0, 0, Some(0));
    world.install_map(map);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(53)),
        kind: Some(Calamity::kCalamitySpecialLocation),
        ..Default::default()
    })]);
    recorded_on("queued special", db.recording.clone(), |_| {
        let order =
            CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 0, target: CastTarget::Location(0, 0) };
        assert!(order.issue(&mut world).accepted());
        let Some(Output::ObserveCalamity(observation)) = world.take_outputs().unwrap().pop() else {
            panic!("missing special observation")
        };
        assert_eq!(observation.active(&world), Some((world.active_casts.active_handle(0).unwrap(), 0)));
        world.clear();
        assert!(observation.active(&world).is_none());
    });
}

#[test]
fn targeted_launch_uses_bound_units_without_another_edit_or_read() {
    for kind in [
        Calamity::kCalamityLogicBomb,
        Calamity::kCalamityMorale,
        Calamity::kCalamityDropObject,
        Calamity::kCalamityConscription,
        Calamity::kCalamityTimeWarp,
        Calamity::kCalamityEarthquake,
        Calamity::kCalamityCloaking,
    ] {
        let mut world = crate::World::new();
        let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.unit.complex_unit = Some(key);
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.hit_points = 10;
        let caster = matches!(kind, Calamity::kCalamityEarthquake | Calamity::kCalamityCloaking).then_some(key);
        let db = world.shared.environment.calamities.clone();
        world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
            kind: Some(kind),
            handle: Some(CalamityClassHandle::fixture(1)),
            ..Default::default()
        })]);
        let start = CalamityStart {
            order: CastOrder {
                class: CalamityId::new(0),
                caster: if caster.is_some() { 1 } else { u32::MAX },
                player: 7,
                target: CastTarget::Unit(1),
            },
            classes: world.calamity_classes.0.clone().unwrap(),
            cast: Some(ResolvedCast { caster, player: 7, target: Destination::Unit(key) }),
        };
        let owner = CountEdits(std::sync::Mutex::new((world, 0)));
        if matches!(kind, Calamity::kCalamityMorale | Calamity::kCalamityDropObject) {
            assert!((&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| (CastAdmission {
                accepted: true,
                pending: Some(start)
            })
            .finish(&owner, sim_world)));
            let state = owner.0.lock().unwrap();
            assert_eq!(state.1, 1);
            assert_eq!(state.0.units().holders(key), Some(2));
            let (_, actual, fields, links) = state.0.active_casts.order(0).unwrap();
            assert_eq!((actual, fields.player_number, links.effect_handle.value), (kind, 7, 0));
            continue;
        }
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert_eq!((&owner as &dyn GameWorld).inspect(|w| w.active_casts.head(cast.handle).fields.player_number), 7);
        assert!(matches!(
            (kind, cast.launch),
            (Calamity::kCalamityLogicBomb, Some(CastLaunch::Bomb(Some(_))))
                | (Calamity::kCalamityConscription, Some(CastLaunch::Conscript(_)))
                | (
                    Calamity::kCalamityTimeWarp,
                    Some(CastLaunch::Warp(super::super::calamity_warp::Launch::Disabled(_)))
                )
                | (Calamity::kCalamityEarthquake, Some(CastLaunch::Quake(Some(_))))
                | (Calamity::kCalamityCloaking, Some(CastLaunch::Cloak(Some(_))))
        ));
        let state = owner.0.lock().unwrap();
        assert_eq!(state.1, 1);
        assert_eq!(state.0.units().holders(key), Some(if caster.is_some() { 3 } else { 2 }));
        assert_eq!(state.0.units().get(key).unwrap().complex.is_disabled, kind == Calamity::kCalamityTimeWarp);
    }
}

#[test]
fn bomb_checks_protection_after_the_begin_observer_returns() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    use crate::world::outputs::Output;
    struct Session(WorldStore, crate::ids::UnitId);
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                if matches!(output, Output::ObserveOrder(OrderObservation::Begin { .. })) {
                    {
                        let world = &mut *sim_world;
                        {
                            assert_eq!(world.units().holders(self.1), Some(2));
                            let target = &mut world.units_mut().get_mut(self.1).unwrap().complex;
                            target.is_disabled = true;
                            target.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
                        }
                    };
                }
            }
        }
    }
    let mut world = crate::World::new();
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(1)),
        ..Default::default()
    })]);
    let start = CalamityStart {
        order: CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 7, target: CastTarget::Unit(1) },
        classes: world.calamity_classes.0.clone().unwrap(),
        cast: Some(ResolvedCast { caster: None, player: 7, target: Destination::Unit(key) }),
    };
    recorded_on("bomb protection", db.recording.clone(), |_| {
        let owner = Session(WorldStore::new(world), key);
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert!(matches!(cast.launch, Some(CastLaunch::Bomb(None))));
    });
}

#[test]
fn bomb_preserves_the_launch_point_across_reentrant_capture() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        effects::EffectPlace,
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
    };
    struct Session(WorldStore, crate::ids::UnitId, std::sync::Mutex<Vec<&'static str>>);
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                let event = match output {
                    Output::ObserveOrder(OrderObservation::Begin { .. }) => "begin",
                    Output::ObserveOrder(OrderObservation::StartPoint(at)) => {
                        assert_eq!(at.x, 7.);
                        {
                            let world = &mut *sim_world;
                            world.units_mut().get_mut(self.1).unwrap().rts.tile_xy.get_or_insert_default()[0] = 42
                        };
                        "point"
                    }
                    Output::Effect { request, .. } => {
                        assert!(matches!(request.place,EffectPlace::UnitToPoint{at,..} if at.x==7.));
                        "effect"
                    }
                    _ => continue,
                };
                self.2.lock().unwrap().push(event);
            }
        }
    }
    let mut world = crate::World::new();
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.complex_unit = Some(key);
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.hit_points = 10;
    unit.rts.tile_xy.get_or_insert_default()[0] = 7;
    let graphic = Some(
        world
            .shared
            .graphic_effects
            .fixture(ee_data::tables::EeDataGraphicEffectFields { kind: 0x14, ..Default::default() }, None),
    );
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(1)),
        effects: [graphic, None, None, None],
        ..Default::default()
    })]);
    let start = CalamityStart {
        order: CastOrder { class: CalamityId::new(0), caster: 1, player: 7, target: CastTarget::Unit(1) },
        classes: world.calamity_classes.0.clone().unwrap(),
        cast: Some(ResolvedCast { caster: Some(key), player: 7, target: Destination::Unit(key) }),
    };
    recorded_on("bomb point", db.recording.clone(), |_| {
        let owner = Session(WorldStore::new(world), key, Default::default());
        let (_, BoundCast::Prepared(cast)) = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CastBinding::New(&start).acquire(&owner, sim_world))
            .unwrap()
        else {
            panic!("expected a pending launch")
        };
        assert!(matches!(cast.launch, Some(CastLaunch::Bomb(Some(_)))));
        assert_eq!(*owner.2.lock().unwrap(), ["begin", "point", "effect"]);
    });
}

#[test]
fn bomb_mark_precedes_disable_and_the_effect_can_relink_the_target() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
        Unit,
    };
    struct Session {
        store: WorldStore,

        part: crate::ids::UnitId,
        next: crate::ids::UnitId,
        events: std::sync::Mutex<Vec<&'static str>>,
    }
    impl GameWorld for Session {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Session {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for record in batch {
                let (_, _, fields, links) = {
                    let w = &mut *sim_world;
                    w.active_casts.order(0).unwrap()
                };
                let event = match record {
                    Output::ObserveOrder(OrderObservation::BombMark) => {
                        assert!(fields.bool_place_holder1 && !fields.bool_place_holder2);
                        "mark"
                    }
                    Output::Effect { reserved: None, .. } => {
                        assert!(!fields.bool_place_holder2);
                        "placed"
                    }
                    Output::ObserveOrder(OrderObservation::BombDisable) => {
                        assert!(fields.bool_place_holder2);
                        "disable"
                    }
                    Output::Effect { reserved: Some(_), .. } => {
                        assert_eq!(links.effect_handle.value, 0);
                        {
                            let w = &mut *sim_world;
                            w.units_mut().get_mut(self.part).unwrap().unit.complex_unit = Some(self.next)
                        };
                        "reserved"
                    }
                    _ => continue,
                };
                self.events.lock().unwrap().push(event);
            }
        }
    }
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.terrain.create_flat_mesh(8, 8);
    world.install_map(map);
    let [first, next] = [(); 2].map(|_| {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.hit_points = 3;
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        world.units_mut().insert(unit, false).0
    });
    let mut unit = Box::new(Unit::new(false));
    unit.unit.complex_unit = Some(first);
    let (part, target) = world.units_mut().insert(unit, false);
    let graphic = Some(
        world
            .shared
            .graphic_effects
            .fixture(ee_data::tables::EeDataGraphicEffectFields { kind: 2, ..Default::default() }, None),
    );
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(1)),
        kind: Some(Calamity::kCalamityLogicBomb),
        effects: [None, graphic, graphic, None],
        lifetime: 100.,
        bomb_time2: 5,
        bomb_time3: 10,
        ..Default::default()
    };
    let mut head = Box::new(CalamityHead::empty());
    head.fields.time_alive = 12.;
    head.links.target_unit = Some(target);
    head.links.target_location = Ge3DPoint::new(4., 4., 0.);
    head.links.class = Some(CalamityClassHandle::fixture(1));
    let (handle, _) = world.active_casts.activate_order(head, &class);
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let owner = Session { store: WorldStore::new(world), part, next, events: Default::default() };
    recorded_on("bomb tick", db.recording.clone(), |_| {
        for _ in 0..2 {
            let completed = (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| CalamityTick::begin(&db, 12.).update_units(&owner, sim_world))
                .unwrap();
            assert_eq!(completed.handle, handle);
            assert_eq!(completed.kind, Calamity::kCalamityLogicBomb);
            assert_eq!(completed.result, 0);
            assert!(completed.capture);
            assert_eq!(completed.before + 12., completed.fields.time_alive);
            assert_eq!(completed.lifetime, 100.);
        }
    });
    assert_eq!(*owner.events.lock().unwrap(), ["mark", "placed", "disable", "reserved"]);
    assert_eq!(owner.store.inspect(|w| w.active_casts.order(0).unwrap()).3.effect_handle.value, 1);
    owner.store.inspect(|w| {
        assert!(!w.units().get(first).unwrap().complex.is_disabled);
        assert!(w.units().get(next).unwrap().complex.is_disabled);
    });
}

#[test]
fn quiet_bombs_and_warps_share_the_tick_edit_until_the_next_sound() {
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let target = world.units_mut().get_mut(id).unwrap();
    target.unit.hit_points = 10;
    target.unit.complex_unit = Some(id);
    let db = world.shared.environment.calamities.clone();
    let bomb = ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(10)),
        bomb_time2: 40,
        bomb_time3: 50,
        lifetime: 100.,
        ..Default::default()
    };
    let warp = ClassSnapshot {
        kind: Some(Calamity::kCalamityTimeWarp),
        handle: Some(CalamityClassHandle::fixture(11)),
        warp_depart_time: 30,
        warp_away_time: 40,
        lifetime: 100.,
        ..Default::default()
    };
    let audible = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(12)),
        sounds: [Some(crate::ids::SoundObjectHandle::fixture(9)), None],
        ..bomb
    };
    world.calamity_classes.replace_classes(vec![Some(bomb), Some(warp), Some(audible)]);
    for class in [bomb, warp, bomb, audible] {
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = class.handle;
        head.links.target_unit = Some(unit);
        world.active_casts.activate_order(head, &class);
    }
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let mut tick = CalamityTick::begin(&db, 10.);
    assert!((&owner as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick.update_units(&owner, sim_world))
        .is_none());
    // The first edit reaches and ages the audible cast before delivery.
    // The second resumes its target check without a separate list lookup.
    assert_eq!(tick.slot, 4);
    assert_eq!(owner.0.lock().unwrap().1, 1);
    assert_eq!(
        (&owner as &dyn GameWorld).inspect(|w| [0, 1, 2, 3].map(|i| w.active_casts.order(i).unwrap().2.time_alive)),
        [10.; 4]
    );
}

#[test]
fn missing_plague_helper_advances_in_one_edit_but_capture_sees_the_old_age() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
    };
    struct Probe(WorldStore, std::sync::Mutex<Vec<f32>>);
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for record in batch {
                if let Output::ObserveOrder(OrderObservation::HelperUpdate { id, present }) = record {
                    assert_eq!((id, present), (9, false));
                    let age = {
                        let w = &mut *sim_world;
                        {
                            assert!(w.contagions.helper(id).is_none());
                            w.active_casts.order(0).unwrap().2.time_alive
                        }
                    };
                    self.1.lock().unwrap().push(age);
                }
            }
        }
    }
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityPlague),
        handle: Some(CalamityClassHandle::fixture(3)),
        lifetime: 100.,
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = Some(CalamityClassHandle::fixture(3));
    head.fields.int_place_holder1 = -1;
    let (handle, _) = world.active_casts.activate_order(head, &class);
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    for (id, age, edits) in [(-1, 10., 1), (9, 20., 2)] {
        owner.0.lock().unwrap().0.active_casts.edit_order(0, handle, |head| head.fields.int_place_holder1 = id);
        let completed = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 10.).update_units(&owner, sim_world))
            .unwrap();
        assert_eq!(completed.fields.time_alive, age);
        assert_eq!(owner.0.lock().unwrap().1, edits);
    }
    let probe = Probe(WorldStore::new(owner.0.into_inner().unwrap().0), Default::default());
    recorded_on("missing plague helper", db.recording.clone(), |_| {
        let completed = (&probe as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 10.).update_units(&probe, sim_world))
            .unwrap();
        assert_eq!(completed.fields.time_alive, 30.);
    });
    assert_eq!(*probe.1.lock().unwrap(), [20.]);
    assert_eq!(probe.0.inspect(|w| w.active_casts.order(0).unwrap()).2.time_alive, 30.);
}

#[test]
fn releasing_a_prefix_preserves_casts_appended_during_teardown() {
    let mut casts = ActiveCasts::default();
    let first = activate_fixture(&mut casts, Calamity::kCalamityHurricane, 11);
    let second = activate_fixture(&mut casts, Calamity::kCalamityVolcano, 12);
    let mut classes = CalamityClasses::default();
    let mut single = ReleaseScope::Keep(0);
    let mut links = single.begin(&casts).unwrap();
    assert_eq!(links.links, 0..1);
    assert!(links.next_stop(&casts, true).is_none());
    single.finish(&classes, &mut casts);
    let class = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(14)),
        kind: Some(Calamity::kCalamityTimeWarp),
        ..Default::default()
    };
    classes.replace_classes(vec![Some(class)]);
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = Some(CalamityClassHandle::fixture(14));
    let mut restored = RepairedCasts(vec![None, Some(casts.issue(head))]);
    let next = restored.handles()[1].unwrap();
    let mut replace = ReleaseScope::Replace { count: 0, restored: Some(&mut restored) };
    let mut pass = replace.begin(&casts).unwrap();
    assert!(matches!(pass.next_stop(&casts,true),
        Some(StopEvent::Dispatch { slot: 0, snapshot: (h, ..), observe: true }) if h == first));
    let nested = activate_fixture(&mut casts, Calamity::kCalamityLogicBomb, 13);
    assert_eq!(casts.active_handles(), [first, second, nested]);
    assert!(matches!(pass.next_stop(&casts,false),
        Some(StopEvent::Dispatch { slot: 1, snapshot: (h, ..), observe: false }) if h == second));
    assert!(pass.next_stop(&casts, true).is_none());
    assert_eq!(pass.links, 0..2);
    replace.finish(&classes, &mut casts);
    assert_eq!(casts.active_handles(), [nested, next]);
    assert_eq!(restored.handles(), [None, None]);

    ReleaseScope::Retire { slot: 0, handle: nested }.finish(&classes, &mut casts);
    assert_eq!(casts.active_handles(), [next]);
}

#[test]
fn cloak_release_keeps_the_flag_through_sound_and_clears_it_before_stopped() {
    use crate::tech::calamity_cloak::Callback;
    let mut world = crate::World::new();
    let (key, caster) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let cloak = activate_fixture(&mut world.active_casts, Calamity::kCalamityCloaking, 1);
    world.active_casts.edit_order(0, cloak, |head| head.links.caster_unit = Some(caster));
    let other = activate_fixture(&mut world.active_casts, Calamity::kCalamityTeleport, 2);
    let mut pass = ReleaseScope::Replace { count: 0, restored: None }.begin(&world.active_casts).unwrap();
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Observe(h)) if h == cloak));
    world.units_mut().get_mut(key).unwrap().complex.cloaked = 1;
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Cloak(Callback::Sound(h))) if h == cloak));
    assert_eq!(world.units().get(key).unwrap().complex.cloaked, 1);
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Stopped(h)) if h == cloak));
    assert_eq!(world.units().get(key).unwrap().complex.cloaked, 0);
    assert!(
        matches!(pass.advance_stop(&mut world, false),Some(StopEvent::Dispatch {snapshot: (h, ..), ..}) if h == other)
    );
    assert_eq!(pass.links, 0..2);
}

#[test]
fn stopping_resamples_live_spells_once_and_skips_unobserved_special_orders() {
    let mut casts = ActiveCasts::default();
    activate_fixture(&mut casts, Calamity::kCalamitySpecialAttack, 1);
    let spell = activate_fixture(&mut casts, Calamity::kCalamityPlague, 2);
    let mut quiet = ReleaseScope::Replace { count: 0, restored: None }.begin(&casts).unwrap();
    assert!(matches!(quiet.next_stop(&casts, false), Some(StopEvent::Dispatch { slot: 1, observe: false, .. })));
    assert_eq!(quiet.links, 0..2);
    let mut pass = ReleaseScope::Retire { slot: 1, handle: spell }.begin(&casts).unwrap();
    assert!(matches!(pass.next_stop(&casts, true), Some(StopEvent::Observe(h)) if h == spell));
    casts.edit_order(1, spell, |head| head.fields.time_alive = 500.);
    let Some(StopEvent::Dispatch { slot, snapshot, observe: false }) = pass.next_stop(&casts, true) else {
        panic!("a single Stopping observation must precede the live spell read");
    };
    assert_eq!(slot, 1);
    assert_eq!(snapshot.2.time_alive, 0.);
    assert_eq!(casts.order(slot).unwrap().2.time_alive, 500.);
    assert!(pass.next_stop(&casts, true).is_none());
    assert_eq!(pass.links, 1..2);
}

#[test]
fn quiet_timers_share_one_edit_including_the_first_morale_increment() {
    let mut world = crate::World::new();
    let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.hit_points = 1;
    unit.unit.complex_unit = Some(key);
    let db = world.shared.environment.calamities.clone();
    let kinds = [
        Calamity::kCalamityCloaking,
        Calamity::kCalamityTeleport,
        Calamity::kCalamityMorale,
        Calamity::kCalamityLineOfSight,
        Calamity::kCalamityDropObject,
    ];
    let mut classes = Vec::new();
    for kind in kinds {
        let class = ClassSnapshot {
            kind: Some(kind),
            handle: CalamityClassHandle::from_u64(classes.len() as u64 + 1),
            teleport_hold_time: 30,
            morale_delay: 10,
            positive: true,
            lifetime: 100.,
            ..Default::default()
        };
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = class.handle;
        head.links.target_unit = Some(handle);
        head.links.caster_unit = Some(handle);
        world.active_casts.activate_order(head, &class);
        classes.push(Some(class));
    }
    world.calamity_classes.replace_classes(classes);
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    for interval in 1..=2 {
        let mut tick = CalamityTick::begin(&db, 10.);
        assert!((&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| tick.update_units(&owner, sim_world))
            .is_none());
        assert_eq!(tick.slot, kinds.len());
        let state = owner.0.lock().unwrap();
        assert_eq!(state.1, interval);
        assert_eq!(state.0.units().get(key).unwrap().complex.positive_morale, 1);
        for slot in 0..kinds.len() {
            let fields = state.0.active_casts.order(slot).unwrap().2;
            assert_eq!(fields.time_alive, interval as f32 * 10.);
            assert_eq!(fields.bool_place_holder1, slot == 2);
        }
    }
}

#[test]
fn jump_capture_can_kill_the_caster_after_hold_without_repeating_either_action() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::{
        game_hooks::{Access, LocalHost, WorldStore},
        outputs::Output,
    };
    struct Probe(WorldStore);
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for record in batch {
                if let Output::ObserveOrder(OrderObservation::TeleportJump) = record {
                    {
                        let w = &mut *sim_world;
                        {
                            let (_, _, fields, links) = w.active_casts.order(0).unwrap();
                            assert!(fields.bool_place_holder1 && !fields.bool_place_holder2);
                            w.units_mut().get_by_handle_mut(links.caster_unit).unwrap().unit.hit_points = 0;
                        }
                    };
                }
            }
        }
    }
    let mut world = crate::World::new();
    let (_, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    world.units_mut().get_by_handle_mut(handle).unwrap().unit.hit_points = 1;
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityTeleport),
        handle: Some(CalamityClassHandle::fixture(19)),
        lifetime: 10.,
        teleport_hold_time: 3,
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = class.handle;
    head.links.caster_unit = Some(handle);
    world.active_casts.activate_order(head, &class);
    let owner = Probe(WorldStore::new(world));
    recorded_on("teleport jump", db.recording.clone(), |_| {
        let first = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 7.).update_units(&owner, sim_world))
            .unwrap();
        assert_eq!(first.result, 0);
        assert!(first.fields.bool_place_holder1 && first.fields.bool_place_holder2);
        let next = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| CalamityTick::begin(&db, 1.).update_units(&owner, sim_world))
            .unwrap();
        assert_eq!(next.result, 7);
    });
}

#[test]
fn quiet_sweep_hands_off_the_original_disaster_before_any_later_spell() {
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let sight = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(12)),
        kind: Some(Calamity::kCalamityLineOfSight),
        lifetime: 100.,
        ..Default::default()
    };
    let storm = ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(13)),
        kind: Some(Calamity::kCalamityHurricane),
        ..sight
    };
    world.calamity_classes.replace_classes(vec![Some(sight), Some(storm)]);
    let [_, expected, _] = [sight, storm, sight].map(|class| {
        let mut head = Box::new(CalamityHead::empty());
        head.links.class = class.handle;
        world.active_casts.activate_order(head, &class).0
    });
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let mut tick = CalamityTick::begin(&db, 3.);
    let Some(unit_tick::Next::Outside((handle, kind, fields, _))) =
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| tick.sweep(&owner, sim_world))
    else {
        panic!("expected the hurricane before the second sight cast");
    };
    assert_eq!((tick.slot, handle, kind, fields.time_alive), (1, expected, Calamity::kCalamityHurricane, 0.));
    let state = owner.0.lock().unwrap();
    assert_eq!(state.1, 1);
    assert_eq!([0, 1, 2].map(|i| state.0.active_casts.order(i).unwrap().2.time_alive), [3., 0., 0.]);
}

#[test]
fn morale_without_a_reserved_effect_releases_its_counter_and_link_in_one_edit() {
    use crate::tech::calamity_orders::EffectEnd;
    let mut world = crate::World::new();
    let (id, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let unit = world.units_mut().get_mut(id).unwrap();
    unit.unit.complex_unit = Some(id);
    unit.complex.positive_morale = 1;
    let handle = activate_fixture(&mut world.active_casts, Calamity::kCalamityMorale, 1);
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        EffectEnd::Morale { target, positive: true, applied: true, effect: 0 }
            .retire(Some((0, handle)))
            .finish(&owner, false, sim_world)
    });
    let (world, edits) = owner.0.into_inner().unwrap();
    assert_eq!(edits, 1);
    assert_eq!(world.units().get(id).unwrap().complex.positive_morale, 0);
    assert_eq!(world.active_casts.order(0).unwrap().3.effect_handle.value, 0);
}

#[test]
fn captured_quiet_cast_registers_only_after_started() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::game_hooks::{Access, LocalHost, WorldStore};
    use crate::world::outputs::Output;
    struct Probe(WorldStore, std::sync::Mutex<Vec<OrderObservation>>);
    impl GameWorld for Probe {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.0
        }
        fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
            for output in batch {
                if let Output::ObserveOrder(event) = output {
                    let active = {
                        let w = &mut *sim_world;
                        w.active_casts.active_handle(0)
                    };
                    if let OrderObservation::Saved { handle, .. } = &event {
                        assert_eq!(active, Some(*handle));
                    } else {
                        assert_eq!(active, None);
                    }
                    self.1.lock().unwrap().push(event);
                }
            }
        }
    }
    for kind in [Calamity::kCalamityMorale, Calamity::kCalamityDropObject] {
        let mut world = crate::World::new();
        let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let db = world.shared.environment.calamities.clone();
        world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
            kind: Some(kind),
            handle: Some(CalamityClassHandle::fixture(1)),
            ..Default::default()
        })]);
        let start = CalamityStart {
            order: CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 7, target: CastTarget::Unit(1) },
            classes: world.calamity_classes.0.clone().unwrap(),
            cast: Some(ResolvedCast { caster: None, player: 7, target: Destination::Unit(key) }),
        };
        let owner = Probe(WorldStore::new(world), Default::default());
        recorded_on("quiet start", db.recording.clone(), |_| {
            let admission = CastAdmission { accepted: true, pending: Some(start) };
            assert!((&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| admission.finish(&owner, sim_world)));
        });
        let handle = owner.0.inspect(|w| w.active_casts.active_handle(0).unwrap());
        assert_eq!(
            *owner.1.lock().unwrap(),
            [
                OrderObservation::Begin { handle },
                OrderObservation::Started { handle, started: true },
                OrderObservation::Saved { handle, slot: 0 }
            ]
        );
    }
}

#[test]
fn failed_bomb_returns_both_holders_in_one_edit_without_registering_a_slot() {
    let mut world = crate::World::new();
    let (key, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.unit.complex_unit = Some(key);
    unit.complex.is_disabled = true;
    unit.complex.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        kind: Some(Calamity::kCalamityLogicBomb),
        handle: Some(CalamityClassHandle::fixture(1)),
        ..Default::default()
    })]);
    let start = CalamityStart {
        order: CastOrder { class: CalamityId::new(0), caster: 1, player: 7, target: CastTarget::Unit(1) },
        classes: world.calamity_classes.0.clone().unwrap(),
        cast: Some(ResolvedCast { caster: Some(key), player: 7, target: Destination::Unit(key) }),
    };
    let owner = CountEdits(std::sync::Mutex::new((world, 0)));
    let admission = CastAdmission { accepted: true, pending: Some(start) };
    assert!(
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| admission.finish(&owner, sim_world))
    );
    let (world, edits) = owner.0.into_inner().unwrap();
    assert_eq!(edits, 1);
    assert_eq!(world.units().holders(key), Some(1));
    assert_eq!(world.active_casts.active_count(), 0);
}

#[test]
fn the_first_cast_edit_resets_viewers_once_even_on_an_empty_tick() {
    use crate::ids::PlayerId;
    use crate::world::game_hooks::WorldStore;
    let mut world = crate::World::new();
    let nature = PlayerId::new(0).unwrap();
    let last = PlayerId::new(16).unwrap();
    for id in [nature, last] {
        let mut player = Box::new(crate::world::Player::new());
        player.fields.earthquake_shaken = true;
        world.set_player(id, player);
    }
    let db = world.shared.environment.calamities.clone();
    let store = WorldStore::new(world);
    let mut tick = CalamityTick::begin(&db, 1.);
    assert!((&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick.sweep(&store, sim_world))
        .is_none());
    store.update(|world| {
        assert!(world.player(nature).unwrap().fields.earthquake_shaken);
        assert!(!world.player(last).unwrap().fields.earthquake_shaken);
        world.player_mut(last).unwrap().fields.earthquake_shaken = true;
    });
    assert!((&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| tick.sweep(&store, sim_world))
        .is_none());
    assert!(store.inspect(|world| world.player(last).unwrap().fields.earthquake_shaken));
    assert!((&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| CalamityTick::begin(&db, 1.).sweep(&store, sim_world))
        .is_none());
    assert!(!store.inspect(|world| world.player(last).unwrap().fields.earthquake_shaken));
}

#[test]
fn warp_stop_uses_post_observation_complex_and_commits_dead_target_immediately() {
    use crate::tech::calamity_warp;
    use crate::world::{game_hooks::TestOwner, Unit};
    let owner = TestOwner::default();
    let mut world = crate::World::new();
    let db = world.shared.environment.calamities.clone();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityTimeWarp),
        handle: Some(CalamityClassHandle::fixture(1)),
        ..Default::default()
    };
    let handle = activate_fixture(&mut world.active_casts, Calamity::kCalamityTimeWarp, 1);
    let (part, target) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let [(old, _), (new, live)] = [0, 1].map(|_| {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.hit_points = 10;
        unit.complex.is_tinted = true;
        world.units_mut().insert(unit, false)
    });
    world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(old);
    world.active_casts.edit_order(0, handle, |head| head.links.target_unit = Some(target));
    let mut pass = ReleaseScope::Retire { slot: 0, handle }.begin(&world.active_casts).unwrap();
    assert!(matches!(pass.advance_stop(&mut world,true),Some(StopEvent::Observe(h)) if h==handle));
    world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(new);
    assert!(matches!(pass.advance_stop(&mut world, true), Some(StopEvent::Dispatch { observe: false, .. })));
    let mut step = db.unit_spell_in(&world, &owner, &class, 0);
    assert_eq!(calamity_warp::prepare_stop(&mut world, &mut step), Some(live));
    assert!(world.units().get(old).unwrap().complex.is_tinted);
    assert!(!world.units().get(new).unwrap().complex.is_tinted);
    world.units_mut().get_mut(new).unwrap().unit.hit_points = 0;
    assert_eq!(calamity_warp::prepare_stop(&mut world, &mut step), None);
    assert_eq!(world.active_casts.order(0).unwrap().2.int_place_holder2, -1);
}

/// The live checksum counts the id: a loaded storm must not name the unit the running one does not name.
#[test]
fn a_loaded_storm_names_no_target_and_a_loaded_cast_at_a_unit_does() {
    use crate::world::{Player, Unit};
    for (kind, named) in [
        (Calamity::kCalamityHurricane, false),
        (Calamity::kCalamityVolcano, false),
        (Calamity::kCalamityTimeWarp, true),
    ] {
        let mut w = crate::World::new();
        let seat = crate::ids::PlayerId::new(1).unwrap();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(seat);
        unit.rts.unit_id = 0x0100_0001;
        let (key, handle) = w.units_mut().insert(unit, false);
        let mut player = Box::new(Player::new());
        player.buckets[1].first = Some(handle);
        player.buckets[1].count = 1;
        w.set_player(seat, player);
        let class =
            ClassSnapshot { kind: Some(kind), handle: Some(CalamityClassHandle::fixture(17)), ..Default::default() };
        let mut head = Box::new(CalamityHead::empty());
        head.fields.has_target_unit = true;
        head.fields.target_unit_id = 0x0100_0001;
        let targeting = CastTargeting { target: TargetBinding::Saved, class: &class, missing_caster: false, head };
        let cast = targeting.bind_target(&mut w);
        assert!(!cast.missing_link);
        let head = w.active_casts.head(cast.handle);
        assert_eq!((head.links.target_unit, w.units().holders(key)), (Some(handle), Some(2)));
        assert_eq!(
            (head.fields.has_target_unit, head.fields.target_unit_id),
            (true, if named { 0x0100_0001 } else { u32::MAX })
        );
    }
}

/// A storm goes on after its caster has died, so a load must not end it.
#[test]
fn a_loaded_cast_keeps_its_dead_caster_from_the_saves_ghosts() {
    use crate::ids::{ClassId, PlayerId};
    use crate::units::world_save::{install_ghost_records, take_ghost_references, EeUnitsWorldGhost};
    use crate::world::{view_tests::FakeWorld, Player, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let seat = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let mut unit_class = UnitClass::new();
    unit_class.fields.unit_type = ClassId::new(3);
    unit_class.fields.is_complex = 1;
    world.unit_classes_mut().insert(ClassId::new(3), unit_class);
    player.objects.upgrades.resize(4, None);
    player.objects.upgrades[3] = Some(world.register_upgrade(UnitClassUpgrade::new(Some(ClassId::new(3)))));
    let mut header = FakeWorld::default();
    header.rts.num_players = 2;
    header.rts.players[1] = Some(world.name_player(&mut player));
    world.set_player(seat, player);
    header.publish_in(&mut world);
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityConscription),
        handle: Some(CalamityClassHandle::fixture(27)),
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let saved = || {
        let mut head = CalamityHead::empty();
        head.links.class = Some(CalamityClassHandle::fixture(27));
        head.fields.originating_unit_id = 0x0100_0008;
        vec![Some(head)]
    };
    let owner = CountEdits(std::sync::Mutex::new((crate::World::new(), 0)));
    // Without a record of the unit the cast is dropped, as in saves from before.
    assert!(RepairedCasts::repair(&owner, saved(), &mut world).0[0].is_none());
    let dead = EeUnitsWorldGhost {
        id: 0x0100_0008,
        unit_type: Some(ClassId::new(3)),
        player: 1,
        is_complex: true,
        is_built: true,
        hit_points: -5,
        resource_type: u32::MAX,
        ..Default::default()
    };
    install_ghost_records(&mut world, vec![dead]);
    let repaired = RepairedCasts::repair(&owner, saved(), &mut world);
    let caster = repaired.0[0].as_ref().expect("the cast goes on").head.links.caster_unit;
    let key = world.units().id_of_handle(caster).unwrap();
    let unit = world.units().get(key).unwrap();
    assert_eq!((unit.rts.unit_id, unit.unit.hit_points, unit.rts.is_valid), (0x0100_0008, -5, false));
    // The load's own reference goes at the first tick, the cast's stays.
    assert_eq!(world.units().holders(key), Some(2));
    assert_eq!(take_ghost_references(&mut world).into_iter().map(Some).collect::<Vec<_>>(), [caster]);
}
