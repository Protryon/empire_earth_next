//! The contagion helpers and their functors (`src/Empire Earth/Calamities/EEContagionHelper.cpp`, `EE*Functor.cpp`):
//! when a helper spreads, which units near its held ones it infects (the functor's type test, the allies-only test,
//! the chance's draw and the radius, in the C++'s short-circuit order), which of them it takes, which held units it
//! damages or drops; and the functors' damage arithmetic (`Infect`, `Apply`) and the calamity's discrete updates.
//! The helper owns the ordered spread and update walk in [super::contagion_store].

use ee_base::math::um::lrintf;

/// The functor's answers an update reads (all plain getters, read once before it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeContagionParams {
    /// `GetSpreadTime()`.
    pub spread_time: u32,
    /// `GetChance()`.
    pub chance: f32,
    /// `GetRadius()`.
    pub radius: f32,
    /// `EE_CONTAGION_*` bits.
    pub flags: u32,
}

/// [`EeContagionParams::flags`]: the functor skips the spread (`SkipsSpread()`: it updates its units instead).
pub const EE_CONTAGION_SKIPS_SPREAD: u32 = 1;
/// The functor infects allies only (`InfectsAlliesOnly()`).
pub const EE_CONTAGION_ALLIES_ONLY: u32 = 2;
/// The calamity's class is blocked by immunity (`mIsBlockedByImmunity`).
pub const EE_CONTAGION_BLOCKED_BY_IMMUNITY: u32 = 4;

/// What [`infects`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfectAsk {
    /// A draw (`gPhysics->mRandom.Generate()`).
    Draw,
    /// The distance squared from the held unit to the near unit.
    Distance,
}

/// Whether a near unit is infected (`Spread`'s test, its parts in the C++'s short-circuit order): the functor's
/// type test, the allies-only test, then a draw (only when both passed) against the chance, then the distance (only
/// when the draw passed) against the radius. The draw and the distance come from `ask`.
pub fn infects(
    type_ok: bool,
    allowed: bool,
    chance: f32,
    radius_squared: f32,
    mut ask: impl FnMut(InfectAsk) -> f32,
) -> InfectTest {
    let ally_ok = type_ok && allowed;
    let mut test = InfectTest { type_ok, ally_ok, draw: -1.0, distance: -1.0, takes: false };
    if ally_ok {
        test.draw = ask(InfectAsk::Draw);
        if test.draw <= chance {
            test.distance = ask(InfectAsk::Distance);
            test.takes = test.distance <= radius_squared;
        }
    }
    test
}

/// [`infects`]'s answer, with what it asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfectTest {
    pub type_ok: bool,
    pub ally_ok: bool,
    /// The draw, -1 when none was made.
    pub draw: f32,
    /// The distance squared, -1 when it was not asked.
    pub distance: f32,
    pub takes: bool,
}

/// `EECalamity::GetDiscreteUpdates`: the whole periods of `discrete` in the elapsed time (`UMFloatToLong`, stored
/// unsigned), and the time left (`elapsed -= updates * discrete`, the count converted to a float).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityDiscrete {
    pub updates: u32,
    pub elapsed: f32,
}

pub fn discrete_updates(elapsed: f32, discrete: f32) -> EeCalamityDiscrete {
    let mut out = EeCalamityDiscrete { updates: 0, elapsed };
    if discrete != 0.0 {
        out.updates = lrintf(elapsed / discrete) as u32;
        out.elapsed = elapsed - out.updates as f32 * discrete;
    }
    out
}

/// A functor's damage per update (`mDamage * mUpdates`: a long times an unsigned long, the 32-bit product's bits).
pub fn tick_damage(damage: i32, updates: u32) -> i32 {
    (damage as u32).wrapping_mul(updates) as i32
}

/// `EEFireFunctor::Infect`'s burn: `UMFloatToLong((mBurn * 0.01f) * mMaxHitPoints)`.
pub fn fire_burn(burn: i32, max_hit_points: i32) -> i32 {
    lrintf((burn as f32 * 0.01) * max_hit_points as f32)
}

/// `EELeprosyFunctor::Apply`'s damage: the tick's, never below 1 hit point left (the Windows `min`); 0 when it
/// would be 1 or less (no hit).
pub fn leprosy_damage(damage: i32, updates: u32, hit_points: i32) -> i32 {
    let tick = tick_damage(damage, updates);
    let left = hit_points.wrapping_sub(1);
    let damage = if tick < left { tick } else { left };
    if damage > 1 {
        damage
    } else {
        0
    }
}

/// `EEAreaEffectFunctor::Apply`'s damage: the tick's (converted as the unsigned product) times the unit's attack
/// stat, `UMFloatToLong`; 0 when it is 1 or less (no hit).
pub fn area_damage(damage: i32, updates: u32, attack: f32) -> i32 {
    let value = (damage as u32).wrapping_mul(updates) as f32 * attack;
    let damage = lrintf(value);
    if damage <= 1 {
        0
    } else {
        damage
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_test_draws_only_after_the_type_and_the_allies_pass() {
        let answers = |draw: f32, distance: f32| {
            move |what| match what {
                InfectAsk::Draw => draw,
                InfectAsk::Distance => distance,
            }
        };
        let never = |_| -> f32 { panic!("asked") };
        let t = infects(false, true, 0.5, 4.0, never);
        assert!(!t.type_ok && !t.takes);
        let t = infects(true, false, 0.5, 4.0, never);
        assert!(t.type_ok && !t.ally_ok);
        let t = infects(true, true, 0.5, 4.0, |what| {
            assert_eq!(what, InfectAsk::Draw);
            0.6
        });
        assert_eq!((t.draw, t.distance, t.takes), (0.6, -1.0, false));
        let t = infects(true, true, 0.5, 4.0, answers(0.5, 4.0));
        assert!(t.takes);
        let t = infects(true, true, 0.5, 4.0, answers(0.5, 4.5));
        assert!(!t.takes);
        // NaN never passes the draw
        let t = infects(true, true, f32::NAN, 4.0, answers(0.1, 0.0));
        assert!(!t.takes && t.distance == -1.0);
    }

    #[test]
    fn the_functors_damage() {
        assert_eq!(discrete_updates(2500.0, 1000.0), EeCalamityDiscrete { updates: 2, elapsed: 500.0 });
        assert_eq!(discrete_updates(2500.0, 0.0), EeCalamityDiscrete { updates: 0, elapsed: 2500.0 });
        // lrintf: 2.5 to even
        assert_eq!(discrete_updates(2500.0, 1000.0).updates, 2);
        assert_eq!(discrete_updates(3500.0, 1000.0), EeCalamityDiscrete { updates: 4, elapsed: -500.0 });
        assert_eq!(tick_damage(7, 3), 21);
        assert_eq!(tick_damage(-2, 3), -6);
        assert_eq!(fire_burn(25, 130), 32); // 32.5 to even
        assert_eq!(fire_burn(30, 130), 39);
        assert_eq!(leprosy_damage(5, 2, 100), 10);
        assert_eq!(leprosy_damage(5, 2, 4), 3);
        assert_eq!(leprosy_damage(5, 2, 2), 0);
        assert_eq!(leprosy_damage(1, 1, 100), 0);
        assert_eq!(area_damage(3, 2, 0.5), 3);
        assert_eq!(area_damage(1, 3, 0.5), 2);
        assert_eq!(area_damage(1, 1, 0.5), 0);
        // a negative damage is the unsigned product's float
        assert_eq!(area_damage(-1, 1, 1.0e-9), 4);
    }
}
