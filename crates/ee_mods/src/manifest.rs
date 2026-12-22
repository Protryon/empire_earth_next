//! A mod's folder: its `mod.ini`, its settings (`config.ini` and the player's values), and which mods run in which
//! order.

use crate::ini::{Ini, Section};
use std::fs;
use std::path::{Path, PathBuf};

/// The Art of Conquest, which this game has built in: a mod that asks for it or requires it finds it running.
pub const AOC: &str = "unearthed.aoc";

/// The deepest header of a settings page.
const DEEPEST_HEADER: i64 = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum OptionKind {
    Slider { min: f64, max: f64, step: f64 },
    Toggle,
    Choice(Vec<String>),
    Header { level: i64, open: bool },
}

/// A setting of a mod.
#[derive(Clone, Debug, PartialEq)]
pub struct ModOption {
    pub key: String,
    pub label: String,
    pub help: String,
    pub kind: OptionKind,
    /// Read while the data loads: a change takes a restart, and every player of a game needs the same value.
    pub startup: bool,
    pub cosmetic: bool,
    pub default: String,
    pub value: String,
}

/// A mod folder with a `mod.ini`.
#[derive(Clone, Debug, PartialEq)]
pub struct Mod {
    pub folder: String,
    pub directory: PathBuf,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub requires: Vec<String>,
    /// It changes nothing the simulation reads, so the players of a game may differ in it.
    pub cosmetic: bool,
    pub default_on: bool,
    pub window_title: String,
    pub game_version: String,
    pub options: Vec<ModOption>,
    pub enabled: bool,
    /// Why it cannot run.
    pub problem: Option<String>,
}

/// A number as the settings show and keep it: up to 6 decimals, no trailing zeros.
fn setting_number(value: f64) -> String {
    let text = format!("{value:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_string()
}

impl OptionKind {
    /// `value` as this setting can hold it: a slider's in its range and on its step, a toggle's 0 or 1, a choice's
    /// one of its entries. None when it is no value of the setting's.
    fn accept(&self, value: &str) -> Option<String> {
        match self {
            OptionKind::Slider { min, max, step } => {
                let mut n = value.parse::<f64>().ok().filter(|n| n.is_finite())?.clamp(*min, *max);
                if *step > 0.0 {
                    n = (min + ((n - min) / step + 0.5).floor() * step).min(*max);
                }
                Some(setting_number(n))
            }
            OptionKind::Toggle => matches!(value, "0" | "1").then(|| value.to_string()),
            OptionKind::Choice(entries) => entries.iter().find(|e| e.eq_ignore_ascii_case(value)).cloned(),
            OptionKind::Header { .. } => None,
        }
    }

    /// The value of a setting whose `config.ini` gives no default it can hold.
    fn first(&self) -> String {
        match self {
            OptionKind::Slider { min, .. } => setting_number(*min),
            OptionKind::Toggle => "0".to_string(),
            OptionKind::Choice(entries) => entries.first().cloned().unwrap_or_default(),
            OptionKind::Header { .. } => String::new(),
        }
    }
}

impl ModOption {
    fn read(section: &Section, header_level: &mut i64, player: Option<&Section>, log: &mut Vec<String>) -> ModOption {
        let number = |name: &str, default: f64| {
            section.get(name).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(default)
        };
        let kind = match section.get("Type").unwrap_or("slider").to_ascii_lowercase().as_str() {
            "toggle" => OptionKind::Toggle,
            "choice" => OptionKind::Choice(section.list("Choices")),
            "header" => {
                // at most one level below the header before it
                let asked = section.get("Level").and_then(|v| v.parse::<i64>().ok()).unwrap_or(1);
                let level = asked.clamp(1, (*header_level + 1).min(DEEPEST_HEADER));
                if level != asked {
                    log.push(format!("its setting {} has Level = {asked}, taken as {level}", section.name));
                }
                *header_level = level;
                OptionKind::Header { level, open: section.get("Open") != Some("0") }
            }
            _ => {
                let min = number("Min", 0.0);
                OptionKind::Slider { min, max: number("Max", 100.0).max(min), step: number("Step", 1.0) }
            }
        };
        let default = section.get("Default").and_then(|v| kind.accept(v)).unwrap_or_else(|| kind.first());
        let value = player.and_then(|p| p.get(&section.name)).and_then(|v| kind.accept(v));
        ModOption {
            key: section.name.clone(),
            label: section.get("Label").unwrap_or(&section.name).to_string(),
            help: section.get("Help").unwrap_or("").to_string(),
            startup: section.flag("Startup"),
            cosmetic: section.flag("Cosmetic"),
            value: value.unwrap_or_else(|| default.clone()),
            default,
            kind,
        }
    }
}

impl Mod {
    /// The mod of a folder; None when it has no `mod.ini` with a `[Mod]` section (a folder of the player's own).
    fn read(mods: &Path, folder: &str, log: &mut Vec<String>) -> Option<Mod> {
        let directory = mods.join(folder);
        let ini = Ini::parse(&fs::read(find_file(&directory, "mod.ini")?).ok()?);
        let s = ini.section("Mod")?;
        let text = |name: &str| s.get(name).unwrap_or("").to_string();
        let id = s.get("Id").filter(|id| !id.is_empty()).unwrap_or(folder).to_string();
        let mut say = |line: String| log.push(format!("{folder}: {line}"));
        let kind = s.get("Kind").unwrap_or("simulation");
        let cosmetic = kind.eq_ignore_ascii_case("cosmetic");
        if !cosmetic && !kind.eq_ignore_ascii_case("simulation") {
            say(format!("Kind = {kind} is neither simulation nor cosmetic: taken as simulation"));
        }
        let problem = if id.eq_ignore_ascii_case(AOC) {
            Some("this game has The Art of Conquest built in".to_string())
        } else if s.get("Native").is_some_and(|n| !n.is_empty()) {
            Some("it needs its native module, and this game runs no mod's native code".to_string())
        } else {
            None
        };
        let mut options = Vec::new();
        if let Some(config) = find_file(&directory, "config.ini").and_then(|p| fs::read(p).ok()) {
            let player = fs::read(mods.join(format!("{folder}.ini"))).map(|b| Ini::parse(&b)).unwrap_or_default();
            let (mut level, mut notes) = (0, Vec::new());
            for section in &Ini::parse(&config).sections {
                options.push(ModOption::read(section, &mut level, player.section("Settings"), &mut notes));
            }
            notes.into_iter().for_each(&mut say);
        }
        Some(Mod {
            folder: folder.to_string(),
            name: s.get("Name").unwrap_or(folder).to_string(),
            version: text("Version"),
            description: text("Description"),
            requires: s.list("Requires"),
            cosmetic,
            default_on: s.flag("DefaultOn"),
            window_title: text("WindowTitle"),
            game_version: text("GameVersion"),
            options,
            enabled: false,
            problem,
            directory,
            id,
        })
    }

    pub fn option(&self, key: &str) -> Option<&ModOption> {
        self.options.iter().find(|o| o.key.eq_ignore_ascii_case(key))
    }
}

/// The mods of a Mods folder, by folder name. A folder that cannot be read has none.
pub fn find_mods(mods: &Path, log: &mut Vec<String>) -> Vec<Mod> {
    let mut folders: Vec<String> = fs::read_dir(mods)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.'))
        .collect();
    folders.sort();
    folders.iter().filter_map(|folder| Mod::read(mods, folder, log)).collect()
}

/// The mods in the player's order, each switched on or off as it says; a mod the order does not name follows, on when
/// its `mod.ini` says so.
pub fn apply_order(mut mods: Vec<Mod>, order: &[(String, bool)]) -> Vec<Mod> {
    let mut ordered = Vec::with_capacity(mods.len());
    for (folder, on) in order {
        if let Some(at) = mods.iter().position(|m| m.folder.eq_ignore_ascii_case(folder)) {
            ordered.push(Mod { enabled: *on, ..mods.remove(at) });
        }
    }
    ordered.extend(mods.into_iter().map(|m| Mod { enabled: m.default_on, ..m }));
    ordered
}

/// The mods that are on, each after the mods it requires and otherwise in the list's order. A mod whose requirement
/// is missing or off has a `problem`, and so do mods that require each other in a circle.
pub fn resolve(mods: &[Mod]) -> Vec<Mod> {
    let mut pending: Vec<Mod> = mods.iter().filter(|m| m.enabled).cloned().collect();
    for i in 1..pending.len() {
        if pending[..i].iter().any(|m| m.id.eq_ignore_ascii_case(&pending[i].id)) {
            pending[i].problem.get_or_insert_with(|| "another mod that is on has the same Id".to_string());
        }
    }
    let provides = |list: &[Mod], id: &str| {
        id.eq_ignore_ascii_case(AOC) || list.iter().any(|m| m.problem.is_none() && m.id.eq_ignore_ascii_case(id))
    };
    // a requirement that is not there takes its mod out, and then the mods that require that one
    loop {
        let missing = pending.iter().enumerate().find_map(|(i, m)| {
            let open = m.problem.is_none();
            m.requires.iter().find(|r| open && !provides(&pending, r)).map(|r| (i, r.clone()))
        });
        let Some((i, id)) = missing else { break };
        pending[i].problem = Some(format!("it requires {id}, which is not on"));
    }
    let mut result: Vec<Mod> = Vec::with_capacity(pending.len());
    while let Some(i) =
        pending.iter().position(|m| m.problem.is_none() && m.requires.iter().all(|r| provides(&result, r)))
    {
        result.push(pending.remove(i));
    }
    for m in &mut pending {
        m.problem.get_or_insert_with(|| "its requirements form a circle".to_string());
    }
    result.extend(pending);
    result
}

/// A file or folder named by a script or a rule, inside `directory`: `/` and `\` both separate folders, and letter
/// case does not count, as on the systems the format comes from.
pub fn find_inside(directory: &Path, name: &str) -> Option<PathBuf> {
    let mut at = directory.to_path_buf();
    for part in name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." || part.contains(':') {
            return None;
        }
        let exact = at.join(part);
        at = if exact.exists() {
            exact
        } else {
            let mut names: Vec<_> =
                fs::read_dir(&at).ok()?.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
            names.sort();
            at.join(names.iter().find(|n| n.eq_ignore_ascii_case(part))?)
        };
    }
    Some(at)
}

pub fn find_file(directory: &Path, name: &str) -> Option<PathBuf> {
    find_inside(directory, name).filter(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(id: &str, requires: &[&str]) -> Mod {
        Mod {
            folder: id.to_string(),
            directory: PathBuf::new(),
            id: id.to_string(),
            name: id.to_string(),
            version: String::new(),
            description: String::new(),
            requires: requires.iter().map(|r| r.to_string()).collect(),
            cosmetic: false,
            default_on: false,
            window_title: String::new(),
            game_version: String::new(),
            options: Vec::new(),
            enabled: true,
            problem: None,
        }
    }

    /// Each resolved mod's id, with its problem.
    fn shown(mods: &[Mod]) -> Vec<String> {
        resolve(mods).iter().map(|m| [m.id.as_str(), m.problem.as_deref().unwrap_or("runs")].join(": ")).collect()
    }

    #[test]
    fn requirements_come_first_and_the_order_holds_otherwise() {
        let mods = [made("a", &["C", AOC]), made("b", &[]), made("c", &[])];
        assert_eq!(shown(&mods), ["b: runs", "c: runs", "a: runs"]);
    }

    #[test]
    fn a_missing_requirement_takes_its_mods_out_in_turn() {
        let mods = [made("a", &["b"]), made("b", &["x"]), made("c", &[])];
        assert_eq!(shown(&mods), ["c: runs", "a: it requires b, which is not on", "b: it requires x, which is not on"]);
    }

    #[test]
    fn circles_and_equal_ids_do_not_run() {
        let mods = [made("a", &["b"]), made("b", &["a"]), made("c", &[]), made("C", &[])];
        assert_eq!(
            shown(&mods),
            [
                "c: runs",
                "a: its requirements form a circle",
                "b: its requirements form a circle",
                "C: another mod that is on has the same Id"
            ]
        );
    }

    #[test]
    fn the_player_s_order_wins_and_new_mods_follow() {
        let mut on = made("new", &[]);
        on.default_on = true;
        let mods = apply_order(vec![made("a", &[]), made("b", &[]), on], &[("B".into(), true), ("a".into(), false)]);
        let got: Vec<_> = mods.iter().map(|m| (m.id.as_str(), m.enabled)).collect();
        assert_eq!(got, [("b", true), ("a", false), ("new", true)]);
    }

    #[test]
    fn settings_hold_only_values_they_can_take() {
        let slider = OptionKind::Slider { min: 1.0, max: 10.0, step: 2.0 };
        assert_eq!(slider.accept("4.2").as_deref(), Some("5"));
        assert_eq!(slider.accept("99").as_deref(), Some("10"));
        assert_eq!(slider.accept("x"), None);
        assert_eq!(slider.first(), "1");
        let choice = OptionKind::Choice(vec!["Low".into(), "High".into()]);
        assert_eq!(choice.accept("high").as_deref(), Some("High"));
        assert_eq!(choice.first(), "Low");
        assert_eq!(OptionKind::Toggle.accept("2"), None);
        assert_eq!(setting_number(-0.0), "0");
        assert_eq!(setting_number(0.25), "0.25");
    }
}
