//! Airport types are one-based in the class table. Each player owns a
//! fixed array of controllers in the numbered order, including absent ones.
use crate::ids::AtcId;
use crate::units::player_objects::EE_UNITS_PLAYER_AIR_TRAFFIC;
use crate::world::{Player, Unit, UnitClass};
use crate::World;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ControllerSlot(u8);

impl ControllerSlot {
    pub(crate) fn from_type(traffic: i32) -> Option<Self> {
        Self::from_index(usize::try_from(traffic).ok()?.checked_sub(1)?)
    }

    pub(crate) fn from_index(index: usize) -> Option<Self> {
        (index < EE_UNITS_PLAYER_AIR_TRAFFIC).then_some(Self(index as u8))
    }

    pub(crate) fn index(self) -> u8 {
        self.0
    }

    /// Takeoff and ClearAirportQueue use the first control when a class is
    /// absent. A present class with type zero has no control.
    pub(crate) fn for_class_or_first(class: Option<&UnitClass>) -> Option<Self> {
        Self::from_type(class.map_or(1, |c| c.fields.air_traffic_type))
    }

    pub(crate) fn get(self, player: &Player) -> Option<AtcId> {
        player.objects.air_traffic[usize::from(self.index())]
    }

    /// The player can be in a staging slot during construction or teardown.
    pub(crate) fn for_unit(self, world: &World, unit: &Unit) -> Option<AtcId> {
        self.get(world.player_by_handle(world.player_key(unit.rts.player?))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traffic_types_and_saved_indices_cover_the_same_four_controllers() {
        for i in 0..EE_UNITS_PLAYER_AIR_TRAFFIC {
            let slot = ControllerSlot::from_index(i).unwrap();
            assert_eq!(ControllerSlot::from_type(i as i32 + 1), Some(slot));
        }
        for invalid in [i32::MIN, -1, 0, 5, i32::MAX] {
            assert!(ControllerSlot::from_type(invalid).is_none());
        }
        assert!(ControllerSlot::from_index(EE_UNITS_PLAYER_AIR_TRAFFIC).is_none());
        assert!(ControllerSlot::from_index(usize::MAX).is_none());
    }
}
