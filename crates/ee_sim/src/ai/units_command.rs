//! AI commands become ordinary game messages. Keep values on the stack so a Lua
//! budget error never skips a destructor.

/// Issue the same synchronous messages used by human players. Lua bindings
/// use a fresh stateless executor per call, without keeping a game borrow.
pub trait CommandExecutor {
    fn execute(&self, message: &Message, slot: u8);
}

/// The slot id a computer player answers to while its order runs.
pub(super) const BORROWED_SLOT: u8 = 0xfd;

/// GetPlayerBySlot picks the first match, even when a later player borrowed the slot.
pub(super) fn owns_slot(me: u64, mut players: impl Iterator<Item = (u64, u8)>) -> bool {
    players.find(|&(_, slot)| slot == BORROWED_SLOT).is_some_and(|(player, _)| player == me)
}

/// The message types of `EE_AI_UNITS_MSG_*` (ee/EEMessageID.h kMessage*: path to, attack unit, attack ground,
/// gather, build, repair, load garrison, load transport, unload, research, behaviour, stop, explore, kill, heal,
/// rally, remove tech, formation, pack, drop off, replant, smart farmers, cast, patrol point, lock, build wall,
/// improve, hack a new unit, build gate, exchange).
pub const MESSAGE_TYPES: [u8; 31] = [
    0x00, 0x4d, 0x4c, 0x9f, 0x51, 0x56, 0x57, 0x7b, 0x67, 0x68, 0x52, 0x9e, 0x8a, 0x79, 0x5c, 0x92, 0x66, 0x53, 0x78,
    0xab, 0x61, 0x81, 0x8f, 0x75, 0x72, 0x8c, 0x59, 0x77, 0x6b, 0x86, 0xae,
];

pub const EE_AI_UNITS_MSG_PATH_TO: i32 = 1;
pub const EE_AI_UNITS_MSG_ATTACK_UNIT: i32 = 2;
pub const EE_AI_UNITS_MSG_ATTACK_GROUND: i32 = 3;
pub const EE_AI_UNITS_MSG_GATHER: i32 = 4;
pub const EE_AI_UNITS_MSG_BUILD: i32 = 5;
pub const EE_AI_UNITS_MSG_REPAIR: i32 = 6;
pub const EE_AI_UNITS_MSG_LOAD_GARRISON: i32 = 7;
pub const EE_AI_UNITS_MSG_LOAD_TRANSPORT: i32 = 8;
pub const EE_AI_UNITS_MSG_UNLOAD: i32 = 9;
pub const EE_AI_UNITS_MSG_RESEARCH: i32 = 10;
pub const EE_AI_UNITS_MSG_BEHAVIOR: i32 = 11;
pub const EE_AI_UNITS_MSG_STOP: i32 = 12;
pub const EE_AI_UNITS_MSG_EXPLORE: i32 = 13;
pub const EE_AI_UNITS_MSG_KILL: i32 = 14;
pub const EE_AI_UNITS_MSG_HEAL: i32 = 15;
pub const EE_AI_UNITS_MSG_RALLY: i32 = 16;
pub const EE_AI_UNITS_MSG_REMOVE_TECH: i32 = 17;
pub const EE_AI_UNITS_MSG_FORMATION: i32 = 18;
pub const EE_AI_UNITS_MSG_PACK: i32 = 19;
pub const EE_AI_UNITS_MSG_DROPOFF: i32 = 20;
pub const EE_AI_UNITS_MSG_REPLANT: i32 = 21;
pub const EE_AI_UNITS_MSG_SMART_FARMERS: i32 = 22;
pub const EE_AI_UNITS_MSG_CAST: i32 = 23;
pub const EE_AI_UNITS_MSG_PATROL_POINT: i32 = 24;
pub const EE_AI_UNITS_MSG_LOCK: i32 = 25;

pub const EE_AI_UNITS_MSG_IMPROVE: i32 = 27;
pub const EE_AI_UNITS_MSG_HACK_NEW_UNIT: i32 = 28;
pub const EE_AI_UNITS_MSG_BUILD_GATE: i32 = 29;
pub const EE_AI_UNITS_MSG_EXCHANGE: i32 = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    I(i64),
    F(f32),
    P(f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Message {
    pub(super) mode: i32,
    pub kind: u8,
    count: usize,
    values: [Value; 8],
}
impl Message {
    pub fn values(&self) -> &[Value] {
        &self.values[..self.count]
    }
}

pub(super) fn message(id: i32, mode: i32, values: &[Value]) -> Message {
    let mut args = [Value::I(0); 8];
    args[..values.len()].copy_from_slice(values);
    let kind = MESSAGE_TYPES.get(id as usize).copied().unwrap_or(0);
    Message { kind, mode, count: values.len(), values: args }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_types_cover_every_message() {
        assert_eq!(MESSAGE_TYPES.len() as i32, EE_AI_UNITS_MSG_EXCHANGE + 1);
        assert_eq!(MESSAGE_TYPES[EE_AI_UNITS_MSG_PATH_TO as usize], 0x4d);
        assert_eq!(MESSAGE_TYPES[EE_AI_UNITS_MSG_EXCHANGE as usize], 0xae);
        // every message but the empty slot 0 is a game message type (0x41..0xfd)
        assert!(MESSAGE_TYPES[1..].iter().all(|&t| (0x41..=0xfd).contains(&t)));
    }

    #[test]
    fn borrowed_slot_must_resolve_to_the_issuing_player() {
        let players = [(4, 2), (7, BORROWED_SLOT), (8, BORROWED_SLOT)];
        assert!(owns_slot(7, players.into_iter()));
        assert!(!owns_slot(8, players.into_iter()));
        assert!(!owns_slot(4, players[..1].iter().copied()));
    }

    #[test]
    fn typed_arguments_keep_order_and_only_requested_values() {
        let args = [Value::P(1.5, -2.0), Value::I(-1), Value::F(0.25)];
        let cmd = message(EE_AI_UNITS_MSG_ATTACK_GROUND, 2, &args);
        assert_eq!(cmd.mode, 2);
        assert_eq!(cmd.kind, 0x9f);
        assert_eq!(cmd.values(), &args);
        let empty = message(-1, 1, &[]);
        assert!(empty.values().is_empty());
        assert_eq!(empty.kind, 0);
    }
}
