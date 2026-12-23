//! The mods' forms that are open on this machine, and how their controls are now. The functions of `ee.ui` and the
//! player change it, the game draws it; nothing of a game follows from it.

use super::art::{area_at, holds, Cell, Layer, Shape};
use super::hud::{ButtonNow, HudNow};
use super::{Area, Control, ControlKind, Form, Made, Window};
use crate::things::Done;
use std::sync::Arc;

/// An event of a control's or a form's, by OpenEE64's words.
macro_rules! words {
    ($($(#[$doc:meta])* $name:ident = $word:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Word { $($(#[$doc])* $name,)* }

        impl Word {
            pub(crate) const ALL: &[Word] = &[$(Word::$name),*];

            pub(crate) fn name(self) -> &'static str {
                match self { $(Word::$name => $word),* }
            }
        }
    };
}

words! {
    Click = "click",
    Press = "press",
    RightClick = "right_click",
    DoubleClick = "double_click",
    Checked = "checked",
    Unchecked = "unchecked",
    Selected = "selected",
    Changed = "changed",
    Enter = "enter",
    Over = "over",
    Out = "out",
    Open = "open",
    Close = "close",
    /// A command of the mod has run.
    Command = "command",
    /// The game ran on while the form is open.
    Tick = "tick",
}

impl Word {
    pub(crate) fn is_form(self) -> bool {
        matches!(self, Word::Open | Word::Close | Word::Command | Word::Tick)
    }
}

/// What the player did to a control.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Press,
    /// Let go on it: where, in the window's pixels.
    Click((f32, f32)),
    RightClick,
    DoubleClick,
    /// A slider was moved to a value.
    Slide(i64),
    /// The mouse's wheel turned over it: how many steps, forward less than 0.
    Wheel(i64),
    /// An edit box holds another text.
    Edit(String),
    Enter,
    Over,
    Out,
}

/// What an event gives its handlers after the name and the word.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Given {
    Nothing,
    Whole(i64),
    Text(String),
}

/// An event for the handlers of `ee.ui.on`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Heard {
    pub target: Target,
    pub word: Word,
    pub given: Given,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Form(usize),
    /// By its place among [`Made::followed`].
    GameForm(usize),
    Control(usize),
    /// A control that a mod gave the scenario editor, by its place among them.
    Editor(usize),
    /// A button in a line of the game's panels.
    LineButton(usize),
}

/// A form that is open.
#[derive(Clone, Debug)]
struct Open {
    form: usize,
    pauses: bool,
    /// How many commands of each mod had run when its handler of them last did.
    commands: Vec<u64>,
}

/// One of the game's own forms that is open.
#[derive(Clone, Debug)]
struct GameOpen {
    /// Its place among [`Made::followed`].
    form: usize,
    /// Which opening of it this is.
    opening: u64,
    /// As [`Open::commands`].
    commands: Vec<u64>,
}

/// How a control of an open form is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub shown: bool,
    pub checked: bool,
    pub blinking: bool,
    pub text: String,
    /// In place of the control's own picture.
    pub picture: Option<Cell>,
    /// A slider's least value, its greatest, its value and its step.
    pub range: [i64; 4],
    pub layers: Vec<Layer>,
    pub tint: [f32; 3],
    pub saturation: f32,
    pub scroll: [f32; 2],
}

impl Now {
    fn of(control: &Control) -> Now {
        Now {
            shown: control.shown,
            checked: control.checked,
            blinking: false,
            text: control.text.clone(),
            picture: None,
            range: control.range,
            layers: control.art.as_ref().map(|art| art.layers.clone()).unwrap_or_default(),
            tint: [1.0; 3],
            saturation: 1.0,
            scroll: [0.0; 2],
        }
    }
}

/// A form as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub form: usize,
    /// The controls that show, by their places among [`Made::controls`]: a higher group lies over a lower one.
    pub controls: Vec<(usize, Now)>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Screens {
    pub made: Arc<Made>,
    /// The window's size.
    pub window: (f32, f32),
    /// The game's own screen lies over the mods' forms.
    pub covered: bool,
    open: Vec<Open>,
    game_open: Vec<GameOpen>,
    controls: Vec<Now>,
    /// Which groups of each form are on.
    groups: Vec<Vec<bool>>,
    /// Another one each time something of it changes.
    pub hud: Arc<HudNow>,
    /// Goes up when something of it changes.
    pub revision: u64,
}

impl Screens {
    pub fn new(made: Arc<Made>) -> Screens {
        let groups = made.forms.iter().map(|f| (0..f.groups.clamp(1, 1024)).map(|g| g == 0).collect()).collect();
        let controls = made.controls.iter().map(Now::of).collect();
        let hud = Arc::new(HudNow::new(&made.line_buttons));
        Screens { made, window: (1024.0, 768.0), controls, groups, hud, ..Screens::default() }
    }

    /// A game begins: its panels are as the game has them.
    pub fn begin_game(&mut self) {
        self.hud = Arc::new(HudNow::new(&self.made.line_buttons));
    }

    pub fn change_button(&mut self, button: usize, change: impl FnOnce(&mut ButtonNow)) {
        change(&mut Arc::make_mut(&mut self.hud).buttons[button]);
    }

    /// What the player does to a button of the panels -> what its handlers hear of it.
    pub fn did_to_button(&self, button: usize, did: &Did) -> Option<Heard> {
        let word = match did {
            Did::Press => Word::Press,
            Did::Click(_) => Word::Click,
            Did::RightClick => Word::RightClick,
            Did::DoubleClick => Word::DoubleClick,
            Did::Over => Word::Over,
            Did::Out => Word::Out,
            Did::Slide(_) | Did::Wheel(_) | Did::Edit(_) | Did::Enter => return None,
        };
        let is_shown = self.hud.buttons.get(button).is_some_and(|b| b.shown);
        is_shown.then_some(Heard { target: Target::LineButton(button), word, given: Given::Nothing })
    }

    pub fn is_open(&self, form: usize) -> bool {
        self.open.iter().any(|o| o.form == form)
    }

    /// Whether an open form holds a game of one player.
    pub fn pauses(&self) -> bool {
        self.open.iter().any(|o| o.pauses)
    }

    pub fn form(&self, name: &str) -> Done<usize> {
        self.made.form(name).ok_or_else(|| format!("no mod made a form \"{name}\" (ee.ui.form)"))
    }

    /// The control of the name; None when its form is not open.
    pub fn control(&self, name: &str) -> Done<Option<usize>> {
        let at = self.made.control(name).ok_or_else(|| match self.made.line_button(name) {
            Some(_) => "a button of the game's panels takes only ee.ui.show, blink and raise".to_string(),
            None => format!("no mod made a control \"{name}\" (ee.ui.control)"),
        })?;
        Ok(Some(at).filter(|&at| self.is_open(self.made.controls[at].form)))
    }

    pub fn now(&self, control: usize) -> &Now {
        &self.controls[control]
    }

    /// Changes a control -> whether anything of it is other than before.
    pub fn change(&mut self, control: usize, change: impl FnOnce(&mut Now)) -> bool {
        let before = self.controls[control].clone();
        change(&mut self.controls[control]);
        let changed = self.controls[control] != before;
        self.revision += u64::from(changed);
        changed
    }

    /// Opens a form over the ones that are open -> false when it is open already.
    pub fn open(&mut self, form: usize, pauses: bool, commands: Vec<u64>) -> bool {
        if self.is_open(form) {
            return false;
        }
        for (now, control) in self.controls.iter_mut().zip(&self.made.controls).filter(|(_, c)| c.form == form) {
            *now = Now::of(control);
        }
        self.open.push(Open { form, pauses, commands });
        self.revision += 1;
        true
    }

    /// Closes a form when it is the one in front -> whether it was.
    pub fn close(&mut self, form: usize) -> bool {
        let closes = !self.covered && self.open.last().is_some_and(|o| o.form == form);
        if closes {
            self.open.pop();
            self.revision += 1;
        }
        closes
    }

    /// The form in front goes, whatever lies over it -> which it was.
    pub fn close_front(&mut self) -> Option<usize> {
        let closed = self.open.pop()?;
        self.revision += 1;
        Some(closed.form)
    }

    pub fn set_group(&mut self, form: usize, group: i64, on: bool) -> Done<()> {
        let groups = &mut self.groups[form];
        let count = groups.len();
        let switch = usize::try_from(group).ok().and_then(|g| groups.get_mut(g));
        let switch = switch.ok_or_else(|| format!("it has groups 0 to {} (its control_group_count)", count - 1))?;
        self.revision += u64::from(*switch != on);
        *switch = on;
        Ok(())
    }

    /// Whether the control shows and answers the pointer.
    fn is_shown(&self, control: usize) -> bool {
        let c = &self.made.controls[control];
        let group = usize::try_from(c.group).ok().and_then(|g| self.groups[c.form].get(g));
        self.is_open(c.form) && self.controls[control].shown && group.is_some_and(|on| *on)
    }

    /// The open forms, the one in front last.
    pub fn shown(&self) -> Vec<Shown> {
        let controls = |form: usize| {
            let of_form = |at: &usize| self.made.controls[*at].form == form && self.is_shown(*at);
            let mut controls: Vec<usize> = (0..self.made.controls.len()).filter(of_form).collect();
            controls.sort_by_key(|&at| self.made.controls[at].group);
            controls.into_iter().map(|at| (at, self.controls[at].clone())).collect()
        };
        self.open.iter().map(|o| Shown { form: o.form, controls: controls(o.form) }).collect()
    }

    fn window(&self, form: &Form) -> Window {
        Window { width: self.window.0, height: self.window.1, designed: form.designed }
    }

    /// Where a control lies, and how many of the window's pixels a unit of its layers is.
    fn layout(&self, control: usize) -> (Area, f32) {
        let c = &self.made.controls[control];
        c.layout(self.window(&self.made.forms[c.form]))
    }

    /// An art control's size in its layers' units.
    pub fn size(&self, control: usize) -> (f32, f32) {
        let ([left, top, right, bottom], unit) = self.layout(control);
        ((right - left) / unit, (bottom - top) / unit)
    }

    /// Moves a slider -> its new value, if it is another.
    fn slide(&mut self, control: usize, value: i64) -> Option<Heard> {
        let [least, most, before, _] = self.controls[control].range;
        let value = value.clamp(least, most);
        (value != before).then(|| {
            self.change(control, |now| now.range[2] = value);
            Heard { target: Target::Control(control), word: Word::Changed, given: Given::Whole(value) }
        })
    }

    /// What the player does to a control -> what its handlers hear of it. A control that went before the player's
    /// machine saw it hears nothing.
    pub fn did(&mut self, control: usize, did: Did) -> Vec<Heard> {
        if control >= self.controls.len() || !self.is_shown(control) {
            return Vec::new();
        }
        let heard = |word, given| Heard { target: Target::Control(control), word, given };
        let plain = |word| vec![heard(word, Given::Nothing)];
        let kind = self.made.controls[control].kind;
        match did {
            Did::Press => plain(Word::Press),
            Did::RightClick => plain(Word::RightClick),
            Did::DoubleClick => plain(Word::DoubleClick),
            Did::Over => plain(Word::Over),
            Did::Out => plain(Word::Out),
            Did::Enter => plain(Word::Enter),
            Did::Edit(text) => {
                if self.change(control, |now| now.text = text) {
                    plain(Word::Changed)
                } else {
                    Vec::new()
                }
            }
            Did::Slide(value) => self.slide(control, value).into_iter().collect(),
            Did::Wheel(steps) => {
                let wheel = self.made.controls[control].art.as_ref().and_then(|art| art.wheel.as_deref());
                let slider = if matches!(kind, ControlKind::Slider { .. }) {
                    Some(control)
                } else {
                    wheel.and_then(|name| self.made.control(name))
                };
                let slider = slider.filter(|&s| self.is_open(self.made.controls[s].form));
                let moved = slider.and_then(|slider| {
                    let [_, _, value, step] = self.controls[slider].range;
                    self.slide(slider, value.saturating_add(steps.saturating_mul(step)))
                });
                moved.into_iter().collect()
            }
            Did::Click(point) => match kind {
                ControlKind::CheckBox => {
                    let on = !self.controls[control].checked;
                    self.change(control, |now| now.checked = on);
                    vec![
                        heard(Word::Click, Given::Nothing),
                        heard(if on { Word::Checked } else { Word::Unchecked }, Given::Nothing),
                    ]
                }
                ControlKind::Radio => {
                    let mut all = plain(Word::Click);
                    let (form, group) = (self.made.controls[control].form, self.made.controls[control].group);
                    let is_other = |(at, c): &(usize, &Control)| {
                        *at != control && c.kind == ControlKind::Radio && (c.form, c.group) == (form, group)
                    };
                    let others = self.made.controls.iter().enumerate().filter(is_other).map(|(at, _)| at);
                    for other in others.collect::<Vec<_>>() {
                        if self.change(other, |now| now.checked = false) {
                            let target = Target::Control(other);
                            all.push(Heard { target, word: Word::Unchecked, given: Given::Nothing });
                        }
                    }
                    if self.change(control, |now| now.checked = true) {
                        all.push(heard(Word::Checked, Given::Nothing));
                    }
                    all
                }
                ControlKind::Art => {
                    let (area, unit) = self.layout(control);
                    let now = &self.controls[control];
                    let place = |layer: &Layer| layer.area(area, unit, now.scroll);
                    let on = Some(point).filter(|&p| holds(area, p)).and_then(|p| area_at(&now.layers, p, place));
                    let name = on.and_then(|l| if let Shape::Area { name, .. } = &l.shape { Some(name) } else { None });
                    vec![heard(Word::Click, name.map_or(Given::Nothing, |name| Given::Text(name.clone())))]
                }
                _ => plain(Word::Click),
            },
        }
    }

    /// The open forms, also the game's, whose handler of this mod's commands is due: `ran` of them have run.
    pub fn commands_due(&mut self, of: usize, ran: u64) -> Vec<Target> {
        let mods = self.open.iter_mut().map(|o| (Target::Form(o.form), &mut o.commands));
        let games = self.game_open.iter_mut().map(|o| (Target::GameForm(o.form), &mut o.commands));
        let is_due = |(target, commands): (Target, &mut Vec<u64>)| {
            let seen = commands.get_mut(of).filter(|seen| **seen != ran)?;
            *seen = ran;
            Some(target)
        };
        games.chain(mods).filter_map(is_due).collect()
    }

    /// The game's own forms that are open now, from the bottom, each by its number and which opening of it this is ->
    /// the events of the ones that closed and opened since the last time.
    pub fn follow(&mut self, now: &[(u32, u64)], commands: &[u64]) -> Vec<Heard> {
        let followed = |id: u32| self.made.followed.iter().position(|f| f.id == id);
        let now: Vec<_> = now.iter().filter_map(|&(id, opening)| Some((followed(id)?, opening))).collect();
        let heard = |form, word| Heard { target: Target::GameForm(form), word, given: Given::Nothing };
        let (stay, closed): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.game_open).into_iter().partition(|o| now.contains(&(o.form, o.opening)));
        self.game_open = stay;
        // (the one in front first, as they close)
        let mut events: Vec<_> = closed.iter().rev().map(|o| heard(o.form, Word::Close)).collect();
        for (form, opening) in now {
            if !self.game_open.iter().any(|o| (o.form, o.opening) == (form, opening)) {
                self.game_open.push(GameOpen { form, opening, commands: commands.to_vec() });
                events.push(heard(form, Word::Open));
            }
        }
        events
    }

    /// Whether the form is open, a mod's or the game's.
    pub fn has(&self, target: Target) -> bool {
        match target {
            Target::Form(form) => self.is_open(form),
            Target::GameForm(form) => self.game_open.iter().any(|o| o.form == form),
            Target::Control(_) | Target::Editor(_) | Target::LineButton(_) => false,
        }
    }

    /// Every open form: the game's, then the mods'.
    pub fn all_open(&self) -> Vec<Target> {
        let games = self.game_open.iter().map(|o| Target::GameForm(o.form));
        games.chain(self.open.iter().map(|o| Target::Form(o.form))).collect()
    }

    /// The open forms, the one in front last.
    pub fn open_forms(&self) -> Vec<usize> {
        self.open.iter().map(|o| o.form).collect()
    }
}

impl Control {
    /// Where it lies in the window, and how many of the window's pixels a unit of its layers is.
    pub fn layout(&self, window: Window) -> (Area, f32) {
        let area = window.area(&self.place).map(f32::round);
        let pixels = self.art.as_ref().is_some_and(|art| art.pixels);
        (area, if pixels { 1.0 } else { window.scale() })
    }

    /// The help under the pointer: of the place of its art that it is on, else its own.
    pub fn help_at<'a>(&'a self, now: &'a Now, window: Window, point: (f32, f32)) -> &'a str {
        let (area, unit) = self.layout(window);
        match area_at(&now.layers, point, |layer| layer.area(area, unit, now.scroll)).map(|l| &l.shape) {
            Some(Shape::Area { tip, .. }) if !tip.is_empty() => tip,
            _ => &self.help,
        }
    }
}
