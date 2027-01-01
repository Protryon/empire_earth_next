//! Gameplay shortcuts: typed actions over a snapshot of the units.
//! HUD idle buttons preserve Shift from the click.

use ee_data::known;
use ee_sim::ids::ClassId;
#[cfg(test)]
use ee_sim::unit_ids::{EEUnitActionID, EEUnitGoalKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupAction {
    Select { add: bool },
    AddSelection,
    Create,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Group { action: GroupAction, group: u8 },
    SelectUnit(u32),
    AddUnit(u32),
}

use ee_hud::shortcuts;
pub(crate) use ee_hud::shortcuts::{Aircraft, UnitSelection};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shortcut {
    Group { action: GroupAction, group: u8 },
    PlayerEvent,
    Aircraft(Aircraft),
    Units(UnitSelection),
}

impl Shortcut {
    pub(crate) fn units(unit_type: Option<ClassId>, idle_workers: bool, idle_military: bool, select_all: bool) -> Self {
        Self::Units(UnitSelection { unit_type, idle_workers, idle_military, select_all })
    }

    /// The number the recorded forms knew the shortcut by.
    #[cfg(test)]
    pub(crate) fn number(self) -> u32 {
        match self {
            Self::Group { action, group } => {
                u32::from(group)
                    + match action {
                        GroupAction::Select { add: false } => 0x0e00,
                        GroupAction::Select { add: true } => 0x0e10,
                        GroupAction::AddSelection => 0x0e20,
                        GroupAction::Create => 0x0e30,
                    }
            }
            Self::PlayerEvent => 0x0e40,
            Self::Aircraft(aircraft) => 0x0e50 + aircraft as u32,
            Self::Units(units) => {
                0x0f00_0000
                    | (units.idle_workers as u32) << 16
                    | (units.idle_military as u32) << 17
                    | (units.select_all as u32) << 18
                    | units.unit_type.map_or(0, |unit_type| unit_type.raw().into())
            }
        }
    }

    pub(super) fn run(self, h: &mut impl HotKeyHost, world: &mut ee_sim::World) {
        match self {
            Self::Group { action, group } => {
                h.update_selection(world);
                h.reset_saved(world);
                h.send(Selection::Group { action, group });
                if action == GroupAction::Create {
                    h.refresh_group(group, world);
                }
            }
            Self::PlayerEvent => h.player_event(world),
            Self::Aircraft(aircraft) => select_aircraft(h, aircraft, world),
            Self::Units(selection) => select_units(h, selection, None, world),
        }
    }
}

// Retained for the recorded screen operation trace.

pub use ee_hud::shortcuts::EeScreensHotKeyUnit;

// the unit categories, types, families, actions and goals (ee/EEUnitClassIDs.h, ee/EEUnitGoal.h)

/// The game's calls of the hot keys.
pub trait HotKeyHost {
    fn update_selection(&mut self, world: &mut ee_sim::World);
    fn reset_saved(&mut self, world: &mut ee_sim::World);
    fn send(&mut self, selection: Selection);
    fn refresh_group(&mut self, group: u8, world: &ee_sim::World);
    fn player_event(&mut self, world: &mut ee_sim::World);
    fn shift_value(&mut self) -> i32;
    fn alarm(&mut self);
    /// The current player's units, with the distances from the view's centre if asked for.
    fn units(&mut self, distances: bool, sim_world: &ee_sim::World) -> Vec<EeScreensHotKeyUnit>;
    /// The idle citizens the player has stepped through.
    fn idle_walk<R>(&mut self, step: impl FnOnce(&mut ee_hud::cycle::Walk) -> R) -> R
    where
        Self: Sized;
    /// Centre on the selected record after issuing the local selection command.
    fn center(&mut self, index: usize, sim_world: &mut ee_sim::World);
}

pub use crate::hud::types::IdleUnit;

impl IdleUnit {
    fn selection(self) -> UnitSelection {
        UnitSelection {
            unit_type: (self == Self::Citizen).then_some(known::unit::CITIZEN),
            idle_workers: self == Self::Citizen,
            idle_military: self == Self::Military,
            select_all: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn event(self) -> u32 {
        Shortcut::Units(self.selection()).number()
    }

    /// The HUD captures Shift on click. A later key release must not change an add into a replacement.
    pub(crate) fn select(self, h: &mut impl HotKeyHost, shift: bool, sim_world: &mut ee_sim::World) {
        select_units(h, self.selection(), Some(shift), sim_world);
    }
}

/// `EEUIEHKUnitSelection`: the hot key's units (idle citizens, idle military, town centres and capitols, or a unit
/// type; granaries take improved ones too); the next one by id after the selection's highest (or the lowest
/// unselected, or the lowest) with the camera on it, or all of them; Shift adds to the selection.
/// port: idle citizens come nearest to the view first, not by id ([`ee_hud::cycle::Walk`]).
fn select_units<H: HotKeyHost>(
    h: &mut H,
    selection: UnitSelection,
    shift: Option<bool>,
    sim_world: &mut ee_sim::World,
) {
    let select_all = selection.select_all;
    h.update_selection(sim_world);
    let selection = if selection.idle_workers && !select_all {
        let units = h.units(true, sim_world);
        h.idle_walk(|walk| shortcuts::next_idle_worker(walk, &units)).into_iter().collect()
    } else {
        shortcuts::candidates(selection, &h.units(false, sim_world))
    };
    if selection.is_empty() {
        return;
    }
    h.reset_saved(sim_world);
    let add = shift.unwrap_or_else(|| h.shift_value() > 0);
    // the original popped its selection from the back
    for (count, &(i, uid)) in selection.iter().rev().enumerate() {
        if !add && count == 0 {
            h.send(Selection::SelectUnit(uid));
            if !select_all {
                h.center(i, sim_world);
            }
        } else {
            h.send(Selection::AddUnit(uid));
        }
    }
}

/// `EEUIESelectClosestAircraft`: the matching aircraft closest to the point under the view's centre (Shift: one not
/// yet selected, added); the hot key alarm when there is none.
fn select_aircraft<H: HotKeyHost + ?Sized>(h: &mut H, kind: Aircraft, sim_world: &mut ee_sim::World) {
    let replace = h.shift_value() == 0;
    let units = h.units(true, sim_world);
    let closest = shortcuts::closest_aircraft(&units, kind, replace);
    match closest {
        Some(id) if replace => h.send(Selection::SelectUnit(id)),
        Some(id) => h.send(Selection::AddUnit(id)),
        None => h.alarm(),
    };
}

pub(super) fn play_alarm(host: &mut impl crate::ui_host::game_cpp::Cpp) {
    if let Some(sound) = host.sound_hot_key_alarm() {
        host.sound_play(sound);
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aircraft_alarm_requires_a_loaded_sound() {
        let mut host = crate::ui_host::game_cpp::Fake::default();
        play_alarm(&mut host);
        assert_eq!(host.calls(), "sound_hot_key_alarm()");
        let mut host = crate::ui_host::game_cpp::Fake::default();
        host.answer("sound_hot_key_alarm", &[41]);
        play_alarm(&mut host);
        assert_eq!(host.calls(), "sound_hot_key_alarm()\nsound_play(SoundObjectHandle(41))");
    }

    #[test]
    fn numbers() {
        assert_eq!(Shortcut::units(Some(ClassId::new(0x20)), true, false, true).number(), 0x0f05_0020);
        assert_eq!(Shortcut::Aircraft(Aircraft::Planetary).number(), 0x0e55);
        assert_eq!(Shortcut::Group { action: GroupAction::Create, group: 9 }.number(), 0x0e39);
    }
}
