//! The environment clock advances once per complete storm sweep, even on an empty map.
use super::{advance_wind, roll_for_rain, state::later_in, WindChange, WIND_MINIMUM, WIND_STEP_MAXIMUM};
use crate::records::EeEnvironmentFields;
use crate::world::environment::Environment;

/// Numeric simulation state, independent of the legacy manager's visual and archive data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StormSchedule {
    pub state: i32,
    pub wind: f32,
    pub target: f32,
    pub rate: f32,
    pub next_step: u32,
    pub max_storms: i32,
    pub interval: i32,
}

impl Default for StormSchedule {
    fn default() -> Self {
        Self {
            state: 0,
            wind: WIND_MINIMUM,
            target: WIND_MINIMUM,
            rate: WIND_STEP_MAXIMUM,
            next_step: 0,
            max_storms: 3,
            interval: 5000,
        }
    }
}

impl From<&EeEnvironmentFields> for StormSchedule {
    fn from(fields: &EeEnvironmentFields) -> Self {
        Self {
            state: fields.mState,
            wind: fields.mWind,
            target: fields.mWindTarget,
            rate: fields.mWindRate,
            next_step: fields.mNextStep,
            max_storms: fields.mMaxStorms,
            interval: fields.mInterval,
        }
    }
}

impl StormSchedule {
    /// Use the survivor count after expiration. The rain probe consumes the same
    /// stream as wind and only looks up a graphic, even on success.
    pub(crate) fn draw(&mut self, env: &Environment, remaining: usize) {
        if roll_for_rain(&env.random, remaining, self.max_storms as u32) {
            env.graphic_effects().get(0x54);
        }
        match advance_wind(&env.random, self.wind, self.target, self.rate) {
            WindChange::Step(value) => self.wind = value,
            WindChange::Target { target, rate } => {
                self.target = target;
                if let Some(rate) = rate {
                    self.rate = rate;
                }
            }
        }
    }

    /// A full manager with moving wind needs no random observer. Complete that
    /// sweep during the last storm edit. Otherwise the caller resumes here
    /// with the wind and rain draws already applied outside the borrow.
    pub(crate) fn finish_in(&mut self, world: &crate::World, time: u32, undrawn: Option<usize>) -> bool {
        if let Some(remaining) = undrawn {
            if remaining < self.max_storms as u32 as usize || self.wind == self.target {
                return false;
            }
            self.wind = super::wind_toward(self.wind, self.target, self.rate);
        }
        if self.state == 2 {
            self.state = 0;
        }
        // Game speed is sampled after all random draws.
        self.next_step = later_in(world, time, self.interval as f32);
        true
    }

    /// Mirror the sweep result without replacing manager configuration or visual fields.
    pub fn publish(&self, fields: &mut EeEnvironmentFields) {
        fields.mState = self.state;
        fields.mWind = self.wind;
        fields.mWindTarget = self.target;
        fields.mWindRate = self.rate;
        fields.mNextStep = self.next_step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};

    #[test]
    fn successful_rain_probe_precedes_wind_and_the_rounded_deadline_wraps() {
        let mut header = FakeWorld::default();
        header.rts.mGameSpeed = 1.5;
        let mut world = crate::World::new();
        let _session = GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let env = Environment::default();
        env.random.set_seed(17);
        let mut expected = ee_base::random::URandom::new(17);
        assert!(expected.generate() < 0.19);
        expected.generate();
        let target = expected.generate_range(WIND_MINIMUM, super::super::WIND_MAXIMUM);
        let mut schedule = StormSchedule { state: 2, interval: 3, ..Default::default() };
        let before = schedule;
        assert!(!schedule.finish_in(&world, u32::MAX - 1, Some(2)));
        assert_eq!(schedule, before);
        schedule.draw(&env, 2);
        assert!(schedule.finish_in(&world, u32::MAX - 1, None));
        assert_eq!(env.random.seed(), expected.seed);
        assert_eq!(schedule.target, target);
        assert_eq!(schedule.wind, WIND_MINIMUM);
        assert_eq!((schedule.state, schedule.next_step), (0, 2));
    }

    #[test]
    fn full_capacity_and_moving_wind_resume_without_random_draws() {
        let mut header = FakeWorld::default();
        header.rts.mGameSpeed = 2.;
        let mut world = crate::World::new();
        let _session = GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let mut fields = EeEnvironmentFields {
            mState: 1,
            mWind: 2.,
            mWindTarget: 1.,
            mWindRate: 0.25,
            mMaxStorms: 1,
            mInterval: 55,
            mIsEnabled: true,
            ..Default::default()
        };
        fields.environment.random.set_seed(17);
        let mut schedule = StormSchedule::from(&fields);
        assert!(schedule.finish_in(&world, 11, Some(1)));
        schedule.publish(&mut fields);
        assert_eq!(fields.environment.random.seed(), 17);
        assert_eq!((fields.mState, fields.mWind, fields.mNextStep), (1, 1.75, 121));
        assert!(fields.mIsEnabled);
        assert_eq!(StormSchedule::from(&fields), schedule);
    }
}
