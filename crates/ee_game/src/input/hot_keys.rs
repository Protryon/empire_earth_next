//! Gameplay shortcuts. Form bindings retain the original event numbers.
//! Decode once when a binding fires, then use typed actions and a unit snapshot.
//! HUD idle buttons bypass event encoding and preserve Shift from the click.

/// `EEUIEHKSelectGroup(group, false)` / `(group, true)`: the number keys (with Alt: the true one).
pub const EE_SCREENS_HK_SELECT_GROUP: u32 = 0x0e00;
pub const EE_SCREENS_HK_SELECT_GROUP_ADD: u32 = 0x0e10;
/// `EEUIEHKAddSelectionToGroup(group)` (Shift) and `EEUIEHKCreateGroup(group)` (Ctrl).
pub const EE_SCREENS_HK_ADD_TO_GROUP: u32 = 0x0e20;
pub const EE_SCREENS_HK_CREATE_GROUP: u32 = 0x0e30;
/// Space: the player event action.
pub const EE_SCREENS_HK_PLAYER_EVENT: u32 = 0x0e40;
/// `EEUIESelectClosestAircraft(kind)` (kinds 0..5).
pub const EE_SCREENS_HK_AIRCRAFT: u32 = 0x0e50;
/// `EEUIEHKUnitSelection(type, idle workers, idle military, select all)`: this base, the flags in bits 16..18, the
/// unit type in the low 16 bits ([`selection_event`]).
pub const EE_SCREENS_HK_UNIT_SELECTION: u32 = 0x0f00_0000;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct UnitSelection {
    unit_type: i32,
    idle_workers: bool,
    idle_military: bool,
    select_all: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Aircraft {
    Bomber,
    AtomicBomber,
    Fighter,
    OtherFighter,
    Space,
    Planetary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shortcut {
    Group { action: GroupAction, group: u8 },
    PlayerEvent,
    Aircraft(Aircraft),
    Units(UnitSelection),
}

impl Shortcut {
    pub(super) fn decode(event: u32) -> Option<Self> {
        if event == EE_SCREENS_HK_PLAYER_EVENT {
            return Some(Self::PlayerEvent);
        }
        if event & 0xff00_0000 == EE_SCREENS_HK_UNIT_SELECTION {
            return Some(Self::Units(UnitSelection {
                unit_type: i32::from(event as u16),
                idle_workers: event & (1 << 16) != 0,
                idle_military: event & (1 << 17) != 0,
                select_all: event & (1 << 18) != 0,
            }));
        }
        if let Some(index) = event.checked_sub(EE_SCREENS_HK_AIRCRAFT) {
            use Aircraft::*;
            return [Bomber, AtomicBomber, Fighter, OtherFighter, Space, Planetary]
                .get(index as usize)
                .copied()
                .map(Self::Aircraft);
        }
        let group = (event & 0xf) as u8;
        if group >= 10 {
            return None;
        }
        let action = match event & !0xf {
            EE_SCREENS_HK_SELECT_GROUP => GroupAction::Select { add: false },
            EE_SCREENS_HK_SELECT_GROUP_ADD => GroupAction::Select { add: true },
            EE_SCREENS_HK_ADD_TO_GROUP => GroupAction::AddSelection,
            EE_SCREENS_HK_CREATE_GROUP => GroupAction::Create,
            _ => return None,
        };
        Some(Self::Group { action, group })
    }

    pub(super) fn run(self, h: &mut (impl HotKeyHost + ?Sized), world: &mut ee_sim::World) {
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

/// The unit selection hot key's code for its constructor's arguments (the unit type a 16-bit type id).
pub fn selection_event(unit_type: i32, idle_workers: bool, idle_military: bool, select_all: bool) -> u32 {
    EE_SCREENS_HK_UNIT_SELECTION
        | (idle_workers as u32) << 16
        | (idle_military as u32) << 17
        | (select_all as u32) << 18
        | (unit_type as u32 & 0xffff)
}

// Retained for the recorded screen operation trace.
#[cfg(test)]
pub const EE_SCREENS_GAME_HK_SHIFT: u32 = 0x265;

/// A unit of the current player's list as the hot keys see it. The unit's own fields (`unit_type`, `category`,
/// `command`, `max_velocity`, `complex_id`, [`EE_SCREENS_HK_F_SELECTED`]) are filled for a complex, living unit on a tile; the
/// complex unit's (`c_*`, `distance`) for any unit with a complex unit, and `distance` only for the aircraft's
/// snapshot (the squared distance from the point under the view's centre, z 0; a carried unit's its container's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensHotKeyUnit {
    pub unit_id: u32,
    pub complex_id: u32,
    pub flags: u32,
    pub unit_type: i32,
    pub category: u32,
    pub command: u32,
    pub max_velocity: u32,
    pub c_category: u32,
    pub c_hit_points: i32,
    pub c_goal_kind: u32,
    pub c_family: u32,
    pub c_ammo: u32,
    pub c_type: i32,
    pub c_max_hit_points: i32,
    pub distance: u32,
}

/// [`EeScreensHotKeyUnit::flags`]
pub const EE_SCREENS_HK_F_COMPLEX: u32 = 1; // the unit has a complex unit
pub const EE_SCREENS_HK_F_ALIVE: u32 = 2; // the unit's hit points > 0
pub const EE_SCREENS_HK_F_ON_TILE: u32 = 4; // the unit is on a tile
pub const EE_SCREENS_HK_F_SELECTED: u32 = 8; // the selected group contains its complex unit
pub const EE_SCREENS_HK_F_C_COMMANDABLE: u32 = 0x10;
pub const EE_SCREENS_HK_F_C_TILE: u32 = 0x20; // the complex unit's tile x is not -10000
pub const EE_SCREENS_HK_F_C_CONTAINER: u32 = 0x40;
pub const EE_SCREENS_HK_F_C_DISABLED: u32 = 0x80;
pub const EE_SCREENS_HK_F_C_PREVIOUS_PART: u32 = 0x100;
pub const EE_SCREENS_HK_F_C_GOAL: u32 = 0x200;

// the unit categories, types, families, actions and goals (ee/EEUnitClassIDs.h, ee/EEUnitGoal.h)
const CATEGORY_LAND_CITIZEN: u32 = 6;
const CATEGORY_NAVAL_CITIZEN: u32 = 0x16;
const CATEGORY_AIRPLANE: u32 = 3;
const CATEGORY_PLANET_SPACESHIP: u32 = 0x22;
const TYPE_TOWN_CENTER: i32 = ee_data::known::unit::B_TOWN_CENTER;
const TYPE_CAPITOL: i32 = ee_data::known::unit::B_CAPITOL;
const TYPE_GRANARY: i32 = ee_data::known::unit::B_GRANARY;
const TYPE_GRANARY_IMPROVED: i32 = ee_data::known::unit::B_GRANARY_IMPROVED;
const TYPE_SPACE_FIGHTER: i32 = ee_data::known::unit::SP15_SPACE_FIGHTER;
const TYPE_PLANETARY_FIGHTER: i32 = ee_data::known::unit::A_FIGHTER15_PLANETARY_FIGHTER;
const FAMILY_AIRCRAFT: u32 = 5;
const FAMILY_BOMBER: u32 = 0x14;
const FAMILY_ATOMIC_BOMBER: u32 = 0x2a;
const ACTION_IDLE: u32 = 5000;
const ACTION_WAIT_FOR_OPEN_POSITION: u32 = 4026;
const GOAL_LOCATION: u32 = 1;

/// The game's calls of the hot keys.
pub trait HotKeyHost {
    fn update_selection(&mut self, world: &mut ee_sim::World);
    fn reset_saved(&mut self, world: &mut ee_sim::World);
    fn send(&mut self, selection: Selection);
    fn refresh_group(&mut self, group: u8, world: &ee_sim::World);
    fn player_event(&mut self, world: &mut ee_sim::World);
    fn shift_value(&mut self) -> i32;
    fn alarm(&mut self);
    /// The current player's units (the aircraft's snapshot with the distances).
    fn units(&mut self, aircraft: bool, sim_world: &ee_sim::World) -> Vec<EeScreensHotKeyUnit>;
    /// Centre on the selected record after issuing the local selection command.
    fn center(&mut self, index: usize, sim_world: &mut ee_sim::World);
}

/// The two idle-unit selectors shared by the form's event factory and the HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleUnit {
    Citizen,
    Military,
}

impl IdleUnit {
    fn selection(self) -> UnitSelection {
        const TYPE_CITIZEN: i32 = ee_data::known::unit::CITIZEN;
        UnitSelection {
            unit_type: if self == Self::Citizen { TYPE_CITIZEN } else { 0 },
            idle_workers: self == Self::Citizen,
            idle_military: self == Self::Military,
            select_all: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn event(self) -> u32 {
        let selection = self.selection();
        selection_event(selection.unit_type, selection.idle_workers, selection.idle_military, selection.select_all)
    }

    /// The HUD captures Shift on click. A later key release must not change an add into a replacement.
    pub(crate) fn select(self, h: &mut impl HotKeyHost, shift: bool, sim_world: &mut ee_sim::World) {
        select_units(h, self.selection(), Some(shift), sim_world);
    }
}

/// `EEUIEHKUnitSelection`: the hot key's units (idle citizens, idle military, town centres and capitols, or a unit
/// type; granaries take improved ones too); the next one by id after the selection's highest (or the lowest
/// unselected, or the lowest) with the camera on it, or all of them; Shift adds to the selection.
fn select_units<H: HotKeyHost + ?Sized>(
    h: &mut H,
    selection: UnitSelection,
    shift: Option<bool>,
    sim_world: &mut ee_sim::World,
) {
    let UnitSelection { unit_type, idle_workers, idle_military, select_all } = selection;
    h.update_selection(sim_world);
    let special = unit_type == TYPE_TOWN_CENTER;
    // the candidates: (record index, complex unit's id, selected), once per matching rule as the original
    let mut units: Vec<(usize, u32, bool)> = Vec::new();
    let all = h.units(false, sim_world);
    let want = EE_SCREENS_HK_F_COMPLEX | EE_SCREENS_HK_F_ALIVE | EE_SCREENS_HK_F_ON_TILE;
    for (i, u) in all.iter().enumerate().filter(|(_, u)| u.flags & want == want) {
        let entry = (i, u.complex_id, u.flags & EE_SCREENS_HK_F_SELECTED != 0);
        let citizen = u.category == CATEGORY_LAND_CITIZEN || u.category == CATEGORY_NAVAL_CITIZEN;
        if idle_workers && citizen && (u.command == ACTION_IDLE || u.command == ACTION_WAIT_FOR_OPEN_POSITION) {
            units.push(entry);
        }
        if idle_military && !citizen && u.command == ACTION_IDLE && f32::from_bits(u.max_velocity) > 0.0 {
            units.push(entry);
        }
        if special && (u.unit_type == TYPE_CAPITOL || u.unit_type == TYPE_TOWN_CENTER) {
            units.push(entry);
        }
        if unit_type == TYPE_GRANARY && u.unit_type == TYPE_GRANARY_IMPROVED {
            units.push(entry);
        }
        if !idle_workers && !idle_military && !special && unit_type == u.unit_type {
            units.push(entry);
        }
    }
    if units.is_empty() {
        return;
    }
    h.reset_saved(sim_world);
    let selection: Vec<(usize, u32)> = if !select_all {
        let (mut lowest_selected, mut highest_selected, mut lowest_unselected) = (None, None, None);
        let id = |u: Option<(usize, u32)>| u.map(|(_, id)| id);
        for &(i, uid, selected) in &units {
            if selected {
                if id(lowest_selected).is_none_or(|l| uid < l) {
                    lowest_selected = Some((i, uid));
                }
                if id(highest_selected).is_none_or(|l| uid > l) {
                    highest_selected = Some((i, uid));
                }
            } else if id(lowest_unselected).is_none_or(|l| uid < l) {
                lowest_unselected = Some((i, uid));
            }
        }
        let next = if let Some((_, highest)) = highest_selected {
            let mut next: Option<(usize, u32)> = None;
            for &(i, uid, selected) in &units {
                if uid > highest && id(next).is_none_or(|n| uid < n) && !selected {
                    next = Some((i, uid));
                }
            }
            next.or(lowest_unselected).or(lowest_selected)
        } else {
            lowest_unselected
        };
        vec![next.expect("a candidate")]
    } else {
        units.iter().rev().map(|&(i, uid, _)| (i, uid)).collect()
    };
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

/// `IsSelectableAircraft`: a living, commandable, free aircraft of the kind (bombers, atomic bombers, two fighter
/// groups, space or planetary fighters); one inside a container only at full hit points.
fn selectable_aircraft(u: &EeScreensHotKeyUnit, kind: Aircraft) -> bool {
    if u.flags & EE_SCREENS_HK_F_COMPLEX == 0
        || (u.c_category != CATEGORY_AIRPLANE && u.c_category != CATEGORY_PLANET_SPACESHIP)
    {
        return false;
    }
    let free = u.c_hit_points > 0
        && u.flags & EE_SCREENS_HK_F_C_COMMANDABLE != 0
        && u.flags & (EE_SCREENS_HK_F_C_TILE | EE_SCREENS_HK_F_C_CONTAINER) != 0
        && u.flags & EE_SCREENS_HK_F_C_DISABLED == 0
        && u.flags & EE_SCREENS_HK_F_C_PREVIOUS_PART == 0
        && (u.flags & EE_SCREENS_HK_F_C_GOAL == 0 || u.c_goal_kind == GOAL_LOCATION);
    if !free {
        return false;
    }
    let (family, ammo) = (u.c_family, u.c_ammo);
    let kind_matches = match kind {
        Aircraft::Bomber => family == FAMILY_BOMBER && ammo == 0x1f,
        Aircraft::AtomicBomber => family == FAMILY_ATOMIC_BOMBER && ammo == 0x1f,
        Aircraft::Fighter => family == FAMILY_AIRCRAFT && ammo == 0xc,
        Aircraft::OtherFighter => family == FAMILY_AIRCRAFT && (ammo == 0x28 || ammo == 0x1e || ammo == 0x29),
        Aircraft::Space => u.c_type == TYPE_SPACE_FIGHTER,
        Aircraft::Planetary => u.c_type == TYPE_PLANETARY_FIGHTER,
    };
    kind_matches && (u.flags & EE_SCREENS_HK_F_C_CONTAINER == 0 || u.c_hit_points == u.c_max_hit_points)
}

/// `EEUIESelectClosestAircraft`: the matching aircraft closest to the point under the view's centre (Shift: one not
/// yet selected, added); the hot key alarm when there is none.
fn select_aircraft<H: HotKeyHost + ?Sized>(h: &mut H, kind: Aircraft, sim_world: &mut ee_sim::World) {
    let replace = h.shift_value() == 0;
    let units = h.units(true, sim_world);
    let mut closest: Option<(u32, f32)> = None;
    for u in &units {
        if !selectable_aircraft(u, kind) || (!replace && u.flags & EE_SCREENS_HK_F_SELECTED != 0) {
            continue;
        }
        let distance = f32::from_bits(u.distance);
        if closest.is_none_or(|(_, best)| distance < best) {
            closest = Some((u.unit_id, distance));
        }
    }
    match closest {
        Some((id, _)) if replace => h.send(Selection::SelectUnit(id)),
        Some((id, _)) => h.send(Selection::AddUnit(id)),
        None => h.alarm(),
    };
}

pub(super) fn play_alarm(host: &mut impl crate::ui_host::game_cpp::Cpp) {
    if !host.sound_hot_key_alarm().is_null() {
        let sound = host.sound_hot_key_alarm();
        host.sound_play(sound);
    }
}

/// Unknown form events continue through the form event chain.
pub fn dispatch<H: HotKeyHost + ?Sized>(h: &mut H, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    Shortcut::decode(event)?.run(h, sim_world);
    Some(0)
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
        host.answer("sound_hot_key_alarm", &[41, 41]);
        play_alarm(&mut host);
        assert_eq!(host.calls(), "sound_hot_key_alarm()\nsound_hot_key_alarm()\nsound_play(SoundObjectHandle(41))");
    }

    #[test]
    fn codes() {
        let code = selection_event(0x20, true, false, true);
        assert_eq!(code, 0x0f05_0020);
        assert_eq!(
            Shortcut::decode(code),
            Some(Shortcut::Units(UnitSelection {
                unit_type: 0x20,
                idle_workers: true,
                idle_military: false,
                select_all: true
            }))
        );
        assert_eq!(Shortcut::decode(EE_SCREENS_HK_AIRCRAFT + 5), Some(Shortcut::Aircraft(Aircraft::Planetary)));
        for invalid in [EE_SCREENS_HK_AIRCRAFT + 6, 0x0e0a, 0x0e1a, 0x0e2a, 0x0e3a, 0x0e41, u32::MAX] {
            assert_eq!(Shortcut::decode(invalid), None);
        }
        for key in [IdleUnit::Citizen, IdleUnit::Military] {
            assert_eq!(Shortcut::decode(key.event()), Some(Shortcut::Units(key.selection())));
        }
    }
}
