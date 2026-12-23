//! A control that a mod draws itself: a list of layers, each a piece of a texture, a picture of the game's, a text or a
//! place that answers the pointer. They are laid in the control's own units, the pixels of its form's design, or the
//! window's when the script says so, and cut at the control's edges.

use super::{take, Area};
use crate::table::{ModTable, Value};
use crate::things::{whole_list, Arg, Done, Key, RowRef, Things};
use std::collections::BTreeMap;

pub(super) const BUTTONS: &str = "dbbuttons";

/// What a mod draws in a control.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Art {
    /// Its layers are laid in the window's pixels, whatever its form's scale.
    pub pixels: bool,
    /// The slider that the mouse's wheel moves over it.
    pub wheel: Option<String>,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub shape: Shape,
    /// What `ee.ui.fill` names it by.
    pub name: String,
    /// The part of the art that it is of (`ee.ui.art`).
    pub part: String,
    /// Its top left, from the control's.
    pub at: [f32; 2],
    /// None: the size of what it shows.
    pub size: Option<[f32; 2]>,
    pub color: [f32; 3],
    pub opacity: f32,
    /// 1: as it is; 0: grey.
    pub saturation: f32,
    /// How much of its width shows, from the left. What it shows ends there with its own right end.
    pub fill: f32,
    /// Only the ellipse inside it is drawn.
    pub round: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// The texture's pixels: left, top, right, bottom. From right to left it is drawn mirrored, from bottom to top
    /// upside down.
    Texture {
        texture: String,
        cut: [f32; 4],
    },
    Cell(Cell),
    Text(String),
    /// A place that a click names; the text is shown under the pointer.
    Area {
        name: String,
        tip: String,
    },
}

/// The picture of one of the game's buttons.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub texture: String,
    pub column: i64,
    pub row: i64,
}

/// The picture of what: a unit, a technology, a button, or a button's number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Thing {
    Row(RowRef),
    Button(i64),
}

/// The layers that show a picture of the game's, by their places. The scripts may change what they show until all of
/// them have run.
pub(crate) type Pictured = Vec<(usize, Thing)>;

impl Layer {
    /// The size of what it shows: a text's is known by who draws it.
    pub fn extent(&self) -> [f32; 2] {
        let own = match &self.shape {
            Shape::Texture { cut: [left, top, right, bottom], .. } => [(right - left).abs(), (bottom - top).abs()],
            _ => [0.0; 2],
        };
        self.size.map_or(own, |size| size.map(|n| n.max(0.0)))
    }

    /// Where it lies in the window: on whole pixels, so that pieces laid edge to edge meet.
    pub fn area(&self, control: Area, unit: f32, scroll: [f32; 2]) -> Area {
        let [width, height] = self.extent();
        let (x, y) = (self.at[0] - scroll[0], self.at[1] - scroll[1]);
        let at = |start: f32, along: f32| (start + along * unit + 0.5).floor();
        [at(control[0], x), at(control[1], y), at(control[0], x + width), at(control[1], y + height)]
    }
}

pub(super) fn holds(area: Area, (x, y): (f32, f32)) -> bool {
    x >= area[0] && x < area[2] && y >= area[1] && y < area[3]
}

/// The place of a point that answers a click there: the last one laid over it.
pub(super) fn area_at(layers: &[Layer], point: (f32, f32), place: impl Fn(&Layer) -> Area) -> Option<&Layer> {
    layers.iter().rev().find(|l| matches!(l.shape, Shape::Area { .. }) && holds(place(l), point))
}

/// The picture of a thing, by the button that it has.
pub(super) fn cell_of(tables: &BTreeMap<&'static str, ModTable>, thing: &Thing) -> Option<Cell> {
    let buttons = tables.get(BUTTONS)?;
    let button = match thing {
        Thing::Button(n) => usize::try_from(*n).ok()?,
        Thing::Row(row) => {
            let table = tables.get(row.kind.get().table)?;
            let place = table.find_serial(row.serial)?;
            if row.kind.get().table == BUTTONS {
                place
            } else {
                usize::try_from(table.number(place, "mButton")).ok()?
            }
        }
    };
    let (file, _) = buttons.find_name("mFileName").filter(|_| button < buttons.rows.len())?;
    let Ok(Value::Text(texture)) = buttons.get(button, file, 0) else { return None };
    let texture = String::from_utf8_lossy(&texture).into_owned();
    let place = |field| buttons.number(button, field);
    (!texture.is_empty()).then(|| Cell { texture, column: place("mColumn"), row: place("mRow") })
}

/// A list of so many numbers.
pub(super) fn numbers<const N: usize>(value: &Arg) -> Option<[f32; N]> {
    let Arg::Table(entries) = value else { return None };
    let list = whole_list(entries)?;
    let number = |v: &&Arg| if let Arg::Number(n) = v { Some(*n as f32) } else { None };
    list.iter().map(number).collect::<Option<Vec<_>>>()?.try_into().ok()
}

impl Things {
    /// What a picture is of, as `ee.ui.picture` and a layer take it.
    pub(super) fn pictured(&mut self, value: &Arg) -> Done<Thing> {
        match value {
            Arg::Number(n) if n.trunc() == *n && *n >= 0.0 => Ok(Thing::Button(*n as i64)),
            Arg::Row(row) => {
                let table = row.kind.get().table;
                if ![BUTTONS, crate::database::UNITS, crate::database::TECH_TREE].contains(&table) {
                    let word = row.kind.get().word;
                    return Err(format!("a unit, a technology or a button has a picture, not a {word}"));
                }
                Ok(Thing::Row(*row))
            }
            _ => Err("a picture is a unit, a technology, a button or a button's number".to_string()),
        }
    }

    /// The picture as the tables have it now.
    pub(super) fn cell(&mut self, thing: Thing) -> Done<Cell> {
        for table in [BUTTONS, crate::database::UNITS, crate::database::TECH_TREE] {
            self.db.open(table)?;
        }
        cell_of(&self.db.tables, &thing).ok_or_else(|| match thing {
            Thing::Button(n) => format!("there is no button {n} with a picture"),
            Thing::Row(row) => format!("this {} has no picture", row.kind.get().word),
        })
    }

    /// `ee.ui.control`'s art: the layers, with the control's options among them by name.
    pub(super) fn read_art(&mut self, value: &Arg) -> Done<(Art, Pictured)> {
        let Arg::Table(entries) = value else { return Err("art is a list of layers".to_string()) };
        let mut entries = entries.clone();
        let pixels = !matches!(take(&mut entries, "pixels"), Arg::Nil | Arg::Bool(false));
        let wheel = match take(&mut entries, "wheel") {
            Arg::Nil => None,
            name => Some(self.screen_name(&name, "art's wheel, a slider,")?),
        };
        let mut pictured = Pictured::new();
        let layers = self.read_layers(&Arg::Table(entries), "", &mut pictured)?;
        Ok((Art { pixels, wheel, layers }, pictured))
    }

    /// A list of layers for a part of an art.
    pub(super) fn read_layers(&mut self, value: &Arg, part: &str, pictured: &mut Pictured) -> Done<Vec<Layer>> {
        let entries = if let Arg::Table(entries) = value { whole_list(entries) } else { None };
        let entries = entries.ok_or("art is a list of layers")?;
        let mut layers = Vec::with_capacity(entries.len());
        for (at, entry) in entries.into_iter().enumerate() {
            let Arg::Table(entry) = entry else { return Err("art is a list of layers, each a table".to_string()) };
            layers.push(self.read_layer(entry.clone(), part, |thing| pictured.push((at, thing)))?);
        }
        Ok(layers)
    }

    fn read_layer(&mut self, mut entry: Vec<(Key, Arg)>, part: &str, mut picture_of: impl FnMut(Thing)) -> Done<Layer> {
        let mut get = |name: &str| take(&mut entry, name);
        let text = |value: Arg, name: &str| match value {
            Arg::Nil => Ok(None),
            Arg::Number(n) => Ok(Some(n.to_string())),
            value => value.text().map(Some).ok_or_else(|| format!("a layer's {name} is a text")),
        };
        let some = |value: Arg, name: &str| text(value, name).map(|t| t.filter(|t| !t.is_empty()));
        let (texture, shown, area) =
            (some(get("texture"), "texture")?, some(get("text"), "text")?, some(get("area"), "area")?);
        let (picture, tip, name) = (get("picture"), get("tip"), get("name"));
        let (cut, size) = (get("rect"), get("size"));
        let size = match size {
            Arg::Nil => None,
            value => Some(numbers::<2>(&value).ok_or("a layer's size is 2 numbers")?),
        };
        let shape = match (texture, shown, area, picture) {
            (Some(texture), None, None, Arg::Nil) => {
                if cut == Arg::Nil {
                    return Err("a layer of a texture has its rect, {left, top, right, bottom}".to_string());
                }
                let cut = numbers::<4>(&cut).ok_or("a layer's rect is 4 numbers")?;
                Shape::Texture { texture, cut }
            }
            (None, Some(text), None, Arg::Nil) => Shape::Text(text),
            (None, None, Some(name), Arg::Nil) => {
                size.ok_or("an area has its size, {width, height}")?;
                Shape::Area { name, tip: text(tip, "tip")?.unwrap_or_default() }
            }
            (None, None, None, picture) if picture != Arg::Nil => {
                size.ok_or("a layer of a picture has its size, {width, height}")?;
                picture_of(self.pictured(&picture)?);
                Shape::Cell(Cell::default())
            }
            _ => {
                return Err(
                    "a layer is one of a texture (texture = \"name\"), a picture, a text or an area".to_string()
                );
            }
        };
        let list = |value: Arg, name: &str, none: [f32; 3]| match value {
            Arg::Nil => Ok(none),
            value => numbers::<3>(&value).ok_or_else(|| format!("a layer's {name} is 3 numbers")),
        };
        let number = |value: Arg, name: &str| match value {
            Arg::Nil => Ok(1.0),
            Arg::Number(n) => Ok(n as f32),
            _ => Err(format!("a layer's {name} is a number")),
        };
        Ok(Layer {
            shape,
            name: text(name, "name")?.unwrap_or_default(),
            part: part.to_string(),
            at: match get("at") {
                Arg::Nil => [0.0; 2],
                value => numbers::<2>(&value).ok_or("a layer's at is 2 numbers")?,
            },
            size,
            color: list(get("color"), "color", [1.0; 3])?,
            opacity: number(get("opacity"), "opacity")?,
            saturation: number(get("saturation"), "saturation")?,
            fill: number(get("fill"), "fill")?.clamp(0.0, 1.0),
            round: !matches!(get("round"), Arg::Nil | Arg::Bool(false)),
        })
    }
}
