//! The game messages' factory and the box selection's record (were EEMessage.cpp's `EEMessage::BuildEEMessage`,
//! `EENewSelectUnits`, `EESelectUnitsIDs`): the received buffer's record by its type byte, the local player's picked
//! units compressed into a new selection record (ee_sim netmsg units.rs), a selection's ids decoded, and the farm
//! sorts' orders (EETileDistanceLess's and EEFarmDistanceGreater's over complex units). Each C++ call
//! or member is a one-statement case of EEMessage.cpp's `EECore11OpC4`.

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

/// Build a game message. Its caller owns any tracing of the received packet.
pub fn ee_gamecpp_msg_build(memory: &[u8]) -> P {
    let Some(&kind) = memory.get(1) else { return 0 };
    if builds_record(ee_netmsg_record_class(kind), ee_netmsg_class_of_type(kind)) {
        super::mrecord::new_record_from(memory)
    } else {
        // The type byte is the sender's: a type that names no message is dropped, not a fault in this process.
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

/// The most units that one `kMessageSelectTheseUnits` names. Each takes 4 bytes, and the message has to fit into a
/// tick, or into a client's packet.
const NAMED_LIMIT: usize = 120;

/// The messages that select the local player's units `ids`: the first ones by name, those past [`NAMED_LIMIT`] added
/// as a box adds them: sorted by number, not in the order of `ids`.
///
/// They rarely fit into one tick. No order acts on a part of the selection: the ticks take the messages in the order
/// in which they were sent, and an order runs only when the selection before it was the sender's last.
pub(crate) fn select_these(ids: &[i32]) -> Vec<P> {
    use super::mrecord::{new_record, EeGamecppMrValue, Ids};
    use ee_sim::message_ids::EEMessageID as M;
    let (named, rest) = ids.split_at(ids.len().min(NAMED_LIMIT));
    let first = new_record(M::kMessageSelectTheseUnits as u8, &[EeGamecppMrValue::ids(Ids::Units(named))]);
    let rest: Vec<u32> = rest.iter().map(|&id| id as u32).collect();
    // (an id's top byte is its owner)
    let added = rest
        .chunks(ee_sim::netmsg::units::MAX_IDS)
        .flat_map(|ids| selection_packets(ids, ids[0] >> 24, M::kMessageAddUnitsToSelectedGroup as u8));
    std::iter::once(first).chain(added.map(|(kind, data)| selection_record(kind, &data, None))).collect()
}

pub(crate) fn selection_record(kind: u8, data: &[u8], class: Option<ee_sim::ids::ClassId>) -> P {
    let class = class.map_or(0, |class| class.raw().into());
    let values = [data.len() as i64, 0, 0, class].map(super::mrecord::EeGamecppMrValue::integer);
    let message = super::mrecord::new_record(kind, &values);
    super::mrecord::list_assign_slice(message, data);
    message
}

/// EENewSelectUnits: the local player's units of a class, or all, in the rectangle picked and stored compressed (the count,
/// the blob), the rectangle and the type beside (members 3 and 4, off the wire); the UI fixture's hook sees the ids.
pub fn ee_gamecpp_msg_select_units(
    action: &mut crate::commands::game_actions::EeScreensGaFields,
    session: &crate::sim_world::WorldCell,
    rectangle: ee_base::math::types::GeRectangle,
    class: Option<ee_sim::ids::ClassId>,
    kind: u8,
    sim_world: &mut ee_sim::World,
) -> P {
    let current = crate::gamecpp::map::local(sim_world);
    // the local player's units of the type (only the low 32 (24) bits of an id count)
    let ids = super::picker::pick_ids(session, &rectangle, super::picker::PickScope::Owned(current), class, sim_world);
    let owner = super::records::player_id(crate::gamecpp::map::local(sim_world), sim_world);
    let packets = selection_packets(&ids, owner, kind);
    if crate::fixture::boxsel::LASSO_ON.load(std::sync::atomic::Ordering::SeqCst) {
        let ids: Vec<i64> = packets.iter().flat_map(|(_, bytes)| select_ids(bytes)).map(i64::from).collect();
        crate::fixture::boxsel::lasso(session, &ids, sim_world);
    }
    // Editor actions re-pick from the rectangle and must run exactly once.
    let mut messages = packets.iter().map(|(mode, data)| {
        let msg = selection_record(*mode, data, class);
        super::mrecord::set_rectangle(msg, rectangle);
        msg
    });
    let first = messages.next().expect("even an empty selection has a message");
    if action.mKind == crate::commands::game_actions::ActionKind::Lasso {
        action.selection_tail.extend(messages.filter_map(std::num::NonZeroUsize::new));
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

    /// A box selects up to 252 units. The unit cards then named all of them in one message, which no tick could carry.
    #[test]
    fn a_large_selection_fits_into_the_ticks() {
        use crate::lle::nemsg;
        let ids: Vec<i32> = (0..252).map(|i| 0x0200_0001 + i * 0x101).collect();
        let tick = nemsg::make_fixed(0x26, &[0; 5]);
        for n in [0, 1, 63, 120, 121, 130, 183, 184, 252] {
            let mut named = Vec::new();
            let messages = select_these(&ids[..n]);
            assert_eq!(messages.len(), 1 + n.saturating_sub(120).div_ceil(63), "{n} units");
            for (index, &message) in messages.iter().enumerate() {
                // (the server's rule for a tick, and a client's packet)
                let size = nemsg::export_size(message);
                assert!(size + nemsg::export_size(tick) + 0x1c < 0x240 && size <= 0x200, "{n} units: {size} bytes");
                let kind = nemsg::message_type(message);
                assert_eq!(kind, if index == 0 { 0x96 } else { 0x4f });
                if index == 0 {
                    super::super::mrecord::with_list(message, |list| {
                        named.extend(list.as_chunks::<4>().0.iter().map(|id| i32::from_le_bytes(*id)));
                    });
                } else {
                    named.extend(selection_ids(message));
                }
                nemsg::release(message);
            }
            assert_eq!(named, ids[..n]);
        }
        nemsg::release(tick);
    }

    /// A player with 252 units, played as the network plays the ticks it gets: the messages of each tick by their
    /// kind, field 1 and list. The units of the player's selection, those of control group 3 and the number of the
    /// player's last selection afterwards.
    fn played(ids: &[i32], ticks: &[Vec<(u8, u8, Vec<u8>)>]) -> [Vec<u32>; 2] {
        use ee_sim::ids::{GroupId, PlayerId, UnitHandle};
        use ee_sim::netmsg::bodies::replay::{Cursor, Message, Rules};
        use ee_sim::records::{EeRtsUnitBucket, EeRtsWorldFields, EeWorldFields};
        use ee_sim::world::{game_hooks, unit::Unit, view::PublishedWorld};
        const SLOT: u8 = 7;
        let me = PlayerId::new(2).unwrap();
        let mut world = ee_sim::World::new();
        let mut player = Box::new(ee_sim::world::Player::new());
        (player.rts.mPlayerID, player.rts.mSlot) = (2, SLOT);
        world.set_player(me, player);
        world.initialize_player_groups(me);
        for &id in ids {
            let bucket = id as usize & 0x7f;
            let (unit, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            let EeRtsUnitBucket { first, count } = world.player(me).unwrap().buckets[bucket];
            let next = first.and_then(|first| world.units().id_of_handle(first));
            let record = world.units_mut().get_mut(unit).unwrap();
            record.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            (record.rts.mPlayer, record.rts.mUnitID, record.rts.mNext) = (Some(me), id as u32, next);
            (record.unit.mHitPoints, record.complex.mIsBuilt) = (10, true);
            world.player_mut(me).unwrap().buckets[bucket] =
                EeRtsUnitBucket { first: UnitHandle::from_u64(handle), count: count + 1 };
        }
        let mut rts = EeRtsWorldFields { mNumPlayers: 3, ..Default::default() };
        rts.mPlayers[2] = world.player_key(me);
        let fields = EeWorldFields { mCurrentPlayer: 2, ..Default::default() };
        let records = PublishedWorld::standalone(rts, fields, Default::default(), Default::default());
        let _session = game_hooks::GameSession::publish(&mut world, records);
        let store = game_hooks::WorldStore::new(world);
        let mut cursor = Cursor::default();
        let mut number = 0;
        for tick in ticks {
            let mut messages: Vec<Message> = tick
                .iter()
                .map(|(kind, field, list)| {
                    number += 1;
                    let mut fields = [0; ee_sim::netmsg::records::EE_NETMSG_RECORD_BYTES];
                    fields[0] = *field;
                    Message { slot: SLOT, target: 0xff, kind: *kind, fast: number, fields, list }
                })
                .collect();
            let header =
                ee_sim::netmsg::batch::TickHeader { inputs: messages.len() as u32, ticks: 1, speed_divisor: 1 };
            let rules = Rules { ticks_per_second: 20, cheats_enabled: false, victory: None };
            cursor.play(&store, rules, header, &mut messages).unwrap();
        }
        assert_eq!(cursor.selection[2], number, "an order after the last part belongs to it");
        store.inspect(|world| {
            let units = |group: Option<GroupId>| {
                let units = &world.groups().get(group.unwrap()).unwrap().units;
                units.iter().map(|&unit| world.units().get_by_handle(unit).unwrap().rts.mUnitID).collect()
            };
            let groups = &world.player(me).unwrap().objects;
            [units(groups.mActiveGroup), units(groups.mGroups[3])]
        })
    }

    /// The parts of a large selection select the units that one message would, whether they come in one tick or in
    /// several, and a control group made after them holds them all. The first 120 keep their order; the rest are added
    /// by their numbers, as a box adds them.
    #[test]
    fn a_selection_in_parts_is_the_whole_selection() {
        const CREATE_GROUP: u8 = ee_sim::message_ids::EEMessageID::kMessageSavedGroupCreate as u8;
        let ids: Vec<i32> = (0..252).map(|i| 0x0200_0001 + i * 0x101).collect();
        let wanted: Vec<u32> = ids.iter().rev().map(|&id| id as u32).collect();
        let whole: Vec<u8> = wanted.iter().flat_map(|id| id.to_le_bytes()).collect();
        let create = (CREATE_GROUP, 3, Vec::new());
        assert_eq!(played(&ids, &[vec![(0x96, 0, whole), create.clone()]]), [wanted.clone(), wanted.clone()]);

        let chosen: Vec<i32> = wanted.iter().map(|&id| id as i32).collect();
        let parts: Vec<(u8, u8, Vec<u8>)> = select_these(&chosen)
            .into_iter()
            .map(|message| {
                let list = super::super::mrecord::with_list(message, <[u8]>::to_vec);
                let part = (crate::lle::nemsg::message_type(message), 0, list);
                crate::lle::nemsg::release(message);
                part
            })
            .collect();
        assert_eq!(parts.len(), 4);
        for cut in 0..=parts.len() {
            let mut last = parts[cut..].to_vec();
            last.push(create.clone());
            let [mut selection, group] = played(&ids, &[parts[..cut].to_vec(), last]);
            assert_eq!(group, selection, "{cut} parts in the first tick");
            assert_eq!(selection[..NAMED_LIMIT], wanted[..NAMED_LIMIT]);
            selection.sort_unstable_by_key(|&id| std::cmp::Reverse(id));
            assert_eq!(selection, wanted);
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
