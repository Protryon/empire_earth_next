//! The game lobby's form (form 26, the random map setup) as a model (docs/progress/iced-phase3-plan.md, "The
//! pattern"): the form is model-backed, so the toolkit creates none of its controls. What they held is
//! [`LobbyControls`]: per control (by its index, as the lobby's code names them) its display mode, its check, its
//! label text, combo box lines and selection, trigger events and the form's open
//! event; the trigger events fired and not yet run.
//!
//! The lobby's host (`lobby_form_ffi.rs`, [`LobbyHost`]) decodes the form's control ops ([`ControlOp`]) and texts
//! into the model; everything else (the game's calls, the load screen's form 4) goes to the screens' host. Drawing belongs to iced.
//!
//! The model lives in the iced runtime's mailbox (`iced_ui::with_lobby`), each op a short leaf call on it, so the
//! fixture's poll may read it too.

use super::setup::Command;
use std::collections::{BTreeMap, VecDeque};

use crate::lobby::lobby_form::*;
#[cfg(test)]
use crate::menu::menus::{EE_SCREENS_OP_SHOW, EE_SCREENS_OP_TRIGGER};
#[cfg(test)]
use crate::menu::settings_form::{
    EE_SCREENS_OP_CHECKBOX, EE_SCREENS_OP_COMBO_CLEAR, EE_SCREENS_OP_COMBO_SELECT, EE_SCREENS_OP_SET_CHECKBOX,
    EE_SCREENS_OP_TRIGGER_HERE,
};

/// The check boxes' label strings (their `dbuicontrols` rows' `mStringTableBegin`, by control index): the record
/// games, reveal map, custom civilizations, lock teams, lock speed, cheat codes and victory boxes.
const CHECK_LABELS: [(u32, u32); 7] =
    [(214, 7101), (215, 30283), (216, 7170), (217, 30282), (218, 7103), (219, 30284), (220, 30281)];

/// One control of the form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyControl {
    /// Its display mode as last set (`None`: as its table row has it).
    pub shown: Option<bool>,
    pub checked: bool,
    /// A label's text.
    pub text: Vec<u8>,
    /// A combo box's lines, its list's selection and whether it has one (`UIListBox`'s `mCurrentSelection`,
    /// `mHasSelection`).
    pub lines: Vec<Vec<u8>>,
    pub selection: u32,
    pub has_selection: bool,
    /// Its trigger events by kind (`SetTriggerEvent`; `None`: one was set and taken away).
    pub triggers: BTreeMap<Fire, Option<LobbyEvent>>,
}

impl LobbyControl {
    /// The combo box's `GetCurrentSelection`: OK with lines and a selection; the selection written either way.
    pub fn current(&self) -> (bool, u32) {
        (!self.lines.is_empty() && self.has_selection, self.selection)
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

/// Legacy trigger bindings shared by fixture input and the lobby controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fire {
    Checked,
    Unchecked,
    Selection,
    ButtonUp,
    DoubleClick,
    RightUp,
}

/// The toolkit's trigger kinds (lle/UIControl.h), as the recording has them.
#[cfg(test)]
impl Fire {
    pub(crate) const fn trigger(self) -> u32 {
        match self {
            Fire::Checked => 0x3e9,
            Fire::Unchecked => 0x3ea,
            Fire::Selection => 0x3eb,
            Fire::DoubleClick => 0x3ec,
            Fire::ButtonUp => 0x3f0,
            Fire::RightUp => 0x3f6,
        }
    }

    pub(crate) fn from_trigger(trigger: u32) -> Option<Self> {
        use Fire::*;
        [Checked, Unchecked, Selection, DoubleClick, ButtonUp, RightUp].into_iter().find(|f| f.trigger() == trigger)
    }
}

/// A control op of the form's (`EE_SCREENS_OP_*` on a control), decoded from the host's call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlOp {
    /// `ShowControl`: shown or hidden.
    Show { control: u32, shown: bool },
    /// `SetTriggerEvent(trigger, event)`.
    SetTrigger { control: u32, trigger: Fire, event: Option<LobbyEvent> },
    /// `GetTriggerEvent(trigger) != NULL`.
    HasTrigger { control: u32, trigger: Fire },
    /// The check box's check.
    Checked(u32),
    /// The check box set (no event).
    SetChecked { control: u32, checked: bool },
    /// `DeleteAllEntries`.
    Clear(u32),
    /// `SetCurrentSelection`: the line selected, the box's selection-changed trigger fired.
    Pick { control: u32, line: u32 },
    /// The line selected without the box's change event.
    Select { control: u32, line: u32 },
    /// The combo box's line count.
    Lines(u32),
    /// `DeleteLine`.
    DeleteLine { control: u32, line: u32 },
}

impl TryFrom<LobbyCall> for ControlOp {
    type Error = ();

    fn try_from(request: LobbyCall) -> Result<Self, ()> {
        Ok(match request {
            LobbyCall::Show { control, shown } => Self::Show { control, shown },
            LobbyCall::Trigger { control, trigger, event, .. } | LobbyCall::TriggerHere { control, trigger, event } => {
                Self::SetTrigger { control, trigger, event }
            }
            LobbyCall::HasTrigger { control, trigger } => Self::HasTrigger { control, trigger },
            LobbyCall::Checkbox(control) => Self::Checked(control),
            LobbyCall::SetCheckbox { control, checked } => Self::SetChecked { control, checked },
            LobbyCall::ComboClear(control) => Self::Clear(control),
            LobbyCall::ComboSelect { control, line } => Self::Pick { control, line },
            LobbyCall::TypeSelect { control, line } => Self::Select { control, line },
            LobbyCall::ComboLines(control) => Self::Lines(control),
            LobbyCall::RemoveFirstLine(control) => Self::DeleteLine { control, line: 0 },
            _ => return Err(()),
        })
    }
}

/// Decode the original trace words for compatibility tests only.
#[cfg(test)]
impl TryFrom<(u32, [u32; 4])> for ControlOp {
    type Error = ();

    /// The host's call `(op, [a, b, c, d])`; an error for an op that is not a control's.
    fn try_from((op, [a, b, c, d]): (u32, [u32; 4])) -> Result<Self, ()> {
        let fire = |trigger| Fire::from_trigger(trigger).ok_or(());
        let event = |number| match number {
            0 => Ok(None),
            _ => LobbyEvent::from_number(number).map(Some).ok_or(()),
        };
        Ok(match op {
            EE_SCREENS_OP_SHOW => ControlOp::Show { control: a, shown: b != 0 },
            EE_SCREENS_OP_TRIGGER_HERE => ControlOp::SetTrigger { control: a, trigger: fire(b)?, event: event(c)? },
            // (form, control, trigger, event)
            EE_SCREENS_OP_TRIGGER => ControlOp::SetTrigger { control: b, trigger: fire(c)?, event: event(d)? },
            EE_SCREENS_OP_LE_HAS_TRIGGER => ControlOp::HasTrigger { control: a, trigger: fire(b)? },
            EE_SCREENS_OP_CHECKBOX => ControlOp::Checked(a),
            EE_SCREENS_OP_SET_CHECKBOX => ControlOp::SetChecked { control: a, checked: b != 0 },
            EE_SCREENS_OP_COMBO_CLEAR => ControlOp::Clear(a),
            EE_SCREENS_OP_COMBO_SELECT => ControlOp::Pick { control: a, line: b },
            // (control, whether to select, line)
            EE_SCREENS_OP_LE_TYPE_SELECT if b != 0 => ControlOp::Select { control: a, line: c },
            EE_SCREENS_OP_LE_COMBO_LINES => ControlOp::Lines(a),
            EE_SCREENS_OP_LE_COMBO_DELETE_LINE => ControlOp::DeleteLine { control: a, line: b },
            _ => return Err(()),
        })
    }
}

/// What the fixture reports of the form: its combo boxes (index, selection when it has one, lines) and its check
/// boxes (index, checked).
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
    pub controls: BTreeMap<u32, LobbyControl>,
    /// The form's open event (`SetEvent`: the single player's, the multiplayer host's or client's activation).
    pub open_event: Option<LobbyEvent>,
    /// The trigger events fired (an event and the control it came from), run after the event that fired them, as
    /// the manager ran its queued events.
    pub fired: VecDeque<(LobbyEvent, u32)>,
    /// The session has set the form up since it opened (`LobbyUpdateForm`, the last of the updates a joining player
    /// sends the lobby): its options, players and events are there, and nothing sent earlier can change them.
    pub updated: bool,
}

impl LobbyControls {
    pub fn control(&mut self, index: u32) -> &mut LobbyControl {
        self.controls.entry(index).or_default()
    }

    /// The control `index`'s trigger `fire` fired (when it has one).
    fn fire(&mut self, index: u32, fire: Fire) {
        if let Some(&Some(event)) = self.control(index).triggers.get(&fire) {
            self.fired.push_back((event, index));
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
            Command::Select { choice, line } => return self.control(choice.control()).set_current(line),
            Command::Set { flag, checked } => self.control(flag.control()).checked = checked,
            Command::Start | Command::Cancel | Command::CycleColor { .. } => {}
        }
        true
    }

    /// A combo box's line picked as a person picks it: selected, its selection-changed trigger fired.
    pub fn pick(&mut self, index: u32, line: u32) -> bool {
        let picked = self.control(index).set_current(line);
        if picked {
            self.fire(index, Fire::Selection);
        }
        picked
    }

    /// A check box set as a person clicks it: its checked or unchecked trigger fired when it changed.
    pub fn check(&mut self, index: u32, checked: bool) {
        let c = self.control(index);
        if c.checked == checked {
            return;
        }
        c.checked = checked;
        self.fire(index, if checked { Fire::Checked } else { Fire::Unchecked });
    }

    /// A button released: its button-up trigger fired.
    pub fn click(&mut self, index: u32) {
        self.fire(index, Fire::ButtonUp);
    }

    /// A control op of the form's.
    pub fn apply(&mut self, control_op: ControlOp) -> u32 {
        match control_op {
            ControlOp::Show { control, shown } => self.control(control).shown = Some(shown),
            ControlOp::SetTrigger { control, trigger, event } => {
                self.control(control).triggers.insert(trigger, event);
            }
            ControlOp::HasTrigger { control, trigger } => {
                return self.control(control).triggers.get(&trigger).is_some_and(Option::is_some) as u32
            }
            ControlOp::Checked(control) => return self.control(control).checked as u32,
            ControlOp::SetChecked { control, checked } => self.control(control).checked = checked,
            ControlOp::Clear(control) => self.control(control).clear(),
            ControlOp::Pick { control, line } => {
                self.pick(control, line);
            }
            ControlOp::Select { control, line } => {
                self.control(control).set_current(line);
            }
            ControlOp::Lines(control) => return self.control(control).lines.len() as u32,
            ControlOp::DeleteLine { control, line } => self.control(control).delete(line),
        }
        0
    }

    /// What the fixture reports of the form: each combo box (index, selection when it has one, lines) and each
    /// check box (index, checked), as it reported the toolkit's.
    pub fn fixture_view(&self) -> FixtureView {
        let combos = self
            .controls
            .iter()
            .filter(|(_, c)| !c.lines.is_empty() || c.triggers.contains_key(&Fire::Selection))
            .map(|(&i, c)| (i, c.current().0.then_some(c.selection), c.lines.clone()))
            .collect();
        let checks = CHECK_LABELS.iter().map(|&(i, _)| (i, self.controls.get(&i).is_some_and(|c| c.checked))).collect();
        (combos, checks)
    }
}

/// A check box's label string id (its table row's), if `control` is one of the form's check boxes.
pub fn check_label(control: u32) -> Option<u32> {
    CHECK_LABELS.iter().find(|&&(c, _)| c == control).map(|&(_, id)| id)
}

/// The lobby owns two screens. A load event addresses the file picker even when dispatched
/// without a form handle. Calls naming form 26 still address the lobby explicitly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyPage {
    Setup,
    Load,
}

impl LobbyPage {
    pub fn for_event(event: LobbyEvent) -> Self {
        match event {
            LobbyEvent::CancelLoad
            | LobbyEvent::LoadSavedGame
            | LobbyEvent::OpenLoadSavedGame
            | LobbyEvent::LoadScenario
            | LobbyEvent::OpenLoadScenario => Self::Load,
            _ => Self::Setup,
        }
    }

    pub fn on_lobby(self, form: u32) -> bool {
        form == LE_FORM_LOBBY || form == LE_FORM_EVENT && self == Self::Setup
    }
}

#[cfg(test)]
#[path = "setup_model_tests.rs"]
mod tests;
