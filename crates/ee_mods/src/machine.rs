//! What is this machine's own and no other player's: the values a mod keeps in its file (`ee.store`) and the sounds
//! that played (`ee.sound`). Nothing of a game may follow from them, so the simulation's handlers do not have them,
//! and a mod of the simulation has them only where nothing but the screen follows from its scripts
//! ([`Part::Presentation`]).

use crate::ini::Ini;
use crate::manifest;
use crate::script::{answer, give, Args, Out, Part, Session};
use crate::table::Value;
use crate::things::Done;
use ee_lua::{Callback, Context, Function};

pub const STORE_GET: Function = Function::new::<StoreGet>();
pub const STORE_SET: Function = Function::new::<StoreSet>();
pub const SOUND_STATISTICS: Function = Function::new::<SoundStatistics>();

/// The sections of a mod's file that are not its scripts' to write: the Mods page's and the player's answers.
const CLOSED: [&str; 2] = ["Settings", "Permissions"];

/// What the game's program knows of the machine it runs on.
pub trait Machine: Send + Sync {
    /// The sounds played since the game started (`None`: without sound).
    fn sounds(&self) -> Option<Sounds>;
}

/// What became of the sounds that the game asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sounds {
    pub channels: u32,
    /// How many of them hold a sound.
    pub in_use: u32,
    /// Each sample that was asked for, by its id.
    pub samples: Vec<(u32, SoundCounts)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundCounts {
    pub asked: u32,
    pub played: u32,
    /// Played in the place of another of its kind.
    pub replaced: u32,
    /// Looping ones that wait for a channel.
    pub paused: u32,
    pub dropped: u32,
}

impl Session {
    /// Whether the running script has what is this machine's own. A mod of the simulation has it only in the
    /// presentation's state: while its scripts first run they make the tables, and in the simulation's states they
    /// set what its handlers read.
    fn has_machine(&self, what: &str) -> Done<bool> {
        let presents = matches!(self.part, Some(Part::Presentation(_)));
        match self.event {
            Some(event) if !presents => Err(format!(
                "{what} in the handler of {}: it is this machine's own, and the players' games would differ by it",
                event.name()
            )),
            _ => Ok(presents || self.running().cosmetic),
        }
    }

    /// The running mod's own file, as it was when it was first asked for or last written.
    fn stored(&mut self) -> Done<&Ini> {
        let folder = self.running().folder.clone();
        if !self.stores.contains_key(&folder) {
            let ini = manifest::read_values(&self.folder, &folder);
            let ini = ini.map_err(|e| format!("the mod's file {folder}.ini: {e}"))?;
            self.stores.insert(folder.clone(), ini);
        }
        Ok(&self.stores[&folder])
    }
}

/// `ee.store.get("Section", "Name")` -> the text, or nil
struct StoreGet;
impl Callback for StoreGet {
    fn invoke(l: Context<'_>) -> i32 {
        let value = answer(l, |s| {
            let a = Args::read(l);
            let (section, name) = (a.text(0, "ee.store.get: a section")?, a.text(1, "ee.store.get: a name")?);
            if !s.has_machine("ee.store.get()")? {
                return Ok(Out::Nil);
            }
            let value = s.stored()?.section(&section).and_then(|section| section.get(&name));
            let value = value.filter(|value| !value.is_empty());
            Ok(value.map_or(Out::Nil, |value| Out::Value(Value::Text(value.as_bytes().to_vec()))))
        });
        give(l, value)
    }
}

/// `ee.store.set("Section", "Name", "value")` -> whether it is kept
struct StoreSet;
impl Callback for StoreSet {
    fn invoke(l: Context<'_>) -> i32 {
        let done = answer(l, |s| {
            let a = Args::read(l);
            let what = "ee.store.set";
            let section = a.text(0, "ee.store.set: a section")?;
            let name = a.text(1, "ee.store.set: a name")?;
            let value = a.text(2, "ee.store.set: a value")?;
            let has_machine = s.has_machine("ee.store.set()")?;
            if CLOSED.iter().any(|closed| section.trim().eq_ignore_ascii_case(closed)) {
                return Err(format!("{what}: the section \"{section}\" is not a script's to write"));
            }
            let line = ['\r', '\n'];
            if value.contains(line)
                || name.contains(line)
                || name.contains(['=', '[', ']'])
                || section.contains(line)
                || section.contains(['[', ']'])
            {
                return Err(format!("{what}: a section, a name and a value are one line each"));
            }
            if !has_machine {
                return Ok(Out::Bool(false));
            }
            if s.stored()?.section(&section).and_then(|section| section.get(&name)) == Some(value.trim()) {
                return Ok(Out::Bool(true));
            }
            let m = s.running().clone();
            let written =
                manifest::change_values(&s.folder, &m, |ini| ini.set(section.trim(), name.trim(), value.trim()));
            Ok(Out::Bool(match written {
                Ok(ini) => {
                    s.stores.insert(m.folder, ini);
                    true
                }
                Err(e) => {
                    s.say(&format!("{what}: its file cannot be written: {e}"));
                    false
                }
            }))
        });
        give(l, done)
    }
}

/// `ee.sound.statistics()` -> `{ channels, in_use, samples = { [id] = { asked, played, ... } } }`, nil without sound
struct SoundStatistics;
impl Callback for SoundStatistics {
    fn invoke(l: Context<'_>) -> i32 {
        l.check_stack_msg(8, c"too many values");
        // the counts as numbers in the state's arena: no value is left to drop while Lua makes the tables
        let counts = answer(l, |s| {
            let has_machine = s.has_machine("ee.sound.statistics()")?;
            let sounds = match &s.part {
                Some(Part::Presentation(machine)) if has_machine => machine.sounds(),
                _ => None,
            };
            Ok(sounds.map_or(Out::Nil, |sounds| {
                let samples = sounds
                    .samples
                    .iter()
                    .flat_map(|(id, c)| [*id, c.asked, c.played, c.replaced, c.paused, c.dropped].map(i64::from));
                let channels = [sounds.channels, sounds.in_use].map(i64::from);
                Out::Numbers(channels.into_iter().chain(samples).collect())
            }))
        });
        let counts = match counts {
            Ok(crate::script::Flat::Numbers(counts)) => counts.as_chunks::<8>().0,
            other => return give(l, other),
        };
        let number = |at: usize| i64::from_le_bytes(counts[at]);
        l.new_table();
        for (at, name) in [c"channels", c"in_use"].into_iter().enumerate() {
            l.push_integer(number(at));
            l.set_field(-2, name);
        }
        l.new_table();
        for sample in (2..counts.len()).step_by(6) {
            l.new_table();
            for (at, name) in [c"asked", c"played", c"replaced", c"paused", c"dropped"].into_iter().enumerate() {
                l.push_integer(number(sample + 1 + at));
                l.set_field(-2, name);
            }
            l.raw_seti(-2, number(sample));
        }
        l.set_field(-2, c"samples");
        1
    }
}
