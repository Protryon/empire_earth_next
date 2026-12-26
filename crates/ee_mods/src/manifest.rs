//! A mod's folder: its `mod.ini`, its settings (`config.ini` and the player's values), and which mods run in which
//! order.

use crate::ini::{Ini, Section};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::{fs, io};

/// The Art of Conquest, which this game has built in: a mod that asks for it or requires it finds it running, unless a
/// mod that is on replaces it.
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
    /// It leaves out The Art of Conquest's content (`Replaces = unearthed.aoc`), so it runs before every other mod.
    pub replaces_aoc: bool,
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

    /// How many steps a slider has on the screen; 0 for another kind.
    pub fn steps(&self) -> i32 {
        match self {
            OptionKind::Slider { min, max, step } if *step > 0.0 => {
                ((max - min) / step + 0.5).clamp(1.0, 1000.0) as i32
            }
            OptionKind::Slider { .. } => 100,
            _ => 0,
        }
    }

    /// The step of a slider that shows `value`.
    pub fn step_of(&self, value: &str) -> i32 {
        match (self, value.parse::<f64>()) {
            (OptionKind::Slider { min, max, .. }, Ok(n)) if max > min => {
                ((n - min) / (max - min) * f64::from(self.steps())).round() as i32
            }
            _ => 0,
        }
    }

    /// The value at a slider's step.
    pub fn value_at(&self, step: i32) -> String {
        match self {
            OptionKind::Slider { min, max, .. } => {
                setting_number(min + (max - min) * f64::from(step) / f64::from(self.steps()))
            }
            _ => String::new(),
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

    /// Takes a value as far as the setting can hold it; one it cannot leaves it as it is.
    pub fn set(&mut self, value: &str) {
        if let Some(value) = self.kind.accept(value) {
            self.value = value;
        }
    }

    pub fn is_header(&self) -> bool {
        matches!(self.kind, OptionKind::Header { .. })
    }
}

impl Mod {
    /// Configuration shared by a game's players. A setting belongs to its
    /// mod, even when two mods use the same key. Cosmetic mods can differ.
    pub fn append_simulation_settings(&self, bytes: &mut Vec<u8>) {
        if self.cosmetic {
            return;
        }
        for option in &self.options {
            if matches!(option.kind, OptionKind::Header { .. }) {
                continue;
            }
            // 0xff cannot occur in the UTF-8 fields.
            for value in [&self.id, &option.key, &option.value] {
                bytes.extend_from_slice(value.as_bytes());
                bytes.push(0xff);
            }
        }
    }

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
            replaces_aoc: s.list("Replaces").iter().any(|id| id.eq_ignore_ascii_case(AOC)),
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

/// A mod's file beside its folder: the player's settings and what the mod's scripts keep (`ee.store`). Empty when there
/// is none.
pub(crate) fn read_values(mods: &Path, folder: &str) -> io::Result<Ini> {
    match fs::read(mods.join(format!("{folder}.ini"))) {
        Ok(bytes) => Ok(Ini::parse(&bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Ini::default()),
        Err(e) => Err(e),
    }
}

/// Changes a mod's file, as it is on the disk now -> what it holds then.
pub(crate) fn change_values(mods: &Path, m: &Mod, change: impl FnOnce(&mut Ini)) -> io::Result<Ini> {
    // (the Mods page and a script may write at the same time)
    static WRITING: Mutex<()> = Mutex::new(());
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut ini = read_values(mods, &m.folder)?;
    change(&mut ini);
    let new = mods.join(format!("{}.ini.new", m.folder));
    fs::write(&new, ini.write(&format!("{}: this player's settings (the game writes this file)", m.name)))?;
    fs::rename(&new, mods.join(format!("{}.ini", m.folder)))?;
    Ok(ini)
}

/// Writes the player's values of a mod's settings to `<folder>.ini`, beside the mod's folder. The file's other sections
/// stay: they are the mod's own.
pub fn save_settings(mods: &Path, m: &Mod) -> io::Result<()> {
    let options = || m.options.iter().filter(|o| !o.is_header());
    change_values(mods, m, |ini| options().for_each(|o| ini.set("Settings", &o.key, &o.value))).map(|_| ())
}

/// The mods that this list would run, in their order, each with its settings' values: two lists that are equal here
/// start the same game.
pub fn would_run(mods: &[Mod]) -> Vec<(String, Vec<(String, String)>)> {
    let values = |m: &Mod| {
        let options = m.options.iter().filter(|o| !o.is_header());
        options.map(|o| (o.key.clone(), o.value.clone())).collect()
    };
    resolve(mods).iter().filter(|m| m.problem.is_none()).map(|m| (m.folder.clone(), values(m))).collect()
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

/// Whether The Art of Conquest's content is there with these mods running.
pub fn has_aoc<'a>(running: impl IntoIterator<Item = &'a Mod>) -> bool {
    !running.into_iter().any(|m| m.replaces_aoc)
}

/// The mods that are on, each after the mods it requires and otherwise in the list's order, but one that replaces The
/// Art of Conquest first. A mod whose requirement is missing or off has a `problem`, and so do mods that require each
/// other in a circle.
pub fn resolve(mods: &[Mod]) -> Vec<Mod> {
    let mut pending: Vec<Mod> = mods.iter().filter(|m| m.enabled).cloned().collect();
    pending.sort_by_key(|m| !m.replaces_aoc);
    for i in 1..pending.len() {
        if pending[..i].iter().any(|m| m.id.eq_ignore_ascii_case(&pending[i].id)) {
            pending[i].problem.get_or_insert_with(|| "another mod that is on has the same Id".to_string());
        }
    }
    let aoc = has_aoc(pending.iter().filter(|m| m.problem.is_none()));
    let provides = |list: &[Mod], id: &str| {
        (aoc && id.eq_ignore_ascii_case(AOC))
            || list.iter().any(|m| m.problem.is_none() && m.id.eq_ignore_ascii_case(id))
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
            replaces_aoc: false,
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
    fn a_mod_that_replaces_the_expansion_runs_first_and_alone_of_its_kind() {
        let classic = Mod { replaces_aoc: true, ..made("classic", &[]) };
        let mods = [made("a", &[]), made("b", &[AOC]), classic];
        let why = format!("b: it requires {AOC}, which is not on");
        assert_eq!(shown(&mods), ["classic: runs", "a: runs", why.as_str()]);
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

    #[test]
    fn a_slider_s_steps_and_values_agree() {
        let slider = OptionKind::Slider { min: 0.5, max: 2.0, step: 0.1 };
        assert_eq!(slider.steps(), 15);
        for step in 0..=15 {
            let value = slider.accept(&slider.value_at(step)).unwrap();
            assert_eq!(slider.step_of(&value), step, "{value}");
        }
        assert_eq!(slider.value_at(15), "2");
        let still = OptionKind::Slider { min: 3.0, max: 3.0, step: 1.0 };
        assert_eq!((still.steps(), still.step_of("3"), still.value_at(1)), (1, 0, "3".to_string()));
        assert_eq!(OptionKind::Slider { min: 0.0, max: 1.0, step: 0.0 }.steps(), 100);
        assert_eq!(OptionKind::Slider { min: 0.0, max: 1e9, step: 1.0 }.steps(), 1000);
    }

    #[test]
    fn a_list_that_runs_the_same_mods_is_the_same() {
        let speed = |value: &str| ModOption {
            key: "Speed".into(),
            label: "Speed".into(),
            help: String::new(),
            kind: OptionKind::Slider { min: 0.0, max: 9.0, step: 1.0 },
            startup: false,
            cosmetic: false,
            default: "1".into(),
            value: value.into(),
        };
        let mut mods = vec![made("a", &[]), made("b", &[]), made("off", &[])];
        mods[2].enabled = false;
        mods[0].options.push(speed("1"));
        let start = would_run(&mods);
        assert_eq!(start.len(), 2);
        // a mod that is off, wherever it is and whatever its settings, starts nothing
        mods[2].options.push(speed("3"));
        mods.swap(1, 2);
        assert_eq!(would_run(&mods), start);
        mods[0].options[0].set("4");
        assert_ne!(would_run(&mods), start);
        mods[0].options[0].set("nothing");
        assert_eq!(mods[0].options[0].value, "4");
        mods[0].options[0].set("1");
        mods.swap(0, 2);
        assert_ne!(would_run(&mods), start);
    }

    #[test]
    fn settings_are_written_beside_the_mod_and_read_back() {
        let mods = std::env::temp_dir().join(format!("ee-mod-settings-{}", std::process::id()));
        let folder = mods.join("Test");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("mod.ini"), "[Mod]\nId = t\nName = A Test\n").unwrap();
        let config =
            "[Rules]\nType = header\n[Speed]\nMax = 9\nDefault = 2\n[Size]\nType = choice\nChoices = Low, High\n";
        fs::write(folder.join("config.ini"), config).unwrap();
        fs::write(mods.join("Test.ini"), "[Own]\nkept = yes\n").unwrap();
        let read = || find_mods(&mods, &mut Vec::new()).remove(0);
        let mut m = read();
        assert_eq!((m.options[1].value.as_str(), m.options[2].value.as_str()), ("2", "Low"));
        m.options[1].set("7");
        m.options[2].set("high");
        save_settings(&mods, &m).unwrap();
        assert_eq!(read(), m);
        let text = fs::read_to_string(mods.join("Test.ini")).unwrap();
        assert!(text.contains("[Own]\nkept = yes\n") && !text.contains("Rules"), "{text}");
        fs::remove_dir_all(mods).unwrap();
    }
}
