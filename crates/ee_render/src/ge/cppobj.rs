//! The Graphics Engine's shells: the objects the game and the DX7 plug-in pass around by address (R4.3, seventeenth
//! part), each over its Rust object.
//!
//! The reference-counted ones (`GETexture`, `GESurface`, and ee_base's `FSPath`) start with ee_base's
//! `UReferenceCounter` header, the kind word then the count ([`CppCounted`]): ee_base's last `Dereference` reads them
//! there and deletes the object by its kind, so that header keeps its C layout. A host holds such a shell as a typed
//! handle ([`Shared`], [`TextureShell`], [`SurfaceShell`]), made once from the address its trait hands it; each
//! handle has one audited dereference. A screen is a plain Rust record ([`GameScreen`]); a window or a texture manager
//! is its Rust object behind one pointer ([`plain`]).
//!
//! Each `UString` and `UWideString` holds a pointer to a Rust-owned record. String operations borrow the handle
//! for the duration of the call. The text pointers remain valid only until the string changes or is freed.
//!
//! No reference made here is held across a call into C++.

use std::ffi::{c_char, c_void};
use std::ptr::NonNull;

use ee_base::ustring::EeUString;

/// A reference-counted shell: ee_base's `UReferenceCounter` header, then the Rust object.
// ee_base::util::refcount reads the kind at offset 0 and the count after it
#[repr(C)]
pub struct CppCounted {
    /// The class's kind (`UReferenceCounter::mKind`, ee_base util refcount.rs).
    pub kind: usize,
    /// `mReferenceCount`.
    pub count: u32,
    /// The Rust object (`mRust`).
    pub rust: *mut c_void,
}

/// A `GESurface`: the reference-counted shell over its Rust surface (`mDX7`; dx7 surfobj.rs), then its logical
/// members (`mLogicalShift`, `mLogicalWidth`, `mLogicalHeight`).
// the header first, where ee_base's refcount reads it
#[repr(C)]
pub struct CppSurface {
    pub counted: CppCounted,
    pub logical_shift: u32,
    pub logical_width: u32,
    pub logical_height: u32,
}

/// `GESurface::GetWidth()` (`height` false) / `GetHeight()`: its logical size (`ee_dx7sf_logical_size`'s, over the
/// logical members).
///
/// # Safety
/// `cpp` is a live `GESurface` over a Rust surface.
pub unsafe fn surface_logical_size(cpp: usize, height: bool) -> u32 {
    SurfaceShell::from_handle(cpp).expect("a surface").logical_size(height)
}

/// A reference-counted shell a host holds (`GETexture*`, `GESurface*`, `FSPath*`): its header's count and its last
/// release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared(NonNull<CppCounted>);

impl Shared {
    /// The shell at `handle` (None for 0).
    ///
    /// # Safety
    /// `handle` is 0 or a live shell, and stays live while the value (or a copy) is used.
    pub unsafe fn from_handle(handle: usize) -> Option<Self> {
        NonNull::new(handle as *mut CppCounted).map(Self)
    }

    /// The shell's address.
    pub fn handle(self) -> usize {
        self.0.as_ptr() as usize
    }

    fn header<'a>(self) -> &'a mut CppCounted {
        // SAFETY: live by `from_handle`'s contract; the borrow ends with the caller's statement
        unsafe { &mut *self.0.as_ptr() }
    }

    /// `Reference()`.
    pub fn reference(self) {
        let count = &mut self.header().count;
        *count = count.wrapping_add(1);
    }

    /// `mReferenceCount`.
    pub fn count(self) -> u32 {
        self.header().count
    }

    /// The kind word ee_base's `release` deletes by.
    pub fn kind(self) -> usize {
        self.header().kind
    }

    /// Whether the shell holds its Rust object yet.
    pub fn has_object(self) -> bool {
        !self.header().rust.is_null()
    }

    /// `UReferenceCounter::Dereference()`: the last reference deletes the shell by its kind.
    pub fn release(self) {
        // SAFETY: a live shell the caller holds a reference to (`from_handle`'s contract); it is not used after
        unsafe { ee_base::util::refcount::release(self.0.as_ptr().cast()) }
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
        self.0.header().rust.cast()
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
        NonNull::new(handle as *mut CppSurface).map(Self)
    }

    /// The reference-counted header.
    pub fn shared(self) -> Shared {
        Shared(self.0.cast())
    }

    fn parts<'a>(self) -> (&'a mut CppSurface, &'a mut crate::dx7::surfobj::EeDx7Surface) {
        // SAFETY: a live surface shell over its live Rust surface (`from_handle`'s contract); the two are distinct
        unsafe {
            let shell = &mut *self.0.as_ptr();
            let surface = &mut *shell.counted.rust.cast::<crate::dx7::surfobj::EeDx7Surface>();
            (shell, surface)
        }
    }

    /// The Rust surface, borrowed for the caller's statement.
    pub fn surface<'a>(self) -> &'a mut crate::dx7::surfobj::EeDx7Surface {
        self.parts().1
    }

    /// The Rust surface's address (the plug-in's calls that take it).
    pub fn surface_ptr(self) -> *mut crate::dx7::surfobj::EeDx7Surface {
        self.surface()
    }

    /// `mLogicalShift`.
    pub fn logical_shift(self) -> u32 {
        self.parts().0.logical_shift
    }

    /// `SetLogicalShift(shift)`.
    pub fn set_logical_shift(self, shift: u32) {
        self.parts().0.logical_shift = shift;
    }

    /// `GetWidth()` (`height` false) / `GetHeight()`: the logical size.
    pub fn logical_size(self, height: bool) -> u32 {
        let (shell, surface) = self.parts();
        let set = if height { shell.logical_height } else { shell.logical_width };
        surface.logical_size(set, shell.logical_shift, height)
    }

    /// `GetAllocatedSize()`.
    pub fn allocated_size(self) -> u32 {
        // SAFETY: the live Rust surface (`from_handle`'s contract)
        unsafe { crate::dx7::surfobj::EeDx7Surface::allocated_size(self.surface_ptr()) }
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
        // SAFETY: both shells live (`from_handle`'s contract); the plug-in reaches the target by its shell
        unsafe {
            crate::dx7::surfobj::EeDx7Surface::copy_to(
                self.surface_ptr(),
                &mut RawGx,
                &mut RawHost,
                target.0.as_ptr().cast(),
                source,
                destination,
                false,
            )
        }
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
        // SAFETY: as `copy_to`
        unsafe {
            crate::dx7::surfobj::EeDx7Surface::copy_with_filter(
                self.surface_ptr(),
                &mut RawGx,
                &mut RawHost,
                target.0.as_ptr().cast(),
                source,
                destination,
            );
        }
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
    (*(cpp as *const CppCounted)).rust.cast::<T>()
}

/// `obj->Reference()` of a reference-counted C++ object (`mReferenceCount++`, the header's inline member).
///
/// # Safety
/// `cpp` is a live reference-counted object.
pub unsafe fn reference(cpp: usize) {
    let count = &mut (*(cpp as *mut CppCounted)).count;
    *count = count.wrapping_add(1);
}

/// `obj->UReferenceCounter::Dereference()`: the last reference deletes the object by its kind.
///
/// # Safety
/// `cpp` is a live reference-counted object the caller holds a reference to.
pub unsafe fn release(cpp: usize) {
    ee_base::util::refcount::release(cpp as *mut c_void)
}

/// `obj->mReferenceCount`.
///
/// # Safety
/// `cpp` is a live reference-counted object.
pub unsafe fn reference_count(cpp: usize) -> u32 {
    (*(cpp as *const CppCounted)).count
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

/// The name the DX7 plug-in and the game's rasterizer glue know a screen by.
pub type CppScreen = GameScreen;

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

    /// The screen, borrowed for the caller's statement.
    pub fn get<'a>(self) -> &'a mut GameScreen {
        // SAFETY: live by `from_handle`'s contract
        unsafe { &mut *self.0.as_ptr() }
    }
}

/// The vertices behind a `GELine`'s vertex pointer (`GetVertices()`): the screen line's array (prim.rs).
///
/// # Safety
/// `array` is the address of a live screen line's vertex pointer (`ee_ge_prim_vertices`).
pub unsafe fn vertices(array: usize) -> *mut c_void {
    *(array as *const *mut c_void)
}

/// A C++ `UString`: its Rust-owned record's pointer (ee_base ustring handle.rs).
pub type CppUString = ee_base::ustring::EeUStringObj;

/// A C++ `UWideString`: its Rust-owned record's pointer (ee_base ustring handle.rs).
pub type CppUWideString = ee_base::ustring::EeUWideStringObj;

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
    read_string(s, CppUString::string)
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
    read_wide(s, CppUWideString::string)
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
        Box::into_raw(Box::new(read_string(source, CppUString::clone_handle))) as usize
    }

    /// `delete s` of a string from [`str_new`] or [`str_new_copy`] (NULL: nothing).
    ///
    /// # Safety
    /// `s` is NULL or from those makers, not used again.
    pub unsafe fn str_delete(s: usize) {
        if s == 0 {
            return;
        }
        let mut b = Box::from_raw(s as *mut CppUString);
        b.free();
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
        let mut b = Box::from_raw(s as *mut CppUWideString);
        b.free();
    }

    /// `new UString[n]`: `n` default strings in one allocation, after a word holding `n` (the C++ array cookie's
    /// part; `new UString[0]` is a distinct address too).
    pub fn str_array_new(n: usize) -> usize {
        let mut v: Vec<usize> = Vec::with_capacity(n + 1);
        v.push(n);
        for _ in 0..n {
            v.push(CppUString::new().rec as usize);
        }
        let p = Box::into_raw(v.into_boxed_slice()).cast::<usize>();
        // SAFETY: the strings follow the count
        unsafe { p.add(1) as usize }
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
        let b = Box::from_raw(std::ptr::slice_from_raw_parts_mut(base, n + 1));
        // the strings destroyed last to first, as `delete[]`
        for &rec in b[1..].iter().rev() {
            let mut s = CppUString { rec: rec as *mut EeUString };
            s.free();
        }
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
    #[cfg(not(test))]
    use ee_base::util::refcount::{ee_ref_kind_rust, EeRefKind};

    // ---- Rust-allocated GE shells (Batch B: moved out of User Interface.cpp's C++ hosts) ----

    #[cfg(not(test))]
    unsafe fn texture_free(object: *mut c_void) {
        let b = Box::from_raw(object.cast::<CppCounted>());
        crate::ge::texobj_tex::EeGeTexture::destroy(b.rust.cast());
    }

    /// `new GETexture(manager)`: a texture shell (one reference) over its object, served by the game's host.
    #[cfg(not(test))]
    pub fn texture_make(manager: *mut c_void) -> *mut c_void {
        use crate::ge::texobj_tex::{EeGeTexture, GameTextureHost};
        // SAFETY: the deletion frees exactly what this makes
        let kind = unsafe { ee_ref_kind_rust(EeRefKind::GeTextureRust, texture_free) };
        let b = Box::into_raw(Box::new(CppCounted { kind, count: 1, rust: core::ptr::null_mut() }));
        let texture = EeGeTexture::new(&GameTextureHost, b as usize, manager as usize);
        // SAFETY: the shell was just made; its object is freed by its last reference (`texture_free`)
        unsafe { (*b).rust = Box::into_raw(texture).cast() };
        b.cast()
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

    #[cfg(not(test))]
    unsafe fn surface_free(object: *mut c_void) {
        let b = Box::from_raw(object.cast::<CppSurface>());
        crate::dx7::surfobj::ee_dx7sf_destroy(b.counted.rust.cast());
    }

    /// `new GESurface(gx_surface, desc, parent)`.
    ///
    /// # Safety
    /// `gx_surface`, `desc`, and `parent` are live.
    #[cfg(not(test))]
    pub unsafe fn surface_make(
        host: crate::dx7::surfobj::EeDx7ObjHostFn,
        gx_surface: *mut c_void,
        desc: *const crate::dx7::api::SurfaceDescription,
        parent: *mut c_void,
    ) -> *mut c_void {
        let kind = ee_ref_kind_rust(EeRefKind::GeSurfaceRust, surface_free);
        let b = Box::into_raw(Box::new(CppSurface {
            counted: CppCounted { kind, count: 1, rust: core::ptr::null_mut() },
            logical_shift: 0,
            logical_width: 0,
            logical_height: 0,
        }));
        (*b).counted.rust = crate::dx7::surfobj::ee_dx7sf_new(host, b.cast(), gx_surface, desc, parent).cast();
        b.cast()
    }

    /// `new GEScreen(NULL, dd, UString(name), attached, shares_primary)`.
    ///
    /// # Safety
    /// `dd` is a live `GXDirectDraw*`, `name` a C string.
    #[cfg(not(test))]
    pub unsafe fn screen_make(
        host: crate::dx7::surfobj::EeDx7ObjHostFn,
        dd: *mut c_void,
        name: *const c_char,
        attached: bool,
        shares_primary: bool,
    ) -> *mut c_void {
        let s = Box::into_raw(Box::new(GameScreen {
            texture_manager: core::ptr::null_mut(),
            rasterizer_index: 0,
            dx7: None,
        }));
        let mut u = CppUString::from_bytes(std::ffi::CStr::from_ptr(name).to_bytes());
        use crate::dx7::gx::{RawGx, RawHost};
        use crate::dx7::scrobj::EeDx7Screen;
        let dx7 = EeDx7Screen::create(
            host,
            s.cast(),
            core::ptr::null_mut(),
            dd,
            std::ptr::from_ref(&u).cast_mut().cast(),
            attached,
            shares_primary,
        );
        let dx7 = (*s).dx7.insert(Box::new(dx7));
        EeDx7Screen::start(dx7.as_mut(), &mut RawGx, &mut RawHost);
        u.free();
        s.cast()
    }

    /// `delete (GEScreen*)p`.
    ///
    /// # Safety
    /// `p` is NULL or from [`screen_make`], not used again.
    #[cfg(not(test))]
    pub unsafe fn screen_free(p: *mut c_void) {
        if p.is_null() {
            return;
        }
        let mut b = Box::from_raw(p.cast::<GameScreen>());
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
        let mut b = Box::from_raw(std::ptr::slice_from_raw_parts_mut(p as *mut CppUString, len));
        for s in b.iter_mut() {
            s.free();
        }
    }

    /// The text of a C++-layout string.
    ///
    /// # Safety
    /// `s` is a live string.
    pub unsafe fn text(s: usize) -> String {
        read_string(s, |handle| String::from_utf8_lossy(handle.as_record().unwrap().text_bytes()).into_owned())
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

    /// A C++-layout reference-counted object around a Rust object (count 1).
    pub fn new_counted(rust: *mut c_void) -> usize {
        Box::into_raw(Box::new(CppCounted { kind: 0, count: 1, rust })) as usize
    }

    /// Frees an object from [`new_counted`] (not its Rust object).
    ///
    /// # Safety
    /// `cpp` is from [`new_counted`] and not used again.
    pub unsafe fn delete_counted(cpp: usize) {
        drop(Box::from_raw(cpp as *mut CppCounted));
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
            update_string(a, |s| s.as_record_mut().unwrap().assign_self());
            assert_eq!(text(a), "alpha");
            read_string(b, |source| update_string(a, |target| target.assign(source)));
            assert!(str_equal(a, b));
            assert_eq!(text(a), "beta");
            str_set_bytes(a, b"gamma ray");
            assert_eq!(text(a), "gamma ray");
            assert_eq!(read_string(a, CppUString::length), 9);
            assert_eq!(*str_text(a) as u8, b'g');
            // Ten bytes including the terminator, plus the three original 32-bit fields.
            assert_eq!(read_string(a, |s| s.as_record().unwrap().size_of_record()), 10 + 3 * 4);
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
            assert_eq!(reference_count(cpp), 1);
            reference(cpp);
            assert_eq!(reference_count(cpp), 2);
            assert!(counted::<u32>(0).is_null());
            delete_counted(cpp);
        }
        let p = new_plain(std::ptr::from_mut(&mut target).cast());
        unsafe {
            assert_eq!(*plain::<u32>(p), 7);
            assert!(plain::<u32>(0).is_null());
            delete_plain(p);
        }
        assert_eq!(std::mem::size_of::<CppCounted>(), 3 * std::mem::size_of::<usize>());
    }
}
