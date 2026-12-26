//! Owned messages crossing the simulation worker boundary. All live identities
//! stay in Rust. Only the game's saved unit IDs are used to address orders.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub ticks: u8,
    pub orders: Vec<Order>,
    pub map: bool,
    pub draw: bool,
    pub save: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Order {
    pub kind: String,
    pub units: Vec<u32>,
    pub target: Option<u32>,
    pub at: [f32; 2],
    pub tech: u32,
    pub queued: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Terrain {
    pub side: u32,
    pub height: Vec<f32>,
    pub ground: Vec<i16>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Seat {
    pub id: u8,
    pub slot: u8,
    pub human: bool,
    pub resources: [i32; 5],
    pub population: [i32; 2],
    pub result: u32,
    pub epoch: u32,
    pub color: [f32; 3],
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Actor {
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
    pub place: bool,
    pub available: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Frame {
    pub pt: u32,
    pub ms: i32,
    pub checksum: u32,
    pub inputs: u32,
    pub local: u8,
    pub players: Vec<Seat>,
    pub visibility: String,
    pub actors: Vec<Actor>,
    pub choices: Vec<Choice>,
    pub result: String,
    pub notices: Vec<String>,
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
#[derive(Debug, Serialize, Deserialize)]
pub struct Model {
    pub name: String,
    pub vertices: u32,
    pub frames: u32,
    pub materials: Vec<Material>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Material {
    pub texture: u32,
    pub count: u32,
}
