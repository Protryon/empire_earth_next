//! Only the flight state needed by the standalone scheduler. Numeric
//! fields are stored verbatim, including the last pre-impact position.
use super::*;
use crate::ids::UnitId;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};
use ee_data::tables::EeDataGraphicEffectFields;

fn point(file: &mut MemoryBuffer) -> Result<Ge3DPoint> {
    Ok(Ge3DPoint::new(file.read_f32()?, file.read_f32()?, file.read_f32()?))
}

fn finite(p: Ge3DPoint) -> bool {
    [p.x, p.y, p.z].into_iter().all(f32::is_finite)
}

impl BeamClock {
    // The native tracer format stores age but clears impact_created on
    // load. Until its first step a linked beam can be past its threshold
    // with the impact still due. Keep ordinary 0/1 saves byte-identical.
    fn impact_tag(&self) -> Result<u8> {
        let passed = self.has_impact && self.age > 0. && self.age > self.impact_age;
        match (passed, self.impact_created) {
            (false, false) => Ok(0),
            (true, true) => Ok(1),
            (true, false) => Ok(2),
            (false, true) => Err(Error::Failed),
        }
    }
}

impl Projectile {
    fn check(&self, fields: &EeDataGraphicEffectFields, linked: Option<GraphicEffectId>) -> Result<()> {
        if self.impact.map(|i| i.graphic) != linked || self.impact.is_some_and(|i| !finite(i.point)) {
            return Err(Error::Failed);
        }
        match (self.clock, fields.mKind) {
            (ProjectileClock::Shot(s), 0x21 | 0x26) => {
                if self.victim.is_none() || !(0.0..=1.0).contains(&s.position) || !s.speed.is_finite() || s.speed <= 0.
                {
                    return Err(Error::Failed);
                }
                if let Some(i) = self.impact {
                    let d = i.path.direction;
                    if !finite(i.path.start)
                        || ![d.x, d.y, d.z].into_iter().all(f32::is_finite)
                        || s.speed != ShotFlight::launch(&i.path, fields.mDuration).speed
                        || i.path.point_at(s.position) != i.point
                    {
                        return Err(Error::Failed);
                    }
                }
            }
            (ProjectileClock::Beam(b), 0x40) => {
                if !(0.0..=1.0).contains(&b.age)
                    || !b.hit_age.is_finite()
                    || !b.impact_age.is_finite()
                    || b.timed == fields.mFlag1
                    || b.duration != fields.mDuration
                    || (b.timed && b.duration == 0)
                    || b.hit_age != fields.mParam5
                    || b.impact_age != fields.mParam7
                    || b.has_impact != linked.is_some()
                    || (!b.timed && b.age != 0.)
                {
                    return Err(Error::Failed);
                }
            }
            _ => return Err(Error::Failed),
        }
        Ok(())
    }

    pub(in crate::world::effect_store) fn write_flight(
        &self,
        file: &mut MemoryBuffer,
        fields: &EeDataGraphicEffectFields,
        linked: Option<GraphicEffectId>,
    ) -> Result<()> {
        self.check(fields, linked)?;
        match self.clock {
            ProjectileClock::Shot(s) => {
                file.write_f32(s.position)?;
                file.write_f32(s.speed)?;
            }
            ProjectileClock::Beam(b) => {
                file.write_f32(b.age)?;
                file.write_u8(b.impact_tag()?)?;
            }
        }
        if let Some(i) = self.impact {
            for v in [i.point.x, i.point.y, i.point.z] {
                file.write_f32(v)?;
            }
            if !self.is_beam() {
                let Ge3DLine { start, direction: d } = i.path;
                for v in [start.x, start.y, start.z, d.x, d.y, d.z] {
                    file.write_f32(v)?;
                }
            }
        }
        Ok(())
    }

    pub(in crate::world::effect_store) fn read_flight(
        file: &mut MemoryBuffer,
        fields: &EeDataGraphicEffectFields,
        linked: Option<GraphicEffectId>,
        attachment: UnitId,
        target: Option<UnitId>,
    ) -> Result<Self> {
        let clock = match fields.mKind {
            0x21 | 0x26 if target.is_none() => {
                ProjectileClock::Shot(ShotFlight { position: file.read_f32()?, speed: file.read_f32()? })
            }
            0x40 => {
                let age = file.read_f32()?;
                let tag = file.read_u8()?;
                let beam = Tracer { age, timed: !fields.mFlag1, impact_created: tag == 1, ..Default::default() };
                let clock = ProjectileClock::beam(&beam, fields, linked.is_some());
                let ProjectileClock::Beam(b) = clock else { return Err(Error::Failed) };
                if b.impact_tag()? != tag {
                    return Err(Error::Failed);
                }
                clock
            }
            _ => return Err(Error::Failed),
        };
        let mut flight = clock.bind(Some(attachment), target);
        if linked.is_some() {
            let at = point(file)?;
            let path = if flight.is_beam() {
                Ge3DLine::default()
            } else {
                let start = point(file)?;
                let d = point(file)?;
                Ge3DLine { start, direction: GeVector { x: d.x, y: d.y, z: d.z } }
            };
            flight = flight.with_impact(linked, path, at, at);
        }
        flight.check(fields, linked)?;
        Ok(flight)
    }
}
