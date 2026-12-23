use super::*;
use crate::ids::UnitId;
use crate::world::Unit;

#[derive(Debug, PartialEq)]
enum Event {
    ComplexReset,
    Free(u8),
    Removed,
    Media(bool, bool),
    Deactivate,
    Invalidate,
}
use Event::*;

struct Fixture {
    world: crate::World,
    log: Vec<Event>,
}
impl Fixture {
    fn new() -> Self {
        Self { world: crate::World::new(), log: vec![] }
    }
    fn add(&mut self) -> (UnitId, UnitHandle) {
        let (id, _) = self.world.units_mut().insert(Box::new(Unit::new(true)), false);
        (id, self.world.units().key_of(id).unwrap())
    }
    fn unit(&self, u: UnitHandle) -> &Unit {
        rec::unit_in(&self.world, u).unwrap()
    }
}
impl UnitRecords for Fixture {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R, _sim_world: &mut crate::World) -> R {
        change(&mut self.world)
    }
}
impl Lifecycle for Fixture {
    fn reset_complex(&mut self, u: UnitHandle) {
        let unit = self.unit(u);
        assert_eq!(unit.rts.mObjectKind.mValue, EE_OBJECT_COMPLEX_UNIT);
        assert_eq!(unit.rts.mUnitID, u32::MAX);
        assert_eq!(unit.rts.mTileX, -10000);
        assert_eq!(unit.unit.mHitPoints, 0);
        assert!(unit.waypoints.is_some());
        self.log.push(ComplexReset)
    }
    fn free_node(&mut self, u: UnitHandle) {
        self.log.push(Free(self.unit(u).rts.mObjectKind.mValue))
    }
    fn removal_media(&mut self, unit: UnitHandle, complex: bool, _sim_world: &mut crate::World) {
        self.log.push(Removed);
        let background = removal_media(&mut self.world, unit, complex, 81);
        self.log.push(Media(false, background))
    }
    fn invalidate(&mut self, u: UnitHandle, _sim_world: &mut crate::World) {
        deactivate(&mut self.world, u);
        // Observe the real queued deactivation before invalidating its unit.
        let waiting = crate::app::active::Lists::InWorld(&std::cell::RefCell::new(&mut self.world)).take_unborn();
        if !waiting.is_empty() {
            assert_eq!(waiting, [u]);
            assert_eq!(self.unit(u).unit.mHitPoints, 0);
            self.log.push(Deactivate)
        }
        self.log.push(Invalidate)
    }
}
#[test]
fn remove_unloads_in_the_background_unless_shutting_down() {
    let sim_world = &mut crate::World::new();
    let mut h = Fixture::new();
    let (_, u) = h.add();
    h.world.units_mut().get_by_handle_mut(u).unwrap().complex.mIsFoundation = true;
    remove(&mut h, u, true, sim_world);
    assert_eq!(h.log, [Removed, Media(false, true), Invalidate]);
    h.log.clear();
    h.world.shared.begin_shutdown();
    let class = crate::ids::ClassId::new(1);
    h.world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    h.world.class_mut(class).unwrap().fields.mNumUnits = 2;
    let unit = h.world.units_mut().get_by_handle_mut(u).unwrap();
    unit.unit.mUnitClass = Some(class);
    unit.rts.mUnitID = u32::MAX;
    UnitEdit::ComplexSelf.apply_in(&mut h.world, u);
    UnitEdit::HitPoints(5).apply_in(&mut h.world, u);
    remove(&mut h, u, true, sim_world);
    assert_eq!(h.log, [Removed, Media(false, false), Deactivate, Invalidate]);
    h.log.clear();
    remove(&mut h, u, false, sim_world);
    assert_eq!(h.world.class(class).unwrap().fields.mLastUnitGoneTime, 81);
    assert_eq!(h.log, [Removed, Media(false, false), Deactivate, Invalidate]);
}

#[test]
fn copy_from_scales_the_health_fraction() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    let mut h = Fixture::new();
    let mut owner = Box::new(Player::new());
    owner.rts.mPlayerID = 1;
    owner.objects.upgrades = vec![0; 3];
    let [from, to] = [(1, 10), (2, 15)].map(|(idx, max)| {
        let mut class = UnitClass::new();
        class.fields.mUnitType = idx;
        let id = ClassId::new(idx as u16);
        h.world.unit_classes_mut().insert(id, class);
        let mut upgrade = UnitClassUpgrade::new(Some(id));
        upgrade.fields.mMaxHitPoints = max;
        owner.objects.upgrades[idx as usize] = h.world.register_upgrade(upgrade).raw_u64();
        let mut u = Box::new(Unit::new(false));
        u.unit.mUnitClass = Some(id);
        u.rts.mPlayer = PlayerId::new(1);
        u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        h.world.units_mut().insert(u, false).1
    });
    h.world.set_player(PlayerId::new(1).unwrap(), owner);
    let u = rec::unit_mut_in(&mut h.world, from).unwrap();
    u.unit.mHitPoints = 7;
    u.unit.mResourceType = 3;
    u.unit.mResourceAmount = 91;
    let [from, to] = [from, to].map(|unit| UnitHandle::from_u64(unit).unwrap());
    copy_from(&mut h.world, to, Some(from));
    let u = &h.unit(to).unit;
    assert_eq!((u.mHitPoints, u.mResourceType, u.mResourceAmount), (10, 3, 91));
}

#[test]
fn the_inits() {
    let mut h = Fixture::new();
    let u = create_simple(&mut h.world, None, [-2, 3], None);
    let id = h.world.units().id_of_handle(u).unwrap();
    assert_eq!((h.unit(u).rts.mTileX, h.unit(u).rts.mTileY), (-2, 3));
    assert_eq!(h.unit(u).rts.mObjectKind.mValue, EE_OBJECT_UNIT);
    assert!(h.unit(u).rts.mIsValid);
    assert!(h.unit(u).rts.mTileNode.is_none());
    assert_eq!(h.world.units().holders(id), Some(1));
    assert_eq!(h.unit(u).unit.mComplexUnit, None);
    h.world.units_mut().set_holders(id, 2);
    h.log.clear();
    init_complex(&mut h.world, u, None, None);
    assert!(h.log.is_empty());
    assert!(h.unit(u).rts.mIsValid);
    assert_eq!(h.unit(u).rts.mTileNode, crate::ids::TileNodeHandle::from_u64(id.to_raw()));
    assert_eq!(h.world.units().holders(id), Some(2));
    assert_eq!(h.unit(u).unit.mComplexUnit, Some(id));
}

#[test]
fn clear_and_last_dereference_in_the_originals_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Fixture::new();
    let mut unit = Box::new(Unit::new(true));
    unit.rts.mIsValid = true;
    let (id, u) = publish(&mut h.world, unit, false, true);
    assert_eq!(h.unit(u).rts.mObjectKind.mValue, EE_OBJECT_UNIT);
    assert_eq!(h.unit(u).rts.mTileY, -10000);
    h.world.units_mut().get_mut(id).unwrap().rts.mIsValid = true;
    h.log.clear();
    clear(rec::unit_mut_in(&mut h.world, u).unwrap());
    assert!(!h.unit(u).rts.mIsValid);
    last_dereference(&mut h, u, sim_world);
    assert_eq!(h.log, [Free(EE_OBJECT_UNIT)]);
    assert!(h.world.units().get(id).is_none());
}

#[test]
fn the_constructors_and_the_destructor_in_the_originals_order() {
    let sim_world = &mut crate::World::new();
    let mut h = Fixture::new();
    let mut unit = Box::new(Unit::new(true));
    unit.complex.mDisabledReason = 4;
    unit.complex.mFlightTime = 12;
    unit.unit.mHitPoints = 15;
    h.world.units_mut().configure_diagnostics(true, false);
    let (id, u) = publish(&mut h.world, unit, true, true);
    finish_complex(&mut h, u, sim_world);
    assert_eq!(h.unit(u).complex.mDisabledReason, 0);
    assert_eq!(h.world.units().holders(id), Some(0));
    UnitEdit::ComplexSelf.apply_in(&mut h.world, u);
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mCategory = 3;
    h.world.unit_classes_mut().insert(class_id, class);
    let craft = h.world.units_mut().get_mut(id).unwrap();
    craft.unit.mUnitClass = Some(class_id);
    craft.complex.mAmmunition = 1;
    craft.complex.mTargetSearchTimer = 3;
    UnitEdit::SurvivedHit(2).apply_in(&mut h.world, u);
    assert_eq!(h.unit(u).complex.mTargetSearchTimer, 0);
    assert_eq!(h.unit(u).complex.mFlightTime, 12);
    UnitEdit::SurvivedHit(1).apply_in(&mut h.world, u);
    assert_eq!(h.unit(u).unit.mHitPoints, 1);
    UnitEdit::Tile(10, 20).apply_in(&mut h.world, u);
    assert_eq!(h.unit(u).complex.mFlightTime, 0);
    assert_eq!(h.unit(u).rts.mTile, None);
    h.world.units_mut().get_mut(id).unwrap().rts.mIsValid = false;
    assert!(BaseDestruction::begin(&mut h.world, id).finish().is_none());
    assert!(h.world.units().get(id).is_none());
    assert!(BaseDestruction::begin(&mut h.world, id).finish().is_none());
    assert_eq!(h.log, [ComplexReset]);
}
#[test]
fn base_release_resets_holders_and_detaches_the_deferred_id_in_the_same_edit() {
    let mut h = Fixture::new();
    let (id, unit) = h.add();
    initialize_rts(&mut h.world, unit, true);
    let record = h.world.units_mut().get_mut(id).unwrap();
    record.rts.mUnitID = 123;
    record.rts.mIsValid = false;
    h.world.unit_ids.register(123, unit.raw());
    release_node(&mut h.world, unit, None).unwrap();
    let Ok(Some(detached)) = Retirement::AfterFree(unit).advance(&mut h.world) else {
        panic!("invalidated unit should detach without verification");
    };
    assert_eq!(detached.holders, 0);
    assert_eq!(detached.unit.rts.mObjectKind.mValue, 0);
    assert!(detached.unit.rts.mIsNodeFreed);
    assert!(h.world.units().get(id).is_none());
    assert_eq!(h.world.unit_ids.resolve(123, crate::units::ffi::UnitLookup::Held), 0);
}

#[test]
fn retirement_revalidates_the_generation_after_each_verification() {
    for replaced_after_node in [false, true] {
        let mut h = Fixture::new();
        let (id, handle) = h.add();
        initialize_rts(&mut h.world, handle, true);
        let Err(retry @ Retirement::RetryNode(_)) = Retirement::Begin(id).advance(&mut h.world) else {
            panic!("live base node needs verification");
        };
        assert_eq!(h.unit(handle).rts.mObjectKind.mValue, EE_OBJECT_UNIT);
        let retry = if replaced_after_node {
            let Err(detach @ Retirement::RetryDetach(_)) = retry.advance(&mut h.world) else {
                panic!("still valid after node release");
            };
            assert_eq!(h.unit(handle).rts.mObjectKind.mValue, 0);
            assert!(h.unit(handle).rts.mIsNodeFreed);
            detach
        } else {
            retry
        };
        h.world.units_mut().remove(id).unwrap();
        let (replacement, unit) = h.add();
        initialize_rts(&mut h.world, unit, true);
        assert!(matches!(retry.advance(&mut h.world), Ok(None)));
        assert_ne!(id, replacement);
        assert!(h.unit(unit).rts.mTileNode.is_some());
        assert!(h.unit(unit).rts.mIsValid);
    }
}

#[test]
fn unlink_clears_the_tile_link_and_never_removes_a_reused_slot() {
    use crate::world::unit::{RtsUnitLink, Unit, Units};
    let mut units = Units::new();
    let (id, handle) = units.insert(Box::new(Unit::new(false)), false);
    units.get_mut(id).unwrap().tile_node = Some(RtsUnitLink::default());
    let old = unlink_unit(&mut units, id).unwrap();
    assert!(old.unit.tile_node.is_none());
    assert!(units.get_by_handle(handle).is_none());
    let (new_id, _) = units.insert(Box::new(Unit::new(false)), false);
    assert!(unlink_unit(&mut units, id).is_none());
    assert!(units.get(new_id).is_some());
}

#[test]
fn rts_link_and_deferred_id_are_retired_together() {
    let mut h = Fixture::new();
    let (id, unit) = h.add();
    initialize_rts(&mut h.world, unit, true);
    assert!(h.unit(unit).tile_node.is_some());
    assert_eq!(h.unit(unit).rts.mTileNode, crate::ids::TileNodeHandle::from_u64(id.to_raw()));
    assert_eq!(release_node(&mut h.world, unit, None), Err(id));
    let key = 120;
    let record = h.world.units_mut().get_mut(id).unwrap();
    record.rts.mUnitID = key;
    record.rts.mIsValid = false;
    h.world.unit_ids.register(key, unit.raw());
    crate::units::us_fill::insert(&mut h.world, unit, Some((0, None)));
    assert!(h.world.unit_store.contains(key));
    release_node(&mut h.world, unit, None).unwrap();
    let u = h.unit(unit);
    assert!(u.tile_node.is_none() && u.rts.mTileNode.is_none() && u.rts.mIsNodeFreed);
    assert!(!u.rts.mInUnitStore);
    assert!(!h.world.unit_store.contains(key));
    assert_eq!(h.world.unit_ids.resolve(key, crate::units::ffi::UnitLookup::Live), 0);
    assert_eq!(h.world.unit_ids.resolve(key, crate::units::ffi::UnitLookup::Held), unit.raw());
    release_node(&mut h.world, unit, None).unwrap();
    assert_eq!(h.world.unit_ids.resolve(key, crate::units::ffi::UnitLookup::Held), 0);
    initialize_rts(&mut h.world, unit, false);
    let u = h.unit(unit);
    assert!(u.rts.mIsValid && !u.rts.mIsNodeFreed && u.tile_node.is_none());
    assert_eq!(u.rts.mUnitID, u32::MAX);
}

#[test]
fn replacement_after_verification_keeps_its_link() {
    let mut h = Fixture::new();
    let (id, unit) = h.add();
    initialize_rts(&mut h.world, unit, true);
    assert_eq!(release_node(&mut h.world, unit, None), Err(id));
    let old = h.world.units_mut().remove(id).unwrap();
    let (new, handle) = h.world.units_mut().insert(old.unit, false);
    assert_ne!(new, id);
    assert_eq!(handle, unit.raw_u64());
    let handle = unit;
    initialize_rts(&mut h.world, handle, true);
    h.world.units_mut().set_holders(new, 2);
    assert!(!release_verified(&mut h.world, unit, id, true));
    assert_eq!(h.world.units().holders(new), Some(2));
    assert!(h.unit(handle).rts.mTileNode.is_some());
    assert!(release_verified(&mut h.world, unit, new, true));
    assert_eq!(h.world.units().holders(new), Some(0));
    assert!(h.unit(handle).rts.mIsNodeFreed);
}

#[test]
fn rts_and_unit_resets_apply_independently_and_keep_the_dynamic_kind() {
    let mut h = Fixture::new();
    let (id, unit) = h.add();
    let record = h.world.units_mut().get_mut(id).unwrap();
    record.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    record.unit.mHitPoints = 25;
    record.rts.mUnitID = 55;
    reset_rts(rec::unit_mut_in(&mut h.world, unit).unwrap());
    assert_eq!(h.unit(unit).rts.mUnitID, u32::MAX);
    assert_eq!(h.unit(unit).unit.mHitPoints, 25);
    reset_unit(rec::unit_mut_in(&mut h.world, unit).unwrap());
    assert_eq!(h.unit(unit).unit.mHitPoints, 0);
    assert_eq!(h.unit(unit).rts.mObjectKind.mValue, EE_OBJECT_COMPLEX_UNIT);
}

#[test]
fn pool_policy_belongs_to_the_publishing_world() {
    let mut heap = Fixture::new();
    let mut pool = Fixture::new();
    heap.world.units_mut().configure_diagnostics(true, true);
    for _ in 0..2 {
        let (_, handle) = publish(&mut pool.world, Box::new(Unit::new(true)), true, false);
        publish(&mut heap.world, Box::new(Unit::new(true)), true, false);
        assert_eq!(pool.world.units().pooled_handles(), [handle.raw_u64()]);
        assert!(heap.world.units().pooled_handles().is_empty());
        drop(pool.world.units_mut().drain_all());
        drop(heap.world.units_mut().drain_all());
    }
}

#[test]
fn simple_free_and_base_retirement_share_one_borrow_only_on_last_release() {
    use crate::units::{step::UnitStep, unit_calls::NodeRelease};
    let mut h = Fixture::new();
    let (id, handle) = h.add();
    initialize_rts(&mut h.world, handle, true);
    let begin = |world: &mut crate::World, last| NodeRelease::begin(UnitStep::for_tick(world, handle), last);
    assert!(matches!(begin(&mut h.world, true), NodeRelease::Verify(key) if key == id));
    let unit = h.world.units_mut().get_mut(id).unwrap();
    assert!(unit.rts.mTileNode.is_some());
    unit.rts.mIsValid = false;
    unit.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    assert!(matches!(begin(&mut h.world, true), NodeRelease::Model(model) if model.key == id));
    h.world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    assert!(matches!(begin(&mut h.world, false), NodeRelease::Done));
    assert!(h.unit(handle).rts.mIsNodeFreed);
    assert!(h.world.units().contains(id));
    let NodeRelease::Base(BaseDestruction(Ok(Some(entry)))) = begin(&mut h.world, true) else {
        panic!("base retirement should finish before leaving the arena");
    };
    assert!(!h.world.units().contains(id));
    assert_eq!(entry.holders, 0);
    assert_eq!(entry.unit.rts.mObjectKind.mValue, 0);
}

#[test]
fn last_simple_release_runs_both_unregisters_before_dropping_the_record() {
    use crate::units::{ffi::UnitLookup, step::UnitStep, unit_calls::NodeRelease};
    let mut h = Fixture::new();
    let (id, unit) = h.add();
    let key = 137;
    let row = h.world.units_mut().get_mut(id).unwrap();
    row.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    row.rts.mUnitID = key;
    row.rts.mIsValid = false;
    h.world.unit_ids.register(key, unit.raw());
    crate::units::us_fill::insert(&mut h.world, unit, Some((0, None)));
    assert!(h.world.unit_store.contains(key));
    let NodeRelease::Base(base) = NodeRelease::begin(UnitStep::for_tick(&mut h.world, unit), true) else {
        panic!("simple last release should not call back");
    };
    assert!(!h.world.units().contains(id));
    assert!(!h.world.unit_store.contains(key));
    assert_eq!(h.world.unit_ids.resolve(key, UnitLookup::Held), 0);
    assert!(base.finish().is_none());
}

#[test]
fn release_resumes_after_model_and_verification_without_restarting_either() {
    use crate::units::{
        cu_small::ModelPlacement,
        step::UnitStep,
        unit_calls::{NodeEdit, NodeRelease},
    };
    let mut h = Fixture::new();
    let (key, unit) = h.add();
    initialize_rts(&mut h.world, unit, true);
    h.world.units_mut().get_mut(key).unwrap().rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    let advance = |world: &mut crate::World, edit: NodeEdit| edit.apply(UnitStep::for_tick(world, unit), true, false);
    let NodeRelease::Model(model) = advance(&mut h.world, NodeEdit::Begin) else { panic!("expected model release") };
    let NodeRelease::Verify(verified) = advance(&mut h.world, NodeEdit::Cleared(model, ModelPlacement::cleared()))
    else {
        panic!("live unit needs verification")
    };
    assert_eq!(key, verified);
    assert!(!h.unit(unit).rts.mIsNodeFreed);
    assert!(matches!(advance(&mut h.world, NodeEdit::Verified(verified)), NodeRelease::Done));
    assert!(h.unit(unit).rts.mIsNodeFreed);
    assert_eq!(h.world.units().holders(key), Some(0));
    let old = h.world.units_mut().remove(key).unwrap();
    let (other, reused) = h.world.units_mut().insert(old.unit, false);
    assert_eq!(unit.raw_u64(), reused);
    initialize_rts(&mut h.world, unit, true);
    assert!(matches!(
        NodeEdit::Verified(key).apply(UnitStep::for_tick(&mut h.world, unit), true, true),
        NodeRelease::Replaced
    ));
    assert!(h.world.units().get(other).unwrap().rts.mTileNode.is_some());
}
