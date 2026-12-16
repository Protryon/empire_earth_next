//! The GX contract as the plug-in's algorithms use it (`include/gx/GX.h`'s classes) and the C++ services around it, as
//! one trait so that every algorithm is tested with a recorder. In the game: [`crate::gx::RawGx`], the `extern "C"`
//! functions of `ee_gx` (no wgpu in the test binary). Handles are the opaque pointers of the C++ `GX.h` shims
//! (`GXSurface*`, `GXDevice*`, ...).
#![allow(non_snake_case)]

use core::ffi::c_void;

pub use crate::dx7::screen::CaptureState;

pub type H = *mut c_void;
pub(crate) const NULL: H = core::ptr::null_mut();

pub(crate) const GX_OK: i32 = 0;
pub(crate) const GXERR_SURFACEBUSY: i32 = (0x8876_0000u32 | 430) as i32;
pub(crate) const GXERR_SURFACELOST: i32 = (0x8876_0000u32 | 450) as i32;
pub(crate) const GXERR_WASSTILLDRAWING: i32 = (0x8876_0000u32 | 540) as i32;
pub(crate) const GXERR_NOTLOCKED: i32 = (0x8876_0000u32 | 584) as i32;
#[cfg(test)]
pub(crate) const GXENUMRET_CANCEL: i32 = 0;
#[cfg(test)]
pub(crate) const GXENUMRET_OK: i32 = 1;

// ESError (lle/LowLevelEngineCore.h)
pub(crate) const K_OK: i32 = 0;
pub(crate) const K_NATIVE: i32 = 1;
pub(crate) const K_ALREADY: i32 = 2;
pub(crate) const K_FAILED: i32 = 9;
pub(crate) const K_NOT_SUPPORTED: i32 = 0xd;

// GXIID
pub(crate) const IID_DIRECT3D7: u32 = 1;
pub(crate) const IID_HAL_DEVICE: u32 = 2;
pub(crate) const IID_TNL_HAL_DEVICE: u32 = 3;

// flags
pub(crate) const GXBLT_COLORFILL: u32 = 0x0000_0400;
pub(crate) const GXBLT_DONOTWAIT: u32 = 0x0800_0000;
pub(crate) const GXBLT_KEYSRC: u32 = 0x0000_8000;
pub(crate) const GXFLIP_NOVSYNC: u32 = 0x0000_0008;
pub(crate) const GXFLIP_DONOTWAIT: u32 = 0x0000_0020;
pub(crate) const GXCLEAR_TARGET: u32 = 1;
pub(crate) const GXCLEAR_ZBUFFER: u32 = 2;

/// `RECT`/`GXRECT` as the plug-in computes it (the original's 32-bit `long`s).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// A GX surface the plug-in holds (`GXSurface*`): GX's id for it as a non-zero number, never an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GxSurface(core::num::NonZeroUsize);

impl GxSurface {
    /// The surface of the plug-in's untyped handle (None: null).
    pub fn of(h: H) -> Option<GxSurface> {
        core::num::NonZeroUsize::new(h.addr()).map(GxSurface)
    }

    pub fn new(number: usize) -> Option<GxSurface> {
        core::num::NonZeroUsize::new(number).map(GxSurface)
    }

    pub fn get(self) -> usize {
        self.0.get()
    }

    /// The untyped handle (the C++ `DX7Surface::mSurface` and the old [`Gx`] calls).
    pub fn h(self) -> H {
        core::ptr::without_provenance_mut(self.get())
    }
}

/// Typed ids over the plug-in's untyped handle `H`: the same number, so the recorders' traces read the same.
macro_rules! gx_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $name(core::num::NonZeroUsize);

        impl $name {
            /// The id of the plug-in's untyped handle (None: null).
            pub fn of(h: H) -> Option<$name> {
                core::num::NonZeroUsize::new(h.addr()).map($name)
            }

            pub fn new(number: usize) -> Option<$name> {
                core::num::NonZeroUsize::new(number).map($name)
            }

            /// The id of a number known not to be zero (constants).
            pub const fn of_nonzero(number: core::num::NonZeroUsize) -> $name {
                $name(number)
            }

            pub fn get(self) -> usize {
                self.0.get()
            }

            /// The untyped handle (the C++ members and the old [`Gx`] calls).
            pub fn h(self) -> H {
                core::ptr::without_provenance_mut(self.get())
            }
        }
    };
}

gx_id!(
    /// A GX display the plug-in holds (`GXDirectDraw*`, or the `GXDirect3D*` interface of one): GX's id for it.
    GxDisplay
);
gx_id!(
    /// A GX device the plug-in holds (`GXDevice*`): GX's id for it.
    GxDevice
);

/// A display mode to set (`SetDisplayMode`'s width, height, bits and refresh rate; no flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayModeRequest {
    pub width: u32,
    pub height: u32,
    pub bits: u32,
    pub refresh_rate: u32,
}

/// The untyped handle of a surface or none.
pub fn surface_h(surface: Option<GxSurface>) -> H {
    surface.map_or(NULL, GxSurface::h)
}

/// A failed GX call (its `GXERR_*` code).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GxError(pub i32);

impl GxError {
    pub const SURFACE_BUSY: GxError = GxError(GXERR_SURFACEBUSY);
    pub const SURFACE_LOST: GxError = GxError(GXERR_SURFACELOST);
    pub const WAS_STILL_DRAWING: GxError = GxError(GXERR_WASSTILLDRAWING);
    pub const NOT_LOCKED: GxError = GxError(GXERR_NOTLOCKED);

    /// A GX status: `GX_OK` or the error.
    pub fn check(status: i32) -> Result<(), GxError> {
        if status == GX_OK {
            Ok(())
        } else {
            Err(GxError(status))
        }
    }

    /// The status of a result.
    pub fn code<T>(result: &Result<T, GxError>) -> i32 {
        result.as_ref().err().map_or(GX_OK, |e| e.0)
    }
}

/// A locked surface's memory and row pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceLock {
    pub memory: *mut c_void,
    pub pitch: i32,
}

/// What `GXSurface::Lock` returns for the whole surface.
#[derive(Clone, Copy, Debug)]
pub struct Locked {
    pub result: i32,
    pub memory: *mut c_void,
    pub pitch: i32,
}

/// `GXPIXELFORMAT` without `dwSize`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelFormat {
    pub dwFlags: u32,
    pub dwFourCC: u32,
    pub dwRGBBitCount: u32,
    pub dwRBitMask: u32,
    pub dwGBitMask: u32,
    pub dwBBitMask: u32,
    pub dwRGBAlphaBitMask: u32,
}

/// `GXSURFACEDESC`'s fields the plug-in reads or writes (the GX shim fills in `dwSize`s).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SurfaceDesc {
    pub dwFlags: u32,
    pub dwHeight: u32,
    pub dwWidth: u32,
    pub dwBackBufferCount: u32,
    pub dwMipMapCount: u32,
    pub dwRefreshRate: u32,
    pub format: PixelFormat,
    pub ddsCaps: u32,
    pub ddsCaps2: u32,
}

/// `GXCAPS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    pub dwCaps: u32,
    pub dwFXCaps: u32,
}

/// `GXDEVICEDESC`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DevCaps {
    pub dwDevCaps: u32,
    pub dwDeviceRenderBitDepth: u32,
}

/// `GXVIEWPORT`.
pub use crate::dx7::state::Viewport;

/// `GXDEVICEIDENTIFIER`: the description is the C string `szDescription`, upper-cased by the caller when needed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identifier {
    pub description: Vec<u8>,
    pub vendor: u32,
    pub device: u32,
}

/// `GESurfaceDescription` (`lle/GESurface.h`: the GE's `EeGeSurfaceDescription`, pinned below).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SurfaceDescription {
    pub mType: u32,
    pub mPixelFormat: u32,
    pub mSurfaceVolatility: u32,
    pub mWidth: u32,
    pub mHeight: u32,
    pub m14: u32,
    pub mMipLevelCount: i32,
    pub mPixelDepth: u32,
    pub mIs3DRenderable: bool,
    pub mIsTransparencyEnabled: bool,
    pub mNoAlpha: bool,
}

// The GE's surface description (`ge::texobj::EeGeSurfaceDescription`, the C++ `GESurfaceDescription`), field for field.
const _: () = {
    use crate::ge::texobj::EeGeSurfaceDescription as G;
    use core::mem::{offset_of, size_of};
    type S = SurfaceDescription;
    assert!(size_of::<S>() == size_of::<G>());
    assert!(offset_of!(S, mType) == offset_of!(G, kind) && offset_of!(S, mPixelFormat) == offset_of!(G, pixel_format));
    assert!(offset_of!(S, mSurfaceVolatility) == offset_of!(G, surface_volatility));
    assert!(offset_of!(S, mWidth) == offset_of!(G, width) && offset_of!(S, mHeight) == offset_of!(G, height));
    assert!(
        offset_of!(S, m14) == offset_of!(G, m14) && offset_of!(S, mMipLevelCount) == offset_of!(G, mip_level_count)
    );
    assert!(offset_of!(S, mPixelDepth) == offset_of!(G, pixel_depth));
    assert!(offset_of!(S, mIs3DRenderable) == offset_of!(G, is_3d_renderable));
    assert!(offset_of!(S, mIsTransparencyEnabled) == offset_of!(G, is_transparency_enabled));
    assert!(offset_of!(S, mNoAlpha) == offset_of!(G, no_alpha));
};

/// The GX calls of the plug-in. `s`/`o` are `GXSurface*`, `b` a `GXVertexBuffer*`, `dd` a `GXDirectDraw*`, `d` a
/// `GXDevice*`.
#[allow(clippy::too_many_arguments)]
pub trait Gx {
    // ---- DirectDraw / Direct3D, untyped: the remaining callers are `raster.rs` and `rastobj.rs` (r4-dx7's), which
    // move to the typed calls below; then these go as the surface ones did.
    fn dd_create(&mut self) -> (i32, H);
    fn dd_release(&mut self, dd: H);
    fn dd_query_interface(&mut self, dd: H, iid: u32) -> (i32, H);
    fn dd_get_caps(&mut self, dd: H) -> (i32, Caps);
    fn dd_get_available_vid_mem(&mut self, dd: H, caps: u32) -> (i32, u32, u32);
    fn dd_get_device_identifier(&mut self, dd: H) -> (i32, Identifier);
    fn dd_enum_devices(&mut self, dd: H, f: &mut dyn FnMut(DevCaps) -> bool) -> i32;
    fn dd_create_device(&mut self, dd: H, iid: u32, target: H) -> (i32, H);
    // ---- device
    fn device_release(&mut self, d: H);
    fn device_begin_scene(&mut self, d: H) -> i32;
    fn device_end_scene(&mut self, d: H) -> i32;
    fn device_set_render_target(&mut self, d: H, s: H) -> i32;
    fn device_set_viewport(&mut self, d: H, v: &Viewport) -> i32;
    fn device_clear(&mut self, d: H, rect: IRect, flags: u32, color: u32, z: f32) -> i32;

    // ---- the displays and devices, by typed id. The defaults go through the untyped calls above (the recorders');
    // the game's [`crate::dx7::gx::RawGx`] calls GX by id.
    fn create_display(&mut self) -> Result<GxDisplay, GxError> {
        let (error, dd) = self.dd_create();
        GxError::check(error).map(|()| GxDisplay::of(dd).expect("a display from a successful create"))
    }
    fn release_display(&mut self, dd: GxDisplay) {
        self.dd_release(dd.h());
    }
    /// The display's Direct3D interface (`QueryInterface(IID_IDirect3D7)`), released with [`Gx::release_display`].
    fn direct3d(&mut self, dd: GxDisplay) -> Result<GxDisplay, GxError> {
        let (error, direct3d) = self.dd_query_interface(dd.h(), IID_DIRECT3D7);
        GxError::check(error).map(|()| GxDisplay::of(direct3d).expect("an interface from a successful query"))
    }
    fn display_caps(&mut self, dd: GxDisplay) -> Result<Caps, GxError> {
        let (error, caps) = self.dd_get_caps(dd.h());
        GxError::check(error).map(|()| caps)
    }
    /// The total and free video memory of `caps` (`GXSCAPS_*`).
    fn available_video_memory(&mut self, dd: GxDisplay, caps: u32) -> Result<(u32, u32), GxError> {
        let (error, total, free) = self.dd_get_available_vid_mem(dd.h(), caps);
        GxError::check(error).map(|()| (total, free))
    }
    fn device_identifier(&mut self, dd: GxDisplay) -> Result<Identifier, GxError> {
        let (error, identifier) = self.dd_get_device_identifier(dd.h());
        GxError::check(error).map(|()| identifier)
    }
    /// Offers each device's caps of a Direct3D interface to `f` until it returns true.
    fn devices(&mut self, direct3d: GxDisplay, f: &mut dyn FnMut(DevCaps) -> bool) -> Result<(), GxError> {
        GxError::check(self.dd_enum_devices(direct3d.h(), f))
    }
    /// A device of kind `iid` (`IID_*_DEVICE`) rendering into `target`.
    fn create_device(&mut self, direct3d: GxDisplay, iid: u32, target: GxSurface) -> Result<GxDevice, GxError> {
        let (error, device) = self.dd_create_device(direct3d.h(), iid, target.h());
        GxError::check(error).map(|()| GxDevice::of(device).expect("a device from a successful create"))
    }
    fn release_device(&mut self, d: GxDevice) {
        self.device_release(d.h());
    }
    fn begin_scene(&mut self, d: GxDevice) -> Result<(), GxError> {
        GxError::check(self.device_begin_scene(d.h()))
    }
    fn end_scene(&mut self, d: GxDevice) -> Result<(), GxError> {
        GxError::check(self.device_end_scene(d.h()))
    }
    fn set_render_target(&mut self, d: GxDevice, target: GxSurface) -> Result<(), GxError> {
        GxError::check(self.device_set_render_target(d.h(), target.h()))
    }
    fn set_viewport(&mut self, d: GxDevice, v: &Viewport) -> Result<(), GxError> {
        GxError::check(self.device_set_viewport(d.h(), v))
    }
    /// Clears `rect` (`GXCLEAR_*` `flags`) to `color` and depth `z`.
    fn clear_device(&mut self, d: GxDevice, rect: IRect, flags: u32, color: u32, z: f32) -> Result<(), GxError> {
        GxError::check(self.device_clear(d.h(), rect, flags, color, z))
    }
    fn display_modes(&mut self, dd: GxDisplay, f: &mut dyn FnMut(&SurfaceDesc)) -> Result<(), GxError>;
    fn display_mode(&mut self, dd: GxDisplay) -> Result<SurfaceDesc, GxError>;
    fn set_display_mode(&mut self, dd: GxDisplay, mode: &DisplayModeRequest) -> Result<(), GxError>;
    /// `window` is the platform window (`HWND`, ...).
    fn set_cooperative_level(&mut self, dd: GxDisplay, window: H, flags: u32) -> Result<(), GxError>;
    fn test_cooperative_level(&mut self, dd: GxDisplay) -> Result<(), GxError>;
    fn restore_all_surfaces(&mut self, dd: GxDisplay) -> Result<(), GxError>;
    fn device_caps(&mut self, d: GxDevice) -> DevCaps;
    fn texture_formats(&mut self, d: GxDevice, f: &mut dyn FnMut(&PixelFormat) -> bool) -> Result<(), GxError>;

    // ---- the surfaces, by typed id
    fn release_surface(&mut self, s: GxSurface);
    fn attach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError>;
    fn detach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError>;
    /// The attached surface with `caps` (the next back buffer or mip level).
    fn attached_surface(&mut self, s: GxSurface, caps: u32) -> Option<GxSurface>;
    /// A colour fill of `rect` (None: the whole surface).
    fn fill_surface(&mut self, s: GxSurface, rect: Option<IRect>, color: u32) -> Result<(), GxError>;
    /// A copy of `source`'s `source_rect` onto `destination` of `target` (`GXBLT_*` flags: keyed, no wait).
    fn copy_surface(
        &mut self,
        target: GxSurface,
        destination: IRect,
        source: GxSurface,
        source_rect: IRect,
        flags: u32,
    ) -> Result<(), GxError>;
    fn flip_surface(&mut self, s: GxSurface, flags: u32) -> Result<(), GxError>;
    fn lock_surface(&mut self, s: GxSurface) -> Result<SurfaceLock, GxError>;
    fn unlock_surface(&mut self, s: GxSurface) -> Result<(), GxError>;
    /// The source colour key (`GXCKEY_SRCBLT`, low = high).
    fn set_surface_key(&mut self, s: GxSurface, color: u32);
    fn restore_surface(&mut self, s: GxSurface) -> Result<(), GxError>;
    /// A new surface of display `dd` (a null surface reported as OK is none).
    fn create_surface(&mut self, dd: GxDisplay, desc: &SurfaceDesc) -> Result<Option<GxSurface>, GxError>;

    // ---- the display's state
    /// `DX7Screen`'s capture statics, kept by the display (the game: under the graphics system's lock).
    #[cfg(not(test))]
    fn capture_state(&mut self) -> CaptureState;
    #[cfg(not(test))]
    fn set_capture_state(&mut self, state: CaptureState);
    /// The fakes' display: the tests' capture count (`scrobj::capture_state`).
    #[cfg(test)]
    fn capture_state(&mut self) -> CaptureState {
        crate::dx7::scrobj::capture_state()
    }
    #[cfg(test)]
    fn set_capture_state(&mut self, state: CaptureState) {
        crate::dx7::scrobj::set_test_capture_state(state);
    }
}

/// The C++ services the plug-in's algorithms call, apart from GX: `PlatSleep`, `ESRecordNativeError`.
pub trait Host {
    fn sleep(&mut self, milliseconds: u32);
    fn record_native_error(&mut self, error: i32);
}

/// The retry-while-still-drawing loop of the plug-in's calls (`PlatSleep(ms)` between tries).
pub fn retry_still_drawing(host: &mut impl Host, ms: u32, mut call: impl FnMut() -> i32) -> i32 {
    loop {
        let error = call();
        if error != GXERR_WASSTILLDRAWING {
            return error;
        }
        host.sleep(ms);
    }
}

/// `(long)float`: C++'s truncation as `cvttss2si` gives it (x86-64 MSVC ABI, `long` is 32 bits): a NaN or
/// out-of-range value is `i32::MIN` (Rust's `as i32` would saturate). Golden in `surface.rs`.
#[inline]
pub fn trunc_to_long(value: f32) -> i32 {
    let t = value.trunc();
    if (-2_147_483_648.0..2_147_483_648.0).contains(&t) {
        t as i32
    } else {
        i32::MIN
    }
}

#[cfg(test)]
pub(crate) mod test_recorder {
    use super::*;
    use core::cell::RefCell;
    use std::collections::{HashMap, VecDeque};
    use std::rc::Rc;

    type Log = Rc<RefCell<Vec<String>>>;

    /// Records every GX call as a line (the format of the C++ scratch generators' fake GX). Results are queued by method
    /// name; an empty queue answers `GX_OK` (and handles answer 7 where a handle is asked for).
    #[derive(Default)]
    pub struct Recorder {
        pub log: Log,
        pub results: HashMap<&'static str, VecDeque<i32>>,
        pub modes: Vec<SurfaceDesc>,
        pub device_caps: Vec<DevCaps>,
        pub texture_formats: Vec<PixelFormat>,
        pub identifier: Identifier,
        pub display_mode: SurfaceDesc,
        pub total_mem: u32,
        pub free_mem: u32,
        pub dd_caps_3d: bool,
    }

    pub struct RecHost {
        pub log: Log,
    }

    impl Host for RecHost {
        fn sleep(&mut self, ms: u32) {
            self.log.borrow_mut().push(format!("sleep {ms}"));
        }
        fn record_native_error(&mut self, e: i32) {
            self.log.borrow_mut().push(format!("native_error {e:x}"));
        }
    }

    impl Recorder {
        pub fn pair() -> (Recorder, RecHost) {
            let gx = Recorder { total_mem: 0x100_0000, free_mem: 0x80_0000, dd_caps_3d: true, ..Default::default() };
            let log = gx.log.clone();
            (gx, RecHost { log })
        }
        fn line(&self, text: String) {
            self.log.borrow_mut().push(text);
        }
        fn result(&mut self, method: &'static str) -> i32 {
            self.results.get_mut(method).and_then(VecDeque::pop_front).unwrap_or(GX_OK)
        }
        /// Queue the results of `method`.
        pub fn queue(&mut self, method: &'static str, values: &[i32]) {
            self.results.entry(method).or_default().extend(values.iter().copied());
        }

        fn dd_enum_display_modes(&mut self, dd: H, f: &mut dyn FnMut(&SurfaceDesc)) -> i32 {
            self.line(format!("dd_enum_display_modes {}", hx(dd)));
            let modes = self.modes.clone();
            for m in &modes {
                f(m);
            }
            self.result("enum_modes")
        }
        fn dd_get_display_mode(&mut self, dd: H) -> (i32, SurfaceDesc) {
            self.line(format!("dd_get_display_mode {}", hx(dd)));
            (GX_OK, self.display_mode)
        }
        fn dd_set_display_mode(&mut self, dd: H, w: u32, h: u32, bits: u32, rate: u32, flags: u32) -> i32 {
            self.line(format!("dd_set_display_mode {} {w} {h} {bits} {rate} {flags}", hx(dd)));
            self.result("set_mode")
        }
        fn dd_set_cooperative_level(&mut self, dd: H, window: H, flags: u32) -> i32 {
            self.line(format!("dd_set_cooperative_level {} {} {flags:x}", hx(dd), hx(window)));
            self.result("coop")
        }
        fn dd_test_cooperative_level(&mut self, dd: H) -> i32 {
            self.line(format!("dd_test_cooperative_level {}", hx(dd)));
            self.result("test_coop")
        }
        fn dd_restore_all_surfaces(&mut self, dd: H) -> i32 {
            self.line(format!("dd_restore_all_surfaces {}", hx(dd)));
            self.result("restore_all")
        }
        fn device_get_caps(&mut self, d: H) -> DevCaps {
            self.line(format!("device_get_caps {}", hx(d)));
            DevCaps { dwDevCaps: 0, dwDeviceRenderBitDepth: self.result("device_caps") as u32 }
        }
        fn device_enum_texture_formats(&mut self, d: H, f: &mut dyn FnMut(&PixelFormat) -> bool) -> i32 {
            self.line(format!("device_enum_texture_formats {}", hx(d)));
            let formats = self.texture_formats.clone();
            for p in &formats {
                if f(p) {
                    break;
                }
            }
            self.result("enum_tex")
        }
    }

    /// A golden file section: `# name`, the trace lines, `= result`, and the extra lines up to the next `#`.
    pub struct Section {
        pub name: String,
        pub trace: Vec<String>,
        pub result: i32,
        pub extra: Vec<String>,
    }

    pub fn golden_sections(text: &str) -> Vec<Section> {
        let mut sections: Vec<Section> = Vec::new();
        let mut trace: Vec<String> = Vec::new();
        let mut name = String::new();
        let mut result: Option<i32> = None;
        let mut extra: Vec<String> = Vec::new();
        let mut flush =
            |name: &mut String, trace: &mut Vec<String>, extra: &mut Vec<String>, result: &mut Option<i32>| {
                if let Some(result) = result.take() {
                    sections.push(Section {
                        name: core::mem::take(name),
                        trace: core::mem::take(trace),
                        result,
                        extra: core::mem::take(extra),
                    });
                }
            };
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("# ") {
                flush(&mut name, &mut trace, &mut extra, &mut result);
                name = rest.to_string();
                trace.clear();
            } else if let Some(value) = line.strip_prefix("= ") {
                result = Some(value.parse().unwrap());
            } else if result.is_some() {
                extra.push(line.to_string());
            } else {
                trace.push(line.to_string());
            }
        }
        flush(&mut name, &mut trace, &mut extra, &mut result);
        sections
    }

    fn hx(handle: H) -> usize {
        handle as usize
    }

    fn rc(rect: Option<IRect>) -> String {
        match rect {
            Some(r) => format!("{},{},{},{}", r.left, r.top, r.right, r.bottom),
            None => "-".into(),
        }
    }

    impl Gx for Recorder {
        fn dd_create(&mut self) -> (i32, H) {
            self.line("dd_create".into());
            let r = self.result("dd_create");
            (r, if r == GX_OK { 100 as H } else { NULL })
        }
        fn dd_release(&mut self, dd: H) {
            self.line(format!("dd_release {}", hx(dd)));
        }
        fn dd_query_interface(&mut self, dd: H, iid: u32) -> (i32, H) {
            self.line(format!("dd_query_interface {} {iid}", hx(dd)));
            let r = self.result("query");
            (r, if r == GX_OK { dd } else { NULL })
        }
        fn dd_get_caps(&mut self, dd: H) -> (i32, Caps) {
            self.line(format!("dd_get_caps {}", hx(dd)));
            let r = self.result("get_caps");
            (r, Caps { dwCaps: self.dd_caps_3d as u32, dwFXCaps: self.result("fx_caps") as u32 })
        }
        fn dd_get_available_vid_mem(&mut self, dd: H, caps: u32) -> (i32, u32, u32) {
            self.line(format!("dd_get_available_vid_mem {} {caps:x}", hx(dd)));
            let r = self.result("vidmem");
            (r, self.total_mem, self.free_mem)
        }
        fn dd_get_device_identifier(&mut self, dd: H) -> (i32, Identifier) {
            self.line(format!("dd_get_device_identifier {}", hx(dd)));
            (GX_OK, self.identifier.clone())
        }
        fn dd_enum_devices(&mut self, dd: H, f: &mut dyn FnMut(DevCaps) -> bool) -> i32 {
            self.line(format!("dd_enum_devices {}", hx(dd)));
            let caps = self.device_caps.clone();
            for c in caps {
                if f(c) {
                    break;
                }
            }
            self.result("enum_devices")
        }
        fn dd_create_device(&mut self, dd: H, iid: u32, target: H) -> (i32, H) {
            self.line(format!("dd_create_device {} {iid} {}", hx(dd), hx(target)));
            let r = self.result("create_device");
            (r, if r == GX_OK { 9 as H } else { NULL })
        }
        fn device_release(&mut self, d: H) {
            self.line(format!("device_release {}", hx(d)));
        }
        fn device_begin_scene(&mut self, d: H) -> i32 {
            self.line(format!("device_begin_scene {}", hx(d)));
            self.result("begin_scene")
        }
        fn device_end_scene(&mut self, d: H) -> i32 {
            self.line(format!("device_end_scene {}", hx(d)));
            self.result("end_scene")
        }
        fn device_set_render_target(&mut self, d: H, s: H) -> i32 {
            self.line(format!("device_set_render_target {} {}", hx(d), hx(s)));
            self.result("set_rt")
        }
        fn device_set_viewport(&mut self, d: H, v: &Viewport) -> i32 {
            let (x, y, w, h) = (v.dwX, v.dwY, v.dwWidth, v.dwHeight);
            self.line(format!(
                "device_set_viewport {} {x} {y} {w} {h} {:08x} {:08x}",
                hx(d),
                v.dvMinZ.to_bits(),
                v.dvMaxZ.to_bits()
            ));
            self.result("set_viewport")
        }
        fn device_clear(&mut self, d: H, r: IRect, flags: u32, color: u32, z: f32) -> i32 {
            self.line(format!(
                "device_clear {} {},{},{},{} {flags:x} {color:x} {:08x}",
                hx(d),
                r.left,
                r.top,
                r.right,
                r.bottom,
                z.to_bits()
            ));
            self.result("clear")
        }

        fn release_surface(&mut self, s: GxSurface) {
            self.surface_release(s.h());
        }
        fn attach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
            GxError::check(self.surface_add_attached(s.h(), o.h()))
        }
        fn detach_surface(&mut self, s: GxSurface, o: GxSurface) -> Result<(), GxError> {
            GxError::check(self.surface_delete_attached(s.h(), o.h()))
        }
        /// The attached surface with `caps` (the next back buffer or mip level).
        fn attached_surface(&mut self, s: GxSurface, caps: u32) -> Option<GxSurface> {
            GxSurface::of(self.surface_get_attached(s.h(), caps))
        }
        /// A colour fill of `rect` (None: the whole surface).
        fn fill_surface(&mut self, s: GxSurface, rect: Option<IRect>, color: u32) -> Result<(), GxError> {
            GxError::check(self.surface_blt(s.h(), rect, NULL, None, GXBLT_COLORFILL, Some(color)))
        }
        /// A copy of `source`'s `source_rect` onto `destination` of `target` (`GXBLT_*` flags: keyed, no wait).
        fn copy_surface(
            &mut self,
            target: GxSurface,
            destination: IRect,
            source: GxSurface,
            source_rect: IRect,
            flags: u32,
        ) -> Result<(), GxError> {
            GxError::check(self.surface_blt(target.h(), Some(destination), source.h(), Some(source_rect), flags, None))
        }
        fn flip_surface(&mut self, s: GxSurface, flags: u32) -> Result<(), GxError> {
            GxError::check(self.surface_flip(s.h(), flags))
        }
        fn lock_surface(&mut self, s: GxSurface) -> Result<SurfaceLock, GxError> {
            let locked = self.surface_lock(s.h());
            GxError::check(locked.result).map(|()| SurfaceLock { memory: locked.memory, pitch: locked.pitch })
        }
        fn unlock_surface(&mut self, s: GxSurface) -> Result<(), GxError> {
            GxError::check(self.surface_unlock(s.h()))
        }
        /// The source colour key (`GXCKEY_SRCBLT`, low = high).
        fn set_surface_key(&mut self, s: GxSurface, color: u32) {
            self.surface_set_color_key(s.h(), color);
        }
        fn restore_surface(&mut self, s: GxSurface) -> Result<(), GxError> {
            GxError::check(self.surface_restore(s.h()))
        }
        /// A new surface of display `dd` (a null surface reported as OK is none).
        fn create_surface(&mut self, dd: GxDisplay, desc: &SurfaceDesc) -> Result<Option<GxSurface>, GxError> {
            let (error, surface) = self.dd_create_surface(dd.h(), desc);
            GxError::check(error).map(|()| GxSurface::of(surface))
        }

        fn display_modes(&mut self, dd: GxDisplay, f: &mut dyn FnMut(&SurfaceDesc)) -> Result<(), GxError> {
            GxError::check(self.dd_enum_display_modes(dd.h(), f))
        }
        fn display_mode(&mut self, dd: GxDisplay) -> Result<SurfaceDesc, GxError> {
            let (error, mode) = self.dd_get_display_mode(dd.h());
            GxError::check(error).map(|()| mode)
        }
        fn set_display_mode(&mut self, dd: GxDisplay, mode: &DisplayModeRequest) -> Result<(), GxError> {
            GxError::check(self.dd_set_display_mode(dd.h(), mode.width, mode.height, mode.bits, mode.refresh_rate, 0))
        }
        fn set_cooperative_level(&mut self, dd: GxDisplay, window: H, flags: u32) -> Result<(), GxError> {
            GxError::check(self.dd_set_cooperative_level(dd.h(), window, flags))
        }
        fn test_cooperative_level(&mut self, dd: GxDisplay) -> Result<(), GxError> {
            GxError::check(self.dd_test_cooperative_level(dd.h()))
        }
        fn restore_all_surfaces(&mut self, dd: GxDisplay) -> Result<(), GxError> {
            GxError::check(self.dd_restore_all_surfaces(dd.h()))
        }
        fn device_caps(&mut self, d: GxDevice) -> DevCaps {
            self.device_get_caps(d.h())
        }
        fn texture_formats(&mut self, d: GxDevice, f: &mut dyn FnMut(&PixelFormat) -> bool) -> Result<(), GxError> {
            GxError::check(self.device_enum_texture_formats(d.h(), f))
        }
    }

    /// The untyped surface calls the typed ones record through.
    impl Recorder {
        fn surface_release(&mut self, s: H) {
            self.line(format!("surface_release {}", hx(s)));
        }
        fn surface_add_attached(&mut self, s: H, o: H) -> i32 {
            self.line(format!("surface_add_attached {} {}", hx(s), hx(o)));
            self.result("add_attached")
        }
        fn surface_delete_attached(&mut self, s: H, o: H) -> i32 {
            self.line(format!("surface_delete_attached {} {}", hx(s), hx(o)));
            self.result("delete_attached")
        }
        fn surface_get_attached(&mut self, s: H, caps: u32) -> H {
            self.line(format!("surface_get_attached {} {caps:x}", hx(s)));
            let r = self.result("get_attached");
            if r == 0 {
                7 as H
            } else {
                r as usize as H
            }
        }
        fn surface_blt(
            &mut self,
            s: H,
            d: Option<IRect>,
            src: H,
            sr: Option<IRect>,
            flags: u32,
            fill: Option<u32>,
        ) -> i32 {
            let f = fill.map_or("-".to_string(), |f| format!("{f:x}"));
            self.line(format!(
                "surface_blt {} dst={} src={} srcr={} flags={flags:x} fill={f}",
                hx(s),
                rc(d),
                hx(src),
                rc(sr)
            ));
            self.result("blt")
        }
        fn surface_flip(&mut self, s: H, flags: u32) -> i32 {
            self.line(format!("surface_flip {} {flags:x}", hx(s)));
            self.result("flip")
        }
        fn surface_lock(&mut self, s: H) -> Locked {
            self.line(format!("surface_lock {}", hx(s)));
            let result = self.result("lock");
            let ok = result == GX_OK;
            Locked { result, memory: if ok { 0x1000 as H } else { NULL }, pitch: if ok { 1280 } else { 0 } }
        }
        fn surface_unlock(&mut self, s: H) -> i32 {
            self.line(format!("surface_unlock {}", hx(s)));
            self.result("unlock")
        }
        fn surface_set_color_key(&mut self, s: H, c: u32) -> i32 {
            self.line(format!("surface_set_color_key {} {c:x}", hx(s)));
            self.result("set_color_key")
        }
        fn surface_restore(&mut self, s: H) -> i32 {
            self.line(format!("surface_restore {}", hx(s)));
            self.result("restore")
        }
        fn dd_create_surface(&mut self, dd: H, desc: &SurfaceDesc) -> (i32, H) {
            let f = desc.format;
            self.line(format!(
                "dd_create_surface {} flags={:x} w={} h={} bbc={} mips={} caps={:x} caps2={:x} pf={:x},{:x},{},{:x},{:x},{:x},{:x}",
                hx(dd), desc.dwFlags, desc.dwWidth, desc.dwHeight, desc.dwBackBufferCount, desc.dwMipMapCount, desc.ddsCaps,
                desc.ddsCaps2, f.dwFlags, f.dwFourCC, f.dwRGBBitCount, f.dwRBitMask, f.dwGBitMask, f.dwBBitMask,
                f.dwRGBAlphaBitMask
            ));
            let r = self.result("create_surface");
            (r, if r == GX_OK { 8 as H } else { NULL })
        }
    }
}
