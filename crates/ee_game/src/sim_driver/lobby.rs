//! The lobby's choices (TEST ONLY): which combo gets which line, in the harness's order (tools/harness/ai_game.py),
//! and a line found by name.

use super::options::{c_atol, Options};
use crate::lobby::lobby_form::Control;
use ee_sim::ids::LobbySeat;

/// The seats the lobby shows.
pub const VISIBLE_SEATS: usize = 8;

const LAST_LINE: &str = "#last";

/// The text trimmed of blanks and tabs, in lower case (ASCII).
pub fn lower(text: &str) -> String {
    text.trim_matches(|c| c == ' ' || c == '\t').to_ascii_lowercase()
}

/// A line by name (ai_game.py resolve): "#k" an index, "#last" the last line, else the exact line, else the one line it
/// starts, else the one line containing it. `Err` the failure's text.
pub fn resolve(value: &str, lines: &[String], what: &str) -> Result<usize, String> {
    if value == LAST_LINE && !lines.is_empty() {
        return Ok(lines.len() - 1);
    }
    if let Some(rest) = value.strip_prefix('#') {
        let k = c_atol(rest);
        if k < 0 || k as usize >= lines.len() {
            return Err(format!("{what}: index {value} outside the combo's {} lines", lines.len()));
        }
        return Ok(k as usize);
    }
    let key = lower(value);
    let lowered: Vec<String> = lines.iter().map(|l| lower(l)).collect();
    if let Some(k) = lowered.iter().position(|l| *l == key) {
        return Ok(k);
    }
    let mut hits: Vec<usize> = (0..lines.len()).filter(|&k| lowered[k].starts_with(&key)).collect();
    if hits.is_empty() {
        hits = (0..lines.len()).filter(|&k| lowered[k].contains(&key)).collect();
    }
    if hits.len() != 1 {
        return Err(format!("{what}: '{value}' matches {} of the lines {}", hits.len(), lines.join("|")));
    }
    Ok(hits[0])
}

/// The engine names of `--engine` (a comma list; "" none).
pub fn engines(list: &str) -> Vec<String> {
    if list.is_empty() {
        return Vec::new();
    }
    list.split(',').map(str::to_string).collect()
}

/// The lobby's list of controls and values, applied in order, absolutely (ai_game.py): the defaults, the options' map
/// size, map type, difficulty and `--lobby` boxes over them, no team and 5 starting citizens for each playing seat,
/// then each computer seat's engine box (`choice` gives the box's line of an engine name, `Err` the failure).
pub fn lobby_options(
    o: &Options,
    choice: &mut dyn FnMut(&str) -> Result<i32, String>,
) -> Result<Vec<(Control, String)>, String> {
    let mut options: Vec<(Control, String)> = [
        (Control::GameType, "Random Map"),
        (Control::MapSize, "Small"),
        (Control::MapType, "Continental"),
        (Control::Resources, "Standard - High"),
        (Control::EpochStart, "#0"),
        (Control::EpochEnd, LAST_LINE),
        (Control::UnitLimit, "1200"),
        (Control::Wonders, "Off"),
        (Control::Variant, "Standard"),
        (Control::Difficulty, "Easy"),
        (Control::Speed, "Very Fast"),
    ]
    .iter()
    .map(|&(c, v)| (c, v.to_string()))
    .collect();
    fn set(options: &mut Vec<(Control, String)>, control: Control, value: &str) {
        match options.iter_mut().find(|o| o.0 == control) {
            Some(o) => o.1 = value.to_string(),
            None => options.push((control, value.to_string())),
        }
    }
    let named =
        [(Control::MapSize, &o.map_size), (Control::MapType, &o.map_type), (Control::Difficulty, &o.difficulty)];
    for (control, value) in named {
        if !value.is_empty() {
            set(&mut options, control, value);
        }
    }
    if o.desktop_defaults {
        // The browser asks for the visible game defaults, not the test driver's presets.
        options.clear();
    }
    for (c, v) in &o.lobby {
        set(&mut options, *c, v);
    }
    let given = |options: &[(Control, String)], control| options.iter().any(|x| x.0 == control);
    // the player's seat, then the computers'
    let seats = || LobbySeat::all().take(1 + o.computers.max(0) as usize);
    for seat in seats() {
        let (team, citizens) = (Control::Team(seat), Control::Citizens(seat));
        let missing = (!given(&options, team), !given(&options, citizens));
        if missing.0 && !o.desktop_defaults {
            options.push((team, "-".into()));
        }
        if missing.1 && !o.desktop_defaults {
            options.push((citizens, "5".into()));
        }
    }
    let engines = engines(&o.engine);
    for (seat, name) in seats().skip(1).zip(engines.iter().cycle()) {
        let control = Control::Engine(seat);
        if !given(&options, control) {
            options.push((control, format!("#{}", choice(name)?)));
        }
    }
    Ok(options)
}
