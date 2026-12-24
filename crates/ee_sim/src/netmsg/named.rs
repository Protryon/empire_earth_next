//! A few orders carry the number of a player or of a unit they are for. The interface only fills in its own player
//! and that player's units, and the order runs only when both still belong to the sender.
//!
//! One is not only the interface's: a finished granary asks for its fields itself. The host's machine sends that for
//! every granary, the computer players' too, which have no machine of their own. Another machine sends it for its
//! player's granaries.
use super::accepted::{linked_unit, seat, sender};
use super::Record;
use crate::ids::{NetSlot, PlayerHandle, PlayerId};
use crate::message_ids::GameMessageKind as Kind;
use crate::world::Player;
use crate::World;

/// The host's machine, as the messages and the players' records write it.
const SLOT_SERVER: u8 = NetSlot::Host.raw();

/// What the check of the sender says to an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    Holds,
    /// The sender has left, or the unit is gone: an order can come too late. It does not run.
    Late,
    /// The order is for another player or for another player's unit. It does not run.
    Fails,
}

impl Claim {
    fn of(holds: bool) -> Self {
        if holds {
            Self::Holds
        } else {
            Self::Fails
        }
    }
}

/// Whether the sender in `slot` may give this order, and a new unit has its place on the map and its player. The world
/// alone decides, so every machine answers alike.
pub fn claim(world: &World, slot: u8, record: &Record<'_>) -> Claim {
    let own_seat = |player: Option<PlayerId>| {
        let Some(sender) = sender(world, slot) else { return Claim::Late };
        Claim::of(player.and_then(|player| seat(world, player.index())) == Some(sender.handle()))
    };
    let own_unit = |id: u32| match (sender(world, slot), owner(world, id)) {
        (Some(sender), Some(owner)) => Claim::of(sender.handle() == owner),
        _ => Claim::Late,
    };
    match record.message_type {
        Kind::BuildWall => own_seat(record.player(4)),
        Kind::BuildGate => own_seat(record.gate_order().player),
        Kind::CivUpgradesRequested => own_seat(PlayerId::new(record.u8(1))),
        Kind::ImproveUnit => own_unit(record.u32(1)),
        Kind::SetRallyGoal => own_unit(record.u32(3)),
        Kind::ScrambleAircraft => own_unit(record.u32(3)),
        // (all ones: the sender's selection)
        Kind::ReplantFarms => match record.u32(1) {
            u32::MAX => Claim::Holds,
            granary if asks_for_fields(world, slot, granary) => Claim::Holds,
            granary => own_unit(granary),
        },
        Kind::CastCalamity => own_unit(record.u32(1)),
        // A friend's transport shows its passengers too.
        Kind::ImmediateCargoUnload => match (own_unit(record.u32(1)), own_unit(record.u32(2))) {
            (Claim::Holds, _) | (_, Claim::Holds) => Claim::Holds,
            (Claim::Fails, Claim::Fails) => Claim::Fails,
            _ => Claim::Late,
        },
        // A click on a friend's unit takes it aboard (-1: the sender's selection).
        Kind::LoadTransport if record.i32(2) != -1 => is_friends_unit(world, slot, record.u32(2)),
        // (the other orders look for the tile themselves, and a move ends at the edge of the map)
        Kind::HackANewUnit => {
            Claim::of(is_on_map(world, record.point(2)) && seat(world, record.u8(3).into()).is_some())
        }
        _ => Claim::Holds,
    }
}

/// Whether the map has a tile at the place. Its grid is a square and the map a diamond in it.
fn is_on_map(world: &World, (x, y): (f32, f32)) -> bool {
    x >= 0.0 && y >= 0.0 && world.map().is_some_and(|map| map.tile(x as i64, y as i64).is_some())
}

/// Whether the machine in `slot` asks for this finished granary's fields.
pub fn asks_for_fields(world: &World, slot: u8, granary: u32) -> bool {
    slot == SLOT_SERVER || is_own_unit(world, slot, granary)
}

fn is_own_unit(world: &World, slot: u8, id: u32) -> bool {
    let owner = owner(world, id);
    owner.is_some() && owner == sender(world, slot).map(Player::handle)
}

/// The player that has the unit now. Its number still names the first one.
fn owner(world: &World, id: u32) -> Option<PlayerHandle> {
    world.player_key(world.units().get_by_handle(linked_unit(world, id)?)?.rts.player?)
}

/// Whether the player that has the unit counts the sender a friend. A player is its own friend.
fn is_friends_unit(world: &World, slot: u8, id: u32) -> Claim {
    let (Some(owner), Some(sender)) = (owner(world, id), sender(world, slot)) else { return Claim::Late };
    let index = sender.rts.player_id as usize;
    Claim::of(world.player_by_handle(owner).is_some_and(|owner| owner.saved.enemies.get(index) == Some(&0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PlayerId;
    use crate::netmsg::records::EE_NETMSG_RECORD_BYTES;
    use crate::units::game_over::Migration;
    use crate::world::Unit;

    /// Player 2 sends as slot 3. Player 1 is its friend, player 4 its enemy, and nobody has seat 3.
    const SLOT: u8 = 3;
    /// A unit of each player.
    const FRIENDS: u32 = 0x0100_0005;
    const OWN: u32 = 0x0200_0005;
    const ENEMYS: u32 = 0x0400_0005;
    /// A unit the sender lost to player 4, and one it won from there: the numbers stay.
    const LOST: u32 = 0x0200_0006;
    const WON: u32 = 0x0400_0006;

    fn table() -> World {
        let mut world = World::new();
        let id = |index| PlayerId::new(index).unwrap();
        for (index, slot) in [(1, 0xfe), (2, SLOT), (4, 5)] {
            let mut player = Box::new(Player::new());
            (player.rts.player_id, player.rts.slot) = (index.into(), slot);
            world.set_player(id(index), player);
        }
        for (one, other) in [(2, 4_usize), (4, 2)] {
            world.player_mut(id(one)).unwrap().saved.enemies[other] = 1;
        }
        for (number, owner) in [(FRIENDS, 1), (OWN, 2), (ENEMYS, 4), (LOST, 4), (WON, 2)] {
            let mut unit = Box::new(Unit::new(false));
            (unit.rts.unit_id, unit.rts.player) = (number, Some(id(owner)));
            let (_, handle) = world.units_mut().insert(unit, false);
            let bucket = &mut world.player_mut(id((number >> 24) as u8)).unwrap().buckets[(number & 127) as usize];
            (bucket.first, bucket.count) = (Some(handle), 1);
        }
        world
    }

    fn holds(world: &World, slot: u8, record: &Record<'_>) -> bool {
        claim(world, slot, record) == Claim::Holds
    }

    /// Whether the message runs with `value` in its member `index`, from the sender and from a slot without a player.
    #[track_caller]
    fn check(kind: Kind, index: u32, value: u32, runs: bool) {
        let world = table();
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        let mut record = Record::new(kind, &mut fields);
        record.set_u32(index, value);
        assert_eq!(holds(&world, SLOT, &record), runs, "message {kind:?}, {value:#x}");
        assert!(!holds(&world, 9, &record), "message {kind:?}, {value:#x} without a player");
    }

    const SEATS: [(i32, bool); 7] =
        [(2, true), (0, false), (1, false), (3, false), (4, false), (-1, false), (0x102, false)];
    const UNITS: [(u32, bool); 7] =
        [(OWN, true), (WON, true), (LOST, false), (FRIENDS, false), (ENEMYS, false), (0, false), (u32::MAX, false)];

    #[test]
    fn other_messages_run() {
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        assert!(holds(&table(), SLOT, &Record::new(Kind::HaltSelectedGroup, &mut fields)));
    }

    #[test]
    fn a_wall_is_built_by_the_senders_player() {
        for (index, runs) in SEATS {
            check(Kind::BuildWall, 4, index.cast_unsigned(), runs);
        }
    }

    #[test]
    fn the_sender_asks_only_for_an_own_civilization() {
        for (index, runs) in &SEATS[..5] {
            let mut fields = [0; EE_NETMSG_RECORD_BYTES];
            fields[crate::netmsg::records::record_member(Kind::CivUpgradesRequested, 1).unwrap().offset] = *index as u8;
            let record = Record::new(Kind::CivUpgradesRequested, &mut fields);
            assert_eq!(holds(&table(), SLOT, &record), *runs, "player {index}");
        }
    }

    #[test]
    fn a_gate_is_built_for_the_sender() {
        for (index, runs) in SEATS {
            check(Kind::BuildGate, 4, index.cast_unsigned(), runs);
        }
    }

    #[test]
    fn the_sender_improves_only_own_units() {
        for (unit, runs) in UNITS {
            check(Kind::ImproveUnit, 1, unit, runs);
        }
    }

    #[test]
    fn the_sender_sets_only_an_own_rally_point() {
        for (unit, runs) in UNITS {
            check(Kind::SetRallyGoal, 3, unit, runs);
        }
    }

    #[test]
    fn the_sender_sends_off_only_own_aircraft() {
        for (unit, runs) in UNITS {
            check(Kind::ScrambleAircraft, 3, unit, runs);
        }
    }

    #[test]
    fn the_sender_replants_only_own_farms() {
        for (unit, runs) in &UNITS[..6] {
            check(Kind::ReplantFarms, 1, *unit, *runs);
        }
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        let mut record = Record::new(Kind::ReplantFarms, &mut fields);
        record.set_u32(1, u32::MAX);
        assert!(holds(&table(), SLOT, &record));
    }

    /// Whether the message that a finished granary makes on the machine in `slot` counts.
    fn plants(world: &World, slot: u8, granary: u32) -> bool {
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        let mut record = Record::new(Kind::ReplantFarms, &mut fields);
        record.set_u32(1, granary);
        holds(world, slot, &record)
    }

    /// Player 4 without a machine: it has a computer player, and no message carries its slot.
    #[test]
    fn a_computer_players_granary_is_planted_by_the_hosts_message() {
        let world = table();
        assert!(plants(&world, SLOT_SERVER, ENEMYS));
        assert!(!plants(&world, SLOT, ENEMYS));
    }

    #[test]
    fn a_joiners_granary_is_planted_by_the_hosts_message_and_its_own() {
        let world = table();
        assert!(plants(&world, SLOT_SERVER, OWN));
        assert!(plants(&world, SLOT, OWN));
    }

    #[test]
    fn the_hosts_granary_is_planted_by_its_own_message_alone() {
        let world = table();
        assert!(plants(&world, SLOT_SERVER, FRIENDS));
        assert!(!plants(&world, SLOT, FRIENDS));
    }

    /// The host without a player of its own: a game of computer players.
    #[test]
    fn a_granary_is_planted_when_the_host_does_not_play() {
        let mut world = table();
        world.player_mut(PlayerId::new(1).unwrap()).unwrap().rts.slot = 0xff;
        assert!(plants(&world, SLOT_SERVER, ENEMYS));
    }

    /// The host left and player 2's machine runs the game: its messages carry the host's slot from then on.
    #[test]
    fn the_machine_that_took_the_game_over_plants_for_every_player() {
        let mut world = table();
        world.player_mut(PlayerId::new(1).unwrap()).unwrap().rts.slot = 0xff;
        assert!(Migration { seat: PlayerId::new(2).unwrap(), slot: SLOT_SERVER }.begin(&mut world).is_none());
        for granary in [OWN, FRIENDS, ENEMYS] {
            assert!(plants(&world, SLOT_SERVER, granary), "{granary:#x}");
            assert!(!plants(&world, SLOT, granary), "{granary:#x}: nobody has that slot now");
        }
        // the player who stayed a guest
        assert!(plants(&world, 5, ENEMYS));
        assert!(!plants(&world, 5, OWN));
    }

    /// Only an order for what another player has is a sign of something wrong.
    #[test]
    fn an_order_that_comes_too_late_makes_no_claim() {
        let world = table();
        let of = |kind, slot, members: &[(u32, u32)]| {
            let mut fields = [0; EE_NETMSG_RECORD_BYTES];
            let mut record = Record::new(kind, &mut fields);
            for &(index, value) in members {
                record.set_u32(index, value);
            }
            claim(&world, slot, &record)
        };
        const GONE: u32 = 0x0200_0009;
        const LEFT: u8 = 9;
        for (kind, index) in [
            (Kind::ImproveUnit, 1),
            (Kind::SetRallyGoal, 3),
            (Kind::ScrambleAircraft, 3),
            (Kind::ReplantFarms, 1),
            (Kind::CastCalamity, 1),
            (Kind::LoadTransport, 2),
        ] {
            assert_eq!(of(kind, SLOT, &[(index, GONE)]), Claim::Late, "message {kind:?}, the unit is gone");
            assert_eq!(of(kind, LEFT, &[(index, OWN)]), Claim::Late, "message {kind:?}, the sender has left");
            assert_eq!(of(kind, SLOT, &[(index, ENEMYS)]), Claim::Fails, "message {kind:?}");
        }
        for (kind, index) in [(Kind::BuildWall, 4), (Kind::BuildGate, 4)] {
            assert_eq!(of(kind, LEFT, &[(index, 2)]), Claim::Late, "message {kind:?}, the sender has left");
            assert_eq!(of(kind, SLOT, &[(index, 1)]), Claim::Fails, "message {kind:?}");
        }
        let unload = |transport, passenger| of(Kind::ImmediateCargoUnload, SLOT, &[(1, transport), (2, passenger)]);
        assert_eq!(unload(ENEMYS, FRIENDS), Claim::Fails);
        assert_eq!(unload(GONE, FRIENDS), Claim::Late);
        assert_eq!(unload(FRIENDS, GONE), Claim::Late);
        assert_eq!(unload(FRIENDS, OWN), Claim::Holds);
    }

    #[test]
    fn the_sender_casts_only_with_own_units() {
        for (unit, runs) in UNITS {
            check(Kind::CastCalamity, 1, unit, runs);
        }
    }

    #[test]
    fn the_sender_unloads_an_own_transport_or_an_own_passenger() {
        for (unit, runs) in UNITS {
            check(Kind::ImmediateCargoUnload, 1, unit, runs);
        }
        for (unit, runs) in UNITS {
            check(Kind::ImmediateCargoUnload, 2, unit, runs);
        }
    }

    #[test]
    fn a_transport_takes_only_a_friends_unit_aboard() {
        for (unit, runs) in &UNITS[..6] {
            check(Kind::LoadTransport, 2, *unit, *runs || *unit == FRIENDS);
        }
        let mut fields = [0; EE_NETMSG_RECORD_BYTES];
        let mut record = Record::new(Kind::LoadTransport, &mut fields);
        record.set_i32(2, -1);
        assert!(holds(&table(), SLOT, &record));
    }

    /// A small map: the unit is for the sender. The middle of the grid's 8 by 8 places is on it, the grid's corners are not.
    #[test]
    fn a_new_unit_is_put_on_the_map_for_a_player() {
        let mut world = table();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 8;
        map.terrain.create_flat_mesh(4, 4);
        map.reserve_tiles(64);
        map.reset_grid(64);
        for (x, y) in (0..64).map(|at| (at % 8, at / 8)) {
            if map.terrain.is_valid_tile(x, y) {
                let (index, _) = map.take_next_tile(0.0).unwrap();
                map.set_grid_slot(x as _, y as _, Some(index));
            }
        }
        let member = |index| crate::netmsg::records::record_member(Kind::HackANewUnit, index).unwrap().offset;
        let puts_for = |world: &World, x: f32, y: f32, player: u8| {
            let mut fields = [0; EE_NETMSG_RECORD_BYTES];
            fields[member(3)] = player;
            let at = member(2);
            fields[at..at + 4].copy_from_slice(&x.to_le_bytes());
            fields[at + 4..at + 8].copy_from_slice(&y.to_le_bytes());
            claim(world, SLOT, &Record::new(Kind::HackANewUnit, &mut fields))
        };
        let puts = |world: &World, x, y| puts_for(world, x, y, 2);
        assert_eq!(puts(&world, 4.5, 4.5), Claim::Fails, "no map yet");
        world.install_map(map);
        assert_eq!(puts(&world, 4.5, 4.5), Claim::Holds);
        for (x, y) in
            [(0.5, 0.5), (-0.5, 4.5), (4.5, -0.5), (8.0, 4.5), (4.5, 1e9), (f32::NAN, 4.5), (4.5, f32::INFINITY)]
        {
            assert_eq!(puts(&world, x, y), Claim::Fails, "{x}, {y}");
        }
        // players 1, 2 and 4 are there
        for (player, there) in [(1, true), (4, true), (3, false), (9, false), (u8::MAX, false)] {
            assert_eq!(puts_for(&world, 4.5, 4.5, player) == Claim::Holds, there, "player {player}");
        }
    }
}
