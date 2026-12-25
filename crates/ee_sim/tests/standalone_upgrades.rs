//! Full progression keeps the destination's class and media bindings while
//! restoring the live upgrade records before unit installation.
use ee_sim::{
    ids::{AreaEffectId, ClassId, GraphicObjectHandle, PlayerId, SavedUnitId, StatsHandle},
    units::{
        kinds::ObjectKind,
        tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server},
        upgrade_media::MediaLink,
    },
    wide_text::WideText,
    world::{
        game_hooks::WorldStore, stats_fields::EeUnitsUnitClassUpgradeFields as Fields, Unit, UnitClass,
        UnitClassUpgrade,
    },
    World,
};

fn model(handle: GraphicObjectHandle) -> MediaLink {
    MediaLink::Model(handle)
}

fn player(slot: u8) -> PlayerId {
    PlayerId::new(slot).unwrap()
}

fn sections() -> MatchSections<'static> {
    MatchSections { units: MatchUnits::All, round: None, ai: false, terrain: false }
}

fn bind(world: &mut World) -> [StatsHandle; 2] {
    let handles = [5, 9].map(|kind| {
        let id = ClassId::new(kind);
        let mut class = UnitClass::new();
        class.fields.unit_type = ClassId::new(kind);
        class.fields.is_complex = 1;
        world.unit_classes_mut().insert(id, class);
        world.register_upgrade(UnitClassUpgrade::new(Some(id)))
    });
    // One shared definition, one seat-specific record and sparse holes.
    for id in [player(1), player(3)] {
        let table = &mut world.player_mut(id).unwrap().objects.upgrades;
        table.resize(10, None);
        table[5] = Some(handles[0]);
        if id == player(3) {
            table[9] = Some(handles[1]);
        }
    }
    handles
}

fn fixture() -> (World, [StatsHandle; 2]) {
    fixture_after(0)
}

/// Two worlds number their records alike, so a destination leaves out the first serials: a handle of the source is then
/// foreign to it.
fn fixture_after(serial: u32) -> (World, [StatsHandle; 2]) {
    let mut world = World::new();
    world.skip_handles(serial);
    let mut first = Seat::human(player(1));
    first.next_unit = 2;
    Roster { seats: vec![first, Seat::human(player(3))], teams: vec![] }.install(&mut world).unwrap();
    world.set_standalone_rate(4, 1.);
    world.restore_gameplay_seed(741);
    world.start_offline_projectiles();
    let handles = bind(&mut world);
    drop(world.take_outputs());
    (world, handles)
}

fn save(world: World) -> Result<Vec<u8>, &'static str> {
    MatchArchive::save_with_progress(&WorldStore::new(world), &Server::default(), sections())
}

#[test]
fn upgrades_precede_health_and_stats_binding_and_survive_turn_restore() {
    let (mut source, [stats, _]) = fixture();
    source.upgrade_mut(stats).unwrap().fields.max_hit_points = 150;
    let id = SavedUnitId::from_parts(player(1), 1);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.object_kind = ObjectKind::ComplexUnit;
    unit.rts.player = Some(player(1));
    unit.rts.unit_id = id.raw();
    unit.unit.hit_points = 75;
    unit.unit.stats = Some(stats);
    unit.unit.unit_class = Some(ClassId::new(5));
    let (key, handle) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    source.units_mut().register_saved_id(id, key);
    let seat = source.player_mut(player(1)).unwrap();
    seat.rts.unit_count = 1;
    seat.objects.first_unit = Some(handle);
    seat.objects.last_unit = seat.objects.first_unit;
    seat.buckets[1].first = Some(handle);
    seat.buckets[1].count = 1;
    let bytes = save(source).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut world = World::new();
    archive.roster.install(&mut world).unwrap();
    let [target, _] = bind(&mut world);
    let units = archive.units.as_ref().unwrap();
    assert!(units.install(&mut world).is_err());
    assert!(world.units().is_empty());
    archive.install_progress(&mut world).unwrap();
    units.install(&mut world).unwrap();
    assert_eq!(world.upgrade(target).unwrap().fields.max_hit_points, 150);
    let restored = world.units().get(world.units().id_by_saved(id).unwrap()).unwrap();
    assert_eq!(restored.unit.stats, Some(target));
    assert_eq!(restored.unit.hit_points, 75);
    let destination = WorldStore::new(world);
    let server = archive.restore_turn(&destination, None).unwrap();
    assert_eq!(MatchArchive::save_with_progress(&destination, &server, sections()).unwrap(), bytes);
}

#[test]
fn upgrade_records_rebind_shared_slots() {
    let (mut source, [first, last]) = fixture();
    let upgrade = source.upgrade_mut(first).unwrap();
    upgrade.levels[15] = 3;
    upgrade.total_cost = 6;
    upgrade.name_mut().assign_bytes(b"Siege \xff");
    upgrade.fields = Fields {
        attack: f32::from_bits(0x7fc01234),
        range: -0.,
        inverse_max_velocity: f32::INFINITY,
        armor: [0., 1., 2., 3., 4., 5.],
        terrain_mask: 0xffff_4000,
        max_hit_points: 115,
        gather_times: [7, 6, 5, 4, 3, 2, 1],
        area_effect_templates: [-1, 5, 3, -1].map(AreaEffectId::new),
        is_initialized: true,
        can_fire_over_walls: true,
        ..Fields::default()
    };
    *source.upgrade_mut(last).unwrap().name_mut() = WideText::null();
    let store = WorldStore::new(source);
    let bytes = MatchArchive::save_with_progress(&store, &Server::default(), sections()).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut dest, [a, b]) = fixture_after(9);
    assert_ne!(first, a);
    let upgrade = dest.upgrade_mut(a).unwrap();
    upgrade.links.set_media(model(GraphicObjectHandle::from_raw(97).unwrap()));
    archive.install_progress(&mut dest).unwrap();
    let upgrade = dest.upgrade(a).unwrap();
    assert_eq!(upgrade.links.model, None);
    assert_eq!(upgrade.fields.attack.to_bits(), 0x7fc01234);
    assert_eq!(upgrade.fields.range.to_bits(), (-0f32).to_bits());
    assert_eq!(upgrade.fields.inverse_max_velocity, f32::INFINITY);
    assert_eq!(upgrade.fields.max_hit_points, 115);
    assert_eq!(upgrade.fields.armor, [0., 1., 2., 3., 4., 5.]);
    assert_eq!(upgrade.fields.gather_times, [7, 6, 5, 4, 3, 2, 1]);
    assert_eq!(upgrade.fields.area_effect_templates, [-1, 5, 3, -1].map(AreaEffectId::new));
    assert_eq!(upgrade.fields.terrain_mask, 0xffff_4000);
    assert!(upgrade.fields.is_initialized && upgrade.fields.can_fire_over_walls);
    assert_eq!(upgrade.name().bytes(), b"Siege \xff");
    assert_eq!((upgrade.levels[15], upgrade.total_cost), (3, 6));
    assert!(dest.upgrade(b).unwrap().name().is_null());
    assert_eq!(save(dest).unwrap(), bytes);
}

#[test]
fn a_mismatched_last_class_or_alias_rejects_all_upgrades_before_installing() {
    let (mut source, [first, _]) = fixture();
    source.upgrade_mut(first).unwrap().total_cost = 29;
    let bytes = save(source).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut dest, [a, b]) = fixture();
    dest.class_mut(ClassId::new(9)).unwrap().fields.unit_type = ClassId::new(4321);
    assert_eq!(archive.install_progress(&mut dest), Err("upgrade definition differs"));
    assert_eq!(dest.upgrade(a).unwrap().total_cost, 0);
    dest.player_mut(player(3)).unwrap().objects.upgrades[5] = Some(b);
    assert_eq!(archive.install_progress(&mut dest), Err("upgrade table bindings differ"));
    assert_eq!(dest.upgrade(a).unwrap().total_cost, 0);
}

#[test]
fn upgrade_sections_reject_truncation_bad_flags_and_unbound_records() {
    let mut bytes = save(fixture().0).unwrap();
    assert!(MatchArchive::decode(&bytes[..bytes.len() - 1]).is_err());
    let start = bytes.windows(5).position(|b| b == b"EEUP\x02").unwrap();
    let size = u32::from_le_bytes(bytes[start - 4..start].try_into().unwrap()) as usize;
    let flag = start + size - 1;
    let original = bytes[flag];
    bytes[flag] = 2;
    assert_eq!(MatchArchive::decode(&bytes).err(), Some("invalid upgrade flag"));
    bytes[flag] = original;
    // First table entry cannot refer to an as-yet unnumbered record.
    bytes[start + 11..start + 15].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(MatchArchive::decode(&bytes).err(), Some("invalid upgrade record reference"));
    let (mut world, [first, _]) = fixture();
    world.remove_upgrade(first);
    assert_eq!(save(world), Err("missing installed upgrade"));
}

#[test]
fn legacy_match_sections_leave_prepared_tables_intact() {
    let bytes = MatchArchive::save(&WorldStore::new(fixture().0), &Server::default(), sections()).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut world, [first, _]) = fixture();
    world.upgrade_mut(first).unwrap().total_cost = 9;
    archive.install_progress(&mut world).unwrap();
    assert_eq!(world.upgrade(first).unwrap().total_cost, 9);
}

fn graphics(world: &mut World, spare: usize, media: [i32; 2]) -> [GraphicObjectHandle; 2] {
    use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicTable};
    let mut table = GraphicTable::default();
    for _ in 0..spare {
        table.push(GraphicDefinition::default());
    }
    let handles = [(media[0], 40), (media[1], 120)].map(|(id, frame_time)| {
        let mut row = GraphicDefinition::default();
        row.fields.media_index = id;
        row.fields.frame_times[0] = frame_time;
        table.push(row).unwrap()
    });
    let mut data = (**world.data()).clone();
    data.media = std::iter::once(0).chain(handles.map(GraphicObjectHandle::raw)).collect();
    world.install_graphics(table);
    world.install_data(data.into());
    handles
}

#[test]
fn upgraded_animation_uses_the_saved_slot_even_when_media_ids_repeat() {
    use ee_sim::units::uc_anim::UnitGraphic;

    let (mut source, [shared, private]) = fixture();
    let [original, researched] = graphics(&mut source, 0, [37, 37]);
    source.upgrade_mut(shared).unwrap().links.set_media(model(researched));
    source.upgrade_mut(private).unwrap().links.set_media(model(original));
    let store = WorldStore::new(source);
    let bytes = MatchArchive::save_with_progress(&store, &Server::default(), sections()).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut dest, [shared, private]) = fixture_after(9);
    let [first, second] = graphics(&mut dest, 3, [37, 37]);
    assert_ne!(second, researched);
    dest.upgrade_mut(shared).unwrap().links.set_media(model(first));
    archive.install_progress(&mut dest).unwrap();
    for seat in [player(1), player(3)] {
        let mut unit = Unit::new(true);
        let handle = dest.player(seat).unwrap().objects.upgrades[5];
        assert_eq!(handle, Some(shared));
        unit.unit.stats = handle;
        let model = UnitGraphic::read(&dest, &unit).model();
        assert_eq!(model, Some(second));
        assert_eq!(dest.graphics().fields(model).unwrap().frame_times[0], 120);
    }
    assert_eq!(dest.upgrade(private).unwrap().links.model, Some(first));
    assert_eq!(save(dest).unwrap(), bytes);
}

#[test]
fn wrong_or_aliased_last_graphic_rejects_the_entire_upgrade_section() {
    let (mut source, [a, b]) = fixture();
    let [first, second] = graphics(&mut source, 0, [37, 37]);
    source.upgrade_mut(a).unwrap().total_cost = 22;
    source.upgrade_mut(a).unwrap().links.set_media(model(first));
    source.upgrade_mut(b).unwrap().links.set_media(model(second));
    let bytes = save(source).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut dest, [a, _]) = fixture();
    graphics(&mut dest, 3, [37, 38]);
    assert_eq!(archive.install_progress(&mut dest), Err("upgrade model mismatch"));
    let mut data = (**dest.data()).clone();
    data.media[2] = data.media[1];
    dest.install_data(data.into());
    assert_eq!(archive.install_progress(&mut dest), Err("upgrade model mismatch"));
    assert_eq!(dest.upgrade(a).unwrap().total_cost, 0);
    assert_eq!(dest.upgrade(a).unwrap().links.model, None);
    dest.upgrade_mut(a).unwrap().links.set_media(model(GraphicObjectHandle::from_raw(97).unwrap()));
    assert_eq!(save(dest), Err("unlisted upgrade model"));
}

#[test]
fn version_one_upgrade_records_keep_the_prepared_animation() {
    let mut bytes = save(fixture().0).unwrap();
    let start = bytes.windows(5).position(|b| b == b"EEUP\x02").unwrap();
    let size = u32::from_le_bytes(bytes[start - 4..start].try_into().unwrap());
    // Two unique upgrades with no assigned model. Remove the two presence
    // flags to reproduce the complete v1 record layout.
    let end = start + size as usize;
    bytes.drain(end - 2..end);
    bytes[start - 4..start].copy_from_slice(&(size - 2).to_le_bytes());
    bytes[start + 4] = 1;
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut dest, [a, _]) = fixture();
    let [first, _] = graphics(&mut dest, 3, [37, 38]);
    dest.upgrade_mut(a).unwrap().links.set_media(model(first));
    archive.install_progress(&mut dest).unwrap();
    assert_eq!(dest.upgrade(a).unwrap().links.model, Some(first));
}
