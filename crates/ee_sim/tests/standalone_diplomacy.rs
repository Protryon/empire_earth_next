//! The wire slot belongs to the sender, the player ID to the recipient.
//! Playback can apply the same accepted records without network or UI state.
use ee_sim::{
    app::teams_ffi,
    ids::PlayerId,
    message_ids::EEMessageID,
    netmsg::{
        bodies::{AcceptedStance, Record},
        records::EE_NETMSG_RECORD_BYTES,
    },
    world::{game_hooks::WorldStore, Player},
    World,
};

fn roster() -> WorldStore {
    let mut world = World::new();
    for (slot, id, other) in [(7, 1, 2), (5, 2, 1)] {
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = id;
        p.rts.mSlot = slot;
        p.rts.mSaveVisMap = false;
        p.saved.mEnemies[other] = 1;
        world.set_player(PlayerId::from_index(id as usize).unwrap(), p);
        teams_ffi::set_team_in(&mut world, id as usize - 1, &[id]);
    }
    WorldStore::new(world)
}

fn order(slot: u8, fields: [i32; 2]) -> AcceptedStance {
    let mut wire = [0; EE_NETMSG_RECORD_BYTES];
    let mut record = Record::new(EEMessageID::kMessageSetDiplomaticStance as u8, &mut wire);
    record.set_i32(1, fields[0]);
    record.set_i32(2, fields[1]);
    AcceptedStance::decode(slot, &mut wire)
}

#[test]
fn reciprocal_stances_reconcile_after_redraw_and_replay_without_a_renderer() {
    let live = roster();
    let replay = roster();
    for (slot, input, before, after) in [(7, [2, 0], 2, 2), (5, [1, 0], 2, 1), (7, [2, 2], 1, 2)] {
        let stance = order(slot, input).resolve(&live).unwrap();
        let source = stance.ids[0];
        let mut redrawn = false;
        stance.apply_with_redraw(&live, || {
            redrawn = true;
            live.inspect(|world| {
                let p = world.player(PlayerId::from_index(source as usize).unwrap()).unwrap();
                assert_eq!(p.saved.mEnemies[input[0] as usize], input[1] as u32);
                assert_eq!(teams_ffi::count_in(world), before);
            });
        });
        assert!(redrawn);
        assert_eq!(replay.inspect(teams_ffi::count_in), before);
        order(slot, input).apply(&replay);
        let snapshot = |world: &World| {
            let stances = [1, 2].map(|id| world.player(PlayerId::new(id).unwrap()).unwrap().saved.mEnemies);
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
    assert!(order(3, [2, 0]).resolve(&session).is_none());
    assert!(order(7, [-1, 0]).resolve(&session).is_none());
    assert!(order(7, [4, 0]).resolve(&session).is_none());
    session.update(|world| world.player_mut(PlayerId::new(1).unwrap()).unwrap().rts.mSlot = 3);
    queued.apply(&session);
    session.inspect(|world| {
        let player = world.player(PlayerId::new(1).unwrap()).unwrap();
        assert_eq!(player.saved.mEnemies[2], 0);
        assert_eq!(teams_ffi::count_in(world), 2);
    });
}
