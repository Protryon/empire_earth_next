//! Camera presentation and ordered capture events for simulation-owned calamities.

use super::P;
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um::um_cos;

/// The CALW events (were ee/EETechCapture.h's `EECalamityCaptureOp`: the helper update 1 .. the destroyed effect 26).
pub(super) mod cap {
    pub(crate) const CAL_W_HELPER_UPDATE: i64 = 1;
    pub(crate) const CAL_W_UNITS_NEAR: i64 = 2;
    pub(crate) const CAL_W_TAKE_HIT: i64 = 3;
    pub(crate) const CAL_W_IMMUNE: i64 = 4;
    pub(crate) const CAL_W_STRIKE: i64 = 5;
    pub(crate) const CAL_W_CRACKS: i64 = 6;
    pub(crate) const CAL_W_RANDOM: i64 = 7;
    pub(crate) const CAL_W_SHAKE: i64 = 8;
    pub(crate) const CAL_W_CREATE_STORM: i64 = 9;
    pub(crate) const CAL_W_LAUNCH_METEOR: i64 = 10;
    pub(crate) const CAL_W_CREATE_VOLCANO: i64 = 11;
    pub(crate) const CAL_W_WARP_TINT: i64 = 12;
    pub(crate) const CAL_W_WARP_DEPART: i64 = 13;
    pub(crate) const CAL_W_WARP_RETURN: i64 = 14;
    pub(crate) const CAL_W_WARP_BLINK: i64 = 15;
    pub(crate) const CAL_W_HOLD: i64 = 16;
    pub(crate) const CAL_W_TELEPORT: i64 = 17;
    pub(crate) const CAL_W_LOGIC_BOMB_MARK: i64 = 18;
    pub(crate) const CAL_W_LOGIC_BOMB_DISABLE: i64 = 19;
    pub(crate) const CAL_W_CREATE_HELPER: i64 = 20;
    pub(crate) const CAL_W_APPLY_EFFECT: i64 = 21;
    pub(crate) const CAL_W_PLACED_EFFECT: i64 = 22;
    pub(crate) const CAL_W_MORALE: i64 = 23;
    pub(crate) const CAL_W_SPECIAL_ATTACK: i64 = 24;
    pub(crate) const CAL_W_SPECIAL_LOCATION: i64 = 25;
    pub(crate) const CAL_W_DESTROY_EFFECT: i64 = 26;
}

fn capture(op: i64, a: i64, b: i64, c: f32, d: f32) {
    crate::gamecpp::calamity_capture::ee_gamecpp_capture_calamity_event(op as i32, a as i32, b as i32, c, d);
}

pub(crate) fn capture_destroy(handle: u32) {
    capture(cap::CAL_W_DESTROY_EFFECT, handle as i32 as i64, 0, 0.0, 0.0);
}

pub(super) fn capture_teleport_hold() {
    capture(cap::CAL_W_HOLD, 0, 0, 0., 0.);
}

pub(super) fn capture_teleport_jump() {
    capture(cap::CAL_W_TELEPORT, 0, 0, 0., 0.);
}

pub(crate) fn capture_bomb_mark() {
    capture(cap::CAL_W_LOGIC_BOMB_MARK, 0, 0, 0., 0.);
}

pub(crate) fn capture_bomb_disable() {
    capture(cap::CAL_W_LOGIC_BOMB_DISABLE, 0, 0, 0., 0.);
}

pub(crate) fn capture_morale() {
    capture(cap::CAL_W_MORALE, 0, 0, 0., 0.);
}

pub(super) fn capture_order(order: ee_sim::tech::calamity_orders::Observation) {
    use ee_sim::tech::calamity_orders::Observation;
    match order {
        Observation::SpecialAttack(id) => capture(cap::CAL_W_SPECIAL_ATTACK, i64::from(id), 0, 0., 0.),
        Observation::SpecialLocation => capture(cap::CAL_W_SPECIAL_LOCATION, 0, 0, 0., 0.),
    }
}

pub(super) fn start_point(p: &Ge3DPoint) {
    crate::gamecpp::calamity_capture::ee_gamecpp_capture_start_point(1, p.x, p.y, p.z);
}

/// The sampled angle and shake timing are determined before presentation.
/// Projection changes only the legacy camera fields used in saves and capture.
pub(super) fn quake_camera(
    _owner: &crate::sim_world::WorldCell,
    handle: P,
    volume: f32,
    minimum: f32,
    falloff: f32,
    shake: Option<[f32; 2]>,
    sim_world: &mut ee_sim::World,
) {
    let target = crate::gamecpp::records::calamity_links(handle).mTargetLocation;
    let view = super::rast::game_viewport().camera_inverse.apply_point(target);
    let factor = epicenter_factor(view, volume, minimum, falloff);
    crate::gamecpp::records::edit_calamity(handle, |r| r.fields.mEpicenterFactor = factor);
    let Some([angle, base]) = shake.filter(|_| factor >= 0.11) else { return };
    let first = (|world: &mut ee_sim::World| {
        let index = ee_sim::world::WorldView::from_world(world)?.current_player_index();
        let id = ee_sim::ids::PlayerId::from_index(usize::try_from(index).ok()?)?;
        Some(!std::mem::replace(&mut world.player_mut(id)?.fields.mEarthquakeShaken, true))
    })(sim_world);
    if first != Some(true) {
        return;
    }
    let amplitude = base * factor;
    capture(cap::CAL_W_SHAKE, 0, 0, angle, amplitude);
    let mut at = super::camera_io::location(sim_world);
    at.x += um_cos(angle) * amplitude;
    at.y += um_cos(std::f32::consts::FRAC_PI_2 - angle) * amplitude;
    super::camera_io::set_location(&at, true, true, sim_world, _owner);
    crate::gamecpp::records::edit_calamity(handle, |r| r.links.mShakeLocation = at);
}

fn epicenter_factor(mut view: Ge3DPoint, volume: f32, minimum: f32, falloff: f32) -> f32 {
    view.y = 0.;
    let distance = view.distance_to(Ge3DPoint::default());
    let factor = volume * (1.0 / (distance * falloff + 1.0));
    if factor > minimum {
        factor
    } else {
        minimum
    }
}

#[cfg(test)]
mod camera_tests {
    use super::*;

    #[test]
    fn earthquake_uses_the_view_plane_and_clamps_at_the_class_minimum() {
        let view = Ge3DPoint::new(3., 250., 4.);
        assert_eq!(epicenter_factor(view, 0.8, 0.1, 0.2), 0.4);
        assert_eq!(epicenter_factor(view, 0.8, 0.6, 0.2), 0.6);
        assert_eq!(epicenter_factor(view, f32::NAN, 0.3, 0.2), 0.3);
    }
}
