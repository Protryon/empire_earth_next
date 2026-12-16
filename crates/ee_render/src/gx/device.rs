//! `GXDevice` (IDirect3DDevice7) as the old rasterizer still uses it: a render target, a viewport, clears and the
//! scene's start (the null 3D device's key scenes, the `EE_GX_STATS` summary). The 3D draws are the renderer's.

use crate::gx::abi::*;
use crate::gx::cformat;
use crate::gx::gx::{Backend, Gx, Platform};
use crate::gx::keys::BlitMode;
use crate::gx::stats;
use crate::gx::surface::SurfaceId;
use crate::gx::uniform::color;

pub struct Device {
    pub references: u32,
    pub target: Option<SurfaceId>,
    pub viewport: GxViewport,
}

impl Default for Device {
    fn default() -> Self {
        Device { references: 1, target: None, viewport: GxViewport::default() }
    }
}

/// `GXDevice::SetRenderTarget`.
pub fn set_render_target<B: Backend, P: Platform>(
    gx: &mut Gx<B, P>,
    device: &mut Device,
    target: SurfaceId,
) -> GxResult {
    gx.add_ref(target);
    if let Some(old) = device.target {
        gx.release(old);
    }
    device.target = Some(target);
    gx.m(target).is_render_target = true;
    GX_OK
}

/// A device reaching zero references.
pub fn destroy_device<B: Backend, P: Platform>(gx: &mut Gx<B, P>, device: &mut Device) {
    if let Some(target) = device.target {
        gx.release(target);
    }
}

/// `StatsOn`.
pub fn stats_on<B: Backend, P: Platform>(gx: &mut Gx<B, P>) -> bool {
    if gx.stats_every == -2 {
        gx.stats_every = match gx.plat.env("EE_GX_STATS") {
            Some(value) => cformat::strtol_10(&value).max(1),
            None => -1,
        };
    }
    gx.stats_every > 0
}

/// `GXDevice::BeginScene`.
pub fn begin_scene<B: Backend, P: Platform>(gx: &mut Gx<B, P>) -> GxResult {
    if stats_on(gx) {
        gx.stats.scenes += 1;
        if i64::from(gx.stats.scenes) >= gx.stats_every {
            let line = stats::stats_line(&gx.stats);
            gx.log(&line);
            let live = stats::live_line(gx.live_surfaces(), gx.presents, gx.acquire_failures, &gx.backend.live());
            gx.log(&live);
            gx.stats = stats::DrawStats::default();
        }
    }
    if gx.null3d_ms == -2 {
        match gx.plat.env("EE_GX_NULL3D") {
            Some(value) => {
                gx.null3d_ms = cformat::strtol_10(&value);
                gx.log(&format!("GX: null 3D device, one scene every {} ms", gx.null3d_ms));
            }
            None => gx.null3d_ms = -1,
        }
    }
    if gx.null3d_ms >= 0 {
        let now = gx.plat.now_ms();
        gx.draw_scene = gx.null3d_ms > 0 && now >= gx.next_key_scene;
        if gx.draw_scene {
            gx.next_key_scene = now + gx.null3d_ms as u64;
        }
    }
    GX_OK
}

/// `GXDevice::Clear`.
#[allow(clippy::too_many_arguments)]
pub fn clear<B: Backend, P: Platform>(
    gx: &mut Gx<B, P>,
    device: &mut Device,
    rects: Option<&[GxRect]>,
    flags: u32,
    color_value: u32,
    z: f32,
) -> GxResult {
    let Some(target) = device.target else {
        return GXERR_GENERIC;
    };
    if !gx.draw_scene {
        return GX_OK;
    }
    if stats_on(gx) {
        gx.stats.clears += 1;
    }
    let v = device.viewport;
    let (target_width, target_height) = (gx.s(target).width as i32, gx.s(target).height as i32);
    let fill = color(color_value);
    let count = rects.map_or(1, <[GxRect]>::len);
    for i in 0..count {
        let mut rect = Rect::new(v.dwX as i32, v.dwY as i32, (v.dwX + v.dwWidth) as i32, (v.dwY + v.dwHeight) as i32);
        if let Some(rects) = rects {
            let r = rects[i];
            rect.left = rect.left.max(r.x1 as i32);
            rect.top = rect.top.max(r.y1 as i32);
            rect.right = rect.right.min(r.x2 as i32);
            rect.bottom = rect.bottom.min(r.y2 as i32);
        }
        rect.right = rect.right.min(target_width);
        rect.bottom = rect.bottom.min(target_height);
        if rect.right <= rect.left || rect.bottom <= rect.top {
            continue;
        }
        if flags & GXCLEAR_TARGET != 0 {
            gx.blit(target, &rect, None, None, BlitMode::Fill, Some(fill), 0.0, false);
        }
        if flags & GXCLEAR_ZBUFFER != 0 {
            gx.blit(target, &rect, None, None, BlitMode::Depth, Some(fill), z, false);
        }
    }
    GX_OK
}
