//! The session's side of the game log. The simulation adds counters and sends whole
//! lines to the game's queue. The game opens the file, writes it and decides when to
//! sample, so neither a counter nor a line can wait for the file.

use crate::game_ids::ResourceType;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::message_ids::MessageKind;
use crate::unit_ids::EEUnitCategory;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{mpsc, OnceLock};

/// What the game's writer receives, in the order the session produced it.
#[derive(Debug)]
pub enum LogRecord {
    /// The lines from here on go to this file.
    Open(std::fs::File),
    Line(String),
    Close,
    /// Answer once every earlier record is in the file.
    Sync(mpsc::Sender<()>),
}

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

/// The current game's sample schedule and header state. It belongs to the World, whose
/// ticks are the only thing that advances it.
#[derive(Debug)]
pub struct Schedule {
    pub last_time: u64,
    pub started: bool,
    pub ended: bool,
    pub next_sample: u64,
    pub epoch: [i64; MAX_PLAYERS],
    /// Two custom civilizations can share a name with different purchases.
    pub civ: Vec<(String, Vec<crate::ids::CivUpgrade>)>,
}

impl Default for Schedule {
    fn default() -> Self {
        Self { last_time: 0, started: false, ended: false, next_sample: 0, epoch: [-1; MAX_PLAYERS], civ: Vec::new() }
    }
}

impl Schedule {
    /// A new file: its header and samples start again.
    pub fn restart(&mut self) {
        self.ended = false;
        self.epoch = [-1; MAX_PLAYERS];
        self.next_sample = 0;
    }
}

/// Diagnostics are independent of the sample schedule. Emit every part
/// of a message together, including any prefix, even with the game log closed.
pub(crate) enum Diagnostics {
    Stderr(std::io::Stderr),
    #[cfg(test)]
    Memory(std::sync::Arc<std::sync::Mutex<Vec<u8>>>),
}

impl Diagnostics {
    pub(crate) fn write(&self, parts: &[&[u8]]) {
        fn emit(mut stream: impl Write, parts: &[&[u8]]) {
            for part in parts {
                let _ = stream.write_all(part);
            }
            let _ = stream.flush();
        }
        match self {
            Self::Stderr(stream) => emit(stream.lock(), parts),
            #[cfg(test)]
            Self::Memory(bytes) => emit(&mut *bytes.lock().unwrap(), parts),
        }
    }
}

pub struct GameLog {
    diagnostics: OnceLock<Diagnostics>,
    records: OnceLock<mpsc::Sender<LogRecord>>,
    open: AtomicBool,
    /// The last tick's game time, for a line from a thread that has no World.
    time: AtomicU64,
    /// The message types that already have their line.
    refused: [AtomicBool; 256],
    totals: [Counters; MAX_PLAYERS],
}

impl std::fmt::Debug for GameLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GameLog")
            .field("open", &self.is_open())
            .field("diagnostics", &self.diagnostics().is_some())
            .finish_non_exhaustive()
    }
}

impl Default for GameLog {
    fn default() -> Self {
        Self {
            diagnostics: OnceLock::new(),
            records: OnceLock::new(),
            open: AtomicBool::new(false),
            time: AtomicU64::new(0),
            refused: std::array::from_fn(|_| AtomicBool::new(false)),
            totals: std::array::from_fn(|_| Counters::default()),
        }
    }
}

impl GameLog {
    /// The simulator mirrors AI diagnostics even when the regular game log is closed.
    /// Attach the stream before loading the AI catalog or starting the physics loop.
    pub fn attach_diagnostics(&self, stream: std::io::Stderr) {
        assert!(self.diagnostics.set(Diagnostics::Stderr(stream)).is_ok(), "simulator diagnostics already attached");
    }

    pub(crate) fn diagnostics(&self) -> Option<&Diagnostics> {
        self.diagnostics.get()
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    /// The queue's other end, for the one writer the game starts. None once taken.
    pub fn connect(&self) -> Option<mpsc::Receiver<LogRecord>> {
        let (send, receive) = mpsc::channel();
        self.records.set(send).ok().map(|()| receive)
    }

    fn send(&self, record: LogRecord) {
        if let Some(records) = self.records.get() {
            // The writer only goes away with the process or this session.
            let _ = records.send(record);
        }
    }

    pub fn open(&self, file: std::fs::File) {
        self.send(LogRecord::Open(file));
        self.start();
    }

    /// Count from zero and accept lines.
    pub(crate) fn start(&self) {
        self.open.store(true, Ordering::SeqCst);
        for totals in &self.totals {
            totals.take();
        }
        for refused in &self.refused {
            refused.store(false, Ordering::SeqCst);
        }
    }

    /// The game time of the tick that is being logged.
    pub fn set_time(&self, time: u64) {
        self.time.store(time, Ordering::SeqCst);
    }

    /// The connection `slot` sent a message that the host does not take, or an order for what another player has. A game
    /// has one line for each type: a player who sends many of them must not fill the file.
    pub fn refused(&self, slot: u8, kind: MessageKind) {
        if self.is_open() && !self.refused[usize::from(kind.byte())].swap(true, Ordering::SeqCst) {
            let time = self.time.load(Ordering::SeqCst);
            self.write(format!("EE-GAME {time} p0 refused type={:#04x} slot={slot}\n", kind.byte()));
        }
    }

    pub fn close(&self) {
        self.open.store(false, Ordering::SeqCst);
        self.send(LogRecord::Close);
    }

    /// Whole lines. A header or a tick's samples go in one call, so that no other
    /// thread's line can come between them.
    pub fn write(&self, lines: String) {
        if self.is_open() && !lines.is_empty() {
            self.send(LogRecord::Line(lines));
        }
    }

    pub fn line(&self, bytes: &[u8]) {
        if self.is_open() {
            self.write(String::from_utf8_lossy(bytes).into_owned());
        }
    }

    /// Wait until the file has everything sent so far, before the process ends or a
    /// reader opens the file. The simulation never calls this.
    pub fn sync(&self) {
        let (done, written) = mpsc::channel();
        self.send(LogRecord::Sync(done));
        let _ = written.recv_timeout(std::time::Duration::from_secs(5));
    }

    /// A player's counts since the last call.
    pub fn take(&self, player: usize) -> Sample {
        self.totals[player].take()
    }

    pub(crate) fn income(&self, player: &crate::world::Player, resource: ResourceType, amount: i32) {
        if amount > 0 && self.is_open() {
            if let Some(value) =
                self.totals.get(player.player_id().index()).and_then(|row| row.income.get(resource.index()))
            {
                value.fetch_add(i64::from(amount), Ordering::SeqCst);
            }
        }
    }

    /// Resolve the unit and attacker before removal. Neither handle survives the read.
    pub(crate) fn unit_lost(&self, world: &crate::World, owner: Option<PlayerHandle>, unit: UnitHandle) {
        if !self.is_open() {
            return;
        }
        let Some(player) = world.player_by_handle(owner) else { return };
        let id = player.player_id().index();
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
            .last_attacker
            .and_then(|a| world.units().get(a))
            .and_then(|a| a.rts.player)
            .and_then(|p| world.player(p));
        let by = match attacker {
            Some(p) if p.player_id() != crate::ids::PlayerId::GAIA => usize::from(!p.is_human()),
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

// ee/EEUnitClassIDs.h
const EE_GAME_LOG_BUILDINGS: [EEUnitCategory; 6] = [
    EEUnitCategory::kUnitCategoryNavalBuilding,
    EEUnitCategory::kUnitCategoryMiningBuilding,
    EEUnitCategory::kUnitCategoryGate,
    EEUnitCategory::kUnitCategoryFortress,
    EEUnitCategory::kUnitCategoryBuildingPriest,
    EEUnitCategory::kUnitCategorySpaceBuilding,
];
/// The unit kinds the samples count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kind {
    pub category: EEUnitCategory,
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
        matches!(self.category, EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
    }
    /// a unit of the player's (not an AI path point, a resource or a shot)
    pub fn counted(self) -> bool {
        !matches!(
            self.category,
            EEUnitCategory::kUnitCategoryAmbient
                | EEUnitCategory::kUnitCategoryResource
                | EEUnitCategory::kUnitCategoryProjectile
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{player::Player, Unit, UnitClass};

    #[derive(Clone, Default)]
    struct Memory(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    fn received(records: &mpsc::Receiver<LogRecord>) -> String {
        records.try_iter().map(|r| if let LogRecord::Line(text) = r { text } else { "|".into() }).collect()
    }

    #[test]
    fn only_the_drivers_session_mirrors_ai_diagnostics() {
        let mut simulator = crate::World::new();
        let game = crate::World::new();
        let output = Memory::default();
        assert!(simulator.ai_session.log.diagnostics().is_none());
        assert!(simulator.shared.log.diagnostics.set(Diagnostics::Memory(output.0.clone())).is_ok());
        simulator.clear();
        assert!(!simulator.shared.log.is_open());
        crate::ai::manifest::write_engine_log(&simulator.ai_session.log, b"one\xff\0two", |_| {});
        crate::ai::manifest::write_engine_log(&game.ai_session.log, b"other", |_| {});
        assert_eq!(output.0.lock().unwrap().as_slice(), b"SIM EE-AI engine one\xff\n");
    }

    #[test]
    fn a_closed_game_log_keeps_the_raw_diagnostic_stream() {
        let log = GameLog::default();
        let mirror = Memory::default();
        let records = log.connect().unwrap();
        assert!(log.connect().is_none());
        assert!(log.diagnostics.set(Diagnostics::Memory(mirror.0.clone())).is_ok());
        log.start();
        crate::ai::manifest::write_engine_log(&log, b"first\xff", |_| {});
        log.close();
        crate::ai::manifest::write_engine_log(&log, b"second", |_| {});
        assert_eq!(received(&records), "EE-AI engine first\u{fffd}\n|");
        assert_eq!(mirror.0.lock().unwrap().as_slice(), b"SIM EE-AI engine first\xff\nSIM EE-AI engine second\n");
    }

    #[test]
    fn a_game_has_one_line_for_each_refused_type() {
        use crate::message_ids::{EngineMessageKind, GameMessageKind};
        let load = GameMessageKind::LoadOrSaveGame.into();
        let add = EngineMessageKind::AddPlayer.into();
        let log = GameLog::default();
        let records = log.connect().unwrap();
        log.refused(1, load);
        log.start();
        log.set_time(4500);
        for slot in [1, 1, 2] {
            log.refused(slot, load);
            log.refused(slot, add);
        }
        let game = "EE-GAME 4500 p0 refused type=0x64 slot=1\nEE-GAME 4500 p0 refused type=0x20 slot=1\n";
        log.start();
        log.refused(2, load);
        log.close();
        assert_eq!(received(&records), format!("{game}EE-GAME 4500 p0 refused type=0x64 slot=2\n|"));
    }

    #[test]
    fn session_orders_lines_and_drains_income_only_once() {
        let world = crate::World::new();
        let log = &world.shared.log;
        let mut one = Player::new();
        one.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        let mut two = Player::new();
        two.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        let ai = &world.ai_session.log;
        assert!(std::sync::Arc::ptr_eq(log, ai));
        let records = log.connect().unwrap();
        ai.line(b"ignored\n");
        log.start();
        assert!(!crate::World::new().shared.log.is_open());
        log.write("start\n".into());
        ai.income(&one, ResourceType::FOOD, 8);
        ai.income(&one, ResourceType::FOOD, -4);
        ai.income(&one, ResourceType::new(-1), 5);
        ai.income(&two, ResourceType::IRON, 1);
        assert_eq!(log.take(1).income, [0, 0, 8, 0, 0, 0, 0]);
        assert_eq!(log.take(1), Sample::default());
        assert_eq!(log.take(2).income[6], 1);
        ai.line(b"AI\n");
        log.write("end\n".into());
        log.close();
        ai.line(b"ignored\n");
        assert_eq!(received(&records), "start\nAI\nend\n|");
    }

    #[test]
    fn loss_resolves_attacker_in_supplying_world_before_removal() {
        let mut w = crate::World::new();
        let mut owner = Box::new(Player::new());
        owner.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
        let handle = w.name_player(&mut owner);
        w.set_player(PlayerId::new(1).unwrap(), owner);
        let mut killer = Box::new(Player::new_computer());
        killer.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        let k = PlayerId::new(2).unwrap();
        w.set_player(k, killer);
        let mut enemy = Box::new(Unit::new(true));
        enemy.rts.player = Some(k);
        let (attacker, _) = w.units_mut().insert(enemy, false);
        let mut class = UnitClass::new();
        class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
        w.unit_classes_mut().insert(ClassId::new(0), class);
        let mut victim = Box::new(Unit::new(true));
        victim.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        victim.unit.unit_class = Some(ClassId::new(0));
        victim.complex.last_attacker = Some(attacker);
        let (id, unit) = w.units_mut().insert(victim, false);
        w.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        w.shared.log.open.store(true, Ordering::SeqCst);
        w.shared.log.unit_lost(&w, Some(handle), unit);
        w.units_mut().get_mut(id).unwrap().complex.last_attacker = None;
        w.shared.log.unit_lost(&w, Some(handle), unit);
        let writer = &w.shared.log;
        let sample = writer.take(1);
        assert_eq!(sample.lost, [2, 0, 0]);
        assert_eq!(sample.lost_by, [0, 1, 1]);
        assert_eq!(writer.take(1), Sample::default());
    }
}
