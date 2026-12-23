//! Inputs outside the fixed record apply at their original batch index.
use ee_sim::ids::{ClassId, PlayerHandle, PlayerId};
use ee_sim::message_ids::EEMessageID;
use ee_sim::netmsg::batch::TickHeader;
use ee_sim::netmsg::bodies::replay::{Cursor, Error, LocalInputs, Message, Rules, Supplement};
use ee_sim::netmsg::records::{record_member, EE_NETMSG_RECORD_BYTES};
use ee_sim::units::game_over::OfflineVictory;
use ee_sim::units::player_objects::UnitPtrHandle;
use ee_sim::world::{game_hooks::WorldStore, Group, GroupKind, Player, Unit, UnitClass};

const RULES: Rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };

fn player(seat: u8) -> PlayerId {
    PlayerId::new(seat).unwrap()
}

fn session() -> WorldStore {
    let store = WorldStore::default();
    store.update(|world| {
        for seat in 0..=2 {
            let mut p = Box::new(Player::new());
            p.rts.mPlayerID = seat as u32;
            p.rts.mSlot = 4 + seat;
            world.set_player(player(seat), p);
        }
    });
    store
}

fn frame(kind: EEMessageID) -> Message<'static> {
    Message { kind: kind as u8, target: 0xff, fast: 0, slot: 5, fields: [0; EE_NETMSG_RECORD_BYTES], list: &[] }
}

fn header(inputs: u32) -> TickHeader {
    TickHeader { inputs, ticks: 1, speed_divisor: 1 }
}

#[test]
fn civilization_expiry_uses_the_viewer_not_the_sender_and_respects_warning_and_observer() {
    let store = session();
    let mut cursor = Cursor::default();
    let local = LocalInputs { player: Some(player(2)), ..Default::default() };
    let expiry = frame(EEMessageID::kMessageCivTimerExpired);
    let mut warning = expiry;
    warning.fields[record_member(warning.kind, 1).offset as usize] = 1;
    let locked = || store.inspect(|w| [0, 1, 2].map(|id| w.player(player(id)).unwrap().saved.mCivilizationLocked));
    cursor.play_with_local(&store, RULES, header(1), &mut [warning], local).unwrap();
    assert_eq!(locked(), [false; 3]);
    store.update(|w| w.player_mut(player(2)).unwrap().rts.mObserverMode = true);
    cursor.play_with_local(&store, RULES, header(1), &mut [expiry], local).unwrap();
    assert_eq!(locked(), [false; 3]);
    store.update(|w| w.player_mut(player(2)).unwrap().rts.mObserverMode = false);
    cursor.play_with_local(&store, RULES, header(1), &mut [expiry], local).unwrap();
    assert_eq!(locked(), [false, true, false]);
}

#[test]
fn collision_mode_is_sampled_per_message_and_propagates_to_other_owners_sea_units() {
    let store = session();
    let class = ClassId::new(4);
    let units = store.update(|world| {
        let mut row = UnitClass::new();
        row.fields.mDomains = 4;
        row.fields.mInnerCollisionSphere = 1.;
        row.fields.mOuterCollisionSphere = 2.;
        world.unit_classes_mut().insert(class, row);
        [1, 2].map(|seat| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mPlayer = Some(player(seat));
            unit.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.unit.mUnitClass = Some(class);
            let (id, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            // A rejected selection ID clears the sender's active group.
            // The group's reference must be distinct from the arena holder.
            assert_eq!(world.units_mut().add_holder(id), Some(2));
            let owner = world.player(player(seat)).unwrap().as_handle();
            let mut alloc = |kind, units| {
                world
                    .groups_mut()
                    .alloc(Group {
                        player: PlayerHandle::from_u64(owner),
                        kind,
                        references: 1,
                        units,
                        ..Default::default()
                    })
                    .to_raw() as usize
            };
            let active = ee_sim::ids::GroupId::from_raw(alloc(
                GroupKind::Selected,
                vec![ee_sim::ids::UnitHandle::from_u64(handle).unwrap()],
            ) as u64);
            let selected = ee_sim::ids::GroupId::from_raw(alloc(GroupKind::Selected, vec![]) as u64);
            let saved = std::array::from_fn(|_| ee_sim::ids::GroupId::from_raw(alloc(GroupKind::Saved, vec![]) as u64));
            let p = world.player_mut(player(seat)).unwrap();
            p.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
            p.objects.mActiveGroup = active;
            p.objects.mSelectedGroup = selected;
            p.objects.mGroups = saved;
            p.group_lists = Some(Default::default());
            p.lists = Some(Box::default());
            id
        })
    });
    let mut grow = frame(EEMessageID::kMessageChangeSelectedUnitCollisionSphere);
    grow.fields[record_member(grow.kind, 1).offset as usize] = 1;
    let mut skipped = grow;
    // The peer loses its selection, but its unit remains in the roster
    // and still receives the sender's radius through the shared type.
    skipped.slot = 6;
    skipped.fast = 4;
    let mut cursor = Cursor::default();
    assert_eq!(
        cursor.play(&store, RULES, header(1), &mut [grow]),
        Err(Error::Unsupported { index: 0, kind: grow.kind })
    );
    let fields = [Supplement::None, Supplement::CollisionMode(9), Supplement::CollisionMode(10)];
    let local = LocalInputs { fields: &fields, ..Default::default() };
    cursor.play_with_local(&store, RULES, header(3), &mut [skipped, grow, grow], local).unwrap();
    store.inspect(|world| {
        assert_eq!(world.units().holders(units[0]), Some(2));
        assert_eq!(world.units().holders(units[1]), Some(1));
        let row = &world.class(class).unwrap().fields;
        assert_eq!((row.mInnerCollisionSphere, row.mOuterCollisionSphere), (1.05, 2.05));
        for id in units {
            assert_eq!(world.units().get(id).unwrap().complex.mCollisionRadius, 1.05);
        }
    });
}

#[test]
fn scenario_chat_and_cinematic_end_commit_at_their_stream_positions() {
    let store = session();
    let manager = store.update(|world| world.scenario_mut().new_manager());
    let victory =
        OfflineVictory { manager, enabled: false, cinematic: true, scenario: true, local: Some(player(2)), wonders: 0 };
    let rules = Rules { victory: Some(victory), ..RULES };
    let chat = frame(EEMessageID::kMessageInGameChat);
    let end = frame(EEMessageID::kMessageEndCinematic);
    let fields = [Supplement::Chat(b"first"), Supplement::None, Supplement::Chat(b"last\0tail")];
    let local = LocalInputs { fields: &fields, ..Default::default() };
    let mut cursor = Cursor::default();
    cursor.play_with_local(&store, rules, header(3), &mut [chat, end, chat], local).unwrap();
    store.inspect(|world| {
        let mgr = world.scenario().manager(manager).unwrap();
        assert!(mgr.fields.mIsEndingCinematic);
        assert_eq!(mgr.data.mLastChatText.bytes(), b"last");
    });
}

#[test]
fn civilization_approval_commits_only_the_recorded_response_to_the_named_seat() {
    const UPGRADES: &[u8] = &[2, 0, 0, 0, 1, 0, 0, 0];
    let store = session();
    store.update(|world| world.player_mut(player(2)).unwrap().civilization.mAvailablePoints = 8);
    let mut cursor = Cursor::default();
    let mut request = frame(EEMessageID::kMessageCivUpgradesRequested);
    request.fields[record_member(request.kind, 1).offset as usize] = 2;
    ee_sim::netmsg::bodies::Record::new(request.kind, &mut request.fields).set_i32(2, 42);
    request.list = UPGRADES;
    for name in [Supplement::None, Supplement::Text(b"Proposal")] {
        let local = LocalInputs { fields: &[name], ..Default::default() };
        cursor.play_with_local(&store, RULES, header(1), &mut [request], local).unwrap();
        store.inspect(|world| assert!(!world.player(player(2)).unwrap().saved.mCivUpgradesPurchased));
    }
    let approval = Message { kind: EEMessageID::kMessageCivUpgradesPurchased as u8, ..request };
    let grant =
        |resource, name: &'static [u8]| Supplement::Civilization { name, resource, can_buy: true, allow_custom: true };
    let local =
        LocalInputs { player: Some(player(1)), fields: &[Supplement::None, grant(41, b"Wrong")], ..Default::default() };
    assert_eq!(
        cursor.play_with_local(&store, RULES, header(2), &mut [request, approval], local),
        Err(Error::Unsupported { index: 1, kind: approval.kind })
    );
    store.inspect(|world| {
        let p = world.player(player(2)).unwrap();
        assert!(!p.saved.mCivUpgradesPurchased);
        assert!(p.civilization.mPurchasedUpgrades.as_slice().is_empty());
    });
    let fields = [grant(42, b"Rome\0tail"), grant(42, b"Duplicate")];
    cursor
        .play_with_local(&store, RULES, header(2), &mut [approval, approval], LocalInputs { fields: &fields, ..local })
        .unwrap();
    store.inspect(|world| {
        assert!(!world.player(player(1)).unwrap().saved.mCivUpgradesPurchased);
        let p = world.player(player(2)).unwrap();
        assert!(p.saved.mCivUpgradesPurchased && p.saved.mCivilizationLocked && p.saved.mCivilizationChosen);
        assert_eq!(p.civilization.mName.bytes_vec(), b"Rome");
        assert_eq!(p.civilization.mPurchasedUpgrades.as_slice(), &[2, 1]);
    });
}

#[test]
fn recording_a_filename_does_not_run_the_host_save_or_load() {
    use ee_sim::units::tick_driver::offline::{Batch, RestoredBatch, Turn};

    let message = frame(EEMessageID::kMessageLoadOrSaveGame);
    let mut commands = [message];
    let batch = Batch { header: header(1), messages: &mut commands, ticks_per_second: 2, cheats_enabled: false };
    let turn = Turn { message_fields: &[Supplement::Text(b"archive.ees")], ..Default::default() };
    let bytes = batch.checkpoint(&turn).unwrap();
    let mut saved = RestoredBatch::restore(&bytes).unwrap();
    let (batch, turn) = saved.resume(Turn::default());
    assert_eq!(batch.checkpoint(&turn).unwrap(), bytes);
    let local = LocalInputs { fields: turn.message_fields, ..Default::default() };
    assert_eq!(
        Cursor::default().play_with_local(&session(), RULES, batch.header, batch.messages, local),
        Err(Error::Unsupported { index: 0, kind: message.kind })
    );
}

#[test]
fn restored_batch_runs_the_same_commands_on_an_independent_server() {
    use ee_sim::units::tick_driver::offline::{Batch, RestoredBatch, Server, Turn};
    use std::rc::Rc;

    let mut grant = frame(EEMessageID::kMessageCivUpgradesPurchased);
    grant.fields[record_member(grant.kind, 1).offset as usize] = 2;
    grant.fields[60..].copy_from_slice(&0x7fc0_3456u32.to_le_bytes());
    grant.list = &[2, 0, 0, 0, 1, 0, 0, 0];
    let mut messages = [
        frame(EEMessageID::kMessageInGameChat),
        grant,
        frame(EEMessageID::kMessageChangeSelectedUnitCollisionSphere),
        frame(EEMessageID::kMessageToggleDayNight),
        frame(EEMessageID::kMessageSnapToDaylight),
    ];
    let batch = Batch {
        header: TickHeader { inputs: messages.len() as u32, ticks: 0, speed_divisor: 3 },
        messages: &mut messages,
        ticks_per_second: 12,
        cheats_enabled: true,
    };
    let fields = [
        Supplement::Chat(b"\xff\x00chat"),
        Supplement::Civilization { name: b"Rome\0tail", resource: 0, can_buy: true, allow_custom: true },
        Supplement::CollisionMode(-10),
        Supplement::None,
    ];
    let turn = Turn { local: Some(player(2)), message_fields: &fields, scenario_game: true, ..Default::default() };
    let saved = batch.checkpoint(&turn).unwrap();
    let mut restored = RestoredBatch::restore(&saved).unwrap();
    let (replayed, context) = restored.resume(Turn::default());
    assert_eq!(replayed.checkpoint(&context).unwrap(), saved);
    assert_eq!(replayed.messages[1].fields, grant.fields);
    assert!(matches!(context.message_fields[2], Supplement::CollisionMode(-10)));
    let run = |batch: Batch<'_, '_>, turn: Turn<'_>| {
        let store = Rc::new(session());
        store.update(|world| world.player_mut(player(2)).unwrap().civilization.mAvailablePoints = 8);
        let mut server = Server::default();
        assert!(server.step(&store, Some(batch), turn).tick.unwrap().is_none());
        store.inspect(|world| {
            let p = world.player(player(2)).unwrap();
            assert!(p.saved.mCivUpgradesPurchased && !p.saved.mCivilizationLocked);
            assert_eq!(p.civilization.mName.bytes_vec(), b"Rome");
            assert_eq!(p.civilization.mPurchasedUpgrades.as_slice(), &[2, 1]);
        });
        assert_eq!(server.cursor.pending_daylight.len(), 2);
        (server.cursor, store.inspect(|world| world.saved_physics()))
    };
    assert_eq!(run(batch, turn), run(replayed, context));
}

#[test]
fn batch_sections_bound_counts_lengths_and_tags_before_replay() {
    use ee_sim::units::tick_driver::offline::{Batch, RestoredBatch, Turn};

    let mut messages = [frame(EEMessageID::kMessageInGameChat); 256];
    messages[0].list = &[1, 2, 3];
    messages[255].fast = 0xab;
    messages[255].target = 4;
    let batch = Batch { header: header(256), messages: &mut messages, ticks_per_second: 2, cheats_enabled: false };
    let bytes = batch.checkpoint(&Turn { message_fields: &[Supplement::Chat(b"\xff")], ..Default::default() }).unwrap();
    let mut restored = RestoredBatch::restore(&bytes).unwrap();
    let (batch, turn) = restored.resume(Turn::default());
    assert_eq!(batch.header, header(256));
    assert_eq!(batch.messages[0].list, &[1, 2, 3]);
    assert_eq!((batch.messages[255].fast, batch.messages[255].target), (0xab, 4));
    assert_eq!(batch.checkpoint(&turn).unwrap(), bytes);

    let mut short_batch =
        Batch { header: header(1), messages: &mut messages[..1], ticks_per_second: 2, cheats_enabled: false };
    let text = Turn { message_fields: &[Supplement::Chat(b"x")], ..Default::default() };
    let bytes = short_batch.checkpoint(&text).unwrap();
    for n in 0..bytes.len() {
        assert!(RestoredBatch::restore(&bytes[..n]).is_err(), "prefix {n}");
    }
    for i in [4, 15, 16, bytes.len() - 6] {
        let mut bad = bytes.clone();
        bad[i] = 0xfe;
        assert!(RestoredBatch::restore(&bad).is_err());
    }
    for i in [5, 17, 21 + 4 + EE_NETMSG_RECORD_BYTES, bytes.len() - 5] {
        let mut bad = bytes.clone();
        bad[i..i + 4].fill(0xff);
        assert!(RestoredBatch::restore(&bad).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(RestoredBatch::restore(&trailing).is_err());
    short_batch.header.inputs = 0;
    assert!(short_batch.checkpoint(&text).is_err());
}

#[test]
fn direct_playback_binds_and_releases_cinematic_damage_protection() {
    let store = session();
    let (manager, id, unit) = store.update(|world| {
        let mut target = Box::new(Unit::new(true));
        target.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        target.unit.mHitPoints = 100;
        let (id, unit) = world.units_mut().insert(target, false);
        (world.scenario_mut().new_manager(), id, unit)
    });
    let scene =
        OfflineVictory { manager, enabled: false, cinematic: true, scenario: true, local: Some(player(2)), wonders: 0 };
    let mut warning = frame(EEMessageID::kMessageCivTimerExpired);
    warning.fields[record_member(warning.kind, 1).offset as usize] = 1;
    let local = LocalInputs { player: Some(player(2)), ..Default::default() };
    let mut cursor = Cursor::default();
    for (victory, expected) in [(Some(scene), 100), (None, 93)] {
        cursor.play_with_local(&store, Rules { victory, ..RULES }, header(1), &mut [warning], local).unwrap();
        store.update(|sim_world| ee_sim::units::eu_hit::game::run_take_hit(&store, (unit, 0), 7, 0, 0, sim_world));
        assert_eq!(store.inspect(|world| world.units().get(id).unwrap().unit.mHitPoints), expected);
    }
}
