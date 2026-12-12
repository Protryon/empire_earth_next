// Window, text and audio operations for the remaining input forms.

use core::ffi::c_void;

use crate::direct::{self, Cpp};
use crate::formobj::EeUiFormCall as F;
use crate::managerobj::EeUiManagerCall as M;
use ee_render::ge::cppobj::plain;
use ee_render::ge::rastobj::{ee_ge_rast_screen, EeGeRastScreen};
use ee_render::ge::smallobj::ee_ge_win_size;

fn mgr_call(m: usize, call: M) -> isize {
    direct::manager_call(m as Cpp, call, 0, 0, 0)
}
/// `form->GetManager()`.
fn form_mgr(form: usize) -> usize {
    direct::form_call(form as Cpp, F::Manager, 0, 0) as usize
}
/// `m->GetScreen()`.
fn screen(m: usize) -> u32 {
    mgr_call(m, M::Screen) as u32
}
/// The rasterizer's record of the manager's screen (`m->GetRasterizer()`'s `ee_ge_rast_screen`).
unsafe fn rast_screen(m: usize) -> *mut EeGeRastScreen {
    // SAFETY: the manager's live rasterizer (its Rust object is the C++ object's first member)
    unsafe { ee_ge_rast_screen(plain(mgr_call(m, M::Rasterizer) as usize), screen(m)) }
}
/// `m->GetRasterizer()->GetWindow(m->GetScreen())`'s size.
unsafe fn window_size(m: usize, height: bool) -> isize {
    // SAFETY: the screen's live window
    unsafe { ee_ge_win_size(plain((*rast_screen(m)).window as usize), height) as isize }
}
/// `m->GetRasterizer()->GetWindow(m->GetScreen())`.
pub(crate) fn mgr_window(m: usize) -> usize {
    // SAFETY: the manager's rasterizer
    unsafe { (*rast_screen(m)).window as usize }
}
pub(crate) fn window_width(w: usize) -> u32 {
    // SAFETY: a live GEWindow
    unsafe { ee_ge_win_size(plain(w), false) as u32 }
}
pub(crate) fn window_height(w: usize) -> u32 {
    // SAFETY: a live GEWindow
    unsafe { ee_ge_win_size(plain(w), true) as u32 }
}
// ---- the host ops (lle_hosts_tables.rs `x`): o the host's object, a..d its numbers, f its floats

macro_rules! ops {
    ($( $(#[$m:meta])* $name:ident => |$o:ident, $a:ident, $b:ident, $c:ident, $d:ident, $f:ident| $e:expr; )*) => {$(
        $(#[$m])*
        #[allow(unused_variables, unused_unsafe, clippy::unnecessary_cast)]
        pub(crate) fn $name($o: *mut c_void, $a: isize, $b: isize, $c: isize, $d: isize, $f: &mut [f32]) -> isize {
            // SAFETY: the host contract
            unsafe { $e }
        }
    )*};
}

ops! {
    /// The window's size of the form `o`'s manager.
    form_window_width => |o, a, b, c, d, f| window_size(form_mgr(o as usize), false);
    form_window_height => |o, a, b, c, d, f| window_size(form_mgr(o as usize), true);
}

ops! {
    /// `((UIControl*)a)->UIEntity::GetType()`.
    form_ctl_entity_type => |o, a, b, c, d, f| *(a as *const u32) as isize;
}

    }
}

// ---- Host table ops (`lle_hosts_tables.rs` `x`) ----

ops! {
    /// `new UIEntityGroup`.
    form_group_new => |o, a, b, c, d, f| {
        let g = Box::into_raw(Box::new(None::<crate::groupobj::GroupRef>));
        *g = Some(crate::groupobj::ee_ui_entity_group_new(g.cast(), None));
        g as isize
    };
    /// `delete (UIEntityGroup*)a`.
    form_group_delete => |o, a, b, c, d, f| {
        if a != 0 {
            let g = Box::from_raw(a as *mut Option<crate::groupobj::GroupRef>);
            if let Some(ref group) = *g {
                crate::groupobj::ee_ui_entity_group_free(group);
            }
        }
        0
    };

}
