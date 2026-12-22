//! The POSIX entry point's own work (was Empire Earth.cpp's `main`, EEDataPresent, EEReportMissingData and
//! EESmokeTest): EE-SIM's argument test, the game's command line from the arguments, the data root's check and
//! entry, and `--smoke-test` (CI: the window system, a window, the renderer's wgpu device and 30 presented frames
//! read back, then whether the data root holds the game's data), and the POSIX entry point itself ([`run`]).

use std::ffi::CString;

/// The data root's text and whether it holds the game's data (a `Data\Db` folder).
fn data_present() -> (bool, String) {
    let Ok(root) = sys::data_root() else {
        return (false, String::new());
    };
    let root = String::from_utf8_lossy(&root).into_owned();
    let present = sys::is_directory(format!("{root}Data\\Db").as_bytes());
    (present, root)
}

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {

    // the platform's (ee_base) and the renderer's (ee_render gx ffi.rs) C entry points
    pub(crate) use ee_base::plat_core::path::{data_root, enter_data_root};
    pub(crate) use ee_base::plat_core::time::sleep;
    pub(crate) use ee_base::plat_sys::game_file::is_directory;
    pub(crate) use ee_base::plat_winit::{
        poll_event, set_app_name, start_window_system, stop_window_system, GameWindow, WindowOptions,
    };
}

/// The tests' platform: no data root, no messages.
#[cfg(test)]
#[allow(non_snake_case)]
mod sys {
    pub fn is_directory(_: &[u8]) -> bool {
        false
    }
    pub fn data_root() -> std::io::Result<Vec<u8>> {
        Err(std::io::ErrorKind::NotFound.into())
    }
    pub fn enter_data_root() -> std::io::Result<()> {
        Err(std::io::ErrorKind::NotFound.into())
    }
}

/// The message box's error text when the data root has no game data.
pub fn missing_data_text(root: &str) -> String {
    format!(
        "Empire Earth: The Art of Conquest: game data not found in {} (no Data\\Db folder there).\nCopy the installed \
         game (its Data and Users folders) there, or point EE_DATA_ROOT at a copy of it: see README.md, 'Linux and \
         macOS'.",
        if root.is_empty() { "the data root" } else { root }
    )
}

fn message(text: &str, sim_world: &mut ee_sim::World) {
    let title = c"Empire Earth";
    let text = CString::new(text.replace('\0', "")).unwrap_or_default();
    super::message_show(title, &text, 0x10, sim_world);
}

/// EE-SIM's arguments: the count to skip before EESimMain's (1 for `--sim`, 0 for an executable named `ee-sim*`),
/// or -1 for the game.
pub fn sim_skip(args: &[&[u8]]) -> i32 {
    let name = args.first().copied().unwrap_or(b"");
    let name = name.rsplit(|b| *b == b'/').next().unwrap_or(name);
    let sim_flag = args.len() > 1 && args[1] == b"--sim";
    if sim_flag {
        1
    } else if name.starts_with(b"ee-sim") {
        0
    } else {
        -1
    }
}

/// What the arguments ask: the smoke test, or the game with the command line WinMain would get (the arguments after
/// the program's name, joined by spaces).
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    SmokeTest,
    Game(Vec<u8>),
}

pub fn start_of(args: &[&[u8]]) -> Start {
    let mut line = Vec::new();
    for (i, a) in args.iter().enumerate().skip(1) {
        if *a == b"--smoke-test" {
            return Start::SmokeTest;
        }
        if i > 1 {
            line.push(b' ');
        }
        line.extend_from_slice(a);
    }
    Start::Game(line)
}

/// The POSIX `main`'s start after EE-SIM's turn: `Ok(command_line)` to run the game (`entry::run`), else `Err(code)`
/// (the smoke test's exit code, 3 for no game data, 1 when the data root cannot be entered).
pub fn posix_start(
    args: &[String],
    graphics: &ee_render::renderer::system::Graphics,
    sim_world: &mut ee_sim::World,
) -> Result<String, i32> {
    let byte_args: Vec<&[u8]> = args.iter().map(String::as_bytes).collect();
    let line = match start_of(&byte_args) {
        Start::SmokeTest => return Err(smoke_test(graphics)),
        Start::Game(line) => line,
    };
    let (present, root) = data_present();
    if !present {
        message(&missing_data_text(&root), sim_world);
        return Err(3);
    }
    if sys::enter_data_root().is_err() {
        message("The game's data directory could not be entered (EE_DATA_ROOT).", sim_world);
        return Err(1);
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

/// The POSIX entry point (was Empire Earth.cpp's `main`): EE-SIM's run (`ee-aoc --sim ...`, or an executable named
/// `ee-sim*`), else the game; the arguments' test, the command line, the data root's check and entry, and
/// `--smoke-test`.
#[cfg(unix)]
pub fn run(owner: &'static crate::sim_world::WorldCell, args: &[String]) -> i32 {
    let byte_args: Vec<&[u8]> = args.iter().map(String::as_bytes).collect();
    let skip = sim_skip(&byte_args);
    let mut game_args = args;
    if skip >= 0 {
        let result = crate::sim_driver::ffi::sim_main(owner, &args[skip as usize..]);
        if result != -1 {
            return result;
        }
        game_args = &args[..1.min(args.len())]; // the simulation's own options are not the game's command line
    }
    let line = match owner.command(|sim_world| posix_start(game_args, &owner.graphics(), sim_world)) {
        Ok(line) => line,
        Err(code) => return code,
    };
    let result = super::entry::run(owner, &line);
    if ee_base::plat_core::sim::SIM_MODE.get() != 0 {
        crate::sim_driver::ffi::ee_sim_driver_game_ended(result); // (does not return)
    }
    result
}

#[cfg(not(test))]
fn smoke_test(graphics: &ee_render::renderer::system::Graphics) -> i32 {
    use ee_render::dx7::api::{Gx, IRect, PixelFormat, SurfaceDesc};
    use ee_render::dx7::gx::SystemGx;
    use ee_render::gx::abi::*;
    use sys as plat;

    const GXSCAPS_OFFSCREENPLAIN: u32 = 0x40;
    const GXSCL_NORMAL: u32 = 0x08;
    let (present, root) = data_present();
    plat::set_app_name("Empire Earth Expansion", 0);
    plat::start_window_system();
    let title = "Empire Earth: The Art of Conquest (smoke test)";
    let window = match plat::GameWindow::create(title, None, (640, 480), plat::WindowOptions::default()) {
        Ok(window) => window,
        Err(error) => {
            eprintln!("smoke test: no window: {error}");
            return 2;
        }
    };
    // the whole test holds the graphics system: nothing below locks it again
    let failed = match graphics.with_gx(|gx| -> Result<bool, i32> {
        let Ok(dd) = gx.create_display() else {
            eprintln!("smoke test: no wgpu device (no GPU adapter)");
            return Err(2);
        };
        let _ = gx.set_cooperative_level(dd, Some(window), GXSCL_NORMAL);
        let format = GxPixelFormat::rgb(32, 0xff_0000, 0xff00, 0xff);
        let surface = |gx: &mut SystemGx<'_>, caps: u32, width: u32, height: u32| {
            let desc = SurfaceDesc {
                dwFlags: GXSD_CAPS | GXSD_WIDTH | GXSD_HEIGHT | GXSD_PIXELFORMAT,
                dwWidth: width,
                dwHeight: height,
                format: PixelFormat {
                    dwFlags: format.dwFlags as u32,
                    dwFourCC: 0,
                    dwRGBBitCount: format.dwRGBBitCount as u32,
                    dwRBitMask: format.dwRBitMask as u32,
                    dwGBitMask: format.dwGBitMask as u32,
                    dwBBitMask: format.dwBBitMask as u32,
                    dwRGBAlphaBitMask: format.dwRGBAlphaBitMask as u32,
                },
                ddsCaps: caps,
                ..SurfaceDesc::default()
            };
            gx.create_surface(dd, &desc).ok().flatten()
        };
        let (Some(primary), Some(back)) = (
            surface(gx, GXSCAPS_PRIMARYSURFACE, 0, 0),
            surface(gx, GXSCAPS_OFFSCREENPLAIN | GXSCAPS_3DDEVICE, 640, 480),
        ) else {
            eprintln!("smoke test: FAIL surfaces");
            return Err(1);
        };
        let mut failed = false;
        let all = IRect { left: 0, top: 0, right: 640, bottom: 480 };
        for frame in 0..30u32 {
            let fill = 0x0010_2030u32.wrapping_mul(frame % 8);
            let _ = gx.fill_surface(back, None, fill);
            match gx.lock_surface(back) {
                Ok(locked) => {
                    let offset = 10 * locked.pitch as usize + 40;
                    let pixel = gx.with_surface_bytes(back, |bytes| {
                        Some(u32::from_le_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?))
                    });
                    let _ = gx.unlock_surface(back);
                    failed |= pixel.is_none_or(|pixel| pixel & 0xff_ffff != fill & 0xff_ffff);
                }
                Err(_) => failed = true,
            }
            let _ = gx.copy_surface(primary, all, back, all, 0); // presents into the window
            while plat::poll_event().is_some() {}
            plat::sleep(16);
        }
        gx.release_surface(back);
        gx.release_surface(primary);
        gx.release_display(dd);
        Ok(failed)
    }) {
        Ok(failed) => failed,
        Err(code) => return code,
    };
    window.destroy();
    println!(
        "smoke test: window, wgpu device, 30 frames presented and read back{}",
        if failed { ": FAIL" } else { "" }
    );
    if present {
        println!("smoke test: the game's data is in {root}");
    } else {
        println!(
            "smoke test: game data not found in {} (EE_DATA_ROOT; README.md 'Linux and macOS')",
            if root.is_empty() { "the data root" } else { &root }
        );
    }
    plat::stop_window_system();
    i32::from(failed)
}

/// EEMenuWidth: the menus' width at the window's size: the window's when it is at most 768 high, else the width of the
/// window's shape at 768 high (rounded, even), at least the original's 1024 (a 5:4 screen: 1024x768).
pub fn ee_gamecpp_menu_width(width: u32, height: u32) -> u32 {
    if height <= 768 || height == 0 {
        return width;
    }
    let w = (width.wrapping_mul(768).wrapping_add(height / 2) / height) & !1;
    w.max(1024)
}

/// EEMenuWidth (was Empire Earth.cpp's): the menus' width at the game window's size (the C++ callers call
/// [`ee_gamecpp_menu_width`] with the window's size).
pub fn menu_width() -> u32 {
    let s = super::records::settings_snapshot();
    ee_gamecpp_menu_width(s.mGameWindowWidth, s.mGameWindowHeight)
}

/// EEMenuHeight (likewise): the menus' height, the game window's up to 768 (the menus' controls are laid out for
/// 1024x768; they keep its height and take the window's aspect ratio).
/// cbindgen:ignore
#[cfg_attr(windows, expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(windows, export_name = "?EEMenuHeight@@YAKXZ")]
#[cfg_attr(not(windows), expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(not(windows), export_name = "_Z12EEMenuHeightv")]
pub fn menu_height() -> u32 {
    super::records::with_settings(|s| s.mGameWindowHeight).min(768)
}

#[cfg(test)]
fn smoke_test(_: &ee_render::renderer::system::Graphics) -> i32 {
    9
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_width() {
        assert_eq!(ee_gamecpp_menu_width(1024, 768), 1024);
        assert_eq!(ee_gamecpp_menu_width(1920, 1080), 1364); // 1365.8 truncated, even
        assert_eq!(ee_gamecpp_menu_width(1280, 1024), 1024); // 960 -> at least 1024
        assert_eq!(ee_gamecpp_menu_width(800, 0), 800);
    }

    #[test]
    fn sim_skip_is_the_flag_or_the_name() {
        assert_eq!(sim_skip(&[b"./ee-aoc", b"--sim", b"--seed"]), 1);
        assert_eq!(sim_skip(&[b"/opt/x/ee-sim", b"--seed"]), 0);
        assert_eq!(sim_skip(&[b"ee-sim-asan"]), 0);
        assert_eq!(sim_skip(&[b"/bin/ee-aoc", b"-x"]), -1);
        assert_eq!(sim_skip(&[]), -1);
    }

    #[test]
    fn the_command_line_joins_the_arguments() {
        assert_eq!(start_of(&[b"ee-aoc"]), Start::Game(Vec::new()));
        assert_eq!(start_of(&[b"ee-aoc", b"/a", b"b c"]), Start::Game(b"/a b c".to_vec()));
        assert_eq!(start_of(&[b"ee-aoc", b"/a", b"--smoke-test"]), Start::SmokeTest);
    }

    #[test]
    fn the_missing_data_text_names_the_root() {
        assert!(
            missing_data_text("/x/").starts_with("Empire Earth: The Art of Conquest: game data not found in /x/ (no")
        );
        assert!(
            missing_data_text("").contains("found in the data root (no Data\\Db folder there).\nCopy the installed")
        );
    }

    #[test]
    fn the_smoke_test_and_no_data() {
        let sim_world = &mut ee_sim::World::new();
        let args = ["ee-aoc".to_owned(), "--smoke-test".to_owned()];
        assert_eq!(posix_start(&args, &crate::graphics_owner::start(), sim_world), Err(9));
        assert_eq!(sim_skip(&[b"ee-aoc", b"--smoke-test"]), -1);
    }
}
