//! The mods' own screens (docs/MODS.md "Screens"): the forms that are open, one over the other, drawn from the rows
//! that the scripts made. The one in front has the pointer and the keys. What the player does goes to the scripts
//! (`crate::mods::presentation`), and what they change comes back as another list of [`Shown`].

use std::cell::RefCell;
use std::collections::HashMap;

use ee_iced::{Element, PanelSkin, PlacedText, ProbeWrap, Rgba, SkinnedPanel, SkinnedSlider, UiRenderer};
use iced_core::{image, Border, Color, Length, Point, Rectangle, Size};
use iced_widget::{text_input, Stack};

use ee_mods::ui::art::{Cell, Layer, Shape};
use ee_mods::ui::screens::{Did, Now, Shown};
use ee_mods::ui::{Area, Background, BackgroundKind, Control, ControlKind, Font, Form, Made, Picture, Window};

use super::mod_form_widgets::{Drawn, Piece, Touch, Touched};
use super::theme::{self, HelpDelay, HelpKey};
use super::toolkit_text::{Align, ControlFont, Face, FontCache, FontScale, TextLayout, ToggleBox};

/// The number of the screen that all of the mods' forms are: none of `dbuiforms`' rows.
pub const FORM_MOD_FORM: u32 = 0x7e00;

const EDIT_ID: &str = "mod_form_edit";
/// How long a blinking button keeps each of its looks, in milliseconds.
const BLINK: u64 = 500;
/// The pixels of a check box's column (`uicontrols`' cells).
const BOX: f32 = 20.0;
/// How many cuts of textures are kept at most.
const MOST_CUTS: usize = 2_000;

/// What the player does here, for the scripts.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Did(usize, Did),
    /// Escape: the form in front closes.
    CloseFront,
}

#[derive(Clone, Debug)]
pub enum Message {
    Touched(usize, Touched),
    Slide(usize, i32),
    Edit(usize, String),
    Submit(usize),
}

/// What the game's own widgets look like.
#[derive(Clone)]
pub struct Skins {
    pub panel: PanelSkin,
    pub controls: theme::ControlSkins,
    /// Reads a texture by its name.
    pub texture: fn(&str) -> Result<Rgba, String>,
}

impl Skins {
    pub fn load() -> Result<Skins, String> {
        Ok(Skins { panel: theme::load_panel_skin()?, controls: theme::load_control_skins()?, texture: theme::texture })
    }
}

/// A part of a texture as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum CutKey {
    /// Its pixels: left, top, right, bottom. From right to left it is mirrored.
    Part {
        texture: String,
        sides: [i32; 4],
        look: Look,
    },
    /// A button's picture among the others of its texture.
    Cell {
        texture: String,
        column: i32,
        row: i32,
        look: Look,
    },
    Grid {
        texture: String,
        columns: u32,
        rows: u32,
    },
}

/// What is done to a picture's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Look {
    color: [u8; 3],
    /// 255: as it is; 0: grey.
    saturation: u8,
    round: bool,
}

impl Look {
    const PLAIN: Look = Look { color: [255; 3], saturation: 255, round: false };

    fn apply(self, mut picture: Rgba) -> Rgba {
        if self == Look::PLAIN {
            return picture;
        }
        let (width, height) = (picture.width as f32, picture.height as f32);
        let saturation = f32::from(self.saturation) / 255.0;
        for (at, pixel) in picture.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let grey = 0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2]);
            for (channel, color) in pixel.iter_mut().zip(self.color) {
                let shade = grey + (f32::from(*channel) - grey) * saturation;
                *channel = (shade * f32::from(color) / 255.0).round() as u8;
            }
            if self.round {
                let (x, y) = ((at as u32 % picture.width) as f32 + 0.5, (at as u32 / picture.width) as f32 + 0.5);
                let (x, y) = (2.0 * x / width - 1.0, 2.0 * y / height - 1.0);
                if x * x + y * y > 1.0 {
                    pixel[3] = 0;
                }
            }
        }
        picture
    }
}

/// The textures that the forms show, each read once, and the parts cut out of them.
#[derive(Default)]
struct Pictures {
    textures: HashMap<String, Option<Rgba>>,
    cuts: HashMap<CutKey, Option<image::Handle>>,
}

impl Pictures {
    fn texture(&mut self, name: &str, read: fn(&str) -> Result<Rgba, String>) -> Option<&Rgba> {
        let name = super::hud::normalize_texture_stem(name);
        if name.is_empty() {
            return None;
        }
        let read = |name: &String| {
            read(name).inspect_err(|why| super::debug_out(&format!("iced: a mod's screen: {why}\n"))).ok()
        };
        self.textures.entry(name).or_insert_with_key(read).as_ref()
    }

    fn cut(&mut self, key: CutKey, read: fn(&str) -> Result<Rgba, String>) -> Option<image::Handle> {
        if let Some(made) = self.cuts.get(&key) {
            return made.clone();
        }
        let handle = |picture: Rgba| (picture.width > 0 && picture.height > 0).then(|| picture.handle());
        let made = match &key {
            CutKey::Part { texture, sides: [left, top, right, bottom], look } => {
                self.texture(texture, read).and_then(|t| {
                    let span = |a: i32, b: i32| a.min(b).max(0) as u32..a.max(b).max(0) as u32;
                    let mut picture = t.cut(span(*left, *right), span(*top, *bottom));
                    if left > right {
                        picture = picture.flip_h();
                    }
                    if top > bottom {
                        picture = picture.flip_v();
                    }
                    handle(look.apply(picture))
                })
            }
            CutKey::Cell { texture, column, row, look } => self
                .texture(texture, read)
                .and_then(|t| handle(look.apply(super::hud::cut_button_cell(t, *column, *row)))),
            CutKey::Grid { texture, columns, rows } => {
                let name = |row, column| format!("{texture}_{row}_{column}");
                let names = (1..=*rows).flat_map(|row| (1..=*columns).map(move |column| name(row, column)));
                let tiles: Option<Vec<Rgba>> = names.map(|name| self.texture(&name, read).cloned()).collect();
                tiles.and_then(|tiles| handle(Rgba::tiles(&tiles, *columns as usize)))
            }
        };
        // (a colour that a script changes at every tick leaves one behind each time)
        if self.cuts.len() >= MOST_CUTS {
            self.cuts.clear();
        }
        self.cuts.insert(key, made.clone());
        made
    }
}

/// The open forms on the graphics thread.
pub struct ModForm {
    made: &'static Made,
    shown: Vec<Shown>,
    skins: Skins,
    pictures: RefCell<Pictures>,
    fonts: FontCache,
    /// The control under the pointer, and the one that the button went down on.
    over: Option<usize>,
    pressed: Option<usize>,
    pointer: Point,
    help_shown: bool,
    blinks: bool,
    window: Size,
    /// The texts of edit boxes that went to the scripts, and are not in what came back yet.
    typed: Vec<(usize, String)>,
}

/// What the UI thread knows of the open forms.
#[derive(Default)]
#[cfg_attr(test, allow(dead_code))]
pub(super) struct Open {
    /// The screen was on the stack at the last pass.
    pub is_up: bool,
    /// A form holds the game.
    pub holds: bool,
    pub revision: u64,
    pub shown: Vec<Shown>,
}

/// The parts of the window that the forms lie over: left, top, right and bottom.
#[cfg_attr(test, allow(dead_code))]
pub(super) fn areas(made: &Made, shown: &[Shown], width: f32, height: f32) -> Vec<[f32; 4]> {
    let area = |shown: &Shown| {
        let form = &made.forms[shown.form];
        let [left, top, right, bottom] = Window { width, height, designed: form.designed }.area(&form.place);
        [left / width, top / height, right / width, bottom / height]
    };
    shown.iter().map(area).collect()
}

fn rectangle([left, top, right, bottom]: Area) -> Rectangle {
    Rectangle { x: left, y: top, width: right - left, height: bottom - top }
}

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::from_rgb8(r, g, b)
}

fn placed<'a, R: UiRenderer + 'static>(
    content: impl Into<Element<'a, Message, R>>,
    at: Rectangle,
) -> Element<'a, Message, R> {
    theme::place(content, at.x, at.y, Length::Fixed(at.width), Length::Fixed(at.height))
}

impl ModForm {
    pub fn new(made: &'static Made, skins: Skins, shown: Vec<Shown>) -> Self {
        ModForm {
            made,
            shown,
            skins,
            pictures: RefCell::default(),
            fonts: FontCache::default(),
            over: None,
            pressed: None,
            pointer: Point::ORIGIN,
            help_shown: false,
            blinks: false,
            window: theme::DESIGN,
            typed: Vec::new(),
        }
    }

    pub fn set_render_scale(&mut self, scale: f32) {
        self.fonts.set_render_scale(scale);
    }

    /// The forms as the scripts have them now.
    pub fn set_shown(&mut self, mut shown: Vec<Shown>) {
        // a text that is on its way to the scripts stays in its box
        for (control, now) in shown.iter_mut().flat_map(|s| &mut s.controls) {
            let Some(before) = self.now(*control).map(|now| now.text.clone()) else { continue };
            if let Some(at) = self.typed.iter().position(|(c, text)| c == control && *text == now.text) {
                let mut place = 0;
                self.typed.retain(|(c, _)| {
                    place += 1;
                    c != control || place > at + 1
                });
            }
            if self.typed.iter().any(|(c, _)| c == control) {
                now.text = before;
            }
        }
        self.shown = shown;
        self.typed.retain(|(control, _)| self.shown.iter().any(|s| s.controls.iter().any(|(c, _)| c == control)));
        for at in [&mut self.over, &mut self.pressed] {
            *at = at.filter(|c| self.shown.last().is_some_and(|s| s.controls.iter().any(|(shown, _)| shown == c)));
        }
    }

    /// Each frame: how long the pointer has rested on what it is over, and where it is.
    pub fn set_pointer_rest(&mut self, rested: std::time::Duration, pointer: Point) {
        self.pointer = pointer;
        self.help_shown = self.help_delay().shown(self.help_key(), rested).is_some();
        self.blinks = (ee_base::plat_core::time::milliseconds64() / BLINK) % 2 == 1;
    }

    pub fn set_window(&mut self, size: Size) {
        self.window = size;
    }

    pub fn help_delay(&self) -> HelpDelay {
        let delay = self.shown.last().map_or(0.0, |s| self.made.forms[s.form].help_delay);
        HelpDelay::ms(delay.max(0.0) as u64)
    }

    /// Which help the pointer is on: another place of a drawing is another one.
    pub fn help_key(&self) -> Option<HelpKey> {
        use std::hash::{Hash, Hasher};
        let help = self.help()?;
        let mut key = std::hash::DefaultHasher::new();
        (self.over, help).hash(&mut key);
        Some(key.finish())
    }

    fn help(&self) -> Option<&str> {
        let over = self.over?;
        let now = self.now(over)?;
        let c = &self.made.controls[over];
        let window = self.window_of(&self.made.forms[c.form], self.window);
        Some(c.help_at(now, window, (self.pointer.x, self.pointer.y))).filter(|help| !help.is_empty())
    }

    fn now(&self, control: usize) -> Option<&Now> {
        self.shown.iter().flat_map(|s| &s.controls).find(|(c, _)| *c == control).map(|(_, now)| now)
    }

    fn window_of(&self, form: &Form, size: Size) -> Window {
        Window { width: size.width, height: size.height, designed: form.designed }
    }

    pub fn update(&mut self, message: Message) -> Vec<Action> {
        let did = |control, did| vec![Action::Did(control, did)];
        match message {
            Message::Touched(control, touched) => match touched {
                Touched::Over => {
                    self.over = Some(control);
                    did(control, Did::Over)
                }
                Touched::Out => {
                    self.over = self.over.filter(|&over| over != control);
                    did(control, Did::Out)
                }
                Touched::Press => {
                    self.pressed = Some(control);
                    did(control, Did::Press)
                }
                Touched::Release => {
                    self.pressed = None;
                    Vec::new()
                }
                Touched::Click(at) => {
                    self.pressed = None;
                    did(control, Did::Click((at.x, at.y)))
                }
                Touched::RightClick => did(control, Did::RightClick),
                Touched::DoubleClick => did(control, Did::DoubleClick),
                Touched::Wheel(steps) => did(control, Did::Wheel(steps)),
            },
            Message::Slide(control, value) => did(control, Did::Slide(value.into())),
            Message::Submit(control) => did(control, Did::Enter),
            Message::Edit(control, text) => {
                let c = &self.made.controls[control];
                let mut text = text;
                if c.kind == (ControlKind::EditBox { numbers: true }) {
                    text.retain(|c| c.is_ascii_digit());
                }
                if c.longest > 0 {
                    text = text.chars().take(c.longest).collect();
                }
                let now = self.shown.iter_mut().flat_map(|s| &mut s.controls).find(|(c, _)| *c == control);
                match now {
                    Some((_, now)) if now.text != text => {
                        now.text.clone_from(&text);
                        self.typed.push((control, text.clone()));
                        did(control, Did::Edit(text))
                    }
                    _ => Vec::new(),
                }
            }
        }
    }

    fn cut(&self, key: CutKey) -> Option<image::Handle> {
        self.pictures.borrow_mut().cut(key, self.skins.texture)
    }

    fn part(&self, texture: &str, sides: [i32; 4], look: Look) -> Option<image::Handle> {
        self.cut(CutKey::Part { texture: texture.to_string(), sides, look })
    }

    fn cell(&self, cell: &Cell, look: Look) -> Option<image::Handle> {
        let (column, row) = (cell.column as i32, cell.row as i32);
        self.cut(CutKey::Cell { texture: cell.texture.clone(), column, row, look })
    }

    fn picture(&self, picture: &Picture) -> Option<image::Handle> {
        self.part(&picture.texture, picture.cut.map(|n| n as i32), Look::PLAIN)
    }

    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let mut layers: Vec<Element<'_, Message, R>> = Vec::new();
        for (at, shown) in self.shown.iter().enumerate() {
            let form = &self.made.forms[shown.form];
            let window = self.window_of(form, size);
            for background in &form.backgrounds {
                self.background(form, background, window, &mut layers);
            }
            let in_front = at + 1 == self.shown.len();
            for (control, now) in &shown.controls {
                self.control(*control, now, window, in_front, &mut layers);
            }
        }
        if let Some(help) = self.help().filter(|_| self.help_shown) {
            let scale = size.height / theme::DESIGN.height;
            layers.push(theme::help_popup(help, scale, scale, self.pointer));
        }
        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }

    fn background<'a, R: UiRenderer + 'static>(
        &'a self,
        form: &Form,
        background: &Background,
        window: Window,
        layers: &mut Vec<Element<'a, Message, R>>,
    ) {
        let area = rectangle(window.area(&background.place).map(f32::round));
        let clip = rectangle(window.area(&form.place).map(f32::round));
        let opacity = background.opacity.clamp(0.0, 1.0);
        let plain = Color { a: opacity, ..color(background.color) };
        let whole = |handle| Piece::Image { handle, area, clip, opacity };
        let sides = background.cut.map(|n| n as i32);
        let pieces = match background.kind {
            BackgroundKind::Panel { small_corners } => {
                let scale = window.scale();
                let panel = SkinnedPanel::new(self.skins.panel.clone(), opacity, !small_corners, scale, scale);
                layers.push(placed(panel.with_fill(plain).clip_to(clip), area));
                return;
            }
            BackgroundKind::Plain => vec![Piece::Fill { area, clip, color: plain }],
            BackgroundKind::Picture => {
                self.part(&background.texture, sides, Look::PLAIN).map(whole).into_iter().collect()
            }
            BackgroundKind::Grid { columns, rows } => {
                let texture = background.texture.clone();
                self.cut(CutKey::Grid { texture, columns, rows }).map(whole).into_iter().collect()
            }
            BackgroundKind::Repeated { across, down } => {
                let Some(handle) = self.part(&background.texture, sides, Look::PLAIN) else { return };
                let count = |n: f32| if n.is_finite() && n > 0.0 { n.min(64.0) } else { 1.0 };
                let (across, down) = (count(across), count(down));
                let (width, height) = (area.width / across, area.height / down);
                let place = |column: usize, row: usize| {
                    let left = (area.x + column as f32 * width).round();
                    let top = (area.y + row as f32 * height).round();
                    let right = (area.x + (column + 1) as f32 * width).round();
                    let bottom = (area.y + (row + 1) as f32 * height).round();
                    rectangle([left, top, right, bottom])
                };
                let clip = clip.intersection(&area).unwrap_or(Rectangle::with_size(Size::ZERO));
                let (columns, rows) = (across.ceil() as usize, down.ceil() as usize);
                let places = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)));
                places
                    .map(|(column, row)| Piece::Image {
                        handle: handle.clone(),
                        area: place(column, row),
                        clip,
                        opacity,
                    })
                    .collect()
            }
        };
        layers.extend(Drawn::layers(pieces));
    }

    fn control<'a, R: UiRenderer + 'static>(
        &'a self,
        at: usize,
        now: &'a Now,
        window: Window,
        in_front: bool,
        layers: &mut Vec<Element<'a, Message, R>>,
    ) {
        let c = &self.made.controls[at];
        let (area, unit) = c.layout(window);
        let area = rectangle(area);
        if area.width < 1.0 || area.height < 1.0 {
            return;
        }
        let behind = Color { a: c.behind_opacity.clamp(0.0, 1.0), ..color(c.behind) };
        let mut pieces = Vec::new();
        let text = self.text(c, now, window, area, self.over == Some(at));
        let fill = Piece::Fill { area, clip: area, color: behind };
        let write = |text: Option<PlacedText>, moved: f32| {
            text.map(|text| Piece::Text { at: Point::new(area.x + moved, area.y + moved), clip: area, text })
        };
        match c.kind {
            ControlKind::Label | ControlKind::Text => {
                pieces.push(fill);
                pieces.extend(write(text, 0.0));
            }
            ControlKind::Picture => {
                pieces.push(fill);
                let shown = now.picture.as_ref().map(|cell| self.cell(cell, Look::PLAIN));
                let shown = shown.unwrap_or_else(|| self.picture(&c.pictures[0]));
                pieces.extend(shown.map(|handle| Piece::Image { handle, area, clip: area, opacity: 1.0 }));
            }
            ControlKind::Button { stretches, .. } => {
                let pressed = self.pressed == Some(at) && self.over == Some(at);
                let lit = now.blinking && self.blinks;
                let [normal, down, focused] = &c.pictures;
                let look = if pressed || (lit && focused.texture.is_empty()) {
                    down
                } else if self.over == Some(at) || lit {
                    focused
                } else {
                    normal
                };
                let look = if look.texture.is_empty() { normal } else { look };
                if look.texture.is_empty() {
                    let grey = if lit {
                        0.35
                    } else if pressed {
                        0.15
                    } else {
                        0.0
                    };
                    let more = |n: f32| (n + grey).min(1.0);
                    let color = Color::from_rgba(more(behind.r), more(behind.g), more(behind.b), more(behind.a));
                    pieces.push(Piece::Fill { area, clip: area, color });
                } else if stretches {
                    self.stretched(look, area, &mut pieces);
                } else {
                    let handle = self.picture(look);
                    pieces.extend(handle.map(|handle| Piece::Image { handle, area, clip: area, opacity: 1.0 }));
                }
                if c.border >= 1.0 && look.texture.is_empty() {
                    pieces.push(Piece::Bevel { area, width: c.border, raised: !pressed });
                }
                pieces.extend(write(text, if pressed { 1.0 } else { 0.0 }));
            }
            ControlKind::CheckBox | ControlKind::Radio => {
                let skins = &self.skins.controls;
                let skin = if c.kind == ControlKind::Radio { &skins.radio } else { &skins.checkbox };
                let handle = match (now.checked, self.pressed == Some(at) && self.over == Some(at)) {
                    (true, true) => &skin.checked_pressed,
                    (true, false) => &skin.checked,
                    (false, true) => &skin.unchecked_pressed,
                    (false, false) => &skin.unchecked,
                };
                let side = BOX.min(area.height);
                let top = (area.y + (area.height - side) * 0.5).floor();
                let place = Rectangle { x: area.x, y: top, width: side, height: side };
                pieces.push(Piece::Image { handle: handle.clone(), area: place, clip: area, opacity: 1.0 });
                pieces.extend(write(text, 0.0));
            }
            ControlKind::ToolTip => return,
            ControlKind::Art => {
                for layer in &now.layers {
                    pieces.extend(self.layer(c, now, layer, window, area, unit));
                }
            }
            ControlKind::Slider { upright } => {
                let [least, most, value, _] = now.range.map(|n| i32::try_from(n).unwrap_or(i32::MAX));
                let skin = self.skins.controls.slider.clone();
                let slider =
                    SkinnedSlider::new(skin, &c.name, least..=most, value, move |value| Message::Slide(at, value));
                layers.push(placed(if upright { slider.vertical() } else { slider }, area));
            }
            ControlKind::EditBox { .. } => layers.push(self.edit_box(at, c, now, window, area)),
        }
        layers.extend(Drawn::layers(pieces));
        if in_front {
            let has_own = matches!(c.kind, ControlKind::Slider { .. } | ControlKind::EditBox { .. });
            let touch = Touch::new(!has_own, move |touched| Message::Touched(at, touched));
            let touch: Element<'_, Message, R> =
                if has_own { touch.into() } else { ProbeWrap::new(&c.name, now.text.clone(), touch).into() };
            layers.push(placed(touch, area));
        }
    }

    /// A button's picture cut in three: its ends keep their shape at the button's height.
    fn stretched(&self, look: &Picture, area: Rectangle, pieces: &mut Vec<Piece>) {
        let width = self.pictures.borrow_mut().texture(&look.texture, self.skins.texture).map(Rgba::logical_width);
        let (Some(width), [left, top, right, bottom]) = (width, look.cut.map(|n| n as i32)) else { return };
        let width = width as i32;
        let scale = area.height / (bottom - top).max(1) as f32;
        let end = area.x + area.width;
        let first = (area.x + (left as f32 * scale).round()).min(area.x + (area.width / 2.0).floor());
        let last = (end - ((width - right).max(0) as f32 * scale).round()).max(first);
        for (from, to, x0, x1) in [(0, left, area.x, first), (left, right, first, last), (right, width, last, end)] {
            if let Some(handle) = self.part(&look.texture, [from, top, to, bottom], Look::PLAIN).filter(|_| x1 > x0) {
                let place = Rectangle { x: x0, width: x1 - x0, ..area };
                pieces.push(Piece::Image { handle, area: place, clip: area, opacity: 1.0 });
            }
        }
    }

    fn text(&self, c: &Control, now: &Now, window: Window, area: Rectangle, over: bool) -> Option<PlacedText> {
        let font = font_of(c.font, c.kind)?;
        let (window_height, designed_height) = heights(window);
        let tk = TextLayout { fonts: &self.fonts, window_height, designed_height };
        let answers = matches!(c.kind, ControlKind::Button { .. } | ControlKind::CheckBox | ControlKind::Radio);
        let color = match c.focus {
            [0, 0, 0] if over && answers => theme::BUTTON_FOCUS_COLOR,
            focus if over && answers => color(focus),
            _ => color(c.color),
        };
        let align = match c.align {
            0 => Align::Left,
            1 => Align::Center,
            _ => Align::Right,
        };
        match c.kind {
            ControlKind::Label => tk.label(&now.text, area, font, c.border, align, c.fits, color),
            ControlKind::Text => tk.multi_line(&now.text, area, font, c.border, color),
            ControlKind::Button { .. } => tk.button(&now.text, area, font, c.border, color),
            ControlKind::CheckBox | ControlKind::Radio => {
                tk.toggle(&now.text, area, font, c.border, ToggleBox::Column(BOX), color)
            }
            _ => None,
        }
    }

    fn layer(
        &self,
        c: &Control,
        now: &Now,
        layer: &Layer,
        window: Window,
        area: Rectangle,
        unit: f32,
    ) -> Option<Piece> {
        let tint = std::array::from_fn(|i| (layer.color[i] * now.tint[i]).clamp(0.0, 1.0));
        let control = [area.x, area.y, area.x + area.width, area.y + area.height];
        let place = rectangle(layer.area(control, unit, now.scroll));
        let color: [u8; 3] = tint.map(|n: f32| (n * 255.0).round() as u8);
        let saturation = ((layer.saturation * now.saturation).clamp(0.0, 1.0) * 255.0).round() as u8;
        let look = Look { color, saturation, round: layer.round };
        let handle = match &layer.shape {
            Shape::Area { .. } => return None,
            Shape::Text(text) => {
                let scale = if unit == 1.0 { FontScale::Table } else { FontScale::Window };
                let font = ControlFont { scale, ..font_of(c.font, c.kind)? };
                let (window_height, designed_height) = heights(window);
                let tk = TextLayout { fonts: &self.fonts, window_height, designed_height };
                // (the label keeps a pixel from its edges)
                let wide =
                    Rectangle { width: 10_000.0, height: tk.font(font, area, 0.0)?.line_height() as f32, ..area };
                let color = Color::from_rgb(tint[0], tint[1], tint[2]);
                let text = tk.label(text, wide, font, -1.0, Align::Left, false, color)?;
                return Some(Piece::Text { text, at: Point::new(place.x, place.y), clip: area });
            }
            Shape::Texture { texture, cut } => self.part(texture, cut.map(|n| n.round() as i32), look),
            Shape::Cell(cell) => self.cell(cell, look),
        }?;
        // what is drawn of it ends with its own right end where the fill does
        let filled = (place.width * layer.fill).round();
        let shown = Rectangle { width: filled, ..place }.intersection(&area)?;
        let place = Rectangle { x: place.x - (place.width - filled), ..place };
        Some(Piece::Image { handle, area: place, clip: shown, opacity: layer.opacity.clamp(0.0, 1.0) })
    }

    fn edit_box<'a, R: UiRenderer + 'static>(
        &'a self,
        at: usize,
        c: &'static Control,
        now: &'a Now,
        window: Window,
        area: Rectangle,
    ) -> Element<'a, Message, R> {
        let text_color = color(c.color);
        let behind = Color { a: c.behind_opacity.clamp(0.0, 1.0), ..color(c.behind) };
        let (window_height, designed_height) = heights(window);
        let size = font_of(c.font, c.kind)
            .and_then(|font| self.fonts.control_px(font, area, c.border, window_height, designed_height));
        let size = size.map_or(15.0 * window.scale(), |px| px as f32);
        let input = text_input("", &now.text)
            .id(EDIT_ID)
            .size(size)
            .font(theme::sans(iced_core::font::Weight::Normal))
            .padding([2.0, 6.0 * window.scale()])
            .style(move |_theme, _status| text_input::Style {
                background: Color::TRANSPARENT.into(),
                border: Border::default(),
                icon: text_color,
                placeholder: text_color,
                value: text_color,
                selection: Color::from_rgb8(0, 80, 200),
            })
            .on_input(move |text| Message::Edit(at, text))
            .on_submit(Message::Submit(at));
        let inside =
            iced_widget::container(input).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).style(
                move |_| iced_widget::container::Style { background: Some(behind.into()), ..Default::default() },
            );
        let framed: Element<'_, Message, R> =
            if c.border >= 1.0 { theme::bevel_frame(inside.into(), c.border, true) } else { inside.into() };
        placed(ProbeWrap::new(&c.name, now.text.clone(), framed), area)
    }
}

/// The heights that a form's texts scale by: the design's, and that of the design in the window.
fn heights(window: Window) -> (f32, f32) {
    (window.scale() * window.designed.1, window.designed.1)
}

fn font_of(font: Font, kind: ControlKind) -> Option<ControlFont> {
    let scale = match kind {
        _ if !font.scales => FontScale::Table,
        ControlKind::Text => FontScale::Window,
        _ => FontScale::Control,
    };
    let face = if font.serif { Face::Serif } else { Face::Sans };
    let made = ControlFont { face, px: font.size, bold: font.bold, scale, shadow: font.shadow };
    (font.size > 0).then_some(made)
}

#[cfg(test)]
#[path = "mod_form_tests.rs"]
mod tests;
