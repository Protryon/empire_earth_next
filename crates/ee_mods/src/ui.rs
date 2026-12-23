//! `ee.ui`: the screens that mods make (docs/MODS.md "Screens"). A mod's screen is a row of the interface's tables, a
//! copy of one of the game's that the script changes, as in OpenEE64: `ee.ui.form` makes a form, `ee.ui.control` puts a
//! control on it. The game's own forms and controls are no more than what these are copies of: its screens are not made
//! from the tables any more, so a script cannot change them. It can follow a form of the game's: hear when that opens
//! and closes.
//!
//!   ui          the forms and controls that the scripts make, and what the game draws them by
//!   ui/art      a control that a mod draws from pieces of textures
//!   ui/hud      what mods add to the panels of a running game
//!   ui/screens  the forms that are open, and how their controls are now
//!   ui/ops      the functions of `ee.ui`

pub mod art;
pub mod hud;
pub(crate) mod ops;
pub mod screens;

use crate::database::Database;
use crate::kinds::{KindId, KINDS};
use crate::strings::Strings;
use crate::table::ModTable;
use crate::things::{Arg, Done, Key, RowRef, Things};
use art::{Art, Pictured};
use hud::{LineButton, LineRow};

/// The type of a control that a mod draws itself, above the game's own types (OpenEE64's number).
const ART: i64 = 0x7e01;

const FORMS: &str = "dbuiforms";
const CONTROLS: &str = "dbuicontrols";
const BACKGROUNDS: &str = "dbuiback";
const FONTS: &str = "dbuifonts";

/// Where an edge lies, as the interface's tables say it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// So far after the window's left or top edge, in the form's pixels.
    After(f32),
    /// Before the window's right or bottom edge.
    Before(f32),
    /// After the window's middle; before it when it is less than 0.
    Middle(f32),
    /// A part of the screen as the form is designed.
    Part(f32),
    /// After the left or top edge of the thing itself.
    Size(f32),
}

impl Default for Edge {
    fn default() -> Self {
        Edge::After(0.0)
    }
}

impl Edge {
    fn read(number: i64, at: f32) -> Edge {
        match number {
            1 => Edge::Middle(at),
            2 => Edge::Middle(-at),
            3 => Edge::Before(at),
            4 => Edge::Part(at),
            5 => Edge::Size(at),
            _ => Edge::After(at),
        }
    }
}

/// The edges of a form, a control or a background.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub left: Edge,
    pub right: Edge,
    pub top: Edge,
    pub bottom: Edge,
}

/// A rectangle of the window: its left, top, right and bottom.
pub type Area = [f32; 4];

/// A window, and the size that a form was designed at. The form keeps its shape: its design lies in the middle of the
/// window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub width: f32,
    pub height: f32,
    pub designed: (f32, f32),
}

impl Window {
    /// How many of the window's pixels one of the form's is.
    pub fn scale(&self) -> f32 {
        (self.width / self.designed.0).min(self.height / self.designed.1)
    }

    pub fn area(&self, place: &Place) -> Area {
        let scale = self.scale();
        let along = |start: Edge, end: Edge, window: f32, designed: f32| {
            let design = designed * scale;
            let at = |edge: Edge, start: f32| match edge {
                Edge::After(n) => n * scale,
                Edge::Before(n) => window - n * scale,
                Edge::Middle(n) => window / 2.0 + n * scale,
                Edge::Part(n) => (window - design) / 2.0 + n * design,
                Edge::Size(n) => start + n * scale,
            };
            let start = at(start, 0.0);
            (start, at(end, start).max(start))
        };
        let (left, right) = along(place.left, place.right, self.width, self.designed.0);
        let (top, bottom) = along(place.top, place.bottom, self.height, self.designed.1);
        [left, top, right, bottom]
    }
}

/// A form that a mod made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    pub name: String,
    pub place: Place,
    /// The size that it was designed at.
    pub designed: (f32, f32),
    /// How many groups its controls are of.
    pub groups: i64,
    /// How long the pointer rests before a control's help shows, in milliseconds.
    pub help_delay: f32,
    /// In the order they are drawn.
    pub backgrounds: Vec<Background>,
}

impl Form {
    /// Where it lies in the window. A form that covers the screen as it was designed covers the window too, whatever
    /// the window's shape; any other keeps its own.
    pub fn area(&self, window: &Window) -> Area {
        let stretched = Window { designed: (window.width, window.height), ..*window }.area(&self.place);
        let [left, top, right, bottom] = stretched;
        if left <= 0.0 && top <= 0.0 && right >= window.width && bottom >= window.height {
            return stretched;
        }
        window.area(&self.place)
    }
}

/// What a form is drawn on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Background {
    pub place: Place,
    pub kind: BackgroundKind,
    /// A texture's name as the tables have one.
    pub texture: String,
    /// The texture's pixels: left, top, right, bottom.
    pub cut: [i64; 4],
    pub opacity: f32,
    pub color: [u8; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BackgroundKind {
    /// Its colour.
    Plain,
    /// A part of its texture, over all of it.
    #[default]
    Picture,
    /// Textures side by side: `_1_1`, `_1_2`, ... after the name.
    Grid { columns: u32, rows: u32 },
    /// A part of its texture, so many times across and down.
    Repeated { across: f32, down: f32 },
    /// The game's framed panel: whether its corners are the large ones.
    Panel { large_corners: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlKind {
    #[default]
    Picture,
    Button {
        blinks: bool,
        /// Its pictures are cut in three: the left and right ends keep their shape, the middle between the cut's sides
        /// stretches.
        stretches: bool,
    },
    CheckBox,
    /// One of its form's radio buttons of a group is on.
    Radio,
    Label,
    /// A label of several lines.
    Text,
    EditBox {
        numbers: bool,
    },
    Slider {
        upright: bool,
    },
    /// The form's tool tip. Nothing of it is drawn: the help shows at the pointer, as on the game's own screens.
    ToolTip,
    Art,
}

impl ControlKind {
    /// The kind that a row's `control_type` says; None for one that this game draws nothing of.
    fn read(number: i64) -> Option<ControlKind> {
        Some(match number {
            0 => ControlKind::Picture,
            1 | 28 | 31 => ControlKind::Button { blinks: false, stretches: number == 28 },
            27 => ControlKind::Button { blinks: true, stretches: false },
            2 => ControlKind::CheckBox,
            11 | 12 => ControlKind::Radio,
            15 | 20 => ControlKind::Label,
            16 | 21 => ControlKind::Text,
            6 => ControlKind::EditBox { numbers: true },
            8 => ControlKind::EditBox { numbers: false },
            0x11 => ControlKind::Slider { upright: false },
            0x12 => ControlKind::Slider { upright: true },
            24 | 25 => ControlKind::ToolTip,
            ART => ControlKind::Art,
            _ => return None,
        })
    }

    pub fn shows_text(self) -> bool {
        !matches!(self, ControlKind::Picture | ControlKind::Slider { .. } | ControlKind::ToolTip | ControlKind::Art)
    }
}

/// A font, as a row of dbuifonts has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Font {
    pub serif: bool,
    pub size: u32,
    pub bold: bool,
    pub shadow: bool,
    /// It grows and shrinks with the window.
    pub scales: bool,
}

/// A part of a texture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    /// The texture's name as the tables have one.
    pub texture: String,
    /// Its pixels: left, top, right, bottom.
    pub cut: [i64; 4],
}

/// A control that a mod made, as it is when its form opens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Control {
    pub name: String,
    /// Its form, by its place among [`Made::forms`].
    pub form: usize,
    pub kind: ControlKind,
    pub place: Place,
    pub group: i64,
    pub shown: bool,
    pub checked: bool,
    pub text: String,
    /// Shown under the pointer.
    pub help: String,
    pub font: Font,
    /// 0 left, 1 in the middle, any other right.
    pub align: i64,
    pub color: [u8; 3],
    /// The text's colour under the pointer.
    pub focus: [u8; 3],
    /// A label's text has its colour behind it alone, not all of the control.
    pub fits: bool,
    pub border: f32,
    /// The colour behind it.
    pub behind: [u8; 3],
    pub behind_opacity: f32,
    /// What it looks like as it is, pressed, and under the pointer.
    pub pictures: [Picture; 3],
    /// The sound of a press, by its file.
    pub sound: String,
    /// A slider's least value, its greatest, its value, and what a turn of the wheel moves it.
    pub range: [i64; 4],
    /// How many characters an edit box holds; 0: any number.
    pub longest: usize,
    pub art: Option<Art>,
}

/// The mods' forms and controls, in the order the scripts made them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    pub forms: Vec<Form>,
    pub controls: Vec<Control>,
    /// Those in the lines of a game's panels.
    pub line_buttons: Vec<LineButton>,
    /// The game's own forms whose events the mods hear.
    pub followed: Vec<GameForm>,
}

/// One of the game's own forms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameForm {
    pub name: String,
    /// Its place in dbuiforms, which is what the game knows it by.
    pub id: u32,
}

impl Made {
    pub fn is_empty(&self) -> bool {
        self.forms.is_empty() && self.line_buttons.is_empty() && self.followed.is_empty()
    }

    pub fn game_form(&self, name: &str) -> Option<usize> {
        self.followed.iter().position(|f| f.name.eq_ignore_ascii_case(name))
    }

    pub fn form(&self, name: &str) -> Option<usize> {
        self.forms.iter().position(|f| f.name.eq_ignore_ascii_case(name))
    }

    pub fn control(&self, name: &str) -> Option<usize> {
        self.controls.iter().position(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn line_button(&self, name: &str) -> Option<usize> {
        self.line_buttons.iter().position(|b| b.name.eq_ignore_ascii_case(name))
    }
}

/// The rows that scripts made with `ee.ui`.
#[derive(Clone, Debug, Default)]
pub struct Rows {
    forms: Vec<(RowRef, Vec<RowRef>)>,
    controls: Vec<ControlRow>,
    line_buttons: Vec<LineRow>,
}

#[derive(Clone, Debug)]
struct ControlRow {
    row: RowRef,
    form: usize,
    art: Option<Art>,
    /// The pictures of units, technologies and buttons in it.
    pictured: Pictured,
}

fn kind_of(table: &str) -> KindId {
    KindId(KINDS.iter().position(|k| k.table == table).expect("a kind of the table"))
}

/// The entry `name` of a block, taken out of it.
fn take(block: &mut Vec<(Key, Arg)>, name: &str) -> Arg {
    let at = block.iter().position(|(key, _)| matches!(key, Key::Name(n) if n == name));
    at.map_or(Arg::Nil, |at| block.remove(at).1)
}

impl Things {
    /// The name of a form or a control: a text, or the thing itself.
    pub(crate) fn screen_name(&mut self, value: &Arg, what: &str) -> Done<String> {
        match value {
            Arg::Row(row) if [FORMS, CONTROLS].contains(&row.kind.get().table) => self.row_name(*row),
            _ => value.text().ok_or_else(|| format!("{what} is named by its name, a text")),
        }
    }

    /// Runs `make` over a table without marking it as changed: the rows it makes are in no table of the game's.
    fn aside<R>(&mut self, table: &'static str, make: impl FnOnce(&mut Self) -> Done<R>) -> Done<R> {
        let changed = self.db.open(table)?.changed;
        let made = make(self);
        self.db.open(table)?.changed = changed;
        made
    }

    /// A copy of a row for a mod's screen.
    fn screen_row(&mut self, table: &'static str, name: &str, block: Vec<(Key, Arg)>) -> Done<RowRef> {
        let kind = kind_of(table);
        let word = kind.get().word;
        if self.find(kind, name)?.is_some() {
            return Err(format!("there is a {word} \"{name}\" already"));
        }
        if !block.iter().any(|(key, _)| matches!(key, Key::Name(n) if n == "based_on")) {
            return Err(format!("based_on names the {word} it is a copy of"));
        }
        self.aside(table, |things| {
            let row = things.make(kind, name, &Arg::Table(block))?;
            let t = things.table(kind)?;
            let place = t.find_serial(row.serial).expect("just made");
            t.rows[place].is_screen = true;
            Ok(row)
        })
    }

    /// `ee.ui.form("Name", { based_on = "...", ... })`: a copy of a form with nothing on it but its backgrounds.
    pub(crate) fn add_form(&mut self, name: &str, block: &Arg) -> Done<()> {
        let Arg::Table(block) = block else { return Err("takes a table, { based_on = \"...\" }".to_string()) };
        let source = block.iter().find(|(key, _)| matches!(key, Key::Name(n) if n == "based_on"));
        let source = source.map_or(Arg::Nil, |(_, value)| value.clone());
        let source = self.screen_name(&source, "based_on: the form it is a copy of")?;
        let row = self.screen_row(FORMS, name, block.clone())?;
        let forms = self.db.open(FORMS)?;
        let source = forms.find_row(&source).expect("the copy was made") as i64;
        let place = forms.find_serial(row.serial).expect("just made") as i64;
        let backgrounds = self.aside(BACKGROUNDS, |things| {
            let kind = kind_of(BACKGROUNDS);
            let t = things.table(kind)?;
            let mut made = Vec::new();
            for from in (0..t.rows.len()).filter(|&i| t.number(i, "mFormID") == source).collect::<Vec<_>>() {
                let own = format!("{name}: {}", t.row_name(from));
                let at = t.add_row(from);
                t.rows[at].is_screen = true;
                t.set_number(at, "mFormID", place);
                let (field, _) = t.find_name("mName").expect("a background has a name");
                t.set(at, field, 0, &crate::table::Value::Text(own.into_bytes()))?;
                made.push(RowRef { kind, serial: t.rows[at].serial });
            }
            Ok(made)
        });
        self.aside(FORMS, |things| {
            things.db.open(FORMS)?.set_number(place as usize, "mControlCount", 0);
            Ok(())
        })?;
        self.declared.screens.forms.push((row, backgrounds?));
        Ok(())
    }

    /// The place among the mods' forms of the form that a control goes on: the one named, else its source's.
    fn form_of(&mut self, form: &Arg, control: &Arg) -> Done<usize> {
        if *form == Arg::Nil {
            let name = self.screen_name(control, "based_on: the control it is a copy of")?;
            let row = self.find(kind_of(CONTROLS), &name)?;
            let source = self.declared.screens.controls.iter().find(|c| Some(c.row) == row).map(|c| c.form);
            return source.ok_or_else(|| {
                format!("form names the form it goes on, one of ee.ui.form's (\"{name}\" is on one of the game's own)")
            });
        }
        let name = self.screen_name(form, "form: the form it goes on")?;
        let row = self.find(kind_of(FORMS), &name)?.ok_or_else(|| format!("there is no form \"{name}\""))?;
        self.declared.screens.forms.iter().position(|(r, _)| *r == row).ok_or_else(|| {
            format!(
                "the form \"{name}\" is the game's own, which this game does not make from the tables: a control goes \
                     on a form of ee.ui.form's"
            )
        })
    }

    /// `ee.ui.control("Name", { based_on = "...", form = "...", ... })`: a copy of a control on a mod's form.
    pub(crate) fn add_control(&mut self, name: &str, block: &Arg) -> Done<()> {
        let Arg::Table(block) = block else { return Err("takes a table, { based_on = \"...\" }".to_string()) };
        let mut block = block.clone();
        let (form, art) = (take(&mut block, "form"), take(&mut block, "art"));
        let source = take(&mut block, "based_on");
        let form = self.form_of(&form, &source)?;
        let (art, pictured) = if art == Arg::Nil {
            (None, Pictured::new())
        } else {
            let (art, pictured) = self.read_art(&art)?;
            (Some(art), pictured)
        };
        if source != Arg::Nil {
            block.push((Key::Name("based_on".to_string()), source));
        }
        if art.is_some() {
            take(&mut block, "control_type");
            block.push((Key::Name("control_type".to_string()), Arg::Number(ART as f64)));
        }
        let (form_row, _) = self.declared.screens.forms[form];
        let forms = self.db.open(FORMS)?;
        let place = forms.find_serial(form_row.serial).ok_or("its form was removed")?;
        let groups = forms.number(place, "mControlGroupCount");
        let on_form = self.declared.screens.controls.iter().filter(|c| c.form == form).count() as i64;
        let row = self.screen_row(CONTROLS, name, block)?;
        self.aside(CONTROLS, |things| {
            let t = things.db.open(CONTROLS)?;
            let at = t.find_serial(row.serial).expect("just made");
            t.set_number(at, "mFormID", place as i64);
            t.set_number(at, "mFormIndex", on_form);
            Ok(())
        })?;
        if let Err(why) = self.check_control(row, groups) {
            // (as if it had never been)
            let t = self.db.open(CONTROLS)?;
            t.rows.retain(|r| r.serial != row.serial);
            return Err(why);
        }
        self.declared.screens.controls.push(ControlRow { row, form, art, pictured });
        Ok(())
    }

    fn check_control(&mut self, row: RowRef, groups: i64) -> Done<()> {
        let t = self.db.open(CONTROLS)?;
        let at = t.find_serial(row.serial).expect("just made");
        let (group, kind) = (t.number(at, "mGroup"), t.number(at, "mControlType"));
        if !(0..groups).contains(&group) {
            return Err(format!(
                "its group is {group}, and its form has {groups} groups (the form's control_group_count)"
            ));
        }
        if ControlKind::read(kind).is_none() {
            return Err(format!(
                "this game draws no control of the type {kind} on a mod's form (it draws pictures 0, buttons 1 and 27, \
                 check boxes 2, radio buttons 11, labels 15 and 16, edit boxes 6 and 8, sliders 17 and 18, tool tips \
                 24, and art)"
            ));
        }
        Ok(())
    }
}

/// A row's fields by the layout's names.
struct Record<'a> {
    table: &'a ModTable,
    row: usize,
}

impl Record<'_> {
    fn whole(&self, layout: &str) -> i64 {
        self.table.number(self.row, layout)
    }

    fn number(&self, layout: &str) -> f32 {
        let f = self.table.spec.find_field(layout);
        f.map_or(0.0, |f| crate::table::read_number(&self.table.rows[self.row].record, f, 0) as f32)
    }

    fn text(&self, layout: &str) -> String {
        let field = self.table.find_name(layout).map(|(field, _)| self.table.get(self.row, field, 0));
        match field {
            Some(Ok(crate::table::Value::Text(text))) => String::from_utf8_lossy(&text).into_owned(),
            _ => String::new(),
        }
    }

    fn colour(&self, fields: [&str; 3]) -> [u8; 3] {
        fields.map(|f| self.whole(f).clamp(0, 255) as u8)
    }

    fn place(&self) -> Place {
        let edge = |kind: &str, at: &str| Edge::read(self.whole(kind), self.number(at));
        Place {
            left: edge("mLeftOffsetType", "mLeftOffset"),
            right: edge("mRightOffsetType", "mRightOffset"),
            top: edge("mTopOffsetType", "mTopOffset"),
            bottom: edge("mBottomOffsetType", "mBottomOffset"),
        }
    }

    fn picture(&self, texture: &str, sides: [&str; 4]) -> Picture {
        Picture { texture: self.text(texture), cut: sides.map(|side| self.whole(side)) }
    }

    fn normal_picture(&self) -> Picture {
        self.picture("mNormalFileName", ["mNormalLeft", "mNormalTop", "mNormalRight", "mNormalBottom"])
    }

    fn pressed_picture(&self) -> Picture {
        self.picture("mPressedFileName", ["mPressedLeft", "mPressedTop", "mPressedRight", "mPressedBottom"])
    }
}

/// The game's own forms among the ones that the handlers name.
pub(crate) fn follow(db: &mut Database, made: &mut Made, asked: &[ops::Asked]) -> Done<()> {
    for name in asked.iter().filter(|h| h.word.is_form()).map(|h| &h.target) {
        if made.form(name).is_some() || made.game_form(name).is_some() {
            continue;
        }
        let forms = db.open(FORMS)?;
        if let Some(place) = forms.find_row(name).filter(|&place| !forms.rows[place].is_screen) {
            made.followed.push(GameForm { name: forms.row_name(place), id: place as u32 });
        }
    }
    Ok(())
}

/// The mods' forms and controls as the scripts left their rows, with the texts of the player's language.
pub(crate) fn resolve(db: &mut Database, strings: &Strings, rows: &Rows) -> Done<Made> {
    if rows.forms.is_empty() && rows.line_buttons.is_empty() {
        return Ok(Made::default());
    }
    for table in [FORMS, CONTROLS, BACKGROUNDS, FONTS, art::BUTTONS] {
        db.open(table)?;
    }
    let tables = &db.tables;
    // (a script may have taken the row out)
    let record = |row: &RowRef| {
        let table = &tables[row.kind.get().table];
        table.find_serial(row.serial).map(|row| Record { table, row })
    };
    let string = |id: i64| if id > 0 { strings.text(id).unwrap_or_default() } else { String::new() };
    let mut made = Made::default();
    for (row, backgrounds) in &rows.forms {
        let Some(r) = record(row) else {
            made.forms.push(Form::default());
            continue;
        };
        let mut drawn: Vec<_> = backgrounds.iter().filter_map(record).filter(|b| b.whole("mVisible") != 0).collect();
        drawn.sort_by_key(|b| b.whole("mDrawPriority"));
        made.forms.push(Form {
            name: r.table.row_name(r.row),
            place: r.place(),
            designed: (r.number("mDesignedWidth").max(1.0), r.number("mDesignedHeight").max(1.0)),
            groups: r.whole("mControlGroupCount"),
            help_delay: r.number("mHelpTextTimeDelay"),
            backgrounds: drawn.iter().map(background).collect(),
        });
    }
    for control in &rows.controls {
        let mut art = control.art.clone();
        for (layer, thing) in &control.pictured {
            let cell = art::cell_of(tables, thing);
            if let (Some(art), Some(cell)) = (&mut art, cell) {
                art.layers[*layer].shape = art::Shape::Cell(cell);
            }
        }
        let Some(r) = record(&control.row) else { continue };
        let kind = r.whole("mControlType");
        let Some(shape) = ControlKind::read(kind) else { continue };
        let fonts = &tables[FONTS];
        let font = usize::try_from(r.whole("mFontTableIndex")).ok().filter(|&n| n > 0 && n < fonts.rows.len());
        let font = font.map_or_else(Font::default, |row| {
            let f = Record { table: fonts, row };
            let [serif, bold, shadow] = [f.whole("mStringID") == 2, f.whole("mBold") != 0, f.whole("mStyle10") != 0];
            Font { serif, size: f.whole("mSize") as u32, bold, shadow, scales: r.whole("mScaleToControl") != 0 }
        });
        let first = r.whole("mStringTableBegin");
        let is_number = matches!(kind, 5 | 6 | 20 | 21);
        let (least, most) = (r.whole("mStartRange").max(0), r.whole("mEndRange").max(0));
        let most = most.max(least);
        made.controls.push(Control {
            name: r.table.row_name(r.row),
            form: control.form,
            kind: shape,
            place: r.place(),
            group: r.whole("mGroup"),
            shown: r.whole("mIsVisible") != 0,
            checked: r.whole("mStartChecked") != 0,
            text: if is_number { first.to_string() } else { string(first) },
            help: string(r.whole("mStringTableID")),
            font,
            align: r.whole("mTextAlignment"),
            color: r.colour(["mTextForegroundRed", "mTextForegroundGreen", "mTextForegroundBlue"]),
            focus: r.colour(["mFocusedLineRed", "mFocusedLineGreen", "mFocusedLineBlue"]),
            fits: r.whole("mFitRectToText") != 0,
            border: r.number("mBorderThickness"),
            behind: r.colour(["mBackgroundRed", "mBackgroundGreen", "mBackgroundBlue"]),
            behind_opacity: r.number("mBackgroundOpacity"),
            pictures: [
                r.normal_picture(),
                r.pressed_picture(),
                r.picture("mFocusedFileName", ["mFocusedLeft", "mFocusedTop", "mFocusedRight", "mFocusedBottom"]),
            ],
            sound: r.text("mButtonDownSound"),
            range: [least, most, r.whole("mCurrentRange").clamp(least, most), r.whole("mPageSize").max(1)],
            longest: usize::try_from(r.whole("mMaxChars")).unwrap_or_default(),
            art,
        });
    }
    let button = |b: &LineRow| {
        let r = record(&b.row)?;
        Some(LineButton {
            name: r.table.row_name(r.row),
            line: b.line,
            pictures: [r.normal_picture(), r.pressed_picture()],
            help: u32::try_from(r.whole("mStringTableID")).unwrap_or_default(),
            sound: r.text("mButtonDownSound"),
            // (the game's own when a row has none)
            blink_rate: u64::try_from(r.whole("mBlinkRate")).ok().filter(|&n| n > 0).unwrap_or(250).clamp(50, 5000),
        })
    };
    made.line_buttons = rows.line_buttons.iter().filter_map(button).collect();
    Ok(made)
}

fn background(b: &Record<'_>) -> Background {
    let sides = ["mTextureLeft", "mTextureTop", "mTextureRight", "mTextureBottom"];
    let Picture { texture, cut } = b.picture("mTextureFile", sides);
    let has = |flag| b.whole(flag) != 0;
    let kind = match b.whole("mBackgroundType") {
        // (the flags are the edges with small corners, large corners in their place, and ornaments at the sides. Only
        // the WON statistics have the last, and they are not drawn here)
        101 if has("mAttribute1") || has("mAttribute2") => BackgroundKind::Panel { large_corners: has("mAttribute2") },
        101 => BackgroundKind::Plain,
        2 => BackgroundKind::Grid {
            columns: b.whole("mNumCols").clamp(1, 16) as u32,
            rows: b.whole("mNumRows").clamp(1, 16) as u32,
        },
        5 => BackgroundKind::Repeated { across: b.number("mTileWidthPercent"), down: b.number("mTileHeightPercent") },
        _ if texture.is_empty() => BackgroundKind::Plain,
        _ => BackgroundKind::Picture,
    };
    Background {
        place: b.place(),
        kind,
        texture,
        cut,
        opacity: b.number("mOpacity"),
        color: b.colour(["mRed", "mGreen", "mBlue"]),
    }
}
