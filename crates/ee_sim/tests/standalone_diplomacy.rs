//! The wire slot belongs to the sender, the player ID to the recipient.
//! Playback can apply the same accepted records without network or UI state.
use ee_sim::{
    app::teams_ffi,
    ids::PlayerId,
    message_ids::EEMessageID,
    netmsg::{
        batch::TickHeader,
        bodies::{
            replay::{Cursor, Message, Rules},
            AcceptedStance, Record,
        },
        records::EE_NETMSG_RECORD_BYTES,
    },
    world::{game_hooks::WorldStore, Player},
    World,
};

fn seat_id(number: u32) -> ee_sim::ids::PlayerId {
    ee_sim::ids::PlayerId::from_index(number as usize).unwrap()
}

fn roster() -> WorldStore {
    let mut world = World::new();
    for (slot, id, other) in [(7, 1, 2), (5, 2, 1)] {
        let mut p = Box::new(Player::new());
        p.rts.player_id = id;
        p.rts.slot = slot;
        p.rts.save_vis_map = false;
        p.saved.enemies[other] = 1;
        world.set_player(PlayerId::from_index(id as usize).unwrap(), p);
        teams_ffi::set_team_in(&mut world, id as usize - 1, &[seat_id(id)]);
    }
    WorldStore::new(world)
}

fn order(slot: u8, fields: [i32; 2]) -> AcceptedStance {
    AcceptedStance::decode(slot, &mut message(slot, fields).fields)
}

fn message(slot: u8, fields: [i32; 2]) -> Message<'static> {
    let mut wire = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(EEMessageID::kMessageSetDiplomaticStance as u8, &mut wire);
    record.set_i32(1, fields[0]);
    record.set_i32(2, fields[1]);
    Message {
        slot,
        target: 0xff,
        kind: EEMessageID::kMessageSetDiplomaticStance as u8,
        fast: 0,
        fields: wire,
        list: &[],
    }
}

#[test]
fn reciprocal_stances_reconcile_after_redraw_and_replay_without_a_renderer() {
    let live = roster();
    let replay = roster();
    for (slot, input, before, after) in [(7, [2, 0], 2, 2), (5, [1, 0], 2, 1), (7, [2, 2], 1, 2)] {
        let stance = live.update(|world| order(slot, input).begin(world)).unwrap();
        let source = stance.sender;
        let mut redrawn = false;
        live.update(|sim_world| {
            stance.finish(
                &live,
                |world| {
                    redrawn = true;
                    let p = world.player_by_handle(source).unwrap();
                    assert_eq!(p.saved.enemies[input[0] as usize], input[1] as u32);
                    assert_eq!(teams_ffi::count_in(world), before);
                },
                sim_world,
            )
        });
        assert!(redrawn);
        assert_eq!(replay.inspect(teams_ffi::count_in), before);
        Cursor::default()
            .play(
                &replay,
                Rules { ticks_per_second: 2, cheats_enabled: false, victory: None },
                TickHeader { inputs: 1, ticks: 0, speed_divisor: 1 },
                &mut [message(slot, input)],
            )
            .unwrap();
        let snapshot = |world: &World| {
            let stances = [1, 2].map(|id| world.player(PlayerId::new(id).unwrap()).unwrap().saved.enemies);
            (stances, teams_ffi::all_in(world).clone())
        };
        assert_eq!(live.inspect(teams_ffi::count_in), after);
        assert_eq!(live.inspect(snapshot), replay.inspect(snapshot));
    }
}

#[test]
fn queued_orders_resolve_changed_slots_and_ignore_absent_participants() {
    let session = roster();
    let queued = order(3, [2, 0]);
    assert!(session.update(|w| order(3, [2, 0]).begin(w)).is_none());
    assert!(session.update(|w| order(7, [-1, 0]).begin(w)).is_none());
    assert!(session.update(|w| order(7, [4, 0]).begin(w)).is_none());
    session.update(|world| world.player_mut(PlayerId::new(1).unwrap()).unwrap().rts.slot = 3);
    let pending = session.update(|w| queued.begin(w)).unwrap();
    session.update(|sim_world| pending.finish(&session, |_| {}, sim_world));
    session.inspect(|world| {
        let player = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(player.saved.enemies[2], 0);
        assert_eq!(teams_ffi::count_in(world), 2);
    });
}

#[test]
fn team_reconciliation_samples_the_reciprocal_stance_after_redraw() {
    let live = roster();
    let pending = live.update(|w| order(7, [2, 0]).begin(w)).unwrap();
    live.update(|sim_world| {
        pending.finish(
            &live,
            |w| {
                assert_eq!(teams_ffi::count_in(w), 2);
                w.player_mut(PlayerId::new(2).unwrap()).unwrap().saved.enemies[1] = 0;
            },
            sim_world,
        )
    });
    assert_eq!(live.inspect(teams_ffi::count_in), 1);
}
