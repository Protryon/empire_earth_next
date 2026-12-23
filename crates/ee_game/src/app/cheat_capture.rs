//! TEST ONLY: the app profile's cheat sweep (EE-SIM --app-sweep at five game minutes; was EEAppCaptureWorld.cpp's
//! `EEAppCaptureCheatSweepImpl`, `kCheatLines` and `CheatEffect`; tools/sim_capture.py).
//!
//! With the cheats on, each chat line of [`CHEAT_LINES`] is parsed (CHET: the line, its code and parameter); an
//! applied one runs for the local player (and another player when the line names one), then CHEF records every
//! player's state a cheat changes: its five resources, instant build and seeing all, its epoch, an FNV-1a of its units'
//! ids, hit points, resource amounts and (a complex unit's) flight time, power and commandable flag, one of its
//! upgrades' improvement levels, and the camera's location. Last, a code applied with the cheats off (it does
//! nothing). Each CHEF player section uses a single borrowed world after all command callbacks return.
#![allow(clippy::unnecessary_cast)] // c_long is 32 bits on Windows, 64 on LP64

use ee_sim::world::{Header, PlayerView, WorldView};

use crate::app::map_capture::{tag, Fnv, Payload};

/// A parsed cheat invocation.
#[derive(Clone, Copy)]
pub struct CheatCall {
    pub code: i32,
    pub player: i32,
    pub parameter: i32,
}

/// The host calls of the cheat sweep.
pub trait CheatSweepHost {
    fn append_players(&self, roster: WorldView<'_>, out: &mut Payload, sim_world: &ee_sim::World);
    /// Use the same session for parsed lines, nested chat and post-command player snapshots.
    fn recording_active(&self) -> bool;
    fn record(&mut self, tag: u32, bytes: &[u8]);
    /// `gCheatCodes->ParseCheatCode(line)` -> `(code, parameter)`
    fn parse(&mut self, line: &str, sim_world: &mut ee_sim::World) -> (i32, i32);
    /// `gCheatCodes->ApplyCheatCode(code, player, parameter)`
    fn apply(&mut self, cheat: CheatCall, sim_world: &mut ee_sim::World);
    /// `gWorld.mCheatsEnabled = on`; returns the value before.
    fn set_enabled(&mut self, on: bool, sim_world: &mut ee_sim::World) -> bool;
    /// The camera's location at its fraction (x, y, z).
    fn camera(&mut self, _world: &ee_sim::World) -> [f32; 3];
}

/// One chat line of the sweep: whether it is applied, and another player to apply it for (-1 none).
struct Line {
    text: &'static str,
    apply: bool,
    other: i32,
}

const fn line(text: &'static str, apply: bool, other: i32) -> Line {
    Line { text, apply, other }
}

/// The two that end the game ("somebody set up us the bomb", "ahhhcool") are parsed only.
const CHEAT_LINES: [Line; 42] = [
    line("atm", true, 2),
    line("ATM", true, -1),
    line("boston food sucks", true, -1),
    line("you said wood", true, 3),
    line("rock&roll", true, -1),
    line("creatine", true, -1),
    line("all your base are belong to us", true, -1),
    line("bam", true, -1),
    line("bam 3", true, 2),
    line("bam 12", true, -1),
    line("brainstorm", true, -1),
    line("BrainStorm", true, 3),
    line("boston rent", true, -1),
    line("uh, smoke?", true, -1),
    line("slimfast", true, 2),
    line("mine your own business", true, -1),
    line("girlyman", true, -1),
    line("the big dig", true, 3),
    line("columbus", true, -1),
    line("asus drivers", true, -1),
    line("the quotable patella", true, 2),
    line("display cheats", true, -1),
    line("i have the power", true, 2),
    line("coffee train", true, 3),
    line("friendly skies", true, -1),
    line("atm 0", true, -1),
    line("atm 77", true, -1),
    line("goto 40 50", true, -1),
    line("goto 100000 5", true, -1),
    line("goto 12", true, -1),
    line("find 2 5", true, -1),
    line("find 33554440", true, -1),
    line("find", true, -1),
    line("find x y z", true, -1),
    line("nothing here", true, -1),
    line("", true, -1),
    line("a", true, -1),
    line("9", true, -1),
    line("somebody set up us the bomb", false, -1),
    line("ahhhcool", false, -1),
    line("headshot 10", true, -1),
    line("my name is methos", true, -1),
];

/// `kResourceFood` .. `kResourceIron`
const RESOURCES: std::ops::RangeInclusive<usize> = 2..=6;

/// A player's part of CHEF.
fn player_state(world: &ee_sim::World, r: &mut Payload, p: &PlayerView<'_>) {
    let caps: [i32; 7] = p.player().saved.mResourceCaps;
    for i in RESOURCES {
        r.i32(caps[i]);
    }
    let instant: bool = p.player().fields.mInstantBuild;
    r.u32(u32::from(instant) | u32::from(p.sees_all()) << 1);
    r.i32(p.player().objects.mTechnologies.map_or(-1, |tree| world.tech().tree_fields(tree).mCurrentEpoch));
    let mut units = Fnv::default();
    let mut count = 0u32;
    for u in p.units_in(world) {
        count += 1;
        units.i32(u.id() as i32);
        let hit_points: i32 = u.hit_points() as i32;
        units.bytes(&hit_points.to_le_bytes());
        let amount: i32 = u.resource_amount() as i32;
        units.i32(amount);
        if let Some(x) = u.complex_unit_in(world) {
            let cf = x.complex_fields();
            let flight: i32 = cf.mFlightTime;
            let power: i32 = cf.mPower;
            let commandable: bool = cf.mIsCommandable;
            units.bytes(&flight.to_le_bytes());
            units.bytes(&power.to_le_bytes());
            units.i32(i32::from(commandable));
        }
    }
    r.u32(count).hash64(units.0);
    let mut levels = Fnv::default();
    for &upgrade in &p.player().objects.upgrades {
        if let Some(entry) = world.upgrade(upgrade) {
            for &v in entry.levels() {
                levels.i32(v);
            }
        }
    }
    r.hash64(levels.0);
}

/// Use the published slots in their original order, resolving unit links and
/// upgrades against the same session as the command that just completed.
pub(crate) fn append_players(world: &ee_sim::World, roster: WorldView<'_>, out: &mut Payload) {
    for i in 0..roster.num_players() as usize {
        if let Some(player) = roster.in_arena(world).player(i) {
            player_state(world, out, &player);
        }
    }
}

/// CHEF: after line `text`, every player's state and the camera.
fn effect(h: &mut impl CheatSweepHost, world: Option<Header>, text: &str, sim_world: &ee_sim::World) {
    let mut r = Payload::default();
    r.0.extend_from_slice(text.as_bytes());
    r.u32(0);
    if let Some(w) = world {
        h.append_players(w.of(sim_world), &mut r, sim_world);
    }
    let camera = h.camera(sim_world);
    r.f32(camera[0]).f32(camera[1]).f32(camera[2]);
    h.record(tag(b"CHEF"), &r.0);
}

/// The sweep (the caller checks there are cheat codes).
pub fn capture_cheat_sweep(h: &mut impl CheatSweepHost, world: Option<Header>, sim_world: &mut ee_sim::World) {
    if !h.recording_active() {
        return;
    }
    let enabled = h.set_enabled(true, sim_world);
    let local = world.and_then(|w| w.of(sim_world).in_arena(sim_world).current_player()).map_or(0, |p| p.id() as i32);
    for l in &CHEAT_LINES {
        let (code, parameter) = h.parse(l.text, sim_world);
        let mut r = Payload::default();
        r.0.extend_from_slice(l.text.as_bytes());
        r.u32(0).i32(code).i32(parameter);
        h.record(tag(b"CHET"), &r.0);
        if !l.apply || code == 0 {
            continue;
        }
        h.apply(CheatCall { code, player: local, parameter }, sim_world);
        if l.other >= 0 {
            h.apply(CheatCall { code, player: l.other, parameter }, sim_world);
        }
        effect(h, world, l.text, sim_world);
    }
    // a code applied with cheats off does nothing
    h.set_enabled(false, sim_world);
    h.apply(CheatCall { code: 5, player: local, parameter: 0 }, sim_world);
    effect(h, world, "(cheats off) atm", sim_world);
    h.set_enabled(enabled, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Trace {
        active: bool,
        enabled: bool,
        calls: Vec<(bool, i32, i32)>,
        records: Vec<(u32, usize, Vec<u8>)>,
    }
    impl CheatSweepHost for Trace {
        fn append_players(&self, _: WorldView<'_>, _: &mut Payload, _sim_world: &ee_sim::World) {
            unreachable!("no players in the command trace")
        }
        fn recording_active(&self) -> bool {
            self.active
        }
        fn record(&mut self, tag: u32, bytes: &[u8]) {
            self.records.push((tag, self.calls.len(), bytes.to_vec()));
        }
        fn parse(&mut self, text: &str, _sim_world: &mut ee_sim::World) -> (i32, i32) {
            (if text == "atm" { 5 } else { 0 }, 0)
        }
        fn apply(&mut self, call: CheatCall, _sim_world: &mut ee_sim::World) {
            self.calls.push((self.enabled, call.code, call.player));
        }
        fn set_enabled(&mut self, enabled: bool, _sim_world: &mut ee_sim::World) -> bool {
            std::mem::replace(&mut self.enabled, enabled)
        }
        fn camera(&mut self, _world: &ee_sim::World) -> [f32; 3] {
            [0.0; 3]
        }
    }

    #[test]
    fn player_trace_skips_empty_upgrade_slots_and_preserves_level_order() {
        let mut world = ee_sim::World::new();
        let mut player = ee_sim::world::Player::new();
        let tree = world.tech_mut().new_tree();
        world.tech_mut().tree_fields_mut(tree).mCurrentEpoch = 4;
        player.objects.mTechnologies = Some(tree);
        let mut expected = Fnv::default();
        for level in [7, 2] {
            let mut upgrade = ee_sim::world::UnitClassUpgrade::new(None);
            upgrade.levels = [level; 16];
            player.objects.upgrades.extend([0, world.register_upgrade(upgrade).raw_u64()]);
            for _ in 0..16 {
                expected.i32(level);
            }
        }
        let mut payload = Payload::default();
        player_state(&world, &mut payload, &PlayerView::from_player(&player));
        let mut end = Payload::default();
        end.i32(4).u32(0).hash64(Fnv::default().0).hash64(expected.0);
        assert_eq!(&payload.0[24..], end.0);
    }

    #[test]
    fn the_lines() {
        let sim_world = &mut ee_sim::World::new();
        assert_eq!(CHEAT_LINES.iter().filter(|l| !l.apply).count(), 2);
        assert_eq!(CHEAT_LINES.iter().filter(|l| l.other >= 0).count(), 9);
        assert!(CHEAT_LINES.iter().all(|l| !l.text.contains('\0')));
        let mut inactive = Trace::default();
        capture_cheat_sweep(&mut inactive, None, sim_world);
        assert!(inactive.records.is_empty() && inactive.calls.is_empty());
    }

    #[test]
    fn parsed_line_precedes_both_players_and_effect_follows_them() {
        let sim_world = &mut ee_sim::World::new();
        let mut trace = Trace { active: true, enabled: true, ..Trace::default() };
        capture_cheat_sweep(&mut trace, None, sim_world);
        assert_eq!(trace.calls, [(true, 5, 0), (true, 5, 2), (false, 5, 0)]);
        assert!(trace.enabled);
        assert_eq!(trace.records.len(), CHEAT_LINES.len() + 2);
        let mut parsed = b"atm".to_vec();
        parsed.extend_from_slice(&[0; 4]);
        parsed.extend_from_slice(&5i32.to_le_bytes());
        parsed.extend_from_slice(&[0; 4]);
        assert_eq!(trace.records[0], (tag(b"CHET"), 0, parsed));
        let effect = |text: &str, count| {
            let mut bytes = text.as_bytes().to_vec();
            bytes.extend_from_slice(&[0; 16]); // four zero bytes and three camera floats
            (tag(b"CHEF"), count, bytes)
        };
        assert_eq!(trace.records[1], effect("atm", 2));
        assert_eq!(trace.records.last().unwrap(), &effect("(cheats off) atm", 3));
    }
}
