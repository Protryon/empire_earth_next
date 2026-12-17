//! The Graphics Engine's shells: the objects the game and the DX7 plug-in pass around by address (R4.3, seventeenth
//! part), each over its Rust object.
//!
//! The reference-counted ones (`GETexture`, `GESurface`) live in an `Arc`: their handle is the `Arc`'s data pointer,
//! `Reference()` and `Dereference()` its strong count, and the last reference destroys the Rust object by its kind
//! ([`CppCounted`]). A host holds such a shell as a typed handle ([`Shared`], [`TextureShell`], [`SurfaceShell`]),
//! made once from the address its trait hands it; each handle has one audited dereference. A screen is a plain Rust
//! record ([`GameScreen`]); a window or a texture manager is its Rust object behind one pointer ([`Slot`]).
//!
//! No reference made here is held across a call into C++.

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;

use crate::dx7::api::Gx;

/// What a counted object is, and so how its Rust object is destroyed with its last reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountedKind {
    /// A test's object: its Rust object belongs to the test.
    Borrowed,
    /// `GETexture`
    Texture,
    /// `GESurface`
    Surface,
}

/// A reference-counted GE object (`GETexture`, `GESurface`), held in an `Arc` whose data pointer is its handle: its
/// kind, its Rust object, and a surface's logical shift (`mLogicalShift`; a texture's stays 0). A surface's logical
/// width and height were never set, so its logical size is its pixel size shifted.
pub struct CppCounted {
    /// The class (fixed when made).
    kind: CountedKind,
    /// The Rust object (`mRust`): set once, right after the object is made (the Rust object is handed its owner).
    rust: Cell<*mut c_void>,
    /// A surface's `mLogicalShift`.
    logical_shift: Cell<u32>,
}

impl CppCounted {
    fn new(kind: CountedKind) -> Self {
        Self { kind, rust: Cell::new(std::ptr::null_mut()), logical_shift: Cell::new(0) }
    }

    /// A new object of `kind` (one reference), its Rust object made by `rust` from the object's handle (the `Arc`'s
    /// data pointer).
    // the `Arc` is a strong count, not a share between threads: its handle crosses no thread with a live borrow
    #[allow(clippy::arc_with_non_send_sync)]
    fn make(kind: CountedKind, rust: impl FnOnce(usize) -> *mut c_void) -> Shared {
        let object = Arc::new(Self::new(kind));
        let handle = Arc::as_ptr(&object).expose_provenance();
        object.rust.set(rust(handle));
        Shared(NonNull::new(Arc::into_raw(object).cast_mut()).expect("an Arc"))
    }
}

impl CppCounted {
    /// The last reference's teardown: the Rust object destroyed by its kind, its GX surfaces released through `gx`.
    fn destroy(self, gx: &mut dyn Gx) {
        let rust = self.rust.get();
        // SAFETY: the last reference is gone; the Rust object was made for this owner and is destroyed once
        unsafe {
            match self.kind {
                CountedKind::Borrowed => {}
                CountedKind::Texture => Box::from_raw(rust.cast::<crate::ge::texobj_tex::EeGeTexture>()).destroy(gx),
                CountedKind::Surface => Box::from_raw(rust.cast::<crate::dx7::surfobj::EeDx7Surface>()).delete(gx),
            }
        }
    }
}

/// The GX for a release whose caller has none in reach yet (the system's, locked per call), until the frame hands
/// one down (the graphics-system plan's step (c)). Never inside a call that already holds the system. Under
/// `cargo test`, a recorder (no game surface is made there).
#[cfg(not(test))]
pub fn outer_gx() -> crate::dx7::gx::RawGx {
    crate::dx7::gx::RawGx
}

/// The GX for a release whose caller has none in reach yet: under `cargo test`, a recorder.
#[cfg(test)]
pub fn outer_gx() -> crate::dx7::api::test_recorder::Recorder {
    crate::dx7::api::test_recorder::Recorder::default()
}

/// A reference-counted object a host holds (`GETexture*`, `GESurface*`): its kind, its strong count and its last
/// release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared(NonNull<CppCounted>);

impl Shared {
    /// The object at `handle` (None for 0).
    ///
    /// # Safety
    /// `handle` is 0 or a live counted object, and stays live while the value (or a copy) is used.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        NonNull::new(std::ptr::with_exposed_provenance_mut::<CppCounted>(handle)).map(Self)
    }

    /// The object's address.
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    fn header<'a>(self) -> &'a CppCounted {
        // SAFETY: live by `from_handle`'s contract; the borrow ends with the caller's statement
        unsafe { self.0.as_ref() }
    }

    /// `Reference()`: one more strong reference.
    pub fn reference(self) {
        // SAFETY: an `Arc`'s live data pointer (`from_handle`'s contract)
        unsafe { Arc::increment_strong_count(self.0.as_ptr()) }
    }

    /// `mReferenceCount`: the strong count.
    pub fn count(self) -> u32 {
        // SAFETY: an `Arc`'s live data pointer (`from_handle`'s contract), not released here
        let arc = std::mem::ManuallyDrop::new(unsafe { Arc::from_raw(self.0.as_ptr()) });
        Arc::strong_count(&arc) as u32
    }

    /// What the object is (and so how its last reference destroys it).
    pub fn kind(self) -> CountedKind {
        self.header().kind
    }

    /// Whether the object holds its Rust object yet.
    pub fn has_object(self) -> bool {
        !self.header().rust.get().is_null()
    }

    fn object(self) -> *mut c_void {
        self.header().rust.get()
    }

    /// `UReferenceCounter::Dereference()`: the last reference destroys the object and its Rust object, releasing
    /// its GX surfaces through `gx`.
    pub fn release(self, gx: &mut dyn Gx) {
        // SAFETY: a reference the caller holds (`from_handle`'s contract), given up here and not used after
        let arc = unsafe { Arc::from_raw(self.0.as_ptr()) };
        if let Some(last) = Arc::into_inner(arc) {
            last.destroy(gx);
        }
    }
}

/// A `GETexture*` a host holds: its [`Shared`] header and its texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureShell(Shared);

impl TextureShell {
    /// The texture shell at `handle` (None for 0).
    ///
    /// # Safety
    /// As [`Shared::from_handle`], over a texture.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        Shared::from_handle(handle).map(Self)
    }

    /// The reference-counted header.
    pub fn shared(self) -> Shared {
        self.0
    }

    /// The texture, for the calls that may reach it again (`Promote`, `Dereference`).
    pub fn object(self) -> *mut crate::ge::texobj_tex::EeGeTexture {
        self.0.object().cast()
    }

    /// The texture, borrowed for the caller's statement (the handle is live, not owned).
    pub fn get<'a>(self) -> &'a mut crate::ge::texobj_tex::EeGeTexture {
        // SAFETY: a texture shell holds its live texture (`from_handle`'s contract)
        unsafe { &mut *self.object() }
    }

    /// `texture->Dereference()`: the texture may delete itself, so no borrow outlives the call.
    pub fn dereference(self, gx: &mut dyn Gx) {
        // SAFETY: a texture shell holds its live texture (`from_handle`'s contract); the borrow ends with the read
        unsafe { (*self.object()).handles() }.dereference(gx);
    }
}

/// A `GESurface*` a host holds: its header, its logical shift and its Rust surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceShell(Shared);

impl SurfaceShell {
    /// The surface shell at `handle` (None for 0).
    ///
    /// # Safety
    /// As [`Shared::from_handle`], over a surface.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        Shared::from_handle(handle).map(Self)
    }

    /// The surface's address (`GESurface*`).
    pub fn handle(self) -> usize {
        self.0.handle()
    }

    /// The reference-counted header.
    pub fn shared(self) -> Shared {
        self.0
    }

    /// The Rust surface, borrowed for the caller's statement.
    pub fn surface<'a>(self) -> &'a mut crate::dx7::surfobj::EeDx7Surface {
        // SAFETY: a live surface shell over its live Rust surface (`from_handle`'s contract), a distinct allocation
        unsafe { &mut *self.surface_ptr() }
    }

    /// The Rust surface's address (the plug-in's calls that take it).
    pub fn surface_ptr(self) -> *mut crate::dx7::surfobj::EeDx7Surface {
        self.0.object().cast()
    }

    /// `mLogicalShift`.
    pub fn logical_shift(self) -> u32 {
        self.0.header().logical_shift.get()
    }

    /// `SetLogicalShift(shift)`.
    pub fn set_logical_shift(self, shift: u32) {
        self.0.header().logical_shift.set(shift);
    }

    /// `GetWidth()` (`height` false) / `GetHeight()`: the logical size (no logical size set: the pixel size shifted).
    pub fn logical_size(self, height: bool) -> u32 {
        self.surface().logical_size(0, self.logical_shift(), height)
    }

    /// `mLogicalWidth`, `mLogicalHeight`, `mLogicalShift`: the logical members alone (the Rust surface is not read).
    /// Nothing sets a logical width or height: both are 0.
    pub fn logical_members(self) -> (u32, u32, u32) {
        (0, 0, self.logical_shift())
    }

    /// `GetAllocatedSize()`.
    pub fn allocated_size(self) -> u32 {
        self.surface().size_in_bytes()
    }

    /// `CopyTo(target, source, destination)` without transparency, through the game's GX.
    #[cfg(not(test))]
    pub fn copy_to(
        self,
        target: SurfaceShell,
        source: ee_base::math::types::GeRectangle,
        destination: ee_base::math::types::GeRectangle,
    ) -> i32 {
        use crate::dx7::gx::{RawGx, RawHost};
        use crate::dx7::surfobj::EeDx7Surface;
        let from: &EeDx7Surface = self.surface();
        let to: &EeDx7Surface = if target == self { from } else { target.surface() };
        from.blit_to(&mut RawGx, &mut RawHost, to, source, destination, false)
    }

    /// `CopyWithFilter(target, source, destination)`, through the game's GX.
    #[cfg(not(test))]
    pub fn copy_with_filter(
        self,
        target: SurfaceShell,
        source: ee_base::math::types::GeRectangle,
        destination: ee_base::math::types::GeRectangle,
    ) {
        use crate::dx7::gx::{RawGx, RawHost};
        let to = (target != self).then(|| target.surface());
        self.surface().filter_to(&mut RawGx, &mut RawHost, to, source, destination);
    }
}

/// A GE object that is one pointer to its Rust object: the slot the game hands around by its address (a
/// `GETextureManager*` is the game's manager slot).
pub struct Slot<T>(NonNull<*mut T>);

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Slot<T> {}

impl<T> PartialEq for Slot<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> core::fmt::Debug for Slot<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Slot({:#x})", self.handle())
    }
}

impl<T> Slot<T> {
    /// The slot at `handle` (None for 0).
    ///
    /// # Safety
    /// `handle` is 0 or a live slot holding null or a live object, both live while the value is used.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        NonNull::new(std::ptr::with_exposed_provenance_mut::<*mut T>(handle)).map(Self)
    }

    /// The slot's address (the `GEWindow*`, the `GETextureManager*`).
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    /// The object's address (null before it is made).
    pub fn object(self) -> *mut T {
        // SAFETY: a live slot (`from_handle`'s contract)
        unsafe { *self.0.as_ptr() }
    }

    /// The object, borrowed for the caller's statement (None before it is made).
    pub fn get<'a>(self) -> Option<&'a mut T> {
        // SAFETY: the slot's object is null or live (`from_handle`'s contract)
        unsafe { self.object().as_mut() }
    }
}

/// A `GEWindow*`: the address of its boxed [`GameWindow`] (`game_hosts::probe_new_window`).
///
/// [`GameWindow`]: crate::ge::smallobj::GameWindow
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowShell(NonNull<crate::ge::smallobj::GameWindow>);

impl WindowShell {
    /// The window at `handle` (None for 0).
    ///
    /// # Safety
    /// `handle` is 0 or a live window, live while the value is used.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        NonNull::new(std::ptr::with_exposed_provenance_mut(handle)).map(Self)
    }

    /// The window's address (the `GEWindow*`).
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    /// The window's address.
    pub fn object(self) -> *mut crate::ge::smallobj::GameWindow {
        self.0.as_ptr()
    }

    /// The window, borrowed for the caller's statement.
    pub fn get<'a>(self) -> &'a mut crate::ge::smallobj::GameWindow {
        // SAFETY: live by `from_handle`'s contract
        unsafe { &mut *self.0.as_ptr() }
    }
}

/// A `GETextureManager*`.
#[cfg(not(test))]
pub type ManagerShell = Slot<crate::ge::texobj::TextureManager>;

/// A `GEScreen`: its texture manager, its rasterizer index and its Rust screen (`mDX7`; dx7 scrobj.rs), reached by
/// its address (`GEScreen*`).
pub struct GameScreen {
    pub texture_manager: *mut c_void,
    pub rasterizer_index: u32,
    pub dx7: Option<Box<crate::dx7::scrobj::EeDx7Screen>>,
}

/// A `GEScreen*` a host holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenShell(NonNull<GameScreen>);

impl ScreenShell {
    /// The screen at `handle` (None for 0).
    ///
    /// # Safety
    /// `handle` is 0 or a live screen from [`made::screen_make`], live while the value is used.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        NonNull::new(handle as *mut GameScreen).map(Self)
    }

    /// The screen's address (`GEScreen*`).
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    /// The screen, borrowed for the caller's statement.
    pub fn get<'a>(self) -> &'a mut GameScreen {
        // SAFETY: live by `from_handle`'s contract
        unsafe { &mut *self.0.as_ptr() }
    }
}

/// The GE shells Rust allocates: textures, surfaces and screens.
pub mod made {
    #[cfg(not(test))]
    use super::*;

    // ---- Rust-allocated GE shells (Batch B: moved out of User Interface.cpp's C++ hosts) ----

    /// `new GETexture(manager)`: a texture shell (one reference) over its object, served by the game's host; its
    /// last reference destroys the object ([`CppCounted`]'s drop).
    #[cfg(not(test))]
    pub fn texture_make(manager: usize) -> TextureShell {
        use crate::ge::texobj_tex::{EeGeTexture, GameTextureHost};
        TextureShell(CppCounted::make(CountedKind::Texture, |owner| {
            Box::into_raw(EeGeTexture::new(&GameTextureHost, owner, manager)).cast()
        }))
    }

    /// `new GETexture(surface, manager)`.
    #[cfg(not(test))]
    pub fn texture_make_on_surface(surface: SurfaceShell, manager: usize) -> TextureShell {
        let texture = texture_make(manager);
        texture.get().construct_on_surface(surface.handle());
        texture
    }

    /// `new GESurface(gx_surface, desc, parent)`.
    #[cfg(not(test))]
    pub fn surface_make(
        gx_surface: Option<crate::dx7::api::GxSurface>,
        desc: &crate::dx7::api::SurfaceDescription,
        parent: ScreenShell,
    ) -> SurfaceShell {
        let surface = CppCounted::make(CountedKind::Surface, |owner| {
            let owner = NonNull::new(std::ptr::with_exposed_provenance_mut(owner)).expect("an Arc");
            use crate::dx7::surfobj::{EeDx7Surface, GameObjects};
            let surface = EeDx7Surface::create(&GameObjects, SurfaceShell(Shared(owner)), gx_surface, *desc, parent);
            Box::into_raw(Box::new(surface)).cast()
        });
        SurfaceShell(surface)
    }

    /// A `GEScreen` its maker owns, given back with [`OwnedScreen::destroy`] (`delete (GEScreen*)p`). [`ScreenShell`]
    /// is its view.
    #[derive(Debug)]
    pub struct OwnedScreen(Option<super::ScreenShell>);

    impl OwnedScreen {
        /// The screen's view (live while this owner is).
        pub fn shell(&self) -> super::ScreenShell {
            self.0.expect("a screen not yet given back")
        }

        /// The screen's box, taken once.
        fn take(&mut self) -> Option<Box<super::GameScreen>> {
            let screen = self.0.take()?;
            // SAFETY: the owner holds the screen `screen_make` boxed; `take` leaves none, so it is freed once
            Some(unsafe { Box::from_raw(screen.0.as_ptr()) })
        }

        /// `delete (GEScreen*)p`: the DX7 screen's display released on `gx`, then the screen freed.
        pub fn destroy<G: crate::dx7::api::Gx>(mut self, gx: &mut G) {
            if let Some(screen) = self.take().and_then(|mut b| b.dx7.take()) {
                screen.destroy(gx);
            }
        }
    }

    impl Drop for OwnedScreen {
        /// A screen dropped without [`OwnedScreen::destroy`]: freed, its display left to the process (no GX here).
        fn drop(&mut self) {
            if let Some(b) = self.take() {
                debug_assert!(b.dx7.is_none(), "a screen dropped without OwnedScreen::destroy");
            }
        }
    }

    /// `new GEScreen(NULL, dd, UString(name), attached, shares_primary)`.
    #[cfg(not(test))]
    pub fn screen_make<G: crate::dx7::api::Gx>(
        gx: &mut G,
        dd: crate::dx7::api::GxDisplay,
        name: &str,
        attached: bool,
        shares_primary: bool,
    ) -> OwnedScreen {
        use crate::dx7::gx::RawHost;
        use crate::dx7::scrobj::EeDx7Screen;
        use crate::dx7::surfobj::GameObjects;
        let s = Box::into_raw(Box::new(GameScreen {
            texture_manager: core::ptr::null_mut(),
            rasterizer_index: 0,
            dx7: None,
        }));
        let owner = ScreenShell(NonNull::new(s).expect("a box"));
        let dx7 = EeDx7Screen::create(&GameObjects, owner, dd, name, attached, shares_primary);
        // SAFETY: the screen was just made; its record is borrowed for the constructor only
        let dx7 = unsafe { (*s).dx7.insert(Box::new(dx7)) };
        dx7.start(gx, &mut RawHost);
        OwnedScreen(Some(owner))
    }
}

/// The unit tests' counted objects.
#[cfg(test)]
pub mod testing {
    use super::*;

    /// A counted object around a Rust object the test keeps (one reference).
    pub fn new_counted(rust: *mut c_void) -> Shared {
        CppCounted::make(CountedKind::Borrowed, |_| rust)
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn counted_objects_hold_their_rust_object_after_the_count() {
        let mut target = 7u32;
        let shared = new_counted(std::ptr::from_mut(&mut target).cast());
        unsafe {
            assert_eq!(Shared::from_handle(shared.handle()), Some(shared));
            assert_eq!(*shared.object().cast::<u32>(), 7);
            assert!(Shared::from_handle(0).is_none());
        }
        assert_eq!(shared.count(), 1);
        shared.reference();
        assert_eq!(shared.count(), 2);
        let mut gx = crate::dx7::api::test_recorder::Recorder::default();
        shared.release(&mut gx);
        shared.release(&mut gx);
        let mut slot = std::ptr::from_mut(&mut target);
        let handle = std::ptr::from_mut(&mut slot).expose_provenance();
        unsafe {
            assert_eq!(Slot::<u32>::from_handle(handle).unwrap().get(), Some(&mut 7));
            assert!(Slot::<u32>::from_handle(0).is_none());
        }
    }
}
