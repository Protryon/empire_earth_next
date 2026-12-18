//! The Graphics Engine's shells: the objects the game and the DX7 plug-in pass around by address (R4.3, seventeenth
//! part), each over its Rust object.
//!
//! The reference-counted ones (`GETexture`, `GESurface`) are a boxed [`CppCounted`]: `Reference()` and
//! `Dereference()` its strong count, and the last reference destroys the Rust object by its kind. A host holds such
//! a shell as a typed handle ([`Shared`], [`TextureShell`], [`SurfaceShell`]), only ever made by its maker (no
//! address is turned back into one); one it keeps across threads is a [`HeldTexture`] or [`HeldSurface`]. Each
//! surface borrow holds an exclusive guard. A screen is a plain Rust
//! record ([`GameScreen`]); a window or a texture manager is its boxed Rust object.
//!
//! No reference made here is held across a call into C++.

use std::cell::{Cell, OnceCell, RefCell, RefMut};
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
enum CountedObject {
    /// A test's object.
    #[cfg(test)]
    Borrowed(NonNull<std::ffi::c_void>),
    Texture(RefCell<Box<crate::ge::texobj_tex::EeGeTexture>>),
    Surface(Box<RefCell<crate::dx7::surfobj::EeDx7Surface>>),
}

/// A reference-counted GE object (`GETexture`, `GESurface`), boxed, its address its handle: its strong count
/// (`mReferenceCount`), its Rust object, and a surface's logical shift (`mLogicalShift`; a texture's stays 0). A
/// surface's logical width and height were never set, so its logical size is its pixel size shifted.
pub struct CppCounted {
    /// The strong count (atomic, as the `Arc` it replaced: counts may change on more than one thread).
    count: AtomicU32,
    /// The Rust object (`mRust`).
    object: OnceCell<CountedObject>,
    kind: CountedKind,
    /// A surface's `mLogicalShift`.
    logical_shift: Cell<u32>,
}

impl CppCounted {
    /// A new object of `kind` (one reference), its Rust object made by `make` from the object's shell.
    fn make(kind: CountedKind, make: impl FnOnce(Shared) -> CountedObject) -> Shared {
        let shared = Self::allocate(kind);
        let made = make(shared);
        assert!(shared.header().object.set(made).is_ok());
        shared
    }

    fn allocate(kind: CountedKind) -> Shared {
        let object =
            Box::new(Self { count: AtomicU32::new(1), object: OnceCell::new(), kind, logical_shift: Cell::new(0) });
        Shared(NonNull::from(Box::leak(object)))
    }

    /// The last reference consumes the owned payload and releases its GX surfaces.
    fn destroy(self, gx: &mut dyn Gx) {
        match self.object.into_inner() {
            None => {}
            #[cfg(test)]
            Some(CountedObject::Borrowed(_)) => {}
            Some(CountedObject::Texture(texture)) => texture.into_inner().destroy(gx),
            Some(CountedObject::Surface(surface)) => surface.into_inner().delete(gx),
        }
    }
}

/// The unit tests' GX recorder. The game's calls take theirs from the caller.
#[cfg(test)]
pub fn outer_gx() -> crate::dx7::api::test_recorder::Recorder {
    crate::dx7::api::test_recorder::Recorder::default()
}

/// A reference-counted object a host holds (`GETexture*`, `GESurface*`): its kind, its strong count and its last
/// release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared(NonNull<CppCounted>);

impl Shared {
    /// The object's address.
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    fn header(&self) -> &CppCounted {
        // SAFETY: the holder keeps a counted reference to this allocated header throughout the borrow.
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
        self.header().kind
    }

    /// Whether the object holds its Rust object yet.
    pub fn has_object(self) -> bool {
        self.header().object.get().is_some()
    }

    /// `UReferenceCounter::Dereference()`: the last reference destroys the object and its Rust object, releasing
    /// its GX surfaces through `gx`.
    pub fn release(self, gx: &mut dyn Gx) {
        if self.header().count.fetch_sub(1, Ordering::AcqRel) == 1 {
            // A copied shell can attempt a final release inside a surface operation. Keep the
            // allocation live in that case so the guard can still unwind safely.
            if let Some(CountedObject::Surface(surface)) = self.header().object.get() {
                if surface.try_borrow_mut().is_err() {
                    self.header().count.store(1, Ordering::Release);
                    panic!("last surface reference released while borrowed");
                }
            }
            // SAFETY: the last reference: the box `make` leaked, freed once here
            unsafe { Box::from_raw(self.0.as_ptr()) }.destroy(gx);
        }
    }
}

/// A `GETexture*` a host holds: its [`Shared`] header and its texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureShell(Shared);

impl TextureShell {
    /// The reference-counted header.
    pub fn shared(self) -> Shared {
        self.0
    }

    /// The texture, borrowed for the caller's statement (the handle is live, not owned).
    pub fn get<'a>(self) -> &'a mut crate::ge::texobj_tex::EeGeTexture {
        let Some(CountedObject::Texture(texture)) = self.0.header().object.get() else {
            panic!("not a made texture");
        };
        let ptr = Box::as_mut_ptr(&mut *texture.borrow_mut());
        // SAFETY: the owner retains the box until final release. Callers serialize texture
        // operations and must end this borrow before re-entry or release.
        unsafe { &mut *ptr }
    }

    /// `texture->Dereference()`: the texture may delete itself, so no borrow outlives the call.
    pub fn dereference(self, gx: &mut dyn Gx) {
        let handles = self.get().handles();
        handles.dereference(gx);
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

// the game's seams log a surface by its shell
impl ee_base::seam::FakeArg for SurfaceShell {}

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
    /// The surface's address (`GESurface*`).
    pub fn handle(self) -> usize {
        self.0.handle()
    }

    /// The reference-counted header.
    pub fn shared(self) -> Shared {
        self.0
    }

    /// The Rust surface, exclusively borrowed until the guard is dropped.
    pub fn surface(&self) -> RefMut<'_, crate::dx7::surfobj::EeDx7Surface> {
        let Some(CountedObject::Surface(surface)) = self.0.header().object.get() else {
            panic!("not a made surface");
        };
        surface.borrow_mut()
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
        let from = self.surface();
        let to = (target != self).then(|| target.surface());
        from.blit_to(&mut gx, &mut RawHost, to.as_deref().unwrap_or(&from), source, destination, false)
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
        let mut to = (target != self).then(|| target.surface());
        self.surface().filter_to(&mut gx, &mut RawHost, to.as_deref_mut(), source, destination);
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

    /// The window's `GEWindow*`, for the game's `gGameWindow`.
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
        // SAFETY: a screen record lives until its owner destroys it, after its last user
        unsafe { &mut *self.0.as_ptr() }
    }
}

/// The GE shells Rust allocates: textures, surfaces and screens.
pub mod made {
    use super::*;

    // ---- Rust-allocated GE shells (Batch B: moved out of User Interface.cpp's C++ hosts) ----

    /// `new GETexture(manager)`: a texture shell (one reference) over its object, served by the game's host; its
    /// last reference destroys the object ([`CppCounted`]'s drop).
    #[cfg(not(test))]
    pub fn texture_make(manager: ManagerShell) -> TextureShell {
        use crate::ge::texobj_tex::{EeGeTexture, GameTextureHost};
        TextureShell(CppCounted::make(CountedKind::Texture, |owner| {
            CountedObject::Texture(RefCell::new(EeGeTexture::new(&GameTextureHost, TextureShell(owner), manager)))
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
    pub fn surface_make(
        gx_surface: Option<crate::dx7::api::GxSurface>,
        desc: &crate::dx7::api::SurfaceDescription,
        parent: ScreenShell,
    ) -> SurfaceShell {
        let surface = CppCounted::make(CountedKind::Surface, |owner| {
            use crate::dx7::surfobj::{EeDx7Surface, GameObjects};
            let surface = EeDx7Surface::create(&GameObjects, SurfaceShell(owner), gx_surface, *desc, parent);
            CountedObject::Surface(Box::new(RefCell::new(surface)))
        });
        SurfaceShell(surface)
    }

    /// A `GEScreen` its maker owns, given back with [`OwnedScreen::destroy`] (`delete (GEScreen*)p`). [`ScreenShell`]
    /// is its view.
    pub struct OwnedScreen(Box<std::cell::RefCell<super::GameScreen>>);

    impl std::fmt::Debug for OwnedScreen {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_tuple("OwnedScreen").field(&self.shell()).finish()
        }
    }

    impl OwnedScreen {
        pub(super) fn new() -> Self {
            Self(Box::new(std::cell::RefCell::new(super::GameScreen { rasterizer_index: 0, dx7: None })))
        }

        /// The screen's view (live while this owner is).
        pub fn shell(&self) -> super::ScreenShell {
            super::ScreenShell(std::ptr::NonNull::new(self.0.as_ptr()).expect("boxed screen"))
        }

        /// `delete (GEScreen*)p`: the DX7 screen's display released on `gx`, then the screen freed.
        pub fn destroy<G: crate::dx7::api::Gx>(mut self, gx: &mut G) {
            if let Some(screen) = self.0.get_mut().dx7.take() {
                screen.destroy(gx);
            }
        }
    }

    impl Drop for OwnedScreen {
        /// A screen dropped without [`OwnedScreen::destroy`]: freed, its display left to the process (no GX here).
        fn drop(&mut self) {
            debug_assert!(self.0.get_mut().dx7.is_none(), "a screen dropped without OwnedScreen::destroy");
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
        let screen = OwnedScreen::new();
        let owner = screen.shell();
        let dx7 = EeDx7Screen::create(&GameObjects, owner, dd, name, attached, shares_primary);
        let dx7 = owner.get().dx7.insert(Box::new(dx7));
        dx7.start(gx, &mut RawHost);
        screen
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
        SurfaceShell(CppCounted::allocate(CountedKind::Surface))
    }

    /// A screen for a test's fake host: a real screen record without its DX7 screen, kept for the test process.
    pub fn screen() -> ScreenShell {
        ScreenShell(NonNull::from(Box::leak(Box::new(GameScreen { rasterizer_index: 0, dx7: None }))))
    }

    /// A texture for a test's fake host: a real counted texture around `texture`, one reference (the fake world
    /// counts the texture's references itself; its last one releases the shell's, destroying the texture).
    pub fn texture(texture: Box<crate::ge::texobj_tex::EeGeTexture>) -> TextureShell {
        TextureShell(CppCounted::make(CountedKind::Texture, |_| CountedObject::Texture(RefCell::new(texture))))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn screen_address_survives_owner_move() {
        let owner = made::OwnedScreen::new();
        let shell = owner.shell();
        shell.get().rasterizer_index = 7;
        let moved = Box::new(owner);
        assert_eq!(shell, moved.shell());
        assert_eq!(moved.shell().get().rasterizer_index, 7);
        moved.destroy(&mut outer_gx());
    }

    #[test]
    fn surface_release_requires_the_last_borrow_to_end() {
        let mut gx = outer_gx();
        let owner = made::OwnedScreen::new();
        let surface = made::surface_make(crate::dx7::api::GxSurface::new(42), &Default::default(), owner.shell());
        let copy = surface;
        let guard = surface.surface();
        copy.shared().reference();
        copy.shared().release(&mut gx);
        assert_eq!(guard.parent, owner.shell());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| copy.surface())).is_err());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| copy.shared().release(&mut gx))).is_err());
        assert!(gx.log.borrow().is_empty());
        assert_eq!(surface.shared().count(), 1);
        drop(guard);
        surface.shared().release(&mut gx);
        assert_eq!(&*gx.log.borrow(), &["surface_release 42"]);
        owner.destroy(&mut gx);
    }

    #[test]
    fn counted_objects_hold_their_rust_object_after_the_count() {
        let mut target = 7u32;
        let shared = new_counted(NonNull::from(&mut target).cast());
        assert!(
            matches!(shared.header().object.get(), Some(CountedObject::Borrowed(p)) if *p == NonNull::from(&mut target).cast())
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
