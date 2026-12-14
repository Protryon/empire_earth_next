//! The unit utilities' target searches over their C++ statements (the units' lane, round 8; were
//! EEFOFindNewTargetNearOldTarget.cpp): `EESearchTarget`, `EESearchTargetAlongList`, `EEGetPursuerOf` and
//! `EEFindNewTarget`, with their candidates' tests, their inputs and their capture records (CBST, CBSL, CBPU, CBFT).
//! The walks and scores are ee_combat's (`search_target`, `search_along_list`, `pursuer_of`, `units_in_area`,
//! `choose_target` over the views). Copy the search inputs before invoking a walk. List entries
//! may have no complex unit, while region entries are already complex units.

use crate::app::capture_record::Record;
use crate::combat::search::*;
use crate::combat::search_ffi::SearchCallbacks;
use crate::combat::walks::{
    EeCombatFindTargetIn, TARGET_TEST_ATTACKED_BY, TARGET_TEST_CAN_ATTACK_CLASS, TARGET_TEST_CAN_TARGET_CLASS,
    TARGET_TEST_DISABLED, TARGET_TEST_FOUNDATION, TARGET_TEST_IGNORED, TARGET_TEST_NOT_ENEMY,
    TARGET_TEST_PART_LEFT_OUT, TARGET_TEST_SEEN, TARGET_TEST_TECH_KIND_6,
};
use crate::combat::walks_ffi::TargetCallbacks;

/// `EEFindNewTarget`'s screen (units round 19: was the C++ family EEFOFindNewTargetScreenBase, its virtual
/// `Virtual04`/`Virtual08`, one ICF body in each class): which candidates the search may pick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TargetScreen {
    /// `EEFOFindNewTargetNearOldTarget(target, distance squared)`: alive and nearer to the old target
    /// (`ee_units_cgq_near_old_screen`)
    NearOld { target: u64, range: f32 },
    /// `EEFOFindNewTargetInMeleeRange(unit, target)`: alive and nearer to the unit than its target was
    /// (`ee_units_melee_screen`; `range` the target's hit distance squared, from the constructor)
    Melee { unit: u64, range: f32 },
}
/// `EEIsLineToUnitBlocked`'s outputs for a search (the blocker and two tiles, from -10000).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsSrLine {
    pub blocker: u64,
    pub x: i32,
    pub y: i32,
}

/// `EE_COMBAT_TAG(a, b, c, d)`: the first letter in the low byte.
const fn tag(t: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*t)
}
pub(crate) const TAG_CBST: u32 = tag(b"CBST");
pub(crate) const TAG_CBSL: u32 = tag(b"CBSL");
pub(crate) const TAG_CBPU: u32 = tag(b"CBPU");
pub(crate) const TAG_CBFT: u32 = tag(b"CBFT");

#[derive(Default, Clone, Copy)]
pub struct Candidate {
    pub(super) enemy: bool,
    hp: i32,
    disabled: bool,
}

pub(super) fn candidate(w: &crate::World, observer: &crate::world::Unit, t: u64) -> Candidate {
    let Some(target) = crate::units::rec::unit_in(w, t) else {
        return Candidate::default();
    };
    let player = |unit: &crate::world::Unit| unit.rts.mPlayer.and_then(|id| w.player(id));
    let enemy = observer.rts.mPlayer != target.rts.mPlayer
        && player(observer)
            .zip(player(target))
            .is_some_and(|(us, them)| us.saved.mEnemies[them.raw_id() as usize] != 0);
    Candidate {
        enemy,
        hp: target.unit.mHitPoints,
        disabled: target.complex.mIsDisabled && !matches!(target.complex.mDisabledReason, 0x1a | 0x1c),
    }
}

pub(super) fn neighbor(units: &crate::world::unit::Units, unit: u64, prev: bool) -> u64 {
    let links = units
        .get_by_handle(unit)
        .and_then(|u| crate::ids::UnitId::from_raw(crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode)))
        .and_then(|id| units.get(id)?.tile_node);
    links.map_or(0, |links| if prev { links.prev as u64 } else { links.next as u64 })
}

pub(super) fn search_stats(
    w: &crate::World,
    u: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
) -> EeCombatSearchIn {
    let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
    EeCombatSearchIn {
        attack: stats.map_or(0., |s| s.fields.mAttack),
        reach: stats.map_or(0., |s| s.fields.mLineOfSight) + u.complex.mSight,
        max_velocity: stats.map_or(0., |s| s.fields.mMaxVelocity),
        range: stats.map_or(0., |s| s.fields.mRange),
        min_range: class.map_or(0., |c| c.fields.mMinRange),
        melee: i32::from(class.is_some_and(|c| c.fields.mIsMelee)),
        shoots_high: i32::from(class.is_some_and(|c| c.fields.mShootsHigh)),
        over_walls: i32::from(stats.is_some_and(|s| s.fields.mCanFireOverWalls)),
        unit_x: u.rts.mTileX,
        unit_y: u.rts.mTileY,
        ..Default::default()
    }
}

pub trait SrHost {
    fn stats(&mut self, unit: u64) -> EeCombatSearchIn;
    fn candidate(&mut self, unit: u64, t: u64) -> Candidate;
    fn regions(&mut self) -> u64;
    fn tick_random(&mut self) -> i32;
    fn location(&mut self, unit: u64) -> [f32; 3];
    fn neighbor(&mut self, unit: u64, prev: bool) -> u64;
    fn dummy_head(&mut self, unit: u64) -> bool;
    fn complex(&mut self, unit: u64) -> u64;
    fn id(&mut self, unit: u64) -> i32;
    fn class(&mut self, unit: u64) -> u64;
    fn attacked_by(&mut self, unit: u64, t: u64) -> bool;
    fn foundation(&mut self, t: u64) -> bool;
    fn seen(&mut self, unit: u64, t: u64) -> bool;
    fn other_continent(&mut self, unit: u64, t: u64) -> bool;
    fn part_left_out(&mut self, t: u64, complex: u64) -> bool;
    fn priest(&mut self, class: u64) -> bool;
    fn can_convert(&mut self, unit: u64, t: u64) -> bool;
    fn can_attack_class(&mut self, unit: u64, class: u64) -> bool;
    fn has_ignored(&mut self, unit: u64) -> bool;
    fn ignored(&mut self, unit: u64, t: u64, check_location: bool) -> bool;
    fn ignore(&mut self, unit: u64, t: u64);
    fn pursuing(&mut self, t: u64, unit: u64, include_gather: bool) -> bool;
    fn kind_six(&mut self, owner: u64, t: u64) -> bool;
    fn retarget(&mut self, unit: u64, goal: u64, t: u64);
    fn distance_squared(&mut self, unit: u64, t: u64, x: f32, y: f32) -> f32;
    fn attack_factor(&mut self, unit: u64, t: u64) -> f32;
    /// `ee_units_uu_targetable(unit, class, 1)`
    fn targetable(&mut self, unit: u64, class: u64) -> bool;
    /// `ee_data_ai_targeting_table` (zero when not loaded)
    fn targeting_table(&mut self) -> [i32; 30];
    /// `ee_combat_regions_size(regions)`
    fn regions_size(&mut self, regions: u64) -> i32;
    /// `EESimCaptureRecord::Active()`
    fn capture(&mut self) -> bool;
    /// a record's `Commit()`
    fn commit(&mut self, record: &Record);
    fn line_blocked(&mut self, unit: u64, target: u64, line: &mut EeUnitsSrLine) -> bool;
    fn reachable(&mut self, unit: u64, target: u64, tile: &mut [i32; 2]) -> bool;
    fn footprint_tile(&mut self, unit: u64, target: u64, tile: &mut [i32; 2]);
    fn screen_unit(&mut self, unit: u64, screen: u64, candidate: u64) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Regions,
    AlongList,
    Pursuer,
}

/// A search's state (the C++'s `EESearchContext`): the kind, the searching unit, the list search's reach tile
/// (kept across its calls), the capture's trace.
struct Search<'h, H: SrHost + ?Sized> {
    h: &'h mut H,
    kind: Kind,
    unit: u64,
    tile: [i32; 2],
    capture: bool,
    trace: Vec<i32>,
}

impl<H: SrHost + ?Sized> Search<'_, H> {
    /// a handle's complex unit: the region's own, a list unit's `mComplexUnit`
    fn complex(&mut self, handle: u64) -> u64 {
        if self.kind == Kind::Regions {
            handle
        } else {
            self.h.complex(handle)
        }
    }
    /// `EEUUTargetSearch::IsCandidate` and `Score`'s tests of a region's complex unit
    fn region_test(&mut self, test: u32, t: u64) -> bool {
        match test {
            EE_COMBAT_SEARCH_TEST_CANDIDATE => {
                let c = self.h.candidate(self.unit, t);
                c.enemy && c.hp > 0 && !c.disabled
            }
            EE_COMBAT_SEARCH_TEST_ATTACKED_BY => self.h.attacked_by(self.unit, t),
            EE_COMBAT_SEARCH_TEST_CAN_TARGET_CLASS => {
                let class = self.h.class(t);
                self.h.targetable(self.unit, class)
            }
            EE_COMBAT_SEARCH_TEST_FOUNDATION => self.h.foundation(t),
            EE_COMBAT_SEARCH_TEST_SEEN => self.h.seen(self.unit, t),
            EE_COMBAT_SEARCH_TEST_OTHER_CONTINENT => self.h.other_continent(self.unit, t),
            EE_COMBAT_SEARCH_TEST_PART_LEFT_OUT => self.h.part_left_out(t, t),
            EE_COMBAT_SEARCH_TEST_PRIEST => {
                // (the candidate's class, as the original's)
                let class = self.h.class(t);
                self.h.priest(class)
            }
            EE_COMBAT_SEARCH_TEST_CAN_PRIEST_CONVERT => self.h.can_convert(self.unit, t),
            EE_COMBAT_SEARCH_TEST_CAN_ATTACK_CLASS => {
                let class = self.h.class(t);
                self.h.can_attack_class(self.unit, class)
            }
            EE_COMBAT_SEARCH_TEST_IGNORED => self.h.has_ignored(self.unit) && self.h.ignored(self.unit, t, true),
            EE_COMBAT_SEARCH_TEST_ATTACKS_UNIT => self.h.pursuing(t, self.unit, false),
            _ => false,
        }
    }

    /// `EESearchTargetAlongList`'s and `EEGetPursuerOf`'s tests of a list unit (its complex unit may be missing)
    fn list_test(&mut self, test: u32, t: u64) -> bool {
        match test {
            EE_COMBAT_SEARCH_TEST_NOT_ENEMY => !self.h.candidate(self.unit, t).enemy,
            EE_COMBAT_SEARCH_TEST_ATTACKED_BY => self.h.attacked_by(self.unit, t),
            EE_COMBAT_SEARCH_TEST_TECH_KIND_6 => self.h.kind_six(t, t),
            EE_COMBAT_SEARCH_TEST_CAN_TARGET_CLASS => {
                let class = self.h.class(t);
                self.h.targetable(self.unit, class)
            }
            EE_COMBAT_SEARCH_TEST_FOUNDATION => {
                let x = self.complex(t);
                x != 0 && self.h.foundation(x)
            }
            EE_COMBAT_SEARCH_TEST_SEEN => {
                let x = self.complex(t);
                self.h.seen(self.unit, x)
            }
            EE_COMBAT_SEARCH_TEST_PART_LEFT_OUT => {
                let x = self.complex(t);
                self.h.part_left_out(t, x)
            }
            EE_COMBAT_SEARCH_TEST_PRIEST => {
                // (the searching unit's class, as the original's)
                let class = self.h.class(self.unit);
                self.h.priest(class)
            }
            EE_COMBAT_SEARCH_TEST_CAN_PRIEST_CONVERT => {
                let x = self.complex(t);
                x != 0 && self.h.can_convert(self.unit, x)
            }
            EE_COMBAT_SEARCH_TEST_CAN_ATTACK_CLASS => {
                // (a list unit without a complex unit: the original's NULL class read)
                let x = self.complex(t);
                let class = self.h.class(x);
                self.h.can_attack_class(self.unit, class)
            }
            EE_COMBAT_SEARCH_TEST_IGNORED => {
                if !self.h.has_ignored(self.unit) {
                    return false;
                }
                let x = self.complex(t);
                x != 0 && self.h.ignored(self.unit, x, true)
            }
            EE_COMBAT_SEARCH_TEST_ATTACKS_UNIT => {
                let x = self.complex(t);
                x != 0 && self.h.pursuing(x, self.unit, false)
            }
            EE_COMBAT_SEARCH_TEST_PURSUES => {
                let x = self.complex(t);
                x != 0 && self.h.pursuing(x, self.unit, true)
            }
            _ => false,
        }
    }
}

impl<H: SrHost + ?Sized> SearchCallbacks for Search<'_, H> {
    fn list_next(&mut self, unit: u64, prev: bool) -> u64 {
        self.h.neighbor(unit, prev)
    }
    fn dummy_head(&mut self, unit: u64) -> bool {
        self.h.dummy_head(unit)
    }
    fn test(&mut self, test: u32, unit: u64) -> bool {
        if self.kind == Kind::Regions {
            self.region_test(test, unit)
        } else {
            self.list_test(test, unit)
        }
    }
    fn hit_distance_squared(&mut self, unit: u64, x: f32, y: f32) -> f32 {
        self.h.distance_squared(self.unit, unit, x, y)
    }
    fn attack_factor(&mut self, unit: u64) -> f32 {
        self.h.attack_factor(self.unit, unit)
    }
    fn line_blocked(&mut self, unit: u64) -> bool {
        let mut line = EeUnitsSrLine { blocker: 0, x: -10000, y: -10000 };
        self.h.line_blocked(self.unit, unit, &mut line)
    }
    fn reachable(&mut self, unit: u64) -> bool {
        if self.kind == Kind::Regions {
            let mut tile: [i32; 2] = [0, 0];
            return self.h.reachable(self.unit, unit, &mut tile);
        }
        let x = self.h.complex(unit);
        self.h.reachable(self.unit, x, &mut self.tile)
    }
    fn ignore(&mut self, unit: u64) {
        let x = self.complex(unit);
        self.h.ignore(self.unit, x);
    }
    fn footprint_tile(&mut self, unit: u64) -> (i32, i32) {
        let mut tile: [i32; 2] = [0, 0];
        self.h.footprint_tile(self.unit, unit, &mut tile);
        (tile[0], tile[1])
    }
    /// the capture's trace: the candidate's id (a pursuer's complex unit's), its outcome (a pursuer's distance), the
    /// score
    fn trace(&mut self, unit: u64, code: i32, score: i32) {
        if !self.capture {
            return;
        }
        let of = if self.kind == Kind::Pursuer { self.h.complex(unit) } else { unit };
        let id = self.h.id(of);
        self.trace.push(id);
        self.trace.push(code);
        if self.kind != Kind::Pursuer {
            self.trace.push(score);
        }
    }
}

/// The search's inputs from the unit (`EEUUTargetSearch`'s constructor's reads; `EESearchTargetAlongList`'s locals).
fn input<H: SrHost + ?Sized>(h: &mut H, unit: u64, x: i32, y: i32, scale: f32) -> EeCombatSearchIn {
    let stats = h.stats(unit);
    EeCombatSearchIn { scale, x, y, table: h.targeting_table(), ..stats }
}

fn search<H: SrHost + ?Sized>(h: &mut H, kind: Kind, unit: u64) -> Search<'_, H> {
    let capture = h.capture();
    Search { h, kind, unit, tile: [0, 0], capture, trace: Vec::new() }
}

/// a unit's id in the CB** records (-1: none)
fn capture_id<H: SrHost + ?Sized>(h: &mut H, unit: u64) -> i32 {
    if unit == 0 {
        -1
    } else {
        h.id(unit)
    }
}

/// A search over the views: `ee_combat`'s walk with its inputs, the unit regions and the callbacks.
pub type Walk<'w> = dyn FnMut(&EeCombatSearchIn, u64, &mut dyn SearchCallbacks) -> EeCombatSearchOut + 'w;

/// `EESearchTarget(unit, area, x, y, scale)`: the best target around (x, y) in the area's regions, scored by an
/// `EEUUTargetSearch` (`walk`: ee_combat's `search_target`); CBST records it.
#[allow(clippy::too_many_arguments)]
pub fn search_target<H: SrHost + ?Sized>(
    h: &mut H,
    unit: u64,
    area: [i32; 4],
    x: i32,
    y: i32,
    scale: f32,
    walk: &mut Walk<'_>,
) -> u64 {
    let mut i = input(h, unit, x, y, scale);
    i.left = area[0];
    i.top = area[1];
    i.right = area[2];
    i.bottom = area[3];
    let regions = h.regions();
    i.region_size = h.regions_size(regions);
    i.tick_random = h.tick_random();
    [i.position_x, i.position_y, _] = h.location(unit);
    let mut s = search(h, Kind::Regions, unit);
    let out = walk(&i, regions, &mut s);
    let trace = std::mem::take(&mut s.trace);
    if s.capture {
        let mut r = Record::new(TAG_CBST);
        r.i32(capture_id(h, unit));
        r.i32(x);
        r.i32(y);
        r.f32(scale);
        for v in area {
            r.i32(v);
        }
        r.i32(i.melee);
        r.i32(i.tick_random);
        r.i32((trace.len() / 3) as i32);
        trace.iter().for_each(|&v| r.i32(v));
        r.i32(capture_id(h, out.best));
        r.i32(out.score);
        r.i32(out.done);
        h.commit(&r);
    }
    out.best
}

/// `EESearchTargetAlongList(unit, x, y, scale)`: the best target around (x, y) along the x-sorted unit list (`walk`:
/// ee_combat's `search_along_list` from the unit); CBSL records it.
pub fn search_along_list<H: SrHost + ?Sized>(
    h: &mut H,
    unit: u64,
    x: i32,
    y: i32,
    scale: f32,
    walk: &mut Walk<'_>,
) -> u64 {
    let i = input(h, unit, x, y, scale);
    let mut s = search(h, Kind::AlongList, unit);
    let out = walk(&i, 0, &mut s);
    let trace = std::mem::take(&mut s.trace);
    if s.capture {
        let mut r = Record::new(TAG_CBSL);
        r.i32(capture_id(h, unit));
        r.i32(x);
        r.i32(y);
        // the scaled range, as the C++ search's record had it (it wrote its inScale after `inScale = theRange * inScale`)
        r.f32(i.range * scale);
        r.i32((trace.len() / 3) as i32);
        trace.iter().for_each(|&v| r.i32(v));
        r.i32(capture_id(h, out.best));
        r.i32(out.score);
        h.commit(&r);
    }
    out.best
}

/// The pursuer walk: ee_combat's `pursuer_of(unit, x, y)` over the callbacks.
pub type PursuerWalk<'w> = dyn FnMut(u64, i32, i32, &mut dyn SearchCallbacks) -> u64 + 'w;

/// `EEGetPursuerOf(unit)`: the nearest unit that attacks or gathers from the unit (its complex unit); CBPU records it.
pub fn pursuer_of<H: SrHost + ?Sized>(h: &mut H, unit: u64, walk: &mut PursuerWalk<'_>) -> u64 {
    let EeCombatSearchIn { unit_x: x, unit_y: y, .. } = h.stats(unit);
    let mut s = search(h, Kind::Pursuer, unit);
    let pursuer = walk(unit, x, y, &mut s);
    let trace = std::mem::take(&mut s.trace);
    let capture = s.capture;
    let result = if pursuer != 0 { h.complex(pursuer) } else { 0 };
    if capture {
        let mut r = Record::new(TAG_CBPU);
        r.i32(capture_id(h, unit));
        r.i32(x);
        r.i32(y);
        r.i32((trace.len() / 2) as i32);
        trace.iter().for_each(|&v| r.i32(v));
        r.i32(capture_id(h, result));
        h.commit(&r);
    }
    result
}

/// `EEFindNewTarget`'s screen and tests (the C++'s `EENewTargetHost`).
struct NewTarget<'h, H: SrHost + ?Sized> {
    h: &'h mut H,
    screen: u64,
    unit: u64,
    ignore_argument: i64,
}

impl<H: SrHost + ?Sized> TargetCallbacks for NewTarget<'_, H> {
    fn screen(&mut self, unit: u64) -> bool {
        self.h.screen_unit(self.unit, self.screen, unit)
    }
    fn test(&mut self, test: u32, t: u64) -> bool {
        match test {
            TARGET_TEST_TECH_KIND_6 => self.h.kind_six(self.unit, t),
            TARGET_TEST_NOT_ENEMY => !self.h.candidate(self.unit, t).enemy,
            TARGET_TEST_DISABLED => self.h.candidate(self.unit, t).disabled,
            TARGET_TEST_ATTACKED_BY => self.h.attacked_by(self.unit, t),
            TARGET_TEST_CAN_TARGET_CLASS => {
                let class = self.h.class(t);
                self.h.targetable(self.unit, class)
            }
            TARGET_TEST_FOUNDATION => self.h.foundation(t),
            TARGET_TEST_SEEN => self.h.seen(self.unit, t),
            TARGET_TEST_PART_LEFT_OUT => self.h.part_left_out(t, t),
            TARGET_TEST_CAN_ATTACK_CLASS => {
                let class = self.h.class(t);
                self.h.can_attack_class(self.unit, class)
            }
            TARGET_TEST_IGNORED => {
                self.h.has_ignored(self.unit) && self.h.ignored(self.unit, t, self.ignore_argument != 0)
            }
            _ => false,
        }
    }
}

/// The new target walk: ee_combat's `units_in_area` then `choose_target` (the candidates, the index chosen).
pub type TargetWalk<'w> =
    dyn FnMut(&EeCombatFindTargetIn, u64, &mut dyn TargetCallbacks) -> (Vec<u64>, Option<usize>) + 'w;

/// `EEFindNewTarget(screen, goal, unit, tile, radius, arg6, arg7)`: gives the unit's goal the first enemy near the
/// tile that passes the screen (`EERetargetAttack`); false when none. CBFT records it.
#[allow(clippy::too_many_arguments)]
pub fn find_new_target<H: SrHost + ?Sized>(
    h: &mut H,
    screen: u64,
    goal: u64,
    unit: u64,
    tile: (i32, i32),
    radius: i32,
    skip_kind: bool,
    ignore_argument: i64,
    walk: &mut TargetWalk<'_>,
) -> bool {
    let i = EeCombatFindTargetIn {
        left: tile.0.wrapping_sub(radius),
        top: tile.1.wrapping_sub(radius),
        right: tile.0.wrapping_add(radius),
        bottom: tile.1.wrapping_add(radius),
        skip_kind: i32::from(skip_kind),
    };
    let regions = h.regions();
    let (units, choice) = walk(&i, regions, &mut NewTarget { h, screen, unit, ignore_argument });
    if let Some(n) = choice {
        h.retarget(unit, goal, units[n]);
    }
    if h.capture() {
        let mut r = Record::new(TAG_CBFT);
        r.i32(capture_id(h, unit));
        r.i32(tile.0);
        r.i32(tile.1);
        r.i32(radius);
        r.i32(i32::from(skip_kind));
        r.i32(ignore_argument as i32);
        r.i32(units.len() as i32);
        for &u in &units {
            let id = capture_id(h, u);
            r.i32(id);
        }
        r.i32(i32::from(choice.is_some()));
        let chosen = choice.map_or(0, |n| units[n]);
        r.i32(capture_id(h, chosen));
        h.commit(&r);
    }
    choice.is_some()
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::combat::search_ffi::SearchWorld;
    use crate::combat::walks_ffi::TargetWorld;

    struct Game {
        screen: Option<TargetScreen>,
    }

    impl Game {
        fn new() -> Self {
            Self { screen: None }
        }
    }

    use crate::units::{
        cls_dispatch, cu_body, cu_fwd_view, cu_small, cu_world, host_fwd, rec, tech_cases, uc_is, uck_dispatch, uu_body,
    };
    impl SrHost for Game {
        fn stats(&mut self, unit: u64) -> EeCombatSearchIn {
            rec::with_unit_and_class(unit, search_stats).unwrap_or_default()
        }
        fn candidate(&mut self, unit: u64, t: u64) -> Candidate {
            rec::with_world_unit(unit, |w, observer| candidate(w, observer, t)).unwrap_or_default()
        }
        fn regions(&mut self) -> u64 {
            rec::MapSource::Active(0).read(|m| m.unit_regions_handle() as u64).unwrap_or(0)
        }
        fn tick_random(&mut self) -> i32 {
            rec::tick_random() as i32
        }
        fn location(&mut self, unit: u64) -> [f32; 3] {
            host_fwd::unit_location(unit)
        }
        fn neighbor(&mut self, unit: u64, prev: bool) -> u64 {
            rec::with_units(|units| neighbor(units, unit, prev))
        }
        fn dummy_head(&mut self, unit: u64) -> bool {
            host_fwd::is_dummy_head(unit)
        }
        fn complex(&mut self, unit: u64) -> u64 {
            rec::complex_handle(unit)
        }
        fn id(&mut self, unit: u64) -> i32 {
            rec::with_unit(unit, |u| u.rts.mUnitID as i32).unwrap_or(0)
        }
        fn class(&mut self, unit: u64) -> u64 {
            rec::unit_class_handle(unit)
        }
        fn attacked_by(&mut self, unit: u64, t: u64) -> bool {
            crate::combat::cg_query::cgq_world(
                crate::combat::world::EE_COMBAT_WORLD_ATTACKED_BY,
                unit,
                t,
                0,
                None,
                None,
            ) != 0
        }
        fn foundation(&mut self, t: u64) -> bool {
            cu_fwd_view::is_foundation(t) != 0
        }
        fn seen(&mut self, unit: u64, t: u64) -> bool {
            crate::combat::cg_query::ee_units_cgq_is_seen_by(t, rec::unit_player_handle(unit), true)
        }
        fn other_continent(&mut self, unit: u64, t: u64) -> bool {
            cu_world::is_on_other_continent_than(&mut cu_body::game::Game::default(), unit, t)
        }
        fn part_left_out(&mut self, t: u64, complex: u64) -> bool {
            uck_dispatch::game::run_dispatch(
                cls_dispatch::EE_UNITS_BODY_IS_PART_LEFT_OUT,
                (rec::unit_class_handle(t), complex),
                (0, 0, 0),
                None,
            ) != 0
        }
        fn priest(&mut self, class: u64) -> bool {
            uc_is::ee_units_uc_is(class, uc_is::EE_UNITS_UC_IS_PRIEST)
        }
        fn can_convert(&mut self, unit: u64, t: u64) -> bool {
            uu_body::can_priest_convert(&mut uu_body::game::Game::new(()), unit, t)
        }
        fn can_attack_class(&mut self, unit: u64, class: u64) -> bool {
            host_fwd::can_attack_class(unit, class)
        }
        fn has_ignored(&mut self, unit: u64) -> bool {
            rec::with_unit(unit, |u| !u.complex.mIgnoredTargets.is_empty()).unwrap_or(false)
        }
        fn ignored(&mut self, unit: u64, t: u64, check_location: bool) -> bool {
            cu_small::is_target_ignored(&mut cu_body::game::Game::default(), unit, t, check_location)
        }
        fn ignore(&mut self, unit: u64, t: u64) {
            cu_small::ignore_target(&mut cu_body::game::Game::default(), unit, t)
        }
        fn pursuing(&mut self, t: u64, unit: u64, include_gather: bool) -> bool {
            host_fwd::pursuing(t, unit, include_gather)
        }
        fn kind_six(&mut self, owner: u64, t: u64) -> bool {
            tech_cases::search_kind_six(owner, t)
        }
        fn retarget(&mut self, unit: u64, goal: u64, t: u64) {
            uu_body::retarget_attack(&mut uu_body::game::Game::new(()), unit, goal, t)
        }
        fn distance_squared(&mut self, unit: u64, t: u64, x: f32, y: f32) -> f32 {
            crate::combat::cg_query::cgq_hit_distance_squared(unit, t, x, y)
        }
        fn attack_factor(&mut self, unit: u64, t: u64) -> f32 {
            host_fwd::search_attack_factor(unit, t)
        }
        fn line_blocked(&mut self, unit: u64, target: u64, line: &mut EeUnitsSrLine) -> bool {
            crate::units::uu_line::game::ee_units_lf_line_blocked(
                unit,
                target,
                &mut line.blocker,
                &mut line.x,
                &mut line.y,
            ) != 0
        }
        fn reachable(&mut self, unit: u64, target: u64, tile: &mut [i32; 2]) -> bool {
            let [tx, ty] = tile;
            crate::combat::cg_query::cgq_is_attack_reachable(unit, target, tx, ty)
        }
        fn footprint_tile(&mut self, unit: u64, target: u64, tile: &mut [i32; 2]) {
            let [tx, ty] = tile;
            crate::units::eu_body::game::ee_units_eu_nearest_footprint_tile(unit, target, tx, ty);
        }
        fn screen_unit(&mut self, _unit: u64, _screen: u64, candidate: u64) -> bool {
            match self.screen {
                Some(TargetScreen::NearOld { target, range }) => {
                    crate::combat::cg_query::cgq_near_old_screen(candidate, target, range)
                }
                Some(TargetScreen::Melee { unit, range }) => {
                    let hp = crate::units::rec::with_unit(candidate, |u| u.unit.mHitPoints).unwrap_or(0);
                    crate::combat::screen::ee_units_melee_screen(unit, candidate, hp, range)
                }
                None => false,
            }
        }
        fn targetable(&mut self, unit: u64, class: u64) -> bool {
            crate::units::uu_ffi::ee_units_uu_targetable(unit, class, 1) != 0
        }
        fn targeting_table(&mut self) -> [i32; 30] {
            let mut t = [0i32; 30];
            ee_data::tables::ee_data_ai_targeting_table(&mut t);
            t
        }
        fn regions_size(&mut self, _regions: u64) -> i32 {
            crate::units::uu_host::with_regions(|r| r.size()).unwrap_or(0)
        }
        fn capture(&mut self) -> bool {
            crate::app::capture_record::active()
        }
        fn commit(&mut self, record: &Record) {
            record.commit();
        }
    }

    /// `EESearchTarget` (the area left, top, right, bottom; the scale's bits).
    #[allow(clippy::too_many_arguments)]
    pub fn ee_units_sr_search_target(
        unit: u64,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        x: i32,
        y: i32,
        scale: f32,
    ) -> u64 {
        let area = [left, top, right, bottom];
        search_target(&mut Game::new(), unit, area, x, y, scale, &mut |i, _r, calls| {
            crate::units::uu_host::with_regions(|unit_regions| {
                crate::combat::search::search_target(i, &mut SearchWorld { unit_regions: Some(unit_regions), calls })
            })
            .unwrap_or_default()
        })
    }

    /// `EESearchTargetAlongList` (`unit` the searching unit, as an `EEUnit*` in the list).
    pub fn ee_units_sr_search_along_list(unit: u64, x: i32, y: i32, scale: f32) -> u64 {
        search_along_list(&mut Game::new(), unit, x, y, scale, &mut |i, _r, calls| {
            crate::combat::search::search_along_list(i, unit, &mut SearchWorld { unit_regions: None, calls })
        })
    }

    /// `EEGetPursuerOf`
    pub fn ee_units_sr_pursuer_of(unit: u64) -> u64 {
        pursuer_of(&mut Game::new(), unit, &mut |u, x, y, calls| {
            crate::combat::pursuer::pursuer_of(u, x, y, &mut SearchWorld { unit_regions: None, calls })
        })
    }

    /// `EEFindNewTarget(screen, goal, unit, (x, y), radius, skip_kind, ignore_argument)` (units round 19: its C++
    /// callers and their screens are Rust's)
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn find_new_target_screened(
        screen: &TargetScreen,
        goal: u64,
        unit: u64,
        x: i32,
        y: i32,
        radius: i32,
        skip_kind: u8,
        ignore_argument: i32,
    ) -> u8 {
        let tile = (x, y);
        let mut game = Game { screen: Some(*screen) };
        u8::from(find_new_target(
            &mut game,
            0,
            goal,
            unit,
            tile,
            radius,
            skip_kind != 0,
            i64::from(ignore_argument),
            &mut |i, _r, calls| {
                crate::units::uu_host::with_regions(|unit_regions| {
                    let mut w = TargetWorld { unit_regions, calls };
                    let units = crate::combat::walks::units_in_area(i, &mut w);
                    let choice = crate::combat::walks::choose_target(&units, i.skip_kind != 0, &mut w);
                    (units, choice)
                })
                .unwrap_or_default()
            },
        ))
    }
}

#[cfg(test)]
#[path = "uu_search_tests.rs"]
mod tests;
