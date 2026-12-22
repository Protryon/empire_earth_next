//! Copyable GE shells identify live objects by unique keys. The tables own the objects.
//! An edit guard pins one object without holding a table lock across host or GX calls.
//! Copies cannot access a retired object, even after another object takes its place.

use crate::dx7::api::Gx;
use crate::dx7::surfobj::EeDx7Surface;
use crate::ge::texobj_tex::EeGeTexture;
use parking_lot::{Mutex, RawMutex};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

/// An exclusive edit. Only the table and this guard can own the allocation.
pub struct Edit<T>(parking_lot::ArcMutexGuard<RawMutex, T>);
impl<T> std::ops::Deref for Edit<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T> std::ops::DerefMut for Edit<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

pub(super) fn next_key() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1)).expect("GE shell keys exhausted")
}

// The lock protects lookup and retirement as a single operation. Never wait on
// an object while holding it. A nested callback may edit a different object.
type ObjectMap<T> = HashMap<usize, Arc<Mutex<T>>>;
struct Objects<T>(LazyLock<Mutex<ObjectMap<T>>>);
impl<T> Objects<T> {
    const fn new() -> Self {
        Self(LazyLock::new(|| Mutex::new(HashMap::new())))
    }
    fn insert(&self, object: T) -> usize {
        let key = next_key();
        self.insert_at(key, object);
        key
    }
    fn insert_at(&self, key: usize, object: T) {
        assert!(self.0.lock().insert(key, Arc::new(Mutex::new(object))).is_none());
    }
    fn edit(&self, key: usize) -> Edit<T> {
        Edit(self.0.lock().get(&key).expect("retired GE shell").try_lock_arc().expect("GE object already borrowed"))
    }
    fn take(&self, key: usize) -> T {
        let mut table = self.0.lock();
        let object = table.get(&key).expect("retired GE shell");
        assert_eq!(Arc::strong_count(object), 1, "GE object still borrowed");
        let object = table.remove(&key).unwrap();
        Arc::into_inner(object).expect("sole owner").into_inner()
    }
}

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

enum CountedObject {
    #[cfg(test)]
    Borrowed(usize),
    Texture(Arc<Mutex<EeGeTexture>>),
    Surface(Arc<Mutex<EeDx7Surface>>),
}

impl CountedObject {
    fn borrowed(&self) -> bool {
        match self {
            #[cfg(test)]
            Self::Borrowed(_) => false,
            Self::Texture(t) => Arc::strong_count(t) > 1,
            Self::Surface(s) => Arc::strong_count(s) > 1,
        }
    }
    fn destroy(self, gx: &mut dyn Gx) {
        match self {
            #[cfg(test)]
            Self::Borrowed(_) => {}
            Self::Texture(t) => Arc::into_inner(t).expect("sole texture owner").into_inner().destroy(gx),
            Self::Surface(s) => Arc::into_inner(s).expect("sole surface owner").into_inner().delete(gx),
        }
    }
}

struct CppCounted {
    count: u32,
    object: Option<CountedObject>,
    kind: CountedKind,
    logical_shift: u32,
}

static COUNTED: LazyLock<Mutex<HashMap<usize, CppCounted>>> = LazyLock::new(Default::default);

impl CppCounted {
    fn make(kind: CountedKind, make: impl FnOnce(Shared) -> CountedObject) -> Shared {
        let shared = Self::allocate(kind);
        let object = make(shared);
        shared.update(|h| h.object = Some(object));
        shared
    }

    fn allocate(kind: CountedKind) -> Shared {
        let key = next_key();
        COUNTED.lock().insert(key, Self { count: 1, object: None, kind, logical_shift: 0 });
        Shared(key)
    }
}

/// The unit tests' GX recorder. The game's calls take theirs from the caller.
#[cfg(test)]
pub fn outer_gx() -> crate::dx7::api::test_recorder::Recorder {
    crate::dx7::api::test_recorder::Recorder::default()
}

/// A counted texture or surface. A copy identifies the object without increasing its count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared(usize);

impl Shared {
    pub fn handle(self) -> usize {
        self.0
    }
    fn update<R>(self, f: impl FnOnce(&mut CppCounted) -> R) -> R {
        f(COUNTED.lock().get_mut(&self.0).expect("retired counted shell"))
    }
    pub fn reference(self) {
        self.update(|h| h.count = h.count.checked_add(1).expect("GE reference overflow"))
    }
    pub fn count(self) -> u32 {
        self.update(|h| h.count)
    }
    pub fn kind(self) -> CountedKind {
        self.update(|h| h.kind)
    }
    pub fn has_object(self) -> bool {
        self.update(|h| h.object.is_some())
    }
    pub fn release(self, gx: &mut dyn Gx) {
        let object = {
            let mut table = COUNTED.lock();
            let h = table.get_mut(&self.0).expect("retired counted shell");
            if h.count > 1 {
                h.count -= 1;
                return;
            }
            assert!(!h.object.as_ref().is_some_and(CountedObject::borrowed), "last reference released while borrowed");
            table.remove(&self.0).unwrap().object
        };
        // Destruction may release other objects.
        if let Some(object) = object {
            object.destroy(gx);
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

    pub fn get(self) -> Edit<EeGeTexture> {
        self.0.update(|h| match &h.object {
            Some(CountedObject::Texture(t)) => Edit(t.try_lock_arc().expect("texture already borrowed")),
            _ => panic!("not a made texture"),
        })
    }

    /// `texture->Dereference()`: the texture may delete itself, so no borrow outlives the call.
    pub fn dereference(self, gx: &mut dyn Gx) {
        let handles = self.get().handles();
        handles.dereference(gx);
    }
}

/// One reference held by a UI table or release queue. Return it with
/// [`HeldTexture::dereference`] while GX is available.
#[derive(Debug)]
pub struct HeldTexture(TextureShell);

impl HeldTexture {
    /// `texture->Reference()`: one more reference to `texture`, held here.
    pub fn reference(texture: TextureShell) -> Self {
        texture.0.reference();
        Self(texture)
    }

    /// The texture (live while the reference is held).
    pub fn shell(&self) -> TextureShell {
        self.0
    }

    /// `texture->Dereference()` (GETexture's own): the held reference given back.
    pub fn dereference(self, gx: &mut dyn Gx) {
        self.shell().dereference(gx);
    }
}

// the game's seams log a surface by its shell
impl ee_base::seam::FakeArg for SurfaceShell {}

/// One reference held by a loader, capture or release queue. Return it with
/// [`HeldSurface::release`] while GX is available.
#[derive(Debug)]
pub struct HeldSurface(SurfaceShell);

impl HeldSurface {
    /// The reference the caller holds to `surface` (a new surface's own), taken over.
    pub fn adopt(surface: SurfaceShell) -> Self {
        Self(surface)
    }

    /// The surface (live while the reference is held).
    pub fn shell(&self) -> SurfaceShell {
        self.0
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
    /// The surface key (`GESurface*`).
    pub fn handle(self) -> usize {
        self.0.handle()
    }

    /// The reference-counted header.
    pub fn shared(self) -> Shared {
        self.0
    }

    /// The Rust surface, exclusively borrowed until the guard is dropped.
    pub fn surface(&self) -> Edit<EeDx7Surface> {
        self.0.update(|h| match &h.object {
            Some(CountedObject::Surface(s)) => Edit(s.try_lock_arc().expect("surface already borrowed")),
            _ => panic!("not a made surface"),
        })
    }

    /// `mLogicalShift`.
    pub fn logical_shift(self) -> u32 {
        self.0.update(|h| h.logical_shift)
    }

    /// `SetLogicalShift(shift)`.
    pub fn set_logical_shift(self, shift: u32) {
        self.0.update(|h| h.logical_shift = shift);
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

/// The rasterizer index and its DX7 screen.
pub struct GameScreen {
    pub rasterizer_index: u32,
    pub dx7: Option<Box<crate::dx7::scrobj::EeDx7Screen>>,
}

static WINDOWS: Objects<crate::ge::smallobj::GameWindow> = Objects::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowShell(usize);

impl WindowShell {
    #[cfg(not(test))]
    pub(super) fn new(value: crate::ge::smallobj::GameWindow) -> Self {
        let key = value.owner_key();
        WINDOWS.insert_at(key, value);
        Self(key)
    }
    #[cfg(not(test))]
    pub(super) fn take(self) -> crate::ge::smallobj::GameWindow {
        WINDOWS.take(self.0)
    }
    pub fn handle(self) -> usize {
        self.0
    }
    pub fn get(self) -> Edit<crate::ge::smallobj::GameWindow> {
        WINDOWS.edit(self.0)
    }
}

#[cfg(not(test))]
static MANAGERS: Objects<crate::ge::texobj::TextureManager> = Objects::new();

#[cfg(not(test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManagerShell(usize);

#[cfg(not(test))]
impl ManagerShell {
    pub(super) fn new(value: crate::ge::texobj::TextureManager) -> Self {
        Self(MANAGERS.insert(value))
    }
    pub(super) fn take(self) -> crate::ge::texobj::TextureManager {
        MANAGERS.take(self.0)
    }
    pub fn handle(self) -> usize {
        self.0
    }
    pub fn get(self) -> Edit<crate::ge::texobj::TextureManager> {
        MANAGERS.edit(self.0)
    }
}

static SCREENS: Objects<GameScreen> = Objects::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenShell(usize);

impl ScreenShell {
    pub(super) fn new(value: GameScreen) -> Self {
        Self(SCREENS.insert(value))
    }
    pub(super) fn take(self) -> GameScreen {
        SCREENS.take(self.0)
    }
    pub fn handle(self) -> usize {
        self.0
    }
    pub fn get(self) -> Edit<GameScreen> {
        SCREENS.edit(self.0)
    }
}

/// The GE shells Rust allocates: textures, surfaces and screens.
pub mod made {
    use super::*;

    // ---- Rust-allocated GE shells (Batch B: moved out of User Interface.cpp's C++ hosts) ----

    /// `new GETexture(manager)`: a texture shell (one reference) over its object, served by the game's host; its
    /// last reference destroys the object (the final release).
    #[cfg(not(test))]
    pub fn texture_make(manager: ManagerShell) -> TextureShell {
        use crate::ge::texobj_tex::{EeGeTexture, GameTextureHost};
        TextureShell(CppCounted::make(CountedKind::Texture, |owner| {
            CountedObject::Texture(Arc::new(Mutex::new(*EeGeTexture::new(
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
    pub fn surface_make(
        gx_surface: Option<crate::dx7::api::GxSurface>,
        desc: &crate::dx7::api::SurfaceDescription,
        parent: ScreenShell,
    ) -> SurfaceShell {
        let surface = CppCounted::make(CountedKind::Surface, |owner| {
            use crate::dx7::surfobj::{EeDx7Surface, GameObjects};
            let surface = EeDx7Surface::create(&GameObjects, SurfaceShell(owner), gx_surface, *desc, parent);
            CountedObject::Surface(Arc::new(Mutex::new(surface)))
        });
        SurfaceShell(surface)
    }

    /// A `GEScreen` its maker owns, given back with [`OwnedScreen::destroy`] (`delete (GEScreen*)p`). [`ScreenShell`]
    /// is its view.
    #[derive(Debug)]
    pub struct OwnedScreen(Option<ScreenShell>);

    impl OwnedScreen {
        pub(super) fn new() -> Self {
            Self(Some(ScreenShell::new(GameScreen { rasterizer_index: 0, dx7: None })))
        }
        pub fn shell(&self) -> ScreenShell {
            self.0.expect("live screen")
        }
        pub fn destroy<G: crate::dx7::api::Gx>(mut self, gx: &mut G) {
            if let Some(screen) = self.0.take().unwrap().take().dx7 {
                screen.destroy(gx);
            }
        }
    }
    impl Drop for OwnedScreen {
        fn drop(&mut self) {
            if let Some(shell) = self.0.take() {
                let state = shell.take();
                debug_assert!(state.dx7.is_none(), "a screen dropped without OwnedScreen::destroy");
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
        let screen = OwnedScreen::new();
        let owner = screen.shell();
        let dx7 = EeDx7Screen::create(&GameObjects, owner, dd, name, attached, shares_primary);
        let mut state = owner.get();
        let dx7 = state.dx7.insert(Box::new(dx7));
        dx7.start(gx, &mut RawHost);
        screen
    }
}

/// The unit tests' counted objects.
#[cfg(test)]
pub mod testing {
    use super::*;

    /// A counted object around a Rust object the test keeps (one reference).
    pub fn new_counted(rust: usize) -> Shared {
        CppCounted::make(CountedKind::Borrowed, |_| CountedObject::Borrowed(rust))
    }

    /// A surface for a test's fake host: a real counted surface without its Rust surface (the fakes answer for it
    /// themselves), one reference, kept for the test process.
    pub fn surface() -> SurfaceShell {
        SurfaceShell(CppCounted::allocate(CountedKind::Surface))
    }

    /// A screen for a test's fake host: a real screen record without its DX7 screen, kept for the test process.
    pub fn screen() -> ScreenShell {
        ScreenShell::new(GameScreen { rasterizer_index: 0, dx7: None })
    }

    /// A texture for a test's fake host: a real counted texture around `texture`, one reference (the fake world
    /// counts the texture's references itself; its last one releases the shell's, destroying the texture).
    pub fn texture(texture: Box<crate::ge::texobj_tex::EeGeTexture>) -> TextureShell {
        TextureShell(CppCounted::make(CountedKind::Texture, |_| CountedObject::Texture(Arc::new(Mutex::new(*texture)))))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn screen_key_survives_owner_move() {
        let owner = made::OwnedScreen::new();
        let shell = owner.shell();
        shell.get().rasterizer_index = 7;
        let moved = Box::new(owner);
        assert_eq!(shell, moved.shell());
        assert_eq!(moved.shell().get().rasterizer_index, 7);
        moved.destroy(&mut outer_gx());
        let replacement = made::OwnedScreen::new();
        assert_ne!(replacement.shell(), shell);
        assert!(std::panic::catch_unwind(|| shell.get()).is_err());
    }

    #[test]
    fn edits_exclude_copies_and_recover_after_unwind() {
        let owner = made::OwnedScreen::new();
        let shell = owner.shell();
        let result = std::panic::catch_unwind(|| {
            let mut first = shell.get();
            first.rasterizer_index = 11;
            let _second = shell.get();
        });
        assert!(result.is_err());
        assert_eq!(shell.get().rasterizer_index, 11);
        owner.destroy(&mut outer_gx());
    }

    #[test]
    fn counted_shells_can_cross_threads_but_cannot_resurrect() {
        let shared = new_counted(17);
        shared.reference();
        std::thread::spawn(move || shared.release(&mut outer_gx())).join().unwrap();
        assert_eq!(shared.count(), 1);
        shared.release(&mut outer_gx());
        assert!(std::panic::catch_unwind(|| shared.reference()).is_err());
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
        let shared = new_counted(7);
        assert!(shared.update(|h| matches!(h.object, Some(CountedObject::Borrowed(7)))));
        assert_eq!(shared.kind(), CountedKind::Borrowed);
        assert_eq!(shared.count(), 1);
        shared.reference();
        assert_eq!(shared.count(), 2);
        let mut gx = crate::dx7::api::test_recorder::Recorder::default();
        shared.release(&mut gx);
        shared.release(&mut gx);
    }
}
