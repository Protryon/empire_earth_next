//! The display's modes as the settings list them.
use crate::menu::settings::EeScreensVideoMode;
use ee_render::renderer::settings::VideoMode;

/// The modes of the only renderer (`rasterizer` 0) on the only display (`screen` 0).
#[cfg(not(test))]
pub(crate) fn modes(rasterizer: u32, screen: u32) -> Vec<EeScreensVideoMode> {
    if (rasterizer, screen) != (0, 0) {
        return Vec::new();
    }
    let display = ee_render::renderer::modes::display_info();
    listed_modes(ee_render::renderer::settings::video_modes(&display))
}

/// The modes of at least 640 x 480, a repeated one once.
fn listed_modes(mut modes: Vec<VideoMode>) -> Vec<EeScreensVideoMode> {
    modes.retain(|mode| mode.width >= 640 && mode.height >= 480);
    modes.dedup_by_key(|mode| (mode.size(), mode.bit_count));
    modes.into_iter().map(from_mode).collect()
}

/// The current mode.
#[cfg(not(test))]
pub(crate) fn current_mode(_screen: u32) -> EeScreensVideoMode {
    let ui = crate::ui_runtime::ui_objects::ui();
    let mode = ui.and_then(|ui| ui.owner.graphics().settings().with_screen(|screen| screen.mode));
    from_mode(mode.unwrap_or_default())
}

fn from_mode(mode: VideoMode) -> EeScreensVideoMode {
    let VideoMode { width, height, refresh_rate, bit_count } = mode;
    EeScreensVideoMode { width, height, refresh_rate, bit_count }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modes_under_640_by_480_and_repeats_are_left_out() {
        let mode = |width, height, bit_count| VideoMode { width, height, refresh_rate: 60, bit_count };
        let modes = listed_modes(vec![
            mode(320, 240, 16),
            mode(640, 480, 16),
            mode(800, 600, 16),
            mode(800, 600, 16),
            mode(800, 400, 32),
            mode(800, 600, 32),
        ]);
        let sizes: Vec<_> = modes.iter().map(|m| (m.width, m.height, m.bit_count, m.refresh_rate)).collect();
        assert_eq!(sizes, [(640, 480, 16, 60), (800, 600, 16, 60), (800, 600, 32, 60)]);
    }

    #[test]
    fn the_current_mode() {
        let m = from_mode(VideoMode { width: 1280, bit_count: 32, ..Default::default() });
        assert_eq!((m.width, m.bit_count), (1280, 32));
    }
}
