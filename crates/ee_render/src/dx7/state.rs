//! The rasterizer's per-screen DX7 record ([`ScreenState`]): the screen, its Direct3D and device, the device's viewport
//! (which the clears use) and the card's quirks. The device draws nothing any more (the renderer's passes draw the
//! frame), so the GE states' mapping onto D3D render and texture-stage states and their redundant-state caches went
//! with its last draw (the effects' screen line, R4).

use crate::dx7::api::{GxDevice, GxDisplay};
use crate::ge::cppobj::made::OwnedScreen;
use crate::ge::cppobj::ScreenShell;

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
#[derive(Default)]
pub struct ScreenState {
    pub viewport: Viewport,
    /// The display's Direct3D interface and the device made on it (once the screen is activated).
    pub direct3d: Option<GxDisplay>,
    pub device: Option<GxDevice>,
    /// The `GEScreen` the record is for, owned by the rasterizer that enumerated it (none in the tests' records).
    pub screen: Option<OwnedScreen>,
    pub can_modulate_texture_alpha: bool,
    pub dirty_rectangle_support: bool,
}

impl ScreenState {
    /// The record's screen.
    pub fn shell(&self) -> ScreenShell {
        self.screen.as_ref().expect("a valid screen").shell()
    }
}
