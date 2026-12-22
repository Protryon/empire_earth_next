//! Full progression keeps the destination's class and media bindings while
//! restoring the live upgrade records before unit installation.
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId, StatsHandle},
    units::{
        kinds::EE_OBJECT_COMPLEX_UNIT,
        player_objects::UnitPtrHandle,
        tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server},
        upgrade_media::MediaSlot,
    },
    wide_text::WideText,
    world::{
        game_hooks::WorldStore, stats_fields::EeUnitsUnitClassUpgradeFields as Fields, Unit, UnitClass,
        UnitClassUpgrade,
    },
    World,
};

fn player(slot: u8) -> PlayerId {
    PlayerId::new(slot).unwrap()
}

fn sections() -> MatchSections<'static> {
    MatchSections { units: MatchUnits::All, round: None, ai: false, terrain: false }
}

fn bind(world: &mut World) -> [u64; 2] {
    let handles = [5, 9].map(|kind| {
        let id = ClassId::new(kind);
        let mut class = UnitClass::new();
        class.fields.mUnitType = u32::from(kind);
        class.fields.mIsComplex = 1;
        world.unit_classes_mut().insert(id, class);
        world.register_upgrade(UnitClassUpgrade::new(Some(id)))
    });
    // One shared definition, one seat-specific record and sparse holes.
    for id in [player(1), player(3)] {
        let table = &mut world.player_mut(id).unwrap().objects.upgrades;
        table.resize(10, 0);
        table[5] = handles[0];
        if id == player(3) {
            table[9] = handles[1];
        }
    }
    handles
}

fn fixture() -> (World, [u64; 2]) {
    fixture_after(0)
}

/// Two worlds number their records alike, so a destination leaves out the first serials: a handle of the source is then
/// foreign to it.
fn fixture_after(serial: u32) -> (World, [u64; 2]) {
    let mut world = World::new();
    world.skip_handles(serial);
    let mut first = Seat::human(player(1));
    first.next_unit = 2;
    Roster { seats: vec![first, Seat::human(player(3))], teams: vec![] }.install(&mut world).unwrap();
    world.set_standalone_rate(4, 1.);
    world.shared.random.set_seed(741);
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
    source.upgrade_mut(stats).unwrap().fields.mMaxHitPoints = 150;
    let id = SavedUnitId::from_parts(player(1), 1);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    unit.rts.mPlayer = Some(player(1));
    unit.rts.mUnitID = id.raw();
    unit.unit.mHitPoints = 75;
    unit.unit.mStats = StatsHandle::from_u64(stats);
    unit.unit.mUnitClass = Some(ClassId::new(5));
    let (key, handle) = source.units_mut().insert(unit, false);
    source.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    source.units_mut().register_saved_id(id, key);
    let seat = source.player_mut(player(1)).unwrap();
    seat.rts.mUnitCount = 1;
    seat.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    seat.objects.mLastUnit = seat.objects.mFirstUnit;
    seat.buckets[1].first = handle as usize;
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
    assert_eq!(world.upgrade(target).unwrap().fields.mMaxHitPoints, 150);
    let restored = world.units().get(world.units().id_by_saved(id).unwrap()).unwrap();
    assert_eq!(restored.unit.mStats, StatsHandle::from_u64(target));
    assert_eq!(restored.unit.mHitPoints, 75);
    let destination = WorldStore::new(world);
    let server = archive.restore_turn(&destination, None).unwrap();
    assert_eq!(MatchArchive::save_with_progress(&destination, &server, sections()).unwrap(), bytes);
}

#[test]
fn upgrade_records_rebind_shared_slots_and_keep_destination_media_counts() {
    let (mut source, [first, last]) = fixture();
    let upgrade = source.upgrade_mut(first).unwrap();
    upgrade.levels[15] = 3;
    upgrade.total_cost = 6;
    upgrade.name_mut().assign_bytes(b"Siege \xff");
    upgrade.fields = Fields {
        mAttack: f32::from_bits(0x7fc01234),
        mRange: -0.,
        mInverseMaxVelocity: f32::INFINITY,
        mArmor: [0., 1., 2., 3., 4., 5.],
        mTerrainMask: 0xffff_4000,
        mMaxHitPoints: 115,
        mGatherTimes: [7, 6, 5, 4, 3, 2, 1],
        mAreaEffectTemplates: [-1, 5, 3, -1],
        mIsInitialized: true,
        mCanFireOverWalls: true,
        mMediaCount: 4,
        ..Fields::default()
    };
    *source.upgrade_mut(last).unwrap().name_mut() = WideText::null();
    let store = WorldStore::new(source);
    let bytes = MatchArchive::save_with_progress(&store, &Server::default(), sections()).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut dest, [a, b]) = fixture_after(9);
    assert_ne!(first, a);
    let upgrade = dest.upgrade_mut(a).unwrap();
    upgrade.links.set_media_slot(MediaSlot::Model, 97);
    upgrade.fields.mMediaCount = 2;
    upgrade.fields.mButtonLoadCount = 1;
    archive.install_progress(&mut dest).unwrap();
    let upgrade = dest.upgrade(a).unwrap();
    assert_eq!(upgrade.model_handle(), 0);
    assert_eq!((upgrade.fields.mMediaCount, upgrade.fields.mButtonLoadCount), (2, 1));
    assert_eq!(upgrade.fields.mAttack.to_bits(), 0x7fc01234);
    assert_eq!(upgrade.fields.mRange.to_bits(), (-0f32).to_bits());
    assert_eq!(upgrade.fields.mInverseMaxVelocity, f32::INFINITY);
    assert_eq!(upgrade.fields.mMaxHitPoints, 115);
    assert_eq!(upgrade.fields.mArmor, [0., 1., 2., 3., 4., 5.]);
    assert_eq!(upgrade.fields.mGatherTimes, [7, 6, 5, 4, 3, 2, 1]);
    assert_eq!(upgrade.fields.mAreaEffectTemplates, [-1, 5, 3, -1]);
    assert_eq!(upgrade.fields.mTerrainMask, 0xffff_4000);
    assert!(upgrade.fields.mIsInitialized && upgrade.fields.mCanFireOverWalls);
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
    dest.class_mut(ClassId::new(9)).unwrap().fields.mUnitType += 1;
    assert_eq!(archive.install_progress(&mut dest), Err("upgrade definition differs"));
    assert_eq!(dest.upgrade(a).unwrap().total_cost, 0);
    dest.player_mut(player(3)).unwrap().objects.upgrades[5] = b;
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

fn graphics(world: &mut World, spare: usize, media: [i32; 2]) -> [u64; 2] {
    use ee_sim::geom::graphic_store::{GraphicAllocation, GraphicTable};
    let mut table = GraphicTable::default();
    let mut data = (**world.data()).clone();
    data.media.push(0);
    for _ in 0..spare {
        table.push(
            GraphicAllocation { record: Default::default(), names: Box::default(), parts: Default::default() },
            world.collision(),
        );
    }
    for (id, frame_time) in media.into_iter().zip([40, 120]) {
        let mut row =
            GraphicAllocation { record: Default::default(), names: Box::default(), parts: Default::default() };
        row.record.fields.mMediaIndex = id;
        row.record.fields.mFrameTimes[0] = frame_time;
        data.media.push(table.push(row, world.collision()));
    }
    let handles = [data.media[1] as u64, data.media[2] as u64];
    drop(world.shared.graphics.replace(table, |_| {}));
    world.install_data(data.into());
    handles
}

#[test]
fn upgraded_animation_uses_the_saved_slot_even_when_media_ids_repeat() {
    use ee_sim::units::uc_anim::UnitGraphic;

    let (mut source, [shared, private]) = fixture();
    let [original, researched] = graphics(&mut source, 0, [37, 37]);
    source.upgrade_mut(shared).unwrap().links.set_media_slot(MediaSlot::Model, researched);
    source.upgrade_mut(private).unwrap().links.set_media_slot(MediaSlot::Model, original);
    let store = WorldStore::new(source);
    let bytes = MatchArchive::save_with_progress(&store, &Server::default(), sections()).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let (mut dest, [shared, private]) = fixture_after(9);
    let [first, second] = graphics(&mut dest, 3, [37, 37]);
    assert_ne!(second, researched);
    dest.upgrade_mut(shared).unwrap().links.set_media_slot(MediaSlot::Model, first);
    archive.install_progress(&mut dest).unwrap();
    for seat in [player(1), player(3)] {
        let mut unit = Unit::new(true);
        let handle = dest.player(seat).unwrap().objects.upgrades[5];
        assert_eq!(handle, shared);
        unit.unit.mStats = StatsHandle::from_u64(handle);
        let model = UnitGraphic::read(&dest, &unit).model();
        assert_eq!(model, second);
        assert_eq!(dest.shared.graphics.fields(model).unwrap().mFrameTimes[0], 120);
    }
    assert_eq!(dest.upgrade(private).unwrap().model_handle(), first);
    assert_eq!(save(dest).unwrap(), bytes);
}

#[test]
fn wrong_or_aliased_last_graphic_rejects_the_entire_upgrade_section() {
    let (mut source, [a, b]) = fixture();
    let [first, second] = graphics(&mut source, 0, [37, 37]);
    source.upgrade_mut(a).unwrap().total_cost = 22;
    source.upgrade_mut(a).unwrap().links.set_media_slot(MediaSlot::Model, first);
    source.upgrade_mut(b).unwrap().links.set_media_slot(MediaSlot::Model, second);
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
    assert_eq!(dest.upgrade(a).unwrap().model_handle(), 0);
    dest.upgrade_mut(a).unwrap().links.set_media_slot(MediaSlot::Model, 97);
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
    dest.upgrade_mut(a).unwrap().links.set_media_slot(MediaSlot::Model, first);
    archive.install_progress(&mut dest).unwrap();
    assert_eq!(dest.upgrade(a).unwrap().model_handle(), first);
}
