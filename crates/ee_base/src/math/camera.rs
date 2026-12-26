//! Camera pitch shared by the world renderer and the interactive map view.
use super::types::{GeTransformation, GeVector};
use super::um::um_arccos;

/// The camera's zoom mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomMode {
    Normal = 0,
    Epic = 1,
    Isometric = 2,
}

impl ZoomMode {
    /// Values outside the normal and epic modes cycle back to normal on F2.
    pub fn from_number(number: u32) -> Self {
        match number {
            0 => Self::Normal,
            1 => Self::Epic,
            _ => Self::Isometric,
        }
    }

    pub const ALL: [Self; 3] = [Self::Normal, Self::Epic, Self::Isometric];

    pub fn next(self) -> Self {
        match self {
            Self::Normal => Self::Epic,
            Self::Epic => Self::Isometric,
            Self::Isometric => Self::Normal,
        }
    }

    /// The isometric view is fixed at the pitch used by `ortho_view`.
    pub fn projection_pitch(self, zoom: f32) -> f32 {
        let zoom = if zoom > 1.0 { 1.0 } else { zoom };
        match self {
            Self::Normal => (PITCH_FAR - PITCH_NEAR) * (1.0 - pow(1.0 - zoom, 1.0)) + PITCH_NEAR,
            Self::Epic => (PITCH_FAR - PITCH_NEAR) * (1.0 - pow(1.0 - zoom, ZOOM_EXPONENT)) + PITCH_NEAR,
            Self::Isometric => ORTHO_PITCH,
        }
    }
}

/// The file's degree factor (`kCameraDegreesToRadians`).
pub const DEG: f32 = 0.017453292;
/// Horizontal field of view and offsets used by the desktop world camera.
pub const CAMERA_FIELD_OF_VIEW: f32 = DEG * 30.0;
pub const ZOOM_HEIGHT: f32 = 0.1;
pub const ZOOM_DISTANCE: f32 = -20.5;

/// Convert the displayed pixel scale at the focus to the zoom parameter
/// used by the desktop camera's pitch curve. Invert MoveTo's offset.y.
pub fn zoom_for_scale(width: f32, pixels_per_tile: f32) -> f32 {
    let focus_distance = width * 0.5 / super::um::um_tan(CAMERA_FIELD_OF_VIEW * 0.5) / pixels_per_tile;
    (focus_distance + ZOOM_HEIGHT) / (ZOOM_HEIGHT - ZOOM_DISTANCE)
}

/// The pitch at the closest and the farthest zoom (`sCameraPitchNear`, `sCameraPitchFar`).
pub const PITCH_NEAR: f32 = DEG * -5.0;
pub const PITCH_FAR: f32 = DEG * -35.0;
/// The free camera's (`sCameraFreePitchNear`, `sCameraFreePitchFar`).
pub const FREE_PITCH_NEAR: f32 = DEG * 0.0;
pub const FREE_PITCH_FAR: f32 = DEG * -35.0;
const ZOOM_EXPONENT: f64 = 0.3;
pub const HALF_PI: f32 = 1.5707964;
pub const ORTHO_PITCH: f32 = -0.5235988;

/// Use the C library's `pow` with the desktop game's double precision. The exponent goes through
/// `black_box` so LLVM cannot rewrite `pow(x, 0.5)` as `fabs(sqrt(x))`, whose NaN for a negative base has the other
/// sign (the golden's mode-3 pitch past zoom 1 showed it).
#[inline]
fn pow(base: f32, exponent: f64) -> f32 {
    (base as f64).powf(std::hint::black_box(exponent)) as f32
}

/// `GetPitch(zoom, mode)`: linear (0), curved (1), the world camera's own pitch (2: `world` is
/// `gWorld.transformation`), the free camera's (3), else 0. Modes 0 and 1 hold the pitch past zoom 1 (the port's
/// farther zoom-out), and so does mode 3 past |zoom| 1 (a port change: the original's pitch is NaN there).
pub fn pitch(zoom: f32, mode: i32, world: &GeTransformation) -> f32 {
    match mode {
        0 => ZoomMode::Normal.projection_pitch(zoom),
        1 => ZoomMode::Epic.projection_pitch(zoom),
        2 => {
            let rotated = world.apply_vector(GeVector::new(0.0, 1.0, 0.0));
            um_arccos(-rotated.z) - HALF_PI
        }
        3 => {
            let mut z = zoom;
            if z < 0.0 {
                z = -z;
            }
            // Port change: the free camera holds its pitch past |zoom| 1 as modes 0 and 1 do (the original's
            // pow(1 - |zoom|, 0.5) is NaN there, and the table cosine faults on a NaN angle).
            if z > 1.0 {
                z = 1.0;
            }
            let mut result = (FREE_PITCH_FAR - FREE_PITCH_NEAR) * (1.0 - pow(1.0 - z, 0.5)) + FREE_PITCH_NEAR;
            if zoom < 0.0 {
                result = -result;
            }
            result
        }
        _ => 0.0,
    }
}
