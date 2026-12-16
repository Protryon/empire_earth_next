//! `DX7Surface` whole (`Common/DX7Surface.cpp`, deleted): the description, the attached surfaces, the transparency
//! colour, the GX surface, the parent screen, the lock's memory and pitch and the lock flags, with every method of the
//! class over [`crate::surface`]'s GX calls and [`crate::filter`]'s bilinear copies. The C++ class keeps its vtable
//! (the game calls it through `GESurface`), the `GESurface` base (the reference count, the logical-size members) and
//! one member, the object; every call on another object is a typed call on [`Objects`] (shared with
//! [`crate::dx7::scrobj`]).
//!
//! No reference to an object lives across a host call: a dereference may delete a surface (its destructor runs
//! [`EeDx7Surface::destroy`]), so each method works on the raw pointer and copies out what it needs first.
#![allow(clippy::missing_safety_doc, clippy::not_unsafe_ptr_arg_deref, clippy::unnecessary_cast)] // c_ulong differs per target

use core::cell::Cell;
use core::ffi::c_void;
use ee_base::math::types::GeRectangle;

use crate::ge::pixel;

use crate::dx7::api::*;
use crate::dx7::filter::{copy_with_filter, PixelOps, Rect};
use crate::dx7::surface::{self, LogicalMetrics};

/// The calls `DX7Screen` and `DX7Surface` make on C++ objects. `obj` is the object called; `a`, `b` as each says.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeDx7ObjOp {
    /// `new UString(*(const UString*)obj)`.
    NameNew = 1,
    /// `delete (UString*)obj`.
    NameDelete,
    /// `new DX7Surface((GXSurface*)obj, *(const GESurfaceDescription*)a, (DX7Screen*)b)`, as its `GESurface*`.
    SurfaceNew,
    /// The object of `static_cast<DX7Surface*>((GESurface*)obj)`.
    SurfaceObject,
    /// `obj->Reference()` (a surface).
    SurfaceReference,
    /// `obj->Dereference()` (a surface).
    SurfaceDereference,
    /// `obj->GetAllocatedSize()`.
    SurfaceAllocatedSize,
    /// `*(LogicalMetrics*)a`: the surface's logical-size members and its pixel size.
    SurfaceMetrics,
    /// `((DX7Screen*)obj)->CreateAWindow({0, 0}, 16, 16, "TestWindowClass", "", *(GEWindow**)a, 2, NULL)`.
    ProbeWindow,
    /// `((GEWindow*)obj)->GetOSRepresentation()`.
    WindowOs,
    /// `delete (GEWindow*)obj`.
    WindowDelete,
    /// `TSThread::DispatchWindowEvents()`.
    DispatchEvents,
}

/// The host of the screen and surface objects.
pub type EeDx7ObjHostFn = unsafe fn(op: EeDx7ObjOp, obj: *mut c_void, a: isize, b: isize) -> isize;

/// The game's object host (it answers `ProbeWindow` and `WindowDelete`), registered with the rasterizer.
static GAME_OBJ_HOST: std::sync::OnceLock<EeDx7ObjHostFn> = std::sync::OnceLock::new();

#[allow(dead_code)]
pub(crate) fn set_game_obj_host(host: EeDx7ObjHostFn) {
    let _ = GAME_OBJ_HOST.set(host);
}

#[allow(dead_code)]
pub(crate) fn game_obj_host() -> EeDx7ObjHostFn {
    *GAME_OBJ_HOST.get().expect("DX7ObjectHost not registered")
}

/// The objects around a surface or a screen, by typed call: in the game the counted `GESurface`s
/// (`cppobj::CppSurface`), the screen's name, a window's platform window and the window events are reached directly,
/// and only the probe window's creation and deletion go to `host`; under `cargo test` every call goes to `host` (the
/// replays' and the tests' fakes answer them).
#[derive(Clone, Copy)]
pub struct Objects {
    host: EeDx7ObjHostFn,
}

// Every call below is on an object the caller vouches for (each method's `# Safety`); in the game it goes to that
// object directly, under `cargo test` to the host function (`cfg!(test)`: the fakes).
impl Objects {
    pub fn new(host: EeDx7ObjHostFn) -> Objects {
        Objects { host }
    }

    /// # Safety
    /// `obj` and `a` are as [`EeDx7ObjOp`] says for `op`.
    unsafe fn call(self, op: EeDx7ObjOp, obj: H, a: isize, b: isize) -> isize {
        (self.host)(op, obj, a, b)
    }

    /// The screen's copy of its name `name` (a `UString`; the game's host keeps none: null).
    ///
    /// # Safety
    /// `name` is a live name.
    pub unsafe fn name_new(self, name: H) -> H {
        self.call(EeDx7ObjOp::NameNew, name, 0, 0) as H
    }

    /// # Safety
    /// `name` was made by [`Self::name_new`] and is not used again.
    pub unsafe fn name_delete(self, name: H) {
        self.call(EeDx7ObjOp::NameDelete, name, 0, 0);
    }

    /// A new surface over GX surface `gx` (its `GESurface`).
    ///
    /// # Safety
    /// `gx` is a live GX surface and `parent` a live screen.
    pub unsafe fn surface_new(self, gx: H, desc: &SurfaceDescription, parent: H) -> H {
        #[cfg(not(test))]
        return crate::ge::cppobj::made::surface_make(self.host, gx, desc, parent);
        #[cfg(test)]
        return self.call(EeDx7ObjOp::SurfaceNew, gx, desc as *const SurfaceDescription as isize, parent as isize) as H;
    }

    /// The object of a surface (`static_cast<DX7Surface*>`).
    ///
    /// # Safety
    /// `surface` is a live surface.
    pub unsafe fn surface_object(self, surface: H) -> *mut EeDx7Surface {
        if cfg!(test) {
            self.call(EeDx7ObjOp::SurfaceObject, surface, 0, 0) as *mut EeDx7Surface
        } else {
            crate::ge::cppobj::counted::<EeDx7Surface>(surface.expose_provenance())
        }
    }

    /// # Safety
    /// `surface` is a live surface.
    pub unsafe fn surface_reference(self, surface: H) {
        if cfg!(test) {
            self.call(EeDx7ObjOp::SurfaceReference, surface, 0, 0);
        } else {
            crate::ge::cppobj::reference(surface.expose_provenance());
        }
    }

    /// Drops a reference (the last one deletes the surface).
    ///
    /// # Safety
    /// `surface` is a live surface the caller holds a reference to.
    pub unsafe fn surface_dereference(self, surface: H) {
        if cfg!(test) {
            self.call(EeDx7ObjOp::SurfaceDereference, surface, 0, 0);
        } else {
            crate::ge::cppobj::release(surface.expose_provenance());
        }
    }

    /// `GetAllocatedSize` of a surface and its attachments.
    ///
    /// # Safety
    /// `surface` is a live surface.
    pub unsafe fn surface_allocated_size(self, surface: H) -> u32 {
        if cfg!(test) {
            self.call(EeDx7ObjOp::SurfaceAllocatedSize, surface, 0, 0) as u32
        } else {
            EeDx7Surface::allocated_size(self.surface_object(surface))
        }
    }

    /// The surface's logical size members and its pixel size.
    ///
    /// # Safety
    /// `surface` is a live surface (in the game a `GESurface`: a `CppSurface` holding its object).
    pub unsafe fn surface_metrics(self, surface: H) -> LogicalMetrics {
        if cfg!(test) {
            let mut m = LogicalMetrics::default();
            self.call(EeDx7ObjOp::SurfaceMetrics, surface, &mut m as *mut LogicalMetrics as isize, 0);
            return m;
        }
        let c = &*surface.cast::<crate::ge::cppobj::CppSurface>();
        let d = (*c.counted.rust.cast::<EeDx7Surface>()).desc;
        LogicalMetrics {
            logical_width: c.logical_width,
            logical_height: c.logical_height,
            pixel_width: d.mWidth,
            pixel_height: d.mHeight,
            logical_shift: c.logical_shift,
        }
    }

    /// The surface's logical size members (its `GESurface`'s; the pixel size is left 0): unlike
    /// [`Self::surface_metrics`], it does not read the surface's DX7 object, so a method holding that object mutably may
    /// call it.
    ///
    /// # Safety
    /// `surface` is a live surface.
    pub unsafe fn surface_logical(self, surface: H) -> LogicalMetrics {
        if cfg!(test) {
            let m = self.surface_metrics(surface);
            return LogicalMetrics { pixel_width: 0, pixel_height: 0, ..m };
        }
        let c = &*surface.cast::<crate::ge::cppobj::CppSurface>();
        LogicalMetrics {
            logical_width: c.logical_width,
            logical_height: c.logical_height,
            pixel_width: 0,
            pixel_height: 0,
            logical_shift: c.logical_shift,
        }
    }

    /// The 16 x 16 probe window of screen `screen` (`CreateAWindow`): its result and the window.
    ///
    /// # Safety
    /// `screen` is a live screen.
    pub unsafe fn probe_window(self, screen: H) -> (i32, H) {
        let mut window = NULL;
        let result = self.call(EeDx7ObjOp::ProbeWindow, screen, &mut window as *mut H as isize, 0);
        (result as i32, window)
    }

    /// # Safety
    /// `window` was made by [`Self::probe_window`] and is not used again.
    pub unsafe fn window_delete(self, window: H) {
        self.call(EeDx7ObjOp::WindowDelete, window, 0, 0);
    }

    /// A `GEWindow`'s platform window.
    ///
    /// # Safety
    /// `window` is a live `GEWindow`.
    pub unsafe fn window_os(self, window: H) -> H {
        if cfg!(test) {
            self.call(EeDx7ObjOp::WindowOs, window, 0, 0) as H
        } else {
            (*crate::ge::cppobj::plain::<crate::ge::smallobj::EeGeWin>(window.expose_provenance())).os_window()
        }
    }

    /// `TSThread::DispatchWindowEvents()`.
    pub fn dispatch_events(self) {
        if cfg!(test) {
            // SAFETY: `DispatchEvents` takes no object; the tests' and replays' hosts answer it without one
            unsafe { self.call(EeDx7ObjOp::DispatchEvents, NULL, 0, 0) };
        } else {
            ee_base::ts::ee_ts_dispatch_window_events();
        }
    }
}

/// `GEUnpack*`/`GEPackColor` of the bilinear copy: the Graphics Engine's format tables (`ee_ge::pixel`).
pub(crate) struct FormatOps(pub(crate) u32);

#[allow(clippy::unnecessary_cast)]
impl PixelOps for FormatOps {
    fn unpack_red(&self, p: u32) -> u8 {
        pixel::unpack_red(self.0, p as u32)
    }
    fn unpack_green(&self, p: u32) -> u8 {
        pixel::unpack_green(self.0, p as u32)
    }
    fn unpack_blue(&self, p: u32) -> u8 {
        pixel::unpack_blue(self.0, p as u32)
    }
    fn unpack_alpha(&self, p: u32) -> u8 {
        pixel::unpack_alpha(self.0, p as u32)
    }
    fn pack(&self, red: i32, green: i32, blue: i32, alpha: i32) -> u32 {
        // `GEPackColor(format, (unsigned long)(long)red, ...)`
        pixel::pack(self.0, red as u32, green as u32, blue as u32, alpha as u32) as u32
    }
}

impl From<GeRectangle> for Rect {
    fn from(rect: GeRectangle) -> Self {
        Self { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
    }
}

/// The surface.
pub struct EeDx7Surface {
    objects: Objects,
    /// The C++ surface (`this`, as its `GESurface*`).
    pub(crate) owner: H,
    /// `mDescription`.
    pub desc: SurfaceDescription,
    /// `mAttachedSurfaces` (`GESurface*`).
    pub attached: Vec<H>,
    /// `mTransparencyColor` (a `GEColor`: red, green, blue).
    pub transparency: [f32; 3],
    /// `mSurface`.
    pub gx: H,
    /// `mParentScreen` (a `GEScreen*`).
    pub parent: H,
    /// `mMemoryAddress` (`Lock`).
    pub memory: *mut c_void,
    /// `mBytesPerRow` (`Lock`).
    pub bytes_per_row: u32,
    /// `mIsLocked`.
    pub locked: bool,
    /// `mIsTextLocked`.
    pub text_locked: bool,
}

/// # Safety
/// `p` is live; the reference is not held across a host call.
unsafe fn sf<'a>(p: *mut EeDx7Surface) -> &'a mut EeDx7Surface {
    &mut *p
}

/// Pixel `index` of `WIDTH` bytes (2 or 4, little-endian) in `image`; 0 outside it.
fn read_pixel<const WIDTH: usize>(image: &[Cell<u8>], index: i64) -> u32 {
    let at = usize::try_from(index).ok().and_then(|i| i.checked_mul(WIDTH));
    let pixel = at.and_then(|at| image.get(at..at.checked_add(WIDTH)?));
    pixel.map_or(0, |bytes| bytes.iter().rev().fold(0, |v, c| v << 8 | u32::from(c.get())))
}

/// Stores pixel `index` of `WIDTH` bytes in `image`; dropped outside it.
fn write_pixel<const WIDTH: usize>(image: &[Cell<u8>], index: u64, value: u32) {
    let at = usize::try_from(index).ok().and_then(|i| i.checked_mul(WIDTH));
    if let Some(pixel) = at.and_then(|at| image.get(at..at.checked_add(WIDTH)?)) {
        for (n, c) in pixel.iter().enumerate() {
            c.set((value >> (8 * n)) as u8);
        }
    }
}

#[test]
fn pixels_read_and_write_little_endian_inside_the_image() {
    let mut bytes = [0x11u8, 0x22, 0x33, 0x44, 0x55, 0x66];
    let image = Cell::from_mut(&mut bytes[..]).as_slice_of_cells();
    assert_eq!(read_pixel::<4>(image, 0), 0x4433_2211);
    assert_eq!(read_pixel::<2>(image, 2), 0x6655);
    assert_eq!((read_pixel::<2>(image, 3), read_pixel::<4>(image, 1), read_pixel::<2>(image, -1)), (0, 0, 0));
    write_pixel::<2>(image, 1, 0xbeef);
    write_pixel::<2>(image, 3, 0xffff); // outside: dropped
    write_pixel::<4>(image, u64::MAX, 0xffff_ffff);
    assert_eq!(bytes, [0x11, 0x22, 0xef, 0xbe, 0x55, 0x66]);
}

/// Copy a locked 32-bit image without including row padding or assuming alignment.
fn packed_pixels(bytes: &[u8], pitch: usize, size: [u32; 2]) -> Option<Vec<u32>> {
    let [width, height] = size.map(|v| v as usize);
    let row = width.checked_mul(4)?;
    if row == 0 || height == 0 || pitch < row {
        return None;
    }
    let length = (height - 1).checked_mul(pitch)?.checked_add(row)?;
    let data = bytes.get(..length)?;
    let mut out = Vec::with_capacity(width.checked_mul(height)?);
    for line in data.chunks(pitch) {
        out.extend(line[..row].as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes));
    }
    Some(out)
}

#[test]
fn pixels_skip_padding_and_reject_short_or_overflowing_rows() {
    let bytes = [1, 0, 0, 0, 99, 2, 0, 0, 0];
    assert_eq!(packed_pixels(&bytes, 5, [1, 2]), Some(vec![1, 2]));
    assert_eq!(packed_pixels(&bytes[..8], 5, [1, 2]), None);
    assert_eq!(packed_pixels(&bytes, 3, [1, 2]), None);
    assert_eq!(packed_pixels(&bytes, usize::MAX, [1, 2]), None);
}

#[cfg(not(test))]
impl EeDx7Surface {
    /// Snapshot the current lock. The caller can drop the lock before processing pixels.
    pub fn locked_pixels32(&self) -> Option<Vec<u32>> {
        if !self.locked || self.desc.mPixelDepth != 32 {
            return None;
        }
        let copy =
            |bytes: &[u8]| packed_pixels(bytes, self.bytes_per_row as usize, [self.desc.mWidth, self.desc.mHeight]);
        crate::dx7::gx::with_surface_bytes(self.gx, copy)
    }
}

impl EeDx7Surface {
    /// `mSurface`, typed (every surface the screen made has one).
    pub fn surface(&self) -> GxSurface {
        GxSurface::of(self.gx).expect("a DX7 surface over a GX surface")
    }

    /// The objects around surface `p`.
    ///
    /// # Safety
    /// `p` is live.
    unsafe fn objects(p: *mut Self) -> Objects {
        sf(p).objects // copied out: no reference lives across the call
    }

    /// The object of another surface (`static_cast<DX7Surface*>(surface)`).
    ///
    /// # Safety
    /// `p` is live; `surface` is a live `DX7Surface`.
    pub unsafe fn object_of(p: *mut Self, surface: H) -> *mut Self {
        Self::objects(p).surface_object(surface)
    }

    /// `DX7Surface(inSurface, inDescription, inParentScreen)`: unlocked, no attachments.
    pub fn create(host: EeDx7ObjHostFn, owner: H, gx: H, desc: SurfaceDescription, parent: H) -> *mut Self {
        Box::into_raw(Box::new(EeDx7Surface {
            objects: Objects::new(host),
            owner,
            desc,
            attached: Vec::new(),
            transparency: [1.0; 3], // GEColor(): white
            gx,
            parent,
            memory: NULL,
            bytes_per_row: 0,
            locked: false,
            text_locked: false,
        }))
    }

    /// `~DX7Surface`: ends any text lock, dereferences the attached surfaces, releases the GX surface (not a back
    /// buffer's: the flip chain owns it), then frees the object.
    pub fn delete<G: Gx>(mut self, gx: &mut G) {
        self.text_unlock();
        for &surface in &self.attached {
            // SAFETY: this surface holds a reference to each attached surface (a chain never contains itself), and
            // gives it up here
            unsafe { self.objects.surface_dereference(surface) };
        }
        if self.desc.mType != 7 {
            gx.release_surface(self.surface());
        }
    }

    /// `AttachSurface`: attaches `other` and keeps a reference to it (its `GESurface`); native error on failure.
    pub fn attach_surface<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, other: &EeDx7Surface) -> i32 {
        let result = surface::attach(gx, host, self.surface(), other.surface());
        if result == K_OK {
            // SAFETY: a live surface's owner is the live `GESurface` that holds it
            unsafe { self.objects.surface_reference(other.owner) };
            self.attached.push(other.owner);
        }
        result
    }

    /// `DetachSurface`: detaches the attached surface at `index` and drops its reference; native error on failure.
    pub fn detach_surface<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O, index: usize) -> i32 {
        let child = self.attached[index];
        // SAFETY: this surface holds a reference to each attached surface, so the child is live until the
        // dereference that gives that reference up; it is not this surface, and only its GX surface is read
        unsafe {
            let other = (*self.objects.surface_object(child)).surface();
            let result = surface::detach(gx, host, self.surface(), other);
            if result == K_OK {
                self.attached.remove(index);
                self.objects.surface_dereference(child);
            }
            result
        }
    }

    /// [`Self::delete`] by pointer (the replays' and tests' callers).
    ///
    /// # Safety
    /// `p` was made by [`Self::create`] and is not used again.
    pub unsafe fn destroy<G: Gx>(p: *mut Self, gx: &mut G) {
        (*Box::from_raw(p)).delete(gx);
    }

    /// [`Self::attach_surface`] by pointer and handle (the replays' and tests' callers).
    ///
    /// # Safety
    /// `p` is live; `surface` is a live `DX7Surface` other than `p`'s.
    pub unsafe fn attach<G: Gx, O: Host>(p: *mut Self, gx: &mut G, host: &mut O, surface: H) -> i32 {
        let other = &*Self::object_of(p, surface);
        sf(p).attach_surface(gx, host, other)
    }

    /// The first attached surface, or null for an empty chain.
    #[cfg(not(test))]
    pub(crate) fn first_attached(&self) -> H {
        self.attached.first().copied().unwrap_or(NULL)
    }

    /// Clearing the whole surface needs no logical rectangle or host metrics.
    pub fn clear_full<G: Gx, O: Host>(&self, gx: &mut G, host: &mut O, color: [f32; 3], alpha: f32) -> i32 {
        let fill = pixel::pack_float(self.desc.mPixelFormat, color[0], color[1], color[2], alpha) as u32;
        surface::clear(gx, host, self.surface(), None, fill)
    }

    /// This surface's `DX7Metrics`: the logical size members of its `GESurface` and its own pixel size.
    fn own_metrics(&self) -> LogicalMetrics {
        // SAFETY: a live surface's owner is the live `GESurface` that holds it; only its logical members are read
        let logical = unsafe { self.objects.surface_logical(self.owner) };
        LogicalMetrics { pixel_width: self.desc.mWidth, pixel_height: self.desc.mHeight, ..logical }
    }

    /// `Clear`: fills a logical rectangle, or the whole surface when `rect` is `None`.
    pub fn fill<G: Gx, O: Host>(
        &self,
        gx: &mut G,
        host: &mut O,
        rect: Option<GeRectangle>,
        color: [f32; 3],
        alpha: f32,
    ) -> i32 {
        let Some(rect) = rect else {
            return self.clear_full(gx, host, color, alpha);
        };
        let fill = pixel::pack_float(self.desc.mPixelFormat, color[0], color[1], color[2], alpha) as u32;
        let pixels = Some(surface::to_irect(surface::pixel_rect(rect.into(), Some(&self.own_metrics()))));
        surface::clear(gx, host, self.surface(), pixels, fill)
    }

    /// `CopyTo`: blits a logical source rectangle onto `target`'s logical rectangle, optionally colour-keyed.
    pub fn blit_to<G: Gx, O: Host>(
        &self,
        gx: &mut G,
        host: &mut O,
        target: &EeDx7Surface,
        source: GeRectangle,
        destination: GeRectangle,
        transparent: bool,
    ) -> i32 {
        let s = surface::to_irect(surface::pixel_rect(source.into(), Some(&self.own_metrics())));
        let d = surface::to_irect(surface::pixel_rect(destination.into(), Some(&target.own_metrics())));
        surface::copy_to(gx, host, self.surface(), target.surface(), s, d, transparent)
    }

    /// `CopyWithFilter` into `target` (`None`: within this surface): the logical rectangles in each surface's pixels,
    /// then the 32-bit or 16-bit bilinear copy by this surface's depth.
    pub fn filter_to<G: Gx, O: Host>(
        &mut self,
        gx: &mut G,
        host: &mut O,
        target: Option<&mut EeDx7Surface>,
        source: GeRectangle,
        destination: GeRectangle,
    ) -> i32 {
        let s = surface::pixel_rect(source.into(), Some(&self.own_metrics()));
        let target_metrics = target.as_deref().unwrap_or(self).own_metrics();
        let d = surface::pixel_rect(destination.into(), Some(&target_metrics));
        let wide = self.desc.mPixelDepth == 32;
        Self::copy_filtered(self, target, gx, host, s, d, wide)
    }

    /// `GetAllocatedSize`: this surface's bytes plus every attached surface's.
    pub fn size_in_bytes(&self) -> u32 {
        let d = self.desc;
        let own = surface::own_size(d.mPixelDepth as u32, d.mHeight as u32, d.mWidth as u32) as u32;
        self.attached.iter().fold(own, |size, &child| {
            // SAFETY: this surface holds a reference to each attached surface, so each is live; a chain never contains
            // itself, and its size is only read
            size.wrapping_add(unsafe { self.objects.surface_allocated_size(child) })
        })
    }

    /// [`Self::fill`] by pointer (the replays' and tests' callers).
    ///
    /// # Safety
    /// `p` is live.
    pub unsafe fn clear<G: Gx, O: Host>(
        p: *mut Self,
        gx: &mut G,
        host: &mut O,
        rect: Option<GeRectangle>,
        color: [f32; 3],
        alpha: f32,
    ) -> i32 {
        (*p).fill(gx, host, rect, color, alpha)
    }

    /// [`Self::blit_to`] by pointer and handle (the replays' and tests' callers).
    ///
    /// # Safety
    /// `p` is live; `target` is a live `DX7Surface`.
    pub unsafe fn copy_to<G: Gx, O: Host>(
        p: *mut Self,
        gx: &mut G,
        host: &mut O,
        target: H,
        source: GeRectangle,
        destination: GeRectangle,
        transparent: bool,
    ) -> i32 {
        let target = &*Self::object_of(p, target);
        (*p).blit_to(gx, host, target, source, destination, transparent)
    }

    /// [`Self::filter_to`] by pointer and handle (the replays' and tests' callers).
    ///
    /// # Safety
    /// `p` is live; `target` is a live `DX7Surface`.
    pub unsafe fn copy_with_filter<G: Gx, O: Host>(
        p: *mut Self,
        gx: &mut G,
        host: &mut O,
        target: H,
        source: GeRectangle,
        destination: GeRectangle,
    ) -> i32 {
        let t = Self::object_of(p, target);
        let other = if t == p { None } else { Some(sf(t)) };
        sf(p).filter_to(gx, host, other, source, destination)
    }

    /// `Copy16BitWithFilter`/`Copy32BitWithFilter` from `source` into `target` (`None`: the source itself, as a
    /// copy within one surface): locks both, copies, unlocks; returns the source's `Unlock` result (a failed target
    /// lock is not reported). Reads outside a locked image are 0 and writes outside it are dropped (out of bounds in
    /// the original).
    fn copy_filtered<G: Gx, O: Host>(
        source: &mut Self,
        mut target: Option<&mut Self>,
        gx: &mut G,
        host: &mut O,
        s: Rect,
        d: Rect,
        wide: bool,
    ) -> i32 {
        let result = source.lock(gx, host);
        if result != K_OK {
            return result;
        }
        let target_locked = match target.as_deref_mut() {
            Some(t) => t.lock(gx, host),
            None => source.lock(gx, host), // locked again, as the original's second `Lock`
        } == K_OK;
        if target_locked {
            let ops = FormatOps(source.desc.mPixelFormat);
            let source_pitch = source.bytes_per_row;
            let target_pitch = target.as_deref().map_or(source_pitch, |t| t.bytes_per_row);
            let from = source.locked_cells();
            let to = match target.as_deref_mut() {
                Some(t) => t.locked_cells(),
                None => from,
            };
            if wide {
                let (read, write) = (|i| read_pixel::<4>(from, i), |i, v| write_pixel::<4>(to, i, v));
                copy_with_filter(&ops, s, d, source_pitch / 4, target_pitch / 4, read, write);
            } else {
                let (read, write) = (|i| read_pixel::<2>(from, i), |i, v| write_pixel::<2>(to, i, v));
                copy_with_filter(&ops, s, d, source_pitch / 2, target_pitch / 2, read, write);
            }
            match target {
                Some(t) => t.unlock(gx, host),
                None => source.unlock(gx, host),
            };
        }
        source.unlock(gx, host)
    }

    /// The locked image's bytes, as cells so that a copy within one surface may read and write it at once: the one
    /// boundary where the lock's pointer becomes a slice. Empty when not locked.
    fn locked_cells(&mut self) -> &[Cell<u8>] {
        if !self.locked || self.memory.is_null() {
            return &[];
        }
        let length = self.bytes_per_row as usize * self.desc.mHeight as usize;
        // SAFETY: a locked surface's `memory` is the start of its GX pixel buffer of `bytes_per_row` x height bytes,
        // which stays allocated and in place until `unlock`; `&mut self` keeps this the only view of it
        let bytes = unsafe { std::slice::from_raw_parts_mut(self.memory.cast::<u8>(), length) };
        Cell::from_mut(bytes).as_slice_of_cells()
    }

    /// [`Self::detach_surface`] by pointer (the replays' and tests' callers).
    ///
    /// # Safety
    /// `p` is live; `index` is one of its attached surfaces.
    pub unsafe fn detach<G: Gx, O: Host>(p: *mut Self, gx: &mut G, host: &mut O, index: usize) -> i32 {
        sf(p).detach_surface(gx, host, index)
    }

    /// `Flip`.
    pub fn flip<G: Gx, O: Host>(&self, gx: &mut G, host: &mut O, wait: bool) -> i32 {
        surface::flip(gx, host, self.surface(), wait)
    }

    /// [`Self::size_in_bytes`] by pointer (the replays' and tests' callers).
    ///
    /// # Safety
    /// `p` is live.
    pub unsafe fn allocated_size(p: *mut Self) -> u32 {
        (*p).size_in_bytes()
    }

    /// `Lock`: records the memory address and row pitch.
    pub fn lock<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O) -> i32 {
        match surface::lock(gx, host, self.surface()) {
            Ok(locked) => {
                self.memory = locked.memory;
                self.locked = true;
                self.bytes_per_row = locked.pitch as u32;
                K_OK
            }
            Err(result) => result,
        }
    }

    /// `RestoreSurface`.
    pub fn restore<G: Gx, O: Host>(&self, gx: &mut G, host: &mut O) -> i32 {
        surface::restore(gx, host, self.surface())
    }

    /// `SetTransparencyColor`: the source colour key of transparent blits.
    pub fn set_transparency_color<G: Gx>(&mut self, gx: &mut G, color: [f32; 3]) {
        self.transparency = color;
        let key = pixel::pack_float(self.desc.mPixelFormat, color[0], color[1], color[2], 1.0) as u32;
        surface::set_transparency_color(gx, self.surface(), key);
    }

    /// `TextLock`.
    pub fn text_lock(&mut self) -> i32 {
        let (next, result) = surface::text_lock(self.text_locked);
        self.text_locked = next;
        result
    }

    /// `TextUnlock`.
    pub fn text_unlock(&mut self) -> i32 {
        let (next, result) = surface::text_unlock(self.text_locked);
        self.text_locked = next;
        result
    }

    /// `Unlock` (an unlocked surface is not an error).
    pub fn unlock<G: Gx, O: Host>(&mut self, gx: &mut G, host: &mut O) -> i32 {
        let (result, cleared) = surface::unlock(gx, host, self.surface());
        if cleared {
            self.locked = false;
        }
        result
    }

    /// `GetWidth`/`GetHeight`: the explicit logical size when set, else the pixels shifted by the logical shift (never
    /// below 1).
    pub fn logical_size(&self, set: u32, shift: u32, height: bool) -> u32 {
        let d = self.desc;
        let pixels = if height { d.mHeight } else { d.mWidth };
        if set != 0 {
            set
        } else if shift == 0 || pixels.wrapping_shr(shift as u32) == 0 {
            pixels
        } else {
            pixels.wrapping_shr(shift as u32)
        }
    }
}

#[cfg(not(test))]
pub use ffi::*;

#[cfg(not(test))]
mod ffi {
    use super::*;
    use crate::dx7::gx::RawGx;

    pub unsafe fn ee_dx7sf_new(
        host: EeDx7ObjHostFn,
        owner: *mut c_void,
        gx: *mut c_void,
        description: *const SurfaceDescription,
        parent: *mut c_void,
    ) -> *mut EeDx7Surface {
        EeDx7Surface::create(host, owner, gx, *description, parent)
    }

    pub unsafe fn ee_dx7sf_destroy(p: *mut EeDx7Surface) {
        (*Box::from_raw(p)).delete(&mut RawGx)
    }
}
