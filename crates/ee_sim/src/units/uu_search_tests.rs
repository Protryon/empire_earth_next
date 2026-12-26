use super::*;
use crate::ids::ClassId;
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use std::collections::HashMap;

/// A unit that no table holds.
const fn u(number: usize) -> Option<UnitHandle> {
    Some(UnitHandle::fixture(number))
}

#[derive(Debug, PartialEq)]
enum Event {
    Class(Option<UnitHandle>),
    Id,
    Neighbors(Option<UnitHandle>),
    Complex(Option<UnitHandle>),
    CheckIgnored,
    Ignored(Option<UnitHandle>, Option<UnitHandle>, bool),
    Ignore(Option<UnitHandle>, Option<UnitHandle>),
    Retarget(Option<UnitHandle>, Option<GoalId>, Option<UnitHandle>),
    Screen(Option<UnitHandle>),
}
#[derive(Default)]
struct Mock {
    reads: usize,
    log: Vec<Event>,
    stats: EeCombatSearchIn,
    candidate: Candidate,
    candidate_reads: usize,
    complex: HashMap<Option<UnitHandle>, Option<UnitHandle>>,
    attackable: bool,
    has_ignored: bool,
    gather: Option<(Option<UnitHandle>, Option<UnitHandle>)>,
    kind_six: Option<(Option<UnitHandle>, Option<UnitHandle>)>,
    reach: Vec<(Option<UnitHandle>, [i32; 2])>,
    capture: Option<std::sync::Arc<crate::app::capture::Recording>>,
    records: Vec<Record>,
}

impl SearchData for Mock {
    fn tile(&self, _t: Option<UnitHandle>) -> (i32, i32) {
        (2, 3)
    }
    fn position(&self, _t: Option<UnitHandle>) -> (f32, f32) {
        (2.25, 3.5)
    }
    fn target(&self, t: Option<UnitHandle>) -> EeCombatSearchTarget {
        EeCombatSearchTarget { unit_type: ClassId::new(UnitHandle::opt_u64(t) as u16), ..Default::default() }
    }
    fn nature(&self, _t: Option<UnitHandle>) -> bool {
        self.candidate.nature
    }
    fn wall(&self, _t: Option<UnitHandle>) -> bool {
        false
    }

    fn candidate(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, technology: TechnologyOwner) -> Candidate {
        self.candidate_reads += 1;
        let kind_six = match technology {
            TechnologyOwner::Skip => false,
            TechnologyOwner::Target => self.kind_six == Some((t, t)),
            TechnologyOwner::Observer => self.kind_six == Some((unit, t)),
        };
        Candidate { kind_six, ..self.candidate }
    }
    fn attacked_by(&mut self, _uni_t: Option<UnitHandle>, _t: Option<UnitHandle>) -> bool {
        false
    }
    fn visible_class(
        &mut self,
        _unit: Option<UnitHandle>,
        t: Option<UnitHandle>,
        mode: TargetMode,
    ) -> Option<UnitClassHandle> {
        (mode != TargetMode::List || self.complex(t).is_some()).then_some(UnitClassHandle::fixture(1))
    }
    fn stats(&self, _: Option<UnitHandle>) -> EeCombatSearchIn {
        self.stats
    }
    fn pursuit_record(&self) -> Option<Record> {
        self.begin_record(TAG_CBPU)
    }
    fn neighbors(&mut self, unit: Option<UnitHandle>) -> RtsUnitLink {
        self.log.push(Event::Neighbors(unit));
        if unit == Some(UNIT) || unit == Some(UnitHandle::fixture(5)) {
            RtsUnitLink { prev: Some(Before::Unit(UnitHandle::fixture(7))), next: Some(UnitHandle::fixture(8)) }
        } else {
            RtsUnitLink::default()
        }
    }
    fn footprint(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>) -> (i32, i32) {
        (3, 4)
    }
    fn pursuing(&mut self, t: Option<UnitHandle>, unit: Option<UnitHandle>, include_gather: bool) -> bool {
        self.gather == Some((t, unit)) && include_gather
    }
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        self.log.push(Event::Complex(unit));
        self.complex.get(&unit).copied().flatten()
    }
    fn id(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.log.push(Event::Id);
        UnitHandle::opt_u64(unit) as i32 * 10
    }
    fn class(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
        self.log.push(Event::Class(unit));
        unit.and_then(|unit| UnitClassHandle::from_raw(unit.raw()))
    }
    fn priest(&mut self, _class: Option<UnitClassHandle>) -> bool {
        false
    }
    fn can_attack_class(&mut self, _unit: Option<UnitHandle>, _class: Option<UnitClassHandle>) -> bool {
        self.attackable
    }
    fn has_ignored(&mut self, _unit: Option<UnitHandle>) -> bool {
        self.log.push(Event::CheckIgnored);
        self.has_ignored
    }
}

impl SrHost for Mock {
    type Data<'w> = Self;
    fn read<R>(&mut self, f: impl FnOnce(&mut Self::Data<'_>) -> R, _sim_world: &crate::World) -> R {
        self.reads += 1;
        f(self)
    }

    fn list_stats(&mut self, _unit: Option<UnitHandle>, _sim_world: &crate::World) -> EeCombatSearchIn {
        self.stats
    }
    fn region_part_allowed(
        &mut self,
        _: Option<UnitHandle>,
        _: (Option<UnitHandle>, UnitClassHandle),
        _sim_world: &mut crate::World,
    ) -> bool {
        true
    }
    fn can_convert(
        &mut self,
        _uni_t: Option<UnitHandle>,
        _t: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> bool {
        false
    }
    fn ignored(
        &mut self,
        unit: Option<UnitHandle>,
        t: Option<UnitHandle>,
        check_location: bool,
        _sim_world: &mut crate::World,
    ) -> bool {
        self.log.push(Event::Ignored(unit, t, check_location));
        false
    }
    fn ignore(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.log.push(Event::Ignore(unit, t))
    }
    fn retarget(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        t: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.log.push(Event::Retarget(unit, goal, t))
    }
    fn distance_squared(
        &mut self,
        unit: Option<UnitHandle>,
        t: Option<UnitHandle>,
        center: Option<[f32; 2]>,
        _sim_world: &mut crate::World,
    ) -> f32 {
        assert_eq!((unit, t, center), (Some(UNIT), Some(UnitHandle::fixture(5)), Some([1., 2.])));
        2.5
    }
    fn attack_factor(&mut self, _uni_t: Option<UnitHandle>, _t: Option<UnitHandle>, _sim_world: &crate::World) -> f32 {
        0.
    }

    fn line_blocked(
        &mut self,
        _unit: Option<UnitHandle>,
        _target: Option<UnitHandle>,
        _line: &mut EeUnitsSrLine,
        _sim_world: &crate::World,
    ) -> bool {
        false
    }
    fn reachable(
        &mut self,
        _unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        tile: &mut [i32; 2],
        _sim_world: &mut crate::World,
    ) -> bool {
        self.reach.push((target, *tile));
        *tile = [10, 21];
        true
    }
    fn screen_unit(
        &mut self,
        _screen: TargetScreen,
        candidate: Option<UnitHandle>,
        area: &EeCombatFindTargetIn,
        _sim_world: &mut crate::World,
    ) -> Option<RegionCandidate> {
        assert_eq!((area.left, area.top, area.right, area.bottom), (7, 17, 13, 23));
        self.log.push(Event::Screen(candidate));
        (candidate != Some(UnitHandle::fixture(5)))
            .then_some(RegionCandidate { id: UnitHandle::opt_u64(candidate) as u32, multiple: false })
    }
    fn begin_record(&self, tag: u32) -> Option<Record> {
        Some(Record::for_recording(tag, self.capture.clone()?))
    }
    fn commit(&mut self, record: &Record) {
        self.records.push(record.clone());
    }
}

const UNIT: UnitHandle = UnitHandle::fixture(100);
const MELEE: TargetScreen = TargetScreen::Melee { unit: Some(UNIT), range: 2.0 };
const NEAR_OLD: TargetScreen = TargetScreen::NearOld { target: Some(UnitHandle::fixture(90)), range: 4.0 };

fn words(r: &Record) -> Vec<i32> {
    r.data.chunks(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

#[test]
fn tags_are_first_letter_low() {
    assert_eq!(TAG_CBST, 0x5453_4243);
    assert_eq!(TAG_CBSL & 0xff, u32::from(b'C'));
    assert_eq!(TAG_CBPU >> 24, u32::from(b'U'));
    assert_eq!(TAG_CBFT, u32::from_le_bytes(*b"CBFT"));
}

#[test]
fn region_candidates_require_a_live_enemy_that_is_not_disabled() {
    let sim_world = &mut crate::World::new();
    for (enemy, hp, disabled, expected) in
        [(true, 10, true, false), (false, 10, false, false), (true, 0, false, false), (true, 10, false, true)]
    {
        let mut m = Mock { candidate: Candidate { enemy, hp, disabled, ..Default::default() }, ..Default::default() };
        assert_eq!(
            search(&mut m, Kind::Regions, Some(UNIT))
                .region_target(Some(UnitHandle::fixture(5)), None, sim_world)
                .is_some(),
            expected
        );
    }
}

#[test]
fn search_weights_belong_to_the_world_that_supplied_the_stats() {
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    let unit = crate::world::Unit::new(true);
    let weights = std::array::from_fn(|i| i as i32 - 12);
    std::sync::Arc::make_mut(&mut first.data).targeting = Some(weights);
    std::sync::Arc::make_mut(&mut second.data).targeting = None;
    assert_eq!(search_stats(&first, &unit, None).table, weights);
    assert_eq!(search_stats(&second, &unit, None).table, [0; 30]);
    assert_eq!(search_defaults(&first).table, weights);
}

#[test]
fn protected_disabled_units_and_sight_without_stats() {
    let mut world = crate::World::new();
    let mut target = Box::new(crate::world::Unit::new(true));
    target.complex.is_disabled = true;
    target.complex.sight = 1.25;
    target.complex.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
    let (id, t) = world.units_mut().insert(target, true);
    assert_eq!(search_stats(&world, world.units().get(id).unwrap(), None).reach, 1.25);
    assert!(!candidate(&world, world.units().get(id).unwrap(), world.units().get_by_handle(t)).disabled);
    world.units_mut().get_mut(id).unwrap().complex.disabled_reason = Some(ee_data::known::calamity::LOGIC_BOMB);
    assert!(!candidate(&world, world.units().get(id).unwrap(), world.units().get_by_handle(t)).disabled);
    world.units_mut().get_mut(id).unwrap().complex.disabled_reason = None;
    assert!(candidate(&world, world.units().get(id).unwrap(), world.units().get_by_handle(t)).disabled);
}

#[test]
fn region_and_list_priests_read_different_classes() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    let mut s = search(&mut m, Kind::Regions, Some(UNIT));
    s.priest(Some(UnitHandle::fixture(5)), sim_world);
    assert_eq!(m.log[0], Event::Class(u(5)));
    let mut m = Mock::default();
    let mut s = search(&mut m, Kind::AlongList, Some(UNIT));
    s.priest(Some(UnitHandle::fixture(5)), sim_world);
    assert_eq!(m.log[0], Event::Class(Some(UNIT)));
}

#[test]
fn list_tests_guard_a_missing_complex_unit() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    let mut s = search(&mut m, Kind::AlongList, Some(UNIT));
    assert!(!s.visible_target(Some(UnitHandle::fixture(5)), true, sim_world));
    assert!(!s.attacks_unit(Some(UnitHandle::fixture(5)), sim_world));
    assert!(m.log.iter().all(|c| *c == Event::Complex(u(5))));
    // the ignored list's size first
    let mut m = Mock::default();
    let mut s = search(&mut m, Kind::AlongList, Some(UNIT));
    assert!(!s.ignored(Some(UnitHandle::fixture(5)), sim_world));
    assert_eq!(m.log, [Event::CheckIgnored]);
}

#[test]
fn list_class_resolution_and_attack_share_the_same_read_even_for_missing_links() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    m.complex.insert(u(5), u(55));
    let mut s = search(&mut m, Kind::AlongList, Some(UNIT));
    assert!(!s.can_attack_class(Some(UnitHandle::fixture(5)), sim_world));
    assert!(!s.can_attack_class(Some(UnitHandle::fixture(6)), sim_world));
    assert_eq!(m.reads, 2);
    assert_eq!(m.log, [Event::Complex(u(5)), Event::Class(u(55)), Event::Complex(u(6)), Event::Class(None)]);
}

#[test]
fn list_tech_kind_and_pursues() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { kind_six: Some((u(5), u(5))), gather: Some((u(55), Some(UNIT))), ..Default::default() };
    m.complex.insert(u(5), u(55));
    let mut s = search(&mut m, Kind::AlongList, Some(UNIT));
    s.h.candidate.enemy = true;
    s.h.complex.insert(u(6), u(66));
    assert!(!s.visible_target(Some(UnitHandle::fixture(5)), true, sim_world));
    assert!(s.visible_target(Some(UnitHandle::fixture(6)), true, sim_world));
    assert_eq!(s.h.reads, 2);
    assert!(!s.attacks_unit(Some(UnitHandle::fixture(5)), sim_world));
    m.complex.insert(u(7), u(55));
    assert_eq!(pursuer_of(&mut m, Some(UNIT), sim_world), Some(UnitHandle::fixture(55)));
    let mut t = NewTarget { h: &mut m, screen: NEAR_OLD, unit: Some(UNIT) };
    t.h.candidate.enemy = true;
    t.h.attackable = true;
    assert!(t.eligible(Some(UnitHandle::fixture(5)), false, sim_world));
    t.h.kind_six = Some((Some(UNIT), u(5)));
    assert!(!t.eligible(Some(UnitHandle::fixture(5)), false, sim_world));
    assert!(t.eligible(Some(UnitHandle::fixture(5)), true, sim_world));
}

#[test]
fn callbacks_marshal_their_outputs() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    m.complex.insert(u(5), u(55));
    let mut s = search(&mut m, Kind::AlongList, Some(UNIT));
    assert_eq!(s.hit_distance_squared(Some(UnitHandle::fixture(5)), Some([1.0, 2.0]), sim_world), 2.5);
    s.reachable(Some(UnitHandle::fixture(5)), sim_world);
    s.reachable(Some(UnitHandle::fixture(5)), sim_world);
    s.ignore(Some(UnitHandle::fixture(5)), sim_world);
    // the list search's reach tile is one, kept across calls; the ignore takes the complex unit
    assert_eq!(m.reach, [(u(55), [0, 0]), (u(55), [10, 21])]);
    assert_eq!(*m.log.last().unwrap(), Event::Ignore(Some(UNIT), u(55)));
    let mut m = Mock::default();
    let mut s = search(&mut m, Kind::Regions, Some(UNIT));
    s.ignore(Some(UnitHandle::fixture(5)), sim_world);
    assert_eq!(
        s.list_links(Some(UnitHandle::fixture(5)), sim_world),
        RtsUnitLink { prev: Some(Before::Unit(UnitHandle::fixture(7))), next: Some(UnitHandle::fixture(8)) }
    );
    assert_eq!(m.log, [Event::Ignore(Some(UNIT), u(5)), Event::Neighbors(u(5))]);
}

#[test]
fn installed_target_search_snapshots_only_its_regions_and_the_tick_permutation() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, WorldView};
    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.size = 16;
    map.init_unit_regions(4, 4);
    let regions = map.unit_regions_mut().unwrap();
    regions.add(1, 0, Some(UnitHandle::fixture(42)));
    regions.add(2, 1, Some(UnitHandle::fixture(13)));
    regions.add(2, 1, Some(UnitHandle::fixture(14)));
    regions.add(2, 1, Some(UnitHandle::fixture(13)));
    regions.add(2, 2, Some(UnitHandle::fixture(20)));
    regions.add(3, 1, Some(UnitHandle::fixture(33)));
    world.install_map(map);

    let area = target_bounds((8, 6), 2);
    assert!(SearchGrid::read(&world, area).regions().is_none());
    world.set_standalone_rate(2, 1.);
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        tick_random: 9,
        ..world.saved_physics()
    });
    let source = SearchGrid::read(&world, area);
    world.map_mut().unwrap().unit_regions_mut().unwrap().add(2, 1, Some(UnitHandle::fixture(15)));
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        tick_random: 2,
        ..world.saved_physics()
    });

    let grid = source.regions().unwrap();
    assert_eq!(source.tick_random(), 9);
    assert_eq!(grid.count(), 4);
    assert_eq!(grid.region(1, 0), None);
    assert_eq!(grid.region(3, 1), None);
    assert!(grid.region(1, 1).unwrap().is_empty());
    assert_eq!(grid.walk(6, 4, 10, 8), [13, 14, 13, 20].map(UnitHandle::from_raw));
    let next = SearchGrid::read(&world, area);
    assert_eq!(next.tick_random(), 2);
    assert_eq!(next.regions().unwrap().walk(6, 4, 10, 8), [15, 13, 14, 13, 20].map(UnitHandle::from_raw));

    let header = Box::new(FakeWorld::default());
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    assert!(SearchGrid::read(&world, area).regions().is_none());
}

#[test]
fn detached_search_preserves_live_walk_order_for_asymmetric_and_clipped_rectangles() {
    let mut map = crate::combat::regions::EeCombatUnitRegions::new(5, 3);
    for x in 0..5 {
        for y in 0..5 {
            map.add(x, y, UnitHandle::from_u64(u64::from(10 * x + y)));
        }
    }
    for area @ [left, top, right, bottom] in
        [[-6, 7, 19, 10], [9, -1, 12, 22], [-2, -2, 0, 0], [-9, 0, -5, 4], [15, 15, 19, 21], [12, 3, 7, 9]]
    {
        let copy = map.search_window(area);
        assert_eq!(copy.walk(left, top, right, bottom), map.walk(left, top, right, bottom));
        assert_eq!(copy.values(left, top, right, bottom), map.values(left, top, right, bottom));
    }
}

#[test]
fn search_target_records_cbst() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { capture: Some(Default::default()), ..Default::default() };
    m.stats.range = 4.0;
    m.stats.melee = 1;
    m.stats.tick_random = 9;
    m.stats.table = [7; 30];
    let stats = m.stats;
    let regions = crate::combat::regions::EeCombatUnitRegions::new(1, 16);
    let best = search_target(
        &mut m,
        Some(UNIT),
        [1, 2, 3, 4],
        [5, 6],
        Some(&regions),
        stats,
        0.5,
        &mut |i, r, calls, sim_world| {
            assert!(std::ptr::eq(r.unwrap(), &regions));
            assert_eq!((i.left, i.bottom, i.region_size, i.range, i.table[0]), (1, 4, 16, 4.0, 7));
            calls.trace(Some(UnitHandle::fixture(7)), CandidateOutcome::Best, 33, sim_world);
            EeCombatSearchOut { best: Some(UnitHandle::fixture(7)), score: 33, done: 1 }
        },
        sim_world,
    );
    assert_eq!(best, Some(UnitHandle::fixture(7)));
    let r = &m.records[0];
    assert_eq!(r.tag, TAG_CBST);
    let w = words(r);
    assert_eq!(w[0], 1000);
    assert_eq!((w[1], w[2], f32::from_bits(w[3] as u32)), (5, 6, 0.5));
    assert_eq!(&w[4..8], &[1, 2, 3, 4]);
    assert_eq!((w[8], w[9], w[10]), (1, 9, 1));
    assert_eq!(&w[11..14], &[70, CandidateOutcome::Best as i32, 33]);
    assert_eq!(&w[14..], &[70, 33, 1]);
}

#[test]
fn no_record_and_no_trace_without_the_capture() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    search_along_list(
        &mut m,
        Some(UNIT),
        1,
        2,
        1.0,
        &mut |_i, _r, calls, sim_world| {
            calls.trace(Some(UnitHandle::fixture(7)), CandidateOutcome::Rejected, 0, sim_world);
            EeCombatSearchOut::default()
        },
        sim_world,
    );
    assert!(m.records.is_empty());
    assert!(!m.log.contains(&Event::Id));
}

#[test]
fn along_list_records_the_scaled_range() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { capture: Some(Default::default()), ..Default::default() };
    m.stats.range = 4.0;
    search_along_list(
        &mut m,
        Some(UNIT),
        1,
        2,
        0.5,
        &mut |_i, _r, _calls, _sim_world| EeCombatSearchOut::default(),
        sim_world,
    );
    let w = words(&m.records[0]);
    assert_eq!(f32::from_bits(w[3] as u32), 2.0);
    assert_eq!(&w[4..], &[0, -1, 0]);
}

#[test]
fn pursuer_returns_its_complex_unit() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { capture: Some(Default::default()), ..Default::default() };
    m.stats.unit_x = 3;
    m.complex.insert(u(8), u(88));
    m.stats.unit_y = 2;
    m.gather = Some((u(88), Some(UNIT)));
    assert_eq!(pursuer_of(&mut m, Some(UNIT), sim_world), Some(UnitHandle::fixture(88)));
    assert_eq!(m.reads, 1); // both directions, complex links and capture IDs
    let w = words(&m.records[0]);
    assert_eq!(w, vec![1000, 3, 2, 1, 880, 4, 880]);
}

#[test]
fn screening_skips_distance_outside_the_area_and_defers_melee_queries() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 91;
    unit.rts.tile_xy = Some([3, 2]);
    unit.unit.hit_points = 14;
    let (key, handle) = world.units_mut().insert(unit, false);
    let mut area = EeCombatFindTargetIn { left: 1, top: 1, right: 2, bottom: 2 };
    // No old target is installed. An out-of-area candidate must not look it up.
    assert!(NEAR_OLD.prepare(&world, Some(handle), &area).is_none());
    area.right = 3;
    let (entry, check) = MELEE.prepare(&world, Some(handle), &area).unwrap();
    assert_eq!(entry.id, 91);
    let ScreenCheck::Melee { unit, hp, range } = check else { panic!("expected melee") };
    assert_eq!((unit, hp, range), (Some(UNIT), 14, 2.0));
    world.units_mut().get_mut(key).unwrap().unit.hit_points = 0;
    let (_, ScreenCheck::NearOld(check)) = NEAR_OLD.prepare(&world, Some(handle), &area).unwrap() else {
        panic!("expected near-old measurement")
    };
    assert!(!check.finish(None));
}

#[test]
fn find_new_target_retargets_the_choice() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { capture: Some(Default::default()), ..Default::default() };
    m.candidate.enemy = true;
    m.attackable = true;
    m.kind_six = Some((Some(UNIT), u(1)));
    let mut grid = crate::combat::regions::EeCombatUnitRegions::new(3, 10);
    for candidate in [2, 1, 5] {
        grid.add(1, 2, UnitHandle::from_u64(candidate));
    }
    assert!(find_new_target(
        &mut m,
        MELEE,
        (Some(GoalId::fixture(41)), Some(UNIT)),
        (10, 20),
        3,
        false,
        Some(&grid),
        sim_world
    ));
    assert_eq!(m.reads, 3); // two eligibility checks, then all CBFT IDs
    assert_eq!(m.log[..3], [Event::Screen(u(5)), Event::Screen(u(1)), Event::Screen(u(2))]);
    assert!(m.log.contains(&Event::Retarget(Some(UNIT), GoalId::tagged(41), u(2))));
    let w = words(&m.records[0]);
    assert_eq!(w, vec![1000, 10, 20, 3, 0, 1, 2, 10, 20, 1, 20]);
    let mut m = Mock::default();
    assert!(!find_new_target(
        &mut m,
        NEAR_OLD,
        (Some(GoalId::fixture(41)), Some(UNIT)),
        (0, 0),
        1,
        true,
        None,
        sim_world
    ));
    assert!(!m.log.iter().any(|e| matches!(e, Event::Retarget(..))));
}

#[test]
fn new_target_checks_the_ignored_list_in_the_eligibility_read() {
    let sim_world = &mut crate::World::new();
    for (screen, check_location) in [(MELEE, true), (NEAR_OLD, false)] {
        let mut m = Mock { has_ignored: true, attackable: true, ..Default::default() };
        m.candidate.enemy = true;
        let mut t = NewTarget { h: &mut m, screen, unit: Some(UNIT) };
        assert!(t.eligible(Some(UnitHandle::fixture(9)), false, sim_world));
        assert_eq!(m.reads, 1);
        assert_eq!(m.log, [Event::Class(u(9)), Event::CheckIgnored, Event::Ignored(Some(UNIT), u(9), check_location)]);
    }
}

#[test]
fn new_target_reads_enemy_and_disabled_together_without_filtering_hp() {
    let sim_world = &mut crate::World::new();
    for (enemy, disabled, expected) in [(false, false, false), (true, true, false), (true, false, true)] {
        let mut m = Mock { candidate: Candidate { enemy, disabled, ..Default::default() }, ..Default::default() };
        let mut t = NewTarget { h: &mut m, screen: NEAR_OLD, unit: Some(UNIT) };
        t.h.attackable = true;
        assert_eq!(t.eligible(Some(UnitHandle::fixture(5)), false, sim_world), expected);
        assert_eq!(m.reads, 1);
        assert_eq!(m.candidate_reads, 1);
    }
}

#[test]
fn nested_search_keeps_each_trace_with_its_source() {
    let sim_world = &mut crate::World::new();
    use crate::app::capture::tests::recorded_as;
    use crate::combat::capture::records;
    let bytes = recorded_as("search-list", |owner| {
        let mut outer = Mock { capture: Some(owner.clone()), ..Default::default() };
        search_along_list(
            &mut outer,
            Some(UNIT),
            1,
            2,
            1.,
            &mut |_, _, calls, sim_world| {
                calls.trace(Some(UnitHandle::fixture(7)), CandidateOutcome::AlreadyScored, 2, sim_world);
                let nested = recorded_as("search-pursuer", |other| {
                    let mut inner = Mock { capture: Some(other.clone()), ..Default::default() };
                    pursuer_of(&mut inner, Some(UNIT), sim_world);
                    inner.records[0].commit();
                });
                let rows = records(&nested).unwrap();
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].tag, TAG_CBPU);
                EeCombatSearchOut::default()
            },
            sim_world,
        );
        outer.records[0].commit();
    });
    let rows = records(&bytes).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].tag, TAG_CBSL);
    assert_eq!(&rows[0].payload[16..20], &1i32.to_le_bytes());
}

#[test]
fn region_checks_share_one_borrow_and_revalidate_after_sorting() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { candidate: Candidate { enemy: true, hp: 10, ..Default::default() }, ..Default::default() };
    let mut s = search(&mut m, Kind::Regions, Some(UNIT));
    let mut area = EeCombatSearchIn { left: 2, right: 2, top: 3, bottom: 3, ..Default::default() };
    assert_eq!(s.region_position(Some(UnitHandle::fixture(5)), &area, sim_world), Some((2.25, 3.5)));
    assert_eq!(s.h.reads, 1);
    area.left = 3;
    assert!(s.region_target(Some(UnitHandle::fixture(5)), Some(&area), sim_world).is_none());
    assert_eq!(s.h.candidate_reads, 1);
    assert_eq!(s.region_target(Some(UnitHandle::fixture(5)), None, sim_world).unwrap().unit_type, ClassId::new(5));
    s.h.candidate.hp = 0;
    assert!(s.region_target(Some(UnitHandle::fixture(5)), None, sim_world).is_none());
    assert_eq!((s.h.reads, s.h.candidate_reads), (4, 3));
    s.h.candidate.nature = true;
    assert!(!s.visible_target(Some(UnitHandle::fixture(5)), false, sim_world));
    assert_eq!(s.h.reads, 5);
}
