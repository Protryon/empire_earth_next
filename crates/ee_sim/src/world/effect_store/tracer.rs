//! Tracer beam geometry, saved state and tick events. The caller supplies the
//! endpoints before each step and applies impact before hit, even on expiry.

use crate::world::graphic_effects::{GraphicEffectId, GraphicKind};
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation, GeVector};
use ee_base::math::um::{um_arccos, um_arctan2};

/// Geometry captured under the same borrow that checks unit admission.
/// Weapon tags and the sampled attack point are resolved later, after the
/// attachment is retained, so the original capture order is preserved.
#[derive(Clone, Copy)]
pub enum ProjectileLaunch {
    Beam { tag: i32 },
    Shot { target: ShotTarget, color: [f32; 3] },
}

#[derive(Clone, Copy)]
pub struct ShotTarget {
    location: GeTransformation,
    scale: f32,
}

impl ShotTarget {
    pub fn endpoint(self, tagged: bool, sampled: Ge3DPoint) -> Ge3DPoint {
        let mut location = self.location;
        if tagged {
            crate::geom::tags::scale(&mut location, self.scale);
        }
        location.apply_point(sampled)
    }
}

impl ProjectileLaunch {
    pub fn prepare(
        world: &crate::World,
        entry: super::EffectEntry,
        kind: GraphicKind,
        from: Option<&crate::world::UnitView<'_>>,
        to: Option<&crate::world::UnitView<'_>>,
    ) -> Option<Self> {
        use super::EffectEntry::{BetweenUnits, UnitToPoint};
        match (entry, kind) {
            (UnitToPoint | BetweenUnits, GraphicKind::TRACER_BEAM) => {
                let shooter = from.expect("beam source").complex_unit_in(world).expect("beam shooter");
                Some(Self::Beam { tag: shooter.complex_fields().weapon_tag_point as i32 })
            }
            (BetweenUnits, GraphicKind::TRACERS | GraphicKind::SHELLS) => {
                let target = to.expect("shot target").complex_unit_in(world).expect("complex target");
                Some(Self::Shot {
                    target: ShotTarget {
                        location: GeTransformation { m: target.transform() },
                        scale: target.model_scale(),
                    },
                    color: from.expect("shot source").player_in(world).map_or([0.0; 3], |p| p.color()),
                })
            }
            _ => None,
        }
    }
}

/// The shot or shell holds its victim as its attachment. A beam holds the
/// shooter there and has a second reference to its victim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileHit {
    Shot,
    Beam,
}

/// Position and speed are both saved. For new shots the owner must supply
/// the actual weapon tag and sampled model endpoint in the launch path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotFlight {
    pub position: f32,
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShotStep {
    Travel(Ge3DPoint),
    Hit(ProjectileHit),
    Expand,
    Finished,
}

impl ShotFlight {
    pub fn launch(path: &Ge3DLine, duration: u32) -> Self {
        let speed = (duration as f32 * 0.00001) / path.direction.magnitude();
        Self { position: 0.0, speed }
    }

    /// Crossing the endpoint hits at the previous position. An exact
    /// landing still travels for this tick. Pulse cannon balls never hit.
    pub fn step(&mut self, path: &Ge3DLine, tick_time: f32, pulse_ball: bool) -> ShotStep {
        self.advance(tick_time, pulse_ball).project(path)
    }

    fn advance(&mut self, tick_time: f32, pulse_ball: bool) -> ShotFrame {
        self.position += tick_time * self.speed;
        let phase = if self.position <= 1.0 {
            ShotPhase::Travel
        } else if !pulse_ball {
            ShotPhase::Hit
        } else if self.position < 1.5 {
            ShotPhase::Expand
        } else {
            ShotPhase::Finished
        };
        ShotFrame { position: self.position, phase }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ShotPhase {
    Travel,
    Hit,
    Expand,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotFrame {
    pub position: f32,
    phase: ShotPhase,
}

impl ShotFrame {
    pub fn project(self, path: &Ge3DLine) -> ShotStep {
        match self.phase {
            ShotPhase::Travel => ShotStep::Travel(path.point_at(self.position)),
            ShotPhase::Hit => ShotStep::Hit(ProjectileHit::Shot),
            ShotPhase::Expand => ShotStep::Expand,
            ShotPhase::Finished => ShotStep::Finished,
        }
    }
}

/// `Aim`'s result: the beam's transformation (`SetTransformation`) and length (`mLength`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BeamAim {
    pub transform: GeTransformation,
    pub length: f32,
}

fn lerp(from: Ge3DPoint, to: Ge3DPoint, f: f32) -> Ge3DPoint {
    Ge3DPoint { x: (to.x - from.x) * f + from.x, y: (to.y - from.y) * f + from.y, z: (to.z - from.z) * f + from.z }
}

/// `Aim` from `start` to `end` at `age`: `grow` and `shrink` are the effect's params 5 and 6.
pub fn aim(start: Ge3DPoint, end: Ge3DPoint, age: f32, grow: f32, shrink: f32) -> BeamAim {
    let mut start = start;
    let mut end = end;
    if grow > 0.0 && age < grow {
        end = lerp(start, end, age / grow);
    }
    if shrink > 0.0 && shrink < age {
        start = lerp(start, end, (age - shrink) / (1.0 - shrink));
    }
    let mut d = GeVector { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z };
    let length = d.magnitude();
    d = GeVector { x: 0.5 * d.x, y: 0.5 * d.y, z: 0.5 * d.z };
    start.x += d.x;
    start.y += d.y;
    start.z += d.z;
    d.normalize();
    let yaw = um_arctan2(-d.x, d.y);
    let pitch = um_arccos(-d.z) - std::f32::consts::FRAC_PI_2;
    let mut t = GeTransformation::default();
    t.m[0][3] = start.x;
    t.m[1][3] = start.y;
    t.m[2][3] = start.z;
    t.set_orientation(RotationOrder::Ypr, yaw, pitch, 0.0);
    t.m[3] = [0.0, 0.0, 0.0, 1.0];
    BeamAim { transform: t, length }
}

/// `EEE3DTracerBeam`'s state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tracer {
    /// `mTargetPoint`: on the target's model, or the fixed point (saved)
    pub target_point: Ge3DPoint,
    /// `mScroll`: the texture's offset (saved)
    pub scroll: f32,
    /// `mAge`: 0..1 over the duration for a timed beam (saved)
    pub age: f32,
    /// `mLength`: `Aim`'s (saved)
    pub length: f32,
    /// `mWidth` (saved)
    pub width: f32,
    /// `mIsTimed` (saved)
    pub timed: bool,
    /// `mIsImpactCreated`
    pub impact_created: bool,
    /// `weapon_tag_point`: the shooter's (saved from 0.250)
    pub weapon_tag_point: i32,
}

/// What the beam's tick reads: the tick, the graphic effect's params 1-5 and 7 (the scroll's rate, the width's rate,
/// its restart and its top, the hit's age, the impact's age), its duration, whether it has a linked (impact) effect
/// and whether the beam has a target unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TracerTick {
    pub tick_time: f32,
    pub scroll_rate: f32,
    pub width_rate: f32,
    pub restart_width: f32,
    pub max_width: f32,
    pub hit_age: f32,
    pub impact_age: f32,
    pub duration: u32,
    pub has_impact: bool,
    pub has_target: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TracerEvents {
    pub impact: bool,
    pub hit: Option<ProjectileHit>,
    pub finished: bool,
}

/// A beam's deadline is determined by normalized age. Keep the repeated
/// f32 additions, including the inclusive double hit at an exact boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamClock {
    age: f32,
    timed: bool,
    impact_created: bool,
    duration: u32,
    hit_age: f32,
    impact_age: f32,
    has_impact: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamFrame {
    age: f32,
    impact_created: bool,
    events: TracerEvents,
}

impl BeamClock {
    pub fn new(beam: &Tracer, tick: &TracerTick) -> Self {
        Self {
            age: beam.age,
            timed: beam.timed,
            impact_created: beam.impact_created,
            duration: tick.duration,
            hit_age: tick.hit_age,
            impact_age: tick.impact_age,
            has_impact: tick.has_impact,
        }
    }

    fn advance(&mut self, elapsed: f32) -> BeamFrame {
        let mut events = TracerEvents::default();
        if self.timed {
            let previous = self.age;
            self.age += elapsed / self.duration as f32;
            if self.has_impact && !self.impact_created && self.age > self.impact_age {
                events.impact = true;
                self.impact_created = true;
            }
            if previous <= self.hit_age && self.hit_age <= self.age {
                events.hit = Some(ProjectileHit::Beam);
            }
            events.finished = self.age > 1.0;
        }
        BeamFrame { age: self.age, impact_created: self.impact_created, events }
    }
}

/// Created from the initialized effect, or the saved values on load.
/// Aim and target replacement do not change an admitted deadline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjectileClock {
    Shot(ShotFlight),
    Beam(BeamClock),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjectileFrame {
    Shot(ShotFrame),
    Beam(BeamFrame),
}

/// A scheduled activation for linked graphic 1. A shot uses its last
/// in-flight position; a beam uses the target's current transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkedImpact {
    pub graphic: GraphicEffectId,
    point: Ge3DPoint,
    target: Option<crate::ids::UnitId>,
}

impl LinkedImpact {
    /// Shots and point beams have no endpoint to resolve during aiming.
    pub fn fixed_position(self) -> Option<Ge3DPoint> {
        self.target.is_none().then_some(self.point)
    }

    pub fn position_in(self, world: &crate::World) -> Option<Ge3DPoint> {
        let Some(id) = self.target else { return Some(self.point) };
        let target = crate::world::UnitView::from_world_id(world, id)?.complex_unit_in(world)?;
        Some(GeTransformation { m: target.transform() }.apply_point(self.point))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ImpactPath {
    graphic: GraphicEffectId,
    point: Ge3DPoint,
    path: Ge3DLine,
}

/// The manager owns the unit references. The simulation keeps the exact
/// victim generation alongside the clock through load repair and swaps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projectile {
    clock: ProjectileClock,
    victim: Option<crate::ids::UnitId>,
    impact: Option<ImpactPath>,
}

impl Projectile {
    #[cfg(not(test))]
    pub(super) fn is_beam(&self) -> bool {
        matches!(self.clock, ProjectileClock::Beam(_))
    }

    /// Seed from the loaded transform as well as the path. A shot can
    /// cross its endpoint on its first tick after load.
    pub fn with_impact(
        mut self,
        graphic: Option<GraphicEffectId>,
        path: Ge3DLine,
        position: Ge3DPoint,
        target: Ge3DPoint,
    ) -> Self {
        let point = match self.clock {
            ProjectileClock::Shot(_) => position,
            ProjectileClock::Beam(_) => target,
        };
        self.impact = graphic.map(|graphic| ImpactPath { graphic, point, path });
        self
    }

    fn linked_impact(&mut self, frame: ProjectileFrame) -> Option<LinkedImpact> {
        let impact = self.impact.as_mut()?;
        let target = match frame {
            ProjectileFrame::Shot(shot) if shot.phase == ShotPhase::Travel => {
                impact.point = impact.path.point_at(shot.position);
                return None;
            }
            ProjectileFrame::Shot(shot) if shot.phase == ShotPhase::Hit => None,
            ProjectileFrame::Beam(beam) if beam.events.impact => self.victim,
            _ => return None,
        };
        Some(LinkedImpact { graphic: impact.graphic, point: impact.point, target })
    }

    pub(super) fn rebind(&mut self, attachment: Option<crate::ids::UnitId>, beam_target: Option<crate::ids::UnitId>) {
        self.victim = self.clock.bind(attachment, beam_target).victim;
    }

    pub(super) fn advance(
        &mut self,
        elapsed: f32,
    ) -> (ProjectileFrame, Option<crate::ids::UnitId>, Option<LinkedImpact>) {
        let frame = self.clock.advance(elapsed);
        let hit = self.victim.filter(|_| frame.hit(true).is_some());
        (frame, hit, self.linked_impact(frame))
    }
}

impl ProjectileClock {
    pub fn bind(self, attachment: Option<crate::ids::UnitId>, beam_target: Option<crate::ids::UnitId>) -> Projectile {
        let victim = match self {
            Self::Shot(_) => attachment,
            Self::Beam(_) => beam_target,
        };
        Projectile { clock: self, victim, impact: None }
    }
    pub(super) fn beam(beam: &Tracer, fields: &ee_data::tables::EeDataGraphicEffectFields, has_impact: bool) -> Self {
        Self::Beam(BeamClock::new(
            beam,
            &TracerTick {
                duration: fields.duration,
                hit_age: fields.param5,
                impact_age: fields.param7,
                has_impact,
                ..Default::default()
            },
        ))
    }

    /// Admission follows setup (or file load), even if setup reported a
    /// media error. Use the record's kind, since a borrowed table row can
    /// revert to a different kind after construction.
    pub fn admit(
        kind: GraphicKind,
        shot: ShotFlight,
        beam: &Tracer,
        table: &crate::world::graphic_effects::GraphicEffects,
        graphic: Option<GraphicEffectId>,
    ) -> Option<Self> {
        match kind {
            GraphicKind::TRACERS | GraphicKind::SHELLS => Some(Self::Shot(shot)),
            GraphicKind::TRACER_BEAM => Some(
                graphic
                    .and_then(|id| table.read(id, |row| Self::beam(beam, &row.fields, row.linked_id(0).is_some())))
                    .unwrap_or_else(|| Self::Beam(BeamClock::new(beam, &TracerTick::default()))),
            ),
            _ => None,
        }
    }

    pub(super) fn advance(&mut self, elapsed: f32) -> ProjectileFrame {
        match self {
            Self::Shot(shot) => ProjectileFrame::Shot(shot.advance(elapsed, false)),
            Self::Beam(beam) => ProjectileFrame::Beam(beam.advance(elapsed)),
        }
    }
}

impl ProjectileFrame {
    /// A beam can lose its target between admission and impact.
    pub fn hit(self, has_target: bool) -> Option<ProjectileHit> {
        match self {
            Self::Shot(shot) if shot.phase == ShotPhase::Hit => Some(ProjectileHit::Shot),
            Self::Beam(beam) if has_target => beam.events.hit,
            _ => None,
        }
    }

    pub fn finished(self) -> bool {
        match self {
            Self::Shot(shot) => shot.phase == ShotPhase::Hit,
            Self::Beam(beam) => beam.events.finished,
        }
    }
}

impl Tracer {
    /// Reset the lifetime while keeping the endpoints chosen by the caller.
    pub fn restart(&mut self) {
        self.age = 0.0;
        self.timed = false;
        self.impact_created = false;
        self.scroll = 0.0;
    }

    pub fn set_up(&mut self, continuous: bool, initial_width: f32) {
        self.timed = !continuous;
        self.width = initial_width;
    }

    /// Advance after aiming. An exact landing on the hit threshold also
    /// qualifies on the following tick. Impact and expiry are strict.
    pub fn step(&mut self, t: &TracerTick) -> TracerEvents {
        let frame = BeamClock::new(self, t).advance(t.tick_time);
        self.project(t, frame)
    }

    pub fn project(&mut self, t: &TracerTick, frame: BeamFrame) -> TracerEvents {
        let mut length = self.length;
        if length < 1.0 {
            length = 1.0;
        }
        self.scroll += (t.tick_time * t.scroll_rate) / length;
        if self.scroll > 1.0 {
            self.scroll -= 1.0;
        }
        if self.scroll < 0.0 {
            self.scroll += 1.0;
        }
        self.width += t.tick_time * t.width_rate;
        if self.width > t.max_width {
            self.width = t.restart_width;
        }
        self.age = frame.age;
        self.impact_created = frame.impact_created;
        let mut events = frame.events;
        if !t.has_target {
            events.hit = None;
        }
        events
    }
}

#[cfg(not(test))]
#[path = "flight_checkpoint.rs"]
mod checkpoint;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_beam_lies_along_its_middle() {
        let a = aim(Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 }, Ge3DPoint { x: 0.0, y: 4.0, z: 1.0 }, 0.5, 0.0, 0.0);
        assert_eq!(a.length, 4.0);
        assert_eq!([a.transform.m[0][3], a.transform.m[1][3], a.transform.m[2][3]], [0.0, 2.0, 1.0]);
        assert_eq!(a.transform.m[3], [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn the_beam_grows_then_shrinks() {
        let s = Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 };
        let e = Ge3DPoint { x: 0.0, y: 8.0, z: 0.0 };
        assert_eq!(aim(s, e, 0.25, 0.5, 0.0).length, 4.0);
        assert_eq!(aim(s, e, 0.75, 0.0, 0.5).length, 4.0);
    }

    fn tick() -> TracerTick {
        TracerTick {
            tick_time: 100.0,
            scroll_rate: 0.01,
            width_rate: 0.001,
            restart_width: 0.05,
            max_width: 0.3,
            hit_age: 0.55,
            impact_age: 0.25,
            duration: 1000,
            has_impact: true,
            has_target: true,
        }
    }

    #[test]
    fn scroll_and_width() {
        let mut beam = Tracer { length: 0.5, width: 0.1, ..Default::default() };
        let t = tick();
        assert_eq!(beam.step(&t), TracerEvents::default());
        assert_eq!(beam.age, 0.0);
        assert_eq!(beam.scroll, 1.0);
        assert_eq!(beam.width, 0.1f32 + 100.0 * 0.001);
        beam.length = 4.0;
        beam.scroll = 0.9;
        beam.width = 0.29;
        beam.step(&t);
        assert_eq!(beam.scroll, (100.0f32 * 0.01) / 4.0 + 0.9 - 1.0);
        assert_eq!(beam.width, 0.05);
    }

    #[test]
    fn timed_beam_places_impact_then_hits_and_ends() {
        let mut beam = Tracer { timed: true, ..Default::default() };
        let t = tick();
        let seen: Vec<_> = (0..12).map(|_| beam.step(&t)).collect();
        assert!(seen[2].impact);
        assert_eq!(seen.iter().filter(|e| e.impact).count(), 1);
        assert_eq!(seen[5].hit, Some(ProjectileHit::Beam));
        assert_eq!(seen.iter().filter(|e| e.hit.is_some()).count(), 1);
        assert!(seen[10].finished);
        assert!(seen[..9].iter().all(|e| !e.finished));
    }

    #[test]
    fn only_hit_uses_inclusive_thresholds() {
        let mut beam = Tracer { timed: true, ..Default::default() };
        let t = TracerTick { hit_age: 0.5, tick_time: 250.0, ..tick() };
        assert_eq!(beam.step(&t), TracerEvents::default());
        assert_eq!(beam.step(&t), TracerEvents { impact: true, hit: Some(ProjectileHit::Beam), finished: false });
        assert_eq!(beam.age, 0.5);
        assert_eq!(beam.step(&t).hit, Some(ProjectileHit::Beam));
        assert!(!beam.step(&t).finished);
        assert!(beam.step(&t).finished);
    }

    #[test]
    fn no_target_or_linked_effect() {
        let mut beam = Tracer { timed: true, ..Default::default() };
        let t = TracerTick { has_target: false, has_impact: false, ..tick() };
        for _ in 0..12 {
            let events = beam.step(&t);
            assert!(events.hit.is_none() && !events.impact);
        }
    }
}
