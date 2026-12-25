//! Wheels and orbitals are children of the shared model, even while the
//! unit displays a different animation. Save their angles in model order.
//! The target supplies the child models, wheel radii and orbital speeds.
use super::{models::Catalog, BTreeMap, FsFile, FsWrite, MemoryBuffer, Row, SavedUnitId, World};
use crate::{
    ids::StatsHandle,
    units::cu_life::GraphicComponents,
    world::{unit_fields::EeUnitsComplexUnitFields, Unit},
};
use ee_base::fs::{self, Error};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Angles {
    digest: u64,
    orbitals: Vec<f32>,
    wheels: Vec<f32>,
}

impl Angles {
    pub(super) fn capture(
        catalog: &mut Catalog,
        world: &World,
        unit: &Unit,
    ) -> Result<Option<Box<Self>>, &'static str> {
        let c = &unit.complex;
        if c.num_orbitals as usize != c.orbitals.len() || c.num_wheels as usize != c.wheels.len() {
            return Err("inconsistent moving part counts");
        }
        if c.orbitals.is_empty() && c.wheels.is_empty() {
            return Ok(None);
        }
        let (digest, parts) = catalog.parts(world, unit.unit.stats)?;
        Self::from_parts(c, digest, parts).map(Box::new).map(Some)
    }

    fn from_parts(
        c: &EeUnitsComplexUnitFields,
        digest: u64,
        mut parts: GraphicComponents,
    ) -> Result<Self, &'static str> {
        let saved = Self {
            digest,
            orbitals: c.orbitals.iter().map(|o| o.angle).collect(),
            wheels: c.wheels.iter().map(|w| w.angle).collect(),
        };
        saved.populate(digest, &mut parts)?;
        if parts.orbitals != c.orbitals || parts.wheels != c.wheels {
            return Err("moving parts disagree with unit graphic");
        }
        Ok(saved)
    }

    pub(super) fn resolve(
        &self,
        catalog: &mut Catalog,
        world: &World,
        stats: Option<StatsHandle>,
    ) -> Result<GraphicComponents, &'static str> {
        let (digest, mut parts) = catalog.parts(world, stats)?;
        self.populate(digest, &mut parts)?;
        Ok(parts)
    }

    fn populate(&self, digest: u64, parts: &mut GraphicComponents) -> Result<(), &'static str> {
        if self.digest != digest
            || parts.orbitals.len() != self.orbitals.len()
            || parts.wheels.len() != self.wheels.len()
        {
            return Err("moving part geometry mismatch");
        }
        if self.orbitals.iter().chain(&self.wheels).any(|angle| !angle.is_finite()) {
            return Err("invalid moving part angle");
        }
        for (part, &angle) in parts.orbitals.iter_mut().zip(&self.orbitals) {
            part.angle = angle;
        }
        for (part, &angle) in parts.wheels.iter_mut().zip(&self.wheels) {
            part.angle = angle;
        }
        Ok(())
    }

    fn write(&self, file: &mut MemoryBuffer) -> fs::Result<()> {
        file.write_u32(self.digest as u32)?;
        file.write_u32((self.digest >> 32) as u32)?;
        for angles in [&self.orbitals, &self.wheels] {
            file.write_u32(angles.len() as u32)?;
            for &angle in angles {
                file.write_f32(angle)?;
            }
        }
        Ok(())
    }

    fn read(file: &mut MemoryBuffer) -> fs::Result<Self> {
        let digest = u64::from(file.read_u32()?) | (u64::from(file.read_u32()?) << 32);
        let mut angles = || {
            let count = file.read_u32()? as usize;
            if count > file.length().saturating_sub(file.position() as usize) / 4 {
                return Err(Error::Failed);
            }
            let mut values = Vec::new();
            for _ in 0..count {
                let angle = file.read_f32()?;
                if !angle.is_finite() {
                    return Err(Error::Failed);
                }
                values.push(angle);
            }
            Ok(values)
        };
        let orbitals = angles()?;
        let wheels = angles()?;
        if orbitals.is_empty() && wheels.is_empty() {
            return Err(Error::Failed);
        }
        Ok(Self { digest, orbitals, wheels })
    }
}

pub(super) fn write(rows: &BTreeMap<SavedUnitId, Row>, count: u32, file: &mut MemoryBuffer) -> fs::Result<()> {
    file.write_u32(count)?;
    for (&id, row) in rows {
        let Some(angles) = &row.angles else { continue };
        file.write_u32(id.raw())?;
        angles.write(file)?;
    }
    Ok(())
}

pub(super) fn read(rows: &mut BTreeMap<SavedUnitId, Row>, file: &mut MemoryBuffer) -> fs::Result<()> {
    let count = file.read_u32()? as usize;
    if count == 0 || count > rows.len() {
        return Err(Error::Failed);
    }
    let mut previous = None;
    for _ in 0..count {
        let id = SavedUnitId::new(file.read_u32()?);
        let row = rows.get_mut(&id).ok_or(Error::Failed)?;
        if previous.is_some_and(|prev| prev >= id) || row.idle.is_none() {
            return Err(Error::Failed);
        }
        row.angles = Some(Box::new(Angles::read(file)?));
        previous = Some(id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        geom::catalog::ModelId,
        world::unit_fields::{EeUnitsOrbital, EeUnitsWheel},
    };

    #[test]
    fn the_destination_supplies_the_part_handles_but_not_the_angles() {
        let orbit = EeUnitsOrbital { model: ModelId::from_raw(3), speed: 1.5, angle: -1.125 };
        let wheel = EeUnitsWheel { model: ModelId::from_raw(4), radius: 2.0, angle: 4.5 };
        let source = EeUnitsComplexUnitFields {
            num_orbitals: 1,
            orbitals: vec![orbit],
            num_wheels: 1,
            wheels: vec![wheel],
            ..Default::default()
        };
        let mut parts = GraphicComponents {
            orbitals: vec![EeUnitsOrbital { angle: 0.0, ..orbit }],
            wheels: vec![EeUnitsWheel { angle: 0.0, ..wheel }],
            ..Default::default()
        };
        let digest = 0x3020_1001_f01d;
        let a = Angles::from_parts(&source, digest, parts.clone()).unwrap();
        let mut f = MemoryBuffer::new(256, true, 1);
        a.write(&mut f).unwrap();
        let bytes = f.contents();
        let decode = |slice: &[u8]| Angles::read(&mut MemoryBuffer::over(slice.into(), 256, true));
        for n in 0..bytes.len() {
            assert!(decode(&bytes[..n]).is_err());
        }
        let a = decode(bytes).unwrap();
        parts.wheels[0].radius = 3.0;
        assert!(Angles::from_parts(&source, digest, parts.clone()).is_err());
        parts.wheels[0].radius = 2.0;
        parts.orbitals[0].model = ModelId::from_raw(10);
        parts.wheels[0].model = ModelId::from_raw(17);
        assert!(a.populate(digest + 1, &mut parts).is_err());
        a.populate(digest, &mut parts).unwrap();
        assert_eq!(parts.orbitals[0], EeUnitsOrbital { model: ModelId::from_raw(10), ..orbit });
        assert_eq!(parts.wheels[0], EeUnitsWheel { model: ModelId::from_raw(17), ..wheel });
        parts.wheels.clear();
        assert!(a.populate(digest, &mut parts).is_err());
        for (offset, word) in [(8, u32::MAX), (12, f32::NAN.to_bits()), (16, u32::MAX), (20, f32::INFINITY.to_bits())] {
            let mut bad = bytes.to_vec();
            bad[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
            assert!(decode(&bad).is_err());
        }
        assert!(decode(&[0; 16]).is_err());
    }
}
