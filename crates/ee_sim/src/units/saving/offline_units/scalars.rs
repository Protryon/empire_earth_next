//! Timers and movement values that can survive an action change. Preserve
//! float bits because a signed zero compares equal in the idle record check.
use super::{EeUnitsComplexUnitFields, Error, FsFile, FsWrite, MemoryBuffer, Result};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Scalars {
    graze_time: u32,
    grow_time: u32,
    growth: Option<u32>,
    color: Option<[u32; 3]>,
    velocity_floor: u32,
    collision_delay: u32,
    launch_yaw: u32,
    opacity: u32,
    regrowing: bool,
    pub(super) prior_attackers: u32,
}

impl Scalars {
    pub(super) fn capture(cx: &EeUnitsComplexUnitFields, base: Option<u32>) -> std::result::Result<Self, &'static str> {
        if ![cx.growth, cx.f21c, cx.f24c, cx.launch_yaw, cx.opacity].into_iter().all(f32::is_finite) {
            return Err("invalid unit growth or motion");
        }
        let growth = cx.growth.to_bits();
        let color = [cx.color.red, cx.color.green, cx.color.blue];
        if !color.into_iter().all(f32::is_finite) {
            return Err("invalid unit color");
        }
        let color = color.map(f32::to_bits);
        Ok(Self {
            graze_time: cx.graze_time,
            grow_time: cx.grow_time,
            growth: base.is_some_and(|bits| bits != growth).then_some(growth),
            color: base.is_some_and(|bits| [bits; 3] != color).then_some(color),
            velocity_floor: cx.f21c.to_bits(),
            collision_delay: cx.f24c.to_bits(),
            launch_yaw: cx.launch_yaw.to_bits(),
            opacity: cx.opacity.to_bits(),
            regrowing: cx.is_regrowing,
            prior_attackers: 0,
        })
    }

    pub(super) fn apply(self, fields: &mut EeUnitsComplexUnitFields) {
        fields.graze_time = self.graze_time;
        fields.grow_time = self.grow_time;
        if let Some(bits) = self.growth {
            fields.growth = f32::from_bits(bits);
        }
        if let Some(bits) = self.color {
            [fields.color.red, fields.color.green, fields.color.blue] = bits.map(f32::from_bits);
        }
        fields.f21c = f32::from_bits(self.velocity_floor);
        fields.f24c = f32::from_bits(self.collision_delay);
        fields.launch_yaw = f32::from_bits(self.launch_yaw);
        fields.opacity = f32::from_bits(self.opacity);
        fields.is_regrowing = self.regrowing;
        fields.num_attackers = self.prior_attackers;
    }

    fn mask(self) -> u8 {
        u8::from(self.graze_time != 0)
            | u8::from(self.grow_time != 0) << 1
            | u8::from(self.growth.is_some()) << 2
            | u8::from(self.velocity_floor != 0) << 3
            | u8::from(self.collision_delay != 0) << 4
            | u8::from(self.launch_yaw != 0) << 5
            | u8::from(self.opacity != 0) << 6
            | u8::from(self.regrowing) << 7
    }

    pub(super) fn write(self, file: &mut MemoryBuffer) -> Result<()> {
        let mask = self.mask();
        // The existing zero mask introduces a nonzero attacker count.
        // A zero count there was invalid. Use that pair to distinguish a
        // color override, followed by the actual count and the same mask.
        if let Some(color) = self.color {
            file.write_u8(0)?;
            file.write_u32(0)?;
            for bits in color {
                file.write_u32(bits)?;
            }
            file.write_u32(self.prior_attackers)?;
        } else if self.prior_attackers != 0 {
            file.write_u8(0)?;
            file.write_u32(self.prior_attackers)?;
        }
        file.write_u8(mask)?;
        let values = [
            self.graze_time,
            self.grow_time,
            self.growth.unwrap_or_default(),
            self.velocity_floor,
            self.collision_delay,
            self.launch_yaw,
            self.opacity,
        ];
        for (index, bits) in values.into_iter().enumerate() {
            if mask & (1 << index) != 0 {
                file.write_u32(bits)?;
            }
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, base: Option<u32>) -> Result<Self> {
        let mut mask = file.read_u8()?;
        let mut prior_attackers = 0;
        let mut color = None;
        if mask == 0 {
            prior_attackers = file.read_u32()?;
            if prior_attackers == 0 {
                let rgb = [file.read_u32()?, file.read_u32()?, file.read_u32()?];
                if base.is_none_or(|bits| rgb == [bits; 3]) || !rgb.map(f32::from_bits).into_iter().all(f32::is_finite)
                {
                    return Err(Error::Failed);
                }
                color = Some(rgb);
                prior_attackers = file.read_u32()?;
            }
            mask = file.read_u8()?;
        }
        let mut next = |flag: u8| (mask & flag != 0).then(|| file.read_u32()).transpose();
        let saved = Self {
            graze_time: next(1)?.unwrap_or_default(),
            grow_time: next(2)?.unwrap_or_default(),
            growth: next(4)?,
            color,
            velocity_floor: next(8)?.unwrap_or_default(),
            collision_delay: next(16)?.unwrap_or_default(),
            launch_yaw: next(32)?.unwrap_or_default(),
            opacity: next(64)?.unwrap_or_default(),
            regrowing: mask & 128 != 0,
            prior_attackers,
        };
        if mask != saved.mask()
            || saved
                .growth
                .is_some_and(|bits| base.is_none_or(|default| default == bits) || !f32::from_bits(bits).is_finite())
            || !f32::from_bits(saved.velocity_floor).is_finite()
            || !f32::from_bits(saved.collision_delay).is_finite()
            || !f32::from_bits(saved.launch_yaw).is_finite()
            || !f32::from_bits(saved.opacity).is_finite()
        {
            return Err(Error::Failed);
        }
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_do_not_extend_status_and_growth_has_one_owner() {
        let mut cx = EeUnitsComplexUnitFields::default();
        assert_eq!(Scalars::capture(&cx, Some(0)).unwrap(), Scalars::default());
        cx.growth = 1.;
        [cx.color.red, cx.color.green, cx.color.blue] = [1.; 3];
        assert_eq!(Scalars::capture(&cx, Some(1f32.to_bits())).unwrap(), Scalars::default());
        cx.growth = 0.75;
        assert_eq!(Scalars::capture(&cx, None).unwrap(), Scalars::default());
        cx.f21c = f32::INFINITY;
        assert!(Scalars::capture(&cx, Some(0)).is_err());
    }

    #[test]
    fn tint_can_coexist_with_attackers_but_cannot_override_flight_color() {
        let mut cx = EeUnitsComplexUnitFields::default();
        [cx.color.red, cx.color.green, cx.color.blue] = [0.2, 0.2, 1.0];
        cx.growth = 1.0;
        let base = Some(1f32.to_bits());
        assert_eq!(Scalars::capture(&cx, None).unwrap(), Scalars::default());
        let mut saved = Scalars::capture(&cx, base).unwrap();
        for count in [0, 9, u32::MAX] {
            saved.prior_attackers = count;
            let mut file = MemoryBuffer::new(64, true, 1);
            saved.write(&mut file).unwrap();
            let bytes = file.contents().to_vec();
            let read = |bytes: &[u8], default| Scalars::read(&mut MemoryBuffer::over(bytes.into(), 64, true), default);
            assert_eq!(read(&bytes, base).unwrap(), saved);
            assert!(read(&bytes, None).is_err());
            for len in 0..bytes.len() {
                assert!(read(&bytes[..len], base).is_err());
            }
            for bad in [f32::NAN, f32::INFINITY, 1.0] {
                let mut invalid = bytes.clone();
                invalid[5..17].copy_from_slice(&bad.to_le_bytes().repeat(3));
                assert!(read(&invalid, base).is_err());
            }
        }
    }

    #[test]
    fn reject_empty_unknown_redundant_and_nonfinite_values() {
        let decode = |mask, bits, base| {
            let mut file = MemoryBuffer::new(16, true, 1);
            file.write_u8(mask).unwrap();
            file.write_u32(bits).unwrap();
            Scalars::read(&mut MemoryBuffer::over(file.contents().into(), 16, true), base)
        };
        for mask in [0, 1, 2, 4, 8, 16, 32] {
            assert!(decode(mask, 0, Some(0)).is_err());
        }
        for mask in [4, 8, 16] {
            assert!(decode(mask, f32::NAN.to_bits(), Some(0)).is_err());
            assert!(decode(mask, f32::NEG_INFINITY.to_bits(), Some(0)).is_err());
        }
        assert!(decode(4, 1f32.to_bits(), None).is_err());
        assert!(decode(4, 1f32.to_bits(), Some(1f32.to_bits())).is_err());
        assert!(decode(4, 0, Some(1f32.to_bits())).is_ok());
    }
}
