//! In-game file picker events and the original factory replay.
//! The original registration order is retained only for parity tests.

#[cfg(test)]
use crate::hud::{
    main_game::{MainGameEvent, RallyTimer},
    main_group::Behavior,
};
#[cfg(test)]
use crate::input::hot_keys::IdleUnit;
#[cfg(test)]
use crate::menu::main_game_options::EE_SCREENS_GO_DISPLAY_INTRO;

/// The save and load forms' Cancel (`EEUIECancel`: opens the main game form, or the scenario editor's out of a game).
pub const EE_SCREENS_CPP_CANCEL_LOAD: u32 = 0x0001_0001;
/// The main game form's debug unit reload (`EEUIELoadUnit`).
#[cfg(test)]
pub const EE_SCREENS_CPP_LOAD_UNIT: u32 = 0x0001_0002;
/// Original WON statistics form event used by the factory replay.
#[cfg(test)]
pub(crate) const WON_STATS_OPEN: u32 = 8;

/// The main game form's (`EECreateMainGameEvent`).
#[cfg(test)]
fn main_game_event_for(id: u32) -> u32 {
    match id {
        22 => MainGameEvent::Statistics.number(),
        23 => MainGameEvent::Diplomacy.number(),
        25 => MainGameEvent::Chat.number(),
        26 => MainGameEvent::Options.number(),
        211 | 24 => MainGameEvent::CivBuilder.number(),
        212 | 122 => EE_SCREENS_GO_DISPLAY_INTRO,
        27 => EE_SCREENS_CPP_LOAD_UNIT,
        138 => IdleUnit::Citizen.event(),
        139 => IdleUnit::Military.event(),
        140 => MainGameEvent::Rally(RallyTimer::Fighter).number(),
        141 => MainGameEvent::Rally(RallyTimer::Bomber).number(),
        142 => MainGameEvent::Rally(RallyTimer::Atomic).number(),
        143 => MainGameEvent::ScenarioDialog.number(),
        185 => MainGameEvent::ToggleHidden.number(),
        204 => MainGameEvent::Flare.number(),
        205 => MainGameEvent::Behavior(Behavior::Scout).number(),
        206 => MainGameEvent::Behavior(Behavior::StandGround).number(),
        207 => MainGameEvent::Behavior(Behavior::Guard).number(),
        209 => MainGameEvent::Behavior(Behavior::Aggressive).number(),
        241..=248 => MainGameEvent::Formation(id - 241).number(),
        249 => MainGameEvent::PreviousMessages.number(),
        _ => 0,
    }
}

/// The save and load forms' (`EECreateSaveLoadEvent`): their Cancel (`kControlEventCancelLoad`) returns to the previous form, the rest
/// as the screen and the editor decide (save_load.rs).
pub(crate) fn save_load_event_for(id: u32, screen_active: bool, in_editor: bool) -> u32 {
    if id == 15 {
        return EE_SCREENS_CPP_CANCEL_LOAD;
    }
    crate::menu::save_load::save_load_event_for(id, screen_active, in_editor)
}

#[cfg(test)]
mod reference;
#[cfg(test)]
pub(crate) use reference::{control_event_for, form_event_for, EE_SCREENS_CPP_WNS_OPEN};

#[cfg(test)]
mod golden;
