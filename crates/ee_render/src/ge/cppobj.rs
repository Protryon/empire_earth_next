//! The Graphics Engine's shells: the objects the game and the DX7 plug-in pass around by address (R4.3, seventeenth
//! part), each over its Rust object.
//!
//! The reference-counted ones (`GETexture`, `GESurface`) live in an `Arc`: their handle is the `Arc`'s data pointer,
//! `Reference()` and `Dereference()` its strong count, and the last reference destroys the Rust object by its kind
//! ([`CppCounted`]). A host holds such a shell as a typed handle ([`Shared`], [`TextureShell`], [`SurfaceShell`]),
//! made once from the address its trait hands it; each handle has one audited dereference. A screen is a plain Rust
//! record ([`GameScreen`]); a window or a texture manager is its boxed Rust object.
//!
//! No reference made here is held across a call into C++.

use std::cell::Cell;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, Ordering};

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

/// A counted object's Rust object, by its class: set once, right after the object is made (the Rust object is
/// handed its owner).
#[derive(Clone, Copy, Debug)]
enum CountedObject {
    /// Not made yet: the class it will be.
    Unmade(CountedKind),
    /// A test's object.
    #[cfg(test)]
    Borrowed(NonNull<std::ffi::c_void>),
    // only the game's makers make these (none runs under `cargo test`)
    #[cfg_attr(test, allow(dead_code))]
    Texture(NonNull<crate::ge::texobj_tex::EeGeTexture>),
    #[cfg_attr(test, allow(dead_code))]
    Surface(NonNull<crate::dx7::surfobj::EeDx7Surface>),
}

/// A reference-counted GE object (`GETexture`, `GESurface`), boxed, its address its handle: its strong count
/// (`mReferenceCount`), its Rust object, and a surface's logical shift (`mLogicalShift`; a texture's stays 0). A
/// surface's logical width and height were never set, so its logical size is its pixel size shifted.
pub struct CppCounted {
    /// The strong count (atomic, as the `Arc` it replaced: counts may change on more than one thread).
    count: AtomicU32,
    /// The Rust object (`mRust`).
    object: Cell<CountedObject>,
    /// A surface's `mLogicalShift`.
    logical_shift: Cell<u32>,
}

impl CppCounted {
    /// A new object of `kind` (one reference), its Rust object made by `make` from the object's shell.
    fn make(kind: CountedKind, make: impl FnOnce(Shared) -> CountedObject) -> Shared {
        let object = Box::new(Self {
            count: AtomicU32::new(1),
            object: Cell::new(CountedObject::Unmade(kind)),
            logical_shift: Cell::new(0),
        });
        let shared = Shared(NonNull::from(Box::leak(object)));
        let made = make(shared);
        shared.header().object.set(made);
        shared
    }
}

impl CppCounted {
    /// The last reference's teardown: the Rust object destroyed by its kind, its GX surfaces released through `gx`.
    fn destroy(self, gx: &mut dyn Gx) {
        // SAFETY: the last reference is gone; the Rust object was boxed for this owner and is destroyed once
        unsafe {
            match self.object.get() {
                CountedObject::Unmade(_) => {}
                #[cfg(test)]
                CountedObject::Borrowed(_) => {}
                CountedObject::Texture(texture) => Box::from_raw(texture.as_ptr()).destroy(gx),
                CountedObject::Surface(surface) => Box::from_raw(surface.as_ptr()).delete(gx),
            }
        }
    }
}

/// The unit tests' GX: a recorder (no game surface is made under `cargo test`). The game's calls take theirs from
/// the caller.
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
        self.header().count.fetch_add(1, Ordering::Relaxed);
    }

    /// `mReferenceCount`: the strong count.
    pub fn count(self) -> u32 {
        self.header().count.load(Ordering::Acquire)
    }

    /// What the object is (and so how its last reference destroys it).
    pub fn kind(self) -> CountedKind {
        match self.header().object.get() {
            CountedObject::Unmade(kind) => kind,
            #[cfg(test)]
            CountedObject::Borrowed(_) => CountedKind::Borrowed,
            CountedObject::Texture(_) => CountedKind::Texture,
            CountedObject::Surface(_) => CountedKind::Surface,
        }
    }

    /// Whether the object holds its Rust object yet.
    pub fn has_object(self) -> bool {
        !matches!(self.header().object.get(), CountedObject::Unmade(_))
    }

    /// `UReferenceCounter::Dereference()`: the last reference destroys the object and its Rust object, releasing
    /// its GX surfaces through `gx`.
    pub fn release(self, gx: &mut dyn Gx) {
        if self.header().count.fetch_sub(1, Ordering::AcqRel) == 1 {
            // SAFETY: the last reference (`from_handle`'s contract): the box `make` leaked, freed once here
            unsafe { Box::from_raw(self.0.as_ptr()) }.destroy(gx);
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
    pub fn object(self) -> NonNull<crate::ge::texobj_tex::EeGeTexture> {
        match self.0.header().object.get() {
            CountedObject::Texture(texture) => texture,
            other => panic!("not a made texture: {other:?}"),
        }
    }

    /// The texture, borrowed for the caller's statement (the handle is live, not owned).
    pub fn get<'a>(self) -> &'a mut crate::ge::texobj_tex::EeGeTexture {
        // SAFETY: a texture shell holds its live texture (`from_handle`'s contract)
        unsafe { self.object().as_mut() }
    }

    /// `texture->Dereference()`: the texture may delete itself, so no borrow outlives the call.
    pub fn dereference(self, gx: &mut dyn Gx) {
        self.get().handles().dereference(gx);
    }
}

/// One reference to a texture, owned, held where a shell can't go: the old UI's tables and the graphics thread's
/// release queue, which other threads reach. The texture's address is published in an atomic; the reference is
/// given back with [`HeldTexture::dereference`] (dropping it keeps the texture alive).
#[derive(Debug)]
pub struct HeldTexture(std::sync::atomic::AtomicPtr<CppCounted>);

impl HeldTexture {
    /// `texture->Reference()`: one more reference to `texture`, held here.
    pub fn reference(texture: TextureShell) -> Self {
        texture.0.reference();
        Self(std::sync::atomic::AtomicPtr::new(texture.0 .0.as_ptr()))
    }

    /// The texture (live while the reference is held).
    pub fn shell(&self) -> TextureShell {
        let header = NonNull::new(self.0.load(Ordering::Acquire)).expect("a held texture");
        TextureShell(Shared(header))
    }

    /// `texture->Dereference()` (GETexture's own): the held reference given back.
    pub fn dereference(self, gx: &mut dyn Gx) {
        self.shell().dereference(gx);
    }
}

/// One reference to a surface, owned, held where a shell can't go (the game's loaders, its screen captures, the
/// graphics thread's release queue): the surface's address published in an atomic. Given back with
/// [`HeldSurface::release`] (dropping it keeps the surface alive).
#[derive(Debug)]
pub struct HeldSurface(std::sync::atomic::AtomicPtr<CppCounted>);

impl HeldSurface {
    /// The reference the caller holds to `surface` (a new surface's own), taken over.
    pub fn adopt(surface: SurfaceShell) -> Self {
        Self(std::sync::atomic::AtomicPtr::new(surface.0 .0.as_ptr()))
    }

    /// The surface (live while the reference is held).
    pub fn shell(&self) -> SurfaceShell {
        let header = NonNull::new(self.0.load(Ordering::Acquire)).expect("a held surface");
        SurfaceShell(Shared(header))
    }

    /// `surface->Dereference()`: the held reference given back (its last destroys the surface through `gx`).
    pub fn release(self, gx: &mut dyn Gx) {
        self.shell().shared().release(gx);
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
        let CountedObject::Surface(mut surface) = self.0.header().object.get() else {
            panic!("not a made surface");
        };
        // SAFETY: a live surface shell over its live Rust surface (`from_handle`'s contract), a distinct allocation
        unsafe { surface.as_mut() }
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

    /// `CopyTo(target, source, destination)` without transparency, through the caller's GX.
    #[cfg(not(test))]
    pub fn copy_to(
        self,
        mut gx: &mut dyn crate::dx7::api::Gx,
        target: SurfaceShell,
        source: ee_base::math::types::GeRectangle,
        destination: ee_base::math::types::GeRectangle,
    ) -> i32 {
        use crate::dx7::gx::RawHost;
        use crate::dx7::surfobj::EeDx7Surface;
        let from: &EeDx7Surface = self.surface();
        let to: &EeDx7Surface = if target == self { from } else { target.surface() };
        from.blit_to(&mut gx, &mut RawHost, to, source, destination, false)
    }

    /// `CopyWithFilter(target, source, destination)`, through the caller's GX.
    #[cfg(not(test))]
    pub fn copy_with_filter(
        self,
        mut gx: &mut dyn crate::dx7::api::Gx,
        target: SurfaceShell,
        source: ee_base::math::types::GeRectangle,
        destination: ee_base::math::types::GeRectangle,
    ) {
        use crate::dx7::gx::RawHost;
        let to = (target != self).then(|| target.surface());
        self.surface().filter_to(&mut gx, &mut RawHost, to, source, destination);
    }
}

/// A `GEWindow*`: the address of its boxed [`GameWindow`], owned by its
/// [`OwnedWindow`](crate::ge::game_hosts::OwnedWindow) (`game_hosts::create_game_window`).
///
/// [`GameWindow`]: crate::ge::smallobj::GameWindow
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowShell(NonNull<crate::ge::smallobj::GameWindow>);

impl WindowShell {
    /// The shell of the window `owned` holds (its owner's box).
    #[cfg(not(test))]
    pub(crate) fn of(owned: NonNull<crate::ge::smallobj::GameWindow>) -> Self {
        Self(owned)
    }

    /// The window's `GEWindow*`, for the game's `gGameWindow` and its owner's `delete`.
    pub fn as_ptr(self) -> *mut crate::ge::smallobj::GameWindow {
        self.0.as_ptr()
    }

    /// The window's address (the `GEWindow*`).
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    /// The window, borrowed for the caller's statement.
    pub fn get<'a>(self) -> &'a mut crate::ge::smallobj::GameWindow {
        // SAFETY: live while its owner is (the shell's contract)
        unsafe { &mut *self.0.as_ptr() }
    }
}

/// A `GETextureManager*`: the game's texture manager, boxed and owned by its
/// [`OwnedManager`](crate::ge::game_hosts::OwnedManager), reached by its address.
#[cfg(not(test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagerShell(NonNull<crate::ge::texobj::TextureManager>);

#[cfg(not(test))]
impl ManagerShell {
    /// The shell of the manager `owned` holds (its owner's box).
    pub(crate) fn of(owned: NonNull<crate::ge::texobj::TextureManager>) -> Self {
        Self(owned)
    }

    /// The boxed manager, for its owner's `delete`.
    pub(crate) fn as_ptr(self) -> *mut crate::ge::texobj::TextureManager {
        self.0.as_ptr()
    }

    /// The manager's address (`GETextureManager*`).
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    /// The manager, borrowed for the caller's statement (live while its owner is; the game's calls on it are
    /// serialized by its owner, `gamecpp::texture_manager`).
    pub fn get<'a>(self) -> &'a mut crate::ge::texobj::TextureManager {
        // SAFETY: live while its owner is (the shell's contract); the owner serializes the borrows
        unsafe { &mut *self.0.as_ptr() }
    }
}

/// A `GEScreen`: its rasterizer index and its Rust screen (`mDX7`; dx7 scrobj.rs), reached by
/// its address (`GEScreen*`).
pub struct GameScreen {
    pub rasterizer_index: u32,
    pub dx7: Option<Box<crate::dx7::scrobj::EeDx7Screen>>,
}

/// A `GEScreen*` a host holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenShell(NonNull<GameScreen>);

impl ScreenShell {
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
    pub fn texture_make(manager: ManagerShell) -> TextureShell {
        use crate::ge::texobj_tex::{EeGeTexture, GameTextureHost};
        TextureShell(CppCounted::make(CountedKind::Texture, |owner| {
            CountedObject::Texture(NonNull::from(Box::leak(EeGeTexture::new(
                &GameTextureHost,
                TextureShell(owner),
                manager,
            ))))
        }))
    }

    /// `new GETexture(surface, manager)`.
    #[cfg(not(test))]
    pub fn texture_make_on_surface(surface: SurfaceShell, manager: ManagerShell) -> TextureShell {
        let texture = texture_make(manager);
        texture.get().construct_on_surface(surface);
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
            use crate::dx7::surfobj::{EeDx7Surface, GameObjects};
            let surface = EeDx7Surface::create(&GameObjects, SurfaceShell(owner), gx_surface, *desc, parent);
            CountedObject::Surface(NonNull::from(Box::leak(Box::new(surface))))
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

    /// `new GEScreen(NULL, dd, UString(name), attached, shares_primary)`, started through the caller's GX.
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
        let owner = ScreenShell(NonNull::from(Box::leak(Box::new(GameScreen { rasterizer_index: 0, dx7: None }))));
        let dx7 = EeDx7Screen::create(&GameObjects, owner, dd, name, attached, shares_primary);
        let dx7 = owner.get().dx7.insert(Box::new(dx7));
        dx7.start(gx, &mut RawHost);
        OwnedScreen(Some(owner))
    }
}

/// The unit tests' counted objects.
#[cfg(test)]
pub mod testing {
    use super::*;

    /// A counted object around a Rust object the test keeps (one reference).
    pub fn new_counted(rust: NonNull<std::ffi::c_void>) -> Shared {
        CppCounted::make(CountedKind::Borrowed, |_| CountedObject::Borrowed(rust))
    }

    /// A surface for a test's fake host: a real counted surface without its Rust surface (the fakes answer for it
    /// themselves), one reference, kept for the test process.
    pub fn surface() -> SurfaceShell {
        SurfaceShell(CppCounted::make(CountedKind::Surface, |_| CountedObject::Unmade(CountedKind::Surface)))
    }

    /// A screen for a test's fake host: a real screen record without its DX7 screen, kept for the test process.
    pub fn screen() -> ScreenShell {
        ScreenShell(NonNull::from(Box::leak(Box::new(GameScreen { rasterizer_index: 0, dx7: None }))))
    }

    /// A texture for a test's fake host: a real counted texture around `texture`, one reference (the fake world
    /// counts the texture's references itself; its last one releases the shell's, destroying the texture).
    pub fn texture(texture: Box<crate::ge::texobj_tex::EeGeTexture>) -> TextureShell {
        TextureShell(CppCounted::make(CountedKind::Texture, |_| {
            CountedObject::Texture(NonNull::from(Box::leak(texture)))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn counted_objects_hold_their_rust_object_after_the_count() {
        let mut target = 7u32;
        let shared = new_counted(NonNull::from(&mut target).cast());
        unsafe {
            assert_eq!(Shared::from_handle(shared.handle()), Some(shared));
            assert!(Shared::from_handle(0).is_none());
        }
        assert!(
            matches!(shared.header().object.get(), CountedObject::Borrowed(p) if p == NonNull::from(&mut target).cast())
        );
        assert_eq!(shared.kind(), CountedKind::Borrowed);
        assert_eq!(shared.count(), 1);
        shared.reference();
        assert_eq!(shared.count(), 2);
        let mut gx = crate::dx7::api::test_recorder::Recorder::default();
        shared.release(&mut gx);
        shared.release(&mut gx);
    }
}
