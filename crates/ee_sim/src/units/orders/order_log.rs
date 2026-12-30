//! The game log's human orders and selections (TEST ONLY: training data from playtests; ee/EEGameLog.h), moved
//! whole from EEPhysics.cpp (`EEPhysicsLogOrder`, `EEPhysicsLogSelection` and their helpers; the units' lane,
//! round 5). One "order" line per order message a human player's units run, as it executes in the lockstep (the
//! same in multiplayer and replays), and one "select" line when a human's selection changes. It reads the message's
//! record (its members by wire index, ee_netmsg records.rs) and the units through the world views; it changes
//! nothing. Names come from the player's own database. Only the completed line goes to the game.

use crate::ids::{ClassId, PlayerId, SavedUnitId, TechnologyId};
use crate::netmsg::batch::Framing;
use std::collections::BTreeMap;

use crate::message_ids::{GameMessageKind as Kind, MessageKind};
use crate::netmsg::records::record_member;
use crate::world::{PlayerView, UnitView};

/// The member reads the log makes: a record's bytes by wire index.
trait OrderRecord {
    fn bytes(&self, index: u32, size: usize) -> Option<&[u8]>;
    fn i32(&self, index: u32) -> i32 {
        self.bytes(index, 4).map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&self, index: u32) -> f32 {
        f32::from_bits(self.i32(index) as u32)
    }
    fn bool(&self, index: u32) -> bool {
        self.bytes(index, 1).is_some_and(|b| b[0] != 0)
    }
    /// a `GE2DPoint` member's x and y
    fn point(&self, index: u32) -> (f32, f32) {
        self.bytes(index, 8).map_or((0.0, 0.0), |b| {
            (f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]]))
        })
    }
}

/// An `EEMRecord`'s `mRecord` of message type `kind`.
struct Wire<'a> {
    kind: Kind,
    record: &'a [u8],
}

impl OrderRecord for Wire<'_> {
    fn bytes(&self, index: u32, size: usize) -> Option<&[u8]> {
        // (the C++'s Get verified the member's size)
        let field = record_member(self.kind, index).filter(|field| field.size == size)?;
        self.record.get(field.offset..field.offset + size)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Target {
    class: ClassId,
    owner: Option<PlayerId>,
    tile: (i64, i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GroupUnit {
    class: ClassId,
    id: SavedUnitId,
}

/// Read the player's own names and active group at the point the message executes.
trait OrderWorld {
    fn class_name(&self, class: Option<ClassId>) -> String;
    fn tech_name(&self, tech: TechnologyId) -> String;
    fn target(&self, id: SavedUnitId) -> Option<Target>;
    /// Training with no class still logs the missing class name.
    fn trained_unit_name(&self, tech: TechnologyId) -> Option<String>;
    /// Missing members keep their places in the count and the first 24 ids.
    fn group_units(&self) -> Vec<Option<GroupUnit>>;
}

fn at(line: &mut String, x: f32, y: f32) {
    line.push_str(&format!(" at={},{}", x as i64, y as i64));
}

fn target(line: &mut String, w: &dyn OrderWorld, id: i32) {
    let resolved = if id > 0 { w.target(SavedUnitId::new(id as u32)) } else { None };
    match resolved {
        Some(Target { class, owner, tile: (x, y) }) => {
            let name = w.class_name(Some(class));
            let player = owner.map_or(0, PlayerId::raw);
            line.push_str(&format!(" target={id}:{name}:p{player}@{x},{y}"));
        }
        None => line.push_str(&format!(" target={id}:-")),
    }
}

fn tech(line: &mut String, w: &dyn OrderWorld, tech: TechnologyId, verb: &mut &'static str) {
    if let Some(name) = w.trained_unit_name(tech) {
        if *verb == "research" {
            *verb = "train";
        }
        line.push_str(" class=");
        line.push_str(&name);
    } else {
        line.push_str(" tech=");
        line.push_str(&w.tech_name(tech));
    }
}

/// `EEPhysicsLogUnits`: " units=<n> classes=<name>:<count>,... ids=<id>,..." (the first 24 ids, then ",...").
fn units(w: &dyn OrderWorld) -> String {
    selection(w, &w.group_units())
}

fn selection(w: &dyn OrderWorld, all: &[Option<GroupUnit>]) -> String {
    let mut classes: BTreeMap<Vec<u8>, i64> = BTreeMap::new();
    let mut ids = String::new();
    for (i, u) in all.iter().enumerate() {
        let Some(GroupUnit { class, id }) = *u else { continue };
        *classes.entry(w.class_name(Some(class)).into_bytes()).or_insert(0) += 1;
        if i < 24 {
            if !ids.is_empty() {
                ids.push(',');
            }
            ids.push_str(&id.raw().to_string());
        } else if i == 24 {
            ids.push_str(",...");
        }
    }
    let mut list = String::new();
    for (name, count) in &classes {
        if !list.is_empty() {
            list.push(',');
        }
        list.push_str(&String::from_utf8_lossy(name));
        list.push_str(&format!(":{count}"));
    }
    let dash = |s: String| if s.is_empty() { "-".to_string() } else { s };
    format!(" units={} classes={} ids={}", all.len(), dash(list), dash(ids))
}

/// `EEPhysicsLogOrder`'s line for a message of type `kind` (None: not an order the log names).
fn order_line(kind: Kind, m: &dyn OrderRecord, w: &dyn OrderWorld, time: u32, player: PlayerId) -> Option<String> {
    let mut verb: &'static str;
    let mut rest = String::new();
    let mut group = true; // the order is for the player's active group
    match kind {
        Kind::PathTo => {
            verb = "move";
            at(&mut rest, m.f32(2), m.f32(3));
            if m.bool(4) {
                rest.push_str(" forced=1");
            }
            if m.bool(6) {
                rest.push_str(" queued=1");
            }
        }
        Kind::AttackUnit => {
            verb = if m.bool(3) { "convert" } else { "attack" };
            target(&mut rest, w, m.i32(1));
            if m.bool(2) {
                rest.push_str(" queued=1");
            }
        }
        Kind::GatherResource | Kind::SmartFarmers | Kind::RepairUnit => {
            verb = match kind {
                Kind::SmartFarmers => "farm",
                Kind::RepairUnit => "repair",
                _ => "gather",
            };
            target(&mut rest, w, m.i32(1));
            if m.bool(2) {
                rest.push_str(" queued=1");
            }
        }
        Kind::BuildUnit => {
            verb = "build";
            tech(&mut rest, w, TechnologyId::new(m.i32(2)), &mut verb);
            let (x, y) = m.point(1);
            at(&mut rest, x, y);
            if m.bool(3) {
                rest.push_str(" queued=1");
            }
        }
        Kind::HaltSelectedGroup | Kind::StopActiveGroup => verb = "stop",
        Kind::LoadGarrison => {
            verb = "garrison";
            target(&mut rest, w, m.i32(1));
            if m.i32(2) > 0 {
                rest.push_str(&format!(" unit={}", m.i32(2)));
            }
        }
        Kind::LoadTransport => {
            verb = "load";
            target(&mut rest, w, m.i32(1));
        }
        Kind::UnloadTransport => {
            verb = "unload";
            group = false;
            target(&mut rest, w, m.i32(1));
            at(&mut rest, m.i32(2) as f32, m.i32(3) as f32);
        }
        Kind::ImmediateCargoUnload => {
            verb = "unload";
            group = false;
            target(&mut rest, w, m.i32(1));
        }
        Kind::Patrol => verb = "patrol",
        Kind::AddPatrolPoint => {
            verb = "patrol_point";
            let (x, y) = m.point(1);
            at(&mut rest, x, y);
        }
        Kind::ChangeFormation => {
            verb = "formation";
            rest.push_str(&format!(" kind={}", m.i32(1)));
        }
        Kind::ResearchTechnology => {
            verb = "research";
            group = false;
            target(&mut rest, w, m.i32(1));
            tech(&mut rest, w, TechnologyId::new(m.i32(2)), &mut verb);
            if m.bool(3) {
                rest.push_str(" times=5");
            }
        }
        Kind::Explore => verb = "explore",
        Kind::AttackGround => {
            verb = "attack_ground";
            at(&mut rest, m.f32(1), m.f32(2));
        }
        Kind::HealUnit => {
            verb = "heal";
            target(&mut rest, w, m.i32(1));
        }
        Kind::SetRallyGoal => {
            verb = "rally";
            let (x, y) = m.point(1);
            at(&mut rest, x, y);
            if m.i32(2) > 0 {
                target(&mut rest, w, m.i32(2));
            }
        }
        Kind::ReturnToBase => verb = "return",
        Kind::DropoffResource => {
            verb = "dropoff";
            target(&mut rest, w, m.i32(1));
        }
        Kind::SetUnitBehavior => {
            verb = "stance";
            rest.push_str(&format!(" kind={}", m.i32(1)));
        }
        Kind::BuildWall => {
            verb = "wall";
            tech(&mut rest, w, TechnologyId::new(m.i32(3)), &mut verb);
            let (x, y) = m.point(1);
            at(&mut rest, x, y);
            let (x, y) = m.point(2);
            at(&mut rest, x, y);
        }
        Kind::BuildGate => {
            verb = "gate";
            tech(&mut rest, w, TechnologyId::new(m.i32(2)), &mut verb);
            let (x, y) = m.point(1);
            at(&mut rest, x, y);
        }
        Kind::Disband | Kind::KillUnit | Kind::SelfDestruct => verb = "delete",
        Kind::ImproveUnit => {
            verb = "improve";
            group = false;
            target(&mut rest, w, m.i32(1));
            // The same tower can receive different orders. Record the wire
            // index even for a kind with no name in EEImprovementKind.
            let index = m.i32(2);
            let stat = match index {
                0 => "area_effect",
                1 => "attack",
                2 => "arrow_armor",
                3 => "gun_armor",
                4 => "laser_armor",
                5 => "missile_armor",
                6 => "pierce_armor",
                7 => "shock_armor",
                8 => "flight_time_or_power",
                9 => "hit_points",
                10 => "leadership",
                11 => "range",
                12 => "repair",
                14 => "speed",
                15 => "transport",
                _ => "unknown",
            };
            rest.push_str(&format!(" improvement={index} stat={stat}"));
        }
        Kind::PackUnpack => verb = if m.bool(1) { "pack" } else { "unpack" },
        Kind::GoFanatic => verb = "fanatic",
        Kind::ReplantFarms => verb = "replant",
        Kind::CastCalamity => verb = "calamity",
        _ => return None,
    }
    let mut line = format!("EE-GAME {time} p{} order verb={verb}", player.raw());
    if group {
        line.push_str(&units(w));
    } else if verb == "train" {
        // The target identifies the production class. Training can visit
        // multiple selected producers, including compatible building types.
        let all = w.group_units();
        if all.len() > 1 {
            line.push_str(&selection(w, &all));
        }
    }
    line.push_str(&rest);
    line.push('\n');
    Some(line)
}

/// `EEPhysicsLogSelection`'s line, when player `id`'s selection changed since its last one.
/// Read the unit list before borrowing history, since class lookups may access the world.
fn select_line(last: &mut Vec<String>, id: PlayerId, units: &str, time: u32) -> Option<String> {
    if last.len() < PlayerId::MAX_SLOTS {
        last.resize_with(PlayerId::MAX_SLOTS, String::new);
    }
    let previous = &mut last[id.index()];
    if previous == units {
        return None;
    }
    units.clone_into(previous);
    Some(format!("EE-GAME {time} p{} select{units}\n", id.raw()))
}

// ------------------------------------------------------------------------------------------------ the game's world

struct Game<'t> {
    world: &'t crate::World,
    player: PlayerView<'t>,
}

/// The legacy order log kept the first 256 bytes, even for multibyte names.
fn log_name(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&bytes[..bytes.len().min(256)]).into_owned()
}

#[test]
fn log_names_observe_the_original_byte_limit() {
    assert_eq!(log_name(b"worker"), "worker");
    let long = format!("{}é", "x".repeat(255));
    assert_eq!(log_name(long.as_bytes()), format!("{}�", "x".repeat(255)));
}

impl OrderWorld for Game<'_> {
    fn class_name(&self, class: Option<ClassId>) -> String {
        log_name(&crate::ai::names_db::class_name(self.player.player().ai_session(), ClassId::to_record(class).into()))
    }
    fn tech_name(&self, tech: TechnologyId) -> String {
        log_name(&crate::ai::names_db::tech_name(self.player.player().ai_session(), tech.raw().into()))
    }
    fn target(&self, id: SavedUnitId) -> Option<Target> {
        let (key, _) = crate::world::unit::UnitKey::from(id).resolve(self.world)?;
        let unit = UnitView::from_world_id(self.world, key)?;
        Some(Target {
            class: unit.class_in(self.world)?.unit_type(),
            owner: unit.player_in(self.world).map(|player| player.player_id()),
            tile: unit.tile_or_far(),
        })
    }
    fn trained_unit_name(&self, tech: TechnologyId) -> Option<String> {
        let data = self.player.tech_tree_in(self.world)?.node(tech)?.data()?;
        data.makes_unit.then(|| self.class_name(data.unit_class))
    }
    fn group_units(&self) -> Vec<Option<GroupUnit>> {
        let Some(g) = self.player.active_group_id().and_then(|id| self.world.groups().get(id)) else {
            return Vec::new();
        };
        g.units
            .iter()
            .map(|&handle| {
                let u = UnitView::from_world_handle(self.world, handle)?;
                Some(GroupUnit { class: u.class_in(self.world)?.unit_type(), id: SavedUnitId::new(u.id()) })
            })
            .collect()
    }
}

/// The line for one order, or a selection still to be compared with the player's last one.
pub enum LogEntry {
    Order(String),
    Selection { player: PlayerId, units: String, time: u32 },
}

impl LogEntry {
    pub fn finish(self, world: &mut crate::World) -> Option<String> {
        match self {
            Self::Order(line) => Some(line),
            Self::Selection { player, units, time } => select_line(&mut world.logged_selections, player, &units, time),
        }
    }
}

/// Record a human order or selection in the game log. The originating network slot
/// picks the player. A selection reads the active group after the message executes.
pub fn order_log(
    world: &crate::World,
    player: PlayerView<'_>,
    kind: MessageKind,
    bytes: &[u8],
    time: u32,
    framing: Framing,
) -> Option<LogEntry> {
    if !player.player().is_human() {
        return None;
    }
    let w = Game { world, player };
    let id = player.player_id();
    match framing {
        Framing::Selection => Some(LogEntry::Selection { player: id, units: units(&w), time }),
        Framing::Command | Framing::Raw => {
            let MessageKind::Game(kind) = kind else { return None };
            order_line(kind, &Wire { kind, record: bytes }, &w, time, id).map(LogEntry::Order)
        }
    }
}

#[cfg(test)]
#[path = "order_log_tests.rs"]
mod tests;
