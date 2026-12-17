//! The Graphics Engine's shells: the objects the game and the DX7 plug-in pass around by address (R4.3, seventeenth
//! part), each over its Rust object.
//!
//! The reference-counted ones (`GETexture`, `GESurface`) live in an `Arc`: their handle is the `Arc`'s data pointer,
//! `Reference()` and `Dereference()` its strong count, and the last reference destroys the Rust object by its kind
//! ([`CppCounted`]). A host holds such a shell as a typed handle ([`Shared`], [`TextureShell`], [`SurfaceShell`]),
//! made once from the address its trait hands it; each handle has one audited dereference. A screen is a plain Rust
//! record ([`GameScreen`]); a window or a texture manager is its Rust object behind one pointer ([`plain`]).
//!
//! Each `UString` and `UWideString` holds a pointer to a Rust-owned record. String operations borrow the handle
//! for the duration of the call. The text pointers remain valid only until the string changes or is freed.
//!
//! No reference made here is held across a call into C++.

use std::cell::Cell;
use std::ffi::{c_char, c_void};
use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use std::sync::Arc;

/// What a counted object is, and so how its Rust object is destroyed with its last reference.
#[repr(usize)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountedKind {
    /// A test's object: its Rust object belongs to the test.
    Borrowed = 0,
    /// `GETexture`
    Texture,
    /// `GESurface` (a [`CppSurface`])
    Surface,
}

/// A `UReferenceCounter`-derived object whose only member is its Rust object, held in an `Arc`.
#[repr(C)]
pub struct CppCounted {
    /// The class (fixed when made).
    pub kind: CountedKind,
    /// The Rust object (`mRust`): set once, right after the object is made (the Rust object is handed its owner).
    pub rust: Cell<*mut c_void>,
}

impl CppCounted {
    fn new(kind: CountedKind) -> Self {
        Self { kind, rust: Cell::new(std::ptr::null_mut()) }
    }
}

impl Drop for CppCounted {
    fn drop(&mut self) {
        let rust = self.rust.get();
        // SAFETY: the last reference is gone; the Rust object was made for this owner and is destroyed once
        unsafe {
            match self.kind {
                CountedKind::Borrowed => {}
                CountedKind::Texture => crate::ge::texobj_tex::EeGeTexture::destroy(rust.cast()),
                #[cfg(not(test))]
                CountedKind::Surface => crate::dx7::surfobj::ee_dx7sf_destroy(rust.cast()),
                #[cfg(test)]
                CountedKind::Surface => {}
            }
        }
    }
}

/// A `GESurface`: the counted object over its Rust surface (`mDX7`; dx7 surfobj.rs), then its logical members
/// (`mLogicalShift`, `mLogicalWidth`, `mLogicalHeight`).
#[repr(C)]
pub struct CppSurface {
    pub counted: CppCounted,
    pub logical_shift: Cell<u32>,
    pub logical_width: u32,
    pub logical_height: u32,
}

/// A reference-counted shell a host holds (`GETexture*`, `GESurface*`): its header, its strong count and its last
/// release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared(NonNull<CppCounted>);

impl Shared {
    /// The shell at `handle` (None for 0).
    ///
    /// # Safety
    /// `handle` is 0 or a live shell, and stays live while the value (or a copy) is used.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        NonNull::new(std::ptr::with_exposed_provenance_mut::<CppCounted>(handle)).map(Self)
    }

    /// The shell's address.
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    fn header<'a>(self) -> &'a CppCounted {
        // SAFETY: live by `from_handle`'s contract; the borrow ends with the caller's statement
        unsafe { self.0.as_ref() }
    }

    /// `Reference()`.
    pub fn reference(self) {
        // SAFETY: a live shell (`from_handle`'s contract)
        unsafe { reference(self.handle()) }
    }

    /// `mReferenceCount`: the strong count.
    pub fn count(self) -> u32 {
        // SAFETY: a live shell (`from_handle`'s contract)
        unsafe { reference_count(self.handle()) }
    }

    /// What the shell is (and so how its last reference destroys it).
    pub fn kind(self) -> CountedKind {
        self.header().kind
    }

    /// Whether the shell holds its Rust object yet.
    pub fn has_object(self) -> bool {
        !self.header().rust.get().is_null()
    }

    /// `UReferenceCounter::Dereference()`: the last reference destroys the shell and its Rust object.
    pub fn release(self) {
        // SAFETY: a live shell the caller holds a reference to (`from_handle`'s contract); it is not used after
        unsafe { release(self.handle()) }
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
        self.0.header().rust.get().cast()
    }

    /// The texture, borrowed for the caller's statement (the handle is live, not owned).
    pub fn get<'a>(self) -> &'a mut crate::ge::texobj_tex::EeGeTexture {
        // SAFETY: a texture shell holds its live texture (`from_handle`'s contract)
        unsafe { &mut *self.object() }
    }

    /// `texture->Dereference()`: the texture may delete itself, so no borrow outlives the call.
    pub fn dereference(self) {
        // SAFETY: a texture shell holds its live texture (`from_handle`'s contract)
        unsafe { crate::ge::texobj_tex::EeGeTexture::dereference(self.object()) }
    }
}

/// A `GESurface*` a host holds: its header, its logical members and its Rust surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceShell(NonNull<CppSurface>);

impl SurfaceShell {
    /// The surface shell at `handle` (None for 0).
    ///
    /// # Safety
    /// As [`Shared::from_handle`], over a surface.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        NonNull::new(std::ptr::with_exposed_provenance_mut::<CppSurface>(handle)).map(Self)
    }

    /// The surface's address (`GESurface*`).
    pub fn handle(self) -> usize {
        self.0.as_ptr().expose_provenance()
    }

    /// The reference-counted header.
    pub fn shared(self) -> Shared {
        Shared(self.0.cast())
    }

    fn shell<'a>(self) -> &'a CppSurface {
        // SAFETY: a live surface shell (`from_handle`'s contract); the borrow ends with the caller's statement
        unsafe { self.0.as_ref() }
    }

    /// The Rust surface, borrowed for the caller's statement.
    pub fn surface<'a>(self) -> &'a mut crate::dx7::surfobj::EeDx7Surface {
        // SAFETY: a live surface shell over its live Rust surface (`from_handle`'s contract), a distinct allocation
        unsafe { &mut *self.surface_ptr() }
    }

    /// The Rust surface's address (the plug-in's calls that take it).
    pub fn surface_ptr(self) -> *mut crate::dx7::surfobj::EeDx7Surface {
        self.shell().counted.rust.get().cast()
    }

    /// `mLogicalShift`.
    pub fn logical_shift(self) -> u32 {
        self.shell().logical_shift.get()
    }

    /// `SetLogicalShift(shift)`.
    pub fn set_logical_shift(self, shift: u32) {
        self.shell().logical_shift.set(shift);
    }

    /// `GetWidth()` (`height` false) / `GetHeight()`: the logical size.
    pub fn logical_size(self, height: bool) -> u32 {
        let shell = self.shell();
        let set = if height { shell.logical_height } else { shell.logical_width };
        self.surface().logical_size(set, shell.logical_shift.get(), height)
    }

    /// `mLogicalWidth`, `mLogicalHeight`, `mLogicalShift`: the logical members alone (the Rust surface is not read).
    pub fn logical_members(self) -> (u32, u32, u32) {
        let shell = self.shell();
        (shell.logical_width, shell.logical_height, shell.logical_shift.get())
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

/// The Rust object of a reference-counted shell (`GETexture*`, `GESurface*`, `GEScreen*`); NULL for NULL.
///
/// # Safety
/// `cpp` is NULL or a live object of one of those classes.
pub unsafe fn counted<T>(cpp: usize) -> *mut T {
    if cpp == 0 {
        return std::ptr::null_mut();
    }
    (*(cpp as *const CppCounted)).rust.get().cast::<T>()
}

/// The kind of a counted handle.
///
/// # Safety
/// `cpp` is a live counted handle.
unsafe fn kind_of(cpp: usize) -> CountedKind {
    (*std::ptr::with_exposed_provenance::<CppCounted>(cpp)).kind
}

/// A new counted object's handle (one reference): the `Arc`'s data pointer.
fn into_handle<T>(object: T) -> usize {
    Arc::into_raw(Arc::new(object)).expose_provenance()
}

/// `obj->Reference()`: one more strong reference.
///
/// # Safety
/// `cpp` is a live counted handle.
pub unsafe fn reference(cpp: usize) {
    if kind_of(cpp) == CountedKind::Surface {
        Arc::increment_strong_count(std::ptr::with_exposed_provenance::<CppSurface>(cpp));
    } else {
        Arc::increment_strong_count(std::ptr::with_exposed_provenance::<CppCounted>(cpp));
    }
}

/// `obj->UReferenceCounter::Dereference()`: the last reference destroys the object and its Rust object.
///
/// # Safety
/// `cpp` is a live counted handle the caller holds a reference to, not used by it again.
pub unsafe fn release(cpp: usize) {
    if kind_of(cpp) == CountedKind::Surface {
        Arc::decrement_strong_count(std::ptr::with_exposed_provenance::<CppSurface>(cpp));
    } else {
        Arc::decrement_strong_count(std::ptr::with_exposed_provenance::<CppCounted>(cpp));
    }
}

/// `obj->mReferenceCount`: the strong count.
///
/// # Safety
/// `cpp` is a live counted handle.
pub unsafe fn reference_count(cpp: usize) -> u32 {
    let count = if kind_of(cpp) == CountedKind::Surface {
        Arc::strong_count(&ManuallyDrop::new(Arc::from_raw(std::ptr::with_exposed_provenance::<CppSurface>(cpp))))
    } else {
        Arc::strong_count(&ManuallyDrop::new(Arc::from_raw(std::ptr::with_exposed_provenance::<CppCounted>(cpp))))
    };
    count as u32
}

/// The Rust object of a shell that is its Rust object alone (`GEWindow*`, `GETextureManager*`).
///
/// # Safety
/// `cpp` is NULL or a live object of one of those classes.
pub unsafe fn plain<T>(cpp: usize) -> *mut T {
    if cpp == 0 {
        return std::ptr::null_mut();
    }
    *(cpp as *const *mut T)
}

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

/// A `UString` (one pointer wide, ee_base ustring handle.rs).
pub type CppUString = ee_base::ustring::UString;

/// A `UWideString` (one pointer wide, ee_base ustring handle.rs).
pub type CppUWideString = ee_base::ustring::UWideString;

/// `sizeof(UString)` (an element of a `new UString[n]` array).
pub const USTRING_SIZE: usize = std::mem::size_of::<CppUString>();

/// # Safety
/// `address` is a live narrow string shared for the duration of the read.
unsafe fn read_string<R>(address: usize, read: impl FnOnce(&CppUString) -> R) -> R {
    read(&*(address as *const CppUString))
}

/// # Safety
/// `address` is a live wide string shared for the duration of the read.
unsafe fn read_wide<R>(address: usize, read: impl FnOnce(&CppUWideString) -> R) -> R {
    read(&*(address as *const CppUWideString))
}

/// # Safety
/// `address` is a live narrow string exclusively borrowed for the duration of the update.
unsafe fn update_string<R>(address: usize, update: impl FnOnce(&mut CppUString) -> R) -> R {
    update(&mut *(address as *mut CppUString))
}

/// `*target = UString(bytes)` (the bytes hold no NUL): a temporary string of the bytes assigned, then freed, as
/// the C++ statement did (the target's capacity follows `operator=`'s rule).
///
/// # Safety
/// `target` is a live, exclusively writable `UString`. The bytes must not alias its buffer.
pub unsafe fn str_set_bytes(target: usize, bytes: &[u8]) {
    update_string(target, |dst| dst.assign_bytes(bytes));
}

/// `(const char*)*s`.
///
/// # Safety
/// `s` is a live `UString`.
pub unsafe fn str_text(s: usize) -> *const c_char {
    read_string(s, CppUString::as_ptr)
}

/// `*a == *b` (`UString::operator==`: `strcmp` of the texts is 0).
///
/// # Safety
/// Both are live `UString`s.
pub unsafe fn str_equal(a: usize, b: usize) -> bool {
    read_string(a, |left| read_string(b, |right| left.bytes() == right.bytes()))
}

/// `&array[i]` of a `new UString[n]` array.
pub fn str_at(array: usize, i: usize) -> usize {
    array + i * USTRING_SIZE
}

/// `*target = *source` (`UWideString::operator=`).
///
/// # Safety
/// Both handles are live. The target is exclusively writable and may be the source.
pub unsafe fn wstr_assign(target: usize, source: usize) {
    if target != source {
        read_wide(source, |src| (*(target as *mut CppUWideString)).assign(src));
    }
}

/// `(const char*)*s` of a `UWideString`.
///
/// # Safety
/// `s` is a live `UWideString`.
pub unsafe fn wstr_text(s: usize) -> *const c_char {
    read_wide(s, CppUWideString::as_ptr)
}

/// `s->GetLength()` of a `UWideString` (characters).
///
/// # Safety
/// `s` is a live `UWideString`.
pub unsafe fn wstr_length(s: usize) -> u32 {
    read_wide(s, CppUWideString::length)
}

/// The strings the Graphics Engine's objects own, made and freed here (were the C++ hosts' `new UString`,
/// `new UString(copy)`, `new UWideString(characters)`, `new UString[n]` and their deletes: the Graphics Engine's
/// object and model hosts, LLE/UI round 5 fork D). A string is a handle in a Rust allocation (the C++ class's
/// layout, a record pointer), so the C++ reads and writes it in place as before; only these functions free it.
pub mod owned {
    use super::*;

    /// `new UString`.
    pub fn str_new() -> usize {
        Box::into_raw(Box::new(CppUString::new())) as usize
    }

    /// `new UString(*source)`.
    ///
    /// # Safety
    /// `source` is a live `UString`.
    pub unsafe fn str_new_copy(source: usize) -> usize {
        Box::into_raw(Box::new(read_string(source, CppUString::clone))) as usize
    }

    /// `delete s` of a string from [`str_new`] or [`str_new_copy`] (NULL: nothing).
    ///
    /// # Safety
    /// `s` is NULL or from those makers, not used again.
    pub unsafe fn str_delete(s: usize) {
        if s == 0 {
            return;
        }
        drop(Box::from_raw(s as *mut CppUString));
    }

    /// `new UWideString` (the default capacity).
    pub fn wstr_new_default() -> usize {
        Box::into_raw(Box::new(CppUWideString::new())) as usize
    }

    /// `new UWideString(characters)`.
    pub fn wstr_new(characters: u32) -> usize {
        Box::into_raw(Box::new(CppUWideString::with_characters(characters))) as usize
    }

    /// `delete s` of a string from [`wstr_new`] or [`wstr_new_default`] (NULL: nothing).
    ///
    /// # Safety
    /// `s` is NULL or from those makers, not used again.
    pub unsafe fn wstr_delete(s: usize) {
        if s == 0 {
            return;
        }
        drop(Box::from_raw(s as *mut CppUWideString));
    }

    /// `new UString[n]`: `n` default strings in one allocation, after a word holding `n` (the C++ array cookie's
    /// part; `new UString[0]` is a distinct address too).
    pub fn str_array_new(n: usize) -> usize {
        // the count, then `n` unallocated strings (all-zero words: a `UString` is one pointer wide)
        let mut v: Vec<usize> = vec![0; n + 1];
        v[0] = n;
        let p = Box::into_raw(v.into_boxed_slice()).cast::<usize>();
        // SAFETY: the strings follow the count, each a word that is written once here
        unsafe {
            for i in 1..=n {
                p.add(i).cast::<CppUString>().write(CppUString::new());
            }
            p.add(1) as usize
        }
    }

    /// `delete[] p` of an array from [`str_array_new`] (NULL: nothing).
    ///
    /// # Safety
    /// `p` is NULL or from [`str_array_new`], not used again.
    pub unsafe fn str_array_delete(p: usize) {
        if p == 0 {
            return;
        }
        let base = (p as *mut usize).sub(1);
        let n = *base;
        // the strings destroyed last to first, as `delete[]`
        for i in (1..=n).rev() {
            std::ptr::drop_in_place(base.add(i).cast::<CppUString>());
        }
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(base, n + 1)));
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_owned_strings_are_handles() {
            unsafe {
                let s = str_new();
                assert!(!str_text(s).is_null());
                str_set_bytes(s, b"copy");
                let c = str_new_copy(s);
                str_set_bytes(s, b"overwritten");
                str_delete(s);
                assert_eq!(super::super::testing::text(c), "copy");
                str_delete(c);
                str_delete(0);
                let w = wstr_new(0x100);
                assert_eq!(wstr_length(w), 0);
                wstr_delete(w);
                let w = wstr_new_default();
                assert_eq!(read_wide(w, CppUWideString::byte_length), 0);
                wstr_delete(w);
                let a = str_array_new(3);
                assert_eq!(read_string(str_at(a, 2), CppUString::length), 0);
                str_array_delete(a);
                let e = str_array_new(0);
                assert_ne!(e, 0);
                str_array_delete(e);
            }
        }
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
    pub fn texture_make(manager: *mut c_void) -> *mut c_void {
        use crate::ge::texobj_tex::{EeGeTexture, GameTextureHost};
        let b = into_handle(CppCounted::new(CountedKind::Texture));
        let texture = EeGeTexture::new(&GameTextureHost, b, manager as usize);
        let shell = std::ptr::with_exposed_provenance::<CppCounted>(b);
        // SAFETY: the shell was just made and its Rust object not yet set
        unsafe { (*shell).rust.set(Box::into_raw(texture).cast()) };
        std::ptr::with_exposed_provenance_mut(b)
    }

    /// `new GETexture(surface, manager)`.
    ///
    /// # Safety
    /// `surface` is a live `GESurface*`.
    #[cfg(not(test))]
    pub unsafe fn texture_make_on_surface(surface: *mut c_void, manager: *mut c_void) -> *mut c_void {
        let b = texture_make(manager);
        TextureShell::from_handle(b as usize).expect("a texture").get().construct_on_surface(surface as usize);
        b
    }

    /// `new GESurface(gx_surface, desc, parent)`.
    #[cfg(not(test))]
    pub fn surface_make(
        gx_surface: *mut c_void,
        desc: &crate::dx7::api::SurfaceDescription,
        parent: *mut c_void,
    ) -> *mut c_void {
        let b = std::ptr::with_exposed_provenance_mut::<CppSurface>(into_handle(CppSurface {
            counted: CppCounted::new(CountedKind::Surface),
            logical_shift: Cell::new(0),
            logical_width: 0,
            logical_height: 0,
        }));
        let surface = crate::dx7::surfobj::ee_dx7sf_new(b.cast(), gx_surface, desc, parent);
        // SAFETY: the shell was just made and its Rust object not yet set
        unsafe { (*b).counted.rust.set(surface.cast()) };
        b.cast()
    }

    /// `new GEScreen(NULL, dd, UString(name), attached, shares_primary)`.
    #[cfg(not(test))]
    pub fn screen_make(
        dd: crate::dx7::api::GxDisplay,
        name: &str,
        attached: bool,
        shares_primary: bool,
    ) -> ScreenShell {
        use crate::dx7::gx::{RawGx, RawHost};
        use crate::dx7::scrobj::EeDx7Screen;
        use crate::dx7::surfobj::GameObjects;
        let s = Box::into_raw(Box::new(GameScreen {
            texture_manager: core::ptr::null_mut(),
            rasterizer_index: 0,
            dx7: None,
        }));
        let dx7 = EeDx7Screen::create(&GameObjects, s.cast(), dd, name, attached, shares_primary);
        // SAFETY: the screen was just made; its record is borrowed for the constructor only
        let dx7 = unsafe { (*s).dx7.insert(Box::new(dx7)) };
        dx7.start(&mut RawGx, &mut RawHost);
        ScreenShell(NonNull::new(s).expect("a box"))
    }

    /// `delete (GEScreen*)p`.
    ///
    /// # Safety
    /// `screen` is from [`screen_make`], not used again.
    #[cfg(not(test))]
    pub unsafe fn screen_free(screen: ScreenShell) {
        let mut b = Box::from_raw(screen.0.as_ptr());
        if let Some(screen) = b.dx7.take() {
            screen.destroy(&mut crate::dx7::gx::RawGx);
        }
    }
}

/// A C++-layout `UString` made and freed by Rust (the unit tests' hosts).
#[cfg(test)]
pub mod testing {
    pub use super::owned::{str_delete as delete_ustring, wstr_delete as delete_uwstring};
    use super::*;

    /// `new UString` as the tests' hosts make it.
    pub fn new_ustring(text: &str) -> usize {
        Box::into_raw(Box::new(CppUString::from_str_bytes(text))) as usize
    }

    /// `new UString` (the default capacity), as the tests' hosts make it.
    pub fn new_ustring_default() -> usize {
        Box::into_raw(Box::new(CppUString::new())) as usize
    }

    /// `new UString[n]` (empty strings), as one allocation of `n` C++-layout strings.
    pub fn new_ustring_array(n: usize) -> usize {
        // one string at least: a `new UString[0]` is a distinct address too
        let mut v: Vec<CppUString> = Vec::with_capacity(n.max(1));
        for _ in 0..n.max(1) {
            v.push(CppUString::new());
        }
        let b = v.into_boxed_slice();
        let len = b.len();
        let p = Box::into_raw(b).cast::<CppUString>() as usize;
        ARRAYS.with(|a| a.borrow_mut().push((p, len)));
        p
    }

    /// `delete[]` of an array from [`new_ustring_array`].
    ///
    /// # Safety
    /// `p` is from [`new_ustring_array`] and not used again.
    pub unsafe fn delete_ustring_array(p: usize) {
        let len = ARRAYS.with(|a| {
            let mut a = a.borrow_mut();
            let at = a.iter().position(|e| e.0 == p).expect("a string array of new_ustring_array");
            a.remove(at).1
        });
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(p as *mut CppUString, len)));
    }

    /// The text of a C++-layout string.
    ///
    /// # Safety
    /// `s` is a live string.
    pub unsafe fn text(s: usize) -> String {
        read_string(s, |handle| String::from_utf8_lossy(handle.text_bytes()).into_owned())
    }

    /// `new UWideString(capacity)` as the tests' hosts make it.
    pub fn new_uwstring(characters: u32) -> usize {
        Box::into_raw(Box::new(CppUWideString::with_characters(characters))) as usize
    }

    /// A `UWideString` holding `text`.
    pub fn new_uwstring_text(text: &str) -> usize {
        let mut rec = CppUWideString::with_characters(0x100);
        rec.assign_str(text);
        Box::into_raw(Box::new(rec)) as usize
    }

    /// The text of a C++-layout wide string.
    ///
    /// # Safety
    /// `s` is a live string.
    pub unsafe fn wtext(s: usize) -> String {
        read_wide(s, |handle| handle.as_str_lossy().into_owned())
    }

    thread_local! {
        static ARRAYS: std::cell::RefCell<Vec<(usize, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// A counted object around a Rust object the test keeps (one reference).
    pub fn new_counted(rust: *mut c_void) -> usize {
        let object = CppCounted::new(CountedKind::Borrowed);
        object.rust.set(rust);
        into_handle(object)
    }

    /// Gives back the test's reference to an object from [`new_counted`] (not its Rust object).
    ///
    /// # Safety
    /// `cpp` is from [`new_counted`] and not used again.
    pub unsafe fn delete_counted(cpp: usize) {
        release(cpp);
    }

    /// A C++-layout plain object (its Rust object alone).
    pub fn new_plain(rust: *mut c_void) -> usize {
        Box::into_raw(Box::new(rust)) as usize
    }

    /// Frees an object from [`new_plain`].
    ///
    /// # Safety
    /// `cpp` is from [`new_plain`] and not used again.
    pub unsafe fn delete_plain(cpp: usize) {
        drop(Box::from_raw(cpp as *mut *mut c_void));
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn strings_read_and_write_in_place() {
        let a = new_ustring("alpha");
        let b = new_ustring("beta");
        unsafe {
            assert_eq!(read_string(a, CppUString::length), 5);
            assert!(!str_equal(a, b));
            assert_eq!(text(a), "alpha");
            read_string(b, |source| update_string(a, |target| target.assign(source)));
            assert!(str_equal(a, b));
            assert_eq!(text(a), "beta");
            str_set_bytes(a, b"gamma ray");
            assert_eq!(text(a), "gamma ray");
            assert_eq!(read_string(a, CppUString::length), 9);
            assert_eq!(*str_text(a) as u8, b'g');
            // Ten bytes including the terminator, plus the three original 32-bit fields.
            assert_eq!(read_string(a, |s| s.size_of_record()), 10 + 3 * 4);
            delete_ustring(a);
            delete_ustring(b);
        }
        let arr = new_ustring_array(3);
        unsafe {
            let s = new_ustring("x");
            read_string(s, |source| update_string(str_at(arr, 2), |target| target.assign(source)));
            assert_eq!(text(str_at(arr, 2)), "x");
            assert_eq!(text(str_at(arr, 1)), "");
            delete_ustring(s);
            delete_ustring_array(arr);
        }
        let w = new_uwstring_text("h\u{e9}llo");
        let v = new_uwstring(16);
        unsafe {
            assert_eq!(wstr_length(w), 5);
            assert_eq!(read_wide(w, CppUWideString::byte_length), 6);
            wstr_assign(v, w);
            wstr_assign(v, v);
            assert_eq!(wtext(v), "h\u{e9}llo");
            assert_eq!(*wstr_text(v) as u8, b'h');
            delete_uwstring(w);
            delete_uwstring(v);
        }
    }

    #[test]
    fn counted_objects_hold_their_rust_object_after_the_count() {
        let mut target = 7u32;
        let cpp = new_counted(std::ptr::from_mut(&mut target).cast());
        unsafe {
            assert_eq!(*counted::<u32>(cpp), 7);
            let shared = Shared::from_handle(cpp).unwrap();
            assert_eq!(shared.count(), 1);
            shared.reference();
            assert_eq!(shared.count(), 2);
            assert!(counted::<u32>(0).is_null());
            delete_counted(cpp);
        }
        let p = new_plain(std::ptr::from_mut(&mut target).cast());
        unsafe {
            assert_eq!(*plain::<u32>(p), 7);
            assert!(plain::<u32>(0).is_null());
            delete_plain(p);
        }
        assert_eq!(std::mem::size_of::<CppCounted>(), 2 * std::mem::size_of::<usize>());
    }
}
