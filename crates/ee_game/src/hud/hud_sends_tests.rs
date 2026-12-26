//! The sends' members: the original's casts kept (`(long)` 32 bits on Windows, `(unsigned char)`, `!= 0`), and the ops
//! that are not here.

use super::*;
use ee_hud::buttons::{AirportCommand, ButtonMessage};
use ee_hud::cargo::Order;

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
    assert_eq!((m.kind, ints(&m)), (Kind::SavedGroupSelect, vec![0xff, 1]));
    let m = shortcut(Selection::Group { action: GroupAction::Select { add: false }, group: 0 });
    assert_eq!((m.kind, ints(&m)), (Kind::SavedGroupSelect, vec![0, 0]));
    let m = shortcut(Selection::Group { action: GroupAction::Create, group: 3 });
    assert_eq!((m.kind, ints(&m)), (Kind::SavedGroupCreate, vec![3]));
    let m = shortcut(Selection::Group { action: GroupAction::AddSelection, group: 9 });
    assert_eq!((m.kind, ints(&m)), (Kind::SavedGroupAddSelection, vec![9]));
    let m = shortcut(Selection::SelectUnit(u32::MAX));
    assert_eq!((m.kind, ints(&m)), (Kind::SelectUnit, vec![0xffff_ffff]));
    let m = shortcut(Selection::AddUnit(u32::MAX));
    assert_eq!((m.kind, ints(&m)), (Kind::AlwaysAddUnitToSelectedGroup, vec![0xffff_ffff]));
}

#[test]
fn the_screens_sends() {
    use crate::hud::main_game::RallyTimer;
    use crate::hud::main_group::Behavior;
    let player = PlayerId::new(2);
    let m = main_game(MainGameMessage::AttackPlayers { allies: true }, player);
    assert_eq!((m.kind, ints(&m)), (Kind::AttackPlayers, vec![2, 1]));
    let m = main_game(MainGameMessage::GameSpeed(1.5), player);
    assert_eq!((m.kind, m.values), (Kind::GameSpeed, vec![ActionValue::Float(1.5)]));
    let m = main_game(MainGameMessage::KillUnits { all: false }, player);
    assert_eq!((m.kind, ints(&m)), (Kind::KillUnit, vec![0]));
    for (timer, number) in [(RallyTimer::Fighter, 1), (RallyTimer::Bomber, 2), (RallyTimer::Atomic, 3)] {
        let m = main_game(MainGameMessage::IncrementRallyTimer(timer), player);
        assert_eq!((m.kind, ints(&m)), (Kind::IncrementRallyTimer, vec![number]));
    }
    for (behavior, number) in
        [(Behavior::Scout, 0), (Behavior::StandGround, 1), (Behavior::Guard, 2), (Behavior::Aggressive, 5)]
    {
        let m = main_game(MainGameMessage::SetBehavior(behavior), player);
        assert_eq!((m.kind, ints(&m)), (Kind::SetUnitBehavior, vec![number]));
    }
    let player = |slot| PlayerId::new(slot).unwrap();
    let m = change_resource(player(1), Resource::Food, 3, true);
    assert_eq!((m.kind, ints(&m)), (Kind::AddRemoveResources, vec![3, 1, 2, 1]));
    let m = stance(player(4), true);
    assert_eq!((m.kind, ints(&m)), (Kind::SetDiplomaticStance, vec![4, 1]));
    let m = custom_chat(player(4), false);
    assert_eq!((m.kind, ints(&m)), (Kind::SelectCustomPlayerForChat, vec![4, 0]));
    let m = computer_ai(player(5), ee_sim::ai::seat::ComputerEngine::Listed(0), 1);
    assert_eq!((m.kind, ints(&m)), (Kind::ComputerAi, vec![5, 2, 1]));
    let m = chat_type(3);
    assert_eq!((m.kind, ints(&m)), (Kind::SelectPlayerChatType, vec![3]));
    assert_eq!((resign().kind, resign().values), (Kind::Resign, vec![]));
}

#[test]
fn the_tribute_and_the_hud_sends() {
    let m = tribute(PlayerId::new(3).unwrap(), &[10, 11, 12, 13, 14]);
    assert_eq!((m.kind, ints(&m)), (Kind::PayTribute, vec![10, 12, 14, 13, 11, 3]));
    let id = ee_sim::ids::SavedUnitId::new;
    let m = icon_bar(Order::Scramble { aircraft: id(9), tile: (-2, 5) });
    assert_eq!(ints(&m), vec![-2, 5, 9]);
    let m = icon_bar(Order::Unload { transport: id(1), cargo: id(2) });
    assert_eq!((m.kind, ints(&m)), (Kind::ImmediateCargoUnload, vec![1, 2, 0]));
    let m = icon_bar(Order::Select(id(0xffff_ffff)));
    assert_eq!((m.kind, ints(&m)), (Kind::SelectUnit, vec![-1]));
    let m = icon_bar(Order::Remove(id(42)));
    assert_eq!((m.kind, ints(&m)), (Kind::RemoveUnitFromSelectedGroup, vec![42]));
    let m = portrait(ee_sim::ids::SavedUnitId::new(77), Cancellation::Research(ee_sim::ids::TechnologyId::new(5)));
    assert_eq!((m.kind, ints(&m)), (Kind::RemoveTechnology, vec![77, 5, 1, 0]));
    let m = portrait(
        ee_sim::ids::SavedUnitId::new(u32::MAX),
        Cancellation::Improvement(ee_sim::game_ids::EEImprovementKind::kImprovementPierceArmor),
    );
    assert_eq!((m.kind, ints(&m)), (Kind::RemoveImprovement, vec![i64::from(u32::MAX), 6]));
    let trade = crate::hud::status_button::Trade { resource: Resource::Wood, sell: true };
    let m = status_button(ButtonMessage::Exchange { trade, shift: false }).unwrap();
    assert_eq!((m.kind, ints(&m)), (Kind::ExchangeResources, vec![1, 3, 0]));
    assert_eq!(ints(&status_button(ButtonMessage::Patrol).unwrap()), vec![-1]);
    assert!(status_button(ButtonMessage::Unload).is_none());
    assert!(status_button(ButtonMessage::Research { five: false }).is_none());
    let m = airport(AirportCommand::Bomber, [1.5, 2.5], Some(SavedUnitId::new(3)), true);
    assert_eq!(m.values[0], ActionValue::Point([1.5, 2.5]));
    assert_eq!(ints(&m)[1..], [9, 3, 1]);
    let m = attack_ground([1.5, -2.5]);
    assert_eq!((m.kind, m.values), (Kind::AttackGround, vec![ActionValue::Float(1.5), ActionValue::Float(-2.5)]));
    let m = flare([4, -5]);
    assert_eq!((m.kind, ints(&m)), (Kind::SendFlare, vec![4, -5]));
}

#[test]
fn a_point_target_is_distinct_from_unit_zero() {
    let at = [1.5, -4.25];
    let high = SavedUnitId::new(0x8000_0001);
    for (target, signed) in [(None, -1), (Some(SavedUnitId::new(0)), 0), (Some(high), -2147483647)] {
        let m = rally(high, at, target, false);
        assert_eq!(m.kind, Kind::SetRallyGoal);
        assert_eq!(m.values, [ActionValue::Point(at), int(signed), int(2147483649), int(0)]);
        let air = airport(AirportCommand::Bomber, at, target, true);
        assert_eq!(air.values, [ActionValue::Point(at), int(9), int(signed), int(1)]);
    }
}

#[test]
fn mouse_target_numbers_keep_the_high_bit() {
    let first = SavedUnitId::new(0xffff_fffe);
    let picked = SavedUnitId::new(0x8000_0001);
    let part = int(2_147_483_649);
    let parent = int(4_294_967_294);
    assert_eq!(load_garrison(picked, first), Msg { kind: Kind::LoadGarrison, values: vec![part, parent, int(0)] });
    assert_eq!(unload(first, [-7, 8]), Msg { kind: Kind::UnloadTransport, values: vec![parent, int(-7), int(8)] });
    assert_eq!(heal(picked), Msg { kind: Kind::HealUnit, values: vec![part] });
    assert_eq!(convert(picked, false), Msg { kind: Kind::AttackUnit, values: vec![part, int(0), int(1)] });
    assert_eq!(convert(picked, true), Msg { kind: Kind::AttackUnit, values: vec![part, int(1), int(1)] });
}
