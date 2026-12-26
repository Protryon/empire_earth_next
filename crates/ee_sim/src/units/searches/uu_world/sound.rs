//! How a unit is heard.

use super::*;

// ---- the sound ----

/// Values maintained by the renderer and camera control.
pub struct SoundProjection {
    pub screen: [f32; 3],
    pub depth: f32,
    pub y_clip: f32,
    pub zoom: f32,
}

/// Use the frame's inverse transform and scales, but the live game
/// clipping plane, projection mode and camera zoom.
pub fn project_sound(view: &crate::world::camera_targets::CameraView, at: [f32; 3]) -> SoundProjection {
    let point = view.frame.camera_inverse.apply_point(vec3(at));
    let (game, orthographic) = &view.game;
    let (p, depth) = view.frame.normalize_camera_point(point, !orthographic);
    let scale = if depth != 0.0 { 1.0 / depth } else { 1.0 };
    SoundProjection {
        screen: [p.x * scale, p.y * scale, p.z * scale],
        depth,
        y_clip: game.y_clipping_plane,
        zoom: view.zoom,
    }
}

/// Project only sources on a tile the player can see.
pub fn sound_view(camera: Option<[f32; 3]>, project: impl FnOnce() -> SoundProjection) -> EeUnitsUuSoundView {
    let Some(camera) = camera else { return EeUnitsUuSoundView::default() };
    let SoundProjection { screen, depth, y_clip, zoom } = project();
    EeUnitsUuSoundView { seen: 1, screen, depth, camera, y_clip, zoom }
}

/// `EEComputeSoundParameters` (0x2449ca): the volume, pan and pitch (always 1) of a sound at `location`, as the
/// camera hears it: silent off a tile the current player sees; panned outside the screen's middle half; faded off
/// screen, behind the camera and past the far distance (the port's: the far fade grows with a zoom past 100%).
pub fn sound_parameters(v: &EeUnitsUuSoundView, volume: f32, location: [f32; 3]) -> [f32; 3] {
    if v.seen == 0 {
        return [0.0, 0.0, 1.0];
    }
    let pan_scale = 1.0 / (1.0 - PAN_DEAD_ZONE);
    let edge_scale = 1.0 / EDGE_FALLOFF;
    let behind_scale = 1.0 / BEHIND_LIMIT;
    let height = v.y_clip;
    let mut scale = 1.0f32;
    let mut vertical = 1.0f32;
    let mut pan = 0.0f32;
    let screen = v.screen;
    let x = if v.depth < 0.0 { -screen[0] } else { screen[0] };
    if x < -PAN_DEAD_ZONE {
        pan = -((-x - PAN_DEAD_ZONE) * pan_scale);
    } else if x > PAN_DEAD_ZONE {
        pan = (x - PAN_DEAD_ZONE) * pan_scale;
    }
    if vec3(v.camera).distance_to_squared(vec3(location)) > 25.0 {
        if screen[0] < -1.0 {
            scale = 1.0 - (-screen[0] - 1.0) * edge_scale;
        } else if screen[0] > 1.0 {
            scale = 1.0 - (screen[0] - 1.0) * edge_scale;
        }
        if -height > screen[1] {
            vertical = 1.0 - (-screen[1] - height) * edge_scale;
        } else if v.y_clip < screen[1] {
            vertical = 1.0 - (screen[1] - height) * edge_scale;
        }
        if vertical < scale {
            scale = vertical;
        }
    }
    if v.depth < 0.0 {
        let behind = -v.depth;
        vertical = if behind > BEHIND_LIMIT { 0.0 } else { 1.0 - behind_scale * behind };
    } else {
        let reach = if v.zoom > 1.0 { v.zoom } else { 1.0 };
        if v.depth >= 27.0 * reach {
            vertical = (35.0 * reach - v.depth) * (0.125 / reach);
        }
    }
    if vertical < scale {
        scale = vertical;
    }
    let p = if pan < 1.0 { pan } else { 1.0 };
    let s = if scale < 1.0 { scale } else { 1.0 };
    [(if s > 0.0 { s } else { 0.0 }) * volume, if p > -1.0 { p } else { -1.0 }, 1.0]
}

/// `EEGetDopplerPitch` (0x242110): the pitch of a moving unit's sound against the camera (`camera`): the relativistic
/// Doppler factor of its speed (`velocity`, in its frame `location`) along the direction to the camera. None (the
/// pitch unchanged) when silent or still.
pub fn doppler_pitch(volume: f32, velocity: f32, location: &GeTransformation, camera: [f32; 3]) -> Option<f32> {
    if !(volume > 0.0) || !(velocity > 0.0) {
        return None;
    }
    let position = [location.m[0][3], location.m[1][3], location.m[2][3]];
    let mut to_camera = GeVector { x: camera[0] - position[0], y: camera[1] - position[1], z: camera[2] - position[2] };
    zero_or_normalize(&mut to_camera);
    let mut heading = location.apply_vector(GeVector { x: 0.0, y: velocity, z: 0.0 });
    zero_or_normalize(&mut heading);
    let cosine = heading.dot(to_camera);
    let ratio = velocity * 0.05;
    let gamma = sqrt(1.0 - velocity * velocity * 0.0025);
    Some(gamma / (1.0 - ratio * ((ratio + cosine) / (1.0 - ratio * cosine))))
}
