use super::*;
use crate::units::obj_fields::PartAngles;

#[test]
fn contact_rebuild_skips_replaced_units_and_retains_each_complex_peer_once() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let mut header = FakeWorld::default();
    header.rts.num_players = 2;
    header.rts.players[1] = Some(world.name_player(&mut player));
    let [unit, first, last, plain] = [1u32, 2, 3, 4].map(|index| {
        let mut record = Box::new(crate::world::Unit::new(index != 4));
        record.rts.unit_id = 0x0100_0000 | index;
        if index != 4 {
            record.rts.object_kind = super::super::kinds::ObjectKind::ComplexUnit;
        }
        let (_, handle) = world.units_mut().insert(record, true);
        let bucket = &mut player.buckets[index as usize];
        bucket.first = Some(handle);
        bucket.count = 1;
        handle
    });
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let two = 0x0100_0002;
    let three = 0x0100_0003;
    restore_loaded_contacts(
        &mut world,
        vec![(last, two, vec![two]), (unit, 0x0100_0001, vec![two, 0x0100_0004, 0, three, two])],
    );
    let get = |handle| world.units().get_by_handle(handle).unwrap();
    assert_eq!(get(unit).contacts(), &[last, first]);
    assert!(get(last).contacts().is_empty());
    assert_eq!(get(first).reference_count, 2);
    assert_eq!(get(last).reference_count, 2);
    assert_eq!(get(plain).reference_count, 1);
}

use ee_base::fs::field_io::BufferIo;
use ee_base::fs::Error;

fn sample() -> EeUnitsComplexDopFields {
    EeUnitsComplexDopFields {
        model: ImageLink::Live(GraphicObjectHandle::fixture(0x40)),
        animation: 3,
        scale: 1.5,
        packed_hit_points: -0x7fff_ff9c, // the built flag and 100 hit points
        tile_x: -4,
        tile_y: 90,
        frame: 7,
        is_foundation: true,
        parts: PartAngles { orbitals: vec![0.5, -1.25], wheels: vec![], turrets: vec![2.0] },
        ..Default::default()
    }
}

#[test]
fn reads_and_writes_match_the_wire_format() {
    let mut f = BufferIo::writer();
    assert_eq!(write_tail(&mut f, &sample(), 64), Ok(()));
    let mut expected = Vec::new();
    for word in [64i32, -0x7fff_ff9c, 7, 3, 1.5f32.to_bits() as i32, -4, 90] {
        expected.extend_from_slice(&word.to_le_bytes());
    }
    expected.push(1);
    let fixed = expected.len();
    for word in [2, 0.5f32.to_bits(), (-1.25f32).to_bits(), 0, 1, 2f32.to_bits()] {
        expected.extend_from_slice(&word.to_le_bytes());
    }
    assert_eq!(f.bytes, expected);
    // a save before 0.303 has no angles: its remembered units stand as their models do
    for (major, minor, flag, parts) in [
        (0, 303, true, true),
        (0, 302, true, false),
        (0, 0xe6, true, false),
        (0, 0xe5, false, false),
        (1, 0, true, true),
    ] {
        let mut r = EeUnitsComplexDopFields::default();
        let mut f = BufferIo::reader(expected.clone());
        assert_eq!(read_tail(&mut f, &mut r, SaveVersion::new(major, minor)), Ok(()));
        // the file's number stays a saved one until the image is repaired
        let angles = if parts { sample().parts } else { PartAngles::default() };
        let read =
            EeUnitsComplexDopFields { model: ImageLink::Saved(64), is_foundation: flag, parts: angles, ..sample() };
        assert_eq!(r, read);
        assert_eq!(f.position, if parts { expected.len() } else { fixed - usize::from(!flag) });
    }
}

#[test]
fn partial_reads_and_writes_stop_at_the_first_failure() {
    let mut file = BufferIo::writer();
    assert_eq!(write_tail(&mut file, &sample(), 64), Ok(()));
    for n in (0..=28).step_by(4) {
        let mut f = BufferIo::reader(file.bytes[..n].to_vec());
        let mut r = EeUnitsComplexDopFields {
            model: ImageLink::Live(GraphicObjectHandle::fixture(99)),
            frame: 142,
            is_foundation: true,
            ..Default::default()
        };
        assert_eq!(read_tail(&mut f, &mut r, SaveVersion::minor(230)), Err(Error::EndOfFile));
        assert_eq!(r.model, ImageLink::Saved(if n == 0 { 0 } else { 64 }));
        assert_eq!(r.frame, if n < 12 { 142 } else { 7 });
        assert!(r.is_foundation);
        let mut f = BufferIo { write_limit: n, ..BufferIo::writer() };
        assert_eq!(write_tail(&mut f, &sample(), 64), Err(Error::Failed));
        assert_eq!(f.bytes, file.bytes[..n]);
    }
}

#[test]
fn a_simple_view_stands_built_at_its_tile_centre() {
    let mut r = sample();
    r.packed_hit_points = 11;
    place_simple(&mut r, 2.5);
    assert_eq!((r.frame, r.animation, r.scale, r.is_foundation), (0, 0, 2.5, false));
    assert_eq!(r.packed_hit_points, i32::MIN | 11);
    assert_eq!(r.transformation, ee_base::math::types::GeTransformation::IDENTITY);
    assert_eq!(
        tile_center([4, 6], 1., |x, y| {
            assert_eq!((x, y), (5., 7.));
            0.25
        }),
        [5., 7., 0.25]
    );
}

#[test]
fn observation_uses_the_complex_owner_and_the_simple_units_footprint() {
    let mut w = crate::World::new();
    let cid = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.tile_size = 1;
    class.fields.scale = 1.25;
    w.unit_classes_mut().insert(cid, class);
    let mut owner = Box::new(crate::world::Player::new());
    let pid = crate::ids::PlayerId::new(1).unwrap();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.links.model = Some(GraphicObjectHandle::fixture(37));
    owner.objects.upgrades = vec![Some(w.register_upgrade(stats)); 0x137];
    w.set_player(pid, owner);
    let mut linked = Box::new(crate::world::Unit::new(true));
    linked.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    linked.rts.player = Some(pid);
    linked.complex.is_foundation = true;
    linked.physical_model.frame = 11;
    let (_, complex) = w.units_mut().insert(linked, false);
    let mut source = Box::new(crate::world::Unit::new(false));
    source.unit.unit_class = Some(cid);
    source.unit.hit_points = 7;
    source.rts.tile_xy = Some([15, 16]);
    let (_, unit) = w.units_mut().insert(source, false);
    let image = w.register_doppelganger(Default::default());
    let Some(model) = (ObserveUnit { unit: Some(unit), complex: Some(complex) }).apply(&mut w, image) else {
        panic!("missing complex image")
    };
    assert_eq!(model.raw(), 37);
    let view = &w.doppelganger(image).unwrap().complex;
    assert_eq!(
        (view.model.live(), view.frame, view.packed_hit_points),
        (Some(GraphicObjectHandle::fixture(37)), 11, 7)
    );
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, WorldView};
    let mut map = Box::new(Map::new(1.));
    map.terrain.create_flat_mesh(16, 16);
    for y in 14..19 {
        for x in 14..19 {
            map.terrain.set_z(x, y, 2.);
        }
    }
    let mut header = Box::new(FakeWorld::default());
    header.rts.map = Some(w.name_map(&mut map));
    w.install_map(map);
    // A standalone unit can expose the same tile without an RTS header.
    // Its simple image must sample the installed mesh at the centre.
    w.set_standalone_rate(2, 1.);
    let offline = w.register_doppelganger(Default::default());
    let model = (ObserveUnit { unit: Some(unit), complex: None }).apply(&mut w, offline);
    assert_eq!(model, None);
    GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
    let model = (ObserveUnit { unit: Some(unit), complex: None }).apply(&mut w, image);
    assert_eq!(model, None);
    let view = &w.doppelganger(image).unwrap().complex;
    assert_eq!(view, &w.doppelganger(offline).unwrap().complex);
    assert_eq!((view.tile_x, view.tile_y, view.scale), (15, 16, 1.25));
    let m = &view.transformation.m;
    assert_eq!([m[0][3], m[1][3], m[2][3]], [15.5, 16.5, 2.]);
}

#[test]
fn a_simple_image_retains_its_source_on_its_tile() {
    use crate::units::dm_body::Records;
    use crate::units::dop_records::NewImage;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    world.name_map(&mut map);
    map.reserve_tiles(1);
    let (_, tile) = map.take_next_tile(0.0).unwrap();
    world.install_map(map);
    let mut allocated = NewImage::Saved(false).apply(&mut world, None);
    allocated.tile = tile;
    let target = allocated.id;
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let before = world.units().holders(id).unwrap();
    allocated.initialize(&mut world, unit, Some(PlayerHandle::fixture(0x300)));
    let image = world.image(target);
    assert_eq!((image.player, image.unit), (Some(PlayerHandle::fixture(0x300)), Some(unit)));
    assert_eq!(image.tile, tile);
    assert_eq!(world.units().holders(id), Some(before + 1));
}

fn image_world() -> crate::World {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(4);
    map.reset_grid(4);
    for y in 0..2 {
        for x in 0..2 {
            let (index, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(index));
        }
    }
    world.install_map(map);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), Box::new(crate::world::Player::new()));
    world
}

fn saved_image(complex: bool) -> Vec<u8> {
    let mut file = BufferIo::writer();
    file.write_u8(u8::from(complex)).unwrap();
    file.write_u32(7).unwrap();
    file.write_u32(1).unwrap();
    if complex {
        let fields = EeUnitsComplexDopFields {
            tile_x: 0,
            tile_y: 0,
            transformation: ee_base::math::types::GeTransformation::IDENTITY,
            ..sample()
        };
        ee_data::value_codecs::transform_write(&fields.transformation, &mut file).unwrap();
        write_tail(&mut file, &fields, 64).unwrap();
    }
    file.bytes
}

#[test]
fn the_next_tile_follows_the_foundation_before_303_and_the_angle_lists_afterwards() {
    let bytes = saved_image(true);
    let tail = 1 + 2 * 4 + 16 * 4 + 7 * 4 + 1;
    let next = saved_image(false);
    for minor in [283, 302, 303, 304] {
        let version = SaveVersion::minor(minor);
        let first = if minor < 303 { &bytes[..tail] } else { &bytes[..] };
        let data = [first, next.as_slice()].concat();
        let mut input = data.as_slice();
        let image = read_image(&mut input, 7, version).unwrap();
        let (model, fields) = image.appearance.unwrap();
        assert_eq!(model, 64);
        assert!(fields.is_foundation);
        assert_eq!(fields.parts, if minor < 303 { PartAngles::default() } else { sample().parts });
        assert_eq!(input, next);
        assert!(read_image(&mut input, 8, version).unwrap().appearance.is_none());
        assert!(input.is_empty());
    }
}

#[test]
fn native_images_preserve_file_order_and_complex_footprint_without_loading_media() {
    let mut world = image_world();
    let kind = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.tile_size = 2;
    world.unit_classes_mut().insert(kind, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.unit_class = Some(kind);
    unit.rts.unit_id = 7;
    let (key, source) = world.units_mut().insert(unit, false);
    world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(7), key);
    let bytes = [saved_image(false), saved_image(true)].concat();
    let mut input = bytes.as_slice();
    let mut simple = read_image(&mut input, 0, SaveVersion::CURRENT).unwrap();
    let mut complex = read_image(&mut input, 0, SaveVersion::CURRENT).unwrap();
    assert!(input.is_empty());
    assert_eq!(complex.appearance.as_ref().unwrap().0, 64);
    simple.install(&mut world).unwrap();
    complex.install(&mut world).unwrap();
    let first = simple.installed.unwrap();
    let second = complex.installed.unwrap();
    let image = world.doppelganger(second).unwrap();
    assert_eq!(image.base.unit, ImageLink::Live(source));
    assert_eq!(image.base.tile, Some(0));
    assert_eq!(image.complex.frame, 7);
    assert_eq!(image.complex.transformation, ee_base::math::types::GeTransformation::IDENTITY);
    assert!(image.complex.model == ImageLink::None && image.complex.is_foundation);
    let map = world.map().unwrap();
    assert_eq!(map.tile(0, 0).unwrap().doppelgangers(), &[first, second]);
    for (x, y) in [(0, 1), (1, 0), (1, 1)] {
        assert_eq!(map.tile(x, y).unwrap().doppelgangers(), &[second]);
    }
    assert!(complex.install(&mut world).is_err());
    assert_eq!(world.units().holders(key), Some(3));
}

#[test]
fn missing_native_sources_leave_no_tile_image_or_ghost() {
    let mut world = image_world();
    for complex in [true, false] {
        let bytes = saved_image(complex);
        let mut image = read_image(&mut bytes.as_slice(), 0, SaveVersion::CURRENT).unwrap();
        image.install(&mut world).unwrap();
        assert_eq!(image.installed, None);
    }
    assert!(world.map().unwrap().tile(0, 0).unwrap().doppelgangers().is_empty());
    assert!(world.units().is_empty());
}

#[test]
fn malformed_native_images_leave_the_stream_untouched() {
    let mut bytes = saved_image(true);
    for n in 0..bytes.len() {
        let mut input = &bytes[..n];
        assert!(read_image(&mut input, 0, SaveVersion::CURRENT).is_err());
        assert_eq!(input.len(), n);
    }
    // the foundation flag behind the head, the transformation and the seven words, then the first list's length
    let foundation = 1 + 2 * 4 + 16 * 4 + 7 * 4;
    assert_eq!(bytes[foundation], 1);
    for (at, value, error) in [(foundation, 2, "invalid native image foundation"), (foundation + 4, 0xff, "truncated")]
    {
        let old = std::mem::replace(&mut bytes[at], value);
        let mut input = bytes.as_slice();
        let refused = read_image(&mut input, 0, SaveVersion::CURRENT).err().expect("a malformed image");
        assert!(refused.contains(error), "{refused}");
        assert_eq!(input, bytes);
        bytes[at] = old;
    }
}
