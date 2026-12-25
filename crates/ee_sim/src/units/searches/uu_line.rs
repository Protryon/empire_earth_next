//! Line of fire and its capture records. A single arena read supplies the inputs for each
//! walk. Only the detailed, non-melee path needs to resolve graphic assets.

use crate::app::capture::Recording;
use crate::app::capture_record::Record;
use crate::ids::UnitHandle;
use std::sync::Arc;

use crate::combat::geometry::{tile_line, weapon_height, EeCombatWeaponIn, WeaponPointKind};
use crate::combat::walks::{line_blocked, EeCombatLineIn, EeCombatTargetTop, LineHost};
use crate::units::rec::unit_in;
use crate::units::uc_create::TagChain;

/// Keep only the recording that supplied the input. A path can outlive
/// the read that prepared it and may span several game callbacks.
#[derive(Clone, Default)]
pub struct CombatCapture(Option<Arc<Recording>>);

impl CombatCapture {
    pub(crate) fn new(recording: &Arc<Recording>) -> Self {
        Self(recording.active().then(|| recording.clone()))
    }

    pub(crate) fn record(&self, tag: u32) -> Option<Record> {
        Some(Record::for_recording(tag, self.0.clone()?))
    }
}

/// `EE_COMBAT_TAG(a, b, c, d)`: the first letter in the low byte.
pub(crate) const TAG_CBLB: u32 = u32::from_le_bytes(*b"CBLB");
pub(crate) const TAG_CBWP: u32 = u32::from_le_bytes(*b"CBWP");
pub(crate) const TAG_CBTL: u32 = u32::from_le_bytes(*b"CBTL");

/// A single animation sample shared by line-of-fire and attachment calculations.
/// A missing weapon list and an empty one have different capture encodings.
pub struct WeaponPose {
    pub count: Option<usize>,
    pub has_turrets: bool,
    pub turret: Option<u32>,
    pub chain: Option<TagChain>,
}

pub struct WeaponSample {
    pub animation: usize,
    pub index: usize,
    pub frame: u32,
}

pub trait LfHost {
    type Model;
    fn read_line<R>(&self, read: impl FnOnce(&crate::World) -> R, sim_world: &crate::World) -> R;
    /// Capture the model reference from the same world as the pose.
    /// Graphics and model queries run after the world borrow ends.
    fn model(&self, world: &crate::World, unit: Option<&crate::world::Unit>) -> Self::Model;
    fn weapon(&mut self, model: &Self::Model, sample: WeaponSample) -> WeaponPose;
    fn box_top(&mut self, model: &Self::Model, animation: usize, frame: u32) -> [f32; 3];
    fn sound_frame(&mut self, model: &Self::Model) -> u32;
    fn active_capture(&self, w: &crate::World) -> CombatCapture {
        CombatCapture::new(&w.shared.recording)
    }
    /// a record's `Commit()`
    fn commit(&mut self, record: &Record);
}

pub(super) fn location(unit: Option<&crate::world::Unit>) -> [f32; 16] {
    let Some(u) = unit else {
        return [0.; 16];
    };
    let m = &u.physical_model.location.m;
    std::array::from_fn(|i| m[i / 4][i % 4])
}

pub(super) fn stats<'a>(
    w: &'a crate::World,
    unit: Option<&crate::world::Unit>,
) -> Option<&'a crate::world::unit_class_upgrade::UnitClassUpgrade> {
    w.upgrade(unit?.unit.stats)
}

/// `EEGetTileLine(x1, y1, x2, y2, &tiles, ends, thin)`: the tiles (ee_combat's rasteriser); CBTL records them.
pub fn tile_line_recorded(
    commit: impl FnOnce(&Record),
    capture: &CombatCapture,
    from: [i32; 2],
    to: [i32; 2],
    ends: bool,
    thin: bool,
) -> Vec<(i32, i32)> {
    let tiles = tile_line(from, to, ends, thin);
    if let Some(mut r) = capture.record(TAG_CBTL) {
        for v in from.into_iter().chain(to).chain([i32::from(ends), i32::from(thin)]) {
            r.i32(v);
        }
        r.i32(tiles.len() as i32);
        for &(x, y) in &tiles {
            r.i32(x);
            r.i32(y);
        }
        commit(&r);
    }
    tiles
}

/// The shot's start: the shooter's height, or (not bare) its weapon tag point's. The model's data at its frame
/// (the tag point, the model chain's transforms, the turret's yaw, the box); the arithmetic is ee_combat's
/// `weapon_height`; CBWP records it.
fn start_height<H: LfHost + ?Sized>(
    h: &mut H,
    recording: &CombatCapture,
    unit: Option<UnitHandle>,
    bare: bool,
    sim_world: &crate::World,
) -> f32 {
    let (matrix, weapon) = h.read_line(
        |w| {
            let source = unit_in(w, unit);
            let complex = source.and_then(|u| w.units().get(u.unit.complex_unit?));
            let weapon = (!bare).then(|| {
                let model = h.model(w, source);
                let (handle, slot, frame, index, scale) = complex.map_or((None, 0, 0, 0, 1.), |u| {
                    (
                        u.key(),
                        u.complex.animation as usize,
                        u.physical_model.frame,
                        u.complex.weapon_tag_point as usize,
                        u.physical_model.scale,
                    )
                });
                (model, handle, slot, frame, index, scale)
            });
            (location(complex), weapon)
        },
        sim_world,
    );
    let mut i = EeCombatWeaponIn { location: matrix, ..Default::default() };
    let mut chain = Vec::new();
    if let Some((model, complex, slot, frame, index, scale)) = weapon {
        let part = h.weapon(&model, WeaponSample { animation: slot, index, frame });
        i.list_present = i32::from(part.count.is_some());
        i.scale = scale;
        if part.has_turrets {
            i.kind = WeaponPointKind::Turret;
            if let Some(turret) = part.turret {
                i.turret = 1;
                i.yaw = h.read_line(
                    |w| unit_in(w, complex).map_or(0., |u| u.complex.turret_angles[turret as usize]),
                    sim_world,
                );
            }
        } else if part.count.is_some() && part.chain.is_some() {
            i.kind = WeaponPointKind::TagPoint;
        } else {
            i.kind = WeaponPointKind::BoxCorner;
            i.top = h.box_top(&model, slot, frame);
        }
        if let Some(data) = part.chain.filter(|_| i.kind != WeaponPointKind::BoxCorner) {
            i.point = data.point;
            chain = data.transforms;
            i.chain = chain.len() as i32;
        }
    } else {
        i.kind = WeaponPointKind::Bare;
    }
    let height = weapon_height(&i, &chain);
    if let Some(mut r) = recording.record(TAG_CBWP) {
        weapon_in_bytes(&mut r, &i);
        for step in &chain {
            step.iter().for_each(|&v| r.f32(v));
        }
        r.f32(height);
        h.commit(&r);
    }
    height
}

/// `theRecord.Bytes(&in, sizeof(in))` of an `EeCombatWeaponIn` (its fields in order: no padding).
fn weapon_in_bytes(r: &mut Record, i: &EeCombatWeaponIn) {
    r.i32(i.kind as i32);
    r.i32(i.list_present);
    i.location.iter().for_each(|&v| r.f32(v));
    r.f32(i.scale);
    r.i32(i.turret);
    r.f32(i.yaw);
    i.point.iter().for_each(|&v| r.f32(v));
    i.top.iter().for_each(|&v| r.f32(v));
    r.i32(i.chain);
}

/// The target's top (nothing for a target without a complex unit).
fn target_top<H: LfHost + ?Sized>(
    h: &mut H,
    target: Option<UnitHandle>,
    sim_world: &crate::World,
) -> EeCombatTargetTop {
    let Some((model, slot, frame, mut top)) = h.read_line(
        |w| {
            let source = unit_in(w, target)?;
            let u = w.units().get(source.unit.complex_unit?)?;
            Some((
                h.model(w, Some(source)),
                u.complex.animation as usize,
                u.physical_model.frame,
                EeCombatTargetTop {
                    present: 1,
                    scale: stats(w, Some(source)).map_or(0., |s| s.fields.scale),
                    built: i32::from(u.complex.is_built),
                    hit_points: u.unit.hit_points,
                    max_hit_points: stats(w, Some(u)).map_or(0, |s| s.fields.max_hit_points),
                    z: u.physical_model.location.m[2][3],
                    box_top: 0.,
                },
            ))
        },
        sim_world,
    ) else {
        return Default::default();
    };
    top.box_top = h.box_top(&model, slot, frame)[2];
    top
}

/// The line of fire's world (the C++'s `EELineOfFireHost`): the shooter, the target, the blocker written.
/// A line that never queried a tile leaves the caller's wall unchanged.
/// A checked tile without a wall explicitly clears it, even on raised ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallProbe {
    #[default]
    Unchecked,
    Checked(Option<UnitHandle>),
}

impl WallProbe {
    pub fn unit(self) -> Option<UnitHandle> {
        match self {
            Self::Unchecked => None,
            Self::Checked(wall) => wall,
        }
    }
}

/// At a diagonal corner the last probe and the last tile reached can be
/// different. A shot may also pass above a wall without being blocked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineResult {
    pub blocked: bool,
    pub last: crate::units::uu_tiles::Tile,
    pub wall: WallProbe,
}

struct Line<'h, H: LfHost + ?Sized, F> {
    tile_top: F,
    h: &'h mut H,
    capture: &'h CombatCapture,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    blocker: WallProbe,
}

impl<H: LfHost + ?Sized, F: FnMut(&mut H, i32, i32, f32, bool) -> (bool, Option<UnitHandle>)> LineHost
    for Line<'_, H, F>
{
    fn start_height(&mut self, bare: bool, sim_world: &crate::World) -> f32 {
        start_height(self.h, self.capture, self.unit, bare, sim_world)
    }
    fn tile_line(&mut self, from: [i32; 2], to: [i32; 2]) -> Vec<(i32, i32)> {
        tile_line_recorded(|r| self.h.commit(r), self.capture, from, to, false, true)
    }
    fn target_top(&mut self, sim_world: &crate::World) -> EeCombatTargetTop {
        target_top(self.h, self.target, sim_world)
    }
    fn tile_top_above(&mut self, x: i32, y: i32, height: f32, bare: bool) -> bool {
        let (above, wall) = (self.tile_top)(self.h, x, y, height, bare);
        self.blocker = WallProbe::Checked(wall);
        above
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineCheck {
    Shot,
    Range,
}

/// `EEIsLineToUnitBlocked(unit, target, &blocker, &x, &y)`: whether a wall on the tile line blocks the unit's shot;
/// the blocker (when one was asked), the last tile reached. CBLB records it.
fn line_to_unit_blocked<H: LfHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    check: LineCheck,
    tile_top: impl FnMut(&mut H, i32, i32, f32, bool) -> (bool, Option<UnitHandle>),
    sim_world: &crate::World,
) -> LineResult {
    let Some((i, recording)) = h.read_line(
        |w| {
            // A high shot passes a range check without tracing a line or
            // recording CBLB. Actual shots still check for obstructions.
            if check == LineCheck::Range && crate::combat::leaves::through_walls(w, unit) {
                return None;
            }
            let from = unit_in(w, unit);
            let to = unit_in(w, target);
            let class = from.and_then(|u| w.class(u.unit.unit_class?));
            let tile = |u: Option<&crate::world::Unit>| u.map_or([0; 2], |u| u.rts.tile_or_far());
            let input = EeCombatLineIn {
                from: tile(from),
                to: tile(to),
                skips_check: class.is_some_and(|c| c.fields.skips_line_of_fire_check),
                target_alive: to.is_some_and(|u| u.unit.hit_points > 0),
                bare: class.is_some_and(|c| c.fields.is_melee),
            };
            Some((input, h.active_capture(w)))
        },
        sim_world,
    ) else {
        return LineResult::default();
    };
    let mut line = Line { tile_top, h, capture: &recording, unit, target, blocker: WallProbe::Unchecked };
    let out = line_blocked(&i, &mut line, sim_world);
    let blocker = line.blocker;
    let blocked = out.blocked;
    let [x, y] = out.last;
    if let Some(mut r) = recording.record(TAG_CBLB) {
        let (ids, b) = h.read_line(
            |w| {
                let id = |handle: Option<UnitHandle>| {
                    if handle.is_none() {
                        -1
                    } else {
                        unit_in(w, handle).map_or(0, |u| u.rts.unit_id as i32)
                    }
                };
                ([id(unit), id(target)], id(blocker.unit()))
            },
            sim_world,
        );
        ids.iter().for_each(|&v| r.i32(v));
        for v in i.from.into_iter().chain(i.to) {
            r.i32(v);
        }
        r.i32(i32::from(blocked));
        r.i32(x);
        r.i32(y);
        r.i32(i32::from(matches!(blocker, WallProbe::Checked(_))));
        r.i32(b);
        h.commit(&r);
    }
    LineResult { blocked, wall: blocker, last: out.last }
}

/// `EEIsLineToUnitBlocked(unit, target, ...)`'s answer for an explicit simulation owner.
#[cfg(not(test))]
pub(crate) fn line_blocked_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    game::line_blocked_with_blocker(owner, unit, target, sim_world).blocked
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::world::game_hooks::GameWorld;

    pub(crate) use crate::units::eu_more::Game;
    impl LfHost for crate::units::eu_more::OwnedGame<'_> {
        type Model = crate::units::host_fwd::UnitModel;
        fn read_line<R>(&self, read: impl FnOnce(&crate::World) -> R, sim_world: &crate::World) -> R {
            crate::units::uu_cases::read_records_in(self.owner, |view| read(view.0), sim_world)
        }
        fn model(&self, world: &crate::World, unit: Option<&crate::world::Unit>) -> Self::Model {
            crate::units::host_fwd::UnitModel::linked(world, unit)
        }
        fn weapon(&mut self, model: &Self::Model, sample: WeaponSample) -> WeaponPose {
            let WeaponSample { animation, index, frame } = sample;
            let mounts = model.graphics.weapons(model.handle, animation);
            WeaponPose {
                count: mounts.list_present().then(|| mounts.len()),
                has_turrets: mounts.turrets() != 0,
                turret: mounts.turret_for(index),
                chain: mounts.chain(index, frame),
            }
        }
        fn box_top(&mut self, model: &Self::Model, animation: usize, frame: u32) -> [f32; 3] {
            model.box_top(animation, frame)
        }
        fn sound_frame(&mut self, model: &Self::Model) -> u32 {
            model.graphics.fields(model.handle).map_or(0, |g| g.sound1_frames[0])
        }
        fn commit(&mut self, record: &Record) {
            record.commit();
        }
    }

    pub(crate) fn line_blocked_with_blocker(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> LineResult {
        line_for(owner, unit, target, LineCheck::Shot, sim_world)
    }

    pub(crate) fn range_blocked(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool {
        line_for(owner, unit, target, LineCheck::Range, sim_world).blocked
    }

    fn line_for(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        check: LineCheck,
        sim_world: &crate::World,
    ) -> LineResult {
        line_to_unit_blocked(
            &mut Game::for_owner(owner),
            unit,
            target,
            check,
            |_, x, y, height, bare| crate::units::uu_ffi::tile_top_above_in(owner, [x, y], height, bare, sim_world),
            sim_world,
        )
    }
}

#[cfg(test)]
#[path = "uu_line_tests.rs"]
pub(super) mod tests;
