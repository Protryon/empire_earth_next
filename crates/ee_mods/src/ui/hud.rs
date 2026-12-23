//! What mods add to the panels of a running game: alerts above the mini map, buttons in the top bar, and items of the
//! panels' lists that they hide. It is this machine's screen alone; the game draws it.

use super::Picture;
use crate::things::{Arg, Done, Key, RowRef, Things};

/// The items of the list "resources", in the bar's order.
pub const RESOURCES: [&str; 6] = ["food", "wood", "stone", "gold", "iron", "population"];

/// A line of the panels that goes on with the mods' buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// The alerts above the mini map, from right to left: each shows while it is raised.
    Alerts,
    /// The buttons at the left of the top bar, from left to right.
    TopBar,
}

impl Line {
    /// The game's last button in the line, which a mod's is a copy of: the civilization builder's.
    fn source(self) -> &'static str {
        match self {
            Line::Alerts => "SRM Large Civ Builder Alert*",
            Line::TopBar => "SRMCiv Selector/Builder*",
        }
    }
}

/// A mod's button in a line.
#[derive(Clone, Debug, PartialEq)]
pub struct LineButton {
    pub name: String,
    pub line: Line,
    /// What it looks like as it is, and pressed.
    pub pictures: [Picture; 2],
    /// The number of the string shown under the pointer; 0: none.
    pub help: u32,
    /// The sound of a press, by its file.
    pub sound: String,
    /// How long a blink fades in, in milliseconds.
    pub blink_rate: u64,
}

/// How a button of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonNow {
    pub shown: bool,
    pub blinking: bool,
}

/// What the mods made of the panels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HudNow {
    /// The mods' buttons, by their places among [`super::Made::line_buttons`].
    pub buttons: Vec<ButtonNow>,
    /// Which of [`RESOURCES`] are hidden.
    pub hidden: [bool; RESOURCES.len()],
}

impl HudNow {
    /// As a game begins: no alert is raised, every item shows.
    pub(crate) fn new(buttons: &[LineButton]) -> HudNow {
        let now = |b: &LineButton| ButtonNow { shown: b.line == Line::TopBar, blinking: false };
        HudNow { buttons: buttons.iter().map(now).collect(), hidden: Default::default() }
    }

    pub(crate) fn show_item(&mut self, list: &str, item: &str, shown: bool) -> Done<()> {
        if list != "resources" {
            return Err(format!("there is no list \"{list}\" (the lists: resources)"));
        }
        let at = RESOURCES.iter().position(|name| *name == item).ok_or_else(|| {
            format!("the list \"{list}\" has no item \"{item}\" (its items: {})", RESOURCES.join(", "))
        })?;
        self.hidden[at] = !shown;
        Ok(())
    }
}

/// A button that a script made.
#[derive(Clone, Copy, Debug)]
pub(super) struct LineRow {
    pub line: Line,
    pub row: RowRef,
}

impl Things {
    /// `ee.ui.alert("Name", { art = "texture", rect = {l, t, r, b}, pressed_art = ..., pressed_rect = ..., tip = "key" })`
    /// and `ee.ui.top_button`, whose art may be left out.
    pub(crate) fn add_line_button(&mut self, line: Line, name: &str, block: &Arg) -> Done<()> {
        let Arg::Table(entries) = block else { return Err("takes a table, { art = \"...\", ... }".to_string()) };
        let entry = |name: &str| {
            entries.iter().find(|(key, _)| matches!(key, Key::Name(n) if n == name)).map_or(&Arg::Nil, |(_, v)| v)
        };
        let mut row: Vec<(Key, Arg)> = Vec::new();
        let mut set = |field: &str, value: Arg| row.push((Key::Name(field.to_string()), value));
        set("based_on", Arg::Text(line.source().as_bytes().to_vec()));
        match entry("art").text() {
            Some(art) => {
                let pressed = entry("pressed_art").text().unwrap_or_else(|| art.clone());
                let rect = |field: &str| {
                    let place = super::art::numbers::<4>(entry(field));
                    place.filter(|p| p.iter().all(|n| n.fract() == 0.0)).ok_or_else(|| {
                        format!("{field} is the picture's place on its art, {{left, top, right, bottom}}, in pixels")
                    })
                };
                let normal = rect("rect")?;
                let pressed_rect = if *entry("pressed_rect") == Arg::Nil { normal } else { rect("pressed_rect")? };
                for (look, art, rect) in [("normal", art, normal), ("pressed", pressed, pressed_rect)] {
                    set(&format!("{look}_file_name"), Arg::Text(texture_path(&art).into_bytes()));
                    for (side, at) in ["left", "top", "right", "bottom"].iter().zip(rect) {
                        set(&format!("{look}_{side}"), Arg::Number(at.into()));
                    }
                }
            }
            None if *entry("art") == Arg::Nil && line == Line::TopBar => {}
            None => return Err("art names the texture it shows".to_string()),
        }
        let tip = if *entry("tip") == Arg::Nil { Arg::Number(0.0) } else { entry("tip").clone() };
        set("string_table_id", tip);
        let row = self.screen_row(super::CONTROLS, name, row)?;
        self.declared.screens.line_buttons.push(LineRow { line, row });
        Ok(())
    }
}

/// A texture as the tables name one: a script may leave its folder out.
fn texture_path(name: &str) -> String {
    const FOLDER: &str = "textures\\";
    let has_folder = name.get(..FOLDER.len()).is_some_and(|start| start.eq_ignore_ascii_case(FOLDER));
    if has_folder {
        name.to_string()
    } else {
        format!("{FOLDER}{name}")
    }
}
