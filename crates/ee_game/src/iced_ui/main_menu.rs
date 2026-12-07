//! The main menu (form 12) in iced: the title background, the five gold buttons, the build and copyright labels
//! and the button help line. Its buttons send the menus' own screen events (`screens::menus`), so what they do is
//! unchanged; the layout follows the form's db rows (`dbuicontrols.csv`, `main_menu_screen`), made at 1024 x 768
//! and scaled to the menu's size as the toolkit scales its fraction offsets.

use ee_iced::{ButtonSkin, Element, Rgba, SkinnedButton, UiRenderer};
use iced_core::{Color, Font, Length, Rectangle, Size};
use iced_widget::{column, container, row, text, Space, Stack};

use crate::screens::menus::{
    MenuHost, EE_SCREENS_EDITORS_OPEN, EE_SCREENS_MAIN_EXIT, EE_SCREENS_MAIN_GAME_SETTINGS,
    EE_SCREENS_MAIN_MULTI_PLAYER, EE_SCREENS_MAIN_SINGLE_PLAYER, EE_SCREENS_TEXT_VERSION,
};

/// The size the form was made at (`dbuiforms.csv`: 1024 x 768).
const DESIGN: Size = Size::new(1024.0, 768.0);

/// One button: the fixture's key, its label and help strings, its screen event and its rectangle at 1024 x 768.
struct Button {
    key: &'static str,
    label: u32,
    help: u32,
    event: u32,
    rect: [f32; 4],
}

const BUTTONS: [Button; 5] = [
    Button {
        key: "single_player",
        label: 30200,
        help: 8550,
        event: EE_SCREENS_MAIN_SINGLE_PLAYER,
        rect: [312.0, 225.0, 712.0, 308.0],
    },
    Button {
        key: "multiplayer",
        label: 30201,
        help: 8551,
        event: EE_SCREENS_MAIN_MULTI_PLAYER,
        rect: [312.0, 328.0, 712.0, 412.0],
    },
    Button {
        key: "game_tools",
        label: 7108,
        help: 8553,
        event: EE_SCREENS_EDITORS_OPEN,
        rect: [312.0, 432.0, 712.0, 515.0],
    },
    Button {
        key: "game_settings",
        label: 7060,
        help: 8552,
        event: EE_SCREENS_MAIN_GAME_SETTINGS,
        rect: [312.0, 535.0, 712.0, 618.0],
    },
    Button { key: "exit", label: 30203, help: 8599, event: EE_SCREENS_MAIN_EXIT, rect: [312.0, 638.0, 712.0, 721.0] },
];
/// The copyright notice's string (`main_menu_copyright_notice_label`).
const COPYRIGHT: u32 = 7209;

/// The menu's messages.
#[derive(Clone, Debug)]
pub enum Message {
    /// a button's screen event
    Press(u32),
    /// the pointer came over (true) or left (false) button `n`
    Hover(usize, bool),
}

/// The menu's texts, in the game's language (read on the UI thread when the menu opens).
#[derive(Clone, Debug, Default)]
pub struct Texts {
    labels: Vec<String>,
    helps: Vec<String>,
    copyright: String,
    version: String,
}

impl Texts {
    pub fn read(host: &mut impl MenuHost) -> Texts {
        let mut string = |id: u32| String::from_utf8_lossy(&host.string(id)).into_owned();
        let labels = BUTTONS.iter().map(|b| string(b.label)).collect();
        let helps = BUTTONS.iter().map(|b| string(b.help)).collect();
        let copyright = string(COPYRIGHT);
        let version = String::from_utf8_lossy(&host.text(EE_SCREENS_TEXT_VERSION, 0)).into_owned();
        Texts { labels, helps, copyright, version }
    }
}

/// The menu's pictures (`dbuiback.csv` `main_screen_background`: `textures\bkg_title`, 4 x 3 tiles; the buttons'
/// `textures\eegenericbutton_gold`, normal rows 0..84 and pressed rows 85..169, the middle 84..147).
pub struct Assets {
    background: iced_core::image::Handle,
    skin: ButtonSkin,
}

/// The texture `name` (`Data/Textures/<name>.png`, the data root being the working directory).
fn texture(name: &str) -> Result<Rgba, String> {
    let path = format!("Data/Textures/{name}.png");
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    let png =
        ee_base::png::png_to_texture(&[&bytes]).map_err(|e| format!("{path}: {}", String::from_utf8_lossy(&e.0)))?;
    let frame = png.frames.first().ok_or_else(|| format!("{path}: no frame"))?;
    Ok(match frame.channels {
        4 => Rgba { width: frame.width, height: frame.height, pixels: frame.pixels.clone() },
        _ => Rgba::from_rgb(frame.width, frame.height, &frame.pixels),
    })
}

/// Liberation Sans (the game's Tahoma) in a weight.
fn sans(weight: iced_core::font::Weight) -> Font {
    Font { family: iced_core::font::Family::Name("Liberation Sans"), weight, ..Font::DEFAULT }
}

impl Assets {
    /// Pictures for the tests (the retail textures are not in git): a grey gradient background, and a button
    /// texture of the game's layout (the normal frame dark gold, the pressed one brown, the caps lighter).
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        let background = Rgba {
            width: 64,
            height: 48,
            pixels: (0..48u32)
                .flat_map(|y| (0..64u32).flat_map(move |x| [(x * 3) as u8, (y * 4) as u8, 90, 255]))
                .collect(),
        };
        let mut pixels = Vec::with_capacity(256 * 170 * 4);
        for y in 0..170u32 {
            for x in 0..256u32 {
                let base: [u8; 3] = if y < 85 { [120, 100, 30] } else { [90, 60, 30] };
                let cap = !(84..147).contains(&x);
                pixels.extend(base.iter().map(|&c| if cap { c.saturating_add(60) } else { c }));
                pixels.push(255);
            }
        }
        let button = Rgba { width: 256, height: 170, pixels };
        Assets { background: background.handle(), skin: Self::skin(&button) }
    }

    fn skin(button: &Rgba) -> ButtonSkin {
        ButtonSkin {
            normal: ee_iced::skin::Slices::cut(button, 84..147, 0..84),
            pressed: ee_iced::skin::Slices::cut(button, 84..147, 85..169),
            font: sans(iced_core::font::Weight::Bold),
            text_size: 22.0,
            text_color: Color::WHITE,
            focus_color: Color::from_rgb8(236, 201, 8),
        }
    }

    pub fn load() -> Result<Assets, String> {
        let mut tiles = Vec::new();
        for row in 1..=3 {
            for column in 1..=4 {
                tiles.push(texture(&format!("bkg_title_{row}_{column}"))?);
            }
        }
        let background = Rgba::tiles(&tiles, 4).handle();
        let button = texture("eegenericbutton_gold")?;
        let skin = Self::skin(&button);
        Ok(Assets { background, skin })
    }
}

/// The menu: its pictures, texts and the button the pointer is over (its help shows).
pub struct MainMenu {
    assets: Assets,
    texts: Texts,
    help: Option<usize>,
}

/// Button `b`'s rectangle in a menu of `size` (the toolkit's fraction offsets: x with the width, y with the height).
fn button_rect(b: &Button, size: Size) -> Rectangle {
    let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
    let [x0, y0, x1, y1] = b.rect;
    Rectangle { x: x0 * sx, y: y0 * sy, width: (x1 - x0) * sx, height: (y1 - y0) * sy }
}

/// `content` at `x`, `y`, sized `width` x `height` (the layout's pixels) in a full-size layer.
fn place<'a, R: UiRenderer + 'a>(
    content: impl Into<Element<'a, Message, R>>,
    x: f32,
    y: f32,
    width: Length,
    height: Length,
) -> Element<'a, Message, R> {
    column![Space::new().height(y), row![Space::new().width(x), container(content).width(width).height(height)]].into()
}

impl MainMenu {
    pub fn new(assets: Assets, texts: Texts) -> MainMenu {
        MainMenu { assets, texts, help: None }
    }

    /// The texts again (the menu opened again; the language or version may differ).
    pub fn set_texts(&mut self, texts: Texts) {
        self.texts = texts;
        self.help = None;
    }

    /// A message that stays on this side (the pointer over a button); a screen event goes to the caller.
    pub fn update(&mut self, message: Message) -> Option<u32> {
        match message {
            Message::Press(event) => Some(event),
            Message::Hover(n, true) => {
                self.help = Some(n);
                None
            }
            Message::Hover(n, false) => {
                if self.help == Some(n) {
                    self.help = None;
                }
                None
            }
        }
    }

    /// The menu laid out at `size` (`R`: the game's renderer, or a test's).
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let mut layers: Vec<Element<'_, Message, R>> = vec![iced_widget::image(self.assets.background.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced_core::ContentFit::Fill)
            .into()];
        let mut skin = self.assets.skin.clone();
        skin.text_size = 20.0 * sy;
        for (n, b) in BUTTONS.iter().enumerate() {
            let label = self.texts.labels.get(n).cloned().unwrap_or_default();
            let r = button_rect(b, size);
            let button = SkinnedButton::new(skin.clone(), b.key, label)
                .on_press(Message::Press(b.event))
                .on_hover(move |over| Message::Hover(n, over));
            layers.push(place(button, r.x, r.y, Length::Fixed(r.width), Length::Fixed(r.height)));
        }
        let small =
            |s: &str, size: f32, weight| text(s.to_owned()).size(size * sy).font(sans(weight)).color(Color::WHITE);
        layers.push(place(
            small(&self.texts.version, 11.0, iced_core::font::Weight::Bold),
            5.0 * sx,
            3.0 * sy,
            Length::Fixed(349.0 * sx),
            Length::Shrink,
        ));
        layers.push(place(
            container(small(&self.texts.copyright, 10.0, iced_core::font::Weight::Normal)).center_x(Length::Fill),
            0.0,
            755.0 * sy,
            Length::Fill,
            Length::Shrink,
        ));
        if let Some(help) = self.help.and_then(|n| self.texts.helps.get(n)).filter(|h| !h.is_empty()) {
            let label = container(
                text(help.clone()).size(11.0 * sy).font(sans(iced_core::font::Weight::Normal)).color(Color::BLACK),
            )
            .padding([1.0 * sy, 4.0 * sx])
            .style(|_| container::Style {
                background: Some(Color::from_rgb8(233, 218, 187).into()),
                ..Default::default()
            });
            layers.push(place(label, 0.0, 721.0 * sy, Length::Shrink, Length::Shrink));
        }
        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

#[cfg(test)]
#[path = "main_menu_tests.rs"]
mod tests;
