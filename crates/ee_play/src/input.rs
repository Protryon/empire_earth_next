//! Translate physical browser keys into the game's keyboard scan codes.
//! The database drives both the HUD labels and the keys that actually fire.
use crate::game::{Game, Modifiers};
use ee_hud::{cycle, panel::Command};
use ee_match_api::Choice;

const ROWS: &[(u32, &[u8])] = &[(0x10, b"QWERTYUIOP"), (0x1e, b"ASDFGHJKL"), (0x2c, b"ZXCVBNM")];
const EXTRA: &[(&str, u32, char)] = &[
    ("Semicolon", 0x27, ';'),
    ("Quote", 0x28, '\''),
    ("Backquote", 0x29, '`'),
    ("Backslash", 0x2b, '\\'),
    ("Slash", 0x35, '/'),
];

fn scan(code: &str) -> Option<u32> {
    if let Some(letter) = code.strip_prefix("Key").filter(|l| l.len() == 1) {
        return ROWS
            .iter()
            .find_map(|(first, row)| row.iter().position(|&v| v == letter.as_bytes()[0]).map(|n| first + n as u32));
    }
    EXTRA.iter().find_map(|&(key, scan, _)| (key == code).then_some(scan))
}

pub fn label(code: u32) -> Option<char> {
    ROWS.iter()
        .find_map(|(first, row)| row.get(code.checked_sub(*first)? as usize).copied().map(char::from))
        .or_else(|| EXTRA.iter().find_map(|&(_, scan, label)| (scan == code).then_some(label)))
}

pub fn command_name(command: Command, locked: bool) -> Option<&'static str> {
    Some(match command {
        Command::Stop => "stop",
        Command::Unload => "unload",
        Command::AttackGround => "ground",
        Command::Rally => "rally",
        Command::Patrol => "patrol",
        Command::ReplantFarms => "replant",
        Command::Convert => "convert",
        Command::Explore => "explore",
        Command::Garrison => "garrison",
        Command::Lock if !locked => "lock",
        Command::Unlock if locked => "unlock",
        Command::Repair => "restore",
        Command::Assimilate => "assimilate",
        Command::SelfDestruct => "self-destruct",
        Command::Pack => "pack",
        Command::Unpack => "unpack",
        Command::Fanaticism => "fanaticism",
        Command::DisableJustInTime | Command::EnableJustInTime => "manufacturing",
        _ if ee_hud::panel::AirportCommand::from_button(command).is_some() => "airport",
        Command::ClearAirport => "clear-airport",
        Command::Heal => "heal",
        Command::Disband => "disband",
        _ => return None,
    })
}

impl Game {
    pub fn show_choice(&self, c: &Choice) -> bool {
        (c.available || c.tech < 15) && self.assets.tech.get(&c.tech).is_none_or(|t| t.button)
    }

    pub fn product(&self, key: u32) -> Option<u32> {
        if key == 0 {
            return None;
        }
        let producer = self.mine()?.class;
        self.frame
            .choices
            .iter()
            .find(|c| {
                c.producer == producer
                    && c.available
                    && self.show_choice(c)
                    && self.assets.tech.get(&c.tech).is_some_and(|t| t.hotkey == key)
            })
            .map(|c| c.tech)
    }

    pub fn command_keys(&self) -> Vec<(&'static str, u32, u32)> {
        let Some(unit) = self.mine().filter(|a| a.built) else { return Vec::new() };
        let Some(abilities) = self.frame.abilities.get(&unit.class) else { return Vec::new() };
        abilities
            .commands
            .iter()
            .filter_map(|number| {
                let key = self.assets.buttons.get(number).copied().unwrap_or_default();
                let command = Command::in_slot(*number)?;
                let hotkey = if self.product(key).is_none() { key } else { 0 };
                Some((command_name(command, unit.locked)?, *number, hotkey))
            })
            .collect()
    }

    pub fn cycle_units(&mut self, kind: &str, key: u32, mods: Modifiers) {
        let list = &self.frame.shortcuts;
        let (ids, missing) = match kind {
            "idle" => (&list.idle_workers, "No idle citizens"),
            "military" => (&list.idle_military, "No idle military units"),
            "town" => (&list.town_centers, "No town centers or Capitols"),
            _ => {
                if let Some(ids) = list.buildings.get(&key) {
                    (ids, "No matching buildings")
                } else {
                    self.notice = "No matching buildings".into();
                    return;
                }
            }
        };
        let units = ids
            .iter()
            .enumerate()
            .filter(|(_, id)| self.controlled(**id))
            .map(|(i, &id)| (i, id, self.selected.contains(&id)))
            .collect::<Vec<_>>();
        let all = mods.ctrl && matches!(kind, "idle" | "military");
        let chosen = if kind == "idle" && !all {
            let [x, y, _] = self.camera.focus;
            let stops = units.iter().filter_map(|&(index, id, selected)| {
                let [u, v, _] = self.get(id)?.pos;
                let distance = (u - x) * (u - x) + (v - y) * (v - y);
                Some(cycle::Stop { index, id, distance, selected })
            });
            let stops = stops.collect::<Vec<_>>();
            self.idle_walk.next(&stops, |id| self.selected.contains(&id)).map(|stop| stop.id).into_iter().collect()
        } else {
            cycle::choose(&units, all).into_iter().rev().map(|(_, id)| id).collect::<Vec<_>>()
        };
        let Some(&id) = chosen.first() else {
            self.notice = missing.into();
            return;
        };
        self.cancel();
        self.pick_units(chosen, mods.shift);
        if !mods.shift && !all {
            self.center(id)
        }
    }

    fn aircraft(&mut self, key: u32, add: bool) -> bool {
        let Some(ids) = self.frame.shortcuts.aircraft.get(&key) else { return false };
        let [x, y, _] = self.camera.focus;
        let units = ids.iter().filter_map(|&id| {
            let [u, v, _] = self.get(id)?.pos;
            Some((id, (u - x) * (u - x) + (v - y) * (v - y), self.selected.contains(&id)))
        });
        if let Some(id) = cycle::closest(units, !add) {
            self.cancel();
            self.pick_units(vec![id], add);
        } else {
            self.notice = "No available aircraft".into();
        }
        true
    }

    pub fn key(&mut self, code: &str, mods: Modifiers, alt: bool) -> bool {
        if let Some(group) = code.strip_prefix("Digit").and_then(|d| d.parse::<u32>().ok()).filter(|&d| d < 10) {
            self.action(if alt { "add-group" } else { "group" }, group, mods);
            return true;
        }
        if alt {
            return false;
        }
        match code {
            "Tab" => self.action("idle", 0, mods),
            "Comma" => self.action("military", 0, mods),
            "Home" if !mods.ctrl => self.action("home", 0, mods),
            "Space" if !mods.ctrl => self.action("center", 0, mods),
            _ => {
                let Some(key) = scan(code) else { return false };
                if mods.ctrl {
                    if !self.frame.shortcuts.buildings.contains_key(&key) {
                        return false;
                    }
                    self.cycle_units("building", key, mods);
                } else if let Some(id) = self.product(key).filter(|_| self.mine().is_some_and(|a| a.built)) {
                    self.action("tech", id, mods);
                } else if let Some((action, button, _)) = self.command_keys().into_iter().find(|&(_, _, k)| k == key) {
                    self.action(action, button, mods);
                } else if code == "KeyH" {
                    self.action("town", 0, mods)
                } else {
                    return self.aircraft(key, mods.shift);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_airport_buttons_target_the_same_orders_as_the_desktop_panel() {
        use ee_hud::panel::AirportCommand;
        let mut count = 0;
        for button in 0..=42 {
            let command = Command::from_button(button);
            let airport = AirportCommand::from_button(command);
            assert_eq!(command_name(command, false) == Some("airport"), airport.is_some(), "{command:?}");
            count += u32::from(airport.is_some());
        }
        assert_eq!(count, 8);
        for (command, name) in [
            (Command::Pack, "pack"),
            (Command::Unpack, "unpack"),
            (Command::Fanaticism, "fanaticism"),
            (Command::EnableJustInTime, "manufacturing"),
            (Command::DisableJustInTime, "manufacturing"),
        ] {
            assert_eq!(command_name(command, false), Some(name));
        }
    }

    #[test]
    fn scan_codes_match_database_keys() {
        for (code, key, text) in [
            ("KeyC", 46, 'C'),
            ("KeyE", 18, 'E'),
            ("KeyB", 48, 'B'),
            ("KeyT", 20, 'T'),
            ("KeyG", 34, 'G'),
            ("KeyP", 25, 'P'),
            ("KeyS", 31, 'S'),
            ("KeyW", 17, 'W'),
            ("Slash", 53, '/'),
        ] {
            assert_eq!(scan(code), Some(key));
            assert_eq!(label(key), Some(text));
        }
        assert_eq!(scan("Key"), None);
        assert_eq!(scan("KeyAA"), None);
        assert_eq!(label(u32::MAX), None);
    }
}
