//! The Graphics Engine's start-up (Graphics Engine.cpp's `GEInitialize` and `GEShutdown`): the shutdown hook, the
//! built-in fonts, and the T&L rasterizer added when it activates and finds a screen (the original's `PIMIsValid`:
//! activate, count the screens, deactivate). [`GeStart`] is what the start-up calls; the game's is [`GameStart`].

use crate::ge::rastobj::{list, RasterizerRecord};

/// The start-up's calls: the platform's fonts, the T&L rasterizer and the engine's lists.
pub trait GeStart {
    /// `PlatFontRegisterBuiltIn()`: whether the fonts built into the program registered.
    fn fonts_register_builtin(&mut self) -> bool;
    /// The built-in fonts did not register: stops the game.
    fn fonts_missing(&mut self);
    /// The T&L rasterizer (made once, kept for the program).
    fn tnl_rasterizer(&mut self) -> &'static RasterizerRecord;
    /// `Activate()`: 0 when it activated.
    fn activate(&mut self, rasterizer: &RasterizerRecord) -> i32;
    /// `GetScreenCount()`.
    fn screen_count(&mut self, rasterizer: &RasterizerRecord) -> u32;
    /// `Deactivate()`.
    fn deactivate(&mut self, rasterizer: &RasterizerRecord);
    /// Registers the engine's shutdown.
    fn register_shutdown(&mut self, function: unsafe extern "C" fn(bool));
    /// Forgets the rasterizers ([`list::clear`]).
    fn clear_rasterizers(&mut self);
    /// Adds a rasterizer ([`list::add`]).
    fn add_rasterizer(&mut self, rasterizer: &'static RasterizerRecord);
}

/// The game's start-up: the platform's fonts, the rasterizer's Rust objects, ee_base's shutdown list.
#[cfg(not(test))]
pub struct GameStart;

/// The T&L rasterizer's record (its address is the rasterizer's name in the engine's list and `gRasterizer`).
#[cfg(not(test))]
static TNL: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

/// The rasterizer at `rasterizer`: the T&L one, the only one the start-up makes; None for any other address (and
/// before the start-up made it).
#[cfg(not(test))]
pub fn game_rasterizer(rasterizer: usize) -> Option<&'static RasterizerRecord> {
    // SAFETY: the record `tnl_rasterizer` leaked for the program
    TNL.get().filter(|&&made| made == rasterizer).map(|&made| unsafe { &*(made as *const RasterizerRecord) })
}

#[cfg(not(test))]
impl GeStart for GameStart {
    fn fonts_register_builtin(&mut self) -> bool {
        ee_base::plat_ui::font::PlatFontRegisterBuiltIn() != 0
    }

    fn fonts_missing(&mut self) {
        ee_base::error::verify(
            "Graphics Engine.cpp",
            0,
            "PlatFontRegisterBuiltIn() (the fonts built into the program: PlatFontData.c)",
        );
    }

    fn tnl_rasterizer(&mut self) -> &'static RasterizerRecord {
        use crate::ge::rastobj::{EeGeRasterizer, GameRasterizerHost};
        let record = *TNL.get_or_init(|| {
            let mut name = ee_base::ustring::EeUStringObj::from_str_bytes("Direct3D Hardware TnL");
            let record =
                Box::leak(Box::new(RasterizerRecord { rust: core::ptr::null_mut(), dx7: core::ptr::null_mut() }));
            let owner = core::ptr::from_mut(record);
            record.rust = Box::into_raw(EeGeRasterizer::new(
                &GameRasterizerHost,
                owner as usize,
                core::ptr::from_ref(&name) as usize,
            ));
            // SAFETY: the record just made, its Rust rasterizer live; the rasterizer copied the name (`str_new_copy`)
            unsafe {
                record.dx7 = crate::ge::game_hosts::new_dx7_rasterizer(owner.cast(), record.rust, true);
                name.free();
            }
            owner as usize
        });
        game_rasterizer(record).expect("the T&L rasterizer's record")
    }

    fn activate(&mut self, rasterizer: &RasterizerRecord) -> i32 {
        // SAFETY: the record's live Rust rasterizer, not borrowed elsewhere during the start-up
        unsafe { (*rasterizer.rust).activate() as i32 }
    }

    fn screen_count(&mut self, rasterizer: &RasterizerRecord) -> u32 {
        // SAFETY: as above
        unsafe { (*rasterizer.rust).screen_count() as u32 }
    }

    fn deactivate(&mut self, rasterizer: &RasterizerRecord) {
        // SAFETY: the record's live plug-in
        unsafe { (*rasterizer.dx7).deactivate() };
    }

    fn register_shutdown(&mut self, function: unsafe extern "C" fn(bool)) {
        ee_base::util::system::ee_util_register_shutdown(function);
    }

    fn clear_rasterizers(&mut self) {
        list::clear();
    }

    fn add_rasterizer(&mut self, rasterizer: &'static RasterizerRecord) {
        list::add(core::ptr::from_ref(rasterizer) as usize);
    }
}

/// `GEShutdown`: forgets the rasterizers.
unsafe extern "C" fn shutdown(_forced: bool) {
    list::clear();
}

/// `GEInitialize`: always 0 (`kErrorOK`). A built-in font that does not register stops the game (ESVerify): its
/// fonts would fall back to another face, or with none have no platform font and a height of 0.
pub fn initialize<S: GeStart>(start: &mut S) -> i32 {
    start.register_shutdown(shutdown);
    if !start.fonts_register_builtin() {
        start.fonts_missing();
    }
    start.clear_rasterizers();
    let rasterizer = start.tnl_rasterizer();
    let valid = start.activate(rasterizer) == 0 && start.screen_count(rasterizer) > 0;
    start.deactivate(rasterizer);
    if valid {
        start.add_rasterizer(rasterizer);
    }
    0
}

/// `GEInitialize(directory, instance)` (neither is read: the instance went to GEScreen::sInstance, which nothing read).
#[cfg(not(test))]
pub fn initialize_game() -> i32 {
    initialize(&mut GameStart)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A start-up that answers from its fields and logs its calls, checking each gets the T&L record.
    struct FakeStart {
        fonts: bool,
        activate: i32,
        screens: u32,
        tnl: &'static RasterizerRecord,
        calls: Vec<&'static str>,
    }

    impl FakeStart {
        fn new(fonts: bool, activate: i32, screens: u32) -> Self {
            let tnl = Box::leak(Box::new(RasterizerRecord { rust: core::ptr::null_mut(), dx7: core::ptr::null_mut() }));
            Self { fonts, activate, screens, tnl, calls: Vec::new() }
        }

        fn on_tnl(&mut self, rasterizer: &RasterizerRecord, call: &'static str) {
            assert!(core::ptr::eq(rasterizer, self.tnl));
            self.calls.push(call);
        }
    }

    impl GeStart for FakeStart {
        fn fonts_register_builtin(&mut self) -> bool {
            self.calls.push("fonts_register_builtin");
            self.fonts
        }
        fn fonts_missing(&mut self) {
            self.calls.push("fonts_missing");
        }
        fn tnl_rasterizer(&mut self) -> &'static RasterizerRecord {
            self.calls.push("tnl_rasterizer");
            self.tnl
        }
        fn activate(&mut self, rasterizer: &RasterizerRecord) -> i32 {
            self.on_tnl(rasterizer, "activate");
            self.activate
        }
        fn screen_count(&mut self, rasterizer: &RasterizerRecord) -> u32 {
            self.on_tnl(rasterizer, "screen_count");
            self.screens
        }
        fn deactivate(&mut self, rasterizer: &RasterizerRecord) {
            self.on_tnl(rasterizer, "deactivate");
        }
        fn register_shutdown(&mut self, _function: unsafe extern "C" fn(bool)) {
            self.calls.push("shutdown");
        }
        fn clear_rasterizers(&mut self) {
            self.calls.push("clear");
        }
        fn add_rasterizer(&mut self, rasterizer: &'static RasterizerRecord) {
            self.on_tnl(rasterizer, "add");
        }
    }

    #[test]
    fn a_rasterizer_with_a_screen_is_added() {
        let mut s = FakeStart::new(true, 0, 1);
        assert_eq!(initialize(&mut s), 0);
        assert_eq!(
            s.calls,
            [
                "shutdown",
                "fonts_register_builtin",
                "clear",
                "tnl_rasterizer",
                "activate",
                "screen_count",
                "deactivate",
                "add"
            ]
        );
    }

    #[test]
    fn a_failed_activation_counts_no_screens_and_adds_nothing() {
        let mut s = FakeStart::new(false, 9, 1);
        initialize(&mut s);
        assert_eq!(
            s.calls,
            [
                "shutdown",
                "fonts_register_builtin",
                "fonts_missing",
                "clear",
                "tnl_rasterizer",
                "activate",
                "deactivate"
            ]
        );
        let mut s = FakeStart::new(true, 0, 0);
        initialize(&mut s);
        assert!(!s.calls.contains(&"add"));
        assert!(s.calls.contains(&"screen_count"));
    }
}
