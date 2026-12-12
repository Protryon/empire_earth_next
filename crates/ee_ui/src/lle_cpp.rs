//! Replay host for historical form, manager and control traces.

use crate::obj::EeUiOp;

/// A shim's answer type (the fake's answers are i64s).
trait ShimRet {
    fn from_fake(v: i64) -> Self;
}

macro_rules! rets {
    ($($t:ty),*) => { $(impl ShimRet for $t { fn from_fake(v: i64) -> Self { v as $t } })* };
}
rets!(u8, u32, i32, u64, i64, usize, isize, f32);

impl ShimRet for () {
    fn from_fake(_: i64) -> Self {}
}

impl ShimRet for bool {
    fn from_fake(v: i64) -> Self {
        v != 0
    }
}

/// Log each call and supply recorded answers, defaulting to zero once exhausted.
#[derive(Default)]
pub(crate) struct Fake {
    pub log: Vec<String>,
    pub answers: std::collections::BTreeMap<&'static str, Vec<i64>>,
    pub lock_handle: usize,
}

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

/// Input arguments and the four replayed graphics values.
pub(crate) struct HostArgs {
    pub obj: usize,
    pub op: EeUiOp,
    pub a: isize,
    pub b: isize,
    pub c: isize,
    f: std::cell::Cell<[f32; 4]>,
}

impl HostArgs {
    pub fn new(obj: usize, op: EeUiOp, [a, b, c, _]: [isize; 4], f: [f32; 4]) -> Self {
        HostArgs { obj, op, a, b, c, f: std::cell::Cell::new(f) }
    }

    pub fn set_f(&self, i: usize, v: f32) {
        let mut values = self.f.get();
        values[i] = v;
        self.f.set(values);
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
    pub fn f4(&self) -> [f32; 4] {
        self.f.get()
    }
}

macro_rules! shims {
    ($( fn $name:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)? ; )*) => {
        #[allow(clippy::too_many_arguments)]
        #[cfg_attr(test, allow(dead_code))]
        pub(crate) trait Cpp {
            /// Historical critical-section result and the handle returned through its out parameter.
            fn lock_create(&mut self) -> (bool, usize);
            $( fn $name(&mut self, $($arg: $ty),*) $(-> $ret)?; )*
        }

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
        }
    };
}

shims! {
    fn key_copy(key: usize);
    fn form_translated_key(form: usize, repeat: i32) -> i32;
    fn control_translated_key(control: usize, key: usize, repeat: i32) -> i32;
    fn form_keyboard_captured(form: usize) -> usize;
    fn hot_key_set_just_pressed(key: usize, event: usize);
    fn hot_key_set_pressed(key: usize, event: usize);
    fn hot_key_set_just_unpressed(key: usize, event: usize);
    fn hot_key_set_double_pressed(key: usize, event: usize);
    fn form_fetch_tab_key();
    fn form_fetch_shift_key();
    fn control_mouse_left_double(control: usize) -> i32;
    fn control_mouse_left_up(control: usize) -> i32;
    fn control_mouse_left_down(control: usize) -> i32;
    fn control_mouse_right_up(control: usize) -> i32;
    fn control_mouse_right_down(control: usize) -> i32;
    fn control_mouse_move(control: usize, location: usize) -> i32;
    fn entity_value(entity: usize) -> u32;
    fn entity_just_pressed(entity: usize) -> bool;
    fn entity_just_unpressed(entity: usize) -> bool;
    fn entity_just_double_pressed(entity: usize) -> bool;
    fn mouse_l_button() -> usize;
    fn mouse_r_button() -> usize;
    fn event_uninitialize(event: usize);
    fn event_initialize(event: usize);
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
    fn mgr_window(m: usize) -> usize;
    fn window_width(w: usize) -> u32;
    fn window_height(w: usize) -> u32;
    fn mgr_screen(m: usize) -> u32;
    fn mgr_ui_depth(m: usize) -> u32;
    fn event_reference(event: usize);
    fn event_dereference(event: usize);
}
