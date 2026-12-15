use super::*;
use crate::ids::UnitId;
use crate::world::Unit;

#[derive(Debug, PartialEq)]
enum Event {
    RtsReset(u8),
    ComplexReset,
    Initialize(bool),
    Move((i32, i32)),
    Free(u8),
    Retire(UnitId),
    Removed,
    Media(bool, bool),
    Deactivate,
    Invalidate,
    Release(u64),
    Reference(u64),
    Draw(i32, i32),
    Regrow(i32, i32),
    Renew(u32),
}
use Event::*;

struct Fixture {
    world: crate::World,
    log: Vec<Event>,
    shutdown: bool,
    rock: bool,
    due: bool,
}
impl Fixture {
    fn new() -> Self {
        Self { world: crate::World::new(), log: vec![], shutdown: false, rock: false, due: true }
    }
    fn add(&mut self) -> (UnitId, u64) {
        self.world.units_mut().insert(Box::new(Unit::new(true)), false)
    }
    fn unit(&self, u: u64) -> &Unit {
        rec::unit_in(&self.world, u).unwrap()
    }
}
impl Lifecycle for Fixture {
    fn records<R>(&mut self, change: impl FnOnce(&mut crate::World) -> R) -> R {
        change(&mut self.world)
    }
    fn rts_reset(&mut self, u: u64) {
        self.log.push(RtsReset(self.unit(u).rts.mObjectKind.mValue))
    }
    fn reset_complex(&mut self, _: u64) {
        self.log.push(ComplexReset)
    }
    fn initialize(&mut self, _: u64, linked: bool) {
        self.log.push(Initialize(linked))
    }
    fn move_to(&mut self, _: u64, tile: (i32, i32)) {
        self.log.push(Move(tile))
    }
    fn free_node(&mut self, u: u64) {
        self.log.push(Free(self.unit(u).rts.mObjectKind.mValue))
    }
    fn retire(&mut self, id: UnitId) {
        assert_eq!(self.world.units().holders(id), Some(0));
        self.log.push(Retire(id))
    }
    fn removed(&mut self, _: u64) {
        self.log.push(Removed)
    }
    fn shutting_down(&self) -> bool {
        self.shutdown
    }
    fn media(&mut self, _: u64, load: bool, bg: bool) {
        self.log.push(Media(load, bg))
    }
    fn deactivate(&mut self, u: u64) {
        assert_eq!(self.unit(u).unit.mHitPoints, 0);
        self.log.push(Deactivate)
    }
    fn invalidate(&mut self, _: u64) {
        self.log.push(Invalidate)
    }
    fn release(&mut self, u: u64) {
        self.log.push(Release(u))
    }
    fn reference(&mut self, u: u64) {
        self.log.push(Reference(u))
    }
}
impl Forest for Fixture {
    fn kind(&self, _: u64) -> u32 {
        if self.rock {
            0x2fb
        } else {
            1
        }
    }
    fn due_forest(&self, _: u64) -> Option<u64> {
        assert!(!self.rock);
        self.due.then_some(40)
    }
    fn citizen(&self, by: u64) -> bool {
        by == 7
    }
    fn draw(&mut self, min: i32, max: i32) -> i32 {
        self.log.push(Draw(min, max));
        min
    }
    fn regrow(&mut self, forest: u64, _: u64, r: i32, c: i32) {
        assert_eq!(forest, 40);
        self.log.push(Regrow(r, c))
    }
    fn time(&self) -> i32 {
        i32::MAX
    }
    fn renew(&mut self, _: u64, next: u32) {
        self.log.push(Renew(next))
    }
}

#[test]
fn remove_unloads_in_the_background_unless_shutting_down() {
    let mut h = Fixture::new();
    let (_, u) = h.add();
    remove(&mut h, u, true);
    assert_eq!(h.log, [Removed, Media(false, true), Invalidate]);
    h.log.clear();
    h.shutdown = true;
    UnitEdit::ComplexSelf.apply_in(&mut h.world, u);
    UnitEdit::HitPoints(5).apply_in(&mut h.world, u);
    remove(&mut h, u, true);
    assert_eq!(h.log, [Removed, Media(false, false), Deactivate, Invalidate]);
    h.log.clear();
    h.shutdown = false;
    remove(&mut h, u, false);
    load_media(&mut h, u, true);
    assert_eq!(h.log, [Removed, Media(false, false), Deactivate, Invalidate, Media(true, true)]);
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
        owner.objects.upgrades[idx as usize] = h.world.register_upgrade(upgrade);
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
    copy_from(&mut h, to, from);
    let u = &h.unit(to).unit;
    assert_eq!((u.mHitPoints, u.mResourceType, u.mResourceAmount), (10, 3, 91));
}

#[test]
fn the_inits() {
    let mut h = Fixture::new();
    let (id, u) = h.add();
    h.world.units_mut().set_holders(id, 0);
    init_at(&mut h, u, 0, (-2, 3), 0);
    assert_eq!(h.log, [Initialize(false), Move((-2, 3))]);
    assert_eq!(h.world.units().holders(id), Some(1));
    assert_eq!(h.unit(u).unit.mComplexUnit, None);
    h.world.units_mut().set_holders(id, 2);
    h.log.clear();
    init_complex(&mut h, u, 0, 0);
    assert_eq!(h.log, [Initialize(true)]);
    assert_eq!(h.world.units().holders(id), Some(2));
    assert_eq!(h.unit(u).unit.mComplexUnit, Some(id));
}

#[test]
fn regrowing_a_forest() {
    let mut h = Fixture::new();
    regrow_forest(&mut h, 1, 7);
    assert_eq!(h.log, [Draw(0, 2), Draw(1, 2), Regrow(0, 1), Draw(125000, 275000), Renew(i32::MAX as u32 + 125000)]);
    h.log.clear();
    regrow_forest(&mut h, 1, 0);
    assert_eq!(h.log, [Regrow(3, 3), Draw(125000, 275000), Renew(i32::MAX as u32 + 125000)]);
    h.log.clear();
    h.due = false;
    regrow_forest(&mut h, 1, 7);
    h.rock = true;
    regrow_forest(&mut h, 1, 7);
    assert!(h.log.is_empty());
}

#[test]
fn the_last_attacker_moves_its_reference() {
    let mut h = Fixture::new();
    let (_, u) = h.add();
    let (_, a) = h.add();
    let (id, b) = h.add();
    set_last_attacker(&mut h, u, a);
    set_last_attacker(&mut h, u, a);
    set_last_attacker(&mut h, u, b);
    assert_eq!(h.log, [Reference(a), Release(a), Reference(b)]);
    assert_eq!(h.unit(u).complex.mLastAttacker, Some(id));
}

#[test]
fn clear_and_last_dereference_in_the_originals_order() {
    let mut h = Fixture::new();
    let (id, u) = h.add();
    h.world.units_mut().get_mut(id).unwrap().rts.mIsValid = true;
    construct(&mut h, id, false);
    h.log.clear();
    clear(&mut h, u);
    assert!(!h.unit(u).rts.mIsValid);
    last_dereference(&mut h, u);
    assert_eq!(h.log, [RtsReset(EE_OBJECT_UNIT), Free(EE_OBJECT_UNIT), Retire(id)]);
}

#[test]
fn the_constructors_and_the_destructor_in_the_originals_order() {
    let mut h = Fixture::new();
    let (id, u) = h.add();
    let cx = &mut h.world.units_mut().get_mut(id).unwrap().complex;
    cx.mDisabledReason = 4;
    cx.mFlightTime = 12;
    construct(&mut h, id, false);
    construct(&mut h, id, true);
    assert_eq!(h.unit(u).complex.mDisabledReason, 0);
    assert_eq!(h.world.units().holders(id), Some(0));
    UnitEdit::ComplexSelf.apply_in(&mut h.world, u);
    UnitEdit::ClearFlightTime.apply_in(&mut h.world, u);
    UnitEdit::Tile(10, 20).apply_in(&mut h.world, u);
    assert_eq!(h.unit(u).complex.mFlightTime, 0);
    assert_eq!(h.unit(u).rts.mTile, None);
    h.world.units_mut().get_mut(id).unwrap().rts.mIsValid = false;
    destroy(&mut h, id);
    assert!(h.world.units().get(id).is_none());
    destroy(&mut h, id);
    assert_eq!(h.log, [RtsReset(EE_OBJECT_UNIT), RtsReset(EE_OBJECT_COMPLEX_UNIT), ComplexReset, Free(EE_OBJECT_UNIT)]);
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
