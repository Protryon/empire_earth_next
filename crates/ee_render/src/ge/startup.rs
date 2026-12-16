//! The Graphics Engine's start-up (Graphics Engine.cpp's `GEInitialize` and `GEShutdown`): the shutdown hook, the
//! built-in fonts, and the T&L rasterizer added when it activates and finds a screen (the original's `PIMIsValid`:
//! activate, count the screens, deactivate). The calls are Rust's (`direct`) but the rasterizer itself, a C++ static
//! (`direct`, lle/GERasterizer.h).

use std::ffi::c_void;

use crate::ge::rastobj::list;

ee_base::cpp_shims! {
    trait GeStartCpp;
    fn fonts_register_builtin() -> bool = direct::fonts_register_builtin;
    fn fonts_missing() = direct::fonts_missing;
    fn tnl_rasterizer() -> *mut c_void = direct::tnl_rasterizer;
    fn activate(rasterizer: *mut c_void) -> i32 = direct::activate;
    fn screen_count(rasterizer: *mut c_void) -> u32 = direct::screen_count;
    fn deactivate(rasterizer: *mut c_void) = direct::deactivate;
}

/// The start-up's calls Rust answers itself. A `GERasterizer` is a [`GameRasterizer`], named by its address.
#[cfg(not(test))]
mod direct {
    use std::ffi::c_void;

    use crate::ge::rastobj::{EeGeRasterizer, GameRasterizerHost};

    use ee_base::plat_ui::font::PlatFontRegisterBuiltIn;

    use super::GameRasterizer;

    /// The T&L rasterizer's record (its address is the rasterizer's name in the engine's list and `gRasterizer`).
    static TNL: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

    /// The rasterizer at `rasterizer`: the T&L one, the only one the start-up makes; None for any other address.
    pub fn game_rasterizer(rasterizer: usize) -> Option<&'static GameRasterizer> {
        // SAFETY: the record `tnl_rasterizer` made and never frees
        TNL.get().filter(|&&made| made == rasterizer).map(|&made| unsafe { &*(made as *const GameRasterizer) })
    }

    fn of(rasterizer: *mut c_void) -> &'static GameRasterizer {
        game_rasterizer(rasterizer as usize).expect("the start-up's rasterizer")
    }

    pub fn fonts_register_builtin() -> bool {
        PlatFontRegisterBuiltIn() != 0
    }

    pub fn fonts_missing() {
        ee_base::error::verify(
            "Graphics Engine.cpp",
            0,
            "PlatFontRegisterBuiltIn() (the fonts built into the program: PlatFontData.c)",
        );
    }

    pub fn tnl_rasterizer() -> *mut c_void {
        *TNL.get_or_init(|| {
            let mut name = ee_base::ustring::EeUStringObj::from_str_bytes("Direct3D Hardware TnL");
            let p = Box::into_raw(Box::new(GameRasterizer { ge: core::ptr::null_mut(), dx7: core::ptr::null_mut() }));
            let rust = Box::into_raw(EeGeRasterizer::new(
                &GameRasterizerHost,
                p as usize,
                core::ptr::from_ref(&name) as usize,
            ));
            // SAFETY: the record just made; the rasterizer copied the name (`str_new_copy`)
            unsafe {
                (*p).ge = rust;
                (*p).dx7 = crate::ge::game_hosts::new_dx7_rasterizer(p.cast(), rust, true);
                name.free();
            }
            p as usize
        }) as *mut c_void
    }

    pub fn activate(rasterizer: *mut c_void) -> i32 {
        // SAFETY: the rasterizer's Rust object, not borrowed elsewhere
        unsafe { (*of(rasterizer).ge).activate() as i32 }
    }

    pub fn screen_count(rasterizer: *mut c_void) -> u32 {
        // SAFETY: as above
        unsafe { (*of(rasterizer).ge).screen_count() as u32 }
    }

    pub fn deactivate(rasterizer: *mut c_void) {
        // SAFETY: the rasterizer's DX7 object
        unsafe { (*of(rasterizer).dx7).deactivate() };
    }
}

/// The game's rasterizer (`GERasterizer`): its GE object and its DX7 object, made once by the start-up and kept to
/// the end.
#[cfg(not(test))]
pub struct GameRasterizer {
    pub ge: *mut crate::ge::rastobj::EeGeRasterizer,
    pub dx7: *mut crate::dx7::rastobj::EeDx7Rasterizer,
}

#[cfg(not(test))]
pub use direct::game_rasterizer;

/// The engine's own lists the start-up changes (Rust's: the shutdown list, the rasterizers).
pub trait GeStartLists {
    fn register_shutdown(&mut self, function: unsafe extern "C" fn(bool));
    /// Forgets the rasterizers ([`list::clear`]).
    fn clear_rasterizers(&mut self);
    /// Adds a rasterizer ([`list::add`]).
    fn add_rasterizer(&mut self, rasterizer: *mut c_void);
}

#[cfg(not(test))]
struct Lists;

#[cfg(not(test))]
impl GeStartLists for Lists {
    fn register_shutdown(&mut self, function: unsafe extern "C" fn(bool)) {
        ee_base::util::system::ee_util_register_shutdown(function);
    }
    fn clear_rasterizers(&mut self) {
        list::clear();
    }
    fn add_rasterizer(&mut self, rasterizer: *mut c_void) {
        list::add(rasterizer as usize);
    }
}

/// `GEShutdown`: forgets the rasterizers.
unsafe extern "C" fn shutdown(_forced: bool) {
    list::clear();
}

/// `GEInitialize`: always 0 (`kErrorOK`). A built-in font that does not register stops the game (ESVerify): its
/// fonts would fall back to another face, or with none have no platform font and a height of 0.
pub fn initialize<C: GeStartCpp, L: GeStartLists>(c: &mut C, lists: &mut L) -> i32 {
    lists.register_shutdown(shutdown);
    if !c.fonts_register_builtin() {
        c.fonts_missing();
    }
    lists.clear_rasterizers();
    let rasterizer = c.tnl_rasterizer();
    let valid = c.activate(rasterizer) == 0 && c.screen_count(rasterizer) > 0;
    c.deactivate(rasterizer);
    if valid {
        lists.add_rasterizer(rasterizer);
    }
    0
}

/// `GEInitialize(directory, instance)` (neither is read: the instance went to GEScreen::sInstance, which nothing read).
#[cfg(not(test))]
pub fn initialize_game() -> i32 {
    initialize(&mut ee_base::shim::ShimFfi, &mut Lists)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::shim::ShimFake;

    #[derive(Default)]
    struct FakeLists(Vec<String>);

    impl GeStartLists for FakeLists {
        fn register_shutdown(&mut self, _function: unsafe extern "C" fn(bool)) {
            self.0.push("shutdown".into());
        }
        fn clear_rasterizers(&mut self) {
            self.0.push("clear".into());
        }
        fn add_rasterizer(&mut self, rasterizer: *mut c_void) {
            self.0.push(format!("add({rasterizer:?})"));
        }
    }

    #[test]
    fn a_rasterizer_with_a_screen_is_added() {
        let mut c = ShimFake::default();
        c.answer("fonts_register_builtin", &[1]).answer("tnl_rasterizer", &[0x40]);
        c.answer("activate", &[0]).answer("screen_count", &[1]);
        let mut l = FakeLists::default();
        assert_eq!(initialize(&mut c, &mut l), 0);
        assert_eq!(
            c.calls(),
            "fonts_register_builtin()\ntnl_rasterizer()\nactivate(0x40)\nscreen_count(0x40)\n\
             deactivate(0x40)"
        );
        assert_eq!(l.0, ["shutdown", "clear", "add(0x40)"]);
    }

    #[test]
    fn a_failed_activation_counts_no_screens_and_adds_nothing() {
        let mut c = ShimFake::default();
        c.answer("fonts_register_builtin", &[0]).answer("tnl_rasterizer", &[0x40]).answer("activate", &[9]);
        let mut l = FakeLists::default();
        initialize(&mut c, &mut l);
        assert_eq!(
            c.calls(),
            "fonts_register_builtin()\nfonts_missing()\ntnl_rasterizer()\nactivate(0x40)\n\
             deactivate(0x40)"
        );
        assert_eq!(l.0, ["shutdown", "clear"]);
        let mut c = ShimFake::default();
        c.answer("fonts_register_builtin", &[1]).answer("tnl_rasterizer", &[0x40]);
        c.answer("activate", &[0]).answer("screen_count", &[0]);
        let mut l = FakeLists::default();
        initialize(&mut c, &mut l);
        assert_eq!(l.0, ["shutdown", "clear"]);
    }
}
