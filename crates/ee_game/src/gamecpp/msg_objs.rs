//! The game messages' factory and the box selection's record (were EEMessage.cpp's `EEMessage::BuildEEMessage`,
//! `EENewSelectUnits`, `EESelectUnitsIDs`): the received buffer's record by its type byte, the local player's picked
//! units compressed into a new selection record (ee_sim netmsg units.rs), a selection's ids decoded, and the farm
//! sorts' orders (EETileDistanceLess's and EEFarmDistanceGreater's over complex units). Each C++ call
//! or member is a one-statement case of EEMessage.cpp's `EECore11OpC4` ([`super::EeGameCpp`]'s `C11Msg` ops).

use ee_sim::netmsg::ffi::{ee_netmsg_class_of_type, ee_netmsg_compress_units, ee_netmsg_decompress_units};
use ee_sim::netmsg::records::ee_netmsg_record_class;

use super::P;

/// The capacity of a selection's decoded ids (the C++'s `int32_t theIDs[0x100]`).
const SELECT_IDS: usize = 0x100;

/// Whether the factory builds a record for a type: a record type of a game class (not EEMEndCinematic's 0x9d).
pub fn builds_record(record_class: u32, message_class: u32) -> bool {
    record_class != u32::MAX && message_class != u32::MAX
}

/// The ids of a selection's compact buffer (at most 256).
fn select_ids(data: &[u8]) -> Vec<i32> {
    let mut buffer = [0u8; 0x100];
    let n_in = data.len().min(0x100);
    buffer[..n_in].copy_from_slice(&data[..n_in]);
    let mut ids = [0i32; SELECT_IDS];
    let n = ee_netmsg_decompress_units(&buffer, data.len() as u8, &mut ids);
    ids[..n.min(SELECT_IDS)].to_vec()
}

/// `ESVERIFY_AT(expression, line)`'s failure, at the file it was EEMessage.cpp's.
fn verify(line: u32, expression: &std::ffi::CStr) {
    ee_base::error::verify_bytes(b"C:\\EEX\\Empire Earth\\Communications\\EEMessage.cpp", line, expression.to_bytes());
}

/// Build a game message. Its caller owns any tracing of the received packet.
pub fn ee_gamecpp_msg_build(memory: &[u8]) -> P {
    let Some(&kind) = memory.get(1) else { return 0 };
    if builds_record(ee_netmsg_record_class(kind), ee_netmsg_class_of_type(kind)) {
        super::mrecord::new_record_from(memory)
    } else {
        verify(1275, c"\"Undefined message type\" == NULL");
        0
    }
}

/// The selection action can carry four ordinary wire records. Each
/// record retains its 63-ID limit, including sparsely numbered units.
pub(crate) const BOX_LIMIT: usize = 4 * ee_sim::netmsg::units::MAX_IDS;

pub(crate) fn selection_packets(ids: &[u32], owner: u32, kind: u8) -> Vec<(u8, Vec<u8>)> {
    use ee_sim::message_ids::EEMessageID as M;
    let mut packets = Vec::new();
    let mut remaining = &ids[..ids.len().min(BOX_LIMIT)];
    let mut mode = kind;
    // An empty box must still send the original deselection message.
    loop {
        let (part, rest) = remaining.split_at(remaining.len().min(ee_sim::netmsg::units::MAX_IDS));
        let mut buffer = [0; 256];
        let size = ee_netmsg_compress_units(part, owner, &mut buffer);
        packets.push((mode, buffer[..usize::from(size)].to_vec()));
        if rest.is_empty() {
            return packets;
        }
        if mode == M::kMessageSelectUnits as u8 {
            mode = M::kMessageAddUnitsToSelectedGroup as u8;
        }
        remaining = rest;
    }
}

pub(crate) fn selection_record(kind: u8, data: &[u8], unit_type: i32) -> P {
    let values = [data.len() as i64, 0, 0, unit_type as i64].map(super::mrecord::EeGamecppMrValue::integer);
    let message = super::mrecord::new_record(kind, &values);
    super::mrecord::list_assign_slice(message, data);
    message
}

/// EENewSelectUnits: the local player's units of a type in the rectangle picked and stored compressed (the count,
/// the blob), the rectangle and the type beside (members 3 and 4, off the wire); the UI fixture's hook sees the ids.
pub fn ee_gamecpp_msg_select_units(
    action: &mut crate::commands::game_actions::EeScreensGaFields,
    session: &crate::sim_world::WorldCell,
    rectangle: ee_base::math::types::GeRectangle,
    unit_type: i32,
    kind: u8,
    sim_world: &mut ee_sim::World,
) -> P {
    let current = crate::gamecpp::map::local_player(sim_world);
    // the local player's units of the type (only the low 32 (24) bits of an id count)
    let ids = super::picker::pick_ids(
        &rectangle,
        super::picker::PickScope::Owned((current != 0).then_some(current as u64)),
        unit_type,
        sim_world,
    );
    let owner = super::records::player_id(crate::gamecpp::map::local_player(sim_world), sim_world);
    let packets = selection_packets(&ids, owner, kind);
    if crate::fixture::boxsel::LASSO_ON.load(std::sync::atomic::Ordering::SeqCst) {
        let ids: Vec<i64> = packets.iter().flat_map(|(_, bytes)| select_ids(bytes)).map(i64::from).collect();
        crate::fixture::boxsel::lasso(session, &ids, sim_world);
    }
    // Editor actions re-pick from the rectangle and must run exactly once.
    let mut messages = packets.iter().map(|(mode, data)| {
        let msg = selection_record(*mode, data, unit_type);
        super::mrecord::set_rectangle(msg, rectangle);
        msg
    });
    let first = messages.next().expect("even an empty selection has a message");
    if action.mKind == crate::commands::game_actions::ActionKind::Lasso {
        action.selection_tail.extend(messages);
    }
    first
}

/// EESelectUnitsIDs: a box selection's compact buffer (the live record `m`'s list) decoded into unit ids.
pub(super) fn selection_ids(m: P) -> Vec<i32> {
    super::mrecord::with_list(m, |bytes| select_ids(&bytes[..bytes.len() as u8 as usize]))
}

// (the farms' sort key and order: ee_sim units uh_body.rs, units round 22)

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_chunks_preserve_sparse_ids_and_modifiers() {
        let ids: Vec<_> = (0..260).map(|i| 0x0200_0001 + i * 0x100).collect();
        for n in [0, 1, 63, 64, 126, 189, 252, 260] {
            for (mode, tail) in [(0x4e, 0x4f), (0x4f, 0x4f), (0x50, 0x50)] {
                let packets = selection_packets(&ids[..n], 2, mode);
                assert_eq!(packets.len(), n.clamp(1, 252).div_ceil(63));
                let mut picked = Vec::new();
                for (index, (kind, bytes)) in packets.iter().enumerate() {
                    assert_eq!(*kind, if index == 0 { mode } else { tail });
                    picked.extend(select_ids(bytes).into_iter().map(|id| id as u32));
                }
                assert_eq!(picked, ids[..n.min(252)]);
            }
        }
    }

    #[test]
    fn only_a_game_record_type_is_built() {
        assert!(builds_record(1, 2));
        assert!(!builds_record(u32::MAX, 2));
        assert!(!builds_record(1, u32::MAX));
    }

    #[test]
    fn the_ids_round_trip_through_the_compact_buffer() {
        let ids = [0x0102_0304u32 & 0xff_ffff, 0x0102_0305 & 0xff_ffff, 0x0102_0400 & 0xff_ffff];
        let mut buffer = [0u8; 0x100];
        let size = ee_netmsg_compress_units(&ids, 2, &mut buffer);
        let back = select_ids(&buffer[..size as usize]);
        assert_eq!(back.len(), 3);
        assert!(back.iter().zip(&ids).all(|(&b, &i)| b as u32 & 0xff_ffff == i));
        assert!(select_ids(&[]).is_empty());
    }
}
