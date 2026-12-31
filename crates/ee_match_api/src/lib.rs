//! Owned messages crossing the simulation worker boundary. All live identities
//! stay in Rust. Only the game's saved unit IDs are used to address orders.
use serde::{Deserialize, Serialize};

pub mod catalog;
pub mod duel;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub ticks: u8,
    pub orders: Vec<Order>,
    /// In a network game there is one order list per human, in relay peer order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players: Option<Vec<Vec<Order>>>,
    pub map: bool,
    pub draw: bool,
    pub save: bool,
    /// Local Iced form queries are independent of lockstep turns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Order {
    pub kind: String,
    pub units: Vec<u32>,
    pub target: Option<u32>,
    pub at: [f32; 2],
    pub end: Option<[f32; 2]>,
    pub value: u32,
    pub tech: u32,
    pub queued: bool,
    pub control: bool,
    /// Parsed by the installed language table. Only local games may submit this order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cheat: Option<[i32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub civilization: Option<Civilization>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diplomacy: Option<Diplomacy>,
}

/// Only a proposal. The game resolves the author from the turn's seat.
/// A refund can release only resources that the form previously set aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Diplomacy {
    Reserve { resource: u8, amount: u32, refund: bool },
    Tribute { to: u8, amounts: [u32; 5] },
    Stance { to: u8, hostile: bool },
    Chat { to: u8, selected: bool },
    Computer { to: u8, engine: u32, difficulty: u8 },
}

impl Diplomacy {
    pub fn bounded(self) -> bool {
        let valid = |p: u8| (1..=16).contains(&p);
        match self {
            Self::Reserve { resource, amount, .. } => resource < 5 && (1..=2_000_000).contains(&amount),
            Self::Tribute { to, amounts } => {
                valid(to) && amounts.iter().any(|&v| v != 0) && amounts.iter().all(|&v| v <= 99_999)
            }
            Self::Stance { to, .. } | Self::Chat { to, .. } | Self::Computer { to, .. } => valid(to),
        }
    }
}

/// An untrusted selection. Only the simulation supplies the purchasing
/// player, localized name, price and permissions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Civilization {
    pub name: String,
    pub upgrades: Vec<u32>,
}

impl Civilization {
    pub fn bounded(&self) -> bool {
        self.name.len() <= 256 && !self.name.chars().any(char::is_control) && self.upgrades.len() <= 512
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Terrain {
    pub side: u32,
    pub height: Vec<f32>,
    /// Surface index per playable tile, -1 outside the map.
    pub ground: Vec<i32>,
    pub surfaces: Vec<Surface>,
    pub textures: Vec<String>,
    /// Per texture, whether the desktop surface ignores file alpha. The
    /// terrain's vertex masks still control layer blending and visibility.
    #[serde(default)]
    pub opaque: Vec<bool>,
    pub colors: Vec<[f32; 3]>,
    pub tint: Vec<u8>,
    pub water: Vec<u16>,
    pub period: u32,
}

/// Shared by tiles with the same material layers, edge and water phase.
/// Corner order is (+1,+1), (0,+1), (0,0), (+1,0) as in the desktop mesh.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Surface {
    /// Texture and opaque-corner mask in material order. Empty slots have mask zero.
    pub layers: [(u16, u8); 4],
    /// Three or six corner indices. A repeated last index pads a single triangle.
    pub corners: [u8; 6],
    pub water_mask: u8,
    pub phase: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Seat {
    pub id: u8,
    pub slot: u8,
    pub human: bool,
    pub enemy: bool,
    #[serde(default)]
    pub ally: bool,
    #[serde(default)]
    pub chat_channels: [bool; 4],
    pub resources: [i32; 5],
    pub population: [i32; 2],
    pub result: u32,
    pub epoch: u32,
    pub color: [f32; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Passenger {
    pub actor: Actor,
    pub carrier: u32,
    pub parked: bool,
    pub ready: bool,
}

/// World-space mark positions and dimensions from this unit's graphic and class.
/// Sent only to the local renderer, independently of the command journal.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnitMarks {
    pub bar: [f32; 3],
    pub size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cargo_health: Vec<f32>,
    pub air: bool,
    pub object: bool,
}

/// The graphic's ground texture, its size and the unit class's base scale.
/// Static objects use the square at its given size, without a heading or height fade.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shadow {
    pub texture: String,
    pub size: f32,
    pub class_scale: Option<f32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Actor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<UnitMarks>,
    pub id: u32,
    pub owner: u8,
    pub class: u16,
    pub pos: [f32; 3],
    pub mesh: String,
    pub texture: String,
    pub yaw: f32,
    pub scale: f32,
    pub frame: u32,
    pub action: u32,
    pub hp: [i32; 2],
    pub resource: i32,
    pub amount: i32,
    pub built: bool,
    pub commandable: bool,
    pub behavior: Option<u8>,
    pub garrisoned: i32,
    pub cargo: usize,
    pub locked: bool,
    #[serde(default)]
    pub power: i32,
    pub production: i32,
    pub queue: Vec<u32>,
    pub current: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Choice {
    pub producer: u16,
    pub tech: u32,
    pub product: u16,
    pub price: [i32; 5],
    pub duration: i32,
    pub kind: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell: Option<Spell>,
    pub place: bool,
    pub wall: bool,
    pub gate: bool,
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<[i32; 2]>,
    #[serde(default)]
    pub counts: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Spell {
    pub cost: i32,
    pub global: bool,
    pub unit: bool,
    pub range: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Upgrade {
    pub kind: u32,
    pub level: i32,
    pub pending: usize,
    pub running: bool,
    pub affordable: bool,
    pub maxed: bool,
    pub cost: [i32; 5],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Quote {
    pub button: u32,
    pub gold: i32,
    pub affordable: bool,
}

/// Command capabilities from the actual installed classes. Shared by all
/// visible actors of each class so a large selection adds no repeated flags.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Abilities {
    #[serde(default)]
    pub commands: [u32; 9],
    #[serde(default)]
    pub market: bool,
    pub rally: bool,
    pub gather: bool,
    pub drop_site: bool,
    pub granary: bool,
    pub farm: bool,
    pub garrison: bool,
    pub garrison_limit: i32,
    pub transport: bool,
    pub capacity: i32,
    pub patrol: bool,
    pub heal: bool,
    pub convert: bool,
    pub attack_ground: bool,
    pub behavior: bool,
    pub formation: bool,
    pub disband: bool,
    pub delete: bool,
    pub gate: bool,
    pub tower: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Frame {
    #[serde(default)]
    pub shortcuts: Shortcuts,
    pub pt: u32,
    pub ms: i32,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub speed_locked: bool,
    #[serde(default)]
    pub cheats_enabled: bool,
    pub checksum: u32,
    pub inputs: u32,
    pub local: u8,
    pub players: Vec<Seat>,
    pub visibility: String,
    pub actors: Vec<Actor>,
    /// Owned passengers have an icon, but no presence on the map.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cargo: Vec<Passenger>,
    pub abilities: std::collections::BTreeMap<u16, Abilities>,
    pub choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub upgrades: std::collections::BTreeMap<u16, Vec<Upgrade>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trades: Vec<Quote>,
    pub result: String,
    pub notices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flare: Option<[i32; 2]>,
    /// Serialized Iced post-game view, sent once when the simulation ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<serde_json::Value>,
    /// A complete command log is present, but rebuilding this save requires replay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_fallback: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Shortcuts {
    pub idle_workers: Vec<u32>,
    pub idle_military: Vec<u32>,
    pub town_centers: Vec<u32>,
    pub buildings: std::collections::BTreeMap<u32, Vec<u32>>,
    pub aircraft: std::collections::BTreeMap<u32, Vec<u32>>,
}

impl Frame {
    /// A death animation can outlive the unit it represents. The map
    /// keeps drawing it, but commands and control groups skip it. A
    /// resource (including an animal carcass) can still be gathered.
    pub fn selectable_on_map(&self) -> impl Iterator<Item = &Actor> {
        self.actors.iter().filter(|a| a.hp[0] > 0 || a.amount > 0)
    }

    /// Parked aircraft participate in control groups and shortcuts at their
    /// base's position. Transport cargo is released through the carrier.
    pub fn selectable(&self) -> impl Iterator<Item = &Actor> {
        self.selectable_on_map().chain(self.cargo.iter().filter(|p| p.parked && p.actor.hp[0] > 0).map(|p| &p.actor))
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Response {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terrain: Option<Terrain>,
    pub frame: Frame,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<Model>,
}

/// Geometry travels in a transferable buffer. Each model starts with its
/// materials' triangle indices followed by all frames of interleaved vertices.
/// All indices and coordinates use little-endian 32-bit words.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Model {
    pub name: String,
    pub vertices: u32,
    pub frames: u32,
    pub materials: Vec<Material>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    #[serde(default)]
    pub player_color: bool,
    pub texture: u32,
    pub count: u32,
}
