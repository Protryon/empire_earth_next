//! The rasterizer's per-screen DX7 record ([`ScreenState`]): the screen, its Direct3D and device, the device's viewport
//! (which the clears use) and the card's quirks. The device draws nothing any more (the renderer's passes draw the
//! frame), so the GE states' mapping onto D3D render and texture-stage states and their redundant-state caches went
//! with its last draw (the effects' screen line, R4).

use core::ffi::c_void;

/// The GX device's state calls (`dx7::gx::RawDevice`). Nothing sets device state any more; kept for the GX
/// bridge until GX goes (R4).
pub trait Device {
    fn set_render_state(&mut self, state: u32, value: u32) -> i32;
    fn set_stage_state(&mut self, stage: u32, state: u32, value: u32) -> i32;
    fn set_texture(&mut self, stage: u32, surface: *mut c_void) -> i32;
}

/// `GXVIEWPORT`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(non_snake_case)]
pub struct Viewport {
    pub dwX: u32,
    pub dwY: u32,
    pub dwWidth: u32,
    pub dwHeight: u32,
    pub dvMinZ: f32,
    pub dvMaxZ: f32,
}

/// `DX7RScreenState`: what the activation, the clears, the target and the presentation still read.
#[derive(Clone, Copy)]
pub struct ScreenState {
    pub viewport: Viewport,
    pub direct3d: *mut c_void,
    pub device: *mut c_void,
    pub screen: *mut c_void,
    pub can_modulate_texture_alpha: bool,
    pub dirty_rectangle_support: bool,
}

impl Default for ScreenState {
    fn default() -> Self {
        Self {
            viewport: Viewport::default(),
            direct3d: core::ptr::null_mut(),
            device: core::ptr::null_mut(),
            screen: core::ptr::null_mut(),
            can_modulate_texture_alpha: false,
            dirty_rectangle_support: false,
        }
    }
}
