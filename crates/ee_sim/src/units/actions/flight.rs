//! A landing request can change the goal or restart ActionChanged. Keep
//! the selected airport local to its caller, outside all nested requests.
use super::{ActionNote, ActionReads};
#[cfg(not(test))]
use crate::units::uca_air::{self as air, game::GameA};
impl ActionReads<'_> {
    pub(super) fn approach_carrier(&mut self, landing: bool) {
        self.note(ActionNote::ApproachCarrier, i64::from(landing), 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::approach_carrier(&mut GameA::default(), pair, landing)
        }
    }
    pub(super) fn board_carrier(&mut self) {
        self.note(ActionNote::BoardCarrier, 0, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::board_carrier(&mut GameA::default(), pair)
        }
    }
    pub(super) fn take_off_from_carrier(&mut self) {
        self.note(ActionNote::TakeOffFromCarrier, 0, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::take_off_from_carrier(&mut GameA::default(), pair)
        }
    }
    pub(super) fn find_nearest_airport(&mut self) -> u64 {
        self.note(ActionNote::FindNearestAirport, 0, 0);
        #[cfg(test)]
        {
            self.host.airport
        }
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::find_nearest_airport(&mut GameA::default(), pair)
        }
    }
    pub(super) fn set_home_base_found(&mut self, airport: u64) {
        self.note(ActionNote::SetHomeBaseFound, 0, 0);
        #[cfg(test)]
        let _ = airport;
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::set_home_base_found(&mut GameA::default(), pair, airport)
        }
    }
    pub(super) fn approach_landing(&mut self, landing: bool) {
        self.note(ActionNote::ApproachLanding, i64::from(landing), 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::approach_landing(&mut GameA::default(), pair, landing)
        }
    }
    pub(super) fn secondary_target(&mut self) {
        self.note(ActionNote::SecondaryTarget, 0, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::choose_secondary_target(&mut GameA::default(), pair)
        }
    }
    pub(super) fn takeoff(&mut self) {
        self.note(ActionNote::Takeoff, 0, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::takeoff(&mut GameA::default(), pair)
        }
    }
    pub(super) fn queue_landing(&mut self) -> i64 {
        self.note(ActionNote::QueueLanding, 0, 0);
        #[cfg(test)]
        {
            0
        }
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::queue_landing(&mut GameA::default(), pair)
        }
    }
    pub(super) fn bomber_ground_goal(&mut self) {
        self.note(ActionNote::BomberGroundGoal, 0, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::bomber_ground_goal(&mut GameA::default(), pair)
        }
    }
    pub(super) fn initial_attack_height(&mut self) {
        self.note(ActionNote::InitialAttackHeight, 0, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::initial_attack_height(&mut GameA::default(), pair)
        }
    }
    pub(super) fn contact_here(&mut self, through_setter: bool) {
        self.note(ActionNote::ContactHere, i64::from(through_setter), 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::contact_here(&mut GameA::default(), pair)
        }
    }
    pub(super) fn landable_path(&mut self) {
        self.note(ActionNote::LandablePath, 0, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            air::landable_path(&mut GameA::default(), pair)
        }
    }
    pub(super) fn death_roll(&mut self, airplane: bool) {
        self.note(ActionNote::DeathRoll, i64::from(airplane), 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            if airplane {
                air::death_roll(&mut GameA::default(), pair.0, pair.1, false);
            } else {
                air::air_animal_death_roll(&mut GameA::default(), pair.0, pair.1);
            }
        }
    }
    pub(super) fn helicopter_path(&mut self, variant: i64) {
        self.note(ActionNote::HelicopterPath, variant, 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            match variant {
                0 => air::helicopter_path(&mut GameA::default(), pair.0, pair.1),
                1 => {
                    crate::units::ucx_transports::game::ee_units_ucx_call(
                        crate::units::ucx_transports::EE_UNITS_UCX_DO_HELICOPTER_PATH,
                        crate::units::uai_fwd_view::p(pair.0),
                        crate::units::uai_fwd_view::p(pair.1),
                        0,
                        0,
                        0,
                    );
                }
                _ => {
                    crate::units::uc_rest::game::call(
                        crate::units::uc_rest::EE_UNITS_UC_DO_R_HELICOPTER_PRIEST_PATH,
                        pair,
                        (0, 0, 0),
                    );
                }
            }
        }
    }
    pub(super) fn holding_pattern(&mut self, spaceship: bool) {
        self.note(ActionNote::HoldingPattern, i64::from(spaceship), 0);
        #[cfg(not(test))]
        {
            let pair = (self.host.class, self.host.unit);
            if spaceship {
                air::spaceship_holding(&mut GameA::default(), pair.0, pair.1);
            } else {
                crate::units::cls_carrier_host::ee_units_cr_holding_pattern(pair.0, pair.1);
            }
        }
    }
}
