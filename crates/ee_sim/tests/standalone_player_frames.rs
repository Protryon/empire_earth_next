//! Inputs outside the fixed record apply at their original batch index.
use ee_sim::ids::{ClassId, PlayerId};
use ee_sim::message_ids::EEMessageID;
use ee_sim::netmsg::batch::TickHeader;
use ee_sim::netmsg::bodies::replay::{Cursor, Error, LocalInputs, Message, Rules, Supplement};
use ee_sim::netmsg::records::{record_member, EE_NETMSG_RECORD_BYTES};
use ee_sim::units::game_over::OfflineVictory;
use ee_sim::units::player_objects::{GroupHandle, SelectedGroupHandle, UnitPtrHandle};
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
                    .alloc(Group { player: owner, kind, references: 1, units, ..Default::default() })
                    .to_raw() as usize
            };
            let active = SelectedGroupHandle::from_raw(alloc(GroupKind::Selected, vec![handle]));
            let selected = SelectedGroupHandle::from_raw(alloc(GroupKind::Selected, vec![]));
            let saved = std::array::from_fn(|_| GroupHandle::from_raw(alloc(GroupKind::Saved, vec![])));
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
    let approval = Message { kind: EEMessageID::kMessageCivUpgradesPurchased as u8, ..request };
    let grant =
        |resource, name: &'static [u8]| Supplement::Civilization { name, resource, can_buy: true, allow_custom: true };
    let local = LocalInputs { player: Some(player(1)), fields: &[Supplement::None, grant(41, b"Wrong")] };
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
