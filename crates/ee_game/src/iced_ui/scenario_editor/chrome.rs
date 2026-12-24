//! The editor screens' shared pictures, and the icon strip, the mini map and the panels drawn from them.

use super::*;

/// Shared Scenario Editor chrome textures (`scenpart.png`, `se buttons.png` sprites, and `uicontrols.png`).
#[derive(Clone, Debug)]
pub struct EditorChromeAssets {
    pub(super) unit_art: super::super::hud::UnitArt,
    pub panel_bg: iced_core::image::Handle,
    pub unit_panel_bg: iced_core::image::Handle,
    /// `(normal, pressed)` 32x32 sprites for the 7 `EDITOR_TABS` + Civ Builder (index 7).
    pub tab_icons: [(iced_core::image::Handle, iced_core::image::Handle); 8],
    /// `(normal, pressed)` 32x32 sprites for the 6 `TOOLBAR_BUTTONS`.
    pub toolbar_icons: [(iced_core::image::Handle, iced_core::image::Handle); 6],
    /// `(normal, pressed)` 37x25 sprites for the 6 Units-tab palette buttons in palette order.
    pub unit_type_icons: [(iced_core::image::Handle, iced_core::image::Handle); 6],
    /// 50x50 straight rotation arrow (`0..50, 0..50` of `se buttons.png`).
    pub rotation_arrow: iced_core::image::Handle,
    /// 50x50 diagonal rotation arrow (`100..150, 0..50`), shown for an odd rotation.
    pub rotation_diagonal: iced_core::image::Handle,
    pub scroll_up: iced_core::image::Handle,
    pub scroll_up_normal: iced_core::image::Handle,
    pub scroll_down: iced_core::image::Handle,
    pub scroll_down_normal: iced_core::image::Handle,
    pub scroll_thumb: iced_core::image::Handle,
    pub alpha_sort: iced_core::image::Handle,
    /// The Players options page's diplomacy buttons' `(normal, pressed)` 23 x 23 sprites, allies then enemies
    /// (`editor_seplx::diplomacy_load`: from (0, 230) and (46, 230) of `se buttons.png`, the pressed one right of
    /// the normal).
    pub diplomacy: [(iced_core::image::Handle, iced_core::image::Handle); 2],
    pub controls: theme::ControlSkins,
}

impl EditorChromeAssets {
    /// Cuts `se buttons.png` sprites at the exact coordinates from `editor_form.rs`.
    pub fn from_textures(panel_rgba: &Rgba, buttons_rgba: &Rgba, controls_sheet: &Rgba) -> Self {
        Self::from_textures_with_unit_bg(panel_rgba, None, buttons_rgba, controls_sheet)
    }

    pub fn from_textures_with_unit_bg(
        panel_rgba: &Rgba,
        unit_panel_rgba: Option<&Rgba>,
        buttons_rgba: &Rgba,
        controls_sheet: &Rgba,
    ) -> Self {
        // logical pixels (`Rgba::cut`), at any pack scale
        let (bw, bh) = (buttons_rgba.logical_width(), buttons_rgba.logical_height());
        let cut_wh = |x: u32, y: u32, w: u32, h: u32| {
            let x0 = x.min(bw.saturating_sub(1));
            let y0 = y.min(bh.saturating_sub(1));
            buttons_rgba.cut(x0..(x + w).min(bw), y0..(y + h).min(bh)).handle()
        };
        let cut32 = |x: u32, y: u32| cut_wh(x, y, 32, 32);
        let mut tab_icons: Vec<(iced_core::image::Handle, iced_core::image::Handle)> = Vec::with_capacity(8);
        for t in &EDITOR_TABS {
            tab_icons
                .push((cut32(t.normal[0] as u32, t.normal[1] as u32), cut32(t.pressed[0] as u32, t.pressed[1] as u32)));
        }
        // Civ Builder button (editor_form.rs:727-728)
        tab_icons.push((cut32(192, 116), cut32(224, 116)));

        let mut toolbar_icons: Vec<(iced_core::image::Handle, iced_core::image::Handle)> = Vec::with_capacity(6);
        for t in &TOOLBAR_BUTTONS {
            toolbar_icons.push((cut32(t.normal[0], t.normal[1]), cut32(t.pressed[0], t.pressed[1])));
        }
        const UNIT_TYPE_CELLS: [(u32, u32, u32, u32); 6] = [
            (0, 146, 37, 146),
            (74, 146, 111, 146),
            (148, 146, 185, 146),
            (0, 171, 37, 171),
            (74, 171, 111, 171),
            (148, 171, 185, 171),
        ];
        let unit_type_icons: [(iced_core::image::Handle, iced_core::image::Handle); 6] = core::array::from_fn(|i| {
            let (nx, ny, px, py) = UNIT_TYPE_CELLS[i];
            (cut_wh(nx, ny, 37, 25), cut_wh(px, py, 37, 25))
        });
        let rotation_arrow = cut_wh(0, 0, 50, 50);
        let rotation_diagonal = cut_wh(100, 0, 50, 50);
        let diplomacy =
            core::array::from_fn(|i| (cut_wh(46 * i as u32, 230, 23, 23), cut_wh(46 * i as u32 + 23, 230, 23, 23)));

        let panel_bg = if panel_rgba.logical_width() >= 256 && panel_rgba.logical_height() >= 162 {
            let tiled =
                Rgba::tiles(&[panel_rgba.clone(), panel_rgba.clone(), panel_rgba.clone(), panel_rgba.clone()], 4);
            tiled.cut(0..1024, 0..162).handle()
        } else {
            panel_rgba.handle()
        };
        let unit_panel_bg = match unit_panel_rgba {
            Some(u) if u.logical_width() >= 224 && u.logical_height() >= 256 => {
                // `scenunit.png` is 256x256 tiled vertically at 255px stride to cover 224x606.
                let tile = u.cut(0..224, 0..255);
                let tiled = Rgba::tiles(&[tile.clone(), tile.clone(), tile], 1);
                tiled.cut(0..224, 0..606.min(tiled.logical_height())).handle()
            }
            Some(u) => u.handle(),
            None => panel_bg.clone(),
        };
        let scroll_up = controls_sheet.cut(60..80, 20..40).handle();
        let scroll_up_normal = controls_sheet.cut(40..60, 20..40).handle();
        let scroll_down = controls_sheet.cut(100..120, 20..40).handle();
        let scroll_down_normal = controls_sheet.cut(80..100, 20..40).handle();
        let scroll_thumb = controls_sheet.cut(80..100, 40..60).handle();
        let alpha_sort = controls_sheet.cut(40..60, 60..80).handle();
        Self {
            panel_bg,
            unit_panel_bg,
            tab_icons: tab_icons.try_into().expect("8 tab icons"),
            toolbar_icons: toolbar_icons.try_into().expect("6 toolbar icons"),
            unit_art: Default::default(),
            unit_type_icons,
            rotation_arrow,
            rotation_diagonal,
            scroll_up,
            scroll_up_normal,
            scroll_down,
            scroll_down_normal,
            scroll_thumb,
            alpha_sort,
            diplomacy,
            controls: theme::control_skins(controls_sheet),
        }
    }

    pub fn load() -> Result<Self, String> {
        let panel_rgba = theme::texture("scenpart")?;
        let unit_panel_rgba = theme::texture("scenunit").ok();
        let buttons_rgba = theme::texture("se buttons")?;
        let controls_sheet = theme::texture(theme::UI_CONTROLS_TEXTURE)?;
        let mut assets =
            Self::from_textures_with_unit_bg(&panel_rgba, unit_panel_rgba.as_ref(), &buttons_rgba, &controls_sheet);
        assets.unit_art = super::super::hud::UnitArt::load();
        Ok(assets)
    }
}

/// Renders the Scenario Editor bottom-left 7 tab icons + Civ Builder icon and bottom-right 6 toolbar icons. On a
/// wide window the toolkit keeps the editor's controls at their 1024-pixel places (the menus run at 768 lines with
/// the window's aspect; issue #8), so the strip's x scales as its y does, not with the window's width: the Players
/// tab stays at x 220 on a 1226 x 768 window. A window narrower than 4:3 squeezes the form's x ([`editor_x_scale`]).
pub fn view_editor_icon_strip<'a, M: Clone + 'a, R: UiRenderer + 'static>(
    chrome: &'a EditorChromeAssets,
    sx: f32,
    sy: f32,
    active_page: impl Into<Option<EditorPage>>,
    on_tab: impl Fn(EditorPage) -> M,
    on_civ_builder: M,
    on_toolbar: impl Fn(ToolbarAction) -> M,
) -> Vec<Element<'a, M, R>> {
    const TAB_KEYS: [&str; 7] = [
        "se_tab_map",
        "se_tab_elevation",
        "se_tab_terrain",
        "se_tab_units",
        "se_tab_triggers",
        "se_tab_players",
        "se_tab_instructions",
    ];
    const TAB_LABELS: [&str; 7] = ["Map", "Elevation", "Terrain", "Units", "Triggers", "Players", "Instr"];
    const TOOLBAR_ACTIONS: [ToolbarAction; 6] = [
        ToolbarAction::QuickLoad,
        ToolbarAction::QuickSave,
        ToolbarAction::Save,
        ToolbarAction::Load,
        ToolbarAction::Test,
        ToolbarAction::MenuExit,
    ];

    let active_page = active_page.into();
    let sx = editor_x_scale(sx, sy);
    let mut out = Vec::with_capacity(14);
    for (i, t) in EDITOR_TABS.iter().enumerate() {
        let active = active_page == Some(t.page);
        let icon = if active { &chrome.tab_icons[i].1 } else { &chrome.tab_icons[i].0 };
        let rect =
            Rectangle { x: (t.page as u32 as f32 * 44.0) * sx, y: 735.0 * sy, width: 32.0 * sx, height: 32.0 * sy };
        let btn = button(
            image::Image::new(icon.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(on_tab(t.page));
        out.push(place_rect(rect, ProbeWrap::new(TAB_KEYS[i], TAB_LABELS[i], btn)));
    }

    // Civ Builder icon at x = rect(TAB_BUTTON + 6)[2] + 12 = (6*44 + 31) + 12 = 307, y = 735
    let civ_rect = Rectangle {
        x: crate::editor::editor_form::CIV_LEFT as f32 * sx,
        y: 735.0 * sy,
        width: 32.0 * sx,
        height: 32.0 * sy,
    };
    let civ_btn = button(
        image::Image::new(chrome.tab_icons[7].0.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Fill),
    )
    .padding(0)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
    .on_press(on_civ_builder);
    out.push(place_rect(civ_rect, ProbeWrap::new("se_tab_tech", "Tech", civ_btn)));

    // 6 Toolbar buttons at their exact `TOOLBAR_BUTTONS` positions
    for (i, tb) in TOOLBAR_BUTTONS.iter().enumerate() {
        let act = TOOLBAR_ACTIONS[i];
        let rect = Rectangle { x: tb.x as f32 * sx, y: tb.y as f32 * sy, width: 32.0 * sx, height: 32.0 * sy };
        let btn = button(
            image::Image::new(chrome.toolbar_icons[i].0.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(on_toolbar(act));
        out.push(place_rect(rect, ProbeWrap::new(act.probe_key(), act.probe_key(), btn)));
    }
    out
}

/// The x scale of the editor's toolkit-placed controls on a window `sx` x `sy` times 1024 x 768: the height's
/// scale (they keep their 1024-pixel places on a wide window), or the width's on a window narrower than 4:3.
pub fn editor_x_scale(sx: f32, sy: f32) -> f32 {
    sx.min(sy)
}

/// The editor minimap keeps its design width on wide windows. Pass its actual
/// fraction of the window along with each event so the camera uses the same bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorMinimapInput {
    pub event: ee_iced::MinimapEvent,
    pub size_fraction: (f32, f32),
}

/// Renders the bottom-right editor minimap (`854.16..1024, 598.16..768`) using the live [`HudMinimap`] widget
/// (zero-readback GPU texture + camera viewport trapezoid under wgpu, or CPU pixel fallback).
pub fn view_editor_minimap<'a, M: 'a, R: UiRenderer + 'static>(
    size: Size,
    minimap: &MinimapSnapshot,
    flare: Option<ee_iced::hud_widgets::MinimapFlare>,
    on_event: impl Fn(EditorMinimapInput) -> M + 'a,
) -> Element<'a, M, R> {
    let rect = editor_rect(RECT_MINIMAP, size);
    let handle = minimap.source.to_handle();
    use crate::editor::editor_form::MINIMAP_BORDER;
    let mut mm = HudMinimap::new(handle, minimap.camera_lines, minimap.show_camera_lines).flare(flare).on_event(
        move |mut event| {
            // HudMinimap reports points inside the bevel. The shared minimap transform
            // expects coordinates relative to the outer rectangle, including the border.
            let outer = |v: f32, span: f32| (MINIMAP_BORDER + v * (span - 2.0 * MINIMAP_BORDER)) / span;
            event.u = outer(event.u, rect.width);
            event.v = outer(event.v, rect.height);
            on_event(EditorMinimapInput { event, size_fraction: (rect.width / size.width, rect.height / size.height) })
        },
    );
    if let Some((view, revision)) = minimap.source.gpu_view() {
        mm = mm.gpu_texture(view.clone(), revision);
    }
    place_rect(rect, theme::bevel_frame(mm.into(), MINIMAP_BORDER, true))
}

/// The message a list's scroll bar or wheel sends.
pub(super) fn scrolled(list: EditorList) -> impl Fn(ListScrollCall) -> Message + Copy {
    move |call| Message::ListScroll(list, call)
}

/// `shown` made a click target sending `message`, probed as `key` with `label`.
pub(super) fn press_el<'a, R: UiRenderer + 'a>(
    key: &'static str,
    label: &str,
    shown: Element<'a, Message, R>,
    message: Message,
) -> Element<'a, Message, R> {
    let b = button(shown)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(message);
    ProbeWrap::new(key, label.to_string(), b).into()
}

/// A closed combo box `shown` made a button: a click opens its drop-down (`UIComboBox::MouseLButtonDown`).
pub(super) fn combo_button_el<'a, R: UiRenderer + 'a>(
    key: &'static str,
    combo: EditorCombo,
    value: &str,
    shown: Element<'a, Message, R>,
) -> Element<'a, Message, R> {
    press_el(key, value, shown, Message::ToggleCombo(combo))
}

/// Places `content` at `rect` using [`theme::place`].
pub(super) fn place_rect<'a, M: 'a, R: UiRenderer + 'a>(
    rect: Rectangle,
    content: impl Into<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    theme::place(content, rect.x, rect.y, Length::Fixed(rect.width), Length::Fixed(rect.height))
}

/// The editor's panel art (`scenpart`) from design row `top`, `rows` rows high, across the window's width: the
/// toolkit's `DrawBackground` tiles its 256-pixel texture from the panel's left edge to the window's right edge
/// (`editor_form::panel`, `UIForm::DrawBackground`), so a wide window repeats the tiles rather than stretching them.
/// [`EditorChromeAssets::panel_bg`] is four tiles (1024 pixels); x scales by [`editor_x_scale`], y by the height.
pub fn view_panel_tiles<'a, M: 'a, R: UiRenderer + 'static>(
    chrome: &'a EditorChromeAssets,
    size: Size,
    top: f32,
    rows: f32,
) -> Element<'a, M, R> {
    let sy = size.height / DESIGN.height;
    let sx = editor_x_scale(size.width / DESIGN.width, sy);
    let strip = DESIGN.width * sx;
    let count = (size.width / strip).ceil().max(1.0) as usize;
    let tiles: Vec<Element<'a, M, R>> = (0..count)
        .map(|_| {
            image::Image::new(chrome.panel_bg.clone())
                .width(Length::Fixed(strip))
                .height(Length::Fixed(162.0 * sy))
                .content_fit(ContentFit::Fill)
                .into()
        })
        .collect();
    let strip_row = iced_widget::Row::with_children(tiles).width(Length::Shrink).height(Length::Fixed(162.0 * sy));
    let panel = container(strip_row).width(Length::Fixed(size.width)).height(Length::Fixed(rows * sy)).clip(true);
    theme::place(panel, 0.0, top * sy, Length::Fixed(size.width), Length::Fixed(rows * sy))
}
