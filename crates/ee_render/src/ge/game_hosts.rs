//! The game's constructors of the GE objects whose inline C++ constructors name their host (lle/GEBitmap.h,
//! GELine.h, GERhombus.h): the same objects over the game's two hosts,
//! `GEVertexHost` and `GEObjectHost` (GEBitmap.cpp, C linkage), which this module names, so no unit that constructs
//! one names a symbol of GEBitmap.cpp (tools/cpp_deps.py: the UI's units drew 40 edges to it for the hosts alone).
//! The hosted constructors stay for the tests' own hosts.

use std::ffi::c_void;

unsafe fn noop_man_host(
    _: *mut c_void,
    _: crate::ge::texobj::EeGeManOp,
    _: *mut c_void,
    _: isize,
    _: isize,
    _: isize,
) -> isize {
    0
}

/// `GETextureManager(path)` over the game's Rust host.
///
/// # Safety
/// `owner` and `path` are live.
pub unsafe fn ee_ge_game_texman_new(
    owner: *mut c_void,
    path: *mut c_void,
) -> *mut crate::ge::texobj::EeGeTextureManager {
    crate::ge::texobj::ee_ge_texman_new(noop_man_host, owner, path)
}

#[cfg(not(test))]
unsafe fn noop_rast_host(
    _: *mut c_void,
    _: crate::ge::rastobj::EeGeRastOp,
    _: *mut c_void,
    _: isize,
    _: isize,
) -> isize {
    0
}

/// Create the game rasterizer.
///
/// # Safety
/// `owner` is the live C++ `GERasterizer`, `name` a live `const UString*`.
pub unsafe fn ee_ge_game_rast_new(owner: *mut c_void, name: *const c_void) -> *mut crate::ge::rastobj::EeGeRasterizer {
    #[cfg(not(test))]
    {
        crate::ge::rastobj::ee_ge_rast_new(noop_rast_host, owner, name)
    }
    #[cfg(test)]
    {
        let _ = (owner, name);
        core::ptr::null_mut()
    }
}

#[cfg(not(test))]
unsafe fn noop_dx7r_host(
    _: *mut c_void,
    _: crate::dx7::rastobj::EeDx7RastOp,
    _: *mut c_void,
    _: isize,
    _: isize,
) -> isize {
    0
}

#[cfg(not(test))]
unsafe fn dx7_window_error(error: *const std::ffi::c_char) {
    let msg = if error.is_null() { "" } else { std::ffi::CStr::from_ptr(error).to_str().unwrap_or("") };
    let mut line = Vec::with_capacity(16 + msg.len() + 1);
    line.extend_from_slice(b"CreateAWindow: ");
    line.extend_from_slice(msg.as_bytes());
    line.push(b'\n');
    ee_base::error::debug_out(&line);
}

#[cfg(not(test))]
unsafe fn probe_new_window(window: *mut c_void, width: u32, height: u32, style: u32) -> *mut c_void {
    use crate::ge::smallobj::{GameWindow, Platform};
    let _ = style;
    let b = Box::into_raw(Box::new(core::ptr::null_mut::<GameWindow>()));
    *b = Box::into_raw(Box::new(GameWindow::new(&Platform, b as usize, window, width, height, true)));
    b.cast()
}

#[cfg(not(test))]
unsafe fn dx7_game_obj_host(op: crate::dx7::surfobj::EeDx7ObjOp, obj: *mut c_void, a: isize, _: isize) -> isize {
    use crate::dx7::surfobj::EeDx7ObjOp;
    match op {
        EeDx7ObjOp::ProbeWindow => crate::dx7::scrobj::ee_dx7sc_create_window(
            ee_base::plat_core::sim::gPlatSimMode.get() != 0,
            0.0,
            0.0,
            16,
            16,
            "",
            2,
            a as *mut *mut c_void,
            probe_new_window,
            dx7_window_error,
        ) as isize,
        EeDx7ObjOp::WindowDelete => {
            if !obj.is_null() {
                drop(Box::from_raw(*Box::from_raw(obj as *mut *mut crate::ge::smallobj::GameWindow)));
            }
            0
        }
        _ => 0,
    }
}

/// `DX7Screen::CreateAWindow` for the game window (uses `gPlatSimMode`, `ESDebugOut` error logging, and Rust
/// `GEWindow` allocation).
///
/// # Safety
/// `out_window` is a valid pointer.
#[cfg(not(test))]
pub unsafe fn ee_dx7sc_game_create_window(
    x: f32,
    y: f32,
    width: u32,
    height: u32,
    title: &str,
    style: u32,
    out_window: *mut *mut c_void,
) -> i32 {
    crate::dx7::scrobj::ee_dx7sc_create_window(
        ee_base::plat_core::sim::gPlatSimMode.get() != 0,
        x,
        y,
        width,
        height,
        title,
        style,
        out_window,
        probe_new_window,
        dx7_window_error,
    )
}

/// Deletes a Rust-allocated `GEWindow*` (from `ee_dx7sc_game_create_window` / `probe_new_window`).
///
/// # Safety
/// `win` is NULL or a live `GEWindow*` allocated by `probe_new_window`.
#[cfg(not(test))]
pub unsafe fn ge_win_delete(win: *mut c_void) {
    if !win.is_null() {
        drop(Box::from_raw(*Box::from_raw(win as *mut *mut crate::ge::smallobj::GameWindow)));
    }
}

/// `GERasterizer(name, tnl)`'s DX7 half over the game's Rust hosts.
///
/// # Safety
/// `owner` and `base` are live.
#[cfg(not(test))]
pub unsafe fn ee_ge_game_dx7r_new(
    owner: *mut c_void,
    base: *mut crate::ge::rastobj::EeGeRasterizer,
    tnl: bool,
) -> *mut crate::dx7::rastobj::EeDx7Rasterizer {
    crate::dx7::surfobj::set_game_obj_host(dx7_game_obj_host);
    crate::dx7::rastobj::ee_dx7r_new(noop_dx7r_host, owner, base, tnl)
}
