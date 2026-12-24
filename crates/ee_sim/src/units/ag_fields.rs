//! `EEActiveGroup`'s plain members as a Rust record the C++ class derives from (the units' state lane, round 1:
//! `class EEActiveGroup : public EEGroup, public EeUnitsActiveGroupFields`, ee/EEPlayer.h). The fields keep their
//! C++ names, types and order (+0x6c `action` .. +0xb7 `is_special_attack` in the original): the action, the 17
//! speeds `ComputeValues` writes as one block (`speed` .. `cap_factor`), the four flags. The group bodies (ag.rs)
//! read and write them in place through the layout's `active_group_fields` (ag_host.rs).

use crate::unit_ids::EEUnitActionID;

/// `EEActiveGroup`'s plain members (ee/EEPlayer.h), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsActiveGroupFields {
    /// the command's action (`kActionIdle` 5000 when made; the messages store a goal id)
    pub action: EEUnitActionID,
    /// per stat (the units' max velocity, acceleration, max angular velocity, angular acceleration) the mean, the
    /// maximum and the minimum
    pub speed: f32,
    pub max_speed: f32,
    pub min_speed: f32,
    pub acceleration: f32,
    pub max_acceleration: f32,
    pub min_acceleration: f32,
    pub turn_speed: f32,
    pub max_turn_speed: f32,
    pub min_turn_speed: f32,
    pub turn_acceleration: f32,
    pub max_turn_acceleration: f32,
    pub min_turn_acceleration: f32,
    /// 1 / the means (0 when not > 0)
    pub inverse_speed: f32,
    pub inverse_acceleration: f32,
    pub inverse_turn_speed: f32,
    pub inverse_turn_acceleration: f32,
    /// the world table's group speed cap factor (the means are capped at the minimum times it)
    pub cap_factor: f32,
    pub is_finished: bool,
    pub is_queued: bool,
    pub moves_together: bool,
    pub is_special_attack: bool,
}

impl EeUnitsActiveGroupFields {
    /// The 17 speeds in their order (`ComputeValues`' block, `speed` .. `cap_factor`).
    pub fn set_values(&mut self, v: &[f32; 17]) {
        [
            self.speed,
            self.max_speed,
            self.min_speed,
            self.acceleration,
            self.max_acceleration,
            self.min_acceleration,
            self.turn_speed,
            self.max_turn_speed,
            self.min_turn_speed,
            self.turn_acceleration,
            self.max_turn_acceleration,
            self.min_turn_acceleration,
            self.inverse_speed,
            self.inverse_acceleration,
            self.inverse_turn_speed,
            self.inverse_turn_acceleration,
            self.cap_factor,
        ] = *v;
    }
    /// The 17 speeds in their order (`ComputeValues`' block, `speed` .. `cap_factor`).
    pub fn values(&self) -> [f32; 17] {
        [
            self.speed,
            self.max_speed,
            self.min_speed,
            self.acceleration,
            self.max_acceleration,
            self.min_acceleration,
            self.turn_speed,
            self.max_turn_speed,
            self.min_turn_speed,
            self.turn_acceleration,
            self.max_turn_acceleration,
            self.min_turn_acceleration,
            self.inverse_speed,
            self.inverse_acceleration,
            self.inverse_turn_speed,
            self.inverse_turn_acceleration,
            self.cap_factor,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_values_stores_in_order() {
        let mut f = EeUnitsActiveGroupFields::default();
        let mut v = [0.0f32; 17];
        for (i, x) in v.iter_mut().enumerate() {
            *x = i as f32 + 0.5;
        }
        f.set_values(&v);
        assert_eq!((f.speed, f.min_turn_speed, f.cap_factor), (0.5, 8.5, 16.5));
        assert_eq!(f.values(), v);
    }
}
