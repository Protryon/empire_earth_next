//! The network engine's own messages, by the type byte they begin with. The game's messages have the other numbers
//! (`ee_sim::netmsg`).

pub const MSG_ADD_PLAYER_RESPONSE: u8 = 0x21;
pub const MSG_CLIENT_CONNECTION_REQUEST: u8 = 0x22;
pub const MSG_CLIENT_CONNECTION_REQUEST_RESPONSE: u8 = 0x23;
pub const MSG_CLIENT_DISCONNECTION_NOTIFICATION: u8 = 0x24;
pub const MSG_COMMUNICATIONS_TICK: u8 = 0x26;
pub const MSG_COMMUNICATIONS_TICK_RESPONSE: u8 = 0x27;
pub const MSG_PHYSICS_TICK: u8 = 0x28;
pub const MSG_PLAYER_CONNECTION_CHECK: u8 = 0x29;
pub const MSG_PLAYER_CONNECTION_CHECK_RESPONSE: u8 = 0x2a;
pub const MSG_REMOVE_PLAYER: u8 = 0x2b;
pub const MSG_START_GAME: u8 = 0x2d;
pub const MSG_START_GAME_RESPONSE: u8 = 0x2e;
pub const MSG_STOP_GAME: u8 = 0x2f;
pub const MSG_STOP_GAME_RESPONSE: u8 = 0x30;
pub const MSG_WORLD_DATABASE_CHECKSUM: u8 = 0x31;
pub const MSG_WORLD_DATABASE_CHECKSUM_RESPONSE: u8 = 0x32;
pub const MSG_PAUSE_GAME: u8 = 0x33;
pub const MSG_PAUSE_GAME_RESPONSE: u8 = 0x34;
pub const MSG_UNPAUSE_GAME: u8 = 0x35;
pub const MSG_UNPAUSE_GAME_RESPONSE: u8 = 0x36;
pub const MSG_CLIENT_RECONNECTION_REQUEST: u8 = 0x37;
pub const MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE: u8 = 0x38;
pub const MSG_CLIENT_REQUEST_PAUSE: u8 = 0x39;
pub const MSG_SERVER_IS_ALIVE: u8 = 0x3a;
