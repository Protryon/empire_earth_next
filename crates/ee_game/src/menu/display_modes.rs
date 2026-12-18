//! Read a screen's modes in one pass over the display list. Device IDs can differ
//! from their positions in that list.
use crate::gamecpp::utilities::DisplayRasterizer;
use crate::menu::settings::EeScreensVideoMode;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimULongOut};

#[cfg(not(test))]
pub(crate) fn modes(rasterizer: u32, screen: u32) -> Vec<EeScreensVideoMode> {
    crate::gamecpp::utilities::display_list(|devices| listed_modes(devices, rasterizer, screen))
}

fn listed_modes(devices: &[DisplayRasterizer], rasterizer: u32, screen: u32) -> Vec<EeScreensVideoMode> {
    let Some(screen) =
        devices.iter().filter(|d| d.index == rasterizer).flat_map(|device| &device.screens).find(|s| s.index == screen)
    else {
        return Vec::new();
    };
    screen
        .modes
        .iter()
        .map(|m| EeScreensVideoMode {
            width: m.mode.width,
            height: m.mode.height,
            refresh_rate: m.mode.refresh_rate,
            bit_count: m.mode.bit_count,
        })
        .collect()
}

#[cfg(not(test))]
pub(crate) fn current_mode(screen: u32) -> EeScreensVideoMode {
    from_current(crate::gamecpp::app_direct_ops::screen_mode(screen, None))
}

fn from_current(mode: ee_render::dx7::screen::VideoMode) -> EeScreensVideoMode {
    EeScreensVideoMode {
        width: mode.mWidth,
        height: mode.mHeight,
        refresh_rate: mode.mRefreshRate,
        bit_count: mode.mBitCount,
    }
}

/// `GXGameSize(percent, windowed)` -> (width, height).
pub(crate) fn game_size<C: Cpp + ?Sized>(c: &mut C, percent: u32, windowed: bool) -> (u32, u32) {
    let (mut w, mut h): (u32, u32) = (0, 0);
    c.disp_game_size(percent as u32, windowed, EeScreensShimULongOut::of(&mut w), EeScreensShimULongOut::of(&mut h));
    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_host::game_cpp::Fake;

    #[test]
    fn the_first_matching_screen_gives_the_modes() {
        use crate::gamecpp::utilities::{DisplayMode, DisplayScreen, EeGamecppVideoMode};
        let screen = |width| DisplayScreen {
            name: vec![],
            index: 3,
            modes: [width, 1024]
                .into_iter()
                .map(|width| DisplayMode {
                    name: vec![],
                    index: 0,
                    mode: EeGamecppVideoMode {
                        width,
                        height: 768,
                        bit_count: 32,
                        refresh_rate: 60,
                        ..Default::default()
                    },
                })
                .collect(),
        };
        let devices = [DisplayRasterizer { name: vec![], index: 1, screens: vec![screen(800), screen(900)] }];
        let modes = listed_modes(&devices, 1, 3);
        assert_eq!(modes.len(), 2);
        assert_eq!(modes[0].width, 800);
        assert_eq!(modes[1], EeScreensVideoMode { width: 1024, height: 768, bit_count: 32, refresh_rate: 60 });
        assert!(listed_modes(&devices, 0, 3).is_empty());
        assert!(listed_modes(&devices, 1, 0).is_empty());
    }

    #[test]
    fn the_current_mode_and_the_game_size() {
        let m = from_current(ee_render::dx7::screen::VideoMode { mWidth: 1280, mBitCount: 32, ..Default::default() });
        assert_eq!((m.width, m.bit_count), (1280, 32));
        let mut fake = Fake::default();
        fake.out("disp_game_size", 640).out("disp_game_size", 480);
        assert_eq!(game_size(&mut fake, 50, true), (640, 480));
    }
}
