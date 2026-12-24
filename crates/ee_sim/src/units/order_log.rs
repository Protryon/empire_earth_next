//! The game log's human orders and selections (TEST ONLY: training data from playtests; ee/EEGameLog.h), moved
//! whole from EEPhysics.cpp (`EEPhysicsLogOrder`, `EEPhysicsLogSelection` and their helpers; the units' lane,
//! round 5). One "order" line per order message a human player's units run, as it executes in the lockstep (the
//! same in multiplayer and replays), and one "select" line when a human's selection changes. It reads the message's
//! record (its members by wire index, ee_netmsg records.rs) and the units through the world views; it changes
//! nothing. Names come from the player's own database. Only the completed line goes to the game.

use crate::ids::ClassId;
use crate::ids::TechnologyId;
use std::collections::BTreeMap;

use crate::message_ids::{GameMessageKind as Kind, MessageKind};
use crate::netmsg::records::record_member;
use crate::world::{PlayerView, UnitView};

/// The member reads the log makes: a record's bytes by wire index.
pub trait OrderRecord {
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
pub struct Wire<'a> {
    pub kind: Kind,
    pub record: &'a [u8],
}

impl OrderRecord for Wire<'_> {
    fn bytes(&self, index: u32, size: usize) -> Option<&[u8]> {
        // (the C++'s Get verified the member's size)
        let field = record_member(self.kind, index).filter(|field| field.size == size)?;
        self.record.get(field.offset..field.offset + size)
    }
}

/// What the log reads of the world.
pub trait OrderWorld {
    /// the class name of unit type `t` (`EECPNextClassName`)
    fn class_name(&mut self, t: i64) -> String;
    /// the technology's name (`EECPNextTechName`)
    fn tech_name(&mut self, tech: TechnologyId) -> String;
    /// unit `id`'s class type, owner id (0 none) and tile, when `gWorld.GetUnit(id)` has a unit with a class
    fn target(&mut self, id: i64) -> Option<(i64, u64, i64, i64)>;
    /// the player's technology `tech`: Some(its class) when it makes a unit
    fn makes_unit(&mut self, tech: TechnologyId) -> Option<i64>;
    /// the group's units: (class type, id) for each, None where the unit or its class is missing
    fn group_units(&mut self) -> Vec<Option<(i64, u64)>>;
}

fn at(line: &mut String, x: f32, y: f32) {
    line.push_str(&format!(" at={},{}", x as i64, y as i64));
}

fn target(line: &mut String, w: &mut dyn OrderWorld, id: i32) {
    let id = i64::from(id);
    let t = if id > 0 { w.target(id) } else { None };
    match t {
        Some((class, player, x, y)) => {
            let name = w.class_name(class);
            line.push_str(&format!(" target={id}:{name}:p{player}@{x},{y}"));
        }
        None => line.push_str(&format!(" target={id}:-")),
    }
}

fn tech(line: &mut String, w: &mut dyn OrderWorld, tech: TechnologyId, verb: &mut &'static str) {
    if let Some(class) = w.makes_unit(tech) {
        if *verb == "research" {
            *verb = "train";
        }
        line.push_str(" class=");
        line.push_str(&w.class_name(class));
    } else {
        line.push_str(" tech=");
        line.push_str(&w.tech_name(tech));
    }
}

/// `EEPhysicsLogUnits`: " units=<n> classes=<name>:<count>,... ids=<id>,..." (the first 24 ids, then ",...").
pub fn units(w: &mut dyn OrderWorld) -> String {
    let all = w.group_units();
    let mut classes: BTreeMap<Vec<u8>, i64> = BTreeMap::new();
    let mut ids = String::new();
    for (i, u) in all.iter().enumerate() {
        let Some((class, id)) = *u else { continue };
        *classes.entry(w.class_name(class).into_bytes()).or_insert(0) += 1;
        if i < 24 {
            if !ids.is_empty() {
                ids.push(',');
            }
            ids.push_str(&id.to_string());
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
pub fn order_line(kind: Kind, m: &dyn OrderRecord, w: &mut dyn OrderWorld, time: u64, player: u64) -> Option<String> {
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
        Kind::GatherResource => {
            verb = "gather";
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
        }
        Kind::RepairUnit => {
            verb = "repair";
            target(&mut rest, w, m.i32(1));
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
    let mut line = format!("EE-GAME {time} p{player} order verb={verb}");
    if group {
        line.push_str(&units(w));
    }
    line.push_str(&rest);
    line.push('\n');
    Some(line)
}

/// `EEPhysicsLogSelection`'s line, when player `id`'s selection changed since its last one.
/// Read the unit list before borrowing history, since class lookups may access the world.
fn select_line(last: &mut Vec<String>, id: u64, units: &str, time: u64) -> Option<String> {
    if id >= 64 {
        return None;
    }
    if last.len() < 64 {
        last.resize(64, String::new());
    }
    if last[id as usize] == units {
        return None;
    }
    units.clone_into(&mut last[id as usize]);
    Some(format!("EE-GAME {time} p{id} select{units}\n"))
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
    fn class_name(&mut self, t: i64) -> String {
        log_name(&crate::ai::names_db::class_name(self.player.player().ai_session(), t))
    }
    fn tech_name(&mut self, tech: TechnologyId) -> String {
        log_name(&crate::ai::names_db::tech_name(self.player.player().ai_session(), tech.raw().into()))
    }
    fn target(&mut self, id: i64) -> Option<(i64, u64, i64, i64)> {
        let (key, _) =
            crate::world::unit::UnitKey::from(crate::ids::SavedUnitId::new(id as u32)).resolve(self.world)?;
        let u = UnitView::from_world_id(self.world, key)?;
        let c = u.class_in(self.world)?;
        let (x, y) = u.tile_or_far();
        Some((c.unit_type().raw() as i64, u.player_in(self.world).map_or(0, |p| u64::from(p.id())), x, y))
    }
    fn makes_unit(&mut self, tech: TechnologyId) -> Option<i64> {
        let data = self.player.tech_tree_in(self.world)?.node(tech)?.data()?;
        data.makes_unit.then_some(ClassId::to_record(data.unit_class).into())
    }
    fn group_units(&mut self) -> Vec<Option<(i64, u64)>> {
        let Some(g) = self.player.active_group_id().and_then(|id| self.world.groups().get(id)) else {
            return Vec::new();
        };
        g.units
            .iter()
            .map(|&handle| {
                let u = UnitView::from_world_handle(self.world, handle)?;
                Some((u.class_in(self.world)?.unit_type().raw() as i64, u64::from(u.id())))
            })
            .collect()
    }
}

/// The line for one order, or a selection still to be compared with the player's last one.
pub enum LogEntry {
    Order(String),
    Selection { player: u64, units: String, time: u64 },
}

impl LogEntry {
    pub fn finish(self, world: &mut crate::World) -> Option<String> {
        match self {
            Self::Order(line) => Some(line),
            Self::Selection { player, units, time } => select_line(&mut world.logged_selections, player, &units, time),
        }
    }
}

/// `EEPhysicsLogOrder` (`select` 0) and `EEPhysicsLogSelection` (1), while a game log is open (the C++ asks): the line
/// for a human `player`'s message of type `kind` (its `EEMRecord::mRecord` bytes, or empty for a message that is not a record) at game time `time`;
/// The physics frame supplies the player selected by the message's originating
/// slot. Resolve its group at the point of logging (after a selection executes).
pub fn order_log(
    world: &crate::World,
    player: PlayerView<'_>,
    kind: MessageKind,
    bytes: &[u8],
    time: u32,
    select: u8,
) -> Option<LogEntry> {
    if !player.player().is_human() {
        return None;
    }
    let mut w = Game { world, player };
    let id = u64::from(player.id());
    if select != 0 {
        Some(LogEntry::Selection { player: id, units: units(&mut w), time: u64::from(time) })
    } else {
        let MessageKind::Game(kind) = kind else { return None };
        order_line(kind, &Wire { kind, record: bytes }, &mut w, u64::from(time), id).map(LogEntry::Order)
    }
}

#[cfg(test)]
#[path = "order_log_tests.rs"]
mod tests;
