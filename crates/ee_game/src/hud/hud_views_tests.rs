//! The HUD's reads over synthetic world/player/unit fixtures.

use ee_data::known;
use ee_sim::ids::{ClassId, TechnologyId};
use ee_sim::world::unit::Unit;

use super::*;
use crate::sim_world::WorldScope;

type FakeClass = ee_sim::world::unit_class::UnitClass;
type FakeStats = ee_sim::world::unit_class_upgrade::UnitClassUpgrade;

#[derive(Default)]
struct FakeWorld {
    rts: ee_sim::records::EeRtsWorldFields,
    fields: ee_sim::records::EeWorldFields,
}

/// A panel's call carries a scope without a World. The reads that go through a call must still find the local player
/// in the World they are given: the build buttons did nothing and the cursor never changed while they asked the scope.
#[test]
fn a_panels_call_finds_the_local_players_unit() {
    let mut world = ee_sim::World::new();
    let me = ee_sim::ids::PlayerId::new(1).unwrap();
    world.set_player(me, Box::new(ee_sim::world::Player::new()));
    let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    let unit = world.units_mut().get_mut(id).unwrap();
    unit.rts.player = Some(me);
    unit.rts.unit_id = 77;
    world.player_mut(me).unwrap().buckets[77] = ee_sim::records::EeRtsUnitBucket { first: Some(handle), count: 1 };
    let mut rts = EeRtsWorldFields { num_players: 2, ..Default::default() };
    rts.players[1] = world.player_key(me);
    let fields = EeWorldFields { current_player: 1, ..Default::default() };
    let records = ee_sim::world::view::PublishedWorld::standalone(rts, fields, Default::default(), Default::default());
    let _session = ee_sim::world::game_hooks::GameSession::publish(&mut world, records);

    let scope = WorldScope::outputs(&world);
    let mut call = crate::hud::hud_direct::FormCallHead::new(&scope);
    crate::ui_runtime::uit_direct::mf_unit_load(&mut call, 77, &world);
    assert_eq!(call.o.unit, Some(id));
    assert_eq!(player_unit(77, &world).map(|unit| unit.0), Some(handle));
    assert_eq!(current_player_index(&world), 1);
}

#[test]
fn armor_uses_the_stats_own_class_when_available() {
    let mut world = ee_sim::World::new();
    let class_id = ClassId::new(10);
    let base_id = ClassId::new(11);
    let mut class = FakeClass::new();
    class.fields.armor = [1, 2, 3, 4, 5, 6];
    world.unit_classes_mut().insert(class_id, class);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.unit_class = Some(class_id);
    let (id, _) = world.units_mut().insert(unit, false);
    let read = |world: &ee_sim::World| status_box_armor(id, ArmorKind::Missile, world);
    assert_eq!(read(&world), ArmorValues { class: 6, stat: 0., stats_class: 0 });

    let mut stats = FakeStats::new(Some(base_id));
    stats.fields.armor = [10., 20., 30., 40., 50., 60.5];
    let handle = world.register_upgrade(stats);
    world.units_mut().get_mut(id).unwrap().unit.stats = Some(handle);
    assert_eq!(read(&world), ArmorValues { class: 6, stat: 60.5, stats_class: 0 });

    let mut base = FakeClass::new();
    base.fields.armor = [7, 8, 9, 10, 11, 12];
    world.unit_classes_mut().insert(base_id, base);
    assert_eq!(read(&world), ArmorValues { class: 6, stat: 60.5, stats_class: 12 });
}

/// A two-unit selection of the local player (1): a land citizen (complex, on the map, cargo of one, a queue of two)
/// and an enemy's airport (player 2) without a complex unit.
#[test]
fn hud_reads_over_the_views() {
    let mut world = Box::<FakeWorld>::default();
    let me_id = ee_sim::ids::PlayerId::new(1).unwrap();
    let enemy_id = ee_sim::ids::PlayerId::new(2).unwrap();
    let citizen_cid = ee_sim::ids::ClassId::new(10);
    let airport_cid = ee_sim::ids::ClassId::new(11);
    let base_cid = ee_sim::ids::ClassId::new(12);

    let mut me = Box::new(ee_sim::world::Player::new());
    let mut enemy = Box::new(ee_sim::world::Player::new());
    me.rts.player_id = ee_sim::ids::PlayerId::new(1).unwrap();
    enemy.rts.player_id = ee_sim::ids::PlayerId::new(2).unwrap();
    enemy.saved.enemies[1] = 1;
    me.saved.resource_caps = [0, 0, 10, 20, 30, 40, 50];
    me.saved.game_result = 3;
    me.fields.queued.map.insert(
        ee_sim::ids::ClassId::new(7),
        (0.25, vec![EEImprovementKind::kImprovementRepair, EEImprovementKind::kImprovementRange]),
    );
    let [me_addr, enemy_addr] =
        ee_sim::world::game_hooks::with_world_mut(|w| [w.name_player(&mut me).raw(), w.name_player(&mut enemy).raw()]);
    world.rts.players[1] = ee_sim::ids::PlayerHandle::from_raw(me_addr);
    world.rts.players[2] = ee_sim::ids::PlayerHandle::from_raw(enemy_addr);
    world.fields.current_player = 1;
    world.fields.in_cinematic = true;
    let _world = with_test_world(&world.rts, &world.fields);

    let mut citizen_class = FakeClass::new();
    citizen_class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    citizen_class.fields.unit_type = ClassId::new(7);
    citizen_class.fields.l294 = -5;
    citizen_class.fields.commands = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    citizen_class.fields.name_string_id = 4321;
    citizen_class.fields.hit_points = 25;
    citizen_class.fields.transport_capacity = 2;
    citizen_class.fields.upgrades_gun_armor = true;
    let mut base_class = FakeClass::new();
    base_class.fields.attack = 9;
    base_class.fields.range = 1.5;
    let mut stats = FakeStats::new(Some(base_cid));
    stats.links.button = ee_sim::ids::ButtonHandle::from_raw(0xb00);
    stats.fields.max_hit_points = 40;
    stats.fields.build_time_scale = 0.0;
    stats.fields.attack = 3.25;
    stats.fields.power = 11;
    let mut airport_class = FakeClass::new();
    airport_class.fields.unit_type = known::unit::B_AIRPORT;
    airport_class.fields.category = EEUnitCategory::kUnitCategoryGate;

    let mut map = Box::new(ee_sim::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (tile_idx, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(tile_idx));

    ee_sim::world::game_hooks::with_world_mut(|w| {
        w.set_player(me_id, me);
        w.set_player(enemy_id, enemy);
        w.unit_classes_mut().insert(citizen_cid, citizen_class);
        w.unit_classes_mut().insert(airport_cid, airport_class);
        w.unit_classes_mut().insert(base_cid, base_class);
        w.install_map(map);
    });

    let stats_handle = ee_sim::world::game_hooks::with_world_mut(|w| w.register_upgrade(stats));
    let (cargo_id, cargo_h) = ee_sim::world::game_hooks::with_world_mut(|w| {
        w.units_mut().insert(
            {
                let mut u = Box::new(Unit::new(true));
                u.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
                u
            },
            false,
        )
    });
    let (citizen_id, citizen_h) = ee_sim::world::game_hooks::with_world_mut(|w| {
        w.units_mut().insert(
            {
                let mut u = Box::new(Unit::new(true));
                u.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
                u.rts.tile_node = Some(ee_sim::ids::UnitId::from_parts(1, u32::MAX));
                u.rts.player = Some(me_id);
                u.unit.unit_class = Some(citizen_cid);
                u.unit.stats = Some(stats_handle);
                u.rts.unit_id = 77;
                u.rts.tile_xy = Some([5, -3]);
                u.unit.hit_points = 19;
                u.complex.production_time = 1234;
                u.complex.current_research = Some(TechnologyId::new(-1));
                u.complex.power = 6;
                u.complex.cargo = vec![Some(cargo_id)];
                u.complex.build_queue = vec![
                    ee_sim::world::unit_fields::EeUnitsProductionEntry {
                        technology: ee_sim::ids::TechnologyId::new(101),
                        flag: 0,
                    },
                    ee_sim::world::unit_fields::EeUnitsProductionEntry {
                        technology: ee_sim::ids::TechnologyId::new(202),
                        flag: 0,
                    },
                ];
                u
            },
            false,
        )
    });
    ee_sim::world::game_hooks::with_world_mut(|w| {
        w.units_mut().get_mut(citizen_id).unwrap().unit.complex_unit = Some(citizen_id)
    });
    let (airport_id, airport_h) = ee_sim::world::game_hooks::with_world_mut(|w| {
        w.units_mut().insert(
            {
                let mut u = Box::new(Unit::new(false));
                u.rts.object_kind = ee_sim::units::kinds::ObjectKind::Unit;
                u.rts.player = Some(enemy_id);
                u.unit.unit_class = Some(airport_cid);
                u.unit.stats = Some(stats_handle);
                u
            },
            false,
        )
    });
    {
        ee_sim::world::game_hooks::with_world(|w| {
            let v = UnitView::from_world_id(w, citizen_id).expect("arena citizen view");
            assert_eq!((v.id(), v.hit_points(), v.complex_key()), (77, 19, Some(citizen_h)));
            assert_eq!(v.complex_unit_in(w).map(|u| u.id()), Some(77));
        });
    }
    let selection: Vec<usize> = vec![citizen_h.raw(), airport_h.raw()];
    let units: Vec<_> = selection.iter().map(|&u| ee_sim::ids::UnitHandle::from_raw(u).unwrap()).collect();
    let group = ee_sim::world::game_hooks::with_world_mut(|w| {
        let group = ee_sim::units::group_obj::detached(w, &units);
        let me = w.player_mut(me_id).unwrap();
        me.objects.upgrades = vec![Some(stats_handle)];
        me.objects.selected_group = Some(group);
        me.objects.selected_viewed_unit = Some(airport_h);
        group
    });
    {
        use crate::ui_runtime::uit_direct::{portrait_build_scale, portrait_unit_alive};
        let [unit, airport] = [citizen_h, airport_h];
        assert!(ee_sim::world::game_hooks::with_world(|sim_world| portrait_unit_alive(unit, sim_world)));
        assert!(!ee_sim::world::game_hooks::with_world(|sim_world| portrait_unit_alive(airport, sim_world)));
        let id = ee_sim::world::game_hooks::with_world_mut(|w| w.tech_mut().new_node(false));
        assert_eq!(ee_sim::world::game_hooks::with_world(|sim_world| portrait_build_scale(unit, id, sim_world)), None);
        ee_sim::world::game_hooks::with_world_mut(|w| {
            let s = w.tech_mut();
            let data = s.new_data();
            s.fields_mut(id).data = Some(data);
            let d = s.node_data_mut(id).unwrap();
            d.fields.unit_class = Some(ee_sim::ids::ClassId::default());
            d.fields.makes_unit = false;
        });
        assert_eq!(ee_sim::world::game_hooks::with_world(|sim_world| portrait_build_scale(unit, id, sim_world)), None);
        ee_sim::world::game_hooks::with_world_mut(|w| w.tech_mut().node_data_mut(id).unwrap().fields.makes_unit = true);
        assert_eq!(
            ee_sim::world::game_hooks::with_world(|sim_world| portrait_build_scale(unit, id, sim_world)),
            Some(0.0)
        );
        assert_eq!(
            ee_sim::world::game_hooks::with_world(|sim_world| portrait_build_scale(airport, id, sim_world)),
            None
        );
        ee_sim::world::game_hooks::with_world_mut(|w| {
            let s = w.tech_mut();
            s.delete_data(id);
            s.remove_node(id);
        });
        assert_eq!(ee_sim::world::game_hooks::with_world(|sim_world| portrait_build_scale(unit, id, sim_world)), None);
    }
    let citizen_unit = citizen_h;
    let c = citizen_h.raw() as i64;
    let p = airport_h.raw() as i64;

    let scope = WorldScope::read();
    let mut form = crate::hud::hud_direct::FormCallHead::new(&scope);
    let selection_read = ee_sim::world::game_hooks::with_world(|world| cursor_selection(None, world))
        .expect("the local player has a selected group");
    assert_eq!(selection_read.player, Some(me_id));
    assert_eq!(selection_read.group, Some(group));
    assert_eq!(ee_sim::world::game_hooks::with_world(|world| selection_read.first_unit(world)), Some(citizen_h));
    assert_eq!(ee_sim::world::game_hooks::with_world(local_player_id), ee_sim::ids::PlayerId::new(1));
    assert_eq!(ee_sim::world::game_hooks::with_world(|sim_world| hot_key_group(u32::MAX, sim_world)), None);
    assert_eq!(
        ee_sim::world::game_hooks::with_world(|sim_world| computer_player(PlayerId::new(1).unwrap(), sim_world)),
        None
    );
    assert_eq!(
        ee_sim::world::game_hooks::with_world(|sim_world| portrait_queue(citizen_unit, sim_world)),
        (Some(EEImprovementKind::kImprovementRepair), 0.25)
    );
    assert_eq!(ee_sim::world::game_hooks::with_world(|sim_world| portrait_queue(airport_h, sim_world)), (None, 0.0));
    ee_sim::world::game_hooks::with_world_mut(|w| {
        w.player_mut(me_id).unwrap().fields.queued.map.get_mut(&ee_sim::ids::ClassId::new(7)).unwrap().1.clear();
    });
    assert_eq!(
        ee_sim::world::game_hooks::with_world(|sim_world| portrait_queue(citizen_unit, sim_world)),
        (None, 0.25)
    );

    // the main panel group
    ee_sim::world::game_hooks::with_world(|world| {
        assert!(in_cinematic(world));
        let panel = |handle: i64| PanelUnit(UnitHandle::from_u64(handle as u64).unwrap());
        let (citizen, airport) = (panel(c), panel(p));
        assert_eq!(viewed_unit(world), Some(airport));
        assert_eq!(citizen.hit_points(world), 19);
        assert_eq!(citizen.id(world), 77);
        let traits = UnitTraits { complex: true, local: true, land_citizen: true, market: false };
        assert_eq!(citizen.traits(world), traits);
        assert_eq!(airport.traits(world), UnitTraits::default());
        assert_eq!(citizen.class_value(world), -5);
        assert!(!citizen.is_airport(world));
        assert!(citizen.is_local(world));
        assert_eq!(citizen.class_command(8, world), 9);
        assert!(citizen.on_map_and_local(world));
        assert!(!airport.on_map_and_local(world));
        assert!(citizen.is_worker(world));
        assert_eq!(citizen.production_len(world), 2);
        assert_eq!(citizen.production_technology(1, world), Some(TechnologyId::new(202)));
    });

    // the icon bar, the portrait, the improvement and command buttons
    ee_sim::world::game_hooks::with_world(|world| {
        assert_eq!(icon_count(world), 2);
        let citizen = selected_icon(0, world).unwrap();
        assert_eq!(citizen.0.raw_u64(), c as u64);
        assert_eq!(citizen.cargo_count(world), 1);
        assert_eq!(citizen.cargo(0, world).unwrap().0.raw_u64(), cargo_h.raw_u64());
        assert_eq!(citizen.unit_type(world), ClassId::new(7));
        assert_eq!(citizen.id(world).raw(), 77);
        assert_eq!(citizen.tile(world), (5, -3));
        assert_eq!(citizen.icon(world), (ButtonHandle::from_raw(0xb00), 19.0 / 40.0));
    });
    ee_sim::world::game_hooks::with_world(|world| {
        assert!(portrait_local(citizen_unit, world));
        assert_eq!(portrait_production(citizen_unit, world), 1234);
        assert_eq!(portrait_research(citizen_unit, world), Some(TechnologyId::new(-1)));
    });
    assert_eq!(ee_sim::world::game_hooks::with_world(|w| selected_icon(0, w)).unwrap().0, citizen_h);
    assert_eq!(ee_sim::world::game_hooks::with_world(icon_count), 2);
    ee_sim::world::game_hooks::with_world(|w| {
        use crate::hud::status_button_calls::{class_is_gate, class_name_id, class_present};
        assert_eq!(group_unit_type(1, w), Some(known::unit::B_AIRPORT));
        assert_eq!(group_unit_type(2, w), None);
        let [citizen, airport] = [citizen_cid, airport_cid];
        assert!(!class_present(&form, citizen, w));
        form.owner = Some(crate::sim_world::cell());
        assert!(class_present(&form, citizen, w));
        assert!(class_is_gate(&form, airport, w));
        assert_eq!(class_name_id(&form, citizen, w), 4321);
        assert!(!class_present(&form, ee_sim::ids::ClassId::new(u16::MAX), w));
    });

    // the main form
    assert!(ee_sim::world::game_hooks::with_world(has_player));
    assert_eq!(ee_sim::world::game_hooks::with_world(|w| resource(Resource::Wood, w)), 20);
    assert_eq!(ee_sim::world::game_hooks::with_world(game_result), 3);
    assert!(!ee_sim::world::game_hooks::with_world(victory_enabled));

    // the box selection's, the command's and the mouse modes' reads (round 6)
    {
        ee_sim::world::game_hooks::with_world(|world| {
            let unit = |handle: i64| UnitHandle::from_u64(handle as u64).unwrap();
            assert!(own_live(unit(c), world));
            assert!(!own_live(unit(p), world));
            let has_complex = |handle: i64| {
                UnitView::from_world_handle(world, unit(handle)).is_some_and(|u| u.complex_key().is_some())
            };
            assert!(has_complex(c));
            assert!(!has_complex(p));
            assert!(selection_takes_facing(world));
            assert_eq!(with_group(world, |selected| selected.len()), Some(2));
            let category = |i| {
                let unit = with_group(world, |selected| selected.unit_key(i)).flatten().unwrap();
                category(&UnitView::from_world_handle(world, unit).unwrap())
            };
            assert_eq!(category(0), Some(EEUnitCategory::kUnitCategoryLandCitizen));
            assert_eq!(category(1), Some(EEUnitCategory::kUnitCategoryGate));
        });
        form.o.first = Some(citizen_id);
        ee_sim::world::game_hooks::with_world(|world| {
            form.o.picked = None;
            assert_eq!(Targets { call: &form, world }.picked_id(), None);
            form.o.picked = Some(airport_id);
            assert!(!Targets { call: &form, world }.picked_has_complex());
            form.o.picked = Some(citizen_id);
            let targets = Targets { call: &form, world };
            assert_eq!(targets.picked_id(), Some(SavedUnitId::new(77)));
            assert_eq!(targets.first_complex_id(), Some(SavedUnitId::new(77)));
            assert_eq!(targets.picked_tile(), [5, -3]);
            assert!(targets.picked_has_complex());
            assert!(!targets.picked_built());
            assert!(targets.picked_same_player());
            assert!(!targets.picked_is_wall());
            assert!(targets.first_alive());
            assert!(targets.first_has_complex());
            assert!(!targets.first_can_rally());
        });
    }

    // the status box's view: the class's, the stats', the stats' class's values; the enemy is not friendly
    let v =
        ee_sim::world::game_hooks::with_world(|sim_world| status_box_view(Some(citizen_unit), true, true, sim_world));
    assert_eq!(
        (v.category, v.unit_type, v.class_hit_points, v.hit_points),
        (EEUnitCategory::kUnitCategoryLandCitizen, ClassId::new(7), 25, 19)
    );
    assert_eq!((v.max_hit_points, v.stats_attack, v.stats_class_attack, v.stats_class_range), (40, 3.25, 9, 1.5));
    assert_eq!(v.upgrades_armor, [false, false, false, true, false, false]);
    assert!(v.friendly && v.complex && v.two_bars);
    assert_eq!((v.power, v.stats_power, v.complex_class_transport), (6, 11, 2));
    let (_, enemy_box_h) = ee_sim::world::game_hooks::with_world_mut(|w| {
        w.units_mut().insert(
            {
                let mut u = Box::new(Unit::new(false));
                u.rts.object_kind = ee_sim::units::kinds::ObjectKind::Unit;
                u.rts.player = Some(enemy_id);
                u.unit.unit_class = Some(citizen_cid);
                u.unit.stats = Some(stats_handle);
                u
            },
            false,
        )
    });
    let e =
        ee_sim::world::game_hooks::with_world(|sim_world| status_box_view(Some(enemy_box_h), false, true, sim_world));
    assert!(!e.friendly && !e.complex && !e.two_bars);
    assert!(
        ee_sim::world::game_hooks::with_world(|sim_world| status_box_view(Some(enemy_box_h), false, false, sim_world))
            == EeScreensHudUnit { friendly: false, ..e }
    );
    // the read view's airport question: player 2 has none selected, player 1 has the airport in its selection
    ee_sim::world::game_hooks::with_world(|w| {
        let screen = ScreenWorld::new(w);
        let world = screen.hud().unwrap();
        assert!(screen.in_cinematic());
        {
            let mut replaced = world.fields;
            replaced.in_cinematic = false;
            replaced.current_player = -1;
            let _replacement = with_test_world(&world.rts, &replaced);
            assert!(!screen.in_cinematic());
            assert!(screen.hud().unwrap().current_player().is_none());
        }
        assert!(screen.in_cinematic());
        let owner = unit_owner(crate::gamecpp::records::UnitKey::Id(citizen_id), |_, _, player| Some(player.id()), w);
        assert_eq!(owner, Some(1));
        {
            let world = ScreenWorld::new(w).hud().unwrap();
            assert!(world.current_player().is_some_and(|p| airport_selected(p, w)));
            assert!(world.player(1).is_some_and(|p| airport_selected(p, w)));
            assert!(!world.player(2).is_some_and(|p| airport_selected(p, w)));
            assert!(!world.player(17).is_some_and(|p| airport_selected(p, w)));
        }
        {
            assert_eq!(of_current_player(w, |player| (player.id(), airport_selected(player, w))), Some((1, true)));
            assert_eq!((world_state(w).current_player, world_state(w).has_player), (1, true));
            let mut replaced = world.fields;
            replaced.current_player = 17;
            let _replacement = with_test_world(&world.rts, &replaced);
            assert_eq!(of_current_player(w, |player| player.id()), None);
            assert_eq!((world_state(w).current_player, world_state(w).has_player), (17, false));
        }
    });

    // the diplomacy form's player: the enemy's enemies, resources from food on, the tribute fee
    ee_sim::world::game_hooks::with_world_mut(|w| {
        let enemy = w.player_mut(enemy_id).unwrap();
        enemy.saved.resource_caps = [9, 9, 1, 2, 3, 4, 5];
        enemy.saved.send_chat_message[4] = true;
        enemy.fields.tribute_fee = 0.25;
        enemy.rts.slot = 3;
    });
    let d = ee_sim::world::game_hooks::with_world(|sim_world| {
        diplomacy_player(PlayerId::new(2).unwrap(), || true, sim_world)
    })
    .unwrap();
    assert_eq!(
        (d.player_id.raw(), d.has_slot, d.human, d.resources, d.enemies[1]),
        (2, true, true, [1, 2, 3, 4, 5], 1)
    );
    assert!(d.send_chat[4] && !d.send_chat[3] && d.tribute_fee == 0.25);
    assert!(ee_sim::world::game_hooks::with_world(|sim_world| diplomacy_player(
        PlayerId::new(5).unwrap(),
        || true,
        sim_world
    ))
    .is_none());

    // the hot keys' snapshot: the citizen (alive, on a tile, selected, carried, with a goal) then a dead unit
    // without a complex unit; the aircraft's distance from the target
    let goal = ee_sim::world::game_hooks::with_world_mut(|w| {
        let g = ee_sim::units::goal_obj::goal_new_in(w, ee_sim::unit_ids::EEUnitGoalKind::kGoalLoadTransport, false, 0);
        ee_sim::units::goal_obj::goal_set_id_in(w, g, 3);
        g
    });
    let container_id = ee_sim::world::game_hooks::with_world_mut(|w| {
        let (id, _) = w.units_mut().insert(
            {
                let mut u = Box::new(Unit::new(true));
                u.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
                u.physical_model.location.m[0][3] = 4.0;
                u.physical_model.location.m[1][3] = 6.0;
                u
            },
            false,
        );
        id
    });
    {
        let t = WorldScope::read();
        let location = t.token().with_unit(container_id, |u| u.location()).expect("arena container view");
        assert_eq!(location, [4.0, 6.0, 0.0]);
    }
    let dead_id = ee_sim::world::game_hooks::with_world_mut(|w| {
        let (id, _) = w.units_mut().insert(
            {
                let mut u = Box::new(Unit::new(false));
                u.rts.object_kind = ee_sim::units::kinds::ObjectKind::Unit;
                u.rts.unit_id = 88;
                u
            },
            false,
        );
        id
    });
    ee_sim::world::game_hooks::with_world_mut(|w| {
        let action = ee_sim::units::script::fixture_command(w, ee_sim::unit_ids::EEUnitActionID::kActionFly);
        let citizen = w.units_mut().get_mut(citizen_id).unwrap();
        citizen.rts.next = Some(dead_id);
        citizen.rts.tile = Some(ee_sim::ids::TilePos::new(0, 0));
        citizen.complex.goal_state = Some(goal);
        citizen.complex.command = Some(action);
        citizen.complex.container = Some(container_id);
        citizen.complex.is_commandable = true;
        citizen.rts.tile_xy = None;
    });
    ee_sim::world::game_hooks::with_world_mut(|w| {
        w.upgrade_mut(stats_handle).unwrap().fields.max_velocity = 2.5;
        w.player_mut(me_id).unwrap().objects.first_unit = Some(citizen_h);
    });
    let mut keep = Vec::new();
    let units =
        ee_sim::world::game_hooks::with_world(|sim_world| hot_key_units(true, [1.0, 2.0], &mut keep, sim_world));
    assert_eq!(keep, vec![Some(citizen_id), None]);
    assert_eq!(units.len(), 2);
    let u = units[0];
    assert_eq!(
        (u.unit_id, u.complex_id, u.unit_type, u.category),
        (77, 77, ClassId::new(7), EEUnitCategory::kUnitCategoryLandCitizen)
    );
    assert!(u.has_complex && u.alive && u.on_tile && u.selected && u.c_commandable && u.c_contained);
    assert!(!u.c_on_tile && !u.c_disabled && !u.c_has_previous_part);
    assert_eq!(
        (u.max_velocity, u.c_goal_kind, u.c_max_hit_points, u.command),
        (
            2.5,
            Some(Some(ee_sim::unit_ids::EEUnitGoalKind::kGoalLoadTransport)),
            40,
            ee_sim::unit_ids::EEUnitActionID::kActionFly
        )
    );
    assert_eq!(u.distance, 9.0 + 16.0);
    assert_eq!(units[1], EeScreensHotKeyUnit { unit_id: 88, ..Default::default() });
    assert_eq!(
        ee_sim::world::game_hooks::with_world(|sim_world| hot_key_units(false, [0.0; 2], &mut keep, sim_world))[0]
            .distance,
        0.0
    );

    // A stale next link ends the walk. The removed record must
    // not leave an extra ID in the companion list.
    assert!(ee_sim::world::game_hooks::with_world_mut(|w| w.units_mut().remove(dead_id).is_some()));
    assert_eq!(
        ee_sim::world::game_hooks::with_world(|sim_world| hot_key_units(true, [1.0, 2.0], &mut keep, sim_world)),
        vec![u]
    );
    assert_eq!(keep, vec![Some(citizen_id)]);

    // the sends' reads: the current player's index, a unit's id
    assert_eq!(
        (
            ee_sim::world::game_hooks::with_world(current_player_index),
            ee_sim::world::game_hooks::with_world(|sim_world| unit_id(citizen_unit, sim_world)),
            ee_sim::world::game_hooks::with_world(|sim_world| unit_id(
                UnitHandle::from_u64(u64::MAX).unwrap(),
                sim_world
            ))
        ),
        (1, 77, 0)
    );

    // no current player, no group
    world.fields.current_player = 3;
    let _missing_player = with_test_world(&world.rts, &world.fields);
    assert!(!ee_sim::world::game_hooks::with_world(has_player));
    assert_eq!(ee_sim::world::game_hooks::with_world(icon_count), 0);
    assert_eq!(ee_sim::world::game_hooks::with_world(|w| selected_icon(0, w)), None);
    assert!(ee_sim::world::game_hooks::with_world(|sim_world| hot_key_units(false, [0.0; 2], &mut keep, sim_world))
        .is_empty());
    // SAFETY: the test's group
    ee_sim::world::game_hooks::with_world_mut(|w| {
        ee_sim::units::group_obj::free_detached(w, group);
        w.player_mut(me_id).unwrap().objects.upgrades.clear();
        w.units_mut().remove(cargo_id);
        w.units_mut().remove(container_id);
    });
    // Nested callbacks may have removed the picked object while the action
    // remains live. The old ID must not be converted into a replacement handle.
    form.o.picked = Some(cargo_id);
    assert_eq!(ee_sim::world::game_hooks::with_world(|world| Targets { call: &form, world }.picked_id()), None);
    ee_sim::world::game_hooks::with_world_mut(|w| w.remove_upgrade(stats_handle)).unwrap();
    assert!(
        ee_sim::world::game_hooks::with_world(|sim_world| status_box_view(Some(citizen_unit), true, true, sim_world))
            == EeScreensHudUnit::default()
    );
    drop(selection);
}
