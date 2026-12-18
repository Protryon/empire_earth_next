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
    choose_target, units_in_area, EeCombatFindTargetIn, RegionCandidate, TargetCheck, TargetHost,
};

/// `EEFindNewTarget`'s screen (units round 19: was the C++ family EEFOFindNewTargetScreenBase, its virtual
/// `Virtual04`/`Virtual08`, one ICF body in each class): which candidates the search may pick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TargetScreen {
    /// `EEFOFindNewTargetNearOldTarget(target, distance squared)`: alive and nearer to the old target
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
    pub(super) nature: bool,
    kind_six: bool,
}

#[derive(Clone, Copy)]
pub enum TechnologyOwner {
    Skip,
    Observer,
    Target,
}

pub(super) fn candidate(
    w: &crate::World,
    observer: &crate::world::Unit,
    target: Option<&crate::world::Unit>,
) -> Candidate {
    let Some(target) = target else {
        return Candidate::default();
    };
    let player = |unit: &crate::world::Unit| unit.rts.mPlayer.and_then(|id| w.player(id));
    let them = player(target);
    let enemy = observer.rts.mPlayer != target.rts.mPlayer
        && player(observer).zip(them).is_some_and(|(us, them)| us.saved.mEnemies[them.raw_id() as usize] != 0);
    Candidate {
        enemy,
        nature: them.is_some_and(|p| p.raw_id() == 0),
        kind_six: false,
        hp: target.unit.mHitPoints,
        disabled: target.complex.mIsDisabled && !matches!(target.complex.mDisabledReason, 0x1a | 0x1c),
    }
}

pub(super) fn neighbors(units: &crate::world::unit::Units, unit: u64) -> [u64; 2] {
    let links = units
        .get_by_handle(unit)
        .and_then(|u| crate::ids::UnitId::from_raw(crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode)))
        .and_then(|id| units.get(id)?.tile_node);
    links.map_or([0, 0], |links| [links.prev as u64, links.next as u64])
}

/// Keep targeting weights with the rest of the search snapshot, even if the source unit is gone.
fn search_defaults(world: &crate::World) -> EeCombatSearchIn {
    EeCombatSearchIn { table: world.data.targeting.unwrap_or([0; 30]), ..Default::default() }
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
        ..search_defaults(w)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    Region,
    List,
    Retarget,
}

/// Unit links, classes and capture IDs read together between combat calls.
/// The view cannot invoke a reachability, visibility or retarget callback.
pub trait SearchData {
    fn tile(&self, t: u64) -> (i32, i32);
    fn position(&self, t: u64) -> (f32, f32);
    fn target(&self, t: u64) -> EeCombatSearchTarget;
    fn nature(&self, t: u64) -> bool;
    fn wall(&self, t: u64) -> bool;
    fn candidate(&mut self, unit: u64, t: u64, technology: TechnologyOwner) -> Candidate;
    fn attacked_by(&mut self, unit: u64, t: u64) -> bool;
    fn visible_class(&mut self, unit: u64, t: u64, mode: TargetMode) -> Option<u64>;

    fn stats(&self, unit: u64) -> EeCombatSearchIn;
    fn pursuit_record(&self) -> Option<Record>;
    fn footprint(&mut self, unit: u64, target: u64) -> (i32, i32);
    fn neighbors(&mut self, unit: u64) -> [u64; 2];
    fn pursuing(&mut self, t: u64, unit: u64, include_gather: bool) -> bool;
    fn complex(&mut self, unit: u64) -> u64;
    fn id(&mut self, unit: u64) -> i32;
    fn class(&mut self, unit: u64) -> u64;
    fn priest(&mut self, class: u64) -> bool;
    fn can_attack_class(&mut self, unit: u64, class: u64) -> bool;
    fn has_ignored(&mut self, unit: u64) -> bool;

    fn attackable(&mut self, unit: u64, target: u64) -> bool {
        let class = self.class(target);
        self.can_attack_class(unit, class)
    }
}

pub trait SrHost {
    type Data<'w>: SearchData;
    fn read<R>(&mut self, f: impl FnOnce(&mut Self::Data<'_>) -> R) -> R;
    fn list_stats(&mut self, unit: u64) -> EeCombatSearchIn;
    fn region_part_allowed(&mut self, unit: u64, target_and_class: (u64, u64)) -> bool;
    fn can_convert(&mut self, unit: u64, t: u64) -> bool;
    fn ignored(&mut self, unit: u64, t: u64, check_location: bool) -> bool;
    fn ignore(&mut self, unit: u64, t: u64);
    fn retarget(&mut self, unit: u64, goal: u64, t: u64);
    fn distance_squared(&mut self, unit: u64, t: u64, x: f32, y: f32) -> f32;
    fn attack_factor(&mut self, unit: u64, t: u64) -> f32;
    /// `EESimCaptureRecord::Active()`
    fn begin_record(&self, tag: u32) -> Option<Record>;
    /// a record's `Commit()`
    fn commit(&mut self, record: &Record);
    fn line_blocked(&mut self, unit: u64, target: u64, line: &mut EeUnitsSrLine) -> bool;
    fn reachable(&mut self, unit: u64, target: u64, tile: &mut [i32; 2]) -> bool;
    fn screen_unit(
        &mut self,
        screen: TargetScreen,
        candidate: u64,
        area: &EeCombatFindTargetIn,
    ) -> Option<RegionCandidate>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Regions,
    AlongList,
}

/// A search's state (the C++'s `EESearchContext`): the kind, the searching unit, the list search's reach tile
/// (kept across its calls), the capture's trace.
struct Search<'h, H: SrHost + ?Sized> {
    h: &'h mut H,
    kind: Kind,
    unit: u64,
    tile: [i32; 2],
    record: Option<Record>,
    trace: Vec<i32>,
}

impl<H: SrHost + ?Sized> Search<'_, H> {
    /// Keep the bounds, candidate and selected fields on the same generation.
    /// Recheck a sorted candidate after earlier scores may have changed it.
    fn region<R>(
        &mut self,
        t: u64,
        area: Option<&EeCombatSearchIn>,
        read: impl FnOnce(&H::Data<'_>) -> R,
    ) -> Option<R> {
        if self.kind != Kind::Regions {
            return None;
        }
        self.h.read(|data| {
            if area.is_some_and(|area| !area.contains_tile(data.tile(t))) {
                return None;
            }
            let c = data.candidate(self.unit, t, TechnologyOwner::Skip);
            (c.enemy && c.hp > 0 && !c.disabled).then(|| read(data))
        })
    }

    /// A region entry is already a complex unit. For a list entry read its
    /// link, goal and goal target in the same world as the candidate.
    fn pursuing(&mut self, t: u64) -> bool {
        self.h.read(|data| {
            let target = if self.kind == Kind::Regions { t } else { data.complex(t) };
            target != 0 && data.pursuing(target, self.unit, false)
        })
    }

    /// a handle's complex unit: the region's own, a list unit's `mComplexUnit`
    fn complex(&mut self, handle: u64) -> u64 {
        if self.kind == Kind::Regions {
            handle
        } else {
            self.h.read(|data| data.complex(handle))
        }
    }
}

impl<H: SrHost + ?Sized> SearchCallbacks for Search<'_, H> {
    fn unit_tile(&mut self, t: u64) -> (i32, i32) {
        self.h.read(|data| data.tile(t))
    }
    fn target(&mut self, t: u64) -> EeCombatSearchTarget {
        self.h.read(|data| data.target(t))
    }
    fn region_position(&mut self, t: u64, area: &EeCombatSearchIn) -> Option<(f32, f32)> {
        self.region(t, Some(area), |data| data.position(t))
    }
    fn region_target(&mut self, t: u64, area: Option<&EeCombatSearchIn>) -> Option<EeCombatSearchTarget> {
        self.region(t, area, |data| data.target(t))
    }
    fn list_links(&mut self, unit: u64) -> [u64; 2] {
        self.h.read(|data| data.neighbors(unit))
    }
    fn dummy_head(&mut self, unit: u64) -> bool {
        unit == crate::units::placement::HEAD as u64
    }
    fn visible_target(&mut self, t: u64, list: bool) -> bool {
        debug_assert_eq!(list, self.kind == Kind::AlongList);
        let class = self.h.read(|data| {
            let mode = if list {
                // List technology belongs to the candidate, not the observer.
                let c = data.candidate(self.unit, t, TechnologyOwner::Target);
                let check = TargetCheck { enemy: c.enemy, nature: c.nature, kind_six: c.kind_six };
                if !check.acceptable(|| data.attacked_by(self.unit, t)) {
                    return None;
                }
                TargetMode::List
            } else {
                if (data.nature(t) && !data.attacked_by(self.unit, t)) || data.wall(t) {
                    return None;
                }
                TargetMode::Region
            };
            data.visible_class(self.unit, t, mode)
        });
        class.is_some_and(|class| list || self.h.region_part_allowed(self.unit, (t, class)))
    }
    fn priest(&mut self, t: u64) -> bool {
        // Region scoring tests the candidate. List scoring tests the searching unit.
        self.h.read(|data| {
            let class = data.class(if self.kind == Kind::Regions { t } else { self.unit });
            data.priest(class)
        })
    }
    fn can_priest_convert(&mut self, t: u64) -> bool {
        let target = self.complex(t);
        target != 0 && self.h.can_convert(self.unit, target)
    }
    fn can_attack_class(&mut self, t: u64) -> bool {
        // List scoring still asks for the class of a missing complex unit.
        self.h.read(|data| {
            let target = if self.kind == Kind::Regions { t } else { data.complex(t) };
            data.attackable(self.unit, target)
        })
    }
    fn ignored(&mut self, t: u64) -> bool {
        let target = self.h.read(|data| {
            if !data.has_ignored(self.unit) {
                return 0;
            }
            if self.kind == Kind::Regions {
                t
            } else {
                data.complex(t)
            }
        });
        target != 0 && self.h.ignored(self.unit, target, true)
    }
    fn attacks_unit(&mut self, t: u64) -> bool {
        self.pursuing(t)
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
        let x = self.complex(unit);
        self.h.reachable(self.unit, x, &mut self.tile)
    }
    fn ignore(&mut self, unit: u64) {
        let x = self.complex(unit);
        self.h.ignore(self.unit, x);
    }
    fn trace(&mut self, unit: u64, code: i32, score: i32) {
        if self.record.is_none() {
            return;
        }
        let id = self.h.read(|data| data.id(unit));
        self.trace.extend([id, code, score]);
    }
}

fn search<H: SrHost + ?Sized>(h: &mut H, kind: Kind, unit: u64) -> Search<'_, H> {
    let record = h.begin_record(match kind {
        Kind::Regions => TAG_CBST,
        Kind::AlongList => TAG_CBSL,
    });
    Search { h, kind, unit, tile: [0, 0], record, trace: Vec::new() }
}

/// a unit's id in the CB** records (-1: none)
fn capture_id<H: SearchData + ?Sized>(h: &mut H, unit: u64) -> i32 {
    if unit == 0 {
        -1
    } else {
        h.id(unit)
    }
}

/// A search over the views: `ee_combat`'s walk with its inputs, the unit regions and the callbacks.
pub type Walk<'w> = dyn FnMut(
        &EeCombatSearchIn,
        Option<&crate::combat::regions::EeCombatUnitRegions>,
        &mut dyn SearchCallbacks,
    ) -> EeCombatSearchOut
    + 'w;

/// `EESearchTarget(unit, area, x, y, scale)`: the best target around (x, y) in the area's regions, scored by an
/// `EEUUTargetSearch` (`walk`: ee_combat's `search_target`); CBST records it.
#[allow(clippy::too_many_arguments)]
pub fn search_target<H: SrHost + ?Sized>(
    h: &mut H,
    unit: u64,
    area: [i32; 4],
    [x, y]: [i32; 2],
    regions: Option<&crate::combat::regions::EeCombatUnitRegions>,
    stats: EeCombatSearchIn,
    scale: f32,
    walk: &mut Walk<'_>,
) -> u64 {
    let i = EeCombatSearchIn {
        x,
        y,
        scale,
        left: area[0],
        top: area[1],
        right: area[2],
        bottom: area[3],
        region_size: regions.map_or(0, |r| r.size()),
        ..stats
    };
    let mut s = search(h, Kind::Regions, unit);
    let out = walk(&i, regions, &mut s);
    let trace = std::mem::take(&mut s.trace);
    if let Some(mut r) = s.record {
        let (source, best) = h.read(|data| (capture_id(data, unit), capture_id(data, out.best)));
        r.i32(source);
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
        r.i32(best);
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
    let stats = h.list_stats(unit);
    walk_list(h, unit, [x, y], scale, stats, walk)
}

fn walk_list<H: SrHost + ?Sized>(
    h: &mut H,
    unit: u64,
    [x, y]: [i32; 2],
    scale: f32,
    stats: EeCombatSearchIn,
    walk: &mut Walk<'_>,
) -> u64 {
    let i = EeCombatSearchIn { x, y, scale, ..stats };
    let mut s = search(h, Kind::AlongList, unit);
    let out = walk(&i, None, &mut s);
    let trace = std::mem::take(&mut s.trace);
    if let Some(mut r) = s.record {
        let (source, best) = h.read(|data| (capture_id(data, unit), capture_id(data, out.best)));
        r.i32(source);
        r.i32(x);
        r.i32(y);
        // the scaled range, as the C++ search's record had it (it wrote its inScale after `inScale = theRange * inScale`)
        r.f32(i.range * scale);
        r.i32((trace.len() / 3) as i32);
        trace.iter().for_each(|&v| r.i32(v));
        r.i32(best);
        r.i32(out.score);
        h.commit(&r);
    }
    out.best
}

/// There is no gameplay callback in a pursuer walk. Resolve both directions,
/// the chasing goals, the nearest footprint tiles and capture IDs together.
struct Pursuit<'a, D> {
    data: &'a mut D,
    source: u64,
    trace: Option<Vec<(i32, i32)>>,
}

impl<D: SearchData> crate::combat::pursuer::Pursuit for Pursuit<'_, D> {
    fn links(&mut self, unit: u64) -> [u64; 2] {
        self.data.neighbors(unit)
    }
    fn head(&mut self, unit: u64) -> bool {
        unit == crate::units::placement::HEAD as u64
    }
    fn pursuing_tile(&mut self, unit: u64) -> Option<(i32, i32)> {
        let complex = self.data.complex(unit);
        (complex != 0 && self.data.pursuing(complex, self.source, true)).then(|| self.data.footprint(self.source, unit))
    }
    fn distance(&mut self, unit: u64, distance: i32) {
        if let Some(trace) = &mut self.trace {
            let complex = self.data.complex(unit);
            trace.push((self.data.id(complex), distance));
        }
    }
}

pub fn pursuer_of<H: SrHost + ?Sized>(h: &mut H, unit: u64) -> u64 {
    let (result, record) = h.read(|data| {
        let EeCombatSearchIn { unit_x: x, unit_y: y, .. } = data.stats(unit);
        let mut record = data.pursuit_record();
        let mut walk = Pursuit { data, source: unit, trace: record.as_ref().map(|_| Vec::new()) };
        let best = crate::combat::pursuer::pursuer_of(unit, x, y, &mut walk);
        let result = if best != 0 { walk.data.complex(best) } else { 0 };
        if let (Some(r), Some(trace)) = (&mut record, walk.trace) {
            r.i32(capture_id(walk.data, unit));
            r.i32(x);
            r.i32(y);
            r.i32(trace.len() as i32);
            for (id, distance) in trace {
                r.i32(id);
                r.i32(distance);
            }
            r.i32(capture_id(walk.data, result));
        }
        (result, record)
    });
    if let Some(record) = record {
        h.commit(&record);
    }
    result
}

/// A melee hit query can resolve a drop through the current goal.
/// Keep that callback outside the candidate read.
enum ScreenCheck {
    NearOld(crate::combat::cg_query::Measurement),
    Melee { unit: u64, hp: i32, range: f32 },
}

impl TargetScreen {
    fn prepare(
        self,
        world: &crate::World,
        candidate: u64,
        area: &EeCombatFindTargetIn,
    ) -> Option<(RegionCandidate, ScreenCheck)> {
        let (u, class) = super::rec::unit_and_class_in(world, candidate).expect("a candidate unit");
        if !area.contains((u.rts.mTileX, u.rts.mTileY)) {
            return None;
        }
        let entry = RegionCandidate { id: u.rts.mUnitID, multiple: class.is_some_and(|c| c.fields.mTileSize > 1) };
        let check = match self {
            Self::NearOld { target, range } => {
                ScreenCheck::NearOld(crate::combat::cg_query::near_old_in(world, u, [candidate, target], range))
            }
            Self::Melee { unit, range } => ScreenCheck::Melee { unit, hp: u.unit.mHitPoints, range },
        };
        Some((entry, check))
    }
}

struct NewTarget<'h, H: SrHost + ?Sized> {
    h: &'h mut H,
    screen: TargetScreen,
    unit: u64,
}

impl<H: SrHost + ?Sized> TargetHost for NewTarget<'_, H> {
    fn screen(&mut self, candidate: u64, area: &EeCombatFindTargetIn) -> Option<RegionCandidate> {
        self.h.screen_unit(self.screen, candidate, area)
    }
    fn eligible(&mut self, t: u64, skip_kind: bool) -> bool {
        let technology = if skip_kind { TechnologyOwner::Skip } else { TechnologyOwner::Observer };
        let has_ignored = self.h.read(|data| {
            let c = data.candidate(self.unit, t, technology);
            let check = TargetCheck { enemy: c.enemy && !c.disabled, nature: c.nature, kind_six: c.kind_six };
            let eligible = check.acceptable(|| data.attacked_by(self.unit, t))
                && data.visible_class(self.unit, t, TargetMode::Retarget).is_some()
                && data.attackable(self.unit, t);
            eligible.then(|| data.has_ignored(self.unit))
        });
        // Expiring ignored targets writes to the unit. Release the read first.
        let Some(has_ignored) = has_ignored else { return false };
        !has_ignored || !self.h.ignored(self.unit, t, matches!(self.screen, TargetScreen::Melee { .. }))
    }
}

fn target_bounds((x, y): (i32, i32), radius: i32) -> [i32; 4] {
    [x.wrapping_sub(radius), y.wrapping_sub(radius), x.wrapping_add(radius), y.wrapping_add(radius)]
}

/// Retarget the first eligible enemy, then capture the resulting order.
pub fn find_new_target<H: SrHost + ?Sized>(
    h: &mut H,
    screen: TargetScreen,
    (goal, unit): (u64, u64),
    tile: (i32, i32),
    radius: i32,
    skip_kind: bool,
    regions: Option<&crate::combat::regions::EeCombatUnitRegions>,
) -> bool {
    let [left, top, right, bottom] = target_bounds(tile, radius);
    let area = EeCombatFindTargetIn { left, top, right, bottom };
    let mut target = NewTarget { h, screen, unit };
    let units = regions.map(|grid| units_in_area(&area, grid, &mut target)).unwrap_or_default();
    let choice = choose_target(&units, skip_kind, &mut target);
    if let Some(n) = choice {
        h.retarget(unit, goal, units[n]);
    }
    if let Some(mut r) = h.begin_record(TAG_CBFT) {
        // Resolve all IDs after retargeting, then release the world before committing.
        h.read(|data| {
            r.i32(capture_id(data, unit));
            r.i32(tile.0);
            r.i32(tile.1);
            r.i32(radius);
            r.i32(i32::from(skip_kind));
            r.i32(i32::from(matches!(screen, TargetScreen::Melee { .. })));
            r.i32(units.len() as i32);
            for &u in &units {
                let id = capture_id(data, u);
                r.i32(id);
            }
            r.i32(i32::from(choice.is_some()));
            let chosen = choice.map_or(0, |n| units[n]);
            r.i32(capture_id(data, chosen));
        });
        h.commit(&r);
    }
    choice.is_some()
}

/// Live searches retain their publication. An installed map has no such
/// lifetime guarantee, so detach just the search rectangle before callbacks.
enum SearchGrid {
    Published(crate::world::WorldRead<'static>),
    Installed { regions: Option<crate::combat::regions::EeCombatUnitRegions>, tick_random: i32 },
}

impl SearchGrid {
    fn read(world: &crate::World, area: [i32; 4]) -> Self {
        let publication = crate::world::view::WorldPublication::from_world(world).read();
        let standalone = publication.view().is_none().then(|| world.standalone_physics()).flatten();
        if let Some(physics) = standalone {
            let regions =
                world.map().and_then(|m| m.unit_regions_ref()).filter(|r| r.size() > 0).map(|r| r.search_window(area));
            Self::Installed { regions, tick_random: physics.mTickRandom }
        } else {
            Self::Published(publication)
        }
    }

    fn regions(&self) -> Option<&crate::combat::regions::EeCombatUnitRegions> {
        match self {
            Self::Published(publication) => super::rec::published_map(publication).and_then(|m| m.unit_regions_ref()),
            Self::Installed { regions, .. } => regions.as_ref(),
        }
    }

    fn tick_random(&self) -> i32 {
        match self {
            Self::Published(publication) => publication.view().and_then(|v| v.physics()).map_or(0, |p| p.mTickRandom),
            Self::Installed { tick_random, .. } => *tick_random,
        }
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::combat::search_ffi::SearchWorld;

    use crate::app::capture::Recording;
    use std::sync::Arc;

    /// Keep the map and recorder from the same session while scoring runs outside the world read.
    pub(in crate::units) struct SearchSource {
        grid: SearchGrid,
        recording: Arc<Recording>,
    }

    impl SearchSource {
        fn read(world: &crate::World, area: [i32; 4]) -> Self {
            Self { grid: SearchGrid::read(world, area), recording: world.shared.recording.clone() }
        }
    }

    /// Bind the target screen to the same rectangle saved for candidate callbacks.
    pub(crate) struct ScreenedSearch {
        source: SearchSource,
        tile: (i32, i32),
        radius: i32,
    }

    impl ScreenedSearch {
        pub(crate) fn around(world: &crate::World, tile: (i32, i32), radius: i32) -> Self {
            Self { source: SearchSource::read(world, target_bounds(tile, radius)), tile, radius }
        }

        pub(crate) fn run(
            self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            screen: TargetScreen,
            goal: u64,
            unit: u64,
            skip_kind: bool,
        ) -> bool {
            let Self { source, tile, radius } = self;
            let mut game = Game { owner, recording: Some(source.recording) };
            find_new_target(&mut game, screen, (goal, unit), tile, radius, skip_kind, source.grid.regions())
        }
    }

    struct Game<'a> {
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        recording: Option<Arc<Recording>>,
    }

    use crate::units::{cu_body, cu_fwd_view, cu_small, cu_world, host_fwd, rec, uck_dispatch, uu_body};
    impl SearchData for crate::units::uu_cases::View<'_> {
        fn tile(&self, t: u64) -> (i32, i32) {
            rec::unit_in(self.0, t).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY))
        }
        fn position(&self, t: u64) -> (f32, f32) {
            let (_, u) = rec::UnitKey::ComplexOf(t).resolve(self.0).expect("a candidate with a complex unit");
            let p = &u.physical_model.location;
            (p.x(), p.y())
        }
        fn target(&self, t: u64) -> EeCombatSearchTarget {
            let (u, class) = rec::unit_and_class_in(self.0, t).expect("a candidate");
            let class = &class.expect("a candidate's class").fields;
            let stats =
                &self.0.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)).expect("a candidate's stats").fields;
            EeCombatSearchTarget {
                multiple: i32::from(class.mTileSize > 1),
                unit_type: class.mUnitType as i32,
                attack: stats.mAttack,
                max_velocity: stats.mMaxVelocity,
            }
        }
        fn nature(&self, t: u64) -> bool {
            crate::world::UnitView::from_world_handle(self.0, t)
                .and_then(|u| u.player_in(self.0))
                .expect("an owner")
                .id()
                == 0
        }
        fn wall(&self, t: u64) -> bool {
            let class = rec::unit_and_class_in(self.0, t).and_then(|(_, class)| class).expect("a candidate's class");
            class.fields.mIsWall && !class.fields.mIsTower
        }
        fn candidate(&mut self, unit: u64, t: u64, technology: TechnologyOwner) -> Candidate {
            use crate::units::player::PlayerQuery;
            let w = self.0;
            let Some((target, class)) = rec::unit_and_class_in(w, t) else { return Candidate::default() };
            let Some(observer) = rec::unit_in(w, unit) else { return Candidate::default() };
            // List searches use the candidate's tree. Retargeting uses the observer's.
            let owner = match technology {
                TechnologyOwner::Skip => None,
                TechnologyOwner::Target => Some(target),
                TechnologyOwner::Observer => Some(observer),
            };
            let kind_six = owner.zip(class).is_some_and(|(owner, class)| {
                let player = rec::player_handle_in(w, owner.rts.mPlayer);
                player != 0
                    && crate::tech::nodes::PlayerTechnology(class.fields.mTechnology)
                        .read(w, player)
                        .and_then(|node| w.tech().node_data(node))
                        .is_some_and(|data| data.fields.mKind == 6)
            });
            Candidate { kind_six, ..candidate(w, observer, Some(target)) }
        }
        fn attacked_by(&mut self, unit: u64, t: u64) -> bool {
            crate::combat::leaves::is_attacked_by(self.0, unit, t)
        }
        fn visible_class(&mut self, unit: u64, t: u64, mode: TargetMode) -> Option<u64> {
            // Along the sorted list the class and health belong to the part, while
            // foundation and visibility tests use its complex unit.
            let w = self.0;
            let (target, class) = rec::unit_and_class_in(w, t)?;
            let class = class?;
            let input = crate::units::uh_body::targetable_input(w, unit, crate::world::ClassView::from_class(class));
            if !crate::combat::leaves::can_target_class(&input) {
                return None;
            }
            let complex = if mode == TargetMode::List { rec::complex_handle_in(w, t) } else { t };
            if (complex != 0 && cu_fwd_view::is_foundation_in(w, complex))
                || (mode == TargetMode::List && target.unit.mHitPoints <= 0)
            {
                return None;
            }
            let player = rec::player_handle_in(w, rec::unit_in(w, unit).and_then(|u| u.rts.mPlayer));
            let class = class.as_handle();
            (crate::combat::leaves::seen_by_in(w, complex, Some(player), true)
                && (mode == TargetMode::Region || !uck_dispatch::part_left_out_in(w, class, complex)))
            .then_some(class)
        }
        fn stats(&self, unit: u64) -> EeCombatSearchIn {
            rec::unit_and_class_in(self.0, unit)
                .map_or_else(|| search_defaults(self.0), |(source, class)| search_stats(self.0, source, class))
        }
        fn pursuit_record(&self) -> Option<Record> {
            let recording = &self.0.shared.recording;
            recording.active().then(|| Record::for_recording(TAG_CBPU, recording.clone()))
        }
        fn neighbors(&mut self, unit: u64) -> [u64; 2] {
            neighbors(self.0.units(), unit)
        }
        fn footprint(&mut self, unit: u64, target: u64) -> (i32, i32) {
            let (_, x, y) = crate::units::eu_body::game::nearest_tile_in(self.0, (unit, target));
            (x as i32, y as i32)
        }
        fn pursuing(&mut self, t: u64, unit: u64, include_gather: bool) -> bool {
            host_fwd::pursuing_in(self.0, t, unit, include_gather)
        }
        fn complex(&mut self, unit: u64) -> u64 {
            rec::complex_handle_in(self.0, unit)
        }
        fn id(&mut self, unit: u64) -> i32 {
            rec::unit_in(self.0, unit).map_or(0, |u| u.rts.mUnitID as i32)
        }
        fn class(&mut self, unit: u64) -> u64 {
            rec::unit_class_handle_in(self.0, unit)
        }
        fn priest(&mut self, class: u64) -> bool {
            self.0.unit_classes().by_handle(class).is_some_and(|c| c.fields.is_priest())
        }
        fn can_attack_class(&mut self, unit: u64, class: u64) -> bool {
            crate::units::ag_host::attack_class(self.0, unit, class)
        }
        fn has_ignored(&mut self, unit: u64) -> bool {
            rec::unit_in(self.0, unit).is_some_and(|u| !u.complex.mIgnoredTargets.is_empty())
        }
    }

    impl SrHost for Game<'_> {
        type Data<'w> = crate::units::uu_cases::View<'w>;
        fn read<R>(&mut self, f: impl FnOnce(&mut Self::Data<'_>) -> R) -> R {
            crate::units::uu_cases::read_records_in(self.owner, f)
        }

        fn list_stats(&mut self, unit: u64) -> EeCombatSearchIn {
            let (stats, recording) = self.read(|data| (data.stats(unit), data.0.shared.recording.clone()));
            self.recording = Some(recording);
            stats
        }
        fn region_part_allowed(&mut self, unit: u64, (t, class): (u64, u64)) -> bool {
            // Flight reachability may change the gate before the part test.
            !cu_world::is_on_other_continent_than(&mut cu_body::game::Game::for_owner(self.owner), unit, t)
                && self.read(|data| !uck_dispatch::part_left_out_in(data.0, class, t))
        }
        fn can_convert(&mut self, unit: u64, t: u64) -> bool {
            uu_body::game::can_priest_convert(self.owner, unit, t)
        }
        fn ignored(&mut self, unit: u64, t: u64, check_location: bool) -> bool {
            cu_small::is_target_ignored(&mut cu_body::game::Game::for_owner(self.owner), unit, t, check_location)
        }
        fn ignore(&mut self, unit: u64, t: u64) {
            cu_small::ignore_target(&mut cu_body::game::Game::for_owner(self.owner), unit, t)
        }
        fn retarget(&mut self, unit: u64, goal: u64, t: u64) {
            uu_body::retarget_attack(&mut uu_body::game::Game::for_owner(self.owner), unit, goal, t)
        }
        fn distance_squared(&mut self, unit: u64, t: u64, x: f32, y: f32) -> f32 {
            crate::combat::cg_query::hit_distance_squared_for(self.owner, unit, t, (x, y))
        }
        fn attack_factor(&mut self, unit: u64, t: u64) -> f32 {
            crate::combat::captured::attack_factor_for(self.owner, unit, t, None)
        }
        fn line_blocked(&mut self, unit: u64, target: u64, line: &mut EeUnitsSrLine) -> bool {
            let (blocked, blocker, x, y) =
                crate::units::uu_line::game::line_blocked_with_blocker(self.owner, unit, target);
            if let Some(blocker) = blocker {
                line.blocker = blocker;
            }
            line.x = x;
            line.y = y;
            blocked
        }
        fn reachable(&mut self, unit: u64, target: u64, tile: &mut [i32; 2]) -> bool {
            let [tx, ty] = tile;
            crate::combat::cg_query::is_attack_reachable_for(self.owner, unit, target, (tx, ty))
        }
        fn screen_unit(
            &mut self,
            screen: TargetScreen,
            candidate: u64,
            area: &EeCombatFindTargetIn,
        ) -> Option<RegionCandidate> {
            let (entry, check) = self.read(|data| screen.prepare(data.0, candidate, area))?;
            let recording = self.recording.as_deref()?;
            let accepted = match check {
                ScreenCheck::NearOld(measurement) => measurement.finish(recording.active().then_some(recording)),
                ScreenCheck::Melee { unit, hp, range } => {
                    crate::combat::screen::ee_units_melee_screen(self.owner, recording, unit, candidate, hp, range)
                }
            };
            accepted.then_some(entry)
        }
        fn begin_record(&self, tag: u32) -> Option<Record> {
            let owner = self.recording.as_ref()?;
            owner.active().then(|| Record::for_recording(tag, owner.clone()))
        }
        fn commit(&mut self, record: &Record) {
            record.commit();
        }
    }

    /// Resolve influence, stats, tick and capture session before entering
    /// candidate callbacks. A list walk does not need the region publication.
    pub(in crate::units) enum PreparedSearch {
        List { tile: [i32; 2], recording: Arc<Recording>, stats: EeCombatSearchIn },
        Regions { tile: [i32; 2], area: [i32; 4], scale: f32, source: SearchSource, stats: EeCombatSearchIn },
    }

    impl PreparedSearch {
        pub(in crate::units) fn read(
            world: &crate::World,
            u: &crate::world::Unit,
            class: Option<&crate::world::UnitClass>,
            plan: uu_body::TargetSearch,
        ) -> Self {
            let mut stats = search_stats(world, u, class);
            match plan {
                uu_body::TargetSearch::AlongList(tile) => {
                    Self::List { tile, recording: world.shared.recording.clone(), stats }
                }
                uu_body::TargetSearch::Regions { tile, area: [bottom, left, right, top], scale } => {
                    let area = [left, top, right, bottom];
                    let source = SearchSource::read(world, area);
                    let m = &u.physical_model.location.m;
                    stats.position_x = m[0][3];
                    stats.position_y = m[1][3];
                    stats.tick_random = source.grid.tick_random();
                    Self::Regions { tile, area, scale, source, stats }
                }
            }
        }
        pub(in crate::units) fn run(self, owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
            match self {
                Self::List { tile, recording, stats } => {
                    let mut game = Game { owner, recording: Some(recording) };
                    walk_list(&mut game, unit, tile, 1., stats, &mut |i, _r, calls| {
                        crate::combat::search::search_along_list(
                            i,
                            unit,
                            &mut SearchWorld { unit_regions: None, calls },
                        )
                    })
                }
                Self::Regions { tile, area, scale, source, stats } => {
                    let regions = source.grid.regions();
                    let mut game = Game { owner, recording: Some(source.recording) };
                    search_target(&mut game, unit, area, tile, regions, stats, scale, &mut |i, table, calls| {
                        let Some(table) = table else { return EeCombatSearchOut::default() };
                        crate::combat::search::search_target(i, &mut SearchWorld { unit_regions: Some(table), calls })
                    })
                }
            }
        }
    }

    pub fn search_along_list_in(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        [x, y]: [i32; 2],
        scale: f32,
    ) -> u64 {
        let mut game = Game { owner, recording: None };
        search_along_list(&mut game, unit, x, y, scale, &mut |i, _r, calls| {
            crate::combat::search::search_along_list(i, unit, &mut SearchWorld { unit_regions: None, calls })
        })
    }

    pub fn pursuer_of_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
        let mut game = Game { owner, recording: None };
        pursuer_of(&mut game, unit)
    }
}

#[cfg(test)]
#[path = "uu_search_tests.rs"]
mod tests;
