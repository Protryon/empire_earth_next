//! `DX7Surface` (`Common/DX7Surface.cpp`): the GX calls with their retry loops and result mapping and the
//! logical-rectangle conversion. The C++ class keeps the fields (`mSurface`, the harness reads it), the
//! attached-surface vector and the `GESurface` reference counts; the bilinear copies are in `filter.rs`.
//!
//! Golden: `golden_surface.txt` is the call trace printed by the real `DX7Surface.cpp` compiled with clang-cl against a
//! fake of `GX.h` (scratch generator, 2026-11-09), replayed here on the recorder.

use crate::dx7::api::*;
use crate::dx7::filter::Rect;

/// `GESurface`'s logical-size members and the surface's pixel size (`GetLogicalShift`, `SetLogicalSize`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LogicalMetrics {
    pub logical_width: u32,
    pub logical_height: u32,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub logical_shift: u32,
}

/// `DX7PixelRectangle`: a logical rectangle -> the surface's pixels; `None`: no surface (unchanged).
pub fn pixel_rect(rect: Rect, metrics: Option<&LogicalMetrics>) -> Rect {
    let Some(m) = metrics else { return rect };
    if m.logical_width != 0 && m.logical_height != 0 {
        let x = m.pixel_width as f32 / m.logical_width as f32;
        let y = m.pixel_height as f32 / m.logical_height as f32;
        return Rect { left: rect.left * x, top: rect.top * y, right: rect.right * x, bottom: rect.bottom * y };
    }
    if m.logical_shift == 0 {
        return rect;
    }
    let scale = (1u32 << m.logical_shift) as f32;
    Rect { left: rect.left * scale, top: rect.top * scale, right: rect.right * scale, bottom: rect.bottom * scale }
}

/// `(long)` of each edge (`theRect.left = (long)inRectangle.GetLeft()`, ...).
pub fn to_irect(rect: Rect) -> IRect {
    IRect {
        left: trunc_to_long(rect.left),
        top: trunc_to_long(rect.top),
        right: trunc_to_long(rect.right),
        bottom: trunc_to_long(rect.bottom),
    }
}

fn map_lost(result: Result<(), GxError>, also_busy: bool, host: &mut impl Host) -> i32 {
    match result {
        Ok(()) => K_OK,
        Err(GxError::SURFACE_LOST) => K_NOT_SUPPORTED,
        Err(GxError::SURFACE_BUSY) if also_busy => K_NOT_SUPPORTED,
        Err(error) => native(host, error),
    }
}

fn native(host: &mut impl Host, error: GxError) -> i32 {
    host.record_native_error(error.0);
    K_NATIVE
}

/// Runs `call` again while GX says it is still drawing, sleeping `ms` between.
fn retry<T>(host: &mut impl Host, ms: u32, mut call: impl FnMut() -> Result<T, GxError>) -> Result<T, GxError> {
    loop {
        match call() {
            Err(GxError::WAS_STILL_DRAWING) => host.sleep(ms),
            result => return result,
        }
    }
}

/// `DX7Surface::Clear` (both forms; `rect` is `None` for the whole surface), `fill` packed by the C++.
pub fn clear<G: Gx>(gx: &mut G, host: &mut impl Host, s: GxSurface, rect: Option<IRect>, fill: u32) -> i32 {
    let result = retry(host, 0, || gx.fill_surface(s, rect, fill));
    map_lost(result, false, host)
}

/// `DX7Surface::CopyTo`: `target` is the destination's GX surface; the RECTs are in pixels.
pub fn copy_to<G: Gx>(
    gx: &mut G,
    host: &mut impl Host,
    source: GxSurface,
    target: GxSurface,
    source_rect: IRect,
    destination_rect: IRect,
    transparent: bool,
) -> i32 {
    let flags = if transparent { GXBLT_DONOTWAIT | GXBLT_KEYSRC } else { GXBLT_DONOTWAIT };
    let result = retry(host, 0, || gx.copy_surface(target, destination_rect, source, source_rect, flags));
    map_lost(result, true, host)
}

/// `DX7Surface::Flip`.
pub fn flip<G: Gx>(gx: &mut G, host: &mut impl Host, s: GxSurface, wait: bool) -> i32 {
    let flags = if wait { GXFLIP_DONOTWAIT } else { GXFLIP_DONOTWAIT | GXFLIP_NOVSYNC };
    let result = retry(host, 0, || gx.flip_surface(s, flags));
    map_lost(result, false, host)
}

/// `DX7Surface::Lock`: the memory and pitch, or the `ESError`.
pub fn lock<G: Gx>(gx: &mut G, host: &mut impl Host, s: GxSurface) -> Result<SurfaceLock, i32> {
    match retry(host, 0, || gx.lock_surface(s)) {
        Ok(locked) => Ok(locked),
        Err(GxError::SURFACE_LOST) => Err(K_NOT_SUPPORTED),
        Err(error) => Err(native(host, error)),
    }
}

/// `DX7Surface::Unlock`: (result, whether `mIsLocked` is cleared).
pub fn unlock<G: Gx>(gx: &mut G, host: &mut impl Host, s: GxSurface) -> (i32, bool) {
    match gx.unlock_surface(s) {
        Ok(()) | Err(GxError::NOT_LOCKED) => (K_OK, true),
        Err(error) => (native(host, error), false),
    }
}

/// `DX7Surface::RestoreSurface`.
pub fn restore<G: Gx>(gx: &mut G, host: &mut impl Host, s: GxSurface) -> i32 {
    gx.restore_surface(s).map_or_else(|error| native(host, error), |()| K_OK)
}

/// `DX7Surface::AttachSurface`'s GX call; OK -> the C++ records the reference.
pub fn attach<G: Gx>(gx: &mut G, host: &mut impl Host, s: GxSurface, other: GxSurface) -> i32 {
    gx.attach_surface(s, other).map_or_else(|error| native(host, error), |()| K_OK)
}

/// `DX7Surface::DetachSurface`'s GX call; OK -> the C++ erases and dereferences.
pub fn detach<G: Gx>(gx: &mut G, host: &mut impl Host, s: GxSurface, other: GxSurface) -> i32 {
    gx.detach_surface(s, other).map_or_else(|error| native(host, error), |()| K_OK)
}

/// `DX7Surface::SetTransparencyColor`'s key (`GXCKEY_SRCBLT`, low = high = `color` packed by the C++).
pub fn set_transparency_color<G: Gx>(gx: &mut G, s: GxSurface, color: u32) {
    gx.set_surface_key(s, color);
}

/// `DX7Surface::GetAllocatedSize`'s own part: depth / 8 * height * width (`unsigned long` wrap-around).
pub fn own_size(pixel_depth: u32, height: u32, width: u32) -> u32 {
    (pixel_depth / 8).wrapping_mul(height).wrapping_mul(width)
}

/// `TextLock`: the new `mIsTextLocked` and the result.
pub fn text_lock(locked: bool) -> (bool, i32) {
    (true, if locked { K_ALREADY } else { K_OK })
}

/// `TextUnlock`.
pub fn text_unlock(locked: bool) -> (bool, i32) {
    (false, if locked { K_OK } else { K_ALREADY })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dx7::api::test_recorder::*;

    fn rect(l: f32, t: f32, r: f32, b: f32) -> Rect {
        Rect { left: l, top: t, right: r, bottom: b }
    }

    fn s(n: usize) -> GxSurface {
        GxSurface::new(n).unwrap()
    }
    const R10: IRect = IRect { left: 1, top: 2, right: 10, bottom: 12 };
    const R20: IRect = IRect { left: 3, top: 5, right: 21, bottom: 25 };

    fn run(name: &str, gx: &mut Recorder, h: &mut RecHost) -> i32 {
        match name {
            "clear_whole_retry" => {
                gx.queue("blt", &[GXERR_WASSTILLDRAWING, GXERR_WASSTILLDRAWING, GX_OK]);
                clear(gx, h, s(1), None, 0x1122_3344)
            }
            "clear_rect_lost" => {
                gx.queue("blt", &[GXERR_SURFACELOST]);
                clear(gx, h, s(1), Some(R10), 0xaa)
            }
            "clear_rect_err" => {
                gx.queue("blt", &[0x123]);
                clear(gx, h, s(1), Some(R10), 7)
            }
            "copy_ok" => copy_to(gx, h, s(1), s(2), R10, R20, false),
            "copy_key_busy" => {
                gx.queue("blt", &[GXERR_SURFACEBUSY]);
                copy_to(gx, h, s(1), s(2), R10, R20, true)
            }
            "copy_lost" => {
                gx.queue("blt", &[GXERR_SURFACELOST]);
                copy_to(gx, h, s(1), s(2), R10, R20, false)
            }
            "copy_err" => {
                gx.queue("blt", &[0x77]);
                copy_to(gx, h, s(1), s(2), R10, R20, false)
            }
            "flip_wait_retry" => {
                gx.queue("flip", &[GXERR_WASSTILLDRAWING, GX_OK]);
                flip(gx, h, s(1), true)
            }
            "flip_novsync_lost" => {
                gx.queue("flip", &[GXERR_SURFACELOST]);
                flip(gx, h, s(1), false)
            }
            "lock_retry" => {
                gx.queue("lock", &[GXERR_WASSTILLDRAWING, GX_OK]);
                let o = lock(gx, h, s(1)).unwrap();
                assert_eq!(o.memory as usize, 0x1000);
                assert_eq!(o.pitch, 1280);
                K_OK
            }
            "lock_lost" => {
                gx.queue("lock", &[GXERR_SURFACELOST]);
                lock(gx, h, s(1)).unwrap_err()
            }
            "lock_err" => {
                gx.queue("lock", &[0x55]);
                lock(gx, h, s(1)).unwrap_err()
            }
            "unlock_ok" => unlock(gx, h, s(1)).0,
            "unlock_notlocked" => {
                gx.queue("unlock", &[GXERR_NOTLOCKED]);
                let (r, cleared) = unlock(gx, h, s(1));
                assert!(cleared);
                r
            }
            "unlock_err" => {
                gx.queue("unlock", &[0x56]);
                let (r, cleared) = unlock(gx, h, s(1));
                assert!(!cleared);
                r
            }
            "attach_ok" => attach(gx, h, s(1), s(2)),
            "attach_err" => {
                gx.queue("add_attached", &[0x10]);
                attach(gx, h, s(1), s(2))
            }
            "detach_ok" => detach(gx, h, s(1), s(2)),
            "detach_err" => {
                gx.queue("delete_attached", &[0x11]);
                detach(gx, h, s(1), s(2))
            }
            "restore_ok" => restore(gx, h, s(1)),
            "colorkey" => {
                set_transparency_color(gx, s(1), 0xf81f);
                0
            }
            other => panic!("unknown scenario {other}"),
        }
    }

    // golden_surface.txt: "# name", the trace lines, "= result".
    #[test]
    fn matches_cpp_golden() {
        let sections = golden_sections(include_str!("golden_surface.txt"));
        assert!(sections.len() >= 20, "golden sections read: {}", sections.len());
        for section in sections {
            let (mut gx, mut host) = Recorder::pair();
            let result = run(&section.name, &mut gx, &mut host);
            let got: Vec<String> = gx.log.borrow().clone();
            assert_eq!(got, section.trace, "trace of {}", section.name);
            assert_eq!(result, section.result, "result of {}", section.name);
        }
    }

    #[test]
    fn text_lock_unlock_states() {
        assert_eq!(text_lock(false), (true, K_OK));
        assert_eq!(text_lock(true), (true, K_ALREADY));
        assert_eq!(text_unlock(true), (false, K_OK));
        assert_eq!(text_unlock(false), (false, K_ALREADY));
    }

    #[test]
    fn own_size_is_depth_bytes_times_area() {
        assert_eq!(own_size(32, 4, 3), 48);
        assert_eq!(own_size(16, 4, 3), 24);
    }

    #[test]
    fn pixel_rect_scales_and_truncates() {
        let m = LogicalMetrics {
            logical_width: 1024,
            logical_height: 768,
            pixel_width: 2048,
            pixel_height: 1536,
            logical_shift: 0,
        };
        let p = pixel_rect(rect(0.0, 0.0, 512.0, 384.0), Some(&m));
        assert_eq!((p.left, p.top, p.right, p.bottom), (0.0, 0.0, 1024.0, 768.0));
        let shifted = LogicalMetrics { logical_shift: 2, ..Default::default() };
        let p = pixel_rect(rect(1.5, 2.0, 3.5, 4.0), Some(&shifted));
        assert_eq!((p.left, p.top, p.right, p.bottom), (6.0, 8.0, 14.0, 16.0));
        let plain = LogicalMetrics::default();
        let p = pixel_rect(rect(1.5, 2.5, 3.5, 4.5), Some(&plain));
        assert_eq!((p.left, p.right), (1.5, 3.5));
        let p = pixel_rect(rect(1.5, 2.5, 3.5, 4.5), None);
        assert_eq!((p.left, p.right), (1.5, 3.5));
        assert_eq!(to_irect(rect(1.9, -1.9, 3.5, 4.5)), IRect { left: 1, top: -1, right: 3, bottom: 4 });
    }

    #[test]
    fn trunc_to_long_edge_values() {
        assert_eq!(trunc_to_long(1.9), 1);
        assert_eq!(trunc_to_long(-1.9), -1);
        assert_eq!(trunc_to_long(f32::NAN), i32::MIN);
        assert_eq!(trunc_to_long(3e9), i32::MIN);
        assert_eq!(trunc_to_long(-3e9), i32::MIN);
    }
}
