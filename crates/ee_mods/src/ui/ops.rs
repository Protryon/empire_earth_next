//! The functions of `ee.ui`. The first run of the scripts makes the forms, the controls and their handlers; the others
//! are for the handlers of what this machine shows, and change what is on its screen alone.
//!
//! What changes a control is true when it was done and false when the control's form is not open; a name that no mod
//! gave is an error. The meanings are OpenEE64's.

use super::art::{numbers, Pictured};
use super::hud::{ButtonNow, Line};
use super::screens::{Given, Heard, Target, Word};
use super::ControlKind;
use crate::editor::{ControlName, ControlValue, EditorParts};
use crate::manifest::Mod;
use crate::script::{answer, answer_job, give, Args, Job, Out, Part, Session};
use crate::table::Value;
use crate::things::{Arg, Done, Key};
use ee_data::mod_commands::CommandValue;
use ee_lua::{Callback, Context, Function, LUA_TBOOLEAN, LUA_TFUNCTION, LUA_TNUMBER, LUA_TSTRING};
use std::ffi::CStr;
use std::marker::PhantomData;
use std::sync::Arc;

/// `ee.ui`'s functions by their names.
pub const FUNCTIONS: [(&CStr, Function); 25] = [
    (c"form", function::<MakeForm>()),
    (c"control", function::<MakeControl>()),
    (c"on", Function::new::<On>()),
    (c"alert", function::<MakeAlert>()),
    (c"top_button", function::<MakeTopButton>()),
    (c"open", function::<Open>()),
    (c"close", function::<Close>()),
    (c"text", function::<Text>()),
    (c"format", function::<Format>()),
    (c"show", function::<Show>()),
    (c"blink", function::<Blink>()),
    (c"group", function::<Group>()),
    (c"picture", function::<Picture>()),
    (c"art", function::<ArtOf>()),
    (c"fill", function::<Fill>()),
    (c"tint", function::<Tint>()),
    (c"scroll", function::<Scroll>()),
    (c"size", function::<Size>()),
    (c"range", function::<Range>()),
    (c"value", function::<ValueOf>()),
    (c"age", function::<Age>()),
    (c"player", function::<Player>()),
    (c"raise", function::<Raise>()),
    (c"show_item", function::<ShowItem>()),
    (c"send", Function::new::<Send>()),
];

pub(crate) trait Op {
    /// Its name in errors.
    const WHAT: &'static str;
    fn run(job: &Job<'_>, a: &Args) -> Done<Out>;
}

pub(crate) struct Native<T>(PhantomData<T>);
impl<T: Op> Callback for Native<T> {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(16, c"too many values");
        let out = answer_job(l, |job| {
            let a = Args::read(l);
            T::run(job, &a).map_err(|why| {
                let on = a.value(0).text().map_or_else(String::new, |name| format!("(\"{name}\")"));
                format!("{}{on}: {why}", T::WHAT)
            })
        });
        give(l, out)
    }
}

pub(crate) const fn function<T: Op>() -> Function {
    Function::new::<Native<T>>()
}

macro_rules! ops {
    ($($(#[$doc:meta])* $name:ident = $what:literal ($job:ident, $a:ident) $body:block)*) => {
        $(
            $(#[$doc])*
            struct $name;
            impl Op for $name {
                const WHAT: &'static str = $what;
                fn run($job: &Job<'_>, $a: &Args) -> Done<Out> $body
            }
        )*
    };
}

pub(crate) use ops;

impl Session {
    /// Whether the running handler may change what is on the screen.
    pub(crate) fn may_show(&self) -> Done<()> {
        match (&self.part, self.cause) {
            (_, None) => {
                Err("it changes what is on the screen: it is for a handler, not for the scripts' first run".to_string())
            }
            (Some(Part::Presentation(_)), Some(_)) => Ok(()),
            (_, Some(cause)) => Err(format!(
                "it is for the handlers of what this machine shows (ee.ui.on, command_buttons, ...), not of {}: the \
                 players' screens are not the same",
                cause.name()
            )),
        }
    }

    /// The control that the first argument names -> its place, None when its form is not open.
    fn control(&mut self, a: &Args) -> Done<Option<usize>> {
        self.may_show()?;
        let name = self.things.screen_name(a.value(0), "the control")?;
        self.screens.control(&name)
    }

    /// Changes the button of the game's panels that the first argument names -> None when it names none.
    fn change_button(&mut self, a: &Args, change: impl FnOnce(&mut ButtonNow)) -> Done<Option<Out>> {
        self.may_show()?;
        let name = self.things.screen_name(a.value(0), "the control")?;
        let button = self.screens.made.line_button(&name);
        Ok(button.map(|button| {
            self.screens.change_button(button, change);
            Out::Bool(true)
        }))
    }

    fn make_line_button(&mut self, line: Line, a: &Args) -> Done<Out> {
        self.first_run_only()?;
        self.things.add_line_button(line, &a.text(0, "its name")?, a.value(1)).map(|()| Out::Nil)
    }

    fn form(&mut self, a: &Args) -> Done<usize> {
        self.may_show()?;
        let name = self.things.screen_name(a.value(0), "the form")?;
        self.screens.form(&name)
    }

    fn kind(&self, control: usize) -> ControlKind {
        self.screens.made.controls[control].kind
    }

    /// Changes the control that the first argument names, if it is one that `fits` -> true, false when its form is not
    /// open.
    fn change(
        &mut self,
        a: &Args,
        fits: impl FnOnce(ControlKind) -> bool,
        what: &str,
        change: impl FnOnce(&mut Self, usize) -> Done<()>,
    ) -> Done<Out> {
        let Some(control) = self.control(a)? else { return Ok(Out::Bool(false)) };
        if !fits(self.kind(control)) {
            return Err(what.to_string());
        }
        change(self, control).map(|()| Out::Bool(true))
    }

    /// The text of the string whose key is the argument `at`, with `{1}`, `{2}`, ... filled with those after it.
    fn filled(&self, a: &Args, at: usize) -> Done<String> {
        let key = a.text(at, "a string's key")?;
        let text = self.things.strings.find(&key).and_then(|id| self.things.strings.text(id));
        let text = text.ok_or_else(|| {
            format!("no string has the key \"{key}\" (a mod gives one in its Strings/0409.txt, or with ee.text)")
        })?;
        let values: Vec<String> = a.after(at + 1).map(filled_value).collect::<Done<_>>()?;
        Ok(fill(&text, &values))
    }
}

/// A value as it shows in a text: a whole number without a fraction, another with 14 digits as Lua writes it.
fn filled_value(value: &Arg) -> Done<String> {
    match value {
        Arg::Number(n) if n.trunc() == *n && n.abs() < 1e15 => Ok(format!("{}", *n as i64)),
        Arg::Number(n) => Ok(format!("{n:.13e}").parse::<f64>().unwrap_or(*n).to_string()),
        value => value
            .text()
            .ok_or_else(|| format!("a value filled into a text is a text or a number, not a {}", value.type_name())),
    }
}

/// A text with the values in its places. A place without a value stays as it is, so that a translation's slip shows.
fn fill(text: &str, values: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        let (before, place) = rest.split_at(at);
        out.push_str(before);
        let number = place[1..].split_once('}').filter(|(n, _)| n.bytes().all(|b| b.is_ascii_digit()));
        let value = number.and_then(|(n, after)| Some((values.get(n.parse::<usize>().ok()?.checked_sub(1)?)?, after)));
        if let Some((value, after)) = value {
            out.push_str(value);
            rest = after;
        } else {
            out.push('{');
            rest = &place[1..];
        }
    }
    out + rest
}

/// A switch that is on when it is left out.
fn switch(a: &Args, at: usize) -> bool {
    a.after(at).next().is_none_or(|v| !matches!(v, Arg::Nil | Arg::Bool(false)))
}

fn option(value: &Arg, name: &str) -> bool {
    let Arg::Table(entries) = value else { return false };
    let on = entries.iter().find(|(key, _)| matches!(key, Key::Name(n) if n == name));
    on.is_some_and(|(_, value)| !matches!(value, Arg::Nil | Arg::Bool(false)))
}

fn number(a: &Args, at: usize, what: &str, none: Option<f64>) -> Done<f32> {
    match (a.value(at), none) {
        (Arg::Number(n), _) => Ok(*n as f32),
        (Arg::Nil, Some(none)) => Ok(none as f32),
        _ => Err(format!("{what} is a number")),
    }
}

const NO_ART: &str = "the control has no art (ee.ui.control's art makes one)";

ops! {
    /// `ee.ui.form("Name", { based_on = "Diplomacy Screen", ... })`
    MakeForm = "ee.ui.form" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.first_run_only()?;
        let name = a.text(0, "a form's name")?;
        s.things.add_form(&name, a.value(1))?;
        s.say(&format!("makes the form \"{name}\""));
        Ok(Out::Nil)
    }
    /// `ee.ui.control("Name", { based_on = "D OK Button", form = "Name", ... })`
    MakeControl = "ee.ui.control" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.first_run_only()?;
        s.things.add_control(&a.text(0, "a control's name")?, a.value(1)).map(|()| Out::Nil)
    }
    /// `ee.ui.alert("Name", { art = "texture", rect = { l, t, r, b }, tip = "key" })`
    MakeAlert = "ee.ui.alert" (job, a) {
        job.session.borrow_mut().make_line_button(Line::Alerts, a)
    }
    /// `ee.ui.top_button("Name", { art = "texture", rect = { l, t, r, b }, tip = "key" })`
    MakeTopButton = "ee.ui.top_button" (job, a) {
        job.session.borrow_mut().make_line_button(Line::TopBar, a)
    }
    /// `ee.ui.raise("Alert", on)`
    Raise = "ee.ui.raise" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.may_show()?;
        let on = switch(a, 1);
        let name = s.things.screen_name(a.value(0), "the alert")?;
        let made = &s.screens.made;
        let alert = made.line_button(&name).filter(|&at| made.line_buttons[at].line == Line::Alerts);
        let alert = alert.ok_or_else(|| format!("there is no alert \"{name}\" (ee.ui.alert makes one)"))?;
        s.screens.change_button(alert, |now| *now = ButtonNow { shown: on, blinking: on });
        Ok(Out::Bool(true))
    }
    /// `ee.ui.show_item("resources", "iron", false)`
    ShowItem = "ee.ui.show_item" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.may_show()?;
        let (list, item) = (a.text(0, "a list")?, a.text(1, "an item of it")?);
        Arc::make_mut(&mut s.screens.hud).show_item(&list, &item, switch(a, 2)).map(|()| Out::Bool(true))
    }
    /// `ee.ui.open("Form", { pause = true })`
    Open = "ee.ui.open" (job, a) {
        let form = job.session.borrow_mut().form(a)?;
        let handlers = job.handlers.ok_or("no handler runs")?;
        handlers.open_form(job.game.map(|g| g.game), form, option(a.value(1), "pause"));
        Ok(Out::Bool(true))
    }
    /// `ee.ui.close("Form")` -> false when it is not the one in front
    Close = "ee.ui.close" (job, a) {
        let form = job.session.borrow_mut().form(a)?;
        let handlers = job.handlers.ok_or("no handler runs")?;
        let closed = job.session.borrow_mut().screens.close(form);
        if closed {
            handlers.hear(job.game.map(|g| g.game), &[form_event(form, Word::Close)]);
        }
        Ok(Out::Bool(closed))
    }
    /// `ee.ui.text("Control", "key", ...)`
    Text = "ee.ui.text" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.may_show()?;
        let text = s.filled(a, 1)?;
        s.change(a, ControlKind::shows_text, "the control shows no text (labels, buttons and edit boxes do)", |s, at| {
            s.screens.change(at, |now| now.text = text);
            Ok(())
        })
    }
    /// `ee.ui.format("key", ...)`
    Format = "ee.ui.format" (job, a) {
        let s = job.session.borrow();
        s.may_show()?;
        s.filled(a, 0).map(|text| Out::Value(Value::Text(text.into_bytes())))
    }
    Show = "ee.ui.show" (job, a) {
        let shown = switch(a, 1);
        let s = &mut *job.session.borrow_mut();
        if let Some(done) = s.change_button(a, |now| now.shown = shown)? {
            return Ok(done);
        }
        s.change(a, |_| true, "", |s, at| {
            s.screens.change(at, |now| now.shown = shown);
            Ok(())
        })
    }
    Blink = "ee.ui.blink" (job, a) {
        let blinks = |kind| matches!(kind, ControlKind::Button { blinks: true, .. });
        let on = switch(a, 1);
        let s = &mut *job.session.borrow_mut();
        if let Some(done) = s.change_button(a, |now| now.blinking = on)? {
            return Ok(done);
        }
        s.change(a, blinks, "the control is not a blinking button (control_type 27)", |s, at| {
            s.screens.change(at, |now| now.blinking = on);
            Ok(())
        })
    }
    /// `ee.ui.group("Form", 1, true)`
    Group = "ee.ui.group" (job, a) {
        let s = &mut *job.session.borrow_mut();
        let (form, group) = (s.form(a)?, a.whole(1, "a group")?);
        s.screens.set_group(form, group, switch(a, 2)).map(|()| Out::Bool(true))
    }
    /// `ee.ui.picture("Control", unit "b  Granary")`
    Picture = "ee.ui.picture" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.may_show()?;
        let thing = s.things.pictured(a.value(1))?;
        s.change(a, |kind| kind == ControlKind::Picture, "the control shows no picture (control_type 0)", |s, at| {
            let cell = s.things.cell(thing)?;
            s.screens.change(at, |now| now.picture = Some(cell));
            Ok(())
        })
    }
    /// `ee.ui.art("Control", { layer, ... }, "part")`
    ArtOf = "ee.ui.art" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.may_show()?;
        if let Arg::Table(entries) = a.value(1) {
            if entries.iter().any(|(key, _)| matches!(key, Key::Name(n) if n == "pixels" || n == "wheel")) {
                return Err("pixels and wheel are the control's, given by ee.ui.control".to_string());
            }
        }
        let part = if *a.value(2) == Arg::Nil { String::new() } else { a.text(2, "a part of the art")? };
        let mut pictured = Pictured::new();
        let mut layers = s.things.read_layers(a.value(1), &part, &mut pictured)?;
        for (at, thing) in pictured {
            layers[at].shape = super::art::Shape::Cell(s.things.cell(thing)?);
        }
        s.change(a, |kind| kind == ControlKind::Art, NO_ART, |s, at| {
            s.screens.change(at, |now| {
                // (the new ones where the part's first was, else over the rest)
                let first = now.layers.iter().position(|l| l.part == part).filter(|_| !part.is_empty());
                if part.is_empty() {
                    now.layers.clear();
                } else {
                    now.layers.retain(|l| l.part != part);
                }
                let first = first.unwrap_or(now.layers.len());
                now.layers.splice(first..first, layers);
            });
            Ok(())
        })
    }
    /// `ee.ui.fill("Control", "layer", 0.4, "part")`
    Fill = "ee.ui.fill" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.may_show()?;
        let (layer, filled) = (a.text(1, "a layer's name")?, number(a, 2, "how much shows", None)?.clamp(0.0, 1.0));
        let part = if *a.value(3) == Arg::Nil { String::new() } else { a.text(3, "a part of the art")? };
        s.change(a, |kind| kind == ControlKind::Art, NO_ART, |s, at| {
            let is_it = |l: &super::art::Layer| l.name == layer && (part.is_empty() || l.part == part);
            if !s.screens.now(at).layers.iter().any(is_it) {
                let of = if part.is_empty() { String::new() } else { format!(" in its part \"{part}\"") };
                return Err(format!("its art has no layer \"{layer}\"{of}"));
            }
            s.screens.change(at, |now| now.layers.iter_mut().filter(|l| is_it(l)).for_each(|l| l.fill = filled));
            Ok(())
        })
    }
    /// `ee.ui.tint("Control", { r, g, b }, saturation)`
    Tint = "ee.ui.tint" (job, a) {
        let color = match a.value(1) {
            Arg::Nil => [1.0; 3],
            value => numbers::<3>(value).ok_or("the colour is {r, g, b}, 0 to 1")?,
        };
        let saturation = number(a, 2, "the saturation", Some(1.0))?;
        job.session.borrow_mut().change(a, |kind| kind == ControlKind::Art, NO_ART, |s, at| {
            s.screens.change(at, |now| (now.tint, now.saturation) = (color, saturation));
            Ok(())
        })
    }
    /// `ee.ui.scroll("Control", x, y)`
    Scroll = "ee.ui.scroll" (job, a) {
        let scroll = [number(a, 1, "how far across", None)?, number(a, 2, "how far down", Some(0.0))?];
        job.session.borrow_mut().change(a, |kind| kind == ControlKind::Art, NO_ART, |s, at| {
            s.screens.change(at, |now| now.scroll = scroll);
            Ok(())
        })
    }
    /// `ee.ui.size("Control")` -> its width and height in its layers' units
    Size = "ee.ui.size" (job, a) {
        let s = &mut *job.session.borrow_mut();
        let Some(control) = s.control(a)? else { return Ok(Out::Nil) };
        if s.kind(control) != ControlKind::Art {
            return Err(NO_ART.to_string());
        }
        let (width, height) = s.screens.size(control);
        Ok(Out::Pair(width.into(), height.into()))
    }
    /// `ee.ui.range("Slider", min, max, value, step)`
    Range = "ee.ui.range" (job, a) {
        let (least, most) = (a.whole(1, "the least value")?, a.whole(2, "the greatest value")?);
        let or = |at: usize, what: &str, none: i64| {
            if *a.value(at) == Arg::Nil { Ok(none) } else { a.whole(at, what) }
        };
        let (value, step) = (or(3, "the value", least)?, or(4, "the step", 1)?);
        if least < 0 || most < least || most > i64::from(i32::MAX) {
            return Err("a slider's range is min .. max, 0 <= min <= max <= 2147483647".to_string());
        }
        if !(least..=most).contains(&value) || !(1..=i64::from(i32::MAX)).contains(&step) {
            return Err("its value is in its range, its step 1 or more".to_string());
        }
        let is_slider = |kind| matches!(kind, ControlKind::Slider { .. });
        job.session.borrow_mut().change(a, is_slider, "the control is not a slider", |s, at| {
            s.screens.change(at, |now| now.range = [least, most, value, step]);
            Ok(())
        })
    }
    /// `ee.ui.value("Control")`: a slider's value, a check box's or a radio button's true or false, an edit box's text,
    /// a list's line in the scenario editor
    ValueOf = "ee.ui.value" (job, a) {
        let s = &mut *job.session.borrow_mut();
        s.may_show()?;
        let of_editor = a.value(0).text().and_then(|name| s.editor.find(&name, s.current, &s.mods));
        if let Some(control) = of_editor {
            let value = job.game.and_then(|g| g.game.editor()).and_then(|editor| editor.value(&control));
            return Ok(match value {
                None => Out::Nil,
                Some(ControlValue::YesNo(yes)) => Out::Bool(yes),
                Some(ControlValue::Whole(n)) => Out::Whole(n),
                Some(ControlValue::Text(text)) => Out::Value(Value::Text(text.into_bytes())),
            });
        }
        let Some(control) = s.control(a)? else { return Ok(Out::Nil) };
        let now = s.screens.now(control);
        match s.kind(control) {
            ControlKind::Slider { .. } => Ok(Out::Whole(now.range[2])),
            ControlKind::CheckBox | ControlKind::Radio => Ok(Out::Bool(now.checked)),
            ControlKind::EditBox { .. } => Ok(Out::Value(Value::Text(now.text.clone().into_bytes()))),
            _ => Err("the control has no value (sliders, check boxes, radio buttons and edit boxes have)".to_string()),
        }
    }
    /// `ee.ui.age()`: which of the 5 sets of pictures the panels of the game have, nil without a game
    Age = "ee.ui.age" (job, _a) {
        job.session.borrow().may_show()?;
        Ok(job.game.and_then(|g| g.game.panel_age()).map_or(Out::Nil, |age| Out::Whole(age.into())))
    }
    /// `ee.ui.player()`: the player whose game this machine shows, nil without a game
    Player = "ee.ui.player" (job, _a) {
        job.session.borrow().may_show()?;
        Ok(job.game.and_then(|g| g.game.watching()).map_or(Out::Nil, |player| Out::Whole(player.0.into())))
    }
}

pub(crate) fn form_event(form: usize, word: Word) -> Heard {
    Heard { target: Target::Form(form), word, given: Given::Nothing }
}

/// `ee.ui.on("Control or form", "click", function(name, what, value) ... end)`
struct On;
impl Callback for On {
    fn invoke(l: Context<'_>) -> i32 {
        let is_function = l.get_top() >= 3 && l.type_of(3) == LUA_TFUNCTION;
        let asked = |s: &mut Session| {
            s.first_run_only()?;
            let a = Args::read(l);
            let target = s.things.screen_name(a.value(0), "ee.ui.on: a control or a form")?;
            let word = a.text(1, "ee.ui.on: an event's name")?;
            let what = format!("ee.ui.on(\"{target}\", \"{word}\")");
            let Some(word) = Word::ALL.iter().copied().find(|w| w.name() == word) else {
                let names = |of_form| {
                    let words = Word::ALL.iter().filter(|w| w.is_form() == of_form);
                    words.map(|w| w.name()).collect::<Vec<_>>().join(", ")
                };
                return Err(format!(
                    "{what}: there is no event \"{word}\" (a control's: {}; a form's: {})",
                    names(false),
                    names(true)
                ));
            };
            if !is_function {
                return Err(format!("{what}: the handler is a function"));
            }
            if word == Word::Command && s.running().cosmetic {
                return Err(format!(
                    "{what}: a cosmetic mod has no commands (Kind = simulation in its mod.ini for a mod that has)"
                ));
            }
            Ok((target, word))
        };
        let checked = answer(l, |s| asked(s).map(|_| Out::Nil));
        give(l, checked);
        l.push_value(3);
        let function = l.ref_registry();
        let kept = answer(l, |s| {
            let (target, word) = asked(s)?;
            s.screen_handlers.push(Asked { of: s.current, target, word, function });
            Ok(Out::Nil)
        });
        give(l, kept);
        0
    }
}

/// A function that a mod gave for an event of a control's or a form's (also one of the game's own forms): which it is,
/// is known once all scripts have run.
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    pub of: usize,
    pub target: String,
    pub word: Word,
    pub function: i32,
}

impl Asked {
    /// What it is on; an error says why nothing calls it.
    pub fn target(&self, made: &super::Made, editor: &EditorParts, mods: &[Mod]) -> Result<Target, String> {
        if self.word.is_form() {
            let form = made.form(&self.target).map(Target::Form);
            let form = form.or_else(|| made.game_form(&self.target).map(Target::GameForm));
            return form.ok_or("there is no such form".to_string());
        }
        match editor.find(&self.target, self.of, mods) {
            Some(ControlName::Own(_)) => {
                Err("the editor's own controls call no handler (editor_action tells what they do)".to_string())
            }
            Some(ControlName::Mods { of, name }) => {
                let at = editor.controls.iter().position(|c| c.of == of && c.name == name);
                let at = at.ok_or("no mod made this control")?;
                let words = editor.controls[at].kind.words();
                if !words.contains(&self.word) {
                    let words: Vec<_> = words.iter().map(|w| w.name()).collect();
                    let words = if words.is_empty() { "none".to_string() } else { words.join(", ") };
                    return Err(format!("the events of this control of the editor's: {words}"));
                }
                Ok(Target::Editor(at))
            }
            None => {
                let control = made.control(&self.target).map(Target::Control);
                let control = control.or_else(|| made.line_button(&self.target).map(Target::LineButton));
                control.ok_or("no mod made this control".to_string())
            }
        }
    }
}

/// `ee.ui.send("name", ...)`: the player's command to the game, as `ee.command` declares it -> false when it is dropped
struct Send;
impl Callback for Send {
    fn invoke(l: Context<'_>) -> i32 {
        let sent = answer_job(l, |job| {
            let name = Args::read(l).text(0, "ee.ui.send: a command's name")?;
            let what = format!("ee.ui.send(\"{name}\")");
            let owner = {
                let s = job.session.borrow();
                s.may_show().map_err(|why| format!("{what}: {why}"))?;
                s.running().id.clone()
            };
            let mut values = Vec::new();
            for at in 2..=l.get_top() {
                values.push(match l.type_of(at) {
                    LUA_TBOOLEAN => CommandValue::YesNo(l.to_boolean(at)),
                    LUA_TNUMBER if l.is_integer(at) => CommandValue::Whole(
                        i32::try_from(l.to_integer(at))
                            .map_err(|_| format!("{what}: a whole number is from -2147483648 to 2147483647"))?,
                    ),
                    LUA_TNUMBER if l.to_number(at).is_finite() => CommandValue::Number(l.to_number(at)),
                    LUA_TNUMBER => return Err(format!("{what}: a number is finite")),
                    LUA_TSTRING => CommandValue::Text(l.to_bytes(at).unwrap_or_default().to_vec()),
                    _ => {
                        return Err(format!(
                            "{what}: a command carries whole numbers, numbers, true or false, and texts"
                        ))
                    }
                });
            }
            let game = job.game.ok_or_else(|| format!("{what}: no game is in play"))?;
            game.game.send(&owner, &name, values).map(Out::Bool).map_err(|why| format!("{what}: {why}"))
        });
        give(l, sent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_filled_by_its_places() {
        let values = ["Food".to_string(), "2".to_string()];
        assert_eq!(fill("{2} of {1}, {3} {x} {{1}} {", &values), "2 of Food, {3} {x} {Food} {");
        let shown = |n: f64| filled_value(&Arg::Number(n)).unwrap();
        assert_eq!([shown(2.0), shown(0.1 + 0.2), shown(-1.5)], ["2", "0.3", "-1.5"]);
        assert!(filled_value(&Arg::Bool(true)).is_err());
    }
}
