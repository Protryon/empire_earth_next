//! Session-owned game log output. The game chooses the file and when to sample.
//! Simulation callbacks only add counters or write a complete line. Counter updates
//! can run while the World is borrowed and must never take the writer lock.

use std::fs::File;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard};

pub const MAX_PLAYERS: usize = 64;

#[derive(Debug, Default)]
struct Counters {
    income: [AtomicI64; 7],
    lost: [AtomicI64; 3],
    lost_by: [AtomicI64; 3],
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub income: [i64; 7],
    pub lost: [i64; 3],
    pub lost_by: [i64; 3],
}

impl Counters {
    fn take(&self) -> Sample {
        let take = |v: &AtomicI64| v.swap(0, Ordering::SeqCst);
        Sample {
            income: self.income.each_ref().map(take),
            lost: self.lost.each_ref().map(take),
            lost_by: self.lost_by.each_ref().map(take),
        }
    }
}

/// The current game's sample schedule and header state, guarded with the file.
#[derive(Debug)]
pub struct LogState {
    file: Option<File>,
    pub last_time: u64,
    pub started: bool,
    pub ended: bool,
    pub next_sample: u64,
    pub epoch: [i64; MAX_PLAYERS],
    pub civ: Vec<String>,
}

impl Default for LogState {
    fn default() -> Self {
        Self {
            file: None,
            last_time: 0,
            started: false,
            ended: false,
            next_sample: 0,
            epoch: [-1; MAX_PLAYERS],
            civ: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct GameLog {
    pub(crate) last_selection: Mutex<Vec<String>>,
    sim_stderr: std::sync::OnceLock<std::io::Stderr>,
    state: Mutex<LogState>,
    open: AtomicBool,
    totals: [Counters; MAX_PLAYERS],
}

impl Default for GameLog {
    fn default() -> Self {
        Self {
            last_selection: Mutex::default(),
            sim_stderr: std::sync::OnceLock::new(),
            state: Mutex::default(),
            open: AtomicBool::new(false),
            totals: std::array::from_fn(|_| Counters::default()),
        }
    }
}

impl GameLog {
    /// The simulator mirrors AI diagnostics even when the regular game log is closed.
    /// Attach the stream before loading the AI catalog or starting the physics loop.
    pub fn attach_sim_stderr(&self, stream: std::io::Stderr) {
        self.sim_stderr.set(stream).expect("simulator stderr already attached");
    }

    pub(crate) fn sim_stderr(&self) -> Option<&std::io::Stderr> {
        self.sim_stderr.get()
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    /// A header, a physics tick's samples, or a single line must stay together.
    pub fn writer(&self) -> Writer<'_> {
        Writer { log: self, state: self.state.lock().unwrap_or_else(|e| e.into_inner()) }
    }

    pub fn line(&self, bytes: &[u8]) {
        if self.is_open() {
            self.writer().write(&String::from_utf8_lossy(bytes));
        }
    }

    pub(crate) fn income(&self, player: &crate::world::Player, resource: i32, amount: i32) {
        if amount > 0 && self.is_open() {
            if let Some(value) =
                self.totals.get(player.raw_id() as usize).and_then(|row| row.income.get(resource as usize))
            {
                value.fetch_add(i64::from(amount), Ordering::SeqCst);
            }
        }
    }

    /// Resolve the unit and attacker before removal. Neither handle survives the read.
    pub(crate) fn unit_lost(&self, world: &crate::World, owner: u64, unit: u64) {
        if !self.is_open() || owner == 0 || unit == 0 {
            return;
        }
        let Some(player) = world.player_by_handle(owner) else { return };
        let id = player.raw_id() as usize;
        if id == 0 {
            return;
        }
        let Some(totals) = self.totals.get(id) else { return };
        let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return };
        let Some(class) = u.class_in(world) else { return };
        let kind = Kind { category: class.category(), land_building: class.land_building() };
        if !kind.counted() {
            return;
        }
        let Some(cx) = u.complex_unit_in(world) else { return };
        let attacker = cx
            .complex_fields()
            .mLastAttacker
            .and_then(|a| world.units().get(a))
            .and_then(|a| a.rts.mPlayer)
            .and_then(|p| world.player(p));
        let by = match attacker {
            Some(p) if p.raw_id() != 0 => usize::from(!p.is_human()),
            _ => 2,
        };
        let lost = if kind.citizen() {
            0
        } else if kind.building() {
            2
        } else {
            1
        };
        totals.lost[lost].fetch_add(1, Ordering::SeqCst);
        totals.lost_by[by].fetch_add(1, Ordering::SeqCst);
    }
}

pub struct Writer<'a> {
    log: &'a GameLog,
    pub state: MutexGuard<'a, LogState>,
}

impl Writer<'_> {
    pub fn open(&mut self, file: File) {
        self.state.file = Some(file);
        self.state.ended = false;
        self.state.epoch = [-1; MAX_PLAYERS];
        self.state.next_sample = 0;
        self.log.open.store(true, Ordering::SeqCst);
        for totals in &self.log.totals {
            totals.take();
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.file.is_some()
    }

    pub fn close(&mut self) {
        self.state.file = None;
        self.log.open.store(false, Ordering::SeqCst);
    }

    pub fn write(&mut self, text: &str) {
        if let Some(file) = self.state.file.as_mut() {
            let _ = file.write_all(text_mode(text).as_bytes());
            let _ = file.flush();
        }
    }

    pub fn take(&self, player: usize) -> Sample {
        self.log.totals[player].take()
    }
}

/// A line as the C library's text mode writes it (CR LF on Windows).
pub fn text_mode(text: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(windows) {
        text.replace('\n', "\r\n").into()
    } else {
        text.into()
    }
}

// ee/EEUnitClassIDs.h
const EE_GAME_LOG_CATEGORY_AMBIENT: u64 = 0;
pub const EE_GAME_LOG_CATEGORY_RESOURCE: u64 = 1;
const EE_GAME_LOG_CATEGORY_PROJECTILE: u64 = 9;
pub const EE_GAME_LOG_CATEGORY_LAND_CITIZEN: u64 = 6;
pub const EE_GAME_LOG_CATEGORY_NAVAL_CITIZEN: u64 = 0x16;
const EE_GAME_LOG_BUILDINGS: [u64; 6] = [0x15, 0x18, 0x19, 0x1d, 0x1e, 0x20];
/// The unit kinds the samples count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kind {
    pub category: u64,
    pub land_building: bool,
}

impl Kind {
    pub fn of(u: &crate::world::UnitView) -> Option<Kind> {
        u.class().map(|c| Kind { category: c.category(), land_building: c.land_building() })
    }
    pub fn building(self) -> bool {
        self.land_building || EE_GAME_LOG_BUILDINGS.contains(&self.category)
    }
    pub fn citizen(self) -> bool {
        matches!(self.category, EE_GAME_LOG_CATEGORY_LAND_CITIZEN | EE_GAME_LOG_CATEGORY_NAVAL_CITIZEN)
    }
    /// a unit of the player's (not an AI path point, a resource or a shot)
    pub fn counted(self) -> bool {
        !matches!(
            self.category,
            EE_GAME_LOG_CATEGORY_AMBIENT | EE_GAME_LOG_CATEGORY_RESOURCE | EE_GAME_LOG_CATEGORY_PROJECTILE
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{player::Player, Unit, UnitClass};

    #[test]
    fn only_the_drivers_session_mirrors_ai_diagnostics() {
        let mut simulator = crate::World::new();
        let game = crate::World::new();
        assert!(simulator.ai_session.shared.log.sim_stderr().is_none());
        simulator.shared.log.attach_sim_stderr(std::io::stderr());
        simulator.clear();
        assert!(simulator.ai_session.shared.log.sim_stderr().is_some());
        assert!(!simulator.shared.log.is_open());
        assert!(game.ai_session.shared.log.sim_stderr().is_none());
    }

    #[test]
    fn session_orders_lines_and_drains_income_only_once() {
        let world = crate::World::new();
        let log = &world.shared.log;
        let mut one = Player::new();
        one.rts.mPlayerID = 1;
        let mut two = Player::new();
        two.rts.mPlayerID = 2;
        let ai = &world.ai_session.shared.log;
        assert!(std::sync::Arc::ptr_eq(log, ai));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("ee-log-{}-{now}.txt", std::process::id()));
        let file = File::create_new(&path).unwrap();
        {
            let mut writer = log.writer();
            writer.open(file);
            assert!(!crate::World::new().shared.log.is_open());
            writer.write("start\n");
            ai.income(&one, 2, 8);
            ai.income(&one, 2, -4);
            ai.income(&one, -1, 5);
            ai.income(&two, 6, 1);
            assert_eq!(writer.take(1).income, [0, 0, 8, 0, 0, 0, 0]);
            assert_eq!(writer.take(1), Sample::default());
            assert_eq!(writer.take(2).income[6], 1);
        }
        ai.line(b"AI\n");
        {
            let mut writer = log.writer();
            writer.write("end\n");
            writer.close();
        }
        ai.line(b"ignored\n");
        let output = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(output, text_mode("start\nAI\nend\n"));
    }

    #[test]
    fn loss_resolves_attacker_in_supplying_world_before_removal() {
        let mut w = crate::World::new();
        let mut owner = Box::new(Player::new());
        owner.rts.mPlayerID = 1;
        let handle = owner.as_handle();
        w.set_player(PlayerId::new(1).unwrap(), owner);
        let mut killer = Box::new(Player::new_computer());
        killer.rts.mPlayerID = 2;
        let k = PlayerId::new(2).unwrap();
        w.set_player(k, killer);
        let mut enemy = Box::new(Unit::new(true));
        enemy.rts.mPlayer = Some(k);
        let (attacker, _) = w.units_mut().insert(enemy, false);
        let mut class = UnitClass::new();
        class.fields.mCategory = 6;
        w.unit_classes_mut().insert(ClassId::new(0), class);
        let mut victim = Box::new(Unit::new(true));
        victim.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        victim.unit.mUnitClass = Some(ClassId::new(0));
        victim.complex.mLastAttacker = Some(attacker);
        let (id, unit) = w.units_mut().insert(victim, false);
        w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        w.shared.log.open.store(true, Ordering::SeqCst);
        w.shared.log.unit_lost(&w, handle, unit);
        w.units_mut().get_mut(id).unwrap().complex.mLastAttacker = None;
        w.shared.log.unit_lost(&w, handle, unit);
        let writer = w.shared.log.writer();
        let sample = writer.take(1);
        assert_eq!(sample.lost, [2, 0, 0]);
        assert_eq!(sample.lost_by, [0, 1, 1]);
        assert_eq!(writer.take(1), Sample::default());
    }
}
