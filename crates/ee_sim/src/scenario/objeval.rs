//! `EESMObject::Evaluate`: a scenario object's units rebuilt (a dynamic object's every time, a static one's while it
//! has none: the parent's units of the owner's players, or the owner's players' units of the object's classes),
//! then kept or dropped by the state, attribute, selected-by, visible-by, area and nearness filters, shuffled and
//! capped. Release the borrowed phase before recursive evaluations, draws and capture delivery.

use super::area::AreaPoint;
use crate::ids::{PlayerId, SavedUnitId};
use crate::scenario::condition::PlayerReference;
use crate::scenario::fields::EeScenarioObjectFields;
#[cfg(test)]
use crate::scenario::host::ScenarioRead;
use crate::scenario::host::*;
#[cfg(test)]
use crate::scenario::object::accepts_class;
use crate::scenario::object::EeScenarioObjectFilter;
use crate::scenario::placement::{near_unit, NearMode};
use crate::unit_ids::EEUnitActionID;

#[derive(Debug, PartialEq, Eq)]
pub enum ObjectEdit<'a> {
    Clear,
    CopyParent(usize),
    FilterParent(&'a [PlayerId]),
    Erase(usize),
    Created(&'a [u32]),
    Rebuild(&'a [PlayerId], &'a EeScenarioObjectFilter),
    FinishRebuild(Vec<u32>),
}

impl ObjectEdit<'_> {
    /// Resolve the source before mutating the destination. The parent may
    /// refer to the same object, and creation can retire its destination.
    pub(super) fn apply(
        self,
        world: &mut crate::World,
        header: Option<crate::world::view::Header>,
        id: crate::ids::ScenarioElementId,
        manager: Option<crate::ids::ScenarioManagerId>,
    ) {
        use crate::world::unit_arrays::VecMember;
        let view = header.map(|header| header.of(world));
        let source = match self {
            Self::CopyParent(index) => {
                let lists = super::store::ScenarioLists::new(
                    world.scenario(),
                    manager.or_else(|| super::entry::current_manager_in(world)),
                );
                lists.object(index).map_or_else(Vec::new, |obj| obj.units.items.clone())
            }
            Self::FilterParent(owners) => {
                let object = super::store::ScenarioLists::current(world).object_by_id(id).expect("live object");
                super::world_views::matching_parent_units(world, view, &object.fields, &object.units.items, owners)
            }
            Self::Rebuild(players, filter) => {
                super::world_views::matching_player_units(world, view, manager, players, filter)
            }
            _ => Vec::new(),
        };
        let Some(obj) = world.scenario_mut().element_mut(id).and_then(|e| e.as_object_mut()) else {
            assert!(matches!(self, Self::Created(_)), "live object");
            return;
        };
        match self {
            Self::Created(items) => obj.units.assign(items),
            Self::CopyParent(_) | Self::FilterParent(_) | Self::Rebuild(..) => obj.units.items = source,
            Self::FinishRebuild(mut items) => {
                finish_rebuild(&mut obj.fields, &mut items);
                obj.units.items = items;
            }
            Self::Clear => obj.units.clear(),
            Self::Erase(index) => obj.units.remove(index),
        }
    }
}

/// `kActionResourcesRotting`, `kActionUnitRotting`, `kActionDead`, `kActionResourcesDepleting`: states whose units
/// are dead (the dead are included).
pub(super) fn includes_dead(fields: &EeScenarioObjectFields) -> bool {
    matches!(fields.state, 6001..=6004)
}

/// Only the inputs read before evaluation cross the first callback.
/// Later filters resolve the element again, including after recursion.
pub(crate) struct Start {
    pub id: crate::ids::ScenarioElementId,
    pub fields: EeScenarioObjectFields,
    pub before: Option<super::sm_capture::EeScenarioCapObjectBefore>,
}

/// The object and the next operation are sampled in the same world edit.
/// The caller may keep other inputs (such as the dialogue speed) over callbacks.
pub(super) struct Evaluation<T> {
    pub start: Start,
    pub scan: Scan,
    pub boundary: Boundary,
    pub inputs: T,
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
        let fields = object.map(|o| o.fields).unwrap_or_default();
        let before = seed.map(|seed| {
            let units = object.map_or(&[][..], |o| o.units.items.as_slice());
            super::sm_capture::object_before(units, seed)
        });
        Self { id, fields, before }
    }
}

#[derive(Clone, Copy)]
pub struct MemberCheck {
    pub index: usize,
    pub include_dead: bool,
}

impl MemberCheck {
    pub(super) fn eligible(self, unit: ObjectUnit) -> bool {
        (self.include_dead || unit.alive || unit.tree) && (!unit.complex || !unit.part)
    }
}

pub(super) fn state_matches(fields: &EeScenarioObjectFields, unit: ObjectUnit, command: EEUnitActionID) -> bool {
    fields.has_state_check == 0 || (unit.complex && ((fields.has_state_check == 1) == (command as u32 == fields.state)))
}

pub(super) fn attribute_matches(fields: &EeScenarioObjectFields, value: i32) -> bool {
    let in_range = value >= fields.attribute_min as i32 && value <= fields.attribute_max as i32;
    fields.has_attribute_check == 0 || ((fields.has_attribute_check == 1) == in_range)
}

/// Even a failed state or attribute check must run the selected-by player
/// choice for eligible units. It can consume a draw and record a capture.
pub struct Candidate {
    pub id: i32,
    pub passed: bool,
}

#[derive(Default)]
pub struct Selection {
    pub fields: EeScenarioObjectFields,
    pub count: usize,
    pub candidate: Option<Candidate>,
}

impl Selection {
    fn below_minimum(&self) -> bool {
        self.count < self.fields.min_count as usize
    }
}

/// These operations access the same borrowed generation. A pass stops
/// before anything that may replace the selected object or its members.
pub(super) trait Members {
    fn selection(&mut self, member: Option<MemberCheck>) -> Selection;
    fn edit_object(&mut self, edit: ObjectEdit<'_>);
    fn units(&self) -> Vec<u32>;
    fn selected(&self, player: PlayerId, unit: i32) -> bool;
    fn visible(&self, player: PlayerId, unit: i32) -> bool;
}

pub(super) struct Scan {
    include_dead: bool,
    pub(super) area: u32,
    near_object: u32,
    rebuilt: bool,
    index: usize,
}

/// Only the inputs needed after re-entry survive the pass.
pub(super) enum Resume {
    Start(EeScenarioObjectFields),
    Parent(usize),
    Owners { from_parent: bool, players: Vec<PlayerId> },
    Selected(Candidate, Vec<PlayerId>),
    Visible(i32, Vec<PlayerId>),
    Area(SavedUnitId, Option<bool>),
    Near(Option<bool>),
    Shuffled(Vec<u32>),
    Next,
}

pub(super) enum Boundary {
    Parent(u32),
    Owners { from_parent: bool, choice: u32 },
    Selected(Candidate, u32),
    Visible(i32, u32),
    Area(SavedUnitId),
    Near(SavedUnitId, NearMode),
    Shuffle(Vec<u32>),
    Complete(bool),
}

impl Scan {
    pub(super) fn new(include_dead: bool, fields: &EeScenarioObjectFields) -> Self {
        Self {
            include_dead: include_dead || includes_dead(fields),
            area: fields.area,
            near_object: fields.near_object,
            rebuilt: false,
            index: 0,
        }
    }

    pub(super) fn advance(&mut self, object: &mut impl Members, mut resume: Resume) -> Boundary {
        loop {
            let keep = match resume {
                Resume::Start(f) => {
                    if !f.is_select_on_map {
                        if f.is_dynamic {
                            object.edit_object(ObjectEdit::Clear);
                        }
                        let selection = object.selection(None);
                        if selection.count == 0 {
                            self.rebuilt = true;
                            if selection.fields.parent != 0 {
                                return Boundary::Parent(f.parent);
                            }
                            return Boundary::Owners { from_parent: false, choice: selection.fields.owner };
                        }
                    }
                    resume = Resume::Next;
                    continue;
                }
                Resume::Parent(index) => {
                    object.edit_object(ObjectEdit::CopyParent(index));
                    return Boundary::Owners { from_parent: true, choice: object.selection(None).fields.owner };
                }
                Resume::Owners { from_parent, players } => {
                    if from_parent {
                        object.edit_object(ObjectEdit::FilterParent(&players));
                    } else {
                        let filter = EeScenarioObjectFilter::from(&object.selection(None).fields);
                        object.edit_object(ObjectEdit::Rebuild(&players, &filter));
                    }
                    if object.selection(None).below_minimum() {
                        object.edit_object(ObjectEdit::Clear);
                        return Boundary::Complete(false);
                    }
                    resume = Resume::Next;
                    continue;
                }
                Resume::Next => {
                    let selection =
                        object.selection(Some(MemberCheck { index: self.index, include_dead: self.include_dead }));
                    if self.index >= selection.count {
                        if !self.rebuilt {
                            return Boundary::Complete(false);
                        }
                        if selection.below_minimum() {
                            object.edit_object(ObjectEdit::Clear);
                            return Boundary::Complete(false);
                        }
                        return Boundary::Shuffle(object.units());
                    }
                    if let Some(candidate) = selection.candidate {
                        if selection.fields.selected_by_check != 0 {
                            return Boundary::Selected(candidate, selection.fields.selected_by_player);
                        }
                        if candidate.passed {
                            if let Some(check) = visibility_or_area(candidate.id, &selection.fields) {
                                return check;
                            }
                        }
                        candidate.passed
                    } else {
                        false
                    }
                }
                Resume::Selected(candidate, players) => {
                    let fields = object.selection(None).fields;
                    let selected = fields.selected_by_check == 1;
                    let passed =
                        candidate.passed && players.into_iter().all(|p| object.selected(p, candidate.id) == selected);
                    if passed {
                        if let Some(check) = visibility_or_area(candidate.id, &fields) {
                            return check;
                        }
                    }
                    passed
                }
                Resume::Visible(id, players) => {
                    let fields = object.selection(None).fields;
                    let visible = fields.visible_by_check == 1;
                    let passed = players.into_iter().all(|p| object.visible(p, id) == visible);
                    if passed {
                        if let Some(check) = area_or_near(id, &fields) {
                            return check;
                        }
                    }
                    passed
                }
                Resume::Area(id, inside) => {
                    let fields = object.selection(None).fields;
                    let passed = inside == Some(fields.in_area_check == 1);
                    if passed && fields.near_check != 0 {
                        return Boundary::Near(id, NearMode::from_record(fields.near_mode));
                    }
                    passed
                }
                Resume::Near(near) => near == Some(object.selection(None).fields.near_check == 1),
                Resume::Shuffled(items) => {
                    object.edit_object(ObjectEdit::FinishRebuild(items));
                    return Boundary::Complete(object.selection(None).count != 0);
                }
            };
            if keep && !self.rebuilt {
                return Boundary::Complete(true);
            }
            if !keep && self.rebuilt {
                object.edit_object(ObjectEdit::Erase(self.index));
            } else {
                self.index += 1;
            }
            resume = Resume::Next;
        }
    }
}

fn visibility_or_area(id: i32, fields: &EeScenarioObjectFields) -> Option<Boundary> {
    if fields.visible_by_check != 0 {
        Some(Boundary::Visible(id, fields.visible_by_player))
    } else {
        area_or_near(id, fields)
    }
}

fn area_or_near(id: i32, fields: &EeScenarioObjectFields) -> Option<Boundary> {
    let id = SavedUnitId::new(id as u32);
    if fields.in_area_check != 0 {
        Some(Boundary::Area(id))
    } else if fields.near_check != 0 {
        Some(Boundary::Near(id, NearMode::from_record(fields.near_mode)))
    } else {
        None
    }
}

pub(super) trait ObjectHost: Host {
    #[cfg(test)]
    fn advance(&mut self, scan: &mut Scan, resume: Resume, sim_world: &crate::World) -> Boundary;
    fn shuffle(&mut self, items: &mut [u32], sim_world: &mut crate::World);
}

#[cfg(test)]
pub(super) fn evaluate<H: ObjectHost + Members>(h: &mut H, include_dead: bool, sim_world: &mut crate::World) -> bool {
    let f = h.selection(None).fields;
    let mut scan = Scan::new(include_dead, &f);
    let mut resume = Resume::Start(f);
    loop {
        let boundary = h.advance(&mut scan, resume, sim_world);
        match boundary.resolve(h, &scan, sim_world) {
            std::ops::ControlFlow::Break(result) => return result,
            std::ops::ControlFlow::Continue(next) => resume = next,
        }
    }
}

impl Boundary {
    /// Resolve only the operation that required releasing the scan's world.
    pub(super) fn resolve<H: ObjectHost>(
        self,
        h: &mut H,
        scan: &Scan,
        sim_world: &mut crate::World,
    ) -> std::ops::ControlFlow<bool, Resume> {
        use std::ops::ControlFlow::{Break, Continue};
        let mut players = |h: &mut H, choice: u32| PlayerReference(choice).candidates(h, sim_world).1;
        Continue(match self {
            Boundary::Complete(result) => return Break(result),
            Boundary::Parent(index) => {
                h.evaluate_members(index, scan.include_dead, sim_world);
                Resume::Parent(index as usize)
            }
            Boundary::Owners { from_parent, choice } => Resume::Owners { from_parent, players: players(h, choice) },
            Boundary::Selected(candidate, choice) => Resume::Selected(candidate, players(h, choice)),
            Boundary::Visible(id, choice) => Resume::Visible(id, players(h, choice)),
            Boundary::Area(id) => Resume::Area(id, h.area_contains(scan.area, AreaPoint::Unit(id), sim_world)),
            Boundary::Near(id, mode) => {
                let target = scan.near_object;
                let near = if h.selection_check(target, sim_world).is_none() {
                    None
                } else {
                    Some(near_unit(h, target, id, mode, false, sim_world))
                };
                Resume::Near(near)
            }
            Boundary::Shuffle(mut items) => {
                h.shuffle(&mut items, sim_world);
                Resume::Shuffled(items)
            }
        })
    }
}

/// The shuffle can re-enter gameplay. Apply the live limit and selection
/// policy only after every draw has returned.
pub(super) fn finish_rebuild<T>(fields: &mut EeScenarioObjectFields, shuffled: &mut Vec<T>) {
    shuffled.truncate(fields.max_count as usize);
    if !shuffled.is_empty() && !fields.is_dynamic {
        fields.is_select_on_map = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, UnitHandle};
    use crate::scenario::placement::{NearScan, NearStep, Proximity};

    /// Units by id: (state, class type, player, command, attribute); players' unit chains; the object's list; a
    /// log of the parent's evaluations and the shuffles.
    struct World {
        f: EeScenarioObjectFields,
        units: Vec<(Option<ObjectUnit>, u32, i32, EEUnitActionID, i64)>,
        chains: Vec<Vec<i32>>,
        list: Vec<i32>,
        parent: Vec<i32>,
        selected: Vec<(i32, i32)>,
        log: Vec<String>,
    }

    fn world(f: EeScenarioObjectFields) -> World {
        use EEUnitActionID::{kActionIdle as IDLE, kActionInvalid as NONE};
        World {
            f,
            units: vec![
                (Some(ObjectUnit { alive: true, complex: true, ..Default::default() }), 0, 1, IDLE, 50), // 0: alive, complex, player 1, idle, attribute 50
                (Some(ObjectUnit { alive: true, ..Default::default() }), 0, 2, NONE, 10), // 1: alive, no complex, player 2
                (Some(ObjectUnit { ..Default::default() }), 0, 1, NONE, 0),               // 2: dead
                (Some(ObjectUnit { tree: true, ..Default::default() }), 0, 1, NONE, 0),   // 3: a tree (dead but kept)
                (Some(ObjectUnit { alive: true, complex: true, part: true, ..Default::default() }), 0, 1, IDLE, 0), // 4: a later part of a complex unit
                (None, 0, 0, NONE, 0), // 5: gone
            ],
            chains: vec![vec![], vec![0, 2, 3, 4], vec![1]],
            list: vec![],
            parent: vec![0, 1, 2, 3, 5],
            selected: vec![],
            log: vec![],
        }
    }

    impl Proximity for World {
        fn members(&self, _: u32) -> &[u32] {
            &[1]
        }
        fn exists(&self, id: SavedUnitId) -> bool {
            self.units.get(id.raw() as usize).is_some_and(|u| u.0.is_some())
        }
        fn complex(&self, id: SavedUnitId) -> Option<UnitHandle> {
            UnitHandle::from_u64(id.raw().into())
        }
        fn handle(&self, id: SavedUnitId) -> Option<UnitHandle> {
            UnitHandle::from_u64(id.raw().into())
        }
        fn unit_tile(&self, id: SavedUnitId) -> Option<(i32, i32)> {
            Some(match id.raw() {
                0 => (0, 0),
                1 => (5, 1),
                3 => (5, 0),
                _ => (20, 20),
            })
        }
        fn nearest_tile(&self, id: SavedUnitId, _: SavedUnitId) -> (i32, i32) {
            self.unit_tile(id).expect("a placed unit")
        }
        fn line_of_sight(&self, _: SavedUnitId) -> f32 {
            1.5
        }
        fn footprint_distance(&self, _: SavedUnitId, _: (i32, i32)) -> f32 {
            unreachable!()
        }
    }

    impl Host for World {
        fn member_count(&self, _object: u32, _world: &crate::World) -> usize {
            1
        }
        fn member_at(&self, _object: u32, index: usize, _world: &crate::World) -> Option<crate::ids::SavedUnitId> {
            (index == 0).then(|| crate::ids::SavedUnitId::new(1))
        }
        fn selection_check(&self, _object: u32, _world: &crate::World) -> Option<u32> {
            Some(0)
        }
        fn evaluate_members(&mut self, object: u32, include_dead: bool, _world: &mut crate::World) -> bool {
            self.log.push(format!("parent {object} {}", u8::from(include_dead)));
            true
        }
        fn area_contains(&mut self, index: u32, point: AreaPoint, _world: &crate::World) -> Option<bool> {
            let AreaPoint::Unit(unit) = point else { panic!("expected unit") };
            (index != 9).then_some(unit.raw() == 0)
        }
        fn proximity(&mut self, scan: &mut NearScan, _sim_world: &crate::World) -> NearStep {
            scan.step(self)
        }
        fn read(&mut self, op: ScenarioRead, _sim_world: &mut crate::World) -> i64 {
            match op {
                ScenarioRead::Random(low, high) => {
                    self.log.push(format!("draw {low} {high}"));
                    i64::from(low)
                }
                ScenarioRead::NumPlayers => 3,
                ScenarioRead::PlayerExists(_a) => 1,
                ScenarioRead::PlayerHuman(a) => (a.raw() == 1) as i64,
                ScenarioRead::PlayerComputer(a) => (a.raw() == 2) as i64,
                ScenarioRead::CaptureSeed => -1,
                // the target object's one unit 1 at (5, 1), unit 3 at (5, 0), the rest further; sight 1.5
                _ => panic!("read {op:?}"),
            }
        }
    }

    impl ObjectHost for World {
        fn advance(&mut self, scan: &mut Scan, resume: Resume, _sim_world: &crate::World) -> Boundary {
            scan.advance(self, resume)
        }
        fn shuffle(&mut self, items: &mut [u32], _: &mut crate::World) {
            items.reverse();
            self.log.push("shuffle".into());
        }
    }

    impl Members for World {
        fn selected(&self, player: PlayerId, id: i32) -> bool {
            self.selected.contains(&(player.raw().into(), id))
        }
        fn visible(&self, player: PlayerId, _: i32) -> bool {
            player.raw() != 1
        }
        fn units(&self) -> Vec<u32> {
            self.list.iter().map(|&id| id as u32).collect()
        }

        fn selection(&mut self, member: Option<MemberCheck>) -> Selection {
            let candidate = member.and_then(|check| {
                let id = *self.list.get(check.index)?;
                let (unit, _, _, command, value) = *self.units.get(id as usize)?;
                let unit = unit.filter(|&unit| check.eligible(unit))?;
                Some(Candidate {
                    id,
                    passed: state_matches(&self.f, unit, command) && attribute_matches(&self.f, value as i32),
                })
            });
            Selection { fields: self.f, count: self.list.len(), candidate }
        }
        fn edit_object(&mut self, op: ObjectEdit<'_>) {
            let mut world = crate::World::new();
            for (_, raw, ..) in &self.units {
                let id = ClassId::from_saved(raw.cast_signed());
                if world.unit_classes().get(id).is_none() {
                    let mut row = crate::world::UnitClass::new();
                    row.fields.is_scenario_selectable = true;
                    row.fields.unit_type = id;
                    world.unit_classes_mut().insert(id, row);
                }
            }
            match op {
                ObjectEdit::Created(_) => unreachable!("creation only runs in effects"),
                ObjectEdit::Clear => self.list.clear(),
                ObjectEdit::CopyParent(_) => self.list = self.parent.clone(),
                ObjectEdit::FilterParent(owners) => {
                    let filter = EeScenarioObjectFilter::from(&self.f);
                    let mut units = std::mem::take(&mut self.list);
                    units.retain(|&id| {
                        let (unit, class, owner, _, _) = self.units[id as usize];
                        unit.is_some()
                            && accepts_class(&world, &filter, ClassId::from_saved(class.cast_signed()))
                            && owners.iter().any(|player| i32::from(player.raw()) == owner)
                    });
                    self.list = units;
                }
                ObjectEdit::Erase(b) => {
                    self.list.remove(b);
                }
                ObjectEdit::Rebuild(players, filter) => {
                    for &player in players {
                        for id in self.chains[player.index()].clone() {
                            let class = self.units[id as usize].1;
                            if accepts_class(&world, filter, ClassId::from_saved(class.cast_signed())) {
                                self.list.push(id);
                            }
                        }
                    }
                }
                ObjectEdit::FinishRebuild(items) => {
                    self.list = items.into_iter().map(|id| id as i32).collect();
                    finish_rebuild(&mut self.f, &mut self.list);
                }
            }
        }
    }

    fn fields() -> EeScenarioObjectFields {
        // owner 3: every human (player 1)
        EeScenarioObjectFields { owner: 3, max_count: 100, ..Default::default() }
    }

    #[test]
    fn a_static_object_collects_its_owners_units_once_and_then_picks_on_the_map() {
        let sim_world = &mut crate::World::new();
        let mut w = world(fields());
        assert!(evaluate(&mut w, false, sim_world));
        // the dead unit 2 and the later part 4 dropped; the tree kept; shuffled (reversed here)
        assert_eq!(w.list, vec![3, 0]);
        assert!(w.f.is_select_on_map);
        assert_eq!(w.log, ["shuffle"]);
        // picked on the map: no rebuild, the first passing unit ends the loop
        w.log.clear();
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![3, 0]);
        assert!(w.log.is_empty());
        // the dead included
        let mut w = world(fields());
        assert!(evaluate(&mut w, true, sim_world));
        assert_eq!(w.list, vec![3, 2, 0]);
    }

    #[test]
    fn final_limit_is_applied_before_marking_a_static_selection() {
        let sim_world = &mut crate::World::new();
        let mut w = world(EeScenarioObjectFields { max_count: 0, ..fields() });
        assert!(!evaluate(&mut w, false, sim_world));
        assert_eq!(w.log, ["shuffle"]);
        assert!(w.list.is_empty());
        assert!(!w.f.is_select_on_map);
        w.f.max_count = 1;
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, [3]);
        assert!(w.f.is_select_on_map);
    }

    #[test]
    fn min_and_max_counts_and_a_dynamic_object() {
        let sim_world = &mut crate::World::new();
        let mut w = world(EeScenarioObjectFields { min_count: 3, ..fields() });
        assert!(!evaluate(&mut w, false, sim_world));
        assert!(w.list.is_empty());
        assert!(!w.f.is_select_on_map);
        let mut w = world(EeScenarioObjectFields { max_count: 1, is_dynamic: true, ..fields() });
        w.list = vec![1];
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![3]);
        assert!(!w.f.is_select_on_map);
    }

    #[test]
    fn the_parents_units_of_the_owners_players() {
        let sim_world = &mut crate::World::new();
        // owner 4: every computer (player 2)
        let mut w = world(EeScenarioObjectFields { parent: 6, owner: 4, ..fields() });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.log[0], "parent 6 0");
        assert_eq!(w.list, vec![1]);
    }

    #[test]
    fn selection_resumes_on_live_fields_and_scans_until_the_next_callback() {
        let fields =
            EeScenarioObjectFields { is_select_on_map: true, selected_by_check: 1, selected_by_player: 7, ..fields() };
        let mut w = world(fields);
        w.list = vec![2, 4, 5, 0, 1]; // only the last two are eligible
        let mut scan = Scan::new(false, &fields);
        let Boundary::Selected(candidate, 7) = scan.advance(&mut w, Resume::Start(fields)) else {
            panic!("expected the first eligible unit")
        };
        assert_eq!((scan.index, candidate.id), (3, 0));
        // The player choice changes the rule and replaces the remaining unit.
        w.f.selected_by_check = 2;
        w.list[4] = 3;
        w.selected.push((1, 0));
        let Boundary::Selected(next, 7) =
            scan.advance(&mut w, Resume::Selected(candidate, vec![PlayerId::new(1).unwrap()]))
        else {
            panic!("selection must use the updated rule and continue")
        };
        assert_eq!((scan.index, next.id), (4, 3));
        assert!(matches!(
            scan.advance(&mut w, Resume::Selected(next, vec![PlayerId::new(1).unwrap()])),
            Boundary::Complete(true)
        ));
    }

    #[test]
    fn failed_state_still_draws_the_selection_player_for_eligible_members() {
        let sim_world = &mut crate::World::new();
        let mut w = world(EeScenarioObjectFields {
            has_state_check: 1,
            state: 99,
            selected_by_check: 1,
            selected_by_player: 6,
            is_select_on_map: true,
            ..fields()
        });
        w.list = vec![0, 2, 4, 5]; // living, dead, later part, missing
        assert!(!evaluate(&mut w, false, sim_world));
        assert_eq!(w.log, ["draw 1 2"]);
    }

    #[test]
    fn the_filters() {
        let sim_world = &mut crate::World::new();
        // the state: idle units (only complex units have one)
        let mut w = world(EeScenarioObjectFields { has_state_check: 1, state: 5000, ..fields() });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![0]);
        let mut w = world(EeScenarioObjectFields { has_state_check: 2, state: 5000, ..fields() });
        assert!(!evaluate(&mut w, false, sim_world));
        // the attribute in [20, 60], then outside it
        let mut w = world(EeScenarioObjectFields {
            has_attribute_check: 1,
            attribute: 4,
            attribute_min: 20,
            attribute_max: 60,
            ..fields()
        });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![0]);
        let mut w =
            world(EeScenarioObjectFields { has_attribute_check: 2, attribute_min: 20, attribute_max: 60, ..fields() });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![3]);
        // selected by every human (player 1): only unit 3
        let mut w = world(EeScenarioObjectFields { selected_by_check: 1, selected_by_player: 3, ..fields() });
        w.selected = vec![(1, 3)];
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![3]);
        // visible by player 2 (7 = player 1 is unseen by all: 8 = player 2 sees every unit)
        let mut w = world(EeScenarioObjectFields { visible_by_check: 1, visible_by_player: 8, ..fields() });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![3, 0]);
        let mut w = world(EeScenarioObjectFields { visible_by_check: 1, visible_by_player: 7, ..fields() });
        assert!(!evaluate(&mut w, false, sim_world));
        // in the area (unit 0 only); without the area nothing passes either way
        let mut w = world(EeScenarioObjectFields { in_area_check: 1, area: 2, ..fields() });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![0]);
        let mut w = world(EeScenarioObjectFields { in_area_check: 2, area: 9, ..fields() });
        assert!(!evaluate(&mut w, false, sim_world));
        // near the target (unit 3 only), not near it
        let mut w = world(EeScenarioObjectFields { near_check: 1, near_object: 1, ..fields() });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![3]);
        let mut w = world(EeScenarioObjectFields { near_check: 2, near_object: 1, ..fields() });
        assert!(evaluate(&mut w, false, sim_world));
        assert_eq!(w.list, vec![0]);
    }
}
