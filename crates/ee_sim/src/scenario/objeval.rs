//! `EESMObject::Evaluate`: a scenario object's units rebuilt (a dynamic object's every time, a static one's while it
//! has none: the parent's units of the owner's players, or the owner's players' units of the object's classes),
//! then kept or dropped by the state, attribute, selected-by, visible-by, area and nearness filters, shuffled and
//! capped. The units stay the C++ object's list, read and changed by operation (`ScenarioRead`,
//! `ObjectEdit`): a filter can evaluate another object, or this one again, in the middle of the loop,
//! as in the original. The object's numbers are read again at each use (the same reason).

#![allow(clippy::unnecessary_cast)]

use crate::scenario::condition::choose_player_recorded;
use crate::scenario::fields::EeScenarioObjectFields;
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
use crate::scenario::object::{accepts_class, EeScenarioObjectFilter};
use crate::scenario::placement::near_unit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectEdit<'a> {
    Clear,
    CopyParent(usize),
    Erase(usize),
    Created(&'a [u32]),
    Rebuild(&'a [i32], &'a EeScenarioObjectFilter),
    FinishRebuild,
}

impl ObjectEdit<'_> {
    /// Resolve the source before mutating the destination. The parent may
    /// refer to the same object, and creation can retire its destination.
    pub(super) fn apply(
        self,
        world: &mut crate::World,
        view: Option<crate::world::WorldView<'_>>,
        id: crate::ids::ScenarioElementId,
        shuffled: Option<Vec<u32>>,
    ) {
        use crate::world::unit_arrays::VecMember;
        let source = match self {
            Self::CopyParent(index) => {
                let lists = super::store::ScenarioLists::new(world.scenario(), super::entry::current_manager_in(world));
                lists.object(index).map_or_else(Vec::new, |obj| obj.mUnits.items.clone())
            }
            Self::Rebuild(players, filter) => super::world_views::matching_player_units(world, view, players, filter),
            _ => Vec::new(),
        };
        let Some(obj) = world.scenario_mut().element_mut(id).and_then(|e| e.as_object_mut()) else {
            assert!(matches!(self, Self::Created(_)), "live object");
            return;
        };
        match self {
            Self::Created(items) => obj.mUnits.assign(items),
            Self::CopyParent(_) | Self::Rebuild(..) => obj.mUnits.items = source,
            Self::FinishRebuild => {
                let mut items = shuffled.expect("shuffled object list");
                finish_rebuild(&mut obj.mFields, &mut items);
                obj.mUnits.items = items;
            }
            Self::Clear => obj.mUnits.clear(),
            Self::Erase(index) => obj.mUnits.remove(index),
        }
    }
}

/// `kActionResourcesRotting`, `kActionUnitRotting`, `kActionDead`, `kActionResourcesDepleting`: states whose units
/// are dead (the dead are included).
const EE_SCENARIO_DEAD_STATES: [u32; 4] = [6001, 6002, 6003, 6004];

/// Only the inputs read before evaluation cross the first callback.
/// Later filters resolve the element again, including after recursion.
pub(crate) struct Start {
    pub id: crate::ids::ScenarioElementId,
    pub fields: EeScenarioObjectFields,
    pub before: Option<super::sm_capture::EeScenarioCapObjectBefore>,
}

impl Start {
    pub(super) fn at(lists: &super::store::ScenarioLists<'_>, index: u32, seed: Option<u32>) -> Option<Self> {
        let id = *lists.list(super::lists::ScenarioElementKind::Objects).get(index as usize)?;
        Some(Self::read(lists, id, seed))
    }

    pub(super) fn read(
        lists: &super::store::ScenarioLists<'_>,
        id: crate::ids::ScenarioElementId,
        seed: Option<u32>,
    ) -> Self {
        let object = lists.object_by_id(id);
        let fields = object.map(|o| o.mFields).unwrap_or_default();
        let before = seed.map(|seed| {
            let units = object.map_or(&[][..], |o| o.mUnits.items.as_slice());
            super::sm_capture::object_before(units, seed)
        });
        Self { id, fields, before }
    }
}

/// Each read resolves the active object again after any nested evaluation.
pub trait ObjectHost: Host {
    fn fields(&mut self) -> EeScenarioObjectFields;
    fn edit_object(&mut self, edit: ObjectEdit<'_>);
}

fn count<H: ObjectHost>(h: &mut H) -> i64 {
    h.read(ScenarioRead::ContextUnitCount)
}

fn unit_at<H: ObjectHost>(h: &mut H, i: i64) -> i32 {
    h.read(ScenarioRead::ContextUnitAt(i as i32)) as i32
}

fn filter<H: ObjectHost>(h: &mut H) -> EeScenarioObjectFilter {
    EeScenarioObjectFilter::from(&h.fields())
}

/// `ChoosePlayer(the object's choice read by pick, &list, false)`.
fn players<H: ObjectHost>(h: &mut H, pick: fn(&EeScenarioObjectFields) -> u32) -> Vec<i32> {
    let kind = pick(&h.fields());
    choose_player_recorded(h, kind as i32, false, true).1
}

/// `EESMObject::Evaluate(include_dead)`: whether a unit passes.
pub fn evaluate<H: ObjectHost>(h: &mut H, include_dead: bool) -> bool {
    let fields = h.fields();
    evaluate_from(h, include_dead, fields)
}

/// Only the parent, nearness target, area and initial flags come from
/// this snapshot. Filters still read live fields after nested evaluations.
pub(super) fn evaluate_from<H: ObjectHost>(h: &mut H, include_dead: bool, f: EeScenarioObjectFields) -> bool {
    let (parent, target, area) = (f.mParent as i32, f.mNearObject as i32, f.mArea as i32);
    let include = include_dead || EE_SCENARIO_DEAD_STATES.contains(&f.mState);
    let mut rebuilt = false;
    if !f.mIsSelectOnMap {
        if f.mIsDynamic {
            h.edit_object(ObjectEdit::Clear);
        }
        if count(h) == 0 {
            rebuilt = true;
            if h.fields().mParent != 0 {
                h.read(ScenarioRead::EvaluateObject(parent, include as i32));
                h.edit_object(ObjectEdit::CopyParent(parent as usize));
                let owners = players(h, |f| f.mOwner);
                let mut i: i64 = 0;
                while i < count(h) {
                    let id = unit_at(h, i);
                    let mut keep = h.object_unit(id).is_some();
                    if keep {
                        let class = h.read(ScenarioRead::UnitClassType(id)) as u32;
                        let o = filter(h);
                        keep = accepts_class(h, &o, class);
                    }
                    if keep {
                        let player = h.read(ScenarioRead::UnitPlayer(id)) as i32;
                        keep = owners.contains(&player);
                    }
                    if !keep {
                        h.edit_object(ObjectEdit::Erase(i as usize));
                        i -= 1;
                    }
                    i += 1;
                }
            } else {
                let owners = players(h, |f| f.mOwner);
                let o = filter(h);
                h.edit_object(ObjectEdit::Rebuild(&owners, &o));
            }
            if (count(h) as u64) < h.fields().mMinCount as u64 {
                h.edit_object(ObjectEdit::Clear);
            }
        }
    }
    let mut result = false;
    let mut i: i64 = 0;
    while i < count(h) {
        let id = unit_at(h, i);
        let mut keep = false;
        if let Some(unit) = h.object_unit(id).filter(|u| (include || u.alive || u.tree) && (!u.complex || !u.part)) {
            let f = h.fields();
            if f.mHasStateCheck == 0 {
                keep = true;
            } else if unit.complex {
                let command = h.read(ScenarioRead::UnitCommand(id)) as i32 as u32;
                keep = if f.mHasStateCheck == 1 { command == f.mState } else { command != f.mState };
            }
            if keep && h.fields().mHasAttributeCheck != 0 {
                let f = h.fields();
                let value =
                    h.read(ScenarioRead::UnitAttribute(id, f.mAttribute as i32, f.mIsAttributePercent as i32)) as i32;
                let f = h.fields();
                let (min, max) = (f.mAttributeMin as i32, f.mAttributeMax as i32);
                keep =
                    if f.mHasAttributeCheck == 1 { value >= min && value <= max } else { value < min || value > max };
            }
            if h.fields().mSelectedByCheck != 0 {
                for p in players(h, |f| f.mSelectedByPlayer) {
                    let selected = |h: &mut H| h.read(ScenarioRead::UnitSelectedBy(p, id)) != 0;
                    keep = if h.fields().mSelectedByCheck == 1 { keep && selected(h) } else { keep && !selected(h) };
                }
            }
            if keep && h.fields().mVisibleByCheck != 0 {
                for p in players(h, |f| f.mVisibleByPlayer) {
                    let seen = |h: &mut H| h.read(ScenarioRead::UnitSeenBy(id, p)) != 0;
                    keep = if h.fields().mVisibleByCheck == 1 { keep && seen(h) } else { keep && !seen(h) };
                }
            }
            if keep && h.fields().mInAreaCheck != 0 {
                let inside = h.read(ScenarioRead::AreaContainsUnit(area, id));
                keep = if h.fields().mInAreaCheck == 1 { inside == 1 } else { inside == 0 };
            }
            if keep && h.fields().mNearCheck != 0 {
                let mode = h.fields().mNearMode as i32;
                // the target's IsNearUnit (placement.rs), -1 without the target
                let near = if h.read(ScenarioRead::ObjectExists(target)) == 0 {
                    -1
                } else {
                    near_unit(h, target, id, mode, false) as i64
                };
                keep = if h.fields().mNearCheck == 1 { near == 1 } else { near == 0 };
            }
        }
        if !keep && rebuilt {
            h.edit_object(ObjectEdit::Erase(i as usize));
            i -= 1;
        } else {
            result = result || keep;
            if result && !rebuilt {
                break;
            }
        }
        i += 1;
    }
    if rebuilt {
        if (count(h) as u64) < h.fields().mMinCount as u64 {
            h.edit_object(ObjectEdit::Clear);
        } else {
            h.edit_object(ObjectEdit::FinishRebuild);
        }
        result = count(h) > 0;
    }
    result
}

/// The shuffle can re-enter gameplay. Apply the live limit and selection
/// policy only after every draw has returned.
pub(super) fn finish_rebuild<T>(fields: &mut EeScenarioObjectFields, shuffled: &mut Vec<T>) {
    shuffled.truncate(fields.mMaxCount as usize);
    if !shuffled.is_empty() && !fields.mIsDynamic {
        fields.mIsSelectOnMap = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::placement::{NearScan, NearStep, Proximity};

    /// Units by id: (state, class type, player, command, attribute); players' unit chains; the object's list; a
    /// log of the parent's evaluations and the shuffles.
    struct World {
        f: EeScenarioObjectFields,
        units: Vec<(Option<ObjectUnit>, u32, i32, i64, i64)>,
        chains: Vec<Vec<i32>>,
        list: Vec<i32>,
        parent: Vec<i32>,
        selected: Vec<(i32, i32)>,
        log: Vec<String>,
    }

    fn world(f: EeScenarioObjectFields) -> World {
        World {
            f,
            units: vec![
                (Some(ObjectUnit { alive: true, complex: true, ..Default::default() }), 0, 1, 7, 50), // 0: alive, complex, player 1, command 7, attribute 50
                (Some(ObjectUnit { alive: true, ..Default::default() }), 0, 2, 0, 10), // 1: alive, no complex, player 2
                (Some(ObjectUnit { ..Default::default() }), 0, 1, 0, 0),               // 2: dead
                (Some(ObjectUnit { tree: true, ..Default::default() }), 0, 1, 0, 0),   // 3: a tree (dead but kept)
                (Some(ObjectUnit { alive: true, complex: true, part: true, ..Default::default() }), 0, 1, 7, 0), // 4: a later part of a complex unit
                (None, 0, 0, 0, 0), // 5: gone
            ],
            chains: vec![vec![], vec![0, 2, 3, 4], vec![1]],
            list: vec![],
            parent: vec![0, 1, 2, 3, 5],
            selected: vec![],
            log: vec![],
        }
    }

    impl Proximity for World {
        fn members(&self, _: i32) -> &[u32] {
            &[1]
        }
        fn exists(&self, id: i32) -> bool {
            self.units.get(id.max(0) as usize).is_some_and(|u| u.0.is_some())
        }
        fn complex(&self, id: i32) -> u64 {
            id as u64
        }
        fn handle(&self, id: i32) -> u64 {
            id as u64
        }
        fn unit_tile(&self, id: i32) -> (i32, i32) {
            match id {
                0 => (0, 0),
                1 => (5, 1),
                3 => (5, 0),
                _ => (20, 20),
            }
        }
        fn nearest_tile(&self, id: i32, _: i32) -> (i32, i32) {
            self.unit_tile(id)
        }
        fn line_of_sight(&self, _: i32) -> f32 {
            1.5
        }
        fn footprint_distance(&self, _: i32, _: (i32, i32)) -> f32 {
            unreachable!()
        }
    }

    impl Host for World {
        fn object_unit(&mut self, id: i32) -> Option<ObjectUnit> {
            self.units.get(id.max(0) as usize)?.0
        }
        fn proximity(&mut self, scan: &mut NearScan) -> NearStep {
            scan.step(self)
        }
        fn read(&mut self, op: ScenarioRead) -> i64 {
            let u = |a: i32| self.units.get(a.max(0) as usize).copied().unwrap_or((None, 0, 0, 0, 0));
            match op {
                ScenarioRead::NumPlayers => 3,
                ScenarioRead::PlayerExists(_a) => 1,
                ScenarioRead::PlayerHuman(a) => (a == 1) as i64,
                ScenarioRead::PlayerComputer(a) => (a == 2) as i64,
                ScenarioRead::CaptureSeed => -1,
                ScenarioRead::ClassSelectable(_a) | ScenarioRead::ClassExists(_a) => 1,
                ScenarioRead::ClassCategory(_) | ScenarioRead::CategoryInSet(_, _) => 0,
                ScenarioRead::ContextUnitCount => self.list.len() as i64,
                ScenarioRead::ContextUnitAt(a) => self.list[a as usize] as i64,
                ScenarioRead::EvaluateObject(a, b) => {
                    self.log.push(format!("parent {a} {b}"));
                    1
                }
                ScenarioRead::UnitClassType(a) => u(a).1 as i64,
                ScenarioRead::UnitPlayer(a) => u(a).2 as i64,
                ScenarioRead::UnitCommand(a) => u(a).3,
                ScenarioRead::UnitAttribute(a, b, c) => {
                    assert_eq!((b, c), (self.f.mAttribute as i32, self.f.mIsAttributePercent as i32));
                    u(a).4
                }
                ScenarioRead::UnitSelectedBy(a, b) => self.selected.contains(&(a, b)) as i64,
                ScenarioRead::UnitSeenBy(_a, b) => (b != 1) as i64,
                ScenarioRead::AreaContainsUnit(a, b) => {
                    if a == 9 {
                        -1
                    } else {
                        (b == 0) as i64
                    }
                }
                // the target object's one unit 1 at (5, 1), unit 3 at (5, 0), the rest further; sight 1.5
                ScenarioRead::ObjectExists(_a) => 1,
                ScenarioRead::ObjectUnitCount(_a) => 1,
                ScenarioRead::ObjectUnitAt(_a, _b) => 1,
                _ => panic!("read {op:?}"),
            }
        }
    }

    impl ObjectHost for World {
        fn fields(&mut self) -> EeScenarioObjectFields {
            self.f
        }
        fn edit_object(&mut self, op: ObjectEdit<'_>) {
            match op {
                ObjectEdit::Created(_) => unreachable!("creation only runs in effects"),
                ObjectEdit::Clear => self.list.clear(),
                ObjectEdit::CopyParent(_) => self.list = self.parent.clone(),
                ObjectEdit::Erase(b) => {
                    self.list.remove(b);
                }
                ObjectEdit::Rebuild(players, filter) => {
                    for &player in players {
                        for id in self.chains[player as usize].clone() {
                            let class = self.units[id as usize].1;
                            if accepts_class(self, filter, class) {
                                self.list.push(id);
                            }
                        }
                    }
                }
                ObjectEdit::FinishRebuild => {
                    self.list.reverse();
                    self.log.push("shuffle".into());
                    finish_rebuild(&mut self.f, &mut self.list);
                }
            }
        }
    }

    fn fields() -> EeScenarioObjectFields {
        // owner 3: every human (player 1)
        EeScenarioObjectFields { mOwner: 3, mMaxCount: 100, ..Default::default() }
    }

    #[test]
    fn a_static_object_collects_its_owners_units_once_and_then_picks_on_the_map() {
        let mut w = world(fields());
        assert!(evaluate(&mut w, false));
        // the dead unit 2 and the later part 4 dropped; the tree kept; shuffled (reversed here)
        assert_eq!(w.list, vec![3, 0]);
        assert!(w.f.mIsSelectOnMap);
        assert_eq!(w.log, ["shuffle"]);
        // picked on the map: no rebuild, the first passing unit ends the loop
        w.log.clear();
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![3, 0]);
        assert!(w.log.is_empty());
        // the dead included
        let mut w = world(fields());
        assert!(evaluate(&mut w, true));
        assert_eq!(w.list, vec![3, 2, 0]);
    }

    #[test]
    fn final_limit_is_applied_before_marking_a_static_selection() {
        let mut w = world(EeScenarioObjectFields { mMaxCount: 0, ..fields() });
        assert!(!evaluate(&mut w, false));
        assert_eq!(w.log, ["shuffle"]);
        assert!(w.list.is_empty());
        assert!(!w.f.mIsSelectOnMap);
        w.f.mMaxCount = 1;
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, [3]);
        assert!(w.f.mIsSelectOnMap);
    }

    #[test]
    fn min_and_max_counts_and_a_dynamic_object() {
        let mut w = world(EeScenarioObjectFields { mMinCount: 3, ..fields() });
        assert!(!evaluate(&mut w, false));
        assert!(w.list.is_empty());
        assert!(!w.f.mIsSelectOnMap);
        let mut w = world(EeScenarioObjectFields { mMaxCount: 1, mIsDynamic: true, ..fields() });
        w.list = vec![1];
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![3]);
        assert!(!w.f.mIsSelectOnMap);
    }

    #[test]
    fn the_parents_units_of_the_owners_players() {
        // owner 4: every computer (player 2)
        let mut w = world(EeScenarioObjectFields { mParent: 6, mOwner: 4, ..fields() });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.log[0], "parent 6 0");
        assert_eq!(w.list, vec![1]);
    }

    #[test]
    fn the_filters() {
        // the state: units with command 7 (only complex units have one)
        let mut w = world(EeScenarioObjectFields { mHasStateCheck: 1, mState: 7, ..fields() });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![0]);
        let mut w = world(EeScenarioObjectFields { mHasStateCheck: 2, mState: 7, ..fields() });
        assert!(!evaluate(&mut w, false));
        // the attribute in [20, 60], then outside it
        let mut w = world(EeScenarioObjectFields {
            mHasAttributeCheck: 1,
            mAttribute: 4,
            mAttributeMin: 20,
            mAttributeMax: 60,
            ..fields()
        });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![0]);
        let mut w =
            world(EeScenarioObjectFields { mHasAttributeCheck: 2, mAttributeMin: 20, mAttributeMax: 60, ..fields() });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![3]);
        // selected by every human (player 1): only unit 3
        let mut w = world(EeScenarioObjectFields { mSelectedByCheck: 1, mSelectedByPlayer: 3, ..fields() });
        w.selected = vec![(1, 3)];
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![3]);
        // visible by player 2 (7 = player 1 is unseen by all: 8 = player 2 sees every unit)
        let mut w = world(EeScenarioObjectFields { mVisibleByCheck: 1, mVisibleByPlayer: 8, ..fields() });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![3, 0]);
        let mut w = world(EeScenarioObjectFields { mVisibleByCheck: 1, mVisibleByPlayer: 7, ..fields() });
        assert!(!evaluate(&mut w, false));
        // in the area (unit 0 only); without the area nothing passes either way
        let mut w = world(EeScenarioObjectFields { mInAreaCheck: 1, mArea: 2, ..fields() });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![0]);
        let mut w = world(EeScenarioObjectFields { mInAreaCheck: 2, mArea: 9, ..fields() });
        assert!(!evaluate(&mut w, false));
        // near the target (unit 3 only), not near it
        let mut w = world(EeScenarioObjectFields { mNearCheck: 1, mNearObject: 1, ..fields() });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![3]);
        let mut w = world(EeScenarioObjectFields { mNearCheck: 2, mNearObject: 1, ..fields() });
        assert!(evaluate(&mut w, false));
        assert_eq!(w.list, vec![0]);
    }
}
