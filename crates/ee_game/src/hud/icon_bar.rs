//! Selection and cargo icons. The HUD collects the current buttons and health
//! on the UI thread, then resolves the buttons to atlas entries before publishing.
//! The old drawing and capture operations are used only for replay comparison.

use ee_iced::UnitIconClick;

#[cfg(not(test))]
pub(crate) use crate::hud::icon_bar_ffi::Bar::{self, HudInput};

use ee_sim::ids::{SavedUnitId, UnitHandle};

#[cfg(test)]
mod replay;

/// A transient selection reference. Only a saved ID may cross into an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IconUnit(pub UnitHandle);

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UnitClass {
    pub transport: bool,
    pub air_base: bool,
    pub paratrooper_bomber: bool,
    pub family: i64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Sound {
    Press,
    Collect,
}

#[derive(Debug)]
pub(crate) enum Order {
    Select(SavedUnitId),
    Remove(SavedUnitId),
    Unload { transport: SavedUnitId, cargo: SavedUnitId },
    Scramble { aircraft: SavedUnitId, tile: (i32, i32) },
}

/// The card a mod puts a unit on: units for which the same handler gave the same number share one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Card {
    pub by: Option<usize>,
    pub number: i32,
}

impl Card {
    /// A unit with a card of its own.
    pub(crate) const OWN: Card = Card { by: None, number: -1 };
}

/// The cards of the selected units: a unit is asked about once, as long as it stays selected.
pub(crate) type CardsAsked = std::collections::BTreeMap<SavedUnitId, Card>;

/// The most icons shown; the "no icon" index.
const MAX_ICONS: usize = 35;
const NO_ICON: i32 = 100;
/// The button (none) and the health of a unit that is gone.
pub(crate) const UNKNOWN_ICON: (i64, f32) = (0, f32::NAN);

/// Live reads use the caller's world throughout a click or refresh. Unit
/// references are resolved before submitting an order to the recorder.
pub(crate) trait IconBarHost {
    fn width(&mut self, world: &ee_sim::World) -> f32;
    fn group_count(&mut self, world: &ee_sim::World) -> usize;
    fn group_unit(&mut self, index: usize, world: &ee_sim::World) -> Option<IconUnit>;
    fn cargo_count(&mut self, unit: IconUnit, world: &ee_sim::World) -> usize;
    fn cargo(&mut self, unit: IconUnit, index: usize, world: &ee_sim::World) -> Option<IconUnit>;
    fn icon(&mut self, unit: IconUnit, world: &ee_sim::World) -> (i64, f32);
    fn id(&mut self, unit: IconUnit, world: &ee_sim::World) -> SavedUnitId;
    fn unit_type(&mut self, unit: IconUnit, world: &ee_sim::World) -> u64;
    fn class(&mut self, unit: IconUnit, world: &ee_sim::World) -> UnitClass;
    fn queued_goal(&mut self, unit: IconUnit, queue: u8, world: &ee_sim::World) -> bool;
    fn no_goals(&mut self, unit: IconUnit, world: &ee_sim::World) -> bool;
    fn tile(&mut self, unit: IconUnit, world: &ee_sim::World) -> (i32, i32);
    fn sound(&mut self, sound: Sound);
    fn send(&mut self, order: Order);
    fn select_these(&mut self, ids: &[i32]);
    /// Whether the mods may put several units on one card
    fn has_cards(&self) -> bool {
        false
    }
    /// The card that the mods put a unit on
    fn card(&mut self, _unit: IconUnit, _world: &ee_sim::World) -> Card {
        Card::OWN
    }
    /// The number on the card of `count` units, less than 0 for none
    fn card_number(&mut self, _first: IconUnit, _count: usize, number: i32, _world: &ee_sim::World) -> i32 {
        number
    }
    #[cfg(test)]
    fn dirty(&mut self);
    #[cfg(test)]
    fn ctrl(&mut self) -> bool;
    #[cfg(test)]
    fn shift(&mut self) -> bool;
}

/// A rectangle as the toolkit's (left, top, right, bottom).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    fn width(&self) -> f32 {
        self.right - self.left
    }
    fn height(&self) -> f32 {
        self.bottom - self.top
    }
    #[cfg(test)]
    fn floats(&self) -> [f32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

/// The bar's state (the C++ class's members past `UIControl`, but the bitmaps).
#[derive(Debug, Default)]
pub struct IconBar {
    /// One button per icon (the units' or the cargo's).
    pub buttons: Vec<i64>,
    /// `buttons` as of the last snapshot (each acquired).
    #[cfg(test)]
    pub copied_buttons: Vec<i64>,
    pub selection: IconSelection,
    #[cfg(test)]
    pub copied_select_icons: Vec<i32>,
    /// Hit points over the maximum per icon.
    pub health: Vec<f32>,
    #[cfg(test)]
    pub copied_health: Vec<f32>,
    /// One icon's rectangle (from the origin).
    pub icon: Rect,
    #[cfg(test)]
    pub copied_icon: Rect,
    /// The step between icons as a fraction of an icon (at most 1).
    pub spacing: f32,
    #[cfg(test)]
    pub copied_spacing: f32,
    /// The number on each card, less than 0 for none. Empty when every unit has its own icon.
    pub(crate) numbers: Vec<i32>,
    pub(crate) asked: CardsAsked,
}

/// Input state shared by the HUD and the original icon bar. No button or bitmap references.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconSelection {
    /// The Shift-collected unit ids and their icon indices.
    pub select_ids: Vec<i32>,
    pub select_icons: Vec<i32>,
    /// The icons are the lone selected transport's cargo.
    pub show_cargo: bool,
    /// Shift is collecting a selection.
    pub selecting: bool,
    /// The units on each card. Empty when every unit has its own icon.
    pub cards: Vec<Vec<i32>>,
}

/// The x86 float to `long` conversion (`cvttss2si`): truncation, `i32::MIN` for NaN and out of range.
#[cfg(test)]
fn cvtt(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

/// The `min` / `max` macros (`a < b ? a : b`, `a > b ? a : b`).
fn mac_min(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}
fn mac_max(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}

impl IconBar {
    /// The constructor's state for a bar `width` x `height`: one icon's rectangle, 1/25 of the bar's width less 24.
    pub fn new(width: f32, height: f32) -> IconBar {
        let icon = Rect { left: 0.0, top: 0.0, right: (width - 25.0 + 1.0) * 0.04, bottom: height };
        IconBar { icon, ..IconBar::default() }
    }

    /// Resolve transient handles immediately. Only visible icons need atlas
    /// entries, but Ctrl-click still acts on the full selection.
    pub(crate) fn snapshot(&self, button_id: impl Fn(i64) -> i32) -> crate::iced_ui::hud::UnitIconBarSnapshot {
        use crate::iced_ui::hud::{LiveUnitIcon, UnitIconBarSnapshot};
        let slots = self
            .buttons
            .iter()
            .take(MAX_ICONS)
            .enumerate()
            .map(|(i, &button)| {
                let hp = self.health.get(i).copied().unwrap_or(1.0);
                LiveUnitIcon {
                    button_id: if button == 0 { -1 } else { button_id(button) },
                    health: if hp.is_finite() { hp.clamp(0.0, 1.0) } else { 0.0 },
                    marked: false,
                    number: self.numbers.get(i).copied().filter(|&n| n >= 0),
                }
            })
            .collect();
        UnitIconBarSnapshot {
            icon_w: self.icon.width().max(0.0),
            icon_h: self.icon.height().max(0.0),
            spacing: self.spacing.clamp(0.05, 1.0),
            slots,
        }
    }
}

impl IconBar {
    /// `Update`: the icons from the selection (or the lone selected transport's cargo), their health, the spacing
    /// that fits up to 35 in the bar; the collected selection dropped; dirty.
    pub(crate) fn update<H: IconBarHost + ?Sized>(&mut self, h: &mut H, world: &ee_sim::World) {
        let count = h.group_count(world);
        let first = if count > 0 { h.group_unit(0, world) } else { None };
        let cargo = first.filter(|_| count == 1).map_or(0, |unit| h.cargo_count(unit, world));
        let shown = if cargo != 0 { cargo } else { count }.min(MAX_ICONS);
        let width = h.width(world);
        self.space(width, shown);
        self.numbers.clear();
        self.selection.cards.clear();
        self.buttons.clear();
        self.health.clear();
        self.selection.select_ids.clear();
        self.selection.select_icons.clear();
        self.selection.show_cargo = false;
        for i in 0..count {
            let unit = h.group_unit(i, world);
            let cargo = unit.filter(|_| count == 1).map(|unit| (unit, h.cargo_count(unit, world)));
            if let Some((unit, cargo @ 1..)) = cargo {
                self.selection.show_cargo = true;
                for j in 0..cargo {
                    let (button, health) = h.cargo(unit, j, world).map_or(UNKNOWN_ICON, |held| h.icon(held, world));
                    self.buttons.push(button);
                    self.health.push(mac_max(mac_min(health, 1.0), 0.0));
                }
            } else {
                let (button, health) = unit.map_or(UNKNOWN_ICON, |unit| h.icon(unit, world));
                self.buttons.push(button);
                self.health.push(health);
            }
        }
        if h.has_cards() && !self.selection.show_cargo {
            self.fold(h, count, world);
            if !self.numbers.is_empty() {
                self.space(width, self.buttons.len().min(MAX_ICONS));
            }
        } else {
            self.asked.clear();
        }
        #[cfg(test)]
        h.dirty();
    }

    /// The step of so many icons in a bar of that width.
    fn space(&mut self, width: f32, shown: usize) {
        let icon = self.icon.width();
        self.spacing = mac_min(1.0, ((width - icon - 25.0 + 1.0) / icon - 1.0) / (shown as f32 - 1.0));
    }

    /// Puts the units that the mods have on one card on the icon of the first of them, with the average of their
    /// health. Nothing changes when no card has two units.
    fn fold<H: IconBarHost + ?Sized>(&mut self, h: &mut H, count: usize, world: &ee_sim::World) {
        struct Pile {
            card: Card,
            first: IconUnit,
            button: i64,
            health: f32,
            units: Vec<i32>,
        }
        let mut asked = CardsAsked::new();
        let mut piles: Vec<Pile> = Vec::new();
        for i in 0..count {
            let Some(unit) = h.group_unit(i, world) else { return };
            let id = h.id(unit, world);
            let card = self.asked.get(&id).copied().unwrap_or_else(|| h.card(unit, world));
            asked.insert(id, card);
            let (button, health, id) = (self.buttons[i], self.health[i], id.raw() as i32);
            match piles.iter_mut().find(|pile| card.number >= 0 && pile.card == card) {
                Some(pile) => {
                    pile.health += health;
                    pile.units.push(id);
                }
                None => piles.push(Pile { card, first: unit, button, health, units: vec![id] }),
            }
        }
        self.asked = asked;
        if piles.len() == count {
            return;
        }
        self.buttons = piles.iter().map(|pile| pile.button).collect();
        self.health = piles.iter().map(|pile| pile.health / pile.units.len() as f32).collect();
        for pile in piles {
            let units = pile.units.len();
            let own = if units > 1 { units as i32 } else { -1 };
            self.numbers.push(h.card_number(pile.first, units, own, world));
            self.selection.cards.push(pile.units);
        }
    }
}

impl IconSelection {
    /// The selected units, and their ids.
    fn selected<H: IconBarHost + ?Sized>(h: &mut H, world: &ee_sim::World) -> Vec<(IconUnit, i32)> {
        let units: Vec<_> = (0..h.group_count(world)).filter_map(|i| h.group_unit(i, world)).collect();
        units.into_iter().map(|unit| (unit, h.id(unit, world).raw() as i32)).collect()
    }

    /// The units of a card that are still selected.
    fn on_card<H: IconBarHost + ?Sized>(
        &self,
        h: &mut H,
        index: usize,
        world: &ee_sim::World,
    ) -> Option<Vec<(IconUnit, i32)>> {
        let card = self.cards.get(index)?;
        let mut units = Self::selected(h, world);
        units.retain(|(_, id)| card.contains(id));
        Some(units)
    }

    fn unit<H: IconBarHost + ?Sized>(&self, h: &mut H, index: usize, world: &ee_sim::World) -> Option<IconUnit> {
        if !self.cards.is_empty() {
            return self.on_card(h, index, world)?.first().map(|&(unit, _)| unit);
        }
        if index == NO_ICON as usize {
            return None;
        }
        let count = h.group_count(world);
        if count == 0 {
            return None;
        }
        let first = h.group_unit(0, world);
        let carrier = first.filter(|_| self.show_cargo);
        if let Some(first) = carrier.filter(|&first| index < h.cargo_count(first, world)) {
            h.cargo(first, index, world)
        } else if index < count {
            h.group_unit(index, world)
        } else {
            None
        }
    }

    /// The HUD has already resolved the icon, even for overlapping slots. Ignore a stale
    /// index after the selection shrinks. Replay performs the historical hit test independently.
    pub(crate) fn hud_click<H: IconBarHost + ?Sized>(
        &mut self,
        h: &mut H,
        count: usize,
        click: UnitIconClick,
        sim_world: &ee_sim::World,
    ) {
        if click.slot >= count.min(MAX_ICONS) {
            return;
        }
        if click.right_button {
            self.right_click(h, click.slot as i32, sim_world);
        } else {
            self.left_click(h, count, click.slot as i32, Some(click), sim_world);
        }
    }

    fn left_click<H: IconBarHost + ?Sized>(
        &mut self,
        h: &mut H,
        count: usize,
        index: i32,
        click: Option<UnitIconClick>,
        sim_world: &ee_sim::World,
    ) {
        let Some(unit) = self.unit(h, index as usize, sim_world) else { return };
        let first = h.group_unit(0, sim_world);
        if self.show_cargo {
            let Some(first) = first else { return };
            let class = h.class(first, sim_world);
            if class.transport {
                let transport = h.id(first, sim_world);
                let cargo = h.id(unit, sim_world);
                h.sound(Sound::Press);
                h.send(Order::Unload { transport, cargo });
            } else if class.air_base {
                let aircraft = h.class(unit, sim_world);
                use ee_sim::unit_ids::EEUnitFamily as Family;
                let scrambled = [
                    Family::kUnitFamilyAircraft,
                    Family::kUnitFamilySpaceFighter,
                    Family::kUnitFamilyBomber,
                    Family::kUnitFamilyAtomicBomber,
                ];
                let family = scrambled.into_iter().find(|&family| aircraft.family == family as i64);
                let queue = match family {
                    Some(Family::kUnitFamilyAircraft | Family::kUnitFamilySpaceFighter) => Some(1),
                    Some(Family::kUnitFamilyBomber) if !aircraft.paratrooper_bomber => Some(2),
                    Some(Family::kUnitFamilyAtomicBomber) => Some(3),
                    _ => None,
                };
                if !queue.is_some_and(|q| h.queued_goal(first, q, sim_world)) && h.no_goals(unit, sim_world) {
                    let aircraft = h.id(unit, sim_world);
                    let tile = h.tile(first, sim_world);
                    h.sound(Sound::Press);
                    h.send(Order::Scramble { aircraft, tile });
                }
            }
            return;
        }
        #[cfg(test)]
        let ctrl = click.map_or_else(|| h.ctrl(), |c| c.ctrl);
        #[cfg(not(test))]
        let ctrl = click.is_some_and(|c| c.ctrl);
        if ctrl {
            let ty = h.unit_type(unit, sim_world);
            // (a card may have units of several types)
            let on_cards = (!self.cards.is_empty()).then(|| Self::selected(h, sim_world));
            let mut ids = Vec::new();
            for i in 0..on_cards.as_ref().map_or(count, Vec::len) {
                let other = match &on_cards {
                    Some(units) => Some(units[i].0),
                    None => self.unit(h, i, sim_world),
                };
                if let Some(other) = other {
                    if h.unit_type(other, sim_world) == ty {
                        ids.push(h.id(other, sim_world).raw() as i32);
                    }
                }
            }
            h.sound(Sound::Press);
            h.select_these(&ids);
            return;
        }
        #[cfg(test)]
        let collect = self.selecting || click.map_or_else(|| h.shift(), |c| c.shift);
        #[cfg(not(test))]
        let collect = self.selecting || click.is_some_and(|c| c.shift);
        let id = h.id(unit, sim_world);
        let card = self.on_card(h, index as usize, sim_world);
        let card = card.map(|units| units.into_iter().map(|(_, id)| id).collect::<Vec<_>>());
        if collect {
            self.selecting = true;
            self.select_ids.extend(card.unwrap_or_else(|| vec![id.raw() as i32]));
            self.select_icons.push(index);
            h.sound(Sound::Collect);
            #[cfg(test)]
            h.dirty();
        } else {
            h.sound(Sound::Press);
            match card {
                Some(ids) => h.select_these(&ids),
                None => h.send(Order::Select(id)),
            }
        }
    }

    fn right_click<H: IconBarHost + ?Sized>(&mut self, h: &mut H, index: i32, world: &ee_sim::World) {
        let Some(unit) = self.unit(h, index as usize, world) else { return };
        if let Some(card) = self.cards.get(index as usize) {
            let mut rest = Self::selected(h, world);
            rest.retain(|(_, id)| !card.contains(id));
            h.select_these(&rest.into_iter().map(|(_, id)| id).collect::<Vec<_>>());
            h.sound(Sound::Press);
            return;
        }
        let order = if self.show_cargo {
            let Some(first) = h.group_unit(0, world).filter(|&first| h.class(first, world).transport) else { return };
            Order::Unload { transport: h.id(first, world), cargo: h.id(unit, world) }
        } else {
            Order::Remove(h.id(unit, world))
        };
        h.send(order);
        h.sound(Sound::Press);
    }

    /// Finish the collection on Shift release, even when the cursor does not move.
    pub(crate) fn finish<H: IconBarHost + ?Sized>(&mut self, h: &mut H) {
        if !self.selecting {
            return;
        }
        self.selecting = false;
        h.select_these(&self.select_ids);
        self.select_ids.clear();
        self.select_icons.clear();
    }
}

#[cfg(test)]
mod cards_tests;
#[cfg(test)]
mod golden;
