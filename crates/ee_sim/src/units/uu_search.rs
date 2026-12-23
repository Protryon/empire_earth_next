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
use crate::ids::{GoalId, UnitClassHandle, UnitHandle};

/// `EEFindNewTarget`'s screen (units round 19: was the C++ family EEFOFindNewTargetScreenBase, its virtual
/// `Virtual04`/`Virtual08`, one ICF body in each class): which candidates the search may pick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TargetScreen {
    /// `EEFOFindNewTargetNearOldTarget(target, distance squared)`: alive and nearer to the old target
    NearOld { target: Option<UnitHandle>, range: f32 },
    /// `EEFOFindNewTargetInMeleeRange(unit, target)`: alive and nearer to the unit than its target was
    /// (`ee_units_melee_screen`; `range` the target's hit distance squared, from the constructor)
    Melee { unit: Option<UnitHandle>, range: f32 },
}
/// `EEIsLineToUnitBlocked`'s outputs for a search (the blocker and two tiles, from -10000).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsSrLine {
    pub blocker: Option<UnitHandle>,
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

pub(super) fn neighbors(units: &crate::world::unit::Units, unit: Option<UnitHandle>) -> [Option<UnitHandle>; 2] {
    let links = units
        .get_by_handle(unit)
        .and_then(|u| crate::ids::UnitId::from_raw(crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode)))
        .and_then(|id| units.get(id)?.tile_node);
    links.map_or([None; 2], |links| [links.prev, links.next].map(UnitHandle::from_raw))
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
    fn tile(&self, t: Option<UnitHandle>) -> (i32, i32);
    fn position(&self, t: Option<UnitHandle>) -> (f32, f32);
    fn target(&self, t: Option<UnitHandle>) -> EeCombatSearchTarget;
    fn nature(&self, t: Option<UnitHandle>) -> bool;
    fn wall(&self, t: Option<UnitHandle>) -> bool;
    fn candidate(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, technology: TechnologyOwner) -> Candidate;
    fn attacked_by(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>) -> bool;
    fn visible_class(
        &mut self,
        unit: Option<UnitHandle>,
        t: Option<UnitHandle>,
        mode: TargetMode,
    ) -> Option<UnitClassHandle>;

    fn stats(&self, unit: Option<UnitHandle>) -> EeCombatSearchIn;
    fn pursuit_record(&self) -> Option<Record>;
    fn footprint(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> (i32, i32);
    fn neighbors(&mut self, unit: Option<UnitHandle>) -> [Option<UnitHandle>; 2];
    fn pursuing(&mut self, t: Option<UnitHandle>, unit: Option<UnitHandle>, include_gather: bool) -> bool;
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle>;
    fn id(&mut self, unit: Option<UnitHandle>) -> i32;
    fn class(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle>;
    fn priest(&mut self, class: Option<UnitClassHandle>) -> bool;
    fn can_attack_class(&mut self, unit: Option<UnitHandle>, class: Option<UnitClassHandle>) -> bool;
    fn has_ignored(&mut self, unit: Option<UnitHandle>) -> bool;

    fn attackable(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
        let class = self.class(target);
        self.can_attack_class(unit, class)
    }
}

pub trait SrHost {
    type Data<'w>: SearchData;
    fn read<R>(&mut self, f: impl FnOnce(&mut Self::Data<'_>) -> R, sim_world: &crate::World) -> R;
    fn list_stats(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeCombatSearchIn;
    fn region_part_allowed(
        &mut self,
        unit: Option<UnitHandle>,
        target_and_class: (Option<UnitHandle>, UnitClassHandle),
        sim_world: &mut crate::World,
    ) -> bool;
    fn can_convert(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn ignored(
        &mut self,
        unit: Option<UnitHandle>,
        t: Option<UnitHandle>,
        check_location: bool,
        sim_world: &mut crate::World,
    ) -> bool;
    fn ignore(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, sim_world: &mut crate::World);
    fn retarget(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        t: Option<UnitHandle>,
        sim_world: &mut crate::World,
    );
    fn distance_squared(
        &mut self,
        unit: Option<UnitHandle>,
        t: Option<UnitHandle>,
        x: f32,
        y: f32,
        sim_world: &mut crate::World,
    ) -> f32;
    fn attack_factor(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, sim_world: &crate::World) -> f32;
    /// `EESimCaptureRecord::Active()`
    fn begin_record(&self, tag: u32) -> Option<Record>;
    /// a record's `Commit()`
    fn commit(&mut self, record: &Record);
    fn line_blocked(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        line: &mut EeUnitsSrLine,
        sim_world: &crate::World,
    ) -> bool;
    fn reachable(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        tile: &mut [i32; 2],
        sim_world: &mut crate::World,
    ) -> bool;
    fn screen_unit(
        &mut self,
        screen: TargetScreen,
        candidate: Option<UnitHandle>,
        area: &EeCombatFindTargetIn,
        sim_world: &mut crate::World,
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
    unit: Option<UnitHandle>,
    tile: [i32; 2],
    record: Option<Record>,
    trace: Vec<i32>,
}

impl<H: SrHost + ?Sized> Search<'_, H> {
    /// Keep the bounds, candidate and selected fields on the same generation.
    /// Recheck a sorted candidate after earlier scores may have changed it.
    fn region<R>(
        &mut self,
        t: Option<UnitHandle>,
        area: Option<&EeCombatSearchIn>,
        read: impl FnOnce(&H::Data<'_>) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        if self.kind != Kind::Regions {
            return None;
        }
        self.h.read(
            |data| {
                if area.is_some_and(|area| !area.contains_tile(data.tile(t))) {
                    return None;
                }
                let c = data.candidate(self.unit, t, TechnologyOwner::Skip);
                (c.enemy && c.hp > 0 && !c.disabled).then(|| read(data))
            },
            sim_world,
        )
    }

    /// A region entry is already a complex unit. For a list entry read its
    /// link, goal and goal target in the same world as the candidate.
    fn pursuing(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.h.read(
            |data| {
                let target = if self.kind == Kind::Regions { t } else { data.complex(t) };
                target.is_some() && data.pursuing(target, self.unit, false)
            },
            sim_world,
        )
    }

    /// a handle's complex unit: the region's own, a list unit's `mComplexUnit`
    fn complex(&mut self, handle: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        if self.kind == Kind::Regions {
            handle
        } else {
            self.h.read(|data| data.complex(handle), sim_world)
        }
    }
}

impl<H: SrHost + ?Sized> SearchCallbacks for Search<'_, H> {
    fn unit_tile(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> (i32, i32) {
        self.h.read(|data| data.tile(t), sim_world)
    }
    fn target(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> EeCombatSearchTarget {
        self.h.read(|data| data.target(t), sim_world)
    }
    fn region_position(
        &mut self,
        t: Option<UnitHandle>,
        area: &EeCombatSearchIn,
        sim_world: &crate::World,
    ) -> Option<(f32, f32)> {
        self.region(t, Some(area), |data| data.position(t), sim_world)
    }
    fn region_target(
        &mut self,
        t: Option<UnitHandle>,
        area: Option<&EeCombatSearchIn>,
        sim_world: &crate::World,
    ) -> Option<EeCombatSearchTarget> {
        self.region(t, area, |data| data.target(t), sim_world)
    }
    fn list_links(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [Option<UnitHandle>; 2] {
        self.h.read(|data| data.neighbors(unit), sim_world)
    }
    fn dummy_head(&mut self, unit: Option<UnitHandle>) -> bool {
        unit == UnitHandle::from_raw(crate::units::placement::HEAD)
    }
    fn visible_target(&mut self, t: Option<UnitHandle>, list: bool, sim_world: &mut crate::World) -> bool {
        debug_assert_eq!(list, self.kind == Kind::AlongList);
        let class = self.h.read(
            |data| {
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
            },
            sim_world,
        );
        class.is_some_and(|class| list || self.h.region_part_allowed(self.unit, (t, class), sim_world))
    }
    fn priest(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        // Region scoring tests the candidate. List scoring tests the searching unit.
        self.h.read(
            |data| {
                let class = data.class(if self.kind == Kind::Regions { t } else { self.unit });
                data.priest(class)
            },
            sim_world,
        )
    }
    fn can_priest_convert(&mut self, t: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        let target = self.complex(t, sim_world);
        target.is_some() && self.h.can_convert(self.unit, target, sim_world)
    }
    fn can_attack_class(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        // List scoring still asks for the class of a missing complex unit.
        self.h.read(
            |data| {
                let target = if self.kind == Kind::Regions { t } else { data.complex(t) };
                data.attackable(self.unit, target)
            },
            sim_world,
        )
    }
    fn ignored(&mut self, t: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        let target = self.h.read(
            |data| {
                if !data.has_ignored(self.unit) {
                    return None;
                }
                if self.kind == Kind::Regions {
                    t
                } else {
                    data.complex(t)
                }
            },
            sim_world,
        );
        target.is_some() && self.h.ignored(self.unit, target, true, sim_world)
    }
    fn attacks_unit(&mut self, t: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.pursuing(t, sim_world)
    }
    fn hit_distance_squared(&mut self, unit: Option<UnitHandle>, x: f32, y: f32, sim_world: &mut crate::World) -> f32 {
        self.h.distance_squared(self.unit, unit, x, y, sim_world)
    }
    fn attack_factor(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
        self.h.attack_factor(self.unit, unit, sim_world)
    }
    fn line_blocked(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        let mut line = EeUnitsSrLine { blocker: None, x: -10000, y: -10000 };
        self.h.line_blocked(self.unit, unit, &mut line, sim_world)
    }
    fn reachable(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        if self.kind == Kind::Regions {
            let mut tile: [i32; 2] = [0, 0];
            return self.h.reachable(self.unit, unit, &mut tile, sim_world);
        }
        let x = self.complex(unit, sim_world);
        self.h.reachable(self.unit, x, &mut self.tile, sim_world)
    }
    fn ignore(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let x = self.complex(unit, sim_world);
        self.h.ignore(self.unit, x, sim_world);
    }
    fn trace(&mut self, unit: Option<UnitHandle>, code: i32, score: i32, sim_world: &crate::World) {
        if self.record.is_none() {
            return;
        }
        let id = self.h.read(|data| data.id(unit), sim_world);
        self.trace.extend([id, code, score]);
    }
}

fn search<H: SrHost + ?Sized>(h: &mut H, kind: Kind, unit: Option<UnitHandle>) -> Search<'_, H> {
    let record = h.begin_record(match kind {
        Kind::Regions => TAG_CBST,
        Kind::AlongList => TAG_CBSL,
    });
    Search { h, kind, unit, tile: [0, 0], record, trace: Vec::new() }
}

/// a unit's id in the CB** records (-1: none)
fn capture_id<H: SearchData + ?Sized>(h: &mut H, unit: Option<UnitHandle>) -> i32 {
    if unit.is_none() {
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
        &mut crate::World,
    ) -> EeCombatSearchOut
    + 'w;

/// `EESearchTarget(unit, area, x, y, scale)`: the best target around (x, y) in the area's regions, scored by an
/// `EEUUTargetSearch` (`walk`: ee_combat's `search_target`); CBST records it.
#[allow(clippy::too_many_arguments)]
pub fn search_target<H: SrHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    area: [i32; 4],
    [x, y]: [i32; 2],
    regions: Option<&crate::combat::regions::EeCombatUnitRegions>,
    stats: EeCombatSearchIn,
    scale: f32,
    walk: &mut Walk<'_>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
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
    let out = walk(&i, regions, &mut s, sim_world);
    let trace = std::mem::take(&mut s.trace);
    if let Some(mut r) = s.record {
        let (source, best) = h.read(|data| (capture_id(data, unit), capture_id(data, out.best)), sim_world);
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
    unit: Option<UnitHandle>,
    x: i32,
    y: i32,
    scale: f32,
    walk: &mut Walk<'_>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let stats = h.list_stats(unit, sim_world);
    walk_list(h, unit, [x, y], scale, stats, walk, sim_world)
}

fn walk_list<H: SrHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    [x, y]: [i32; 2],
    scale: f32,
    stats: EeCombatSearchIn,
    walk: &mut Walk<'_>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    let i = EeCombatSearchIn { x, y, scale, ..stats };
    let mut s = search(h, Kind::AlongList, unit);
    let out = walk(&i, None, &mut s, sim_world);
    let trace = std::mem::take(&mut s.trace);
    if let Some(mut r) = s.record {
        let (source, best) = h.read(|data| (capture_id(data, unit), capture_id(data, out.best)), sim_world);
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
    source: Option<UnitHandle>,
    trace: Option<Vec<(i32, i32)>>,
}

impl<D: SearchData> crate::combat::pursuer::Pursuit for Pursuit<'_, D> {
    fn links(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> [Option<UnitHandle>; 2] {
        self.data.neighbors(unit)
    }
    fn head(&mut self, unit: Option<UnitHandle>) -> bool {
        unit == UnitHandle::from_raw(crate::units::placement::HEAD)
    }
    fn pursuing_tile(&mut self, unit: Option<UnitHandle>) -> Option<(i32, i32)> {
        let complex = self.data.complex(unit);
        (complex.is_some() && self.data.pursuing(complex, self.source, true))
            .then(|| self.data.footprint(self.source, unit))
    }
    fn distance(&mut self, unit: Option<UnitHandle>, distance: i32, _sim_world: &crate::World) {
        if let Some(trace) = &mut self.trace {
            let complex = self.data.complex(unit);
            trace.push((self.data.id(complex), distance));
        }
    }
}

pub fn pursuer_of<H: SrHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> Option<UnitHandle> {
    let (result, record) = h.read(
        |data| {
            let EeCombatSearchIn { unit_x: x, unit_y: y, .. } = data.stats(unit);
            let mut record = data.pursuit_record();
            let mut walk = Pursuit { data, source: unit, trace: record.as_ref().map(|_| Vec::new()) };
            let best = crate::combat::pursuer::pursuer_of(unit, x, y, &mut walk, sim_world);
            let result = best.and_then(|best| walk.data.complex(Some(best)));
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
        },
        sim_world,
    );
    if let Some(record) = record {
        h.commit(&record);
    }
    result
}

/// A melee hit query can resolve a drop through the current goal.
/// Keep that callback outside the candidate read.
enum ScreenCheck {
    NearOld(crate::combat::cg_query::Measurement<6>),
    Melee { unit: Option<UnitHandle>, hp: i32, range: f32 },
}

impl TargetScreen {
    fn prepare(
        self,
        world: &crate::World,
        candidate: Option<UnitHandle>,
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
    unit: Option<UnitHandle>,
}

impl<H: SrHost + ?Sized> TargetHost for NewTarget<'_, H> {
    fn screen(
        &mut self,
        candidate: Option<UnitHandle>,
        area: &EeCombatFindTargetIn,
        sim_world: &mut crate::World,
    ) -> Option<RegionCandidate> {
        let candidate = UnitHandle::opt_u64(candidate);
        self.h.screen_unit(self.screen, UnitHandle::from_u64(candidate), area, sim_world)
    }
    fn eligible(&mut self, t: Option<UnitHandle>, skip_kind: bool, sim_world: &mut crate::World) -> bool {
        let technology = if skip_kind { TechnologyOwner::Skip } else { TechnologyOwner::Observer };
        let has_ignored = self.h.read(
            |data| {
                let c = data.candidate(self.unit, t, technology);
                let check = TargetCheck { enemy: c.enemy && !c.disabled, nature: c.nature, kind_six: c.kind_six };
                let eligible = check.acceptable(|| data.attacked_by(self.unit, t))
                    && data.visible_class(self.unit, t, TargetMode::Retarget).is_some()
                    && data.attackable(self.unit, t);
                eligible.then(|| data.has_ignored(self.unit))
            },
            sim_world,
        );
        // Expiring ignored targets writes to the unit. Release the read first.
        let Some(has_ignored) = has_ignored else { return false };
        !has_ignored || !self.h.ignored(self.unit, t, matches!(self.screen, TargetScreen::Melee { .. }), sim_world)
    }
}

fn target_bounds((x, y): (i32, i32), radius: i32) -> [i32; 4] {
    [x.wrapping_sub(radius), y.wrapping_sub(radius), x.wrapping_add(radius), y.wrapping_add(radius)]
}

/// Retarget the first eligible enemy, then capture the resulting order.
#[allow(clippy::too_many_arguments)]
pub fn find_new_target<H: SrHost + ?Sized>(
    h: &mut H,
    screen: TargetScreen,
    (goal, unit): (Option<GoalId>, Option<UnitHandle>),
    tile: (i32, i32),
    radius: i32,
    skip_kind: bool,
    regions: Option<&crate::combat::regions::EeCombatUnitRegions>,
    sim_world: &mut crate::World,
) -> bool {
    let [left, top, right, bottom] = target_bounds(tile, radius);
    let area = EeCombatFindTargetIn { left, top, right, bottom };
    let mut target = NewTarget { h, screen, unit };
    let units = regions.map(|grid| units_in_area(&area, grid, &mut target, sim_world)).unwrap_or_default();
    let choice = choose_target(&units, skip_kind, &mut target, sim_world);
    if let Some(n) = choice {
        h.retarget(unit, goal, units[n], sim_world);
    }
    if let Some(mut r) = h.begin_record(TAG_CBFT) {
        // Resolve all IDs after retargeting, then release the world before committing.
        h.read(
            |data| {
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
                let chosen = UnitHandle::opt_u64(choice.and_then(|n| units[n]));
                r.i32(capture_id(data, UnitHandle::from_u64(chosen)));
            },
            sim_world,
        );
        h.commit(&r);
    }
    choice.is_some()
}

/// Search scoring can invoke callbacks. Retain only the search rectangle,
/// never a borrowed map or a region list across those callbacks.
struct SearchGrid {
    regions: Option<crate::combat::regions::EeCombatUnitRegions>,
    tick_random: i32,
}

impl SearchGrid {
    fn read(world: &crate::World, area: [i32; 4]) -> Self {
        let (map, physics) = match crate::world::WorldView::from_world(world) {
            Some(view) => (view.map().map(|m| m.as_map()), view.physics()),
            None if world.standalone_physics().is_some() => (world.map(), world.standalone_physics()),
            None => (None, None),
        };
        let regions = map.and_then(|m| m.unit_regions_ref()).filter(|r| r.size() > 0).map(|r| r.search_window(area));
        Self { regions, tick_random: physics.map_or(0, |p| p.mTickRandom) }
    }
    fn regions(&self) -> Option<&crate::combat::regions::EeCombatUnitRegions> {
        self.regions.as_ref()
    }
    fn tick_random(&self) -> i32 {
        self.tick_random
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
            goal: Option<GoalId>,
            unit: Option<UnitHandle>,
            skip_kind: bool,
            sim_world: &mut crate::World,
        ) -> bool {
            let Self { source, tile, radius } = self;
            let mut game = Game { owner, recording: Some(source.recording) };
            find_new_target(&mut game, screen, (goal, unit), tile, radius, skip_kind, source.grid.regions(), sim_world)
        }
    }

    struct Game<'a> {
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        recording: Option<Arc<Recording>>,
    }

    use crate::units::{cu_body, cu_fwd_view, cu_small, cu_world, host_fwd, rec, uck_dispatch, uu_body};
    impl SearchData for crate::units::uu_cases::View<'_> {
        fn tile(&self, t: Option<UnitHandle>) -> (i32, i32) {
            rec::unit_in(self.0, t).map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY))
        }
        fn position(&self, t: Option<UnitHandle>) -> (f32, f32) {
            let (_, u) = rec::UnitKey::ComplexOf(UnitHandle::opt_u64(t))
                .resolve(self.0)
                .expect("a candidate with a complex unit");
            let p = &u.physical_model.location;
            (p.x(), p.y())
        }
        fn target(&self, t: Option<UnitHandle>) -> EeCombatSearchTarget {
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
        fn nature(&self, t: Option<UnitHandle>) -> bool {
            crate::world::UnitView::from_world_handle(self.0, t)
                .and_then(|u| u.player_in(self.0))
                .expect("an owner")
                .id()
                == 0
        }
        fn wall(&self, t: Option<UnitHandle>) -> bool {
            let class = rec::unit_and_class_in(self.0, t).and_then(|(_, class)| class).expect("a candidate's class");
            class.fields.mIsWall && !class.fields.mIsTower
        }
        fn candidate(
            &mut self,
            unit: Option<UnitHandle>,
            t: Option<UnitHandle>,
            technology: TechnologyOwner,
        ) -> Candidate {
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
                        .read(w, crate::ids::PlayerHandle::from_u64(player))
                        .and_then(|node| w.tech().node_data(node))
                        .is_some_and(|data| data.fields.mKind == 6)
            });
            Candidate { kind_six, ..candidate(w, observer, Some(target)) }
        }
        fn attacked_by(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>) -> bool {
            crate::combat::leaves::is_attacked_by(self.0, unit, t)
        }
        fn visible_class(
            &mut self,
            unit: Option<UnitHandle>,
            t: Option<UnitHandle>,
            mode: TargetMode,
        ) -> Option<UnitClassHandle> {
            // Along the sorted list the class and health belong to the part, while
            // foundation and visibility tests use its complex unit.
            let w = self.0;
            let (target, class) = rec::unit_and_class_in(w, t)?;
            let class = class?;
            let input = crate::units::uh_body::targetable_input(
                w,
                UnitHandle::opt_u64(unit),
                crate::world::ClassView::from_class(class),
            );
            if !crate::combat::leaves::can_target_class(&input) {
                return None;
            }
            let complex = if mode == TargetMode::List {
                rec::complex_handle_in(w, UnitHandle::opt_u64(t))
            } else {
                UnitHandle::opt_u64(t)
            };
            if (complex != 0 && cu_fwd_view::is_foundation_in(w, UnitHandle::from_u64(complex)))
                || (mode == TargetMode::List && target.unit.mHitPoints <= 0)
            {
                return None;
            }
            let player = rec::player_handle_in(w, rec::unit_in(w, unit).and_then(|u| u.rts.mPlayer));
            let class = class.as_handle();
            (crate::combat::leaves::seen_by_in(
                w,
                UnitHandle::from_u64(complex),
                Some(crate::ids::PlayerHandle::from_u64(player)),
                true,
            ) && (mode == TargetMode::Region || !uck_dispatch::part_left_out_in(w, Some(class), complex)))
            .then_some(class)
        }
        fn stats(&self, unit: Option<UnitHandle>) -> EeCombatSearchIn {
            rec::unit_and_class_in(self.0, unit)
                .map_or_else(|| search_defaults(self.0), |(source, class)| search_stats(self.0, source, class))
        }
        fn pursuit_record(&self) -> Option<Record> {
            let recording = &self.0.shared.recording;
            recording.active().then(|| Record::for_recording(TAG_CBPU, recording.clone()))
        }
        fn neighbors(&mut self, unit: Option<UnitHandle>) -> [Option<UnitHandle>; 2] {
            neighbors(self.0.units(), unit)
        }
        fn footprint(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> (i32, i32) {
            let (_, x, y) = crate::units::eu_body::game::nearest_tile_in(
                self.0,
                (UnitHandle::opt_u64(unit), UnitHandle::opt_u64(target)),
            );
            (x as i32, y as i32)
        }
        fn pursuing(&mut self, t: Option<UnitHandle>, unit: Option<UnitHandle>, include_gather: bool) -> bool {
            host_fwd::pursuing_in(self.0, UnitHandle::opt_u64(t), UnitHandle::opt_u64(unit), include_gather)
        }
        fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
            UnitHandle::from_u64(rec::complex_handle_in(self.0, UnitHandle::opt_u64(unit)))
        }
        fn id(&mut self, unit: Option<UnitHandle>) -> i32 {
            rec::unit_in(self.0, unit).map_or(0, |u| u.rts.mUnitID as i32)
        }
        fn class(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
            rec::unit_class_handle_in(self.0, unit)
        }
        fn priest(&mut self, class: Option<UnitClassHandle>) -> bool {
            self.0.unit_classes().by_handle(class).is_some_and(|c| c.fields.is_priest())
        }
        fn can_attack_class(&mut self, unit: Option<UnitHandle>, class: Option<UnitClassHandle>) -> bool {
            crate::units::uh_body::attack_class(self.0, UnitHandle::opt_u64(unit), class)
        }
        fn has_ignored(&mut self, unit: Option<UnitHandle>) -> bool {
            rec::unit_in(self.0, unit).is_some_and(|u| !u.complex.mIgnoredTargets.is_empty())
        }
    }

    impl SrHost for Game<'_> {
        type Data<'w> = crate::units::uu_cases::View<'w>;
        fn read<R>(&mut self, f: impl FnOnce(&mut Self::Data<'_>) -> R, sim_world: &crate::World) -> R {
            crate::units::uu_cases::read_records_in(self.owner, f, sim_world)
        }

        fn list_stats(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeCombatSearchIn {
            let (stats, recording) = self.read(|data| (data.stats(unit), data.0.shared.recording.clone()), sim_world);
            self.recording = Some(recording);
            stats
        }
        fn region_part_allowed(
            &mut self,
            unit: Option<UnitHandle>,
            (t, class): (Option<UnitHandle>, UnitClassHandle),
            sim_world: &mut crate::World,
        ) -> bool {
            // Flight reachability may change the gate before the part test.
            !cu_world::is_on_other_continent_than(&mut cu_body::game::Game::for_owner(self.owner), unit, t, sim_world)
                && self.read(
                    |data| !uck_dispatch::part_left_out_in(data.0, Some(class), UnitHandle::opt_u64(t)),
                    sim_world,
                )
        }
        fn can_convert(
            &mut self,
            unit: Option<UnitHandle>,
            t: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> bool {
            uu_body::game::can_priest_convert(self.owner, unit, t, sim_world)
        }
        fn ignored(
            &mut self,
            unit: Option<UnitHandle>,
            t: Option<UnitHandle>,
            check_location: bool,
            sim_world: &mut crate::World,
        ) -> bool {
            cu_small::is_target_ignored(
                &mut cu_body::game::Game::for_owner(self.owner),
                unit,
                t,
                check_location,
                sim_world,
            )
        }
        fn ignore(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, sim_world: &mut crate::World) {
            cu_small::ignore_target(&mut cu_body::game::Game::for_owner(self.owner), unit, t, sim_world)
        }
        fn retarget(
            &mut self,
            unit: Option<UnitHandle>,
            goal: Option<GoalId>,
            t: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) {
            uu_body::retarget_attack(&mut uu_body::game::Game::for_owner(self.owner), unit, goal, t, sim_world)
        }
        fn distance_squared(
            &mut self,
            unit: Option<UnitHandle>,
            t: Option<UnitHandle>,
            x: f32,
            y: f32,
            sim_world: &mut crate::World,
        ) -> f32 {
            crate::combat::cg_query::hit_distance_squared_for(self.owner, unit, t, (x, y), sim_world)
        }
        fn attack_factor(&mut self, unit: Option<UnitHandle>, t: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
            crate::combat::captured::attack_factor_for(self.owner, unit, t, None, sim_world)
        }
        fn line_blocked(
            &mut self,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            line: &mut EeUnitsSrLine,
            sim_world: &crate::World,
        ) -> bool {
            let (blocked, blocker, x, y) =
                crate::units::uu_line::game::line_blocked_with_blocker(self.owner, unit, target, sim_world);
            if let Some(blocker) = blocker {
                line.blocker = blocker;
            }
            line.x = x;
            line.y = y;
            blocked
        }
        fn reachable(
            &mut self,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            tile: &mut [i32; 2],
            sim_world: &mut crate::World,
        ) -> bool {
            let [tx, ty] = tile;
            crate::combat::cg_query::is_attack_reachable_for(self.owner, unit, target, (tx, ty), sim_world)
        }
        fn screen_unit(
            &mut self,
            screen: TargetScreen,
            candidate: Option<UnitHandle>,
            area: &EeCombatFindTargetIn,
            sim_world: &mut crate::World,
        ) -> Option<RegionCandidate> {
            let (entry, check) = self.read(|data| screen.prepare(data.0, candidate, area), sim_world)?;
            let recording = self.recording.as_deref()?;
            let accepted = match check {
                ScreenCheck::NearOld(measurement) => measurement.finish(recording.active().then_some(recording)),
                ScreenCheck::Melee { unit, hp, range } => crate::combat::screen::ee_units_melee_screen(
                    self.owner, recording, unit, candidate, hp, range, sim_world,
                ),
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
        pub(in crate::units) fn run(
            self,
            owner: &dyn crate::world::game_hooks::GameWorld,
            unit: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            match self {
                Self::List { tile, recording, stats } => {
                    let mut game = Game { owner, recording: Some(recording) };
                    walk_list(
                        &mut game,
                        unit,
                        tile,
                        1.,
                        stats,
                        &mut |i, _r, calls, sim_world| {
                            crate::combat::search::search_along_list(
                                i,
                                unit,
                                &mut SearchWorld { unit_regions: None, calls },
                                sim_world,
                            )
                        },
                        sim_world,
                    )
                }
                Self::Regions { tile, area, scale, source, stats } => {
                    let regions = source.grid.regions();
                    let mut game = Game { owner, recording: Some(source.recording) };
                    search_target(
                        &mut game,
                        unit,
                        area,
                        tile,
                        regions,
                        stats,
                        scale,
                        &mut |i, table, calls, sim_world| {
                            let Some(table) = table else { return EeCombatSearchOut::default() };
                            crate::combat::search::search_target(
                                i,
                                &mut SearchWorld { unit_regions: Some(table), calls },
                                sim_world,
                            )
                        },
                        sim_world,
                    )
                }
            }
        }
    }

    pub fn search_along_list_in(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        [x, y]: [i32; 2],
        scale: f32,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let mut game = Game { owner, recording: None };
        search_along_list(
            &mut game,
            unit,
            x,
            y,
            scale,
            &mut |i, _r, calls, sim_world| {
                crate::combat::search::search_along_list(
                    i,
                    unit,
                    &mut SearchWorld { unit_regions: None, calls },
                    sim_world,
                )
            },
            sim_world,
        )
    }

    pub fn pursuer_of_in(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<UnitHandle> {
        let mut game = Game { owner, recording: None };
        pursuer_of(&mut game, unit, sim_world)
    }
}

#[cfg(test)]
#[path = "uu_search_tests.rs"]
mod tests;
