//! Exercise production spell payment and effects without a connected output sink.
use ee_data::known;
use ee_sim::game_ids::EECalamityEnum as Calamity;
use ee_sim::ids::{AreaEffectId, CalamityClassHandle, CalamityId, ClassId, PlayerId, UnitId};
use ee_sim::records::{EeRtsWorldFields, EeWorldFields};
use ee_sim::save_versions::SaveVersion;
use ee_sim::tech::calamity_class::{ClassKey, ClassSnapshot, EeCalamityClassFields};
use ee_sim::tech::calamity_record::{CalamityTick, CastOrder, CastTarget, RepairedCasts};
use ee_sim::tech_consts::EEAreaEffectKind;
use ee_sim::units::kinds::ObjectKind;
use ee_sim::world::game_hooks::{GameSession, WorldStore};
use ee_sim::world::view::PublishedWorld;
use ee_sim::world::{Player, Unit, UnitClass};
use ee_sim::World;

const EARTHQUAKE: Calamity = Calamity::kCalamityEarthquake;
const HURRICANE: Calamity = Calamity::kCalamityHurricane;
const PLAGUE: Calamity = Calamity::kCalamityPlague;
const VOLCANO: Calamity = Calamity::kCalamityVolcano;
const FIRE: Calamity = Calamity::kCalamityFire;
const MORALE: Calamity = Calamity::kCalamityMorale;
const TIME_WARP: Calamity = Calamity::kCalamityTimeWarp;
const TELEPORT: Calamity = Calamity::kCalamityTeleport;
const CONSCRIPTION: Calamity = Calamity::kCalamityConscription;
const LOGIC_BOMB: Calamity = Calamity::kCalamityLogicBomb;
const DROP_OBJECT: Calamity = Calamity::kCalamityDropObject;
const CLOAKING: Calamity = Calamity::kCalamityCloaking;
const METEOR_STORM: Calamity = Calamity::kCalamityMeteorStorm;
const LINE_OF_SIGHT: Calamity = Calamity::kCalamityLineOfSight;
const CASTER: u32 = 0x0100_0001;
const TARGET: u32 = 0x0100_0002;
const PART: u32 = 0x0100_0003;
const PRICE: i32 = 15;

#[derive(Default)]
struct Header {
    spells: Vec<EeCalamityClassFields>,
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    options: ee_sim::app::options_fields::EeAppOptionsFields,
    lobby: ee_sim::app::options_fields::EeAppOptionsFields,
}

struct Session {
    store: WorldStore,
    ids: [UnitId; 3],
    _header: Box<Header>,
}

impl Session {
    fn new(stock: i32, living: bool) -> Self {
        Self::with_class(stock, living, CONSCRIPTION)
    }

    fn with_class(stock: i32, living: bool, kind: Calamity) -> Self {
        Self::class_fixture(0, stock, living, kind, true)
    }

    /// Two worlds number their records alike, so the second of two leaves out the first serials: a handle of one is then
    /// foreign to the other.
    fn class_fixture(serial: u32, stock: i32, living: bool, kind: Calamity, publish: bool) -> Self {
        let mut world = World::new();
        world.skip_handles(serial);
        let seat = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.player_id = PlayerId::new(1).unwrap();
        player.saved.resource_caps[3] = stock;

        let tech = world.tech_mut();
        let global = tech.global_tree();
        tech.grow_epochs(global, 1);
        let tree = tech.new_tree();
        tech.initialize_tree(tree);
        let epoch = tech.prepare_epoch(tree, 0);
        let spell = tech.prepare_node(epoch);
        let data = &mut tech.node_data_mut(spell).unwrap().fields;
        data.id = known::tech::CONSCRIPTION_SPELL;
        data.costs[3] = PRICE;
        tech.index_database_node(epoch, 0, spell);
        player.objects.technologies = Some(tree);

        let class_id = ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.unit_type = ClassId::new(91);
        class.fields.is_deletable = matches!(kind, FIRE | PLAGUE);
        world.unit_classes_mut().insert(class_id, class);
        let ids = [CASTER, TARGET, PART].map(|id| {
            let mut unit = Box::new(Unit::new(id != PART));
            unit.rts.player = Some(seat);
            unit.rts.unit_id = id;
            unit.rts.object_kind = if id == PART { ObjectKind::Unit } else { ObjectKind::ComplexUnit };
            unit.rts.is_valid = true;
            unit.unit.unit_class = Some(class_id);
            // Give the part the opposite health so checking it instead of its parent fails.
            unit.unit.hit_points = match id {
                TARGET => i32::from(living),
                PART => i32::from(!living),
                _ => 100,
            };
            unit.unit.resource_amount = 73;
            unit.complex.current_research = None;
            unit.complex.production_time = 123;
            let (key, handle) = world.units_mut().insert(unit, false);
            let bucket = &mut player.buckets[(id & 127) as usize];
            bucket.first = Some(handle);
            bucket.count = 1;
            key
        });
        let [caster, target, part] = ids;
        for (id, parent) in [(caster, caster), (target, target), (part, target)] {
            world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(parent);
        }
        let mut header = Box::<Header>::default();
        let mut spell = EeCalamityClassFields { class_enum: Some(kind), ..Default::default() };
        if matches!(kind, FIRE | PLAGUE) {
            spell.class_flags = ee_sim::tech::calamity_class::class_flags(kind);
            spell.spread_time = 1000;
            spell.life_time = 10.;
            let victim = world.units_mut().get_mut(target).unwrap();
            victim.complex.is_deletable = true;
            victim.complex.calamity_flags = 0x80;
            if kind == FIRE {
                // A transported unit still burns and holds its effect, but skips direct combat damage.
                victim.complex.previous_part = Some(caster);
            }
        }
        if matches!(kind, EARTHQUAKE | HURRICANE | VOLCANO | METEOR_STORM) {
            let mut map = Self::sight_map();
            // The diamond must contain every corner of the volcano footprint.
            map.terrain.create_flat_mesh(7, 7);
            header.rts.map = Some(world.install_map(map));
            spell.unit_class_index = Some(ClassId::new(99)); // Absent unless the fixture installs a disaster class.
            spell.life_time = 10.;
            spell.tick_time = 5000;
            spell.radius = 2.;
            match kind {
                EARTHQUAKE => {
                    use ee_data::tables::{EeDataGameVariantFields, SimulationData};
                    let mut data = SimulationData::default();
                    data.variants.push(EeDataGameVariantFields { earthquake_damage_factor: 1., ..Default::default() });
                    world.install_data(std::sync::Arc::new(data));
                    let source = &mut world.units_mut().get_mut(caster).unwrap().physical_model.location;
                    source.m[0][3] = 3.5;
                    source.m[1][3] = 3.5;
                    spell.source_speed = 5.;
                    spell.speed = 2.;
                    spell.duration = 1.;
                    spell.shake_interval = 10.;
                    spell.crack_count = 2;
                }
                HURRICANE => {
                    spell.start_size = 2.;
                    spell.storm_delay = 5;
                }
                VOLCANO => spell.volcano_delay = 10,
                METEOR_STORM => {
                    spell.life_time = 300.;
                    spell.minimum_interval = 50.;
                    spell.maximum_interval = 50.;
                }
                _ => unreachable!(),
            }
        }
        if kind == LINE_OF_SIGHT {
            spell.life_time = 10.;
            spell.sight_bonus = 3.;
            player.rts.save_vis_map = true;
            header.rts.map = Some(world.install_map(Self::sight_map()));
        }
        if matches!(kind, TELEPORT | TIME_WARP) {
            use ee_sim::world::group::{Group, GroupKind};

            // Taking a unit off the map deselects it from both live groups.
            let owner = world.name_player(&mut player);
            let mut selection = || {
                let group = Group { player: Some(owner), kind: GroupKind::Selected, ..Default::default() };
                Some(world.groups_mut().alloc(group))
            };
            player.objects.active_group = selection();
            player.objects.selected_group = selection();
            player.group_lists = Some(Default::default());
            player.lists = Some(Box::default());
            header.rts.map = Some(world.install_map(Self::sight_map()));
        }
        if kind == TIME_WARP {
            spell.life_time = 14.;
            spell.depart_time = 2;
            spell.away_time = 5;
        }
        if kind == TELEPORT {
            spell.life_time = 10.;
            spell.hold_time = 3;
            spell.damage_share = 0.5;
            spell.placement_range = 0;
        }
        if matches!(kind, DROP_OBJECT | TELEPORT | FIRE | HURRICANE | VOLCANO | EARTHQUAKE) {
            let graphic_kind = if kind == FIRE { 0x3e } else { 0x30 };
            let effects = &world.shared.graphic_effects;
            effects.replace(vec![Some(ee_sim::world::graphic_effects::EffectRow {
                fields: ee_data::tables::EeDataGraphicEffectFields { kind: graphic_kind, ..Default::default() },
                object: None,
                linked: [0; 3],
            })]);
            if kind == FIRE {
                spell.graphic_effect2 = effects.id(0);
            } else {
                spell.graphic_effect1 = effects.id(0);
            }
        }
        if kind == DROP_OBJECT {
            spell.life_time = 10.;
            spell.unit_class_index = Some(ClassId::new(1));
        }
        if kind == CLOAKING {
            spell.life_time = 10.;
        }
        if kind == LOGIC_BOMB {
            spell.effect_time2 = 2;
            spell.effect_time3 = 5;
            spell.life_time = 9.;
        }
        if kind == MORALE {
            header.spells = vec![
                EeCalamityClassFields { positive: true, effect_duration: 3, life_time: 10., ..spell },
                EeCalamityClassFields { positive: false, effect_duration: 2, life_time: 6., ..spell },
                EeCalamityClassFields { positive: true, effect_duration: 3, life_time: 2., ..spell },
            ];
        } else {
            header.spells.push(spell);
        }
        header.rts.num_players = 2;
        header.rts.players[1] = Some(world.name_player(&mut player));
        if publish {
            let publication = PublishedWorld::standalone(header.rts, header.fields, header.options, header.lobby);
            GameSession::publish(&mut world, publication);
        } else {
            world.set_standalone_rate(20, 1.);
        }
        world.set_player(seat, player);
        let first = u64::from(serial) + 1;
        let classes = (first..)
            .zip(header.spells.iter())
            .map(|(handle, row)| Some(ClassSnapshot::read(CalamityClassHandle::from_u64(handle), row)));
        world.calamity_classes.replace_classes(classes.collect());
        Self { store: WorldStore::new(world), ids, _header: header }
    }

    fn issue(&self, target: u32, expected: bool) {
        self.issue_class(CalamityId::new(0), target, expected);
    }

    fn issue_class(&self, class: CalamityId, target: u32, expected: bool) {
        let order = CastOrder { class, caster: CASTER, player: 1, target: CastTarget::Unit(target) };
        let admission = self.store.update(|world| order.issue(world));
        assert_eq!(admission.accepted(), expected);
        assert_eq!(self.store.update(|sim_world| admission.finish(&self.store, sim_world)), expected);
    }

    fn check(&self, stock: i32, paid: bool, holders: [u32; 3]) {
        self.store.inspect(|world| {
            let player = world.player(PlayerId::new(1).unwrap()).unwrap();
            assert_eq!(player.saved.resource_caps[3], stock);
            assert_eq!(self.ids.map(|id| world.units().holders(id).unwrap()), holders);
            let [caster, target, part] = self.ids.map(|id| world.units().get(id).unwrap());
            assert_eq!(caster.unit.resource_amount, 73);
            assert_eq!(part.unit.resource_amount, 73);
            assert_eq!(target.unit.resource_amount, if paid { 0 } else { 73 });
            assert_eq!(target.complex.production_time, if paid { 0 } else { 123 });
        });
    }
}

#[test]
fn conscription_charges_once_and_applies_to_the_living_parent_without_delivery() {
    for (target, stock, living, paid) in [
        (TARGET, PRICE, true, true),
        (PART, PRICE + 2, true, true),
        (PART, PRICE - 1, true, false),
        (PART, PRICE, false, false),
        (TARGET, PRICE, false, false),
    ] {
        let session = Session::new(stock, living);
        let db = session.store.shared().environment.calamities.clone();
        session.issue(target, true);
        let remaining = if paid { stock - PRICE } else { stock };
        assert!(session.store.inspect(|w| w.active_casts.is_active(CONSCRIPTION)));
        session.check(remaining, paid, if target == PART { [2, 1, 2] } else { [2, 2, 1] });

        let mut tick = CalamityTick::begin(&db, 16.);
        session.store.update(|sim_world| tick.advance(&session.store, sim_world));
        assert_eq!(session.store.inspect(|w| w.active_casts.active_count()), 0);
        session.check(remaining, paid, [1; 3]);
    }
}

#[test]
fn rejected_and_pending_orders_are_local_to_the_issuing_session() {
    let first = Session::new(PRICE, true);
    let second = Session::new(PRICE, true);
    let db = first.store.shared().environment.calamities.clone();
    first.issue(0x0100_0004, false);
    assert_eq!(first.store.inspect(|w| w.active_casts.active_count()), 0);
    first.check(PRICE, false, [1; 3]);

    first.issue(TARGET, true);
    first.issue(PART, true);
    second.issue(PART, true);
    assert_eq!(first.store.inspect(|w| w.active_casts.active_count()), 2);
    first.check(0, true, [3, 2, 2]);
    first.store.update(|sim_world| db.destroy_orders(&first.store, sim_world));
    assert_eq!(first.store.inspect(|w| w.active_casts.active_count()), 0);
    first.check(0, true, [1; 3]);
    second.check(0, true, [2, 1, 2]);
    second
        .store
        .update(|sim_world| second.store.shared().environment.calamities.destroy_orders(&second.store, sim_world));
    second.check(0, true, [1; 3]);
}

fn restore_cast(session: &Session, class: CalamityId, age: f32, flags: [bool; 2]) {
    use ee_sim::tech::calamity_class::{target_kind, ClassKey, TargetKind};
    use ee_sim::world::heads::CalamityHead;

    let db = session.store.shared().environment.calamities.clone();
    let class = session.store.inspect(|world| world.calamity_classes.class(ClassKey::Index(class))).unwrap();

    let mut head = CalamityHead::empty();
    head.fields.initialized = true;
    head.fields.time_alive = age;
    head.fields.bool_place_holder1 = flags[0];
    head.fields.bool_place_holder2 = flags[1];
    head.fields.has_target_unit = class.kind.map(target_kind) == Some(TargetKind::Unit);
    if class.kind == Some(TELEPORT) {
        head.fields.has_target_location = true;
        head.links.target_location = ee_base::math::types::Ge3DPoint::new(6.5, 7.5, 0.);
    }
    head.fields.originating_unit_id = CASTER;
    head.fields.player_number = 1;
    head.links.class = class.handle;
    if head.fields.has_target_unit {
        head.fields.target_unit_id = PART;
    }
    let staged = session.store.inspect(|world| world.calamity_classes.stage_restore(head, SaveVersion::minor(30)));
    let mut repaired = session.store.update(|sim_world| RepairedCasts::repair(&session.store, vec![staged], sim_world));
    let original = repaired.handles()[0].expect("the cast goes on");
    session.store.update(|sim_world| repaired.install(&session.store, &db, sim_world));
    assert_eq!(session.store.inspect(|w| w.active_casts.active_handles()), [original]);
}

#[test]
fn repair_keeps_file_slots_and_releases_both_sides_of_failed_pairs_without_a_header() {
    use ee_sim::world::heads::CalamityHead;
    let mut world = World::new();
    let seat = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    let [caster, target] = [CASTER, TARGET].map(|id| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.unit_id = id;
        unit.rts.player = Some(seat);
        let (key, handle) = world.units_mut().insert(unit, false);
        let bucket = &mut player.buckets[id as usize & 127];
        bucket.first = Some(handle);
        bucket.count = 1;
        key
    });
    world.set_player(seat, player);
    world.set_player(PlayerId::new(0).unwrap(), Box::new(Player::new()));
    let owner = WorldStore::new(world);
    let shared = owner.shared();
    let db = &shared.environment.calamities;
    let class = ClassSnapshot {
        handle: CalamityClassHandle::from_u64(117),
        kind: Some(METEOR_STORM),
        unit_class: Some(ClassId::default()),
        ..Default::default()
    };
    owner.update(|world| world.calamity_classes.replace_classes(vec![Some(class)]));
    let saved = |source, destination| {
        let mut head = CalamityHead::empty();
        head.links.class = class.handle;
        head.fields.originating_unit_id = source;
        head.fields.has_target_unit = true;
        head.fields.target_unit_id = destination;
        owner.inspect(|world| world.calamity_classes.stage_restore(head, SaveVersion::minor(30)))
    };
    // The same bucket in another seat cannot satisfy a missing unit.
    let slots = vec![
        None,
        saved(CASTER, TARGET),
        saved(0x0200_0001, TARGET),
        saved(CASTER, 0x0200_0002),
        saved(u32::MAX, TARGET),
    ];
    let mut repaired = owner.update(|sim_world| RepairedCasts::repair(&owner, slots, sim_world));
    let ids = repaired.handles();
    assert_eq!(ids.iter().map(|id| id.is_some()).collect::<Vec<_>>(), [false, true, false, false, true]);
    let state = || owner.inspect(|world| [caster, target].map(|key| world.units().holders(key).unwrap()));
    assert_eq!(state(), [2, 3]);
    assert_eq!(owner.inspect(|w| w.active_casts.active_count()), 0);
    owner.update(|sim_world| repaired.install(&owner, db, sim_world));
    assert_eq!(owner.inspect(|w| w.active_casts.active_handles()), [ids[1].unwrap(), ids[4].unwrap()]);
    owner.update(|sim_world| db.destroy_orders(&owner, sim_world));
    assert_eq!(state(), [1, 1]);
}

#[test]
fn restored_conscription_releases_repaired_links_without_repeating_start() {
    let session = Session::new(PRICE, true);
    let db = session.store.shared().environment.calamities.clone();
    restore_cast(&session, CalamityId::new(0), 0., [false; 2]);
    session.check(PRICE, false, [2, 1, 2]);

    let mut tick = CalamityTick::begin(&db, 16.);
    session.store.update(|sim_world| tick.advance(&session.store, sim_world));
    assert_eq!(session.store.inspect(|w| w.active_casts.active_count()), 0);
    session.check(PRICE, false, [1; 3]);
}

#[test]
fn clearing_a_match_discards_unexpired_orders_before_reusing_the_arena() {
    let session = Session::new(PRICE, true);
    let db = session.store.shared().environment.calamities.clone();
    session.issue(PART, true);
    session.check(0, true, [2, 1, 2]);
    let mut tick = CalamityTick::begin(&db, 16.);
    session.store.update(World::clear);
    assert_eq!(session.store.inspect(|w| w.active_casts.active_count()), 0);
    assert_eq!(session.store.inspect(|world| world.calamity_classes.class_count()), 1);
    session.store.update(|sim_world| tick.advance(&session.store, sim_world));
    session.store.inspect(|world| assert_eq!(world.unit_count(), 0));
}

impl Session {
    fn sight_map() -> Box<ee_sim::world::Map> {
        let mut map = Box::new(ee_sim::world::Map::new(1.));
        map.rts.size = 12;
        map.init_unit_regions(12, 4);
        map.set_player_count(2);
        map.reserve_tiles(144);
        map.reset_grid(144);
        for y in 0..12 {
            for x in 0..12 {
                let (index, _) = map.take_next_tile(0.).unwrap();
                map.set_grid_slot(x, y, Some(index));
            }
        }

        map
    }

    fn with_sight() -> Self {
        let session = Self::with_class(0, true, LINE_OF_SIGHT);
        let caster = session.store.update(|world| {
            let caster = world.units_mut().get_mut(session.ids[0]).unwrap();
            caster.rts.tile_xy = Some([5, 5]);
            caster.rts.tile = Some(ee_sim::ids::TilePos::new(5, 5));
            caster.complex.is_built = true;
            caster.complex.sight = 1.;
            caster.key().unwrap()
        });
        // Seed the original circle. The spell must remove it before adding the larger one.
        session.store.update(|sim_world| {
            ee_sim::units::unit_calls::game::sight_here_in(&session.store, caster, true, sim_world)
        });
        session
    }

    fn cast_global(&self) {
        let order = CastOrder { class: CalamityId::new(0), caster: CASTER, player: 1, target: CastTarget::Global };
        let admission = self.store.update(|world| order.issue(world));
        assert!(admission.accepted());
        assert!(self.store.update(|sim_world| admission.finish(&self.store, sim_world)));
    }

    fn check_sight(&self, bonus: f32, outer: u32, active: bool) {
        self.store.inspect(|world| {
            let db = &world.active_casts;
            assert_eq!(db.is_active(LINE_OF_SIGHT), active);
            assert_eq!(world.units().holders(self.ids[0]), Some(1 + u32::from(active)));
            assert_eq!(world.units().get(self.ids[0]).unwrap().complex.sight, 1. + bonus);
            let map = world.map().unwrap();
            assert_eq!(map.tile(5, 5).unwrap().visibility(1), 2);
            assert_eq!(map.tile(8, 5).unwrap().visibility(1), outer);
            assert_eq!(map.tile(8, 5).unwrap().visibility(0), 0);
        });
    }
}

#[test]
fn sight_bonus_reveals_then_leaves_explored_tiles_at_exact_expiry() {
    let session = Session::with_sight();
    let db = session.store.shared().environment.calamities.clone();
    session.check_sight(0., 0, false);
    session.cast_global();
    session.check_sight(3., 2, true);
    session.store.update(|sim_world| CalamityTick::begin(&db, 9.).advance(&session.store, sim_world));
    session.check_sight(3., 2, true);
    session.store.update(|sim_world| CalamityTick::begin(&db, 1.).advance(&session.store, sim_world));
    session.check_sight(0., 1, false);
}

#[test]
fn sight_teardown_reverses_only_living_casters_and_always_releases_references() {
    for dead in [false, true] {
        let session = Session::with_sight();
        let db = session.store.shared().environment.calamities.clone();
        session.cast_global();
        session.check_sight(3., 2, true);
        if dead {
            // Isolate the Stop health guard from the separate unit death workflow.
            session.store.update(|world| world.units_mut().get_mut(session.ids[0]).unwrap().unit.hit_points = 0);
        }
        session.store.update(|sim_world| db.destroy_orders(&session.store, sim_world));
        if dead {
            session.check_sight(3., 2, false);
        } else {
            session.check_sight(0., 1, false);
        }
    }
}

#[test]
fn special_orders_install_goals_on_update_without_a_game_sink() {
    use ee_sim::units::goals::EeUnitsGoalQueue;
    const ATTACK: Calamity = Calamity::kCalamitySpecialAttack;
    const LOCATION: Calamity = Calamity::kCalamitySpecialLocation;
    for (class, target, issued) in [
        (ATTACK, CastTarget::Unit(TARGET), true),
        (ATTACK, CastTarget::Unit(PART), false),
        (LOCATION, CastTarget::Location(3, 4), true),
    ] {
        let session = Session::with_class(0, true, class);
        let db = session.store.shared().environment.calamities.clone();
        let admission = session.store.update(|world| {
            if class == LOCATION {
                world.install_map(Session::sight_map());
            }
            let actor = world.units_mut().get_mut(session.ids[0]).unwrap();
            actor.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit: actor.key(), ..Default::default() }));
            CastOrder { class: CalamityId::new(0), caster: CASTER, player: 1, target }.issue(world)
        });
        assert!(session.store.update(|sim_world| admission.finish(&session.store, sim_world)));
        let check = |has_goal: bool| {
            session.store.inspect(|world| {
                let actor = world.units().get(session.ids[0]).unwrap();
                assert_eq!(actor.complex.is_special_attack, class == ATTACK && has_goal);
                assert_eq!(actor.owned_goal_queue(0).unwrap().len(), usize::from(has_goal));
            })
        };
        check(false);
        assert_eq!(session.store.inspect(|w| w.active_casts.active_count()), 1);
        session.store.update(|sim_world| CalamityTick::begin(&db, 16.).advance(&session.store, sim_world));
        assert_eq!(session.store.inspect(|w| w.active_casts.active_count()), 0);
        check(issued);
    }
}

const POSITIVE: CalamityId = CalamityId::new(0);
const NEGATIVE: CalamityId = CalamityId::new(1);
const EXPIRES_BEFORE_DELAY: CalamityId = CalamityId::new(2);

impl Session {
    fn advance_casts(&self, elapsed: f32) {
        let db = self.store.shared().environment.calamities.clone();
        self.store.update(|sim_world| CalamityTick::begin(&db, elapsed).advance(&self.store, sim_world));
    }

    fn check_morale(&self, counts: [i32; 2], casts: u32) {
        self.store.inspect(|world| {
            assert_eq!(world.active_casts.active_count(), casts as usize);
            let holders = self.ids.map(|id| world.units().holders(id).unwrap());
            assert_eq!(holders, [1 + casts, 1, 1 + casts]);
            // Casts hold a part, but modify the complex parent.
            let morale = self.ids.map(|id| {
                let fields = &world.units().get(id).unwrap().complex;
                [fields.positive_morale, fields.negative_morale]
            });
            assert_eq!(morale, [[0, 0], counts, [0, 0]]);
        });
    }
}

#[test]
fn overlapping_morale_casts_apply_once_at_their_delays_and_expire_independently() {
    let session = Session::with_class(0, true, MORALE);
    session.issue_class(POSITIVE, PART, true);
    session.issue_class(NEGATIVE, PART, true);
    session.check_morale([0, 0], 2);
    session.advance_casts(1.);
    session.check_morale([0, 0], 2);
    session.advance_casts(1.);
    session.check_morale([0, 1], 2);
    session.advance_casts(1.);
    session.check_morale([1, 1], 2);

    session.issue_class(POSITIVE, PART, true);
    session.check_morale([1, 1], 3);
    // The second positive cast becomes due as the negative cast retires ahead of it.
    session.advance_casts(3.);
    session.check_morale([2, 0], 2);
    session.advance_casts(4.);
    session.check_morale([1, 0], 1);
    session.advance_casts(3.);
    session.check_morale([0, 0], 0);
}

#[test]
fn portable_morale_orders_resume_on_different_units_and_classes_at_the_same_ticks() {
    use ee_sim::tech::calamity_record::CalamityCheckpoint;

    let source = Session::with_class(0, true, MORALE);
    let destination = Session::class_fixture(9, 0, true, MORALE, true);
    source.issue_class(POSITIVE, PART, true);
    source.issue_class(NEGATIVE, PART, true);
    source.advance_casts(1.);
    let save = |session: &Session| {
        session.store.inspect(|world| CalamityCheckpoint::capture(world).unwrap().encode(world).unwrap())
    };
    let bytes = save(&source);
    let pending = CalamityCheckpoint::decode(&bytes).unwrap();
    destination.store.update(|world| pending.restore(world)).unwrap();
    let handles = |s: &Session| s.store.inspect(|w| s.ids.map(|id| w.units().key_of(id).unwrap()));
    assert!(handles(&source).into_iter().zip(handles(&destination)).all(|(a, b)| a != b));
    let class = |s: &Session| s.store.inspect(|w| w.calamity_classes.class(ClassKey::Index(POSITIVE)).unwrap().handle);
    assert_ne!(class(&source), class(&destination));
    assert_eq!(save(&destination), bytes);
    for (elapsed, morale, active) in [(1., [0, 1], 2), (1., [1, 1], 2), (3., [1, 0], 1), (4., [0, 0], 0)] {
        for session in [&source, &destination] {
            session.advance_casts(elapsed);
            session.check_morale(morale, active);
        }
        assert_eq!(save(&source), save(&destination));
    }
}

#[test]
fn morale_expiry_and_teardown_revoke_only_applied_counts() {
    let session = Session::with_class(0, true, MORALE);
    session.issue_class(EXPIRES_BEFORE_DELAY, PART, true);
    session.advance_casts(2.);
    session.check_morale([0, 0], 0);

    session.issue_class(NEGATIVE, PART, true);
    session.issue_class(POSITIVE, PART, true);
    session.advance_casts(2.);
    session.check_morale([0, 1], 2);
    session
        .store
        .update(|sim_world| session.store.shared().environment.calamities.destroy_orders(&session.store, sim_world));
    session.check_morale([0, 0], 0);
}

#[test]
fn restored_morale_preserves_the_pending_delay_and_the_saved_contribution() {
    for applied in [false, true] {
        let session = Session::with_class(0, true, MORALE);
        // The unit archive also contains unrelated morale. Its count must survive.
        session.store.update(|world| {
            let parent = &mut world.units_mut().get_mut(session.ids[1]).unwrap().complex;
            parent.positive_morale = 2 + i32::from(applied);
            parent.negative_morale = 1;
        });
        let age = if applied { 4. } else { 2. };
        restore_cast(&session, POSITIVE, age, [applied, false]);
        session.check_morale([2 + i32::from(applied), 1], 1);
        session.advance_casts(1.);
        session.check_morale([3, 1], 1);
        session.advance_casts(9. - age);
        session.check_morale([2, 1], 0);
    }
}

impl Session {
    fn with_queued_target(kind: Calamity) -> Self {
        use ee_sim::units::goals::EeUnitsGoalQueue;
        let session = Self::with_class(0, true, kind);
        session.store.update(|world| {
            let target = world.units_mut().get_mut(session.ids[1]).unwrap();
            target.push_owned_goal_queue(Box::new(EeUnitsGoalQueue { unit: target.key(), ..Default::default() }));
        });
        session
    }

    fn check_bomb(&self, held: Option<u32>, reason: Option<CalamityId>) {
        self.store.inspect(|world| {
            let db = &world.active_casts;
            assert_eq!(db.active_count(), usize::from(held.is_some()));
            let holders = self.ids.map(|id| world.units().holders(id).unwrap());
            assert_eq!(
                holders,
                match held {
                    Some(TARGET) => [2, 2, 1],
                    Some(PART) => [2, 1, 2],
                    None => [1; 3],
                    _ => unreachable!(),
                }
            );
            let [caster, target, part] = self.ids.map(|id| &world.units().get(id).unwrap().complex);
            assert!(!caster.is_disabled && !part.is_disabled);
            assert_eq!(target.is_disabled, reason.is_some());
            assert_eq!(target.disabled_reason, reason);
            assert_eq!(target.is_tinted, reason.is_some());
        });
    }
}

#[test]
fn logic_bomb_disables_the_living_parent_at_the_second_threshold_and_restores_at_expiry() {
    for target in [TARGET, PART] {
        let session = Session::with_queued_target(LOGIC_BOMB);
        session.issue(target, true);
        session.check_bomb(Some(target), None);
        session.advance_casts(2.);
        session.check_bomb(Some(target), None);
        session.advance_casts(2.);
        session.check_bomb(Some(target), None);
        session.advance_casts(1.);
        session.check_bomb(Some(target), Some(known::calamity::LOGIC_BOMB));
        session.advance_casts(3.);
        session.check_bomb(Some(target), Some(known::calamity::LOGIC_BOMB));
        session.advance_casts(1.);
        session.check_bomb(None, None);
    }
}

#[test]
fn protected_parent_rejects_logic_bomb_start_after_successful_admission() {
    for reason in [known::calamity::MIND_CONTROL, known::calamity::LOGIC_BOMB] {
        let session = Session::with_queued_target(LOGIC_BOMB);
        session.store.update(|world| {
            let target = &mut world.units_mut().get_mut(session.ids[1]).unwrap().complex;
            target.is_disabled = true;
            target.disabled_reason = Some(reason);
            target.is_tinted = true;
        });
        // Creation resolves the part, then Start checks its parent's protection.
        session.issue(PART, true);
        session.check_bomb(None, Some(reason));
        session.advance_casts(9.);
        session.check_bomb(None, Some(reason));
    }
}

#[test]
fn logic_bomb_retires_on_parent_death_before_or_after_disable() {
    for elapsed in [1., 5.] {
        let session = Session::with_queued_target(LOGIC_BOMB);
        session.issue(PART, true);
        session.advance_casts(elapsed);
        session.check_bomb(Some(PART), (elapsed >= 5.).then_some(known::calamity::LOGIC_BOMB));
        session.store.update(|world| {
            let [_, parent, part] = session.ids;
            world.units_mut().get_mut(parent).unwrap().unit.hit_points = 0;
            world.units_mut().get_mut(part).unwrap().unit.hit_points = 10;
        });
        session.advance_casts(1.);
        session.check_bomb(None, None);
    }
}

#[test]
fn restored_bomb_disables_once_and_does_not_replay_a_saved_disable() {
    for fired in [false, true] {
        let session = Session::with_queued_target(LOGIC_BOMB);
        // An intervening action has cleared the original disable. Only a
        // pending bomb should apply it on crossing the five-second threshold.
        let age = if fired { 6. } else { 4. };
        restore_cast(&session, CalamityId::new(0), age, [true, fired]);
        session.advance_casts(1.);
        session.check_bomb(Some(PART), (!fired).then_some(known::calamity::LOGIC_BOMB));
        session.advance_casts(8. - age);
        session.check_bomb(None, None);
    }
}

const CLOAK_TEMPLATE: AreaEffectId = AreaEffectId::new(0x2e);

impl Session {
    fn with_cloaking() -> Self {
        use ee_sim::tech::area_effect::EeAreaEffectTemplateFields;

        let session = Self::with_class(0, true, CLOAKING);
        let areas = &session.store.shared().areas;
        let template = areas.template_from_parts(
            EeAreaEffectTemplateFields {
                kind: Some(EEAreaEffectKind::kAreaEffectCloaking),
                radius: 4.,
                shape: 2,
                mode: 1,
                ..Default::default()
            },
            Default::default(),
        );
        let mut templates = vec![None; CLOAK_TEMPLATE.raw() as usize + 1];
        templates[CLOAK_TEMPLATE.raw() as usize] = Some(template);
        session.store.update(|w| w.area_templates = templates);
        session
    }

    fn check_cloaking(&self, active: bool) {
        self.store.inspect(|world| {
            let db = &world.active_casts;
            assert_eq!(db.active_count(), usize::from(active));
            assert_eq!(db.is_active(CLOAKING), active);
            let [caster, target, part] = self.ids.map(|id| world.units().get(id).unwrap());
            assert_eq!(caster.complex.cloaked, u32::from(active));
            assert_eq!((target.complex.cloaked, part.complex.cloaked), (0, 0));

            // The cast and its generated area each hold a reference to the caster.
            let holders = self.ids.map(|id| world.units().holders(id).unwrap());
            assert_eq!(holders, if active { [3, 1, 1] } else { [1; 3] });
            let areas = &world.area_effects;
            let template = world.area_template(CLOAK_TEMPLATE).unwrap();
            let references = std::sync::Arc::strong_count(template);
            assert_eq!(references, 1 + usize::from(active));
            let generated = caster.complex.area_effects.items();
            assert_eq!(generated.len(), usize::from(active));
            if active {
                let fields = areas.fields(generated[0]);
                assert_eq!(fields.kind, Some(EEAreaEffectKind::kAreaEffectCloaking));
                assert!(areas.effects.read(generated[0], |e| e
                    .template
                    .as_ref()
                    .unwrap()
                    .read(|t| std::sync::Arc::ptr_eq(t, template))));
                assert_eq!(fields.unit, caster.key());
                assert_eq!(fields.player, 1);
            }
        });
    }
}

#[test]
fn cloaking_owns_its_generated_area_until_expiry_or_teardown() {
    for teardown in [false, true] {
        let session = Session::with_cloaking();
        session.check_cloaking(false);
        session.cast_global();
        session.check_cloaking(true);
        session.advance_casts(9.);
        session.check_cloaking(true);
        if teardown {
            session.store.update(|sim_world| {
                session.store.shared().environment.calamities.destroy_orders(&session.store, sim_world)
            });
        } else {
            session.advance_casts(1.);
        }
        session.check_cloaking(false);
    }
}

#[test]
fn capitol_cloak_skips_dead_roster_members_and_emits_once_on_the_caster() {
    use ee_sim::world::{
        effects::{EffectPlace, EffectRequest},
        outputs::Output,
    };
    let session = Session::with_cloaking();
    let [caster, target, _] = session.ids;
    let handle = session.store.update(|world| {
        let id = ClassId::new(2);
        let mut class = UnitClass::new();
        class.fields.unit_type = known::unit::B_CAPITOL;
        world.unit_classes_mut().insert(id, class);
        let first = world.units_mut().get_mut(caster).unwrap();
        first.unit.unit_class = Some(id);
        first.rts.next = Some(target);
        let handle = first.key().unwrap();
        let other = world.units_mut().get_mut(target).unwrap();
        other.unit.unit_class = Some(id);
        other.rts.previous = Some(caster);
        other.unit.hit_points = 0;
        let last = other.key().unwrap();
        let player = world.player_mut(PlayerId::new(1).unwrap()).unwrap();
        player.rts.unit_count = 2;
        player.objects.first_unit = Some(handle);
        player.objects.last_unit = Some(last);
        handle
    });
    session.cast_global();
    session.check_cloaking(true);
    let events = session.store.update(World::take_outputs).unwrap();
    assert!(matches!(events.as_slice(), [Output::Effect {
        request: EffectRequest { place: EffectPlace::Unit { unit, keeps_unit: false, .. }, .. },
        reserved: None
    }] if *unit == Some(handle)));
    session.advance_casts(10.);
    session.check_cloaking(false);
}

#[test]
fn cloak_checkpoint_resumes_the_original_countdown_and_releases_the_restored_generator() {
    use ee_sim::tech::{area_records::AreaCheckpoint, calamity_record::CalamityCheckpoint};
    let live = Session::with_cloaking();
    live.cast_global();
    live.advance_casts(7.);
    live.check_cloaking(true);
    let bytes = live.store.inspect(AreaCheckpoint::capture).unwrap().encode().unwrap();
    let spells = live.store.inspect(CalamityCheckpoint::capture).unwrap();
    let replay = Session::with_cloaking();
    let areas = AreaCheckpoint::decode(&bytes).unwrap();
    replay.store.update(|world| {
        // The unit archive owns gameplay flags, not effect references.
        world.units_mut().get_mut(replay.ids[0]).unwrap().complex.cloaked = 1;
        spells.restore(world).unwrap();
        areas.restore(world).unwrap();
    });
    assert_eq!(replay.store.inspect(AreaCheckpoint::capture).unwrap().encode().unwrap(), bytes);
    assert!(replay.store.update(World::take_outputs).is_none());
    for session in [&live, &replay] {
        session.check_cloaking(true);
        session.advance_casts(2.);
        session.check_cloaking(true);
        session.advance_casts(1.);
        session.check_cloaking(false);
    }
}

#[test]
fn restored_cloaking_rebuilds_only_missing_areas_and_never_renews_the_timer() {
    use ee_sim::tech::area_records::AreaVariant;
    use ee_sim::world::heads::CalamityHead;
    for existing in 0..=2 {
        let session = Session::with_cloaking();
        let [id, ..] = session.ids;
        session.store.update(|world| {
            let caster = world.units().get(id).unwrap().key().unwrap();
            for _ in 0..existing {
                let variant = AreaVariant::capture(world, CLOAK_TEMPLATE);
                session.store.shared().areas.install_generated(&session.store, caster, variant, world).unwrap();
            }
            let class = world.calamity_classes.class(ClassKey::Index(CalamityId::new(0))).unwrap();
            let mut rows = Vec::new();
            for age in [9., 7.] {
                let mut head = CalamityHead::empty();
                head.fields.initialized = true;
                head.fields.time_alive = age;
                head.fields.originating_unit_id = CASTER;
                head.fields.player_number = 1;
                head.links.class = class.handle;
                rows.push(world.calamity_classes.stage_restore(head, SaveVersion::minor(30)));
            }
            let mut restored = RepairedCasts::repair(&session.store, rows, world);
            restored.install(&session.store, &session.store.shared().environment.calamities, world);
            assert!(world.take_outputs().unwrap_or_default().is_empty());
        });
        let check = |count| {
            session.store.inspect(|world| {
                let unit = world.units().get(id).unwrap();
                assert_eq!(unit.complex.cloaked, 0);
                assert_eq!(unit.complex.area_effects.items().len(), count);
                assert_eq!(world.active_casts.active_count(), count);
                assert_eq!(world.units().holders(id).unwrap() as usize, 1 + 2 * count);
            })
        };
        check(2);
        session.advance_casts(1.);
        check(1);
        session.advance_casts(2.);
        check(0);
    }
}

#[test]
fn restored_cloaking_expires_the_existing_area_without_repeating_start() {
    use ee_sim::tech::area_records::AreaVariant;

    let session = Session::with_cloaking();
    // Recreate the unit archive's generated area before transferring the repaired cast.
    let (caster, variant) = session.store.update(|world| {
        let caster = world.units_mut().get_mut(session.ids[0]).unwrap();
        caster.complex.cloaked = 1;
        (caster.key().unwrap(), AreaVariant::capture(world, CLOAK_TEMPLATE))
    });
    session.store.update(|sim_world| {
        session.store.shared().areas.install_generated(&session.store, caster, variant, sim_world).unwrap()
    });
    restore_cast(&session, CalamityId::new(0), 7., [false; 2]);
    session.check_cloaking(true);
    session.advance_casts(2.);
    session.check_cloaking(true);
    session.advance_casts(1.);
    session.check_cloaking(false);
}

impl Session {
    fn check_drop(&self, active: bool) {
        self.store.inspect(|world| {
            let db = &world.active_casts;
            assert_eq!(db.active_count(), usize::from(active));
            assert_eq!(db.is_active(DROP_OBJECT), active);
            assert_eq!(world.units().len(), self.ids.len());
            let holders = self.ids.map(|id| world.units().holders(id).unwrap());
            assert_eq!(holders, if active { [2, 1, 2] } else { [1; 3] });
        });
    }
}

#[test]
fn drop_object_keeps_the_launch_point_and_skips_creation_if_the_caster_dies() {
    use ee_base::math::types::Ge3DPoint;
    use ee_sim::world::effects::{EffectPlace, EffectRequest};
    use ee_sim::world::outputs::Output;

    let session = Session::with_class(0, true, DROP_OBJECT);
    let [caster, parent, part] = session.ids;
    let unit = session.store.update(|world| {
        let complex = world.units_mut().get_mut(parent).unwrap();
        complex.rts.tile_xy = Some([14, 23]);
        let target = world.units_mut().get_mut(part).unwrap();
        target.rts.tile_xy = Some([5, 7]);
        world.units().key_of(caster).unwrap()
    });
    session.issue(PART, true);
    session.check_drop(true);
    // Leave presentation queued until after retirement. Movement must not change
    // the launch point, and the caster dying in flight must prevent the drop.
    session.store.update(|world| {
        world.units_mut().get_mut(part).unwrap().rts.tile_xy.get_or_insert_default()[0] = 8;
        world.units_mut().get_mut(caster).unwrap().unit.hit_points = 0;
    });
    session.advance_casts(9.);
    session.check_drop(true);
    session.advance_casts(1.);
    session.check_drop(false);
    assert_eq!(
        session.store.update(World::take_outputs).unwrap(),
        [Output::Effect {
            request: EffectRequest {
                graphic_effect: session.store.shared().graphic_effects.id(0),
                place: EffectPlace::UnitToPoint { unit: Some(unit), at: Ge3DPoint::new(5., 7., 0.), goal_index: 0 },
            },
            reserved: None,
        }]
    );
}

#[test]
fn restored_drop_object_resumes_its_age_without_relaunching() {
    let session = Session::with_class(0, true, DROP_OBJECT);
    session.store.update(|world| world.units_mut().get_mut(session.ids[0]).unwrap().unit.hit_points = 0);
    restore_cast(&session, CalamityId::new(0), 7., [false; 2]);
    session.check_drop(true);
    session.advance_casts(2.);
    session.check_drop(true);
    session.advance_casts(1.);
    session.check_drop(false);
    assert!(session.store.update(World::take_outputs).is_none());
}

impl Session {
    fn with_teleport() -> Self {
        let session = Self::with_class(0, true, TELEPORT);
        session.store.update(|world| {
            let caster = world.units_mut().get_mut(session.ids[0]).unwrap();
            caster.rts.tile_xy = Some([3, 4]);
            caster.rts.tile = Some(ee_sim::ids::TilePos::new(3, 4));
            caster.physical_model.location.m[0][3] = 3.25;
            caster.physical_model.location.m[1][3] = 4.75;
            let unit = caster.key().unwrap();
            world.map_mut().unwrap().tile_mut(3, 4).unwrap().add_unit_raw(unit);
        });
        session
    }

    fn cast_teleport(&self) {
        let order =
            CastOrder { class: CalamityId::new(0), caster: CASTER, player: 1, target: CastTarget::Location(6, 7) };
        let admission = self.store.update(|world| order.issue(world));
        assert!(admission.accepted());
        assert!(self.store.update(|sim_world| admission.finish(&self.store, sim_world)));
    }

    fn check_teleport(&self, active: bool, disabled: bool, hp: i32) {
        self.store.inspect(|world| {
            let db = &world.active_casts;
            assert_eq!(db.is_active(TELEPORT), active);
            assert_eq!(db.active_count(), usize::from(active));
            let caster = world.units().get(self.ids[0]).unwrap();
            assert_eq!(caster.complex.is_disabled, disabled);
            assert_eq!(caster.complex.disabled_reason, disabled.then_some(known::calamity::TELEPORT));
            assert_eq!(caster.unit.hit_points, hp);
            assert_eq!(world.units().holders(self.ids[0]), Some(1 + u32::from(active)));
        });
    }
}

#[test]
fn teleport_rejects_a_dead_caster_at_start_and_releases_one_dying_before_hold() {
    for dead_at_start in [true, false] {
        let session = Session::with_teleport();
        let kill =
            || session.store.update(|world| world.units_mut().get_mut(session.ids[0]).unwrap().unit.hit_points = 0);
        if dead_at_start {
            kill();
        }
        session.cast_teleport();
        if !dead_at_start {
            session.check_teleport(true, true, 100);
            session.advance_casts(2.);
            session.check_teleport(true, true, 100);
            kill();
            session.advance_casts(1.);
        }
        session.check_teleport(false, false, 0);
        let events = session.store.update(World::take_outputs).unwrap_or_default();
        if dead_at_start {
            assert!(events.is_empty());
        } else {
            use ee_sim::world::effects::{EffectPlace, EffectRequest};
            use ee_sim::world::outputs::Output;
            let unit = session.store.inspect(|world| world.units().key_of(session.ids[0]).unwrap());
            let place = EffectPlace::Unit { unit: Some(unit), keeps_unit: false, tag_point: 0, goal_index: 0 };
            let request = EffectRequest { graphic_effect: session.store.shared().graphic_effects.id(0), place };
            assert_eq!(events, [Output::Effect { request, reserved: None }]);
        }
        session.store.inspect(|world| {
            let caster = world.units().get(session.ids[0]).unwrap();
            assert_eq!(caster.rts.tile_xy, Some([3, 4]));
        });
    }
}

#[test]
fn teleport_remembers_the_departure_point_and_holds_the_caster_once() {
    let session = Session::with_teleport();
    session.cast_teleport();
    for elapsed in [3., 3.] {
        session.advance_casts(elapsed);
        session.store.inspect(|world| {
            let caster = world.units().get(session.ids[0]).unwrap();
            assert!(caster.complex.is_disabled);
            assert_eq!((caster.complex.u0dc.x, caster.complex.u0dc.y), (3.25, 4.75));
            assert_eq!(caster.rts.tile_xy, None);
            let player = world.player(PlayerId::new(1).unwrap()).unwrap();
            let records = &player.lists.as_ref().unwrap().off_map;
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].reason, 4);
            assert_eq!(records[0].location, [3, 4]);
            assert_eq!(records[0].unit.live(), caster.key());
        });
    }
    session
        .store
        .update(|sim_world| session.store.shared().environment.calamities.destroy_orders(&session.store, sim_world));
    session.store.inspect(|world| {
        assert!(!world.units().get(session.ids[0]).unwrap().complex.is_disabled);
        assert_eq!(world.active_casts.active_count(), 0);
    });
}

#[test]
fn restored_teleport_after_arrival_skips_hold_and_damage_until_expiry() {
    let session = Session::with_teleport();
    session.store.update(|world| world.units_mut().get_mut(session.ids[0]).unwrap().unit.hit_points = 49);
    restore_cast(&session, CalamityId::new(0), 7., [true, true]);
    session.advance_casts(2.);
    session.check_teleport(true, false, 49);
    session.advance_casts(1.);
    session.check_teleport(false, false, 49);
    session.store.inspect(|world| {
        let caster = world.units().get(session.ids[0]).unwrap();
        assert_eq!(caster.rts.tile_xy, Some([3, 4]));
        assert!(world.player(PlayerId::new(1).unwrap()).unwrap().lists.as_ref().unwrap().off_map.is_empty());
    });
}

impl Session {
    fn with_time_warp() -> Self {
        let session = Self::with_queued_target(TIME_WARP);
        session.store.update(|world| {
            let target = world.units_mut().get_mut(session.ids[1]).unwrap();
            target.complex.is_built = true;
            target.rts.tile_xy = Some([3, 4]);
            target.rts.tile = Some(ee_sim::ids::TilePos::new(3, 4));
            target.physical_model.location.m[0][3] = 3.25;
            target.physical_model.location.m[1][3] = 4.75;
            let unit = target.key().unwrap();
            world.map_mut().unwrap().tile_mut(3, 4).unwrap().add_unit_raw(unit);
        });
        session
    }

    fn check_warp(&self, active: bool, disabled: Option<CalamityId>, tinted: bool) {
        self.store.inspect(|world| {
            let db = &world.active_casts;
            assert_eq!(db.is_active(TIME_WARP), active);
            assert_eq!(db.active_count(), usize::from(active));
            let holders = self.ids.map(|id| world.units().holders(id).unwrap());
            assert_eq!(holders, if active { [2, 1, 2] } else { [1; 3] });
            let [caster, target, part] = self.ids.map(|id| &world.units().get(id).unwrap().complex);
            assert!(!caster.is_disabled && !part.is_disabled);
            assert_eq!(target.is_disabled, disabled.is_some());
            assert_eq!(target.disabled_reason, disabled);
            assert_eq!(target.is_tinted, tinted);
        });
    }
}

#[test]
fn time_warp_tints_the_linked_parent_on_schedule_and_clears_it_on_stop() {
    let session = Session::with_time_warp();
    session.issue(PART, true);
    session.check_warp(true, Some(known::calamity::TIME_WARP), false);
    session.advance_casts(1.);
    session.check_warp(true, Some(known::calamity::TIME_WARP), false);
    session.advance_casts(1.);
    session.check_warp(true, Some(known::calamity::TIME_WARP), true);
    let color = || {
        session.store.inspect(|world| {
            let color = world.units().get(session.ids[1]).unwrap().complex.color;
            [color.red, color.green, color.blue]
        })
    };
    assert_eq!(color(), [0.484375, 0., 0.734375]);
    session.advance_casts(1.);
    assert_eq!(color(), [0.; 3]);
    session
        .store
        .update(|sim_world| session.store.shared().environment.calamities.destroy_orders(&session.store, sim_world));
    session.check_warp(false, None, false);
}

#[test]
fn time_warp_accepts_protected_targets_and_preserves_the_existing_reason_until_stop() {
    for reason in [known::calamity::MIND_CONTROL, known::calamity::LOGIC_BOMB] {
        let session = Session::with_time_warp();
        session.store.update(|world| {
            let target = &mut world.units_mut().get_mut(session.ids[1]).unwrap().complex;
            target.is_disabled = true;
            target.disabled_reason = Some(reason);
            target.is_tinted = true;
        });
        session.issue(PART, true);
        session.check_warp(true, Some(reason), true);
        session.store.update(|sim_world| {
            session.store.shared().environment.calamities.destroy_orders(&session.store, sim_world)
        });
        session.check_warp(false, None, false);
    }
}

#[test]
fn time_warp_releases_dead_targets_without_reenabling_them() {
    for dead_at_start in [true, false] {
        let session = Session::with_time_warp();
        let kill_parent = || {
            session.store.update(|world| {
                world.units_mut().get_mut(session.ids[1]).unwrap().unit.hit_points = 0;
                world.units_mut().get_mut(session.ids[2]).unwrap().unit.hit_points = 1;
            })
        };
        if dead_at_start {
            kill_parent();
        }
        session.issue(PART, true);
        if dead_at_start {
            session.check_warp(false, None, false);
        } else {
            session.check_warp(true, Some(known::calamity::TIME_WARP), false);
            kill_parent();
            session.advance_casts(1.);
            session.check_warp(false, Some(known::calamity::TIME_WARP), false);
        }
    }
}

#[test]
fn restored_time_warp_skips_both_crossed_thresholds_and_releases_at_expiry() {
    let session = Session::with_time_warp();
    session.store.update(|world| {
        let target = &mut world.units_mut().get_mut(session.ids[1]).unwrap().complex;
        target.is_disabled = true;
        target.disabled_reason = Some(known::calamity::TIME_WARP);
        target.is_tinted = true;
    });
    restore_cast(&session, CalamityId::new(0), 10., [true, true]);
    session.advance_casts(3.);
    session.check_warp(true, Some(known::calamity::TIME_WARP), true);
    session.advance_casts(1.);
    session.check_warp(false, None, false);
    session.store.inspect(|world| {
        let target = world.units().get(session.ids[1]).unwrap();
        assert_eq!(target.rts.tile_xy, Some([3, 4]));
        assert_eq!(target.unit.hit_points, 1);
    });
}

#[test]
fn time_warp_holds_the_parent_off_map_and_skips_return_if_it_dies() {
    let session = Session::with_time_warp();
    session.issue(PART, true);
    session.advance_casts(5.);
    session.store.update(|world| {
        let player = world.player(PlayerId::new(1).unwrap()).unwrap();
        let records = &player.lists.as_ref().unwrap().off_map;
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].reason, 3);
        assert_eq!(records[0].location, [3, 4]);
        assert_eq!(records[0].unit.live(), world.units().key_of(session.ids[1]));
        let target = world.units_mut().get_mut(session.ids[1]).unwrap();
        assert_eq!(target.rts.tile_xy, None);
        assert!(!target.complex.is_tinted);
        target.unit.hit_points = 0;
    });
    session.advance_casts(4.);
    session.store.inspect(|world| {
        assert_eq!(world.active_casts.active_count(), 0);
        assert_eq!(world.units().holders(session.ids[0]), Some(1));
        assert_eq!(world.units().holders(session.ids[2]), Some(1));
        let target = world.units().get(session.ids[1]).unwrap();
        assert_eq!(target.rts.tile_xy, None);
    });
}

impl Session {
    fn check_contagion(&self, kind: Calamity, age: Option<f32>, infected: bool) {
        self.store.inspect(|world| {
            let db = &world.active_casts;
            let active = age.is_some();
            assert_eq!(db.is_active(kind), active);
            assert_eq!(db.active_count(), usize::from(active));
            assert_eq!(world.contagions.helpers().len(), usize::from(active));
            assert_eq!(world.contagions.next_id, 1);
            let target = world.units().get(self.ids[1]).unwrap();
            if let Some(age) = age {
                let helper = world.contagions.helper(1).unwrap();
                assert_eq!(helper.calamity, db.active_handle(0));
                assert_eq!(helper.fields.time_since_last_spread, age);
                assert_eq!(helper.fields.time_since_last_update, age);
                assert_eq!(helper.units.len(), usize::from(infected));
                if infected {
                    assert_eq!(Some(helper.units[0]), target.key());
                }
            }
            let marks = if infected { ee_sim::tech::calamity_class::class_flags(kind) } else { 0 };
            assert_eq!(target.complex.calamity_flags, 0x80 | marks);
            assert_eq!(target.complex.is_deletable, !infected);
            assert_eq!(target.complex.fire_effect.value, u32::from(infected && kind == FIRE));
            // The spell and helper independently retain the target.
            let cast = u32::from(active);
            let holders = self.ids.map(|id| world.units().holders(id).unwrap());
            assert_eq!(holders, [1 + cast, 1 + cast + u32::from(infected), 1]);
        });
    }
}

#[test]
fn fire_and_plague_advance_and_cure_without_a_game_consumer() {
    use ee_sim::world::effects::EffectHandle;
    use ee_sim::world::outputs::Output;

    let fire = Session::with_class(0, true, FIRE);
    let plague = Session::with_class(0, true, PLAGUE);
    for (session, kind) in [(&fire, FIRE), (&plague, PLAGUE)] {
        session.issue(TARGET, true);
        session.check_contagion(kind, Some(0.), true);
        session.advance_casts(9.);
        session.check_contagion(kind, Some(9.), true);
    }
    fire.advance_casts(1.);
    fire.check_contagion(FIRE, None, false);
    plague.check_contagion(PLAGUE, Some(9.), true);
    plague.advance_casts(1.);
    plague.check_contagion(PLAGUE, None, false);
    let events = fire.store.update(World::take_outputs).unwrap();
    assert!(matches!(
        events.as_slice(),
        [Output::Effect { reserved: Some(EffectHandle(1)), .. }, Output::FinishFire(EffectHandle(1))]
    ));
}

#[test]
fn clearing_a_burning_target_discards_the_helper_and_undelivered_effect() {
    let session = Session::with_class(0, true, FIRE);
    session.issue(TARGET, true);
    session.check_contagion(FIRE, Some(0.), true);
    let db = session.store.shared().environment.calamities.clone();
    let mut tick = CalamityTick::begin(&db, 9.);
    session.store.update(World::clear);
    session.store.update(|sim_world| tick.advance(&session.store, sim_world));
    session.store.update(|world| {
        assert_eq!(world.active_casts.active_count(), 0);
        assert_eq!(world.contagions.helpers().len(), 0);
        assert_eq!(world.contagions.next_id, 0);
        assert_eq!(world.unit_count(), 0);
        assert!(world.take_outputs().is_none());
    });
    assert_eq!(session.store.inspect(|world| world.calamity_classes.class_count()), 1);
}

#[test]
fn contagion_drops_a_dead_victim_before_the_cast_is_retired() {
    for kind in [FIRE, PLAGUE] {
        let session = Session::with_class(0, true, kind);
        session.issue(TARGET, true);
        session.check_contagion(kind, Some(0.), true);
        session.store.update(|world| world.units_mut().get_mut(session.ids[1]).unwrap().unit.hit_points = 0);
        session.advance_casts(1.);
        session.check_contagion(kind, Some(1.), false);
        session.store.update(|sim_world| {
            session.store.shared().environment.calamities.destroy_orders(&session.store, sim_world)
        });
        session.check_contagion(kind, None, false);
    }
}

impl Session {
    fn disaster(kind: Calamity) -> Self {
        let session = Self::with_class(0, true, kind);
        session.cast_disaster();
        session.check_disaster(kind, true, 0);
        session
    }

    fn cast_disaster(&self) {
        self.store.update(|world| world.restore_gameplay_seed(123));
        let order =
            CastOrder { class: CalamityId::new(0), caster: CASTER, player: 1, target: CastTarget::Location(6, 7) };
        let admission = self.store.update(|world| order.issue(world));
        assert!(self.store.update(|sim_world| admission.finish(&self.store, sim_world)));
    }

    fn check_disaster(&self, kind: Calamity, active: bool, draws: usize) {
        let mut expected = ee_base::random::URandom::new(123);
        for _ in 0..draws {
            expected.generate();
        }
        self.store.inspect(|world| {
            let db = &world.active_casts;
            assert_eq!(db.is_active(kind), active);
            assert_eq!(db.active_count(), usize::from(active));
            assert_eq!(world.units().holders(self.ids[0]), Some(1 + u32::from(active)));
            assert_eq!(world.gameplay_seed(), expected.seed);
        });
    }
}

#[test]
fn earthquake_waits_for_the_wave_then_draws_two_offsets_per_crack_once() {
    use ee_sim::world::effects::{EffectPlace, EffectRequest};
    use ee_sim::world::outputs::Output;
    let session = Session::disaster(EARTHQUAKE);
    // The epicenter is five tiles away, with source speed five tiles per second.
    session.advance_casts(500.);
    session.check_disaster(EARTHQUAKE, true, 0);
    session.advance_casts(500.);
    session.check_disaster(EARTHQUAKE, true, 4);
    session.advance_casts(1000.);
    session.check_disaster(EARTHQUAKE, true, 4);
    session.advance_casts(1.);
    session.check_disaster(EARTHQUAKE, false, 4);
    let cracks = session.store.update(World::take_outputs).unwrap();
    assert_eq!(cracks.len(), 2);
    for event in cracks {
        let Output::Effect { request: EffectRequest { place: EffectPlace::Between { from, to }, .. }, reserved: None } =
            event
        else {
            panic!("expected a crack at the epicenter")
        };
        assert_eq!([from.x, from.y, from.z], [6.5, 7.5, 0.]);
        assert!((1.5..2.5).contains(&from.distance_to(to)));
    }
}

#[test]
fn hurricane_launches_above_the_target_and_expires_even_if_spawn_fails() {
    use ee_sim::world::effects::{EffectPlace, EffectRequest};
    use ee_sim::world::outputs::Output;
    let session = Session::disaster(HURRICANE);
    let unit = session.store.inspect(|world| world.units().key_of(session.ids[0]).unwrap());
    let place = EffectPlace::UnitToPoint {
        unit: Some(unit),
        at: ee_base::math::types::Ge3DPoint::new(6.5, 7.5, 2.),
        goal_index: 0,
    };
    let request = EffectRequest { graphic_effect: session.store.shared().graphic_effects.id(0), place };
    assert_eq!(session.store.update(World::take_outputs).unwrap(), [Output::Effect { request, reserved: None }]);
    session.advance_casts(5.);
    session.check_disaster(HURRICANE, true, 0);
    session.advance_casts(5.);
    session.check_disaster(HURRICANE, false, 0);
}

fn hurricane_fixture(publish: bool) -> (Session, ClassId) {
    use ee_sim::world::UnitClassUpgrade;

    let session = Session::class_fixture(0, 0, true, HURRICANE, publish);
    let id = session._header.spells[0].unit_class_index.unwrap();
    let seat = PlayerId::new(1).unwrap();
    let unit_type = known::unit::HURRICANE;
    session.store.update(|world| {
        let mut class = UnitClass::new();
        class.fields.unit_type = unit_type;
        class.fields.tile_size = 1;
        class.fields.is_complex = 1;
        class.fields.is_deletable = true;
        world.unit_classes_mut().insert(id, class);
        let mut stats = UnitClassUpgrade::new(Some(id));
        stats.fields.max_hit_points = 70;
        stats.fields.scale = 1.;
        let upgrade = world.register_upgrade(stats);
        let player = world.player_mut(seat).unwrap();
        player.objects.upgrades.resize(unit_type.index() + 1, None);
        player.objects.upgrades[unit_type.index()] = Some(upgrade);
        player.lists = Some(Box::default());
        player.rts.next_unique_id = 4;
        world.initialize_player_groups(seat);
    });
    (session, id)
}

#[test]
fn hurricane_spawns_one_built_storm_and_tracks_it_without_a_renderer() {
    let (session, id) = hurricane_fixture(true);
    let seat = PlayerId::new(1).unwrap();
    session.cast_disaster();
    session.check_disaster(HURRICANE, true, 0);
    // Readiness uses the age at the beginning of the update.
    session.advance_casts(5.);
    session.store.inspect(|world| assert_eq!(world.unit_count(), 3));
    session.advance_casts(1.);
    let storm = session.store.inspect(|world| {
        let pending = &world.player(seat).unwrap().lists.as_deref().unwrap().pending;
        assert_eq!(pending.len(), 1);
        let (key, unit) =
            world.units().iter().find(|(_, unit)| unit.unit.unit_class == Some(id)).expect("spawned hurricane");
        assert_eq!(pending[0], unit.key().unwrap());
        assert_eq!(unit.rts.player, Some(seat));
        assert_eq!(unit.unit.complex_unit, Some(key));
        assert!(unit.complex.is_built);
        assert!(!unit.complex.is_deletable);
        assert_eq!(unit.unit.hit_points, 70);
        let location = &unit.physical_model.location;
        assert_eq!([location.x(), location.y(), location.z()], [6., 7., 2.]);
        assert_eq!(world.units().holders(key), Some(3));
        key
    });
    session.advance_casts(1.);
    session.store.inspect(|world| {
        assert_eq!(world.unit_count(), 4);
        assert_eq!(world.unit_classes().get(id).unwrap().fields.num_units, 1);
        assert_eq!(world.units().holders(storm), Some(3));
    });
}

#[test]
fn restored_hurricane_places_one_storm_and_releases_it_at_the_original_deadline() {
    use ee_sim::tech::calamity_record::CalamityCheckpoint;
    use ee_sim::units::player_units::add_pending_units;
    use ee_sim::world::outputs::Output;

    let save = |session: &Session| {
        session.store.inspect(|world| CalamityCheckpoint::capture(world).unwrap().encode(world).unwrap())
    };
    let (live, class) = hurricane_fixture(false);
    live.cast_disaster();
    assert!(matches!(live.store.update(World::take_outputs).unwrap().as_slice(), [Output::Effect { .. }]));
    live.advance_casts(5.);
    let bytes = save(&live);
    let (replay, _) = hurricane_fixture(false);
    replay.store.update(|world| world.restore_gameplay_seed(live.store.inspect(|world| world.gameplay_seed())));
    let saved = CalamityCheckpoint::decode(&bytes).unwrap();
    replay.store.update(|world| saved.restore(world)).unwrap();
    assert_eq!(save(&replay), bytes);
    assert!(replay.store.update(World::take_outputs).is_none());

    // Neither side has a published world or renderer. Registration assigns
    // the storm its own saved ID after the cast has already retained it.
    let seat = PlayerId::new(1).unwrap();
    let storms = [&live, &replay].map(|session| {
        session.check_disaster(HURRICANE, true, 0);
        session.store.inspect(|world| assert_eq!(world.unit_count(), 3));
        session.advance_casts(1.);
        let player = session.store.inspect(|world| world.player(seat).unwrap().handle());
        session.store.update(|sim_world| add_pending_units(&session.store, player, false, true, sim_world));
        session.store.inspect(|world| {
            assert_eq!(world.unit_count(), 4);
            let (key, storm) = world.units().iter().find(|(_, u)| u.unit.unit_class == Some(class)).unwrap();
            assert_eq!(storm.unit.hit_points, 70);
            assert!(storm.complex.is_built && !storm.complex.is_deletable);
            let at = &storm.physical_model.location;
            assert_eq!([at.x(), at.y(), at.z()], [6., 7., 2.]);
            key
        })
    });
    // A second save includes the registered storm. Release the replay's
    // references without running Stop, then bind the other world's cast to
    // this roster. The storm must neither respawn nor gain a second holder.
    let placed = save(&live);
    assert_eq!(placed, save(&replay));
    let active_holders = replay.store.inspect(|world| world.units().holders(storms[1]).unwrap());
    assert!(replay.store.update(|sim_world| replay.store.shared().environment.calamities.release_order(
        &replay.store,
        0,
        sim_world
    )));
    let saved = CalamityCheckpoint::decode(&placed).unwrap();
    replay.store.update(|world| {
        world.active_casts.remove_active(0);
        assert_eq!(world.units().holders(storms[1]), Some(active_holders - 1));
        saved.restore(world).unwrap();
        assert_eq!(world.units().holders(storms[1]), Some(active_holders));
    });
    assert_eq!(save(&replay), placed);
    for (elapsed, active) in [(3., true), (1., false), (1., false)] {
        let state = [(&live, storms[0]), (&replay, storms[1])].map(|(session, key)| {
            session.advance_casts(elapsed);
            session.store.inspect(|world| {
                assert_eq!(world.active_casts.is_active(HURRICANE), active);
                assert_eq!(world.units().holders(session.ids[0]), Some(1 + u32::from(active)));
                let storm = world.units().get(key).unwrap();
                assert_eq!(storm.unit.hit_points, if active { 70 } else { 0 });
                (world.unit_count(), world.units().holders(key), world.gameplay_seed())
            })
        });
        assert_eq!(state[0], state[1]);
        assert_eq!(save(&live), save(&replay));
    }
}

#[test]
fn volcano_launch_offsets_the_footprint_and_survives_exact_lifetime() {
    use ee_sim::world::effects::{EffectPlace, EffectRequest};
    use ee_sim::world::outputs::Output;
    let session = Session::disaster(VOLCANO);
    let place = EffectPlace::Placed { at: ee_base::math::types::Ge3DPoint::new(6., 6., 0.) };
    let request = EffectRequest { graphic_effect: session.store.shared().graphic_effects.id(0), place };
    assert_eq!(session.store.update(World::take_outputs).unwrap(), [Output::Effect { request, reserved: None }]);
    session.advance_casts(10.);
    session.check_disaster(VOLCANO, true, 0);
    assert!(session.store.update(World::take_outputs).is_none());
    session.advance_casts(1.);
    session.check_disaster(VOLCANO, false, 0);
}

#[test]
fn meteor_storm_keeps_separate_launch_and_sound_deadlines_without_a_renderer() {
    let session = Session::disaster(METEOR_STORM);
    session.advance_casts(100.);
    session.check_disaster(METEOR_STORM, true, 0);
    // The first launch draws two coordinates, the next interval, and a sound delay.
    session.advance_casts(1.);
    session.check_disaster(METEOR_STORM, true, 4);
    session.advance_casts(49.);
    session.check_disaster(METEOR_STORM, true, 4);
    // One launch even when two are due. Sound is still on cooldown.
    session.advance_casts(60.);
    session.check_disaster(METEOR_STORM, true, 7);
    session.advance_casts(90.);
    session.check_disaster(METEOR_STORM, false, 7);
}

#[path = "support/session.rs"]
mod support_session;
