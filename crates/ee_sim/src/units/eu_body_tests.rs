use super::*;
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::unit_ids::Domains;
#[derive(Default)]
struct Mock {
    hp: i32,
    amount: i32,
    category: EEUnitCategory,
    kind: u32,
    complex: bool,
    log: Vec<&'static str>,
}
impl UnitLife for Mock {
    fn depart(&mut self, cause: Departure, _sim_world: &mut crate::World) -> bool {
        let killed = match cause {
            Departure::Death { killed } | Departure::Dying { killed } => killed,
            Departure::Gather { amount } => {
                self.amount -= amount;
                if self.amount > 0 {
                    return false;
                }
                self.amount = 0;
                self.log.push("clear");
                if self.category != EEUnitCategory::kUnitCategoryResource {
                    return false;
                }
                self.log.push("minimap");
                return true;
            }
        };
        if self.hp == 0 {
            return false;
        }
        self.log.push("sight off");
        self.hp = 0;
        self.log.push("write");
        if killed && !self.complex {
            self.log.push("effects");
            self.log.push("sound");
        }
        if loses_resource(self.category, self.kind) {
            self.amount = 0;
            self.log.push("clear");
        }
        self.log.extend(["sight on", "minimap", "camera"]);
        !self.complex
    }
    fn taken(&mut self, keep: bool, _sim_world: &mut crate::World) {
        self.log.push(if keep { "keep" } else { "taken" })
    }
    fn remove(&mut self, _sim_world: &mut crate::World) {
        self.log.push("remove")
    }
}

struct Moves<'a> {
    log: Vec<&'static str>,
    destination: Option<bool>,
    on_entry: Option<&'a mut dyn FnMut()>,
}

impl Default for Moves<'_> {
    fn default() -> Self {
        Self { log: Vec::new(), destination: Some(true), on_entry: None }
    }
}

impl Relocation for Moves<'_> {
    fn release_off_map(&mut self, _: super::super::cu_records::FinalRelease, _sim_world: &mut crate::World) {
        self.log.push("release");
    }
    fn refresh_visibility(&mut self, _: MoveVisibility, _: (i64, i64), _sim_world: &mut crate::World) {
        self.log.push("sight")
    }
    fn leave(&mut self, o: &MoveOrigin, to: (i64, i64), _sim_world: &mut crate::World) -> bool {
        let same = within_region(o.coords, to, 8);
        if !same {
            self.log.push("leave region")
        }
        self.log.push("leave tile");
        same
    }
    fn relocate(&mut self, world: &mut crate::World, unit: UnitHandle, to: (i64, i64)) -> Option<bool> {
        self.log.push("relocate");
        if world.map().is_some() {
            return write_position(world, unit, to);
        }
        set_moved_coordinates(world.units_mut().get_by_handle_mut(unit).unwrap(), to);
        if self.destination == Some(true) {
            self.log.push("enter tile");
        }
        self.destination
    }
    fn enter_region(&mut self, class: Option<UnitClassHandle>, _: (i64, i64), _sim_world: &mut crate::World) {
        assert!(class.is_some());
        self.log.push("enter region");
        if let Some(action) = &mut self.on_entry {
            action();
        }
    }
}

struct MoveOwner<'a> {
    world: &'a std::cell::RefCell<crate::World>,
    edits: usize,
}
impl crate::units::eu_more::UnitRecords for MoveOwner<'_> {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R, _sim_world: &mut crate::World) -> R {
        self.edits += 1;
        change(&mut self.world.borrow_mut())
    }
}

fn moving_pair(xs: [i32; 2]) -> (std::cell::RefCell<crate::World>, [UnitHandle; 2]) {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut after = crate::world::unit::Before::Head;
    let handles = xs.map(|x| {
        let (id, handle) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        let u = world.units_mut().get_mut(id).unwrap();
        u.unit.mUnitClass = Some(class);
        u.unit.mComplexUnit = Some(id);
        u.rts.mIsValid = true;
        u.rts.mTileX = x;
        u.rts.mUnitID = if after == crate::world::unit::Before::Head { 1 } else { 2 };
        u.tile_node = Some(Default::default());
        crate::units::placement::link_in(&mut world, handle, after);
        after = crate::world::unit::Before::Unit(handle);
        handle
    });
    (std::cell::RefCell::new(world), handles)
}

#[test]
fn a_move_within_a_region_keeps_the_region() {
    let sim_world = &mut crate::World::new();
    let (world, [unit, other]) = moving_pair([10, 11]);
    let mut owner = MoveOwner { world: &world, edits: 0 };
    let mut h = Moves::default();
    update_move(
        &mut owner,
        &mut h,
        unit,
        MoveStage::Origin(MoveOrigin { coords: (10, 10), on_tile: true, ..Default::default() }),
        (12, 10),
        sim_world,
    );
    assert_eq!(h.log, ["sight", "leave tile", "relocate", "enter tile"]);
    assert_eq!(world.borrow().units().first_placed().unwrap().key(), Some(other));
    assert_eq!(owner.edits, 1);
}
#[test]
fn a_move_into_another_region_updates_the_influence() {
    let sim_world = &mut crate::World::new();
    let (world, [unit, other]) = moving_pair([7, 8]);
    let mut owner = MoveOwner { world: &world, edits: 0 };
    let mut entry = || {
        let mut w = world.borrow_mut();
        assert_eq!(w.units().first_placed().unwrap().key(), Some(unit));
        w.units_mut().get_by_handle_mut(unit).unwrap().rts.mTileX = 10;
    };
    let mut h = Moves { on_entry: Some(&mut entry), ..Default::default() };
    update_move(
        &mut owner,
        &mut h,
        unit,
        MoveStage::Origin(MoveOrigin { coords: (7, 0), on_tile: true, ..Default::default() }),
        (8, 0),
        sim_world,
    );
    assert_eq!(owner.edits, 2);
    assert_eq!(h.log, ["sight", "leave region", "leave tile", "relocate", "enter tile", "enter region"]);
    assert_eq!(world.borrow().units().first_placed().unwrap().key(), Some(other));
}

#[test]
fn leaving_the_map_sorts_in_the_position_edit_but_a_missing_map_cancels_sorting() {
    let sim_world = &mut crate::World::new();
    for destination in [Some(false), None] {
        let (world, [other, unit]) = moving_pair([7, 8]);
        let mut owner = MoveOwner { world: &world, edits: 0 };
        let mut h = Moves { destination, ..Default::default() };
        let to = (OFF_MAP, 0);
        let origin = MoveOrigin { coords: (8, 0), on_tile: true, ..Default::default() }.prepare(
            &mut world.borrow_mut(),
            unit,
            to,
        );
        update_move(&mut owner, &mut h, unit, MoveStage::Origin(origin), to, sim_world);
        assert_eq!(owner.edits, 1); // position only, visibility was ready before callbacks
        assert_eq!(h.log, ["sight", "leave region", "leave tile", "relocate"]);
        assert_eq!(
            world.borrow().units().first_placed().unwrap().key(),
            Some(if destination.is_some() { unit } else { other })
        );
    }
}

#[test]
fn returning_to_the_map_activates_and_sorts_in_one_edit_after_entry() {
    let sim_world = &mut crate::World::new();
    let (world, [unit, other]) = moving_pair([OFF_MAP as i32, 7]);
    let player = {
        let mut w = world.borrow_mut();
        let mut player = Box::new(crate::world::Player::new());
        // Transfer the unit's only existing reference into the loaded list.
        player.lists.get_or_insert_with(Default::default).off_map_add(&mut Vec::new(), unit, 3, 4, 5);
        w.register_unplaced_player(player)
    };
    let mut owner = MoveOwner { world: &world, edits: 0 };
    let mut h = Moves::default();
    let to = (9, 0);
    world.borrow_mut().units_mut().get_by_handle_mut(unit).unwrap().complex.mCollisionResolutionCount = 3.0;
    let origin = MoveOrigin { owner: Some(player), coords: (OFF_MAP, 0), complex: true, ..Default::default() }.prepare(
        &mut world.borrow_mut(),
        unit,
        to,
    );
    assert!(origin.release.is_some());
    assert_eq!(world.borrow().units().get_by_handle(unit).unwrap().complex.mCollisionResolutionCount, 3.0);
    // Simulate an edit during final release. Collision must see the updated count.
    world.borrow_mut().units_mut().get_by_handle_mut(unit).unwrap().complex.mCollisionResolutionCount = 5.0;
    update_move(&mut owner, &mut h, unit, MoveStage::Origin(origin), to, sim_world);
    assert_eq!(owner.edits, 3); // post-release visibility, position, activation and sort
    assert_eq!(&h.log[..2], &["release", "sight"]);
    assert_eq!(world.borrow().units().get_by_handle(unit).unwrap().complex.mF24C, 5.0);
    let w = world.borrow();
    assert_eq!(w.units().first_placed().unwrap().key(), Some(other));
    assert_eq!(crate::app::active_ffi::active_list_in(&w, crate::app::active::StepList::Activate), [1]);
}

#[test]
fn unchanged_initial_and_normal_moves_have_distinct_collision_and_visibility_work() {
    let mut world = crate::World::new();
    let (key, handle) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
    let unit = world.units_mut().get_mut(key).unwrap();
    unit.rts.mTileX = 3;
    unit.rts.mTileY = 4;
    unit.unit.mComplexUnit = Some(key);
    unit.complex.mCollisionResolutionCount = 7.0;
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mHitPoints = 3;
    assert!(begin_move(&mut world, handle, (3, 4), true).is_none());
    assert!(begin_move(&mut world, handle, (5, 6), false).is_none());
    let unit = world.units().get(key).unwrap();
    assert_eq!((unit.rts.mTileX, unit.rts.mTileY), (5, 6));
    assert_eq!(unit.complex.mCollisionResolutionCount, 7.0);
    let off_map = begin_move(&mut world, handle, (OFF_MAP, 6), true).unwrap();
    assert!(off_map.release.is_none());
    assert_eq!(off_map.visibility, MoveVisibility { draw: true, sight_origin: Some((5, 6)) });
    assert_eq!(world.units().get(key).unwrap().complex.mCollisionResolutionCount, 0.0);
    world.units_mut().get_mut(key).unwrap().complex.mCollisionResolutionCount = 7.0;
    let origin = begin_move(&mut world, handle, (8, 9), true).unwrap();
    assert_eq!(origin.coords, (5, 6));
    assert_eq!(origin.visibility, MoveVisibility { draw: true, sight_origin: Some((5, 6)) });
    let unit = world.units().get(key).unwrap();
    assert_eq!((unit.complex.mF24C, unit.complex.mCollisionResolutionCount), (7.0, 0.0));
    assert_eq!((unit.rts.mTileX, unit.rts.mTileY), (5, 6));
}

#[test]
fn moving_no_unit_moves_nothing() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    (unit.rts.mTileX, unit.rts.mTileY) = (3, 4);
    let (key, _) = world.units_mut().insert_unit(unit, false);
    for update in [false, true] {
        for to in [(0, 0), (8, 9), (OFF_MAP, 6)] {
            assert!(begin_move(&mut world, None::<UnitHandle>, to, update).is_none());
        }
    }
    let unit = world.units().get(key).unwrap();
    assert_eq!((unit.rts.mTileX, unit.rts.mTileY), (3, 4));
    assert!(!world.has_outputs());
}

#[test]
fn camera_releases_keep_the_last_target_visible_until_teardown() {
    use crate::units::{cu_records::Release, step::UnitStep};
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(false)), false);
    world.unit_ids.register(23, unit);
    world.units_mut().add_holder(id);
    let session = std::sync::Arc::downgrade(&world.shared);
    let camera = world.shared.camera.clone();
    camera.set_unit(0, 23);
    camera.set_unit(1, 23);
    let mut slots = 0..2;
    let pending = UnitStep::for_tick(&mut world, unit).release_camera(&mut slots).unwrap();
    assert_eq!((pending.unit, pending.slot, pending.id), (Some(unit), 1, 23));
    assert!(matches!(pending.release, Release::Simple));
    // The last holder stays in the arena until the deferred destructor runs.
    assert_eq!(world.units().holders(id), Some(1));
    assert_eq!(camera.unit(0), u32::MAX);
    assert_eq!(camera.unit(1), 23);
    assert!(!camera.take_target_reset());
    world.units_mut().remove(id);
    pending.camera.finish_release(pending.slot, pending.id);
    assert!(camera.take_target_reset());
    assert_eq!(camera.unit(1), u32::MAX);
    assert!(UnitStep::for_tick(&mut world, unit).release_camera(&mut slots).is_none());
    drop(world);
    assert!(session.upgrade().is_none());
    assert!(std::sync::Arc::ptr_eq(&camera, &pending.camera));
}

#[test]
fn simple_on_map_death_marks_once_in_the_admitting_step() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut u = Box::new(crate::world::Unit::new(false));
    u.unit.mHitPoints = 5;
    u.rts.mTileX = 10;
    let (id, unit) = world.units_mut().insert_unit(u, false);
    let mut step = UnitStep::for_tick(&mut world, unit);
    let death = Departure::Death { killed: true };
    assert!(matches!(
        death.begin(&mut step),
        Some(DepartureStart::Marked(DeathPhase::Ready { complex: false, sight: None }))
    ));
    assert!(death.begin(&mut step).is_none());
    assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 0);
}

#[test]
fn death_clears_resources_only_after_the_last_media_callback() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut fields = crate::world::UnitClass::new();
    fields.fields.mUnitType = UNIT_TYPE_FARM;
    world.unit_classes_mut().insert(class, fields);
    let mut u = Box::new(crate::world::Unit::new(false));
    u.unit.mHitPoints = 5;
    u.unit.mResourceAmount = 42;
    u.rts.mTileX = OFF_MAP as i32;
    let (id, unit) = world.units_mut().insert_unit(u, false);
    let start = UnitStep::for_tick(&mut world, unit).start_death(true);
    assert!(matches!(start, Some(DepartureStart::OffMap { tile: None, player: None })));
    assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 5);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.links.mDeathSound = crate::ids::SoundObjectHandle::from_raw(55);
    let stats = world.register_upgrade(stats);
    world.units_mut().get_mut(id).unwrap().unit.mStats = Some(stats);
    assert!(matches!(
        UnitStep::new(&mut world, unit, false).mark_dead(true),
        DeathPhase::Sound { link, class: None } if link.raw() == 55
    ));
    let u = world.units_mut().get_mut(id).unwrap();
    assert_eq!((u.unit.mHitPoints, u.unit.mResourceAmount), (0, 42));
    u.unit.mUnitClass = Some(class);
    assert_eq!(UnitStep::new(&mut world, unit, false).finish_death(), None);
    let u = world.units_mut().get_mut(id).unwrap();
    assert_eq!(u.unit.mResourceAmount, 0);
    u.unit.mResourceAmount = 8;
    u.unit.mComplexUnit = Some(id);
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.rts.mTileX = 10;
    u.rts.mTileY = 11;
    u.unit.mHitPoints = 3;
    assert!(matches!(
        UnitStep::for_tick(&mut world, unit).start_death(true),
        Some(DepartureStart::Sight { tile: None, at: [10, 11] })
    ));
    assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 3);
    assert!(matches!(
        UnitStep::new(&mut world, unit, false).mark_dead(true),
        DeathPhase::Ready { complex: true, sight: Some((10, 11)) }
    ));
    assert_eq!(world.units().get(id).unwrap().unit.mResourceAmount, 0);
}

#[test]
fn a_simple_units_death_plays_its_effects_and_reports_it() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { hp: 5, kind: UNIT_TYPE_FARM, amount: 3, ..Default::default() };
    kill(&mut h, true, false, true, sim_world);
    assert_eq!(h.log, ["sight off", "write", "effects", "sound", "clear", "sight on", "minimap", "camera", "keep"]);
    assert_eq!((h.hp, h.amount), (0, 0));
    h.log.clear();
    kill(&mut h, true, false, false, sim_world);
    assert!(h.log.is_empty());
    h.hp = 10;
    h.complex = true;
    kill(&mut h, true, false, false, sim_world);
    assert_eq!(h.log, ["sight off", "write", "clear", "sight on", "minimap", "camera"]);
}

#[test]
fn gathering_uses_the_current_target_and_player_records() {
    use crate::ids::{ClassId, PlayerId, TilePos};
    use crate::world::{unit_class_upgrade::UnitClassUpgrade, Map, Player, Unit, UnitClass};
    let mut world = crate::World::new();
    let mine = PlayerId::new(1).unwrap();
    let theirs = PlayerId::new(2).unwrap();
    let mut p = Box::new(Player::new());
    p.rts.mPlayerID = 1;
    p.saved.mEnemies[2] = 1;
    world.set_player(mine, p);
    let mut p = Box::new(Player::new());
    p.rts.mPlayerID = 2;
    world.set_player(theirs, p);
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.mMaxHitPoints = 10;
    stats.fields.mCarryAmount = 1;
    let stats = Some(world.register_upgrade(stats));
    let mut citizen = Unit::new(true);
    citizen.rts.mPlayer = Some(mine);
    citizen.unit.mStats = stats;

    let class = ClassId::new(2);
    let mut farm = UnitClass::new();
    farm.fields.mUnitType = UNIT_TYPE_FARM;
    world.unit_classes_mut().insert(class, farm);
    let mut resource = Unit::new(true);
    resource.unit.mStats = stats;
    resource.unit.mResourceAmount = 10;
    resource.unit.mResourceType = 2;
    resource.unit.mUnitClass = Some(class);
    resource.rts.mPlayer = Some(mine);
    let (id, _) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
    resource.unit.mComplexUnit = Some(id);
    let land = |w: &crate::World, r: &Unit| {
        can_gather(w, &citizen, Some(EEUnitCategory::kUnitCategoryLandCitizen), r, (4, 5), (true, false))
    };
    resource.unit.mHitPoints = 10;
    assert!(!land(&world, &resource));
    world.units_mut().get_mut(id).unwrap().complex.mIsBuilt = true;
    assert!(land(&world, &resource));
    assert!(!can_gather(
        &world,
        &citizen,
        Some(EEUnitCategory::kUnitCategoryLandCitizen),
        &resource,
        (4, 5),
        (false, false)
    ));
    resource.unit.mHitPoints = 4;
    assert!(!land(&world, &resource));
    resource.unit.mUnitClass = None;
    assert!(!land(&world, &resource));
    resource.unit.mHitPoints = 0;
    assert!(land(&world, &resource));
    resource.unit.mHitPoints = 4;
    resource.rts.mPlayer = Some(theirs);
    assert!(land(&world, &resource));

    let mut map = Box::new(Map::new(1.0));
    map.rts.mSize = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (idx, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(idx));
    let tile = map.tile_mut(0, 0).unwrap();
    tile.set_terrain_type(0);
    tile.resize_visibility(1);
    tile.set_visibility_word(0, 1 << 16);
    world.install_map(map);
    resource.rts.mTile = Some(TilePos::new(0, 0));
    let visible_tree = |w: &crate::World| {
        can_gather(w, &citizen, Some(EEUnitCategory::kUnitCategoryLandCitizen), &resource, (0, 0), (false, false))
    };
    assert!(!visible_tree(&world), "staged map");
    world.set_standalone_rate(2, 1.);
    assert!(visible_tree(&world));
    world.map_mut().unwrap().tile_mut(0, 0).unwrap().set_visibility_word(0, 0);
    assert!(!visible_tree(&world), "hidden resource");
    world.player_mut(mine).unwrap().rts.mSeesAll = true;
    assert!(visible_tree(&world));
    world.map_mut().unwrap().tile_mut(0, 0).unwrap().set_terrain_type(TERRAIN_DEEP_WATER as i32);
    assert!(!land(&world, &resource));

    let ship = ClassId::new(3);
    let mut naval = UnitClass::new();
    naval.fields.mCategory = EEUnitCategory::kUnitCategoryNaval;
    world.unit_classes_mut().insert(ship, naval);
    resource.unit.mUnitClass = Some(ship);
    resource.unit.mResourceAmount = 0;
    let sea = |r: &Unit, ignore| {
        can_gather(&world, &citizen, Some(EEUnitCategory::kUnitCategoryNavalCitizen), r, (0, 0), (true, ignore))
    };
    assert!(!sea(&resource, false));
    assert!(sea(&resource, true));
    resource.rts.mPlayer = Some(mine);
    assert!(!sea(&resource, true));

    let worker = ClassId::new(4);
    let mut worker_class = UnitClass::new();
    worker_class.fields.mCategory = EEUnitCategory::kUnitCategoryNavalCitizen;
    world.unit_classes_mut().insert(worker, worker_class);
    citizen.unit.mUnitClass = Some(worker);
    resource.rts.mPlayer = Some(theirs);
    let (_, actor) = world.units_mut().insert_unit(Box::new(citizen), true);
    let (_, target) = world.units_mut().insert_unit(Box::new(resource), true);
    assert_eq!(
        gather_class_in(&world, (Some(actor), Some(target)), (0, 0), (true, true)),
        Some(Some(world.class(worker).unwrap().as_handle()))
    );
    assert_eq!(gather_class_in(&world, (Some(actor), Some(target)), (0, 0), (true, false)), None);
}

#[test]
fn the_nearest_footprint_tile_walks_the_edge() {
    // a 3-tile unit at (10, 10); this unit at (14, 11): the nearest edge tile is (12, 11), distance 4
    assert_eq!(nearest_footprint_tile((14, 11), (10, 10), 3), (4.0, 12, 11));
    assert_eq!(nearest_footprint_tile((1, 1), (0, 0), 1), (2.0, 0, 0));
    assert_eq!(nearest_footprint_tile((11, 11), (10, 10), 3), (1.0, 10, 11));
}

#[test]
fn the_area_tile_of_a_large_unit_is_found_around_it() {
    assert_eq!(find_area_tile((5, 5), None, 2, 1, (50, 50), |x, y| (x, y) == (4, 5) || x == 6), (4, 5));
    assert_eq!(
        find_area_tile((0, 0), None, 2, 1, (2, 2), |x, y| {
            assert!((0..2).contains(&x) && (0..2).contains(&y));
            false
        }),
        (0, 0)
    );
}

#[test]
fn hit_points_set_and_an_exhausted_resource_leaves() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { hp: 5, category: EEUnitCategory::kUnitCategoryResource, amount: 12, ..Default::default() };
    let mut world = crate::World::new();
    let (id, handle) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(false)), false);
    set_points_key(&mut world, id, 5);
    set_points_in(&mut world, Some(handle), 5);
    assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 5);
    world.units_mut().remove(id);
    assert!(set_points_key(&mut world, id, 9).is_none());
    deplete_resource(&mut h, 10, sim_world);
    assert_eq!(h.amount, 2);
    assert!(h.log.is_empty());
    deplete_resource(&mut h, 10, sim_world);
    assert_eq!(h.amount, 0);
    assert_eq!(h.log, ["clear", "minimap", "taken", "remove"]);
}

#[test]
fn movement_reads_links_before_marking_and_only_changes_coordinates() {
    let mut world = crate::World::new();
    let (id, _) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), true);
    let u = world.units_mut().get_mut(id).unwrap();
    u.rts.mTileX = 12;
    u.rts.mTileY = -17;
    u.unit.mComplexUnit = Some(id);
    u.hidden_flags.store(2, std::sync::atomic::Ordering::Relaxed);
    let origin = MoveOrigin::read(&world, world.units().get(id).unwrap());
    assert_eq!(
        origin,
        MoveOrigin {
            release: None,
            coords: (12, -17),
            regions: None,
            on_tile: false,
            complex: true,
            owner: None,
            visibility: MoveVisibility::default()
        }
    );
    let u = world.units_mut().get_mut(id).unwrap();
    set_moved_coordinates(u, (i64::from(i32::MAX) + 1, -10000));
    assert_eq!((u.rts.mTileX, u.rts.mTileY), (i32::MIN, -10000));
    assert_eq!(u.hidden_flags.load(std::sync::atomic::Ordering::Relaxed), 18);
    assert_eq!(u.unit.mComplexUnit, Some(id));
    assert!(u.rts.mTile.is_none());
}

#[test]
fn a_stationary_obstacle_checks_visibility_before_linking_even_without_a_map() {
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(1);
    let mut item = crate::world::UnitClass::new();
    item.fields.mIsObstacle = true;
    item.fields.mIsProjectile = false;
    item.fields.mDomains = Domains::NONE;
    item.fields.mMaxVelocity = 0.;
    world.unit_classes_mut().insert(class, item);
    let mut unit = Box::new(crate::world::Unit::new(true));
    let old = crate::ids::TilePos::new(2, 3);
    unit.rts.mTile = Some(old);
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(class);
    let (key, handle) = world.units_mut().insert_unit(unit, true);
    use crate::units::hidden::EE_UNITS_HIDDEN_HIDDEN;
    use std::sync::atomic::Ordering;
    world.units().get(key).unwrap().hidden_flags.store(EE_UNITS_HIDDEN_HIDDEN, Ordering::Relaxed);
    assert!(begin_move(&mut world, handle, (9, 7), false).is_none());
    let unit = world.units().get(key).unwrap();
    assert_eq!((unit.rts.mTileX, unit.rts.mTileY, unit.rts.mTile), (9, 7, Some(old)));
    assert_eq!(unit.hidden_flags.load(Ordering::Relaxed) & EE_UNITS_HIDDEN_HIDDEN, 0);
    world.units_mut().remove(key);
    assert_eq!(write_position(&mut world, handle, (4, 5)), None);
}

#[test]
fn the_passenger_search_uses_its_original_tile_and_the_carriers_class() {
    use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(7);
    let mut carrier_class = crate::world::UnitClass::new();
    carrier_class.fields.mTileSize = 2;
    world.unit_classes_mut().insert(class, carrier_class);
    let mut carrier = Box::new(crate::world::Unit::new(true));
    carrier.rts.mTileX = 1;
    carrier.rts.mTileY = 1;
    carrier.unit.mUnitClass = Some(class);
    let (carrier, _) = world.units_mut().insert_unit(carrier, true);
    let mut passenger = Box::new(crate::world::Unit::new(true));
    passenger.complex.mContainer = Some(carrier);
    passenger.rts.mTileX = 5;
    passenger.rts.mTileY = 5;
    let (_, handle) = world.units_mut().insert_unit(passenger, true);
    let mut cm = EeAStarCmRecord::new();
    cm.width = 8;
    cm.height = 8;
    let land = world.areas_mut().alloc(EeAStarCmTable::Continents).1;
    world.areas_mut().continent_mut(land).unwrap().rec.category = 1;
    cm.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(land)];
    let mut grid = vec![0u16; 64];
    grid[4 * 8 + 5] = 1;
    grid[5 * 8 + 4] = 1;
    cm.continent_ids = Some(grid.into_boxed_slice());
    assert_eq!(area_tile_in(&world, &cm, handle, true, 1, false), (5, 5));
    assert_eq!(area_tile_in(&world, &cm, handle, true, 1, true), (4, 5));
    assert_eq!(area_tile_in(&world, &cm, handle, false, 1, true), (1, 1));
    cm.continent_ids.as_mut().unwrap()[9] = 1;
    assert_eq!(area_tile_in(&world, &cm, handle, true, 1, true), (1, 1));
}

#[test]
fn depletion_removes_only_an_exhausted_resource_in_the_issuing_world() {
    let (world, [unit, other]) = moving_pair([3, 4]);
    let mut w = world.into_inner();
    let class = crate::ids::ClassId::new(2);
    let mut source = crate::world::UnitClass::new();
    source.fields.mCategory = EEUnitCategory::kUnitCategoryResource;
    w.unit_classes_mut().insert(class, source);
    let item = w.units_mut().get_by_handle_mut(unit).unwrap();
    item.unit.mUnitClass = Some(class);
    item.unit.mResourceAmount = 7;
    use crate::units::step::UnitStep;
    let partial = Departure::Gather { amount: 5 };
    let exhausted = Departure::Gather { amount: 3 };
    assert!(partial.begin(&mut UnitStep::for_tick(&mut w, unit)).is_none());
    assert_eq!(w.units().get_by_handle(unit).unwrap().unit.mResourceAmount, 2);
    assert!(matches!(exhausted.begin(&mut UnitStep::for_tick(&mut w, unit)), Some(DepartureStart::Exhausted)));
    assert_eq!(w.units().get_by_handle(unit).unwrap().unit.mResourceAmount, 0);
    assert!(!take_resource(&mut w, Some(other), 3));
    assert_eq!(w.units().get_by_handle(other).unwrap().unit.mResourceAmount, 0);
}

#[test]
fn death_effect_keeps_resources_until_the_sound_decision() {
    let mut world = crate::World::new();
    let cls = crate::ids::ClassId::new(2);
    let mut c = crate::world::UnitClass::new();
    c.fields.mUnitType = UNIT_TYPE_FARM;
    c.links.mDeathEffect = crate::world::graphic_effects::GraphicEffectId::from_handle(41);
    world.unit_classes_mut().insert(cls, c);
    let mut u = Box::new(crate::world::Unit::new(false));
    u.unit.mUnitClass = Some(cls);
    u.unit.mResourceAmount = 8;
    u.rts.mTileX = OFF_MAP as i32;
    let (id, unit) = world.units_mut().insert_unit(u, false);
    let mut step = crate::units::step::UnitStep::for_tick(&mut world, unit);
    assert!(matches!(step.mark_dead(true), DeathPhase::Effect(effect) if effect.handle() == 41));
    assert_eq!(step.world.units().get(id).unwrap().unit.mResourceAmount, 8);
    assert!(matches!(step.death_sound(), DeathPhase::Ready { complex: false, sight: None }));
    assert_eq!(step.world.units().get(id).unwrap().unit.mResourceAmount, 0);
}

#[test]
fn movement_driver_stops_before_callbacks_for_nonupdating_and_unchanged_coordinates() {
    let sim_world = &mut crate::World::new();
    let (world, [unit, _]) = moving_pair([7, 8]);
    let mut owner = MoveOwner { world: &world, edits: 0 };
    let mut h = Moves::default();
    for update in [false, true] {
        update_move(&mut owner, &mut h, unit, MoveStage::Edit(MoveEdit::Begin { update }), (9, 0), sim_world);
        assert_eq!(world.borrow().units().get_by_handle(unit).unwrap().rts.mTileX, 9);
        assert!(h.log.is_empty());
    }
    assert_eq!(owner.edits, 2);
}

#[test]
fn region_callback_observes_new_tiles_and_references_before_activation() {
    let sim_world = &mut crate::World::new();
    let (world, [unit, _]) = moving_pair([8, 9]);
    let key = {
        let mut world = world.borrow_mut();
        world.set_standalone_rate(1, 1.);
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (slot, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(0, 0, Some(slot));
        world.install_map(map);
        let fields = &mut world.class_mut(crate::ids::ClassId::new(1)).unwrap().fields;
        fields.mCategory = EEUnitCategory::kUnitCategoryAmbient;
        fields.mTileSize = 1;
        world.units().id_of_handle(unit).unwrap()
    };
    let mut owner = MoveOwner { world: &world, edits: 0 };
    let mut entry = || {
        let mut w = world.borrow_mut();
        assert_eq!(w.map().unwrap().tile(0, 0).unwrap().units(), [unit]);
        assert_eq!(w.units().holders(key), Some(2));
        assert!(crate::app::active_ffi::active_list_in(&w, crate::app::active::StepList::Activate).is_empty());
        w.units_mut().get_mut(key).unwrap().unit.mComplexUnit = None;
    };
    let mut h = Moves { on_entry: Some(&mut entry), ..Default::default() };
    let origin = MoveOrigin { coords: (8, 0), complex: true, ..Default::default() };
    update_move(&mut owner, &mut h, unit, MoveStage::Origin(origin), (0, 0), sim_world);
    assert_eq!(owner.edits, 2);
    let w = world.borrow();
    assert!(w.units().get(key).unwrap().unit.mComplexUnit.is_none());
    assert!(crate::app::active_ffi::active_list_in(&w, crate::app::active::StepList::Activate).is_empty());
}

#[test]
fn dying_marks_the_generation_but_only_defers_the_complex_death() {
    use crate::units::step::UnitStep;
    use crate::world::unit::UnitLife as Life;
    for complex in [false, true] {
        let mut world = crate::World::new();
        let mut u = Box::new(crate::world::Unit::new(complex));
        u.rts.mObjectKind.mValue =
            if complex { crate::units::kinds::EE_OBJECT_COMPLEX_UNIT } else { crate::units::kinds::EE_OBJECT_UNIT };
        u.unit.mHitPoints = 8;
        u.rts.mTileX = 3;
        u.rts.mTileY = 4;
        let (key, unit) = world.units_mut().insert_unit(u, complex);
        let death = Departure::Dying { killed: false };
        let start = death.begin(&mut UnitStep::for_tick(&mut world, unit));
        assert_eq!(world.units().life(key), Some(Life::Dying));
        if complex {
            assert!(matches!(start, Some(DepartureStart::Complex)));
            assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 8);
            // The final call after complex teardown must enter base death exactly once.
            let base = Departure::Death { killed: false };
            assert!(matches!(
                base.begin(&mut UnitStep::for_tick(&mut world, unit)),
                Some(DepartureStart::Sight { at: [3, 4], .. })
            ));
        } else {
            assert!(matches!(start, Some(DepartureStart::Marked(DeathPhase::Ready { complex: false, sight: None }))));
            assert_eq!(world.units().get(key).unwrap().unit.mHitPoints, 0);
        }
    }
}
