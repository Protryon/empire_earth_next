//! Capture the combat formula inputs from the same world snapshot for each calculation.
use crate::app::capture_record::Record;
use crate::combat::decide::{can_heal, EeCombatCanHealIn};
use crate::combat::launch::{launch, EeCombatLaunchIn, EeCombatLaunchOut, EE_COMBAT_LAUNCH_KIND_ATTACH};
use crate::combat::{ballistic, EeCombatBallisticIn, EeCombatBallisticOut};
use crate::ids::UnitHandle;
use crate::units::rec::{player_handle_in, unit_in};
use crate::units::unit_queries::UnitAddress;
use crate::units::uu_line::*;

pub(crate) const TAG_CBBP: u32 = u32::from_le_bytes(*b"CBBP");
pub(crate) const TAG_CBCH: u32 = u32::from_le_bytes(*b"CBCH");
pub(crate) const TAG_CBAP: u32 = u32::from_le_bytes(*b"CBAP");

fn write_ballistic_in(r: &mut Record, v: &EeCombatBallisticIn) {
    for f in [v.from_x, v.from_y, v.from_z, v.to_x, v.to_y, v.to_z, v.speed, v.acceleration] {
        r.f32(f);
    }
    r.i32(v.high);
}

fn write_ballistic_out(r: &mut Record, v: &EeCombatBallisticOut) {
    r.i32(v.reached);
    r.f32(v.angle);
}

fn write_can_heal_in(r: &mut Record, v: &EeCombatCanHealIn) {
    for n in [v.has_set, v.repairable, v.hit_points, v.maximum] {
        r.i32(n);
    }
    r.f32(v.threshold);
    for n in [v.same_unit, v.same_player, v.allied, v.in_set] {
        r.i32(n);
    }
}

fn write_launch_in(r: &mut Record, v: &EeCombatLaunchIn) {
    for n in
        [v.kind, v.special, v.has_special, v.capital, v.legionnaire, v.point_count, v.weapon_index, v.building, v.turn]
    {
        r.i32(n);
    }
    for f in v.location {
        r.f32(f);
    }
    r.f32(v.scale);
    r.f32(v.yaw);
    for f in v.point {
        r.f32(f);
    }
    for f in v.target {
        r.f32(f);
    }
    r.i32(v.chain);
}

fn write_launch_out(r: &mut Record, v: &EeCombatLaunchOut) {
    for n in [v.index, v.flaming, v.result] {
        r.i32(n);
    }
    for f in v.launch {
        r.f32(f);
    }
    for f in v.point {
        r.f32(f);
    }
    for n in v.tile {
        r.i32(n);
    }
}

/// `EEGetBallisticPitch(unit, stats, from, to, &angle)`: the launch angle at the stats' speed under the projectile
/// class's gravity (the high arc for a class that shoots high, or one firing high over walls in animation 8);
/// whether it reaches. CBBP records it.
pub fn ballistic_pitch<H: LfHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    stats: u64,
    from: [f32; 3],
    to: [f32; 3],
    sim_world: &crate::World,
) -> (bool, f32) {
    let (i, recording) = h.read_line(|w| (ballistic_input(w, unit, stats, from, to), h.active_capture(w)), sim_world);
    resolve_ballistic(h, i, recording)
}

pub(super) fn ballistic_input(
    w: &crate::World,
    unit: Option<UnitHandle>,
    stats: u64,
    from: [f32; 3],
    to: [f32; 3],
) -> EeCombatBallisticIn {
    ArcParameters::read(w, unit, stats).input(from, to)
}

/// Flight parameters and wall clearance come from the same shooter and upgrade.
pub(super) struct ArcParameters {
    speed: f32,
    acceleration: f32,
    high: bool,
    pub(super) clears_walls: bool,
}
impl ArcParameters {
    pub(super) fn read(w: &crate::World, unit: Option<UnitHandle>, stats: u64) -> Self {
        let u = unit_in(w, unit);
        let class = u.and_then(|u| w.class(u.unit.mUnitClass?));
        let upgrade = w.upgrade(stats);
        let projectile = upgrade.and_then(|s| w.class(s.class_id()?)).and_then(|c| w.class(c.links.mProjectileClass?));
        let high = class.is_some_and(|c| c.fields.mShootsHigh);
        let over = upgrade.is_some_and(|s| s.fields.mCanFireOverWalls);
        Self {
            speed: upgrade.map_or(0., |s| s.fields.mLaunchSpeed),
            acceleration: projectile.map_or(0., |c| c.fields.mAcceleration),
            high: high || (over && u.is_some_and(|u| u.complex.mIsFiringHigh && u.complex.mAnimation == 8)),
            clears_walls: high || over,
        }
    }
    pub(super) fn input(&self, from: [f32; 3], to: [f32; 3]) -> EeCombatBallisticIn {
        EeCombatBallisticIn {
            from_x: from[0],
            from_y: from[1],
            from_z: from[2],
            to_x: to[0],
            to_y: to[1],
            to_z: to[2],
            speed: self.speed,
            acceleration: self.acceleration,
            high: i32::from(self.high),
        }
    }
}

pub(super) fn resolve_ballistic<H: LfHost + ?Sized>(
    h: &mut H,
    i: EeCombatBallisticIn,
    recording: CombatCapture,
) -> (bool, f32) {
    let out: EeCombatBallisticOut = ballistic(&i);
    if let Some(mut r) = recording.record(TAG_CBBP) {
        write_ballistic_in(&mut r, &i);
        write_ballistic_out(&mut r, &out);
        h.commit(&r);
    }
    (out.reached != 0, out.angle)
}

/// `EECanHeal(unit, target)`: wounded enough, not an enemy, in the healer's set (looked up only for a set in the
/// manager's range); CBCH records it.
pub fn can_heal_target<H: LfHost + ?Sized>(
    h: &mut H,
    unit: impl UnitAddress,
    target: impl UnitAddress,
    sim_world: &crate::World,
) -> bool {
    let (result, record) = h.read_line(
        |w| {
            can_heal_in(
                w,
                UnitHandle::from_u64(unit.handle(w)),
                UnitHandle::from_u64(target.handle(w)),
                h.active_capture(w),
            )
        },
        sim_world,
    );
    if let Some(r) = record {
        h.commit(&r);
    }
    result
}

/// Resolve the suitability decision while the caller still holds its goal.
/// Emit CBCH only after the borrow ends, before the goal observation.
pub(crate) fn can_heal_in(
    w: &crate::World,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    recording: CombatCapture,
) -> (bool, Option<Record>) {
    let healer = unit_in(w, unit);
    let other = unit_in(w, target);
    let set = stats(w, healer).map_or(0, |s| s.fields.mWonderUnitSet as usize);
    let hit_points = other.map_or(0, |u| u.unit.mHitPoints);
    let maximum = stats(w, other).map_or(0, |s| s.fields.mMaxHitPoints);
    let in_set = set != 0 && set < crate::app::unit_sets::count_in(w) && {
        let ty = other.and_then(|u| w.class(u.unit.mUnitClass?)).map_or(0, |c| c.fields.mUnitType);
        crate::app::unit_sets::contains_in(w, set, ty)
    };
    let input = EeCombatCanHealIn {
        has_set: i32::from(set != 0),
        repairable: i32::from(hit_points > 0 && hit_points < maximum && other.is_some_and(|u| u.complex.mIsBuilt)),
        hit_points,
        maximum,
        threshold: healer.and_then(|u| w.class(u.unit.mUnitClass?)).map_or(0., |c| c.fields.mHealThreshold),
        same_unit: i32::from(target == unit),
        same_player: i32::from(
            player_handle_in(w, healer.and_then(|u| u.rts.mPlayer))
                == player_handle_in(w, other.and_then(|u| u.rts.mPlayer)),
        ),
        allied: i32::from(super::cu_records::Query::Stance(unit).get(w, target) == 0),
        in_set: i32::from(in_set),
    };
    let result = can_heal(&input);
    let record = recording.record(TAG_CBCH).map(|mut r| {
        write_can_heal_in(&mut r, &input);
        r.i32(result);
        r
    });
    (result != 0, record)
}

/// `EEApproachAttachPoint(unit, &point)`: the world position of the unit's current tag point (its model part's
/// chain, the unit's frame), scaled by its size; false (and the point half a tile up) when the part has none.
/// CBAP records it.
pub fn approach_attach_point<H: LfHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> (bool, [f32; 3]) {
    let pose = h.read_line(|w| AttachPose::read(h, w, unit), sim_world);
    pose.resolve(h)
}

/// Model and launch inputs from a single generation of the selected tag.
/// Resolve frame and attachment chain only after releasing the world.
pub(crate) struct AttachPose<M> {
    model: M,
    slot: usize,
    input: EeCombatLaunchIn,
    recording: CombatCapture,
}

impl<M> AttachPose<M> {
    pub(crate) fn read<H: LfHost<Model = M> + ?Sized>(h: &H, w: &crate::World, unit: Option<UnitHandle>) -> Self {
        let u = unit_in(w, unit);
        Self {
            model: h.model(w, u),
            slot: u.map_or(0, |u| u.complex.mAnimation as usize),
            input: EeCombatLaunchIn {
                kind: EE_COMBAT_LAUNCH_KIND_ATTACH,
                weapon_index: u.map_or(0, |u| u.complex.mWeaponTagPoint as i32),
                scale: stats(w, u).map_or(0., |s| s.fields.mScale),
                location: location(u),
                ..Default::default()
            },
            recording: h.active_capture(w),
        }
    }

    pub(crate) fn resolve<H: LfHost<Model = M> + ?Sized>(self, h: &mut H) -> (bool, [f32; 3]) {
        let Self { model, slot, input: mut i, recording } = self;
        let frame = h.sound_frame(&model);
        let part = h.weapon(&model, WeaponSample { animation: slot, index: i.weapon_index as usize, frame });
        i.point_count = part.count.unwrap_or_default() as i32;
        let mut chain = Vec::new();
        if let Some(data) = part.chain.filter(|_| i.point_count != 0) {
            i.point = data.point;
            chain = data.transforms;
            i.chain = chain.len() as i32;
        }
        let out: EeCombatLaunchOut = launch(&i, &chain);
        if let Some(mut r) = recording.record(TAG_CBAP) {
            write_launch_in(&mut r, &i);
            for step in &chain {
                step.iter().for_each(|&v| r.f32(v));
            }
            write_launch_out(&mut r, &out);
            h.commit(&r);
        }
        (out.result != 0, out.point)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::uu_line::game::Game;

    /// `EECanHeal`
    pub fn ee_units_lf_can_heal(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: impl UnitAddress,
        target: impl UnitAddress,
        sim_world: &crate::World,
    ) -> u8 {
        u8::from(can_heal_target(&mut Game::for_owner(owner), unit, target, sim_world))
    }
}

#[cfg(test)]
#[path = "uu_fill_tests.rs"]
mod tests;
