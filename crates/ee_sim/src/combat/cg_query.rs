//! The combat queries' C++ entry points (EECombatGoals.cpp's `EECombatWorld`,
//! `EECombatAttackPosition`, `EECombatFindDropLocation`, `EECombatHitDistanceSquared`, `EECombatIsSeenBy`,
//! `EECombatIsInReach`, `EECombatIsStillReachable`, `EECombatIsGateClosed`,
//! `EECombatHealInRange`, `EECombatIsEnemyWithinRange`): each built the call's query context and host and called
//! ee_combat's function over it. The context and host are now Rust's (cg_context.rs, units round 21: one per call,
//! the unit, goal and class of the call, the host handed to a Rust body); the tile, point and amount marshalling and
//! the host-read captures (CBQR) of IsStillReachable and IsGateClosed are here.
//! Nested hosts inherit a copy of their caller's capture scope.

// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

#[cfg(test)]
use crate::combat::damage::EeCombatDamageCall;
#[cfg(test)]
use crate::game_ids::EEDamageForm;
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::{EEUnitCategory, EEUnitGoalKind};

/// A query call's context: the call's unit, goal and class, Attacked's goal and its helper's clone,
/// ApplyHit's unit effect, Attacked's reach tile, FireShot's drop point, Attacked's units near, and
/// EEIsSeenBy's footprint tiles.
#[derive(Clone, Debug, Default)]
pub struct QueryContext {
    #[cfg(test)]
    pub(crate) fixture: Option<Box<crate::combat::world::tests::World>>,
    pub unit: Option<UnitHandle>,
    pub goal: Option<GoalId>,
}

/// Each record family suppresses only its own descendants. A shot update
/// can start an action and both may issue a query, each producing one record.
/// The caller keeps its own scope, including across early returns.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CaptureScope {
    pub(crate) query: bool,
    pub(crate) action: bool,
    pub(crate) update: bool,
}

impl CaptureScope {
    #[cfg(test)]
    pub(crate) fn in_query(self) -> Self {
        Self { query: true, ..self }
    }

    /// Return the scope for callbacks and whether this step owns a CBSO record.
    pub(crate) fn shot(mut self, update: bool) -> (Self, bool) {
        let active = if update { &mut self.update } else { &mut self.action };
        let outer = !*active;
        *active = true;
        (self, outer)
    }
}

// ---- the TEST ONLY capture records' functions. A record holds the number, and the recorded digests hold the records.

/// CBQR: one call of a read behind the hosts, its outcome: the function, the unit's and target's ids (0 without
/// one), the result and what the call left behind. A read made inside another captured read records nothing.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostRead {
    /// FindImpactUnit: extra 0 the unit hit's id, 1 the owner's is_firing_high
    ImpactUnit = 1,
    /// IsStillReachable: extra 0 mPathAttempts, 1 the ignored targets' count
    StillReachable = 2,
    GateClosed = 3,
    /// EEIsEnemyWithinRange: extra 0 target_search_timer
    EnemyInRange = 4,
    /// IsInReach: extra 0 weapon_tag_point before, 1 after
    InReach = 5,
    /// FacesPoint: extra 0, 1 the point's x, y bits, 2 inUseTolerance
    FacesPoint = 6,
    /// FacesTarget: extra 2 inUseTolerance
    FacesTarget = 7,
}

/// CBSO: the outcome of a shot's ActionChanged or Update or of the heal goal's Work (only the outermost call of
/// each kind)
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotRecord {
    ProjectileAction = 1,
    MissileAction = 2,
    ProjectileUpdate = 3,
    MissileUpdate = 4,
    TorpedoUpdate = 5,
    HealWork = 6,
}

/// CBXR: one call of the eighth round's reads (every call records).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtraRead {
    /// IsTargetIgnored: extra 0 inCheckLocation, 1 the list's size after, 2 its hash
    IsIgnored = 1,
    /// IgnoreTarget: extra 1 the list's size after, 2 its hash
    Ignore = 2,
    CanReachUnit = 3,
    /// EEIsAttackReachable: extra 0, 1 the tile's x, y after
    AttackReachable = 4,
    /// IsOnTileBorderingTarget
    Bordering = 5,
}

/// CBXA: the outcome of FireShot, Attacked, ApplyHit and ApplyAreaDamage at each call's end
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionRecord {
    FireShot = 1,
    /// inBefore: the last attacker's id before
    Attacked = 2,
    ApplyHit = 3,
    /// inBefore: the victims' FNV-1a 32 (id, hit points, resource amount)
    AreaDamage = 4,
}

/// A captured read, with the record it goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturedRead {
    /// CBQR
    Host(HostRead),
    /// CBXR
    Extra(ExtraRead),
}

/// Combat decisions and the reads recorded alongside them.
pub trait Queries {
    #[cfg(test)]
    fn attack_reachable(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> (bool, Option<(i32, i32)>);
    #[cfg(test)]
    fn compute_damage(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        call: &mut EeCombatDamageCall,
    ) -> bool;
    fn find_drop_location(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: &mut [f32; 3],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn hit_distance_squared(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        x: f32,
        y: f32,
        sim_world: &mut crate::World,
    ) -> f32;
    fn is_seen_by(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<Option<PlayerHandle>>,
        explored: bool,
        sim_world: &crate::World,
    ) -> bool;
    /// `ee_combat_still_reachable` over a host of `unit` and `goal`; then the unit's `ignored_targets.size()`
    #[cfg(test)]
    fn still_reachable(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>) -> (bool, u32);
    /// the attack goal's `GetAttackTarget()`
    #[cfg(test)]
    fn attack_target(&mut self, goal: Option<GoalId>) -> Option<UnitHandle>;
    /// the goal's `mPathAttempts`
    #[cfg(test)]
    fn path_attempts(&mut self, goal: Option<GoalId>) -> u32;
    /// `EECombatCaptureHostRead(func, unit, target, result, extra0, extra1)` (`which` 0) or `EECombatCaptureXRead`
    /// (1)
    #[cfg(test)]
    fn capture_read(
        &mut self,
        read: CapturedRead,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        result: bool,
        extra: [u32; 2],
    );
}

/// What `EECombatFacesPoint` reads of the class, the unit and the C++.
pub trait Facing {
    /// the class's `firing_arc`, `facing_offset`, `fires_broadside`
    fn class_arc(&mut self, class: Option<UnitClassHandle>) -> (f32, f32, bool);
    /// the unit's location (`mMatrix` rows) and whether it makes a special attack with its main gun
    fn unit_facts(&mut self, unit: Option<UnitHandle>) -> ([[f32; 4]; 4], bool);
    fn model_parts(&mut self, unit: Option<UnitHandle>) -> i32;
    fn stats_scale(&mut self, unit: Option<UnitHandle>) -> f32;
    fn turret(&mut self, unit: Option<UnitHandle>, index: i32) -> crate::combat::reads::EeCombatTurret;
}

/// `EECombatFacesPoint(class, unit, location, useTolerance)`: ee_combat's facing test over the class's arc, the
/// unit's location and turrets (the scale read only with turrets).
pub fn faces_point<F: Facing + ?Sized>(
    f: &mut F,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    x: f32,
    y: f32,
    use_tolerance: bool,
) -> bool {
    let (location, main_gun) = f.unit_facts(unit);
    let (firing_arc, facing_offset, broadside) = f.class_arc(class);
    let mut i = crate::combat::reads::EeCombatFacingIn {
        location: [0.0; 16],
        point: [x, y],
        use_tolerance: i32::from(use_tolerance),
        firing_arc,
        facing_offset,
        fires_broadside: i32::from(broadside),
        main_gun,
        turrets: 0,
        scale: 0.0,
    };
    for (r, row) in location.iter().enumerate() {
        i.location[r * 4..r * 4 + 4].copy_from_slice(row);
    }
    i.turrets = f.model_parts(unit);
    if i.turrets > 0 {
        i.scale = f.stats_scale(unit);
    }
    crate::combat::reads::faces_point(&i, |index| f.turret(unit, index))
}

/// `EECombatShotTarget(unit)`: the attack goal's target (none without an attack-unit goal).
pub(crate) fn shot_target_in(world: &crate::World, unit: Option<UnitHandle>) -> Option<UnitHandle> {
    let goal = world.units().get_by_handle(unit)?.complex.goal_state?;
    if world.goals().get(goal)?.kind != EEUnitGoalKind::kGoalAttackUnit {
        return None;
    }
    super::goal_objects::GoalRecord::in_world(world, goal).attack().target
}

/// An answer and the words of its record, which are written only while recording.
pub(crate) struct Measurement<const WORDS: usize> {
    accepted: bool,
    tag: u32,
    words: [u32; WORDS],
}

impl<const WORDS: usize> Measurement<WORDS> {
    pub(crate) fn finish(self, recording: Option<&crate::app::capture::Recording>) -> bool {
        if let Some(rec) = recording {
            rec.commit(self.tag, &self.words.map(u32::to_le_bytes).concat());
        }
        self.accepted
    }
}

fn distance_squared(world: &crate::World, pair: [Option<UnitHandle>; 2]) -> f32 {
    let [from, to] = pair.map(|unit| {
        crate::world::UnitView::from_world_handle(world, unit)
            .and_then(|view| view.complex_unit_in(world))
            .expect("live units")
    });
    crate::units::unit_geom::distance_squared_to(&from, &to)
}

/// "CBRW", "CBRT"
const CBRW: u32 = u32::from_le_bytes(*b"CBRW");
const CBRT: u32 = u32::from_le_bytes(*b"CBRT");
/// `kUnitTypeRoboticFarm` (ee/EEUnitClassIDs.h)
const UNIT_TYPE_ROBOTIC_FARM: u32 = ee_data::known::unit::B_ROBOTIC_FARM as u32;

/// The reach record and the result (`EECombatCapture`'s payload).
fn reach_words(i: &crate::combat::EeCombatReachIn, out: i32) -> [u32; 7] {
    [
        i.distance_squared.to_bits(),
        i.radius.to_bits(),
        i.other_radius.to_bits(),
        i.scale.to_bits(),
        i.flag_a as u32,
        i.flag_b as u32,
        out as u32,
    ]
}

/// Gathering receives the caller's distance. Work reach computes it from
/// the same arena that supplied both classes.
fn reach_in(
    world: &crate::World,
    source: &crate::world::Unit,
    pair: [Option<UnitHandle>; 2],
    gather_distance: Option<f32>,
) -> Measurement<7> {
    let [unit, target] = [source, world.units().get_by_handle(pair[1]).expect("a live unit")]
        .map(|unit| &unit.unit.unit_class.and_then(|id| world.class(id)).expect("a unit's class").fields);
    let mut input = crate::combat::EeCombatReachIn {
        radius: unit.inner_collision_sphere,
        other_radius: target.inner_collision_sphere,
        ..Default::default()
    };
    let (tag, result) = if let Some(distance) = gather_distance {
        input.distance_squared = distance;
        input.flag_a = i32::from(target.is_tree);
        input.flag_b = i32::from(unit.category == EEUnitCategory::kUnitCategoryNavalCitizen);
        (CBRT, crate::combat::gather_reach(&input))
    } else {
        input.distance_squared = distance_squared(world, pair);
        input.flag_a = i32::from(target.is_wall);
        input.flag_b = i32::from(target.unit_type == UNIT_TYPE_ROBOTIC_FARM);
        (CBRW, crate::combat::work_reach(&input))
    };
    Measurement { accepted: result != 0, tag, words: reach_words(&input, result) }
}

/// "CBFS", as `EE_COMBAT_TAG` builds it (the first letter in the low byte)
const CBFS: u32 = u32::from_le_bytes(*b"CBFS");

/// `EEFOFindNewTargetNearOldTarget::Virtual04/08` (EENearOldScreen): ee_combat's screen of a living candidate
/// within `range` (squared) of the old target, its CBFS record (the screen record, the result).
pub(crate) fn near_old_in(
    world: &crate::World,
    source: &crate::world::Unit,
    pair: [Option<UnitHandle>; 2],
    range: f32,
) -> Measurement<6> {
    let hit_points = source.unit.hit_points;
    let (accepted, read) = crate::combat::screen::screen_accepts(hit_points, range, || distance_squared(world, pair));
    let words = [
        crate::combat::screen::ScreenKind::NearOldTarget as u32,
        hit_points as u32,
        range.to_bits(),
        u32::from(read.is_some()),
        read.unwrap_or(0.0).to_bits(),
        u32::from(accepted),
    ];
    Measurement { accepted, tag: CBFS, words }
}

#[cfg(test)]
/// `EECombatComputeDamage`: the amount written only when the call answers true.
#[allow(clippy::too_many_arguments)]
pub fn compute_damage<Q: Queries + ?Sized>(
    q: &mut Q,
    form: EEDamageForm,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    attack: f32,
    ammo: i32,
    weapon: i32,
    friendly_factor: f32,
    out_amount: &mut i32,
) -> bool {
    let mut call =
        EeCombatDamageCall { form, attack, ammo: ammo as i32, weapon: weapon as i32, friendly_factor, amount: 0 };
    if !q.compute_damage(unit, target, class, &mut call) {
        return false;
    }
    *out_amount = call.amount as i32;
    true
}

/// `EECombatIsStillReachable`: its CBQR record (the target before, the goal's path attempts and the ignored
/// targets' count after) when the outermost host read.
#[cfg(test)]
pub(crate) fn still_reachable<Q: Queries + ?Sized>(
    scope: CaptureScope,
    q: &mut Q,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
) -> bool {
    let target = q.attack_target(goal);
    let (reachable, ignored) = q.still_reachable(unit, goal);
    if !scope.query {
        let attempts = q.path_attempts(goal);
        q.capture_read(CapturedRead::Host(HostRead::StillReachable), unit, target, reachable, [attempts, ignored]);
    }
    reachable
}

/// `EEIsAttackReachable(unit, target, outTile)` (EEFOFindNewTargetNearOldTarget.cpp): the world's attack-reachable
/// test from the tile and into it, its CBXR record (the tile after).
#[cfg(test)]
pub fn is_attack_reachable<Q: Queries + ?Sized>(
    q: &mut Q,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    x: &mut i32,
    y: &mut i32,
) -> bool {
    let (reachable, tile) = q.attack_reachable(unit, target);
    let [x, y, _] = super::world::AttackRoute { target, reachable, tile }.write_tile(x, y);
    q.capture_read(CapturedRead::Extra(ExtraRead::AttackReachable), unit, target, reachable, [x, y]);
    reachable
}

/// Resolve both classes, the current model and its angles together. Access
/// independently locked graphic parts only after releasing the unit arena.
#[cfg(not(test))]
pub(crate) struct Aim {
    source: (Option<UnitClassHandle>, Option<UnitHandle>),
    xy: [f32; 2],
    sample: Option<crate::combat::capture_units::game::ReadSample>,
    arc: (f32, f32, bool),
    facts: ([[f32; 4]; 4], bool),
    model: crate::units::host_fwd::UnitModel,
    scale: f32,
    angles: Vec<f32>,
}

/// Keep the simple-unit tile centre distinct from the corner used by distance tests.
fn aim_target(world: &crate::World, target: Option<UnitHandle>) -> [f32; 2] {
    let row = world.units().get_by_handle(target);
    if let Some(complex) = row.and_then(|u| u.unit.complex_unit).and_then(|id| world.units().get(id)) {
        return crate::units::unit_geom::physical_xy(Some(complex));
    }
    row.map_or([0.5; 2], |u| [u.rts.tile_x as f32 + 0.5, u.rts.tile_y as f32 + 0.5])
}

#[cfg(not(test))]
pub(crate) enum AimAt {
    Target(Option<UnitHandle>),
    Point([f32; 2]),
}

#[cfg(not(test))]
impl Aim {
    pub(crate) fn read(
        w: &crate::World,
        source: (Option<UnitClassHandle>, Option<UnitHandle>),
        u: &crate::world::Unit,
        at: AimAt,
    ) -> Self {
        use crate::combat::capture_units::game::{ReadCapture, ReadSample};
        let (class, _) = source;
        let own = &u.unit.unit_class.and_then(|id| w.class(id)).expect("a unit's class").fields;
        let main_gun = u.complex.is_special_attack && own.has_role(ee_data::unit_roles::Role::SpecialAttackMainGun);
        let c = &w.unit_classes().by_handle(class).expect("a live class").fields;
        let (xy, func, target, extra) = match at {
            AimAt::Target(target) => (aim_target(w, target), HostRead::FacesTarget, target, [0, 0, 0]),
            AimAt::Point([x, y]) => ([x, y], HostRead::FacesPoint, None, [x.to_bits(), y.to_bits(), 0]),
        };
        let sample = ReadSample::read(w, u.rts.unit_id, || ReadCapture {
            read: CapturedRead::Host(func),
            target,
            result: 0,
            extra,
        });
        Self {
            source,
            xy,
            sample,
            arc: (c.firing_arc, c.facing_offset, c.fires_broadside),
            facts: (u.physical_model.location.m, main_gun),
            model: crate::units::host_fwd::UnitModel::linked(w, Some(u)),
            scale: w.upgrade(u.unit.stats).map_or(0., |s| s.fields.scale),
            angles: u.complex.turret_angles.clone(),
        }
    }
}

#[cfg(not(test))]
impl Facing for Aim {
    fn class_arc(&mut self, _: Option<UnitClassHandle>) -> (f32, f32, bool) {
        self.arc
    }
    fn unit_facts(&mut self, _: Option<UnitHandle>) -> ([[f32; 4]; 4], bool) {
        self.facts
    }
    fn model_parts(&mut self, _: Option<UnitHandle>) -> i32 {
        self.model.graphics.turret_count(self.model.handle) as i32
    }
    fn stats_scale(&mut self, _: Option<UnitHandle>) -> f32 {
        self.scale
    }
    fn turret(&mut self, _: Option<UnitHandle>, index: i32) -> crate::combat::reads::EeCombatTurret {
        let mut out = crate::combat::reads::EeCombatTurret::default();
        if let Some(part) = self.model.graphics.turret(self.model.handle, index as usize) {
            out.position = part.position;
            out.transformation.copy_from_slice(part.transform.as_flattened());
        }
        out.angle = self.angles[index as usize];
        out
    }
}

// Rust entry points of other modules called by their C names (their modules are private).
/// cbindgen:ignore
#[cfg(not(test))]
pub(crate) mod rust_calls {}

#[cfg(not(test))]
impl Aim {
    pub(crate) fn faces(mut self, tolerance: bool) -> bool {
        let (class, unit) = self.source;
        let [x, y] = self.xy;
        let faces = faces_point(&mut self, class, unit, x, y, tolerance);
        if let Some(sample) = self.sample {
            sample.finish(faces, tolerance);
        }
        faces
    }
}

/// cbindgen:ignore
#[cfg(not(test))]
mod game {
    use super::*;
    use crate::combat::cg_context::with_context_for as with;
    use crate::world::game_hooks::GameWorld;

    pub struct Game<'a> {
        world: &'a dyn GameWorld,
    }

    impl<'a> Game<'a> {
        pub(super) fn for_owner(world: &'a dyn GameWorld) -> Self {
            Self { world }
        }
    }

    impl Queries for Game<'_> {
        fn find_drop_location(
            &mut self,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            point: &mut [f32; 3],
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            with(self.world, (unit, None), None, |h| {
                crate::combat::leaves::host_find_drop_location(unit, target, h, point, sim_world)
            })
        }
        fn hit_distance_squared(
            &mut self,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            x: f32,
            y: f32,
            sim_world: &mut crate::World,
        ) -> f32 {
            with(self.world, (unit, None), None, |h| {
                crate::combat::leaves::host_hit_distance_squared(unit, target, x, y, h, sim_world)
            })
        }
        fn is_seen_by(
            &mut self,
            unit: Option<UnitHandle>,
            player: Option<Option<PlayerHandle>>,
            explored: bool,
            sim_world: &crate::World,
        ) -> bool {
            with(self.world, (None, None), None, |h| {
                crate::combat::leaves::host_is_seen_by(unit, player, explored, h, sim_world)
            })
        }
    }
}

// Internal entry points (each the query's whole body over `game::Game`).

#[cfg(not(test))]
pub fn find_drop_location_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    point: &mut [f32; 3],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    game::Game::for_owner(owner).find_drop_location(unit, target, point, sim_world)
}

#[cfg(not(test))]
pub(crate) fn hit_distance_squared_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    (x, y): (f32, f32),
    sim_world: &mut crate::World,
) -> f32 {
    game::Game::for_owner(owner).hit_distance_squared(unit, target, x, y, sim_world)
}

#[cfg(not(test))]
pub fn is_seen_by_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    explored: bool,
    sim_world: &crate::World,
) -> bool {
    game::Game::for_owner(owner).is_seen_by(unit, Some(player), explored, sim_world)
}

#[cfg(not(test))]
pub(crate) fn seen_by_current(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    game::Game::for_owner(owner).is_seen_by(unit, None, true, sim_world)
}

/// `EECombatIsInReach(unit, target)`
#[cfg(not(test))]
pub(crate) fn cgq_in_reach(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    scope: CaptureScope,
    sim_world: &mut crate::World,
) -> bool {
    super::cg_context::with_stored_query_for(owner, unit, None, |h| {
        let weapon = h.read_records(|w| super::reads::WeaponReach::read(w, unit, target), sim_world);
        weapon.resolve(h, unit, target, scope, sim_world)
    })
}

/// A path search can change the target's complex unit, the attacker's
/// ignore list and the goal counters. Keep the original target for CBQR.
#[derive(Clone, Copy)]
pub(super) struct ReachCheck {
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    target: Option<UnitHandle>,
    melee: bool,
}

impl ReachCheck {
    pub(super) fn read(
        record: super::goal_objects::GoalRecord<'_>,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
    ) -> Self {
        let melee = super::store::unit_of_in(record.world, unit).is_some_and(|r| r.melee);
        Self { unit, goal, target: record.attack().target, melee }
    }
}

impl crate::units::goal_obj::GoalMutation for (ReachCheck, Option<super::world::AttackRoute>) {
    type Pending = bool;
    fn prepare_in(self, w: &mut crate::World) -> bool {
        let (check, route) = self;
        let ReachCheck { unit, goal, target, .. } = check;
        #[cfg(not(test))]
        let record = |w: &crate::World, read, target, result: bool, extra| {
            use super::capture_units::game::{ReadCapture, ReadSample};
            let id = w.units().get_by_handle(unit).map_or(0, |u| u.rts.unit_id);
            if let Some(sample) =
                ReadSample::read(w, id, || ReadCapture { read, target, result: i32::from(result), extra })
            {
                sample.commit();
            }
        };
        #[cfg(not(test))]
        if let Some(path) = &route {
            let (destination, extra) = path.capture_from_zero();
            record(w, CapturedRead::Extra(ExtraRead::AttackReachable), destination, path.reachable, extra);
        }
        let attempts = super::goal_objects::GoalRecord::in_world(w, goal).attempts as u32;
        let reachable = route.is_some_and(|path| path.reachable) && attempts <= 25;
        if !reachable {
            let complex =
                super::reads::stored_complex(w, target).unwrap_or_else(|| crate::units::rec::complex_of(w, target));
            if complex.is_some() && !super::world::is_target_ignored(w, unit, complex, true) {
                super::world::ignore_target(w, unit, complex);
            }
        }
        #[cfg(not(test))]
        {
            let ignored = w.units().get_by_handle(unit).map_or(0, |u| u.complex.ignored_targets.len() as u32);
            record(w, CapturedRead::Host(HostRead::StillReachable), target, reachable, [attempts, ignored, 0]);
        }
        reachable
    }
}

/// Direct checks stop at continent reachability. A candidate also
/// returns an in/out tile. Goal checks additionally enforce the attempt
/// budget and remember unreachable targets.
#[cfg(not(test))]
pub(super) enum ReachRequest<'a> {
    Direct,
    Candidate(&'a mut i32, &'a mut i32),
    Goal(ReachCheck),
}

#[cfg(not(test))]
impl ReachRequest<'_> {
    fn run(
        mut self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        use std::ops::ControlFlow::{Break, Continue};
        let mut completed = None;
        loop {
            let result = owner.update_in(sim_world, |world| self.advance(world, [unit, target], completed.take()));
            match result {
                Break(reachable) => return reachable,
                Continue(search) => completed = Some(search.run(owner, sim_world)),
            }
        }
    }
    /// A helper scan can decide the candidate and record its tile without
    /// leaving the scan. A completed path resumes here with a fresh unit.
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        [unit, target]: [Option<UnitHandle>; 2],
        completed: Option<super::world::AttackRoute>,
    ) -> std::ops::ControlFlow<bool, super::world::AttackSearch> {
        use super::capture_units::game::{ReadCapture, ReadSample};
        use crate::units::goal_obj::GoalMutation;
        use std::ops::ControlFlow::{Break, Continue};
        let id = world.units().get_by_handle(unit).map_or(0, |u| u.rts.unit_id);
        let record = |world: &crate::World, func, result: bool, extra| {
            if let Some(sample) = ReadSample::read(world, id, || ReadCapture {
                read: CapturedRead::Extra(func),
                target,
                result: i32::from(result),
                extra,
            }) {
                sample.commit();
            }
        };
        let route = if let Some(route) = completed {
            route
        } else {
            if matches!(self, Self::Direct | Self::Goal(ReachCheck { melee: true, .. })) {
                let direct = super::world::can_reach_unit_in(world, unit, target);
                record(world, ExtraRead::CanReachUnit, direct, [0; 3]);
                if let Self::Goal(check) = self {
                    if !direct {
                        return Break((*check, None).prepare_in(world));
                    }
                } else {
                    return Break(direct);
                }
            }
            let destination = if matches!(self, Self::Goal(_)) {
                super::reads::stored_complex(world, target)
                    .unwrap_or_else(|| crate::units::rec::complex_of(world, target))
            } else {
                target
            };
            match super::world::AttackRoute::prepare(world, unit, destination) {
                Break(route) => route,
                Continue(search) => return Continue(search),
            }
        };
        match self {
            Self::Goal(check) => Break((*check, Some(route)).prepare_in(world)),
            Self::Candidate(x, y) => {
                record(world, ExtraRead::AttackReachable, route.reachable, route.write_tile(x, y));
                Break(route.reachable)
            }
            Self::Direct => unreachable!(),
        }
    }
}

#[cfg(not(test))]
impl ReachCheck {
    pub(super) fn resolve(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> bool {
        ReachRequest::Goal(self).run(owner, self.unit, self.target, sim_world)
    }
}

#[cfg(not(test))]
pub(crate) fn can_reach_unit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    ReachRequest::Direct.run(owner, unit, target, sim_world)
}

#[cfg(not(test))]
pub(crate) fn enemy_within_range_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    crate::units::rec::with_world_unit_in(
        owner,
        unit,
        |world, _, source| super::reads::search_enemies(world, source),
        sim_world,
    )
    .expect("a live unit")
}

#[cfg(not(test))]
pub(crate) fn is_attack_reachable_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    (x, y): (&mut i32, &mut i32),
    sim_world: &mut crate::World,
) -> bool {
    ReachRequest::Candidate(x, y).run(owner, unit, target, sim_world)
}

/// Record work reach before the caller asks for surrounding tiles.
pub(crate) fn cgq_in_work_reach(world: &crate::World, unit: Option<UnitHandle>, target: Option<UnitHandle>) -> bool {
    let source = crate::units::rec::unit_in(world, unit).expect("a live unit");
    let recording = &world.shared.recording;
    reach_in(world, source, [unit, target], None).finish(recording.active().then_some(recording.as_ref()))
}

/// `EEIsInGatherReach(distance, unit, target)` with its CBRT record
pub(crate) fn cgq_in_gather_reach(
    world: &crate::World,
    distance_squared: f32,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
) -> Measurement<7> {
    let source = crate::units::rec::unit_in(world, unit).expect("a live unit");
    reach_in(world, source, [unit, target], Some(distance_squared))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        log: Vec<String>,
        tile_out: Option<(i32, i32)>,
        answer: bool,
        ignored: u32,
        damage: Option<i32>,
    }

    impl Queries for Mock {
        fn attack_reachable(
            &mut self,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
        ) -> (bool, Option<(i32, i32)>) {
            let [unit, target] = [unit, target].map(UnitHandle::opt_raw);
            self.log.push(format!("reachable {unit} {target}"));
            (self.answer, self.tile_out)
        }
        fn compute_damage(
            &mut self,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            class: Option<UnitClassHandle>,
            call: &mut EeCombatDamageCall,
        ) -> bool {
            let class = UnitClassHandle::opt_u64(class);
            let [unit, target] = [unit, target].map(UnitHandle::opt_raw);
            self.log.push(format!("damage {unit} {target} {class} {} {} {}", call.form as i32, call.ammo, call.weapon));
            match self.damage {
                Some(a) => {
                    call.amount = a;
                    true
                }
                None => false,
            }
        }
        fn find_drop_location(
            &mut self,
            _: Option<UnitHandle>,
            _: Option<UnitHandle>,
            _: &mut [f32; 3],
            _sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            None
        }
        fn hit_distance_squared(
            &mut self,
            _: Option<UnitHandle>,
            _: Option<UnitHandle>,
            _: f32,
            _: f32,
            _sim_world: &mut crate::World,
        ) -> f32 {
            0.0
        }
        fn is_seen_by(
            &mut self,
            _: Option<UnitHandle>,
            _: Option<Option<PlayerHandle>>,
            _: bool,
            _sim_world: &crate::World,
        ) -> bool {
            false
        }
        fn still_reachable(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>) -> (bool, u32) {
            let unit = UnitHandle::opt_raw(unit);
            self.log.push(format!("still {unit} {}", goal.unwrap().index()));
            (self.answer, self.ignored)
        }
        fn attack_target(&mut self, goal: Option<GoalId>) -> Option<UnitHandle> {
            self.log.push(format!("target {}", goal.unwrap().index()));
            UnitHandle::from_u64(u64::from(goal.unwrap().index()) + 100)
        }
        fn path_attempts(&mut self, goal: Option<GoalId>) -> u32 {
            self.log.push(format!("attempts {}", goal.unwrap().index()));
            3
        }
        fn capture_read(
            &mut self,
            read: CapturedRead,
            unit: Option<UnitHandle>,
            target: Option<UnitHandle>,
            result: bool,
            extra: [u32; 2],
        ) {
            let (w, func) = match read {
                CapturedRead::Host(func) => ("capture", func as u32),
                CapturedRead::Extra(func) => ("xcapture", func as u32),
            };
            let [unit, target] = [unit, target].map(UnitHandle::opt_raw);
            self.log.push(format!("{w} {func} {unit} {target} {result} {extra:?}"));
        }
    }

    #[test]
    fn no_reachable_tile_preserves_and_captures_the_input_coordinates() {
        let mut m = Mock::default();
        let (mut x, mut y) = (3, 4);
        assert!(!is_attack_reachable(
            &mut m,
            Some(UnitHandle::fixture(8)),
            Some(UnitHandle::fixture(9)),
            &mut x,
            &mut y
        ));
        assert_eq!((x, y), (3, 4));
        assert_eq!(m.log, ["reachable 8 9", "xcapture 4 8 9 false [3, 4]"]);
    }

    #[test]
    fn the_damage_amount_is_written_only_on_true() {
        let mut out: i32 = -1;
        let mut m = Mock::default();
        assert!(!compute_damage(
            &mut m,
            EEDamageForm::kDamageSplash,
            Some(UnitHandle::fixture(2)),
            Some(UnitHandle::fixture(3)),
            Some(UnitClassHandle::fixture(4)),
            5.0,
            6,
            7,
            0.5,
            &mut out
        ));
        assert_eq!(out, -1);
        let mut m = Mock { damage: Some(42), ..Default::default() };
        assert!(compute_damage(
            &mut m,
            EEDamageForm::kDamageSplash,
            Some(UnitHandle::fixture(2)),
            Some(UnitHandle::fixture(3)),
            Some(UnitClassHandle::fixture(4)),
            5.0,
            6,
            7,
            0.5,
            &mut out
        ));
        assert_eq!(out, 42);
        assert_eq!(m.log, ["damage 2 3 4 1 6 7"]);
    }

    #[test]
    fn reach_check_keeps_the_initial_target_and_reads_attempts_after_pathfinding() {
        use crate::units::goal_obj::{GoalMutation, GoalRecord};
        use crate::world::goal::GoalKind;
        let mut w = crate::World::new();
        let [unit, target, other] = [11, 22, 33].map(|id| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.unit_id = id;
            let (key, handle) = w.units_mut().insert(u, false);
            w.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            handle
        });
        let goal = w.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, true, 0);
        let attack = |target| {
            GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal { target, ..Default::default() })
        };
        w.goals_mut().get_mut(goal).unwrap().state = attack(Some(target));
        let path = || super::super::world::AttackRoute { target: Some(target), reachable: true, tile: Some((0, 0)) };
        let check = ReachCheck::read(GoalRecord::in_world(&w, goal), Some(unit), Some(goal));
        assert!(!check.melee);
        let no_tile = super::super::world::AttackRoute { tile: None, ..path() };
        assert_eq!(no_tile.capture_from_zero(), (check.target, [0, 0, 0]));
        w.goals_mut().get_mut(goal).unwrap().path_attempts = 25;
        assert!((check, Some(path())).prepare_in(&mut w));
        let check = ReachCheck::read(GoalRecord::in_world(&w, goal), Some(unit), Some(goal));
        let base = w.goals_mut().get_mut(goal).unwrap();
        base.path_attempts = 26;
        base.state = attack(Some(other));
        assert!(!(check, Some(path())).prepare_in(&mut w));
        let ignored = &w.units().get_by_handle(unit).unwrap().complex.ignored_targets;
        assert_eq!(ignored.len(), 1);
        assert_eq!(ignored[0].unit_id, 22);
    }

    #[test]
    fn still_reachable_records_the_target_before_and_the_counts_after() {
        let mut m = Mock { answer: true, ignored: 2, ..Default::default() };
        assert!(still_reachable(
            CaptureScope::default(),
            &mut m,
            Some(UnitHandle::fixture(5)),
            Some(GoalId::fixture(6))
        ));
        assert_eq!(m.log, ["target 6", "still 5 6", "attempts 6", "capture 2 5 106 true [3, 2]"]);
        // nested inside another host read: no record
        let mut m = Mock::default();
        let nested = CaptureScope::default().in_query();
        assert!(!still_reachable(nested, &mut m, Some(UnitHandle::fixture(5)), Some(GoalId::fixture(6))));
        assert_eq!(m.log, ["target 6", "still 5 6"]);
    }

    #[test]
    fn attack_reachable_asks_the_world_from_the_tile_and_records_it_after() {
        let mut m = Mock { answer: true, tile_out: Some((12, 13)), ..Default::default() };
        let (mut x, mut y): (i32, i32) = (3, 4);
        assert!(is_attack_reachable(
            &mut m,
            Some(UnitHandle::fixture(8)),
            Some(UnitHandle::fixture(9)),
            &mut x,
            &mut y
        ));
        assert_eq!((x, y), (12, 13));
        assert_eq!(m.log, ["reachable 8 9", "xcapture 4 8 9 true [12, 13]"]);
    }

    fn measured_units() -> (crate::World, [Option<UnitHandle>; 2]) {
        let mut w = crate::World::new();
        let handles = [1, 2].map(|n| {
            let id = crate::ids::ClassId::new(n);
            let mut class = crate::world::UnitClass::new();
            class.fields.inner_collision_sphere = f32::from(n) * 0.5;
            if n == 1 {
                class.fields.category = EEUnitCategory::kUnitCategoryNavalCitizen;
            } else {
                class.fields.unit_type = 0x33a;
                class.fields.is_tree = true;
                class.fields.is_wall = true;
            }
            w.unit_classes_mut().insert(id, class);
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.hit_points = 10;
            unit.unit.unit_class = Some(id);
            unit.physical_model.location.m[0][3] = f32::from(n) * 3.;
            let (key, handle) = w.units_mut().insert(unit, false);
            w.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            handle
        });
        (w, handles.map(Some))
    }

    #[test]
    fn facing_uses_the_linked_transform_then_tile_centre_after_retirement() {
        let (mut w, [source, target]) = measured_units();
        let id = w.units().id_of_handle(source).unwrap();
        let row = w.units_mut().get_by_handle_mut(target).unwrap();
        row.rts.tile_x = -3;
        row.rts.tile_y = 8;
        row.unit.complex_unit = Some(id);
        assert_eq!(aim_target(&w, target), [3., 0.]);
        w.units_mut().remove(id);
        assert_eq!(aim_target(&w, target), [-2.5, 8.5]);
        assert_eq!(aim_target(&w, source), [0.5; 2]);
    }

    #[test]
    fn the_near_old_screen_reads_the_distance_of_a_living_candidate_only() {
        let (mut world, pair) = measured_units();
        let result = near_old_in(&world, world.units().get_by_handle(pair[0]).unwrap(), pair, 25.);
        assert!(result.accepted);
        assert_eq!(result.tag, 0x5346_4243);
        assert_eq!(result.words, [1, 10, 25.0f32.to_bits(), 1, 9.0f32.to_bits(), 1]);
        world.units_mut().get_by_handle_mut(pair[0]).unwrap().unit.hit_points = 0;
        let result = near_old_in(&world, world.units().get_by_handle(pair[0]).unwrap(), [pair[0], None], 25.);
        assert!(!result.accepted);
        assert_eq!(result.words, [1, 0, 25.0f32.to_bits(), 0, 0, 0]);
    }

    #[test]
    fn the_reach_tests_record_their_inputs_and_result() {
        let (mut world, pair) = measured_units();
        let work = reach_in(&world, world.units().get_by_handle(pair[0]).unwrap(), pair, None);
        assert_eq!(work.tag, CBRW);
        assert_eq!(
            work.words,
            [9.0f32.to_bits(), 0.5f32.to_bits(), 1.0f32.to_bits(), 0, 1, 1, u32::from(work.accepted)]
        );
        world.units_mut().get_by_handle_mut(pair[1]).unwrap().unit.complex_unit = None;
        let gather = cgq_in_gather_reach(&world, 100., pair[0], pair[1]);
        assert_eq!(gather.tag, CBRT);
        assert_eq!(
            gather.words,
            [100.0f32.to_bits(), 0.5f32.to_bits(), 1.0f32.to_bits(), 0, 1, 1, u32::from(gather.accepted)]
        );
        assert!(!gather.finish(None));
    }

    #[test]
    fn the_shot_target_is_an_attack_unit_goals_target() {
        let (mut world, [unit, target]) = measured_units();
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
        world.units_mut().get_by_handle_mut(unit).unwrap().complex.goal_state = Some(goal);
        world.goals_mut().set_kind_state(
            goal,
            crate::world::goal::GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
                target,
                ..Default::default()
            }),
        );
        use crate::combat::goal_objects::GoalRecord;
        use crate::combat::goals::CombatGoal;
        let class_call = GoalRecord::in_world(&world, None);
        for kind in [CombatGoal::Missile, CombatGoal::Projectile, CombatGoal::Torpedo] {
            assert_eq!(class_call.target(kind, unit), target);
        }
        assert_eq!(class_call.target(CombatGoal::AttackGround, unit), None);
        assert_eq!(shot_target_in(&world, unit), target);
        world.goals_mut().get_mut(goal).unwrap().kind = EEUnitGoalKind::kGoalBuildRepair;
        assert_eq!(shot_target_in(&world, unit), None);
        world.goals_mut().remove(goal);
        assert_eq!(shot_target_in(&world, unit), None);
    }

    struct FacingMock {
        log: Vec<String>,
        parts: i32,
    }

    impl Facing for FacingMock {
        fn class_arc(&mut self, class: Option<UnitClassHandle>) -> (f32, f32, bool) {
            let class = UnitClassHandle::opt_u64(class);
            self.log.push(format!("class {class}"));
            (1.0, 0.5, true)
        }
        fn unit_facts(&mut self, unit: Option<UnitHandle>) -> ([[f32; 4]; 4], bool) {
            let unit = UnitHandle::opt_raw(unit);
            self.log.push(format!("unit {unit}"));
            ([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]], false)
        }
        fn model_parts(&mut self, unit: Option<UnitHandle>) -> i32 {
            let unit = UnitHandle::opt_raw(unit);
            self.log.push(format!("parts {unit}"));
            self.parts
        }
        fn stats_scale(&mut self, unit: Option<UnitHandle>) -> f32 {
            let unit = UnitHandle::opt_raw(unit);
            self.log.push(format!("scale {unit}"));
            1.0
        }
        fn turret(&mut self, unit: Option<UnitHandle>, index: i32) -> crate::combat::reads::EeCombatTurret {
            let unit = UnitHandle::opt_raw(unit);
            self.log.push(format!("turret {unit} {index}"));
            crate::combat::reads::EeCombatTurret::default()
        }
    }

    #[test]
    fn facing_reads_the_scale_only_with_turrets() {
        let mut m = FacingMock { log: Vec::new(), parts: 0 };
        let _ = faces_point(&mut m, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 3.0, 4.0, true);
        assert_eq!(m.log, ["unit 2", "class 1", "parts 2"]);
        let mut m = FacingMock { log: Vec::new(), parts: 1 };
        let _ = faces_point(&mut m, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), 3.0, 4.0, true);
        assert_eq!(&m.log[..4], ["unit 2", "class 1", "parts 2", "scale 2"]);
    }

    #[test]
    fn nested_shot_actions_are_silent_without_suppressing_updates_or_siblings() {
        let root = CaptureScope::default();
        let (action, outer) = root.shot(false);
        assert!(outer);
        assert!(!action.shot(false).1);
        let (update, outer) = action.shot(true);
        assert!(outer);
        assert!(!update.shot(true).1);
        assert!(!update.shot(false).1);
        assert!(!update.query);
        assert!(update.in_query().query);
        assert!(root.shot(false).1);
    }

    #[test]
    fn nested_queries_execute_without_emitting_or_suppressing_the_next_record() {
        let mut m = Mock { answer: true, ..Default::default() };
        let scope = CaptureScope::default();
        assert!(still_reachable(scope.in_query(), &mut m, Some(UnitHandle::fixture(8)), Some(GoalId::fixture(6))));
        assert!(still_reachable(scope, &mut m, Some(UnitHandle::fixture(8)), Some(GoalId::fixture(6))));
        assert_eq!(
            m.log,
            ["target 6", "still 8 6", "target 6", "still 8 6", "attempts 6", "capture 2 8 106 true [3, 0]"]
        );
    }
}
