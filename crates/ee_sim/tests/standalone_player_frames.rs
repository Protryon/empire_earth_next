//! Inputs outside the fixed record apply at their original batch index.
use ee_sim::ids::{ClassId, PlayerId};
use ee_sim::message_ids::EEMessageID;
use ee_sim::netmsg::batch::TickHeader;
use ee_sim::netmsg::bodies::replay::{Cursor, Error, LocalInputs, Message, Rules, Supplement};
use ee_sim::netmsg::records::{record_member, EE_NETMSG_RECORD_BYTES};
use ee_sim::units::game_over::OfflineVictory;
use ee_sim::units::player_objects::{SelectedGroupHandle, UnitPtrHandle};
use ee_sim::world::{game_hooks::WorldStore, Group, Player, Unit, UnitClass};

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
            unit.unit.mUnitClass = Some(class);
            let (id, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            let group = world.groups_mut().alloc(Group { units: vec![handle], ..Default::default() });
            let p = world.player_mut(player(seat)).unwrap();
            p.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
            p.objects.mActiveGroup = SelectedGroupHandle::from_raw(group.to_raw() as usize);
            id
        })
    });
    let mut grow = frame(EEMessageID::kMessageChangeSelectedUnitCollisionSphere);
    grow.fields[record_member(grow.kind, 1).offset as usize] = 1;
    let mut skipped = grow;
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
