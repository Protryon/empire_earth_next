//! Timers and movement values that can survive an action change. Preserve
//! float bits because a signed zero compares equal in the idle record check.
use super::{EeUnitsComplexUnitFields, Error, FsFile, FsWrite, MemoryBuffer, Result};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Scalars {
    graze_time: u32,
    grow_time: u32,
    growth: Option<u32>,
    velocity_floor: u32,
    collision_delay: u32,
    launch_yaw: u32,
    opacity: u32,
    regrowing: bool,
    pub(super) prior_attackers: u32,
}

impl Scalars {
    pub(super) fn capture(cx: &EeUnitsComplexUnitFields, base: Option<u32>) -> std::result::Result<Self, &'static str> {
        if ![cx.mGrowth, cx.mF21C, cx.mF24C, cx.mLaunchYaw, cx.mOpacity].into_iter().all(f32::is_finite) {
            return Err("invalid unit growth or motion");
        }
        let growth = cx.mGrowth.to_bits();
        Ok(Self {
            graze_time: cx.mGrazeTime,
            grow_time: cx.mGrowTime,
            growth: base.is_some_and(|bits| bits != growth).then_some(growth),
            velocity_floor: cx.mF21C.to_bits(),
            collision_delay: cx.mF24C.to_bits(),
            launch_yaw: cx.mLaunchYaw.to_bits(),
            opacity: cx.mOpacity.to_bits(),
            regrowing: cx.mIsRegrowing,
            prior_attackers: 0,
        })
    }

    pub(super) fn apply(self, fields: &mut EeUnitsComplexUnitFields) {
        fields.mGrazeTime = self.graze_time;
        fields.mGrowTime = self.grow_time;
        if let Some(bits) = self.growth {
            fields.mGrowth = f32::from_bits(bits);
        }
        fields.mF21C = f32::from_bits(self.velocity_floor);
        fields.mF24C = f32::from_bits(self.collision_delay);
        fields.mLaunchYaw = f32::from_bits(self.launch_yaw);
        fields.mOpacity = f32::from_bits(self.opacity);
        fields.mIsRegrowing = self.regrowing;
        fields.mNumAttackers = self.prior_attackers;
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
        // An empty mask was invalid in the original scalar block. Use it
        // as a prefix only when the native target has an independent count.
        if self.prior_attackers != 0 {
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
        if mask == 0 {
            prior_attackers = file.read_u32()?;
            if prior_attackers == 0 {
                return Err(Error::Failed);
            }
            mask = file.read_u8()?;
        }
        let mut next = |flag: u8| (mask & flag != 0).then(|| file.read_u32()).transpose();
        let saved = Self {
            graze_time: next(1)?.unwrap_or_default(),
            grow_time: next(2)?.unwrap_or_default(),
            growth: next(4)?,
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
        cx.mGrowth = 1.;
        assert_eq!(Scalars::capture(&cx, Some(1f32.to_bits())).unwrap(), Scalars::default());
        cx.mGrowth = 0.75;
        assert_eq!(Scalars::capture(&cx, None).unwrap(), Scalars::default());
        cx.mF21C = f32::INFINITY;
        assert!(Scalars::capture(&cx, Some(0)).is_err());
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
