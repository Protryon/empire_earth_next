//! The sends' members: the original's casts kept (`(long)` 32 bits on Windows, `(unsigned char)`, `!= 0`), and the ops
//! that are not here.

use super::*;

fn ints(m: &Msg) -> Vec<i64> {
    m.values.iter().map(|&v| if let ActionValue::Int(v) = v { v } else { 0 }).collect()
}

#[test]
fn the_casts() {
    assert_eq!(byte(0x1ff), int(0xff));
    assert_eq!(flag(-7), int(1));
    assert_eq!(flag(0), int(0));
    #[cfg(windows)]
    assert_eq!(long(0x1_8000_0001), int(-0x7fff_ffff));
    assert_eq!(long(-5), int(-5));
    assert_eq!(int(0xffff_ffff), ActionValue::Int(0xffff_ffff));
}

#[test]
fn shortcut_records_preserve_group_flags_and_unsigned_unit_ids() {
    let m = shortcut(Selection::Group { action: GroupAction::Select { add: true }, group: 0xff });
    assert_eq!((m.kind, ints(&m)), (message::SAVED_GROUP_SELECT, vec![0xff, 1]));
    let m = shortcut(Selection::Group { action: GroupAction::Select { add: false }, group: 0 });
    assert_eq!((m.kind, ints(&m)), (message::SAVED_GROUP_SELECT, vec![0, 0]));
    let m = shortcut(Selection::Group { action: GroupAction::Create, group: 3 });
    assert_eq!((m.kind, ints(&m)), (message::SAVED_GROUP_CREATE, vec![3]));
    let m = shortcut(Selection::Group { action: GroupAction::AddSelection, group: 9 });
    assert_eq!((m.kind, ints(&m)), (message::SAVED_GROUP_ADD_SELECTION, vec![9]));
    let m = shortcut(Selection::SelectUnit(u32::MAX));
    assert_eq!((m.kind, ints(&m)), (message::SELECT_UNIT, vec![0xffff_ffff]));
    let m = shortcut(Selection::AddUnit(u32::MAX));
    assert_eq!((m.kind, ints(&m)), (message::ALWAYS_ADD_UNIT_TO_SELECTED_GROUP, vec![0xffff_ffff]));
}

#[test]
fn the_screens_sends() {
    use crate::hud::main_game::RallyTimer;
    use crate::hud::main_group::Behavior;
    let player = PlayerId::new(2);
    let m = main_game(MainGameMessage::AttackPlayers { allies: true }, player);
    assert_eq!((m.kind, ints(&m)), (message::ATTACK_PLAYERS, vec![2, 1]));
    let m = main_game(MainGameMessage::GameSpeed(1.5), player);
    assert_eq!((m.kind, m.values), (message::GAME_SPEED, vec![ActionValue::Float(1.5)]));
    let m = main_game(MainGameMessage::KillUnits { all: false }, player);
    assert_eq!((m.kind, ints(&m)), (message::KILL_UNIT, vec![0]));
    for (timer, number) in [(RallyTimer::Fighter, 1), (RallyTimer::Bomber, 2), (RallyTimer::Atomic, 3)] {
        let m = main_game(MainGameMessage::IncrementRallyTimer(timer), player);
        assert_eq!((m.kind, ints(&m)), (message::INCREMENT_RALLY_TIMER, vec![number]));
    }
    for (behavior, number) in
        [(Behavior::Scout, 0), (Behavior::StandGround, 1), (Behavior::Guard, 2), (Behavior::Aggressive, 5)]
    {
        let m = main_game(MainGameMessage::SetBehavior(behavior), player);
        assert_eq!((m.kind, ints(&m)), (message::SET_UNIT_BEHAVIOR, vec![number]));
    }
    let player = |slot| PlayerId::new(slot).unwrap();
    let m = change_resource(player(1), Resource::Food, 3, true);
    assert_eq!((m.kind, ints(&m)), (message::ADD_REMOVE_RESOURCES, vec![3, 1, 2, 1]));
    let m = stance(player(4), true);
    assert_eq!((m.kind, ints(&m)), (message::SET_DIPLOMATIC_STANCE, vec![4, 1]));
    let m = custom_chat(player(4), false);
    assert_eq!((m.kind, ints(&m)), (message::SELECT_CUSTOM_PLAYER_FOR_CHAT, vec![4, 0]));
    let m = computer_ai(player(5), 2, 1);
    assert_eq!((m.kind, ints(&m)), (message::COMPUTER_AI, vec![5, 2, 1]));
    let m = chat_type(3);
    assert_eq!((m.kind, ints(&m)), (message::SELECT_PLAYER_CHAT_TYPE, vec![3]));
    assert_eq!((resign().kind, resign().values), (message::RESIGN, vec![]));
}

#[test]
fn the_tribute_and_the_hud_sends() {
    let m = tribute(PlayerId::new(3).unwrap(), &[10, 11, 12, 13, 14]);
    assert_eq!((m.kind, ints(&m)), (message::PAY_TRIBUTE, vec![10, 12, 14, 13, 11, 3]));
    let id = ee_sim::ids::SavedUnitId::new;
    let m = icon_bar(Order::Scramble { aircraft: id(9), tile: (-2, 5) });
    assert_eq!(ints(&m), vec![-2, 5, 9]);
    let m = icon_bar(Order::Unload { transport: id(1), cargo: id(2) });
    assert_eq!((m.kind, ints(&m)), (message::IMMEDIATE_CARGO_UNLOAD, vec![1, 2, 0]));
    let m = icon_bar(Order::Select(id(0xffff_ffff)));
    assert_eq!((m.kind, ints(&m)), (message::SELECT_UNIT, vec![-1]));
    let m = icon_bar(Order::Remove(id(42)));
    assert_eq!((m.kind, ints(&m)), (message::REMOVE_UNIT_FROM_SELECTED_GROUP, vec![42]));
    let m = portrait(ee_sim::ids::SavedUnitId::new(77), Cancellation::Research(ee_sim::ids::TechnologyId::new(5)));
    assert_eq!((m.kind, ints(&m)), (message::REMOVE_TECHNOLOGY, vec![77, 5, 1, 0]));
    let m = portrait(
        ee_sim::ids::SavedUnitId::new(u32::MAX),
        Cancellation::Improvement(ee_sim::game_ids::EEImprovementKind::kImprovementPierceArmor),
    );
    assert_eq!((m.kind, ints(&m)), (message::REMOVE_IMPROVEMENT, vec![i64::from(u32::MAX), 6]));
    let trade = crate::hud::status_button::Trade { resource: Resource::Wood, sell: true };
    let m = status_button(ButtonMessage::Exchange { trade, shift: false }).unwrap();
    assert_eq!((m.kind, ints(&m)), (message::EXCHANGE_RESOURCES, vec![1, 3, 0]));
    assert_eq!(ints(&status_button(ButtonMessage::Patrol).unwrap()), vec![-1]);
    assert!(status_button(ButtonMessage::Unload).is_none());
    assert!(status_button(ButtonMessage::Research { five: false }).is_none());
    let m = airport(AirportCommand::Bomber, [1.5, 2.5], 3, true);
    assert_eq!(m.values[0], ActionValue::Point([1.5, 2.5]));
    assert_eq!(ints(&m)[1..], [9, 3, 1]);
    let m = attack_ground([1.5, -2.5]);
    assert_eq!((m.kind, m.values), (message::ATTACK_GROUND, vec![ActionValue::Float(1.5), ActionValue::Float(-2.5)]));
    let m = flare([4, -5]);
    assert_eq!((m.kind, ints(&m)), (message::SEND_FLARE, vec![4, -5]));
}
