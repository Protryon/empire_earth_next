//! The environment clock advances once per complete storm sweep, even on an empty map.
use super::{advance_wind, roll_for_rain, state::later_in, WindChange, WIND_MINIMUM, WIND_STEP_MAXIMUM};
use crate::records::EeEnvironmentFields;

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
            state: fields.state,
            wind: fields.wind,
            target: fields.wind_target,
            rate: fields.wind_rate,
            next_step: fields.next_step,
            max_storms: fields.max_storms,
            interval: fields.interval,
        }
    }
}

impl StormSchedule {
    /// Preserve both draws on a successful rain probe. The original media
    /// lookup discarded its result and never created a storm.
    pub(crate) fn draw(&mut self, remaining: usize, world: &mut crate::World) {
        roll_for_rain(|| world.draw(), remaining, self.max_storms as u32);
        match advance_wind(|| world.draw(), self.wind, self.target, self.rate) {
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
        fields.state = self.state;
        fields.wind = self.wind;
        fields.wind_target = self.target;
        fields.wind_rate = self.rate;
        fields.next_step = self.next_step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};

    #[test]
    fn successful_rain_probe_precedes_wind_and_the_rounded_deadline_wraps() {
        let mut header = FakeWorld::default();
        header.rts.game_speed = 1.5;
        let mut world = crate::World::new();
        let _session = GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        world.restore_gameplay_seed(17);
        let mut expected = ee_base::random::URandom::new(17);
        assert!(expected.generate() < 0.19);
        expected.generate();
        let target = expected.generate_range(WIND_MINIMUM, super::super::WIND_MAXIMUM);
        let mut schedule = StormSchedule { state: 2, interval: 3, ..Default::default() };
        let before = schedule;
        assert!(!schedule.finish_in(&world, u32::MAX - 1, Some(2)));
        assert_eq!(schedule, before);
        schedule.draw(2, &mut world);
        assert!(schedule.finish_in(&world, u32::MAX - 1, None));
        assert_eq!(world.gameplay_seed(), expected.seed);
        assert_eq!(schedule.target, target);
        assert_eq!(schedule.wind, WIND_MINIMUM);
        assert_eq!((schedule.state, schedule.next_step), (0, 2));
    }

    #[test]
    fn full_capacity_and_moving_wind_resume_without_random_draws() {
        let mut header = FakeWorld::default();
        header.rts.game_speed = 2.;
        let mut world = crate::World::new();
        let _session = GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let mut fields = EeEnvironmentFields {
            state: 1,
            wind: 2.,
            wind_target: 1.,
            wind_rate: 0.25,
            max_storms: 1,
            interval: 55,
            is_enabled: true,
            ..Default::default()
        };
        world.restore_gameplay_seed(17);
        let mut schedule = StormSchedule::from(&fields);
        assert!(schedule.finish_in(&world, 11, Some(1)));
        schedule.publish(&mut fields);
        assert_eq!(world.gameplay_seed(), 17);
        assert_eq!((fields.state, fields.wind, fields.next_step), (1, 1.75, 121));
        assert!(fields.is_enabled);
        assert_eq!(StormSchedule::from(&fields), schedule);
    }
}
