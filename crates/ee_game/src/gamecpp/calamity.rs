//! Camera presentation and ordered capture events for simulation-owned calamities.

use ee_base::math::types::Ge3DPoint;
use ee_base::math::um::um_cos;

use super::calamity_capture::UpdateEvent;

/// The sampled angle and shake timing are determined before presentation.
/// Projection changes only the legacy camera fields used in saves and capture.
pub(super) fn quake_camera(
    owner: &crate::sim_world::WorldCell,
    handle: ee_sim::ids::CastHandle,
    volume: f32,
    minimum: f32,
    falloff: f32,
    shake: Option<[f32; 2]>,
    sim_world: &mut ee_sim::World,
) {
    let target = super::records::calamity(handle, sim_world).links.target_location;
    let view = super::rast::game_viewport().camera_inverse.apply_point(target);
    let factor = epicenter_factor(view, volume, minimum, falloff);
    sim_world.active_casts.head_mut(handle).fields.epicenter_factor = factor;
    let Some([angle, base]) = shake.filter(|_| factor >= 0.11) else { return };
    let first = (|world: &mut ee_sim::World| {
        let index = ee_sim::world::WorldView::from_world(world)?.current_player_index();
        let id = ee_sim::ids::PlayerId::from_index(usize::try_from(index).ok()?)?;
        Some(!std::mem::replace(&mut world.player_mut(id)?.fields.earthquake_shaken, true))
    })(sim_world);
    if first != Some(true) {
        return;
    }
    let amplitude = base * factor;
    owner.order_capture.update_event(UpdateEvent::Shake, 0, 0, angle, amplitude);
    let mut at = super::camera_io::location(owner);
    at.x += um_cos(angle) * amplitude;
    at.y += um_cos(std::f32::consts::FRAC_PI_2 - angle) * amplitude;
    super::camera_io::set_location(&at, true, true, sim_world, owner);
    sim_world.active_casts.head_mut(handle).links.shake_location = at;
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
