//! Selected unit orders are part of the same server stream as selection changes.
use ee_sim::ids::{ClassId, PlayerId};
use ee_sim::message_ids::EEMessageID;
use ee_sim::netmsg::batch::TickHeader;
use ee_sim::netmsg::bodies::{
    replay::{Cursor, Message, Rules},
    Record,
};
use ee_sim::netmsg::records::{record_member, EE_NETMSG_RECORD_BYTES};
use ee_sim::unit_ids::EEUnitCategory;
use ee_sim::world::{game_hooks::WorldStore, Group, GroupKind, Player, Unit, UnitClass};

fn message(kind: EEMessageID) -> Message<'static> {
    Message { kind: kind as u8, slot: 7, target: 0xff, fast: 0, fields: [0; EE_NETMSG_RECORD_BYTES], list: &[] }
}

const RULES: Rules = Rules { ticks_per_second: 2, cheats_enabled: false, victory: None };

#[test]
fn return_orders_resolve_the_base_in_the_session_and_skip_landed_aircraft() {
    let store = WorldStore::default();
    let (first, second, flying, landed) = store.update(|world| {
        let owner = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.rts.mSlot = 7;
        player.rts.mPlayerID = 1;
        let id = ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.mCategory = EEUnitCategory::kUnitCategoryAirplane;
        world.unit_classes_mut().insert(id, class);
        let mut add = |n: u32, time: i32| {
            let mut u = Box::new(Unit::new(true));
            u.rts.mPlayer = Some(owner);
            u.rts.mUnitID = 0x0100_0000 + n;
            u.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mIsValid = true;
            u.unit.mUnitClass = Some(id);
            u.unit.mHitPoints = 50;
            u.complex.mFlightTime = time;
            let (key, handle) = world.units_mut().insert(u, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            let bucket = &mut player.buckets[n as usize];
            bucket.first = ee_sim::ids::UnitHandle::from_u64(handle);
            bucket.count = 1;
            (key, handle)
        };
        let (first, _) = add(1, 0);
        let (second, _) = add(2, 0);
        let (flying, a) = add(3, 25);
        let (landed, b) = add(4, 0);
        // The hand-built group owns one reference per member, in addition
        // to the live unit's arena reference.
        for unit in [flying, landed] {
            assert_eq!(world.units_mut().add_holder(unit), Some(2));
        }
        let holder = world.name_player(&mut player);
        let selected = world.groups_mut().alloc(Group {
            player: Some(holder),
            kind: GroupKind::Selected,
            references: 1,
            ..Default::default()
        });
        player.objects.mSelectedGroup = Some(selected);
        let group = world.groups_mut().alloc(Group {
            player: Some(player.handle()),
            kind: GroupKind::Selected,
            references: 1,
            units: [a, b].map(|unit| ee_sim::ids::UnitHandle::from_u64(unit).unwrap()).to_vec(),
            ..Default::default()
        });
        player.objects.mActiveGroup = Some(group);
        world.set_player(owner, player);
        (first, second, flying, landed)
    });
    let mut cursor = Cursor::default();
    let mut send = |base, keep: bool, fast| {
        let mut order = message(EEMessageID::kMessageReturnToBase);
        order.fast = fast;
        Record::new(order.kind, &mut order.fields).set_u32(1, base);
        order.fields[record_member(order.kind, 2).offset as usize] = u8::from(keep);
        let header = TickHeader { inputs: 1, ticks: 1, speed_divisor: 1 };
        cursor.play(&store, RULES, header, &mut [order]).unwrap();
    };
    let check = |home, time| {
        store.inspect(|world| {
            let aircraft = &world.units().get(flying).unwrap().complex;
            assert_eq!((aircraft.mHomeBase, aircraft.mFlightTime), (home, time));
            assert!(world.units().get(landed).unwrap().complex.mHomeBase.is_none());
        })
    };
    check(None, 25);
    send(0x0100_0001, true, 0);
    check(Some(first), 25);
    send(0x0100_0002, false, 0);
    check(Some(second), 0);
    send(0x0100_0001, true, 0);
    check(Some(second), 0);
    // The rejected selection ID clears the active group and releases
    // its holders. Subsequent orders would require a fresh selection.
    send(0x0100_0001, true, 9);
    check(Some(second), 0);
    store.inspect(|world| {
        for unit in [flying, landed] {
            assert_eq!(world.units().holders(unit), Some(1));
        }
    });
}

#[test]
fn empty_unit_orders_are_recognized_before_the_next_input() {
    use EEMessageID::*;
    let store = WorldStore::default();
    store.update(|w| {
        let mut player = Box::new(Player::new());
        player.rts.mSlot = 7;
        player.rts.mPlayerID = 1;
        w.set_player(PlayerId::new(1).unwrap(), player);
    });
    let mut orders = [
        kMessageDisband,
        kMessageGoFanatic,
        kMessageHaltSelectedGroup,
        kMessageReturnToBase,
        kMessageScrambleAircraft,
        kMessageSelfDestruct,
        kMessageKillUnit,
        kMessagePackUnpack,
        kMessageResearchTechnology,
        kMessageRemoveTechnology,
    ]
    .map(message);
    let mut cursor = Cursor::default();
    let header = TickHeader { inputs: orders.len() as u32, ticks: 1, speed_divisor: 1 };
    cursor.play(&store, RULES, header, &mut orders).unwrap();
    assert_eq!(cursor.processed, 10);
}
