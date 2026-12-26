//! Pure safe Rust iced skin assets and widgets matching Empire Earth's lobby look.
//!
//! All skin borders, palette colors, and screen/dialog geometry live directly in [`super::layout::LobbyLayout`]
//! (100% safe Rust — no runtime `.cfg` file parsing).

mod assets;
mod buttons;
mod check;
mod combo;
mod frames;
mod panels;

use std::path::Path;
#[cfg(not(target_os = "unknown"))]
use std::path::PathBuf;

use ee_iced::{Element, ProbeWrap, Rgba, UiRenderer};
use iced_core::layout::{self, Layout};
use iced_core::widget::tree::{self, Tree};
use iced_core::widget::Widget;
use iced_core::{
    alignment, image, mouse, renderer, text, Background, Border, Color, Event, Font, Length, Pixels, Point, Rectangle,
    Shell, Size,
};
use iced_widget::{container, Stack};

use super::fonts::LobbyFont;
use super::layout::LobbyLayout;
use crate::iced_ui::theme;
use crate::iced_ui::toolkit_text::FontCache;

pub use assets::LobbySkinAssets;
use buttons::ButtonState;
pub use buttons::{LobbyButton, LobbySpriteButton};
pub use check::LobbyCheck;
pub use combo::LobbyCombo;
pub use frames::{LobbyButtonFrames, LobbyCheckFrames, LobbyNineSlice, LobbySimpleFrames};
pub use panels::{EtchedFrame3D, EtchedSeparator, LobbyClippedImage, LobbyTiledBg, NineSlicePanel, SunkenFrame3D};

/// The lobby's standard palette (`_LobbySkin.cfg`).
pub const TEXT_NORMAL: Color = Color::WHITE;
pub const TEXT_ACTIVE: Color = Color::from_rgb8(0xFF, 0xE9, 0xA0);
pub const TEXT_DISABLED: Color = Color::from_rgb8(0x99, 0x99, 0x99);
pub const HILIGHT_BG: Color = Color::from_rgb8(0x31, 0x6A, 0xC5);
pub const BORDER_FACE: Color = Color::from_rgb8(0x4F, 0x47, 0x4B);
pub const BORDER_LIGHT: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);
pub const BORDER_SHADOW: Color = Color::from_rgb8(0xAC, 0xA8, 0x99);
pub const BORDER_DARK: Color = Color::from_rgb8(0x71, 0x6F, 0x64);
pub const TRANSLUCENT_BG: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.50);

/// Places `content` at exact native pixel rectangle `[x0, y0, x1, y1]`.
pub fn place_native<'a, M: 'a, R: UiRenderer + 'a>(
    rect: [f32; 4],
    content: impl Into<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    let w = (rect[2] - rect[0]).max(0.0);
    let h = (rect[3] - rect[1]).max(0.0);
    theme::place(content, rect[0], rect[1], Length::Fixed(w), Length::Fixed(h))
}

/// Places `content` at a `1024x768` design rectangle `[x0, y0, x1, y1]` scaled to `size`.
pub fn place_design<'a, M: 'a, R: UiRenderer + 'a>(
    rect: [f32; 4],
    size: Size,
    content: impl Into<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    let r = theme::scale_rect(rect, size);
    theme::place(content, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height))
}

/// Places `content` from a `1024x768` rectangle inside `root.tab_bg` (`[9, 104, 1015, 687]`)
/// mapped proportionally into the live native-pixel `tab_bg` region for `size`.
pub fn place_in_tab_bg<'a, M: 'a, R: UiRenderer + 'a>(
    design_rect: [f32; 4],
    tab_bg_design: [f32; 4],
    size: Size,
    content: impl Into<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    let w = size.width.round();
    let h = size.height.round();
    let dw = w - theme::DESIGN.width;
    let dh = h - theme::DESIGN.height;
    let live_x0 = tab_bg_design[0];
    let live_y0 = tab_bg_design[1];
    let live_w = ((tab_bg_design[2] + dw) - live_x0).max(1.0);
    let live_h = ((tab_bg_design[3] + dh) - live_y0).max(1.0);
    let des_w = (tab_bg_design[2] - tab_bg_design[0]).max(1.0);
    let des_h = (tab_bg_design[3] - tab_bg_design[1]).max(1.0);
    let rx0 = live_x0 + ((design_rect[0] - tab_bg_design[0]) / des_w) * live_w;
    let ry0 = live_y0 + ((design_rect[1] - tab_bg_design[1]) / des_h) * live_h;
    let rx1 = live_x0 + ((design_rect[2] - tab_bg_design[0]) / des_w) * live_w;
    let ry1 = live_y0 + ((design_rect[3] - tab_bg_design[1]) / des_h) * live_h;
    place_native([rx0.round(), ry0.round(), rx1.round(), ry1.round()], content)
}

/// Renders the `InternetScreen` chrome: up to its 6 tab places (`Quick Play`, `Lobby`, `Game`, `Community`,
/// `Options`, `Help`), filled from the left; `disabled_tab` is drawn disabled.
#[allow(clippy::too_many_arguments)]
pub fn lobby_internet_chrome_tabs<'a, M: Clone + 'a, R: UiRenderer + 'a>(
    skin: &LobbySkinAssets,
    size: Size,
    tab_labels: &[&str],
    tab_probe_keys: &[Option<&'static str>],
    tab_on_press: &[Option<M>],
    active_tab: usize,
    disabled_tab: Option<usize>,
    logout_label: &str,
    logout_probe_key: &'static str,
    on_logout: Option<M>,
    content_layers: Vec<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    lobby_root_chrome_tabs_slice(
        skin,
        size,
        tab_labels,
        tab_probe_keys,
        tab_on_press,
        &skin.layout.internet.internet_tab_x,
        &skin.layout.internet.internet_tab_inactive_x,
        active_tab,
        disabled_tab,
        logout_label,
        logout_probe_key,
        on_logout,
        content_layers,
    )
}

/// LAN chrome with optional probe keys and click handlers for up to its five top tabs (the third, the game's, is
/// drawn disabled unless `game_tab_enabled`).
#[allow(clippy::too_many_arguments)]
pub fn lobby_root_chrome_tabs<'a, M: Clone + 'a, R: UiRenderer + 'a>(
    skin: &LobbySkinAssets,
    size: Size,
    tab_labels: &[&str],
    tab_probe_keys: &[Option<&'static str>],
    tab_on_press: &[Option<M>],
    active_tab: usize,
    game_tab_enabled: bool,
    logout_label: &str,
    logout_probe_key: &'static str,
    on_logout: Option<M>,
    content_layers: Vec<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    lobby_root_chrome_tabs_slice(
        skin,
        size,
        tab_labels,
        tab_probe_keys,
        tab_on_press,
        &skin.layout.root.top_tab_x,
        &skin.layout.root.top_tab_inactive_x,
        active_tab,
        (!game_tab_enabled).then_some(2),
        logout_label,
        logout_probe_key,
        on_logout,
        content_layers,
    )
}

#[allow(clippy::too_many_arguments)]
fn lobby_root_chrome_tabs_slice<'a, M: Clone + 'a, R: UiRenderer + 'a>(
    skin: &LobbySkinAssets,
    size: Size,
    tab_labels: &[&str],
    tab_probe_keys: &[Option<&'static str>],
    tab_on_press: &[Option<M>],
    top_tab_x: &[[f32; 2]],
    top_tab_inactive_x: &[[f32; 2]],
    active_tab: usize,
    disabled_tab: Option<usize>,
    logout_label: &str,
    logout_probe_key: &'static str,
    on_logout: Option<M>,
    content_layers: Vec<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    let w = size.width.round();
    let h = size.height.round();
    let dw = w - theme::DESIGN.width;
    let dh = h - theme::DESIGN.height;
    let root = &skin.layout.root;
    let border_face = skin.layout.skin.border_face;

    // Edge-anchored native-pixel geometry solved from `RootScreen.cfg` / `LanScreen.cfg`.
    let logo_rect = [root.game_logo[0] + dw, root.game_logo[1], root.game_logo[2] + dw, root.game_logo[3]];
    let bf_w = root.lower_banner_frame[2] - root.lower_banner_frame[0];
    let bf_h = root.lower_banner_frame[3] - root.lower_banner_frame[1];
    let banner_frame_x = ((w - bf_w) * 0.5).floor();
    let banner_frame_y = root.lower_banner_frame[1] + dh;
    let banner_frame_rect = [banner_frame_x, banner_frame_y, banner_frame_x + bf_w, banner_frame_y + bf_h];
    let banner_rect =
        [banner_frame_x + 1.0, banner_frame_y + 1.0, banner_frame_x + bf_w - 1.0, banner_frame_y + bf_h - 1.0];
    let divider_rect = [0.0, root.lower_divider[1] + dh, w, root.lower_divider[3] + dh];
    let sierra_rect = [root.sierra_logo[0], root.sierra_logo[1] + dh, root.sierra_logo[2], root.sierra_logo[3] + dh];
    let logout_rect =
        [root.back_button[0] + dw, root.back_button[1] + dh, root.back_button[2] + dw, root.back_button[3] + dh];
    let tab_frame_rect = [root.tab_frame[0], root.tab_frame[1], root.tab_frame[2] + dw, root.tab_frame[3] + dh];
    let [bl, bt, br, bb] = skin.layout.skin.tab_frame_borders.edges;
    let tab_face_rect = [
        tab_frame_rect[0] + bl as f32,
        tab_frame_rect[1] + bt as f32,
        tab_frame_rect[2] - br as f32,
        tab_frame_rect[3] - bb as f32,
    ];
    let tab_bg_rect = [root.tab_bg[0], root.tab_bg[1], root.tab_bg[2] + dw, root.tab_bg[3] + dh];

    let mut stack = Stack::new().width(Length::Fill).height(Length::Fill);

    // 1. Tiled parchment/marble background (exact 100x100 native-pixel stride)
    stack = stack.push(Element::from(LobbyTiledBg::new(skin.main_bg_tile.clone(), 100.0, 100.0)));

    // 2. Top-right Empire Earth AoC Logo (166x93)
    stack = stack.push(place_native(
        logo_rect,
        iced_widget::image(skin.game_logo.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .filter_method(image::FilterMethod::Nearest)
            .content_fit(iced_core::ContentFit::Fill),
    ));

    // 3. Inactive top tabs (drawn right-to-left BEFORE TabBorder so left tab's right edge overlaps right tab's left edge)
    let tab_font_px = 18.5;
    let tab_count = tab_labels.len();
    for idx in (0..tab_count).rev() {
        if idx == active_tab {
            continue;
        }
        let label = tab_labels[idx];
        let disabled = disabled_tab == Some(idx);
        let rect = [
            top_tab_inactive_x[idx][0],
            root.top_tab_inactive_y[0],
            top_tab_inactive_x[idx][1],
            root.top_tab_inactive_y[1],
        ];
        if let Some(key) = tab_probe_keys[idx] {
            let probe_rect = [rect[0] + 4.0, rect[1], rect[2] - 4.0, rect[3]];
            stack = stack.push(place_native(
                probe_rect,
                ProbeWrap::new(key, label, iced_widget::Space::new().width(Length::Fill).height(Length::Fill)),
            ));
        }
        let msg = if disabled { None } else { tab_on_press[idx].clone() };
        stack = stack.push(place_native(
            rect,
            LobbyButton::new(skin.tabs.clone(), label, tab_font_px, 1.0, 1.0).disabled(disabled).on_press_maybe(msg),
        ));
    }

    // 4. Tab body 2px `3DFace` backing + `bkg_fleet.jpg` (1:1 unstretched 1014x600 clipped to tab interior)
    stack = stack.push(place_native(
        tab_face_rect,
        container(iced_widget::Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(border_face)),
                ..Default::default()
            }),
    ));
    stack = stack.push(place_native(tab_bg_rect, LobbyClippedImage::new(skin.fleet_bg.clone(), 1014.0, 600.0)));

    // 5. Tab body outer 3px border (`TabBorder.png`)
    stack = stack.push(place_native(tab_frame_rect, NineSlicePanel::new(skin.tab_border.clone(), 1.0, 1.0)));

    // 6. Active top tab (drawn ON TOP of TabBorder)
    if active_tab < tab_count {
        let rect =
            [top_tab_x[active_tab][0], root.top_tab_active_y[0], top_tab_x[active_tab][1], root.top_tab_active_y[1]];
        if let Some(key) = tab_probe_keys[active_tab] {
            let probe_rect = [rect[0] + 4.0, rect[1], rect[2] - 4.0, rect[3]];
            stack = stack.push(place_native(
                probe_rect,
                ProbeWrap::new(
                    key,
                    tab_labels[active_tab],
                    iced_widget::Space::new().width(Length::Fill).height(Length::Fill),
                ),
            ));
        }
        stack = stack.push(place_native(
            rect,
            LobbyButton::new(skin.tabs.clone(), tab_labels[active_tab], tab_font_px, 1.0, 1.0)
                .active(true)
                .on_press_maybe(tab_on_press[active_tab].clone()),
        ));
    }

    // 7. Lower 3D etched separator
    stack = stack.push(place_native(divider_rect, EtchedSeparator));

    // 8. Sierra Logo (bottom-left, 81x21)
    stack = stack.push(place_native(
        sierra_rect,
        iced_widget::image(skin.sierra_logo.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .filter_method(image::FilterMethod::Nearest)
            .content_fit(iced_core::ContentFit::Fill),
    ));

    // 9. Lower Banner Frame (1px sunken bevel) + DefaultBanner.jpg (468x60)
    stack = stack.push(place_native(banner_frame_rect, SunkenFrame3D { thickness: 1.0, fill: Some(Color::BLACK) }));
    stack = stack.push(place_native(
        banner_rect,
        iced_widget::image(skin.default_banner.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .filter_method(image::FilterMethod::Nearest)
            .content_fit(iced_core::ContentFit::Fill),
    ));

    // 10. Logout button (bottom-right, 140x40, MenuButtons.png)
    let btn_font_px = 13.0;
    let logout_btn: Element<'a, M, R> = LobbyButton::new(skin.menu_button.clone(), logout_label, btn_font_px, 1.0, 1.0)
        .on_press_maybe(on_logout)
        .into();
    stack = stack.push(place_native(logout_rect, ProbeWrap::new(logout_probe_key, logout_label, logout_btn)));

    // 11. Caller's tab content and optional modal overlays
    for layer in content_layers {
        stack = stack.push(layer);
    }

    stack.into()
}
