//! The random map setup (form 26) as a model (docs/progress/iced-phase3-plan.md, "The pattern"): it has no toolkit
//! controls. What they held is [`LobbyControls`]: a check, a box's lines and selection, the events a control fires, the
//! form's open event, and the events fired and not yet run. What is only shown belongs to the iced screen.
//!
//! The model lives in the iced runtime's mailbox (`iced_ui::with_lobby`), each change a short leaf call on it, so the
//! fixture's poll may read it too.

use super::setup::Command;
use ee_sim::ids::LobbySeat;
use std::collections::{BTreeMap, VecDeque};

use crate::lobby::lobby_form::{Control, LobbyEvent};

/// One control of the form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyControl {
    pub checked: bool,
    /// A combo box's lines, its list's selection and whether it has one (`UIListBox`'s `mCurrentSelection`,
    /// `mHasSelection`).
    pub lines: Vec<Vec<u8>>,
    pub selection: u32,
    pub has_selection: bool,
    /// Its trigger events by kind (`SetTriggerEvent`; `None`: one was set and taken away).
    pub triggers: BTreeMap<Fire, Option<LobbyEvent>>,
}

impl LobbyControl {
    /// The line a combo box has selected.
    pub fn current(&self) -> Option<u32> {
        (!self.lines.is_empty() && self.has_selection).then_some(self.selection)
    }

    /// `UIListBox::ChangeSelectionIndex` (no event: the combo box fires its own).
    fn select(&mut self, index: u32) {
        let count = self.lines.len() as u32;
        self.selection = if count > 0 && index >= count { count - 1 } else { index };
        self.has_selection = true;
    }

    /// `UIComboBox::SetCurrentSelection`: a line in range selected -> whether it was (the combo box then fires its
    /// selection-changed trigger, changed or not).
    fn set_current(&mut self, index: u32) -> bool {
        if index as usize >= self.lines.len() {
            return false;
        }
        self.select(index);
        true
    }

    /// `InsertLine(text, i)`: the selection kept on its line.
    pub fn insert(&mut self, i: u32, text: &[u8]) {
        let at = (i as usize).min(self.lines.len());
        self.lines.insert(at, text.to_vec());
        if self.selection >= at as u32 && self.lines.len() > 1 {
            self.selection += 1;
        }
    }

    /// `UIComboBox::DeleteLine(i)`: the selection kept on its line, or none.
    fn delete(&mut self, i: u32) {
        if (i as usize) < self.lines.len() {
            self.lines.remove(i as usize);
        }
        let count = self.lines.len() as u32;
        if self.has_selection && (self.selection > i || count > 0 && self.selection == count) {
            self.selection -= 1;
        }
        if self.lines.is_empty() {
            self.has_selection = false;
        }
    }

    /// `UIComboBox::DeleteAllEntries`.
    fn clear(&mut self) {
        self.lines.clear();
        self.selection = 0;
        self.has_selection = false;
    }

    /// A text appended as the last line (`AddLine`).
    pub fn append(&mut self, text: &[u8]) {
        let at = self.lines.len() as u32;
        self.insert(at, text);
    }
}

/// What a control's event fires on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fire {
    Checked,
    Unchecked,
    Selection,
    ButtonUp,
    RightUp,
}

/// What the lobby changes in a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlChange<'a> {
    /// The event it fires; `None`: none any more.
    SetTrigger(Control, Fire, Option<LobbyEvent>),
    /// The check box set (no event).
    SetChecked(Control, bool),
    /// The box's lines taken away.
    Clear(Control),
    /// A last line.
    Append(Control, &'a [u8]),
    /// A first line.
    InsertFirst(Control, &'a [u8]),
    RemoveFirst(Control),
    /// The line selected, the box's event fired.
    Pick(Control, u32),
    /// The line selected without the box's event.
    Select(Control, u32),
}

/// What the fixture reports of the form: its combo boxes (number, selection when it has one, lines) and its check
/// boxes (number, checked).
pub type FixtureView = (Vec<(u32, Option<u32>, Vec<Vec<u8>>)>, Vec<(u32, bool)>);

/// What a person does to a control (the fixture's model-backed commands).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyAct {
    /// A combo box's line picked.
    Pick(u32),
    /// A check box set.
    Check(bool),
    /// A button released.
    Click,
}

/// The form's controls' state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyControls {
    pub controls: BTreeMap<Control, LobbyControl>,
    /// The form's open event (`SetEvent`: the single player's, the multiplayer host's or client's activation).
    pub open_event: Option<LobbyEvent>,
    /// The events fired (each with the seat whose row fired it), run after the event that fired them, as the manager
    /// ran its queued events.
    pub fired: VecDeque<(LobbyEvent, Option<LobbySeat>)>,
    /// The session has set the form up since it opened (`LobbyUpdateForm`, the last of the updates a joining player
    /// sends the lobby): its options, players and events are there, and nothing sent earlier can change them.
    pub updated: bool,
}

impl LobbyControls {
    pub fn control(&mut self, control: Control) -> &mut LobbyControl {
        self.controls.entry(control).or_default()
    }

    /// The control's event for `fire` fired (when it has one).
    fn fire(&mut self, control: Control, fire: Fire) {
        if let Some(&Some(event)) = self.control(control).triggers.get(&fire) {
            self.fired.push_back((event, control.seat()));
        }
    }

    /// The form opened anew: the controls as their table rows have them (the toolkit made the form once; a model
    /// starts each time the lobby opens from the same table).
    pub fn reset(&mut self) {
        let open_event = self.open_event;
        *self = LobbyControls { open_event, ..LobbyControls::default() };
    }

    /// Mirror a typed command without firing the compatibility triggers.
    /// A line can disappear after the graphics thread built its snapshot.
    /// Ignore a stale selection instead of applying the previous line again.
    pub(crate) fn accept(&mut self, command: Command) -> bool {
        match command {
            Command::Select { choice, line } => return self.control(choice.into()).set_current(line),
            Command::Set { flag, checked } => self.control(flag.into()).checked = checked,
            Command::Start | Command::Cancel | Command::CycleColor { .. } => {}
        }
        true
    }

    /// A combo box's line picked as a person picks it: selected, its selection-changed trigger fired.
    pub fn pick(&mut self, control: Control, line: u32) -> bool {
        let picked = self.control(control).set_current(line);
        if picked {
            self.fire(control, Fire::Selection);
        }
        picked
    }

    /// A check box set as a person clicks it: its checked or unchecked trigger fired when it changed.
    pub fn check(&mut self, control: Control, checked: bool) {
        let c = self.control(control);
        if c.checked == checked {
            return;
        }
        c.checked = checked;
        self.fire(control, if checked { Fire::Checked } else { Fire::Unchecked });
    }

    /// A button released: its button-up trigger fired.
    pub fn click(&mut self, control: Control) {
        self.fire(control, Fire::ButtonUp);
    }

    /// Whether a control fires an event on `fire`.
    pub fn has_trigger(&self, control: Control, fire: Fire) -> bool {
        self.controls.get(&control).is_some_and(|c| matches!(c.triggers.get(&fire), Some(Some(_))))
    }

    pub fn change(&mut self, change: ControlChange<'_>) {
        match change {
            ControlChange::SetTrigger(control, fire, event) => {
                self.control(control).triggers.insert(fire, event);
            }
            ControlChange::SetChecked(control, checked) => self.control(control).checked = checked,
            ControlChange::Clear(control) => self.control(control).clear(),
            ControlChange::Append(control, text) => self.control(control).append(text),
            ControlChange::InsertFirst(control, text) => self.control(control).insert(0, text),
            ControlChange::RemoveFirst(control) => self.control(control).delete(0),
            ControlChange::Pick(control, line) => {
                self.pick(control, line);
            }
            ControlChange::Select(control, line) => {
                self.control(control).set_current(line);
            }
        }
    }

    /// What the fixture reports of the form: each combo box and each check box, as it reported the toolkit's.
    pub fn fixture_view(&self) -> FixtureView {
        let combos = self
            .controls
            .iter()
            .filter(|(_, c)| !c.lines.is_empty() || c.triggers.contains_key(&Fire::Selection))
            .map(|(control, c)| (control.number(), c.current(), c.lines.clone()))
            .collect();
        let checked = |control| self.controls.get(&control).is_some_and(|c| c.checked);
        (combos, Control::CHECKS.map(|control| (control.number(), checked(control))).into())
    }
}

#[cfg(test)]
#[path = "setup_model_tests.rs"]
mod tests;
