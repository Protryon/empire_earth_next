//! The mods' cards: which units share one, what it shows, and what a click on it selects.

use super::*;

/// Units 1, 2, ... of a type and a health each. The mods put a unit on the card of its type, but type 9.
#[derive(Default)]
struct Mods {
    units: Vec<(u32, u64, f32)>,
    asked: Vec<u32>,
    selected: Vec<Vec<i32>>,
    orders: usize,
}

impl Mods {
    fn of(&self, unit: IconUnit) -> (u32, u64, f32) {
        self.units.iter().copied().find(|u| u64::from(u.0) == unit.0.raw_u64()).unwrap()
    }
}

impl IconBarHost for Mods {
    fn width(&mut self, _: &ee_sim::World) -> f32 {
        1000.0
    }
    fn group_count(&mut self, _: &ee_sim::World) -> usize {
        self.units.len()
    }
    fn group_unit(&mut self, index: usize, _: &ee_sim::World) -> Option<IconUnit> {
        UnitHandle::from_u64(self.units.get(index)?.0.into()).map(IconUnit)
    }
    fn cargo_count(&mut self, _: IconUnit, _: &ee_sim::World) -> usize {
        0
    }
    fn cargo(&mut self, _: IconUnit, _: usize, _: &ee_sim::World) -> Option<IconUnit> {
        None
    }
    fn icon(&mut self, unit: IconUnit, _: &ee_sim::World) -> (Option<ButtonHandle>, f32) {
        let (id, _, health) = self.of(unit);
        (ButtonHandle::from_raw(id as usize * 100), health)
    }
    fn id(&mut self, unit: IconUnit, _: &ee_sim::World) -> SavedUnitId {
        SavedUnitId::new(self.of(unit).0)
    }
    fn unit_type(&mut self, unit: IconUnit, _: &ee_sim::World) -> ClassId {
        // (two types share a card)
        ClassId::new(u16::try_from(self.of(unit).1 * 10 + u64::from(self.of(unit).0 % 2)).unwrap())
    }
    fn class(&mut self, _: IconUnit, _: &ee_sim::World) -> UnitClass {
        unreachable!("no cargo")
    }
    fn queued_goal(&mut self, _: IconUnit, _: u8, _: &ee_sim::World) -> bool {
        false
    }
    fn no_goals(&mut self, _: IconUnit, _: &ee_sim::World) -> bool {
        true
    }
    fn tile(&mut self, _: IconUnit, _: &ee_sim::World) -> (i32, i32) {
        (0, 0)
    }
    fn sound(&mut self, _: Sound) {}
    fn send(&mut self, _: Order) {
        self.orders += 1;
    }
    fn select_these(&mut self, ids: &[i32]) {
        self.selected.push(ids.to_vec());
    }
    fn has_cards(&self) -> bool {
        true
    }
    fn card(&mut self, unit: IconUnit, _: &ee_sim::World) -> Card {
        let (id, kind, _) = self.of(unit);
        self.asked.push(id);
        if kind == 9 {
            Card::OWN
        } else {
            Card { by: Some(0), number: kind as i32 }
        }
    }
    fn dirty(&mut self) {}
    fn ctrl(&mut self) -> bool {
        false
    }
    fn shift(&mut self) -> bool {
        false
    }
}

fn click(slot: usize) -> UnitIconClick {
    UnitIconClick { slot, right_button: false, shift: false, ctrl: false }
}

#[test]
fn units_of_a_card_have_one_icon_and_are_selected_together() {
    let world = ee_sim::World::new();
    let units = vec![(1, 5, 1.0), (2, 9, 0.3), (3, 6, 1.0), (4, 5, 0.5), (5, 9, 0.7), (7, 5, 0.6)];
    let mut h = Mods { units, ..Default::default() };
    let mut bar = IconBar::new(1000.0, 40.0);
    bar.update(&mut h, &world);
    assert_eq!(bar.buttons, [100, 200, 300, 500].map(ButtonHandle::from_raw));
    assert_eq!(bar.selection.cards, [vec![1, 4, 7], vec![2], vec![3], vec![5]]);
    assert_eq!(bar.numbers, [3, -1, -1, -1]);
    assert!((bar.health[0] - 0.7).abs() < 1e-6 && bar.health[1..] == [0.3, 1.0, 0.7]);
    let snapshot = bar.snapshot(|button| button.raw() as i32);
    assert_eq!(snapshot.slots.iter().map(|s| s.number).collect::<Vec<_>>(), [Some(3), None, None, None]);

    // a unit is asked about once
    bar.update(&mut h, &world);
    assert_eq!(h.asked, [1, 2, 3, 4, 5, 7]);

    // a click selects the card's units that are still selected; Ctrl those of the type on any card
    h.units.remove(3);
    let count = bar.buttons.len();
    bar.selection.hud_click(&mut h, count, click(0), &world);
    bar.selection.hud_click(&mut h, count, UnitIconClick { ctrl: true, ..click(0) }, &world);
    bar.selection.hud_click(&mut h, count, UnitIconClick { right_button: true, ..click(0) }, &world);
    assert_eq!(h.selected, [vec![1, 7], vec![1, 7], vec![2, 3, 5]]);
    // Shift collects them
    bar.selection.hud_click(&mut h, count, UnitIconClick { shift: true, ..click(0) }, &world);
    bar.selection.hud_click(&mut h, count, UnitIconClick { shift: true, ..click(2) }, &world);
    bar.selection.finish(&mut h);
    assert_eq!(h.selected.last().unwrap(), &[1, 7, 3]);
    assert_eq!(h.orders, 0);
}

#[test]
fn units_without_a_shared_card_keep_their_icons() {
    let world = ee_sim::World::new();
    let mut h = Mods { units: vec![(1, 5, 1.0), (2, 9, 0.3), (3, 6, 1.0)], ..Default::default() };
    let mut bar = IconBar::new(1000.0, 40.0);
    bar.update(&mut h, &world);
    assert_eq!(bar.buttons, [100, 200, 300].map(ButtonHandle::from_raw));
    assert!(bar.selection.cards.is_empty() && bar.numbers.is_empty());
    bar.selection.hud_click(&mut h, 3, click(1), &world);
    assert_eq!((h.orders, h.selected.len()), (1, 0));
}
