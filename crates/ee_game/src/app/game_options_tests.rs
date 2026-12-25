//! game_options.rs: the defaults, the validating copy, the lobby defaults and the saved game's bytes.

use crate::app::game_options::*;
use crate::app::save_io::*;
use ee_base::fs;
use ee_sim::ai::seat::ComputerEngine;
use ee_sim::save_versions::SaveVersion;

#[test]
fn stock_population_limits_match_the_pre_game_defaults() {
    let rows = include_str!("../../../../data/db/dbworld.csv");
    let range = format!("26,unit_limit_range,,,50,{MAX_UNIT_LIMIT}");
    let default = format!("27,unit_limit_default,,,{DEFAULT_UNIT_LIMIT},");
    assert!(rows.lines().any(|line| line == range));
    assert!(rows.lines().any(|line| line == default));
}

/// A file as FSFile writes it (4-byte longs and floats, 1-byte bools) with the strings as length-prefixed bytes; the
/// unknown variants and the operations seen.
#[derive(Default)]
struct File {
    bytes: Vec<u8>,
    at: usize,
    names: Vec<String>,
    strings: [String; 3],
    unknown_variant: Option<u32>,
    reads: usize,
    loaded: Vec<Text>,
    checked_variant: bool,
}

impl File {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.at + n > self.bytes.len() {
            return None;
        }
        self.at += n;
        Some(&self.bytes[self.at - n..self.at])
    }
    fn put_string(&mut self, s: &str) {
        self.bytes.extend_from_slice(&(s.len() as u32).to_le_bytes());
        self.bytes.extend_from_slice(s.as_bytes());
    }
    fn get_string(&mut self) -> Option<String> {
        let n = u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize;
        Some(String::from_utf8(self.take(n)?.to_vec()).unwrap())
    }
}

const EOF: fs::Error = fs::Error::Failed;

impl ee_sim::units::save_prim::SaveIo for File {
    fn transfer(&mut self, field: ee_sim::units::save_prim::Primitive<'_>) -> fs::Result<()> {
        use ee_sim::units::save_prim::Primitive::*;
        match field {
            ReadU32(v) => {
                self.reads += 1;
                let Some(bytes) = self.take(4) else { return Err(EOF) };
                *v = u32::from_le_bytes(bytes.try_into().unwrap());
            }
            WriteU32(v) => self.bytes.extend_from_slice(&v.to_le_bytes()),
            ReadI32(v) => {
                self.reads += 1;
                let Some(bytes) = self.take(4) else { return Err(EOF) };
                *v = i32::from_le_bytes(bytes.try_into().unwrap());
            }
            WriteI32(v) => self.bytes.extend_from_slice(&v.to_le_bytes()),
            ReadF32(v) => {
                self.reads += 1;
                let Some(bytes) = self.take(4) else { return Err(EOF) };
                *v = f32::from_le_bytes(bytes.try_into().unwrap());
            }
            WriteF32(v) => self.bytes.extend_from_slice(&v.to_le_bytes()),
            ReadBool(v) => {
                self.reads += 1;
                let Some(bytes) = self.take(1) else { return Err(EOF) };
                *v = bytes[0] != 0;
            }
            WriteBool(v) => self.bytes.push(u8::from(v)),
            _ => panic!("unexpected options field"),
        }
        Ok(())
    }
}
impl File {
    fn text(&mut self, text: Text) -> &mut String {
        match text {
            Text::Slot(i) => &mut self.names[i],
            Text::Campaign => &mut self.strings[0],
            Text::Scenario => &mut self.strings[1],
            Text::MapName => &mut self.strings[2],
        }
    }
}
impl SaveHost for File {
    fn save_text(&mut self, text: Text) -> fs::Result<()> {
        let s = self.text(text).clone();
        self.put_string(&s);
        Ok(())
    }
}
impl LoadHost for File {
    fn load_text(&mut self, text: Text) -> fs::Result<()> {
        self.reads += 1;
        self.loaded.push(text);
        *self.text(text) = self.get_string().ok_or(EOF)?;
        Ok(())
    }
    fn variant_known(&mut self, index: u32) -> bool {
        self.checked_variant = true;
        self.unknown_variant != Some(index)
    }
}
fn limits() -> EeAppOptionsLimits {
    EeAppOptionsLimits {
        load_types: 6,
        resource_levels: 4,
        variants: 3,
        epochs: 15,
        map_sizes: 6,
        map_size_default: 1,
        difficulties: 3,
        speeds: 4,
        speed_default: 1,
        wonders_default: 3,
        wonders_maximum: 10,
        unit_limit_minimum: 25,
        unit_limit_maximum: 1200,
        unit_limit_default: 500,
        engine_choices: 6,
    }
}

fn sample() -> (EeAppOptionsFields, Vec<EeAppOptionsPlayerFields>, File) {
    let mut o = options_default(&limits());
    o.game_speed = 2;
    o.load_type = 2;
    o.variant = 1;
    o.map_size = 4;
    o.epoch_start = 3;
    o.epoch_end = 11;
    o.resources = 2;
    o.unit_limit = 700;
    o.wonders_for_victory = 5;
    o.difficulty = 2;
    o.campaign_checksum = 0xdead_beef;
    o.lock_speed = true;
    o.cheat_codes = true;
    o.is_multiplayer = true;
    o.is_scenario_game = true;
    o.lock_difficulty = true;
    let mut players = vec![EeAppOptionsPlayerFields::open(); ee_sim::ids::LobbySeat::COUNT];
    for (i, p) in players.iter_mut().enumerate() {
        p.kind = (i % 4) as _;
        p.ping = i as f32 * 1.5;
        p.slot = i as _;
        p.color = (15 - i) as _;
        p.team = (i / 2) as _;
        p.starting_citizens = (i * 3) as _;
        p.is_local = i == 0;
        p.is_ready = i % 2 == 1;
        p.b36 = i % 3 != 0;
        p.engine = ComputerEngine::from_number(i as u32 % 6);
    }
    let f = File {
        names: (0..ee_sim::ids::LobbySeat::COUNT).map(|i| format!("slot {i}")).collect(),
        strings: ["Roman".into(), "a conqueror".into(), "map x".into()],
        ..Default::default()
    };
    (o, players, f)
}

#[test]
fn defaults_are_the_constructors() {
    let p = EeAppOptionsPlayerFields::open();
    assert_eq!((p.kind, p.loaded_type, p.b36, p.engine), (3, 3, true, ComputerEngine::Classic));
    let o = options_default(&limits());
    assert_eq!((o.epoch_start, o.epoch_end, o.unit_limit, o.map_size, o.game_speed), (15, 14, 50, 1, 1));
    assert_eq!((o.wonders_for_victory, o.victory, o.b407, o.cheat_codes), (3, true, true, false));
}

#[test]
fn save_then_load_is_the_same_and_in_file_order() {
    let (o, players, mut f) = sample();
    save(&mut f, &o, &players).unwrap();
    // 16 slots of (4 + name + 4*6 + 3 + 4) bytes, the options' 10 longs, 8 bools, 2 strings, a long, a bool, a
    // string; port: Lock Difficulty's bool
    let names: usize = (0..16).map(|i| 4 + format!("slot {i}").len()).sum();
    let strings = 4 + 5 + 4 + 11 + 4 + 5;
    assert_eq!(f.bytes.len(), 16 * (4 + 20 + 3 + 4) + names + 40 + 8 + strings + 4 + 1 + 1);
    let bytes = f.bytes.clone();
    let mut g = File { bytes, names: vec![String::new(); 16], ..Default::default() };
    let mut o2 = options_default(&limits());
    let mut p2 = vec![EeAppOptionsPlayerFields::open(); 16];
    load(&mut g, &mut o2, &mut p2, SaveVersion::CURRENT, &limits()).unwrap();
    assert_eq!(g.at, g.bytes.len());
    let mut want = players.clone();
    for p in &mut want {
        p.loaded_type = p.kind as _;
    }
    assert_eq!(p2, want);
    let mut o_want = o;
    o_want.b407 = o2.b407; // not saved
    assert_eq!(o2, o_want);
    assert_eq!(g.names, f.names);
    assert_eq!(g.strings, f.strings);
}

#[test]
fn loading_a_slot_discards_the_previous_lobby_computers_difficulty() {
    let (_, players, mut file) = sample();
    save_player(&mut file, &players[0], 0).unwrap();
    let mut reused = EeAppOptionsPlayerFields::open();
    reused.computer_difficulty = Some(2);
    load_player(&mut file, &mut reused, 0, SaveVersion::CURRENT, &limits()).unwrap();
    assert_eq!(reused.computer_difficulty, None);
}

#[test]
fn a_save_before_0_287_has_no_lock_difficulty() {
    let (o, players, mut f) = sample();
    save(&mut f, &o, &players).unwrap();
    // 0.286: the options end at the map name; the lock reads off
    let mut g =
        File { bytes: f.bytes[..f.bytes.len() - 1].to_vec(), names: vec![String::new(); 16], ..Default::default() };
    let mut o2 = options_default(&limits());
    o2.lock_difficulty = true;
    let mut p2 = vec![EeAppOptionsPlayerFields::open(); 16];
    load(&mut g, &mut o2, &mut p2, SaveVersion::minor(286), &limits()).unwrap();
    assert_eq!(g.at, g.bytes.len());
    assert!(!o2.lock_difficulty);
}

#[test]
fn old_saves_renumber_the_engine_and_lack_the_map_name() {
    let (o, players, mut f) = sample();
    save(&mut f, &o, &players).unwrap();
    for (version, numbers) in [
        (SaveVersion::minor(251), [0, 2, 1]),
        (SaveVersion::minor(253), [0, 1, 2]),
        (SaveVersion::new(1, 0), [0, 1, 2]),
    ] {
        let mut file = File { bytes: f.bytes.clone(), names: vec![String::new(); 16], ..Default::default() };
        for (slot, expected) in numbers.into_iter().enumerate() {
            let mut seat = EeAppOptionsPlayerFields::open();
            load_player(&mut file, &mut seat, slot, version, &limits()).unwrap();
            assert_eq!(seat.engine.number(), expected, "{version:?}, slot {slot}");
        }
    }
    // 0.252: 1 was the first AI, 2 random
    let mut g = File { bytes: f.bytes.clone(), names: vec![String::new(); 16], ..Default::default() };
    let mut p2 = vec![EeAppOptionsPlayerFields::open(); 16];
    let mut o2 = options_default(&limits());
    load(&mut g, &mut o2, &mut p2, SaveVersion::minor(252), &limits()).unwrap();
    let engines: Vec<_> = p2.iter().map(|p| p.engine.number()).collect();
    assert_eq!(&engines[..6], &[0, 2, 1, 0, 0, 0]);
    // before 0.200 the map name is not read (nor, before 0.251, the engine): the save without each slot's engine
    // and the map name
    let mut old = Vec::new();
    let mut at = 0;
    for i in 0..16 {
        let n = 4 + 4 + format!("slot {i}").len() + 20 + 3;
        old.extend_from_slice(&f.bytes[at..at + n]);
        at += n + 4;
    }
    old.extend_from_slice(&f.bytes[at..f.bytes.len() - (4 + 5 + 1)]);
    let mut g = File { bytes: old, names: vec![String::new(); 16], ..Default::default() };
    load(&mut g, &mut o2, &mut p2, SaveVersion::minor(199), &limits()).unwrap();
    assert_eq!(g.at, g.bytes.len());
    assert!(!g.loaded.contains(&Text::MapName));
    assert_eq!((o2.campaign_checksum, p2[5].engine, p2[15].color), (0xdead_beef, ComputerEngine::Classic, 0));
    assert!(g.loaded.contains(&Text::Scenario));
}

#[test]
fn load_falls_back_for_unknown_resources_and_variants() {
    let (mut o, players, mut f) = sample();
    o.resources = 9;
    o.variant = 2;
    save(&mut f, &o, &players).unwrap();
    let mut g =
        File { bytes: f.bytes.clone(), names: vec![String::new(); 16], unknown_variant: Some(2), ..Default::default() };
    let mut o2 = options_default(&limits());
    let mut p2 = vec![EeAppOptionsPlayerFields::open(); 16];
    load(&mut g, &mut o2, &mut p2, SaveVersion::minor(280), &limits()).unwrap();
    assert_eq!((o2.resources, o2.variant), (0, 0));
    // a variant out of range is not asked about
    o.variant = 7;
    let mut f = File { names: f.names.clone(), strings: f.strings.clone(), ..Default::default() };
    save(&mut f, &o, &players).unwrap();
    let mut g = File { bytes: f.bytes.clone(), names: vec![String::new(); 16], ..Default::default() };
    load(&mut g, &mut o2, &mut p2, SaveVersion::minor(280), &limits()).unwrap();
    assert_eq!(o2.variant, 0);
    assert!(!g.checked_variant);
}

#[test]
fn a_read_error_stops_the_load() {
    let (o, players, mut f) = sample();
    save(&mut f, &o, &players).unwrap();
    f.bytes.truncate(10);
    let mut g = File { bytes: f.bytes.clone(), names: vec![String::new(); 16], ..Default::default() };
    let mut o2 = options_default(&limits());
    let mut p2 = vec![EeAppOptionsPlayerFields::open(); 16];
    p2[0].engine = ComputerEngine::Random;
    p2[0].computer_difficulty = Some(2);
    o2.lock_difficulty = true;
    o2.variant = 1;
    g.unknown_variant = Some(1);
    assert_eq!(load(&mut g, &mut o2, &mut p2, SaveVersion::minor(280), &limits()), Err(EOF));
    assert_eq!(p2[0].loaded_type, players[0].kind as i32);
    assert_eq!(p2[0].engine, ComputerEngine::Classic);
    assert_eq!(p2[0].computer_difficulty, None);
    assert!(!o2.lock_difficulty);
    assert!(g.checked_variant);
    assert_eq!(o2.variant, 0);
    // the first slot's type read, its name failed; nothing after the failure
    let reads = g.reads;
    assert_eq!(reads, 2);
}

#[test]
fn assign_validates_each_setting() {
    let l = limits();
    let mut src = options_default(&l);
    src.load_type = 6;
    src.resources = 4;
    src.variant = 3;
    src.epoch_start = 16;
    src.epoch_end = 2;
    src.map_size = 6;
    src.difficulty = 3;
    src.game_speed = 4;
    src.wonders_for_victory = 11;
    src.unit_limit = 1201;
    src.b407 = false;
    let mut dst = options_default(&l);
    assign(&mut dst, &src, &l);
    assert_eq!((dst.load_type, dst.resources, dst.variant, dst.epoch_start), (0, 0, 0, 0));
    // the end falls back to the start already chosen
    assert_eq!(dst.epoch_end, 0);
    assert_eq!((dst.map_size, dst.difficulty, dst.game_speed), (1, 0, 1));
    assert_eq!((dst.wonders_for_victory, dst.unit_limit, dst.b407), (0, 25, true));
    // random start epochs (== the count) keep any end below the count
    src.epoch_start = 15;
    src.epoch_end = 3;
    assign(&mut dst, &src, &l);
    assert_eq!((dst.epoch_start, dst.epoch_end), (15, 3));
    src.epoch_start = 5;
    assign(&mut dst, &src, &l);
    assert_eq!((dst.epoch_start, dst.epoch_end), (5, 5));
    let (s, _, _) = sample();
    let mut d = options_default(&l);
    assign(&mut d, &s, &l);
    assert_eq!(d, s);
}

#[test]
fn set_defaults_takes_the_preferred_difficulty_when_known() {
    let l = limits();
    let (mut o, _, _) = sample();
    set_defaults(&mut o, &l, 2);
    assert_eq!((o.resources, o.epoch_start, o.epoch_end, o.unit_limit, o.difficulty), (3, 15, 14, 500, 2));
    assert_eq!((o.victory, o.cheat_codes, o.is_multiplayer, o.is_scenario_game), (false, true, false, false));
    // untouched: the checksum (the lobby's copy)
    assert_eq!(o.campaign_checksum, 0xdead_beef);
    set_defaults(&mut o, &l, 3);
    assert_eq!(o.difficulty, 0);
}
