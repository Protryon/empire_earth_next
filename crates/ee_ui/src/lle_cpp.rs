//! The toolkit host operations share a `Cpp` trait for production and replay.
//! The `rust:` entries call Rust functions in production. The `replay:` entries
//! keep retired calls available to the recording fake for the original traces.

// the logic is the game's hosts (absent from the crate's own tests)
#![cfg_attr(test, allow(dead_code))]

use crate::obj::EeUiOp;

/// A shim's answer type (the fake's answers are i64s).
#[cfg(test)]
trait ShimRet {
    fn from_fake(v: i64) -> Self;
}

#[cfg(test)]
macro_rules! rets {
    ($($t:ty),*) => { $(impl ShimRet for $t { fn from_fake(v: i64) -> Self { v as $t } })* };
}
#[cfg(test)]
rets!(u8, u32, i32, u64, i64, usize, isize, f32);

#[cfg(test)]
impl ShimRet for () {
    fn from_fake(_: i64) -> Self {}
}

#[cfg(test)]
impl ShimRet for bool {
    fn from_fake(v: i64) -> Self {
        v != 0
    }
}

/// Log each call and supply recorded answers, defaulting to zero once exhausted.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Fake {
    pub log: Vec<String>,
    pub answers: std::collections::BTreeMap<&'static str, Vec<i64>>,
    pub lock_handle: usize,
}

#[cfg(test)]
impl Fake {
    /// The shim `name` answers `values`, one per call.
    pub fn answer(&mut self, name: &'static str, values: &[i64]) -> &mut Self {
        self.answers.entry(name).or_default().extend_from_slice(values);
        self
    }
    fn next(&mut self, name: &'static str) -> i64 {
        match self.answers.get_mut(name) {
            Some(q) if !q.is_empty() => q.remove(0),
            _ => 0,
        }
    }
    /// The log, each call on its own line.
    pub fn calls(&self) -> String {
        self.log.join("\n")
    }
}

/// One call of a host (`EeUiHostFn`'s arguments): `obj` the C++ object, `f` its float buffer (four floats, twelve
/// for a wide op).
pub struct HostArgs {
    pub obj: usize,
    pub op: EeUiOp,
    pub a: isize,
    pub b: isize,
    pub c: isize,
    pub d: isize,
    pub f: *mut f32,
}

impl HostArgs {
    /// A call over a local buffer (the tests').
    pub fn new(obj: usize, op: EeUiOp, abcd: [isize; 4], f: &mut [f32]) -> Self {
        HostArgs { obj, op, a: abcd[0], b: abcd[1], c: abcd[2], d: abcd[3], f: f.as_mut_ptr() }
    }
    /// `f[i]` (0 without a buffer).
    pub fn f(&self, i: usize) -> f32 {
        if self.f.is_null() {
            return 0.0;
        }
        // SAFETY: the host's buffer holds the floats its op reads
        unsafe { *self.f.add(i) }
    }
    /// `f[i] = v`.
    pub fn set_f(&self, i: usize, v: f32) {
        if !self.f.is_null() {
            // SAFETY: the host's buffer holds the floats its op writes
            unsafe { *self.f.add(i) = v }
        }
    }
    /// `f[i]`'s bits set to `bits` (a number answered in the float buffer).
    pub fn set_f_bits(&self, i: usize, bits: u32) {
        self.set_f(i, f32::from_bits(bits));
    }
    /// `a` as an address.
    pub fn pa(&self) -> usize {
        self.a as usize
    }
    /// `b` as an address.
    pub fn pb(&self) -> usize {
        self.b as usize
    }
    /// The four floats from `f[0]` (a rectangle: bottom, left, right, top).
    #[cfg(test)]
    pub fn f4(&self) -> [f32; 4] {
        [self.f(0), self.f(1), self.f(2), self.f(3)]
    }
}

/// A host's call (`ee_ui_*_host`, declared for C++ by their modules' generated headers): the moved ops are `call`'s
/// (`fn(&mut impl Cpp, &HostArgs) -> Option<isize>`), the others the class's tables' (`lle_hosts.rs`: the C++ cases'
/// one-statement shims).
///
/// # Safety
/// The C++ class's host contract: `obj` its live object, `f` the live floats its op reads and writes.
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn host(
    call: fn(&mut Ffi, &HostArgs) -> Option<isize>,
    tables: &[crate::lle_hosts::Table],
    obj: *mut core::ffi::c_void,
    op: EeUiOp,
    a: isize,
    b: isize,
    c: isize,
    d: isize,
    f: *mut f32,
) -> isize {
    let args = HostArgs { obj: obj as usize, op, a, b, c, d, f };
    match call(&mut Ffi, &args) {
        Some(r) => r,
        // SAFETY: the host contract, the arguments as given
        None => unsafe { crate::lle_hosts::chain_raw(tables, obj, op, a, b, c, d, f) },
    }
}

/// The FFI implementation of [`Cpp`]: the shims themselves.
#[cfg(not(test))]
pub(crate) struct Ffi;

macro_rules! shims {
    (replay: $( fn $name:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)? ; )*
     rust: $( fn $rname:ident ( $($rarg:ident : $rty:ty),* ) $(-> $rret:ty)? = $rsym:path ; )*) => {
        /// The fake logs replay-only operations and the live Rust calls alike.
        #[allow(clippy::too_many_arguments)]
        #[cfg_attr(test, allow(dead_code))]
        pub(crate) trait Cpp {
            /// Historical critical-section result and the handle returned through its out parameter.
            #[cfg(test)]
            fn lock_create(&mut self) -> (bool, usize);
            $( #[cfg(test)] fn $name(&mut self, $($arg: $ty),*) $(-> $ret)?; )*
            $( fn $rname(&mut self, $($rarg: $rty),*) $(-> $rret)?; )*
        }

        #[cfg(not(test))]
        impl Cpp for Ffi {
            $( #[allow(unused_unsafe)]
            fn $rname(&mut self, $($rarg: $rty),*) $(-> $rret)? {
                // SAFETY: as the shims': the moved logic's pointers are the live objects the C++ shim had
                unsafe { $rsym($($rarg),*) }
            } )*
        }

        #[cfg(test)]
        impl Cpp for Fake {
            fn lock_create(&mut self) -> (bool, usize) {
                self.log.push("lock_create(out)".into());
                (self.next("lock_create") != 0, self.lock_handle)
            }
            $( fn $name(&mut self, $($arg: $ty),*) $(-> $ret)? {
                let args: Vec<String> = vec![$(format!("{:?}", $arg)),*];
                self.log.push(format!("{}({})", stringify!($name), args.join(", ")));
                ShimRet::from_fake(self.next(stringify!($name)))
            } )*
            $( fn $rname(&mut self, $($rarg: $rty),*) $(-> $rret)? {
                let args: Vec<String> = vec![$(format!("{:?}", $rarg)),*];
                self.log.push(format!("{}({})", stringify!($rname), args.join(", ")));
                ShimRet::from_fake(self.next(stringify!($rname)))
            } )*
        }
    };
}

shims! {
    replay:
    fn es_verify(line: u32, expression: &'static str);
    fn mgr_rasterizer_screen(m: usize);
    fn mgr_texture_manager(m: usize) -> usize;
    fn texture_load_ui(manager: usize, name: &'static str, depth: u32, alpha: bool) -> usize;
    fn texture_stage_alpha(t: usize, mode: u32);
    fn texture_stage_color(t: usize, mode: u32);
    fn texture_stage_min(t: usize, mode: u32);
    fn texture_stage_mag(t: usize, mode: u32);
    fn texture_stage_mip(t: usize, mode: u32);
    fn texture_stage_bias(t: usize, bias: f32);
    fn texture_stage_address(t: usize, mode: u32);
    fn texture_width(t: usize) -> u32;
    fn texture_height(t: usize) -> u32;
    fn bitmap_new() -> usize;
    fn bitmap_set_texture(b: usize, t: usize, screen: u32);
    fn bitmap_set_opacity(b: usize, opacity: f32);
    fn bitmap_set_uvs(b: usize, u0: f32, v0: f32, u1: f32, v1: f32, u2: f32, v2: f32, u3: f32, v3: f32);
    fn texture_reference(t: usize);
    fn mgr_screen(m: usize) -> u32;
    fn mgr_ui_depth(m: usize) -> u32;
    rust:
    // moved from User Interface.cpp to lle_ge.rs
    fn key_copy(key: usize) = gecalls::key_copy;
    fn form_translated_key(form: usize, repeat: i32) -> i32 = gecalls::form_translated_key;
    fn form_help_clear() = gecalls::form_help_clear;
    fn control_help_string(control: usize) -> bool = gecalls::control_help_string;
    fn event_uninitialize(event: usize) = gecalls::event_uninitialize;
    fn event_initialize(event: usize) = gecalls::event_initialize;
    // the Graphics Engine's and the files' objects (UI round 14: lle_ge.rs)
    fn hot_key_set_just_pressed(key: usize, event: usize) = gecalls::hot_key_set_just_pressed;
    fn hot_key_set_pressed(key: usize, event: usize) = gecalls::hot_key_set_pressed;
    fn hot_key_set_just_unpressed(key: usize, event: usize) = gecalls::hot_key_set_just_unpressed;
    fn hot_key_set_double_pressed(key: usize, event: usize) = gecalls::hot_key_set_double_pressed;
    fn mgr_window(m: usize) -> usize = gecalls::mgr_window;
    fn window_origin_x(w: usize) -> f32 = gecalls::window_origin_x;
    fn window_origin_y(w: usize) -> f32 = gecalls::window_origin_y;
    fn window_width(w: usize) -> u32 = gecalls::window_width;
    fn window_height(w: usize) -> u32 = gecalls::window_height;
    // the counted objects' Reference and Dereference (LLE/UI round 12: ee_base util refcount.rs)
    fn event_reference(event: usize) = crate::lle_hosts::chains::ref_reference;
    fn event_dereference(event: usize) = crate::lle_hosts::chains::ref_release;
    // UIControl's once-virtual members by the kind (LLE/UI round 11: ctlslots.rs)
    fn control_translated_key(control: usize, key: usize, repeat: i32) -> i32 = crate::ctlslots::cpp::translated_key;
    fn control_mouse_left_double(control: usize) -> i32 = crate::ctlslots::cpp::mouse_left_double;
    fn control_mouse_left_up(control: usize) -> i32 = crate::ctlslots::cpp::mouse_left_up;
    fn control_mouse_left_down(control: usize) -> i32 = crate::ctlslots::cpp::mouse_left_down;
    fn control_mouse_right_up(control: usize) -> i32 = crate::ctlslots::cpp::mouse_right_up;
    fn control_mouse_right_down(control: usize) -> i32 = crate::ctlslots::cpp::mouse_right_down;
    fn control_mouse_move(control: usize, location: usize) -> i32 = crate::ctlslots::cpp::mouse_move;
    // the controls table's string and its language text (LLE/UI round 5 fork D: a Rust-made handle)
    fn entity_value(entity: usize) -> u32 = own::entity_value;
    fn entity_just_pressed(entity: usize) -> bool = own::entity_just_pressed;
    fn entity_just_unpressed(entity: usize) -> bool = own::entity_just_unpressed;
    fn entity_just_double_pressed(entity: usize) -> bool = own::entity_just_double_pressed;
    fn mouse_l_button() -> usize = own::mouse_l_button;
    fn mouse_r_button() -> usize = own::mouse_r_button;
    // the keyboard's entities into the key slots
    fn form_fetch_tab_key() = ee_base::input::bindings::fetch_tab_key;
    fn form_fetch_shift_key() = ee_base::input::bindings::fetch_shift_key;
    // the controls' button-down members (their records', lle_hosts.rs fields)
    fn control_left_down(control: usize) -> bool = crate::lle_hosts::control_left_down;
    fn control_right_down(control: usize) -> bool = crate::lle_hosts::control_right_down;
    fn control_set_left_down(control: usize, down: bool) = crate::lle_hosts::control_set_left_down;
    fn control_set_right_down(control: usize, down: bool) = crate::lle_hosts::control_set_right_down;
    // the forms', managers' and controls' chains of forwarders (LLE/UI round 2 pass 2: lle_chains.rs)
    fn form_keyboard_captured(form: usize) -> usize = crate::lle_hosts::chains::form_keyboard_captured;

    // UIControl's virtuals that only toolkit classes overrode, by the control's kind (LLE/UI round 3)
    // the toolkit's parts made by the controls table's makers (LLE/UI round 5: lle_hosts.rs makers)
}

/// The `rust:` part's calls on the Graphics Engine's and the files' objects (UI round 14).
#[cfg(not(test))]
#[path = "lle_ge.rs"]
pub mod gecalls;

/// The calls of `shims!`'s `rust:` part: what their C++ shims called, Rust's own (the input entities are ee_base's
/// records, a `GEText`'s only member is ee_render's text, the key slots are [`ee_base::input::bindings`]'s).
#[cfg(not(test))]
pub(crate) mod own {

    use ee_base::input::bindings::{key, EntityHandle, UiKey};
    use ee_base::input::hotkey::HotKeyEvent;

    /// `UResourceFile::Assign`: `*string = text`.
    unsafe extern "C" fn assign_text(target: *mut core::ffi::c_void, text: *const core::ffi::c_char) {
        // SAFETY: the record handed to `mgr_string`; a C string
        unsafe { ee_base::ustring::ee_uwstring_assign_text(target as *mut ee_base::ustring::EeUWideString, text) };
    }
    /// `m->GetStringTable()->GetString(id, *string)` (`UResourceFile::GetString` reads no member: the language
    /// table's string `(uint16_t)(long)id`, the string untouched when it is missing).
    pub(crate) fn mgr_string(_m: usize, id: u32, string: usize) {
        if string == 0 {
            return;
        }
        // SAFETY: a live UWideString (a handle), assigned by `assign_text`
        unsafe {
            let rec = (*(string as *const ee_base::ustring::EeUWideStringObj)).rec;
            ee_base::util::strings::ee_util_resource_string_get(id as i32 as u16, assign_text, rec.cast());
        }
    }
    pub(super) fn entity_value(e: usize) -> u32 {
        EntityHandle(e).value() as u32
    }
    pub(super) fn entity_just_pressed(e: usize) -> bool {
        EntityHandle(e).test(HotKeyEvent::JustPressed)
    }
    pub(super) fn entity_just_unpressed(e: usize) -> bool {
        EntityHandle(e).test(HotKeyEvent::JustUnpressed)
    }
    pub(super) fn entity_just_double_pressed(e: usize) -> bool {
        EntityHandle(e).test(HotKeyEvent::DoublePressed)
    }

    // the shared keys' slots (`UIControl::Key`)
    pub(super) fn mouse_l_button() -> usize {
        key(UiKey::LeftMouse)
    }
    pub(super) fn mouse_r_button() -> usize {
        key(UiKey::RightMouse)
    }
}
