//! The forms' pictures and fonts.

use super::*;

/// How much brighter a medallion is while the pointer is over it.
pub(crate) const MEDALLION_HOVER_LIGHT: f32 = 1.5;

/// Builds a single-image [`ButtonSkin`] from a 256 x 256 icon sheet row (`0..128` normal, `128..256` pressed). The
/// medallions have no label and their sheets no focused frame, so the label's focus colour, the other menus' hover
/// highlight, would show nothing: the normal frame lit ([`MEDALLION_HOVER_LIGHT`]) is their hover frame.
fn icon_button_skin(sheet: &Rgba, row_y: u32) -> ButtonSkin {
    let normal_img = sheet.cut(0..128, row_y..row_y + 128);
    let pressed_img = sheet.cut(128..256, row_y..row_y + 128);
    let lit_img = normal_img.brightened(MEDALLION_HOVER_LIGHT);
    let whole = |img: &Rgba| ee_iced::skin::Slices::cut(img, 0..img.logical_width(), 0..img.logical_height());
    ButtonSkin {
        normal: whole(&normal_img),
        pressed: whole(&pressed_img),
        hovered: Some(whole(&lit_img)),
        font: theme::sans(iced_core::font::Weight::Normal),
        text_size: 14.0,
        text_color: Color::WHITE,
        focus_color: theme::BUTTON_FOCUS_COLOR,
    }
}

/// Textures for the Civilization Builder and its sub-dialogs.
#[derive(Clone)]
pub struct Assets {
    pub(super) background: iced_core::image::Handle,
    pub(super) load_skin: ButtonSkin,
    pub(super) save_skin: ButtonSkin,
    pub(super) accept_skin: ButtonSkin,
    pub(super) exit_skin: ButtonSkin,
    pub(super) panel: PanelSkin,
    pub(super) scroll_up: iced_core::image::Handle,
    pub(super) scroll_down: iced_core::image::Handle,
    pub(super) scroll_thumb: iced_core::image::Handle,
    /// The controls' fonts (their `dbuicontrols` records).
    pub(super) fonts: ScreenFonts,
}

impl Assets {
    /// The pictures the overlay uploads before the screen's first frame (the full-screen background: iced_wgpu
    /// would upload it on a worker and draw nothing in its place for a few frames), and the medallions' hover
    /// frames (so that a medallion does not blink out the first time the pointer comes over it).
    pub fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        let lit = [&self.load_skin, &self.save_skin, &self.accept_skin, &self.exit_skin]
            .into_iter()
            .filter_map(|skin| skin.hovered.as_ref().map(|frame| frame.middle.clone()));
        std::iter::once(self.background.clone()).chain(lit).collect()
    }

    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        let make_sheet = |top_rgb: [u8; 3], bot_rgb: [u8; 3]| -> Rgba {
            let mut pixels = Vec::with_capacity(256 * 256 * 4);
            for y in 0..256u32 {
                for x in 0..256u32 {
                    let base = if y < 128 { top_rgb } else { bot_rgb };
                    let dim = if x >= 128 { 40u8 } else { 0u8 };
                    pixels.extend_from_slice(&[
                        base[0].saturating_sub(dim),
                        base[1].saturating_sub(dim),
                        base[2].saturating_sub(dim),
                        255,
                    ]);
                }
            }
            Rgba { width: 256, height: 256, pixels, scale: 1 }
        };
        let make_icon = |rgb: [u8; 3]| -> iced_core::image::Handle {
            let mut pixels = Vec::with_capacity(20 * 20 * 4);
            for _ in 0..400 {
                pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            Rgba { width: 20, height: 20, pixels, scale: 1 }.handle()
        };
        let sheet1 = make_sheet([160, 130, 70], [70, 140, 170]);
        let sheet2 = make_sheet([70, 170, 90], [170, 70, 70]);
        Assets {
            background: theme::synthetic_background(95),
            load_skin: icon_button_skin(&sheet1, 0),
            save_skin: icon_button_skin(&sheet1, 128),
            accept_skin: icon_button_skin(&sheet2, 0),
            exit_skin: icon_button_skin(&sheet2, 128),
            panel: theme::synthetic_panel_skin(),
            scroll_up: make_icon([150, 160, 170]),
            scroll_down: make_icon([140, 150, 160]),
            scroll_thumb: make_icon([180, 190, 200]),
            fonts: fonts(&UiDb::repo()).expect("the civilization builder's fonts"),
        }
    }

    pub fn load(db: &UiDb) -> Result<Assets, String> {
        let background = theme::tiled_background("civbuilder_back", 4, 3)?;
        let buttons_01 = theme::texture("civ buttons_01")?;
        let buttons_02 = theme::texture("civ buttons_02")?;
        let panel = theme::load_panel_skin()?;
        let controls = theme::texture(&theme::active_theme().ui_controls_texture)?;
        let cell = |x0: u32, x1: u32, y0: u32, y1: u32| controls.cut(x0..x1, y0..y1).handle();
        Ok(Assets {
            background,
            load_skin: icon_button_skin(&buttons_01, 0),
            save_skin: icon_button_skin(&buttons_01, 128),
            accept_skin: icon_button_skin(&buttons_02, 0),
            exit_skin: icon_button_skin(&buttons_02, 128),
            panel,
            // Atlas cells for SbUpNormal, SbDownNormal and DragBar.
            scroll_up: cell(40, 60, 20, 40),
            scroll_down: cell(100, 120, 20, 40),
            scroll_thumb: cell(80, 100, 40, 60),
            fonts: fonts(db)?,
        })
    }
}

/// The controls that draw text the toolkit's way (`dbuicontrols`): form 7's title, new-civilization button, column
/// headers, bonus lists and point totals; the name dialog's (form 15) title; the save dialog's (16) title, file list,
/// buttons and name label; the load dialog's (17) title and file list.
const MAIN_TEXT_CONTROLS: [u32; 12] = [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 13, 14];

const NAME_TEXT_CONTROLS: [u32; 3] = [0, 2, 3];

const SAVE_TEXT_CONTROLS: [u32; 6] = [0, 1, 2, 3, 4, 6];

const LOAD_TEXT_CONTROLS: [u32; 5] = [0, 1, 2, 3, 4];

/// The bonus lists' form indexes, keys of `dbuicontrols` like the other controls' (`kDbControlCBListBox`).
pub(super) const INDEX_AVAILABLE_LIST: u32 = 7;

pub(super) const INDEX_PURCHASED_LIST: u32 = 8;

/// A file dialog's file list's form index.
pub(super) const INDEX_FILE_LIST: u32 = 1;

/// The fonts of the four forms' text controls, from their `dbuicontrols` records.
pub(super) fn fonts(db: &UiDb) -> Result<ScreenFonts, String> {
    db.screen_fonts(&[
        (ScreenId::CivBuilder, &MAIN_TEXT_CONTROLS),
        (ScreenId::CivName, &NAME_TEXT_CONTROLS),
        (ScreenId::CivSave, &SAVE_TEXT_CONTROLS),
        (ScreenId::CivLoad, &LOAD_TEXT_CONTROLS),
    ])
}
