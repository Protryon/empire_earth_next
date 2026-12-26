//! The events, value types and status box controls that the shared game form
//! displays. Both event loops route these values to the same controls.
use ee_data::formation::FormationKind;

pub(crate) mod bindings;

pub(crate) fn zoom_message(mode: ee_base::math::camera::ZoomMode) -> u32 {
    use ee_base::{math::camera::ZoomMode, string_ids};
    match mode {
        ZoomMode::Normal => string_ids::IDS_NORMAL_ZOOM_MODE,
        ZoomMode::Epic => string_ids::IDS_EPIC_ZOOM_MODE,
        ZoomMode::Isometric => string_ids::IDS_ISOMETRIC_ZOOM_MODE,
    }
}

/// The three states of the clock label on form 11.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ClockMode {
    #[default]
    Hidden,
    GameTime,
    FrameRate,
}

impl ClockMode {
    pub fn next(self) -> Self {
        match self {
            Self::Hidden => Self::GameTime,
            Self::GameTime => Self::FrameRate,
            Self::FrameRate => Self::Hidden,
        }
    }
}

/// The behaviors with a button face, in the order the panel asks about them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    Scout,
    StandGround,
    Guard,
    Aggressive,
}

/// The airport's three rally timers, by the number their message carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RallyTimer {
    Fighter = 1,
    Bomber,
    Atomic,
}

/// The save a quick load takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickSave {
    Last,
    Auto,
}

/// What the main game form's buttons, hot keys and posted events ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainGameEvent {
    /// The cancel button: the mouse mode left.
    CancelMode,
    /// The loaded media written to a file: the main menu's two hot keys, the scenario editor's.
    DumpMedia {
        replace: bool,
        leaks: bool,
    },
    ScenarioDialog,
    Statistics,
    CivBuilder,
    Chat,
    Diplomacy,
    Options,
    /// Shift pressed or released.
    Shift(bool),
    Flare,
    Rally(RallyTimer),
    EnterEditor,
    QuickSave,
    QuickLoad(QuickSave),
    /// F3, the status button's pause and the server's posted pause.
    Pause,
    /// Escape: the mouse mode or the scenario's message left, else the in-game menu.
    Escape,
    ToggleClock,
    Kill {
        all: bool,
    },
    /// The current player attacks the others (its allies too).
    Attack {
        allies: bool,
    },
    ToggleHidden,
    /// Follow the lead unit.
    Follow,
    Perspective,
    Speed {
        faster: bool,
    },
    Behavior(Behavior),
    PreviousMessages,
    /// The formation menu's eight buttons.
    Formation(FormationKind),
}

/// A control of the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxControl {
    /// One of the nine attribute icons.
    Icon(u32),
    /// The label of one of the nine attribute icons.
    Label(u32),
    Bar(BoxBar),
    Portrait,
    Name,
    /// The civilization's name (absent in the scenario editor).
    Civilization,
    ArmorTitle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxBar {
    HitPoints,
    Middle,
    /// Absent in the scenario editor, as the fourth.
    Third,
    Fourth,
}

/// The two idle-unit selectors shared by the form's event factory and the HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleUnit {
    Citizen,
    Military,
}

/// The rows of the form's chat.
pub(crate) const CHAT_LINES: usize = 7;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChatLine {
    pub name: String,
    pub text: String,
    pub color: [f32; 3],
    pub expires: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DialogFrame {
    #[serde(with = "dialog_lines")]
    pub lines: std::sync::Arc<[String]>,
    pub line_height: u32,
    pub offset: u32,
}

mod dialog_lines {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(lines: &[String], out: S) -> Result<S::Ok, S::Error> {
        lines.serialize(out)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Arc<[String]>, D::Error> {
        Vec::<String>::deserialize(input).map(Into::into)
    }
}
