//! The civilization builder's list box whole (the original `EECBUIListBox.cpp`): the lines of upgrades kept sorted
//! (the special powers first, then case-insensitively), a heading per category with upgrades, the selection kept on
//! upgrade lines, the points recomputed as the edited civilization's costs or refunds. The original's lines were
//! texts with a '/' between their values. The lists are the model-backed screens' ([`CivListBox`], the civilization
//! choice's and the builder's; the screens draw them); the strings and the upgrades' levels and costs come from a
//! [`CivCatalog`].

use core::cmp::Ordering;

use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::{CivCatalog, LevelValues};
use ee_base::string_ids::IDS_SPECIAL_POWERS;
use ee_sim::ids::CivUpgrade;

/// A line of a list with headings.
pub trait ListLine {
    /// A heading cannot be selected.
    fn is_heading(&self) -> bool;
}

/// A line of the builder's lists and of the civilization choice's upgrades.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpgradeLine {
    /// The heading of a category, with what each upgrade of it already picked adds to the next one's price.
    Category {
        name: Vec<u8>,
        cost: i32,
    },
    Upgrade(UpgradeEntry),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeEntry {
    /// The category's name in the player's language, as its heading has it.
    pub category: Vec<u8>,
    pub name: Vec<u8>,
    /// The bonus in percent.
    pub bonus: i32,
    pub upgrade: CivUpgrade,
    /// The category's.
    pub cost: i32,
    /// The price, or the refund.
    pub points: i32,
    /// The value as the list shows it.
    pub value: Vec<u8>,
}

impl ListLine for UpgradeLine {
    fn is_heading(&self) -> bool {
        matches!(self, UpgradeLine::Category { .. })
    }
}

impl UpgradeLine {
    fn category(&self) -> &[u8] {
        match self {
            UpgradeLine::Category { name, .. } => name,
            UpgradeLine::Upgrade(entry) => &entry.category,
        }
    }

    fn entry(&self) -> Option<&UpgradeEntry> {
        match self {
            UpgradeLine::Category { .. } => None,
            UpgradeLine::Upgrade(entry) => Some(entry),
        }
    }

    pub fn upgrade(&self) -> Option<CivUpgrade> {
        self.entry().map(|entry| entry.upgrade)
    }

    fn is_upgrade_of(&self, category: &[u8]) -> bool {
        !self.is_heading() && self.category() == category
    }
}

/// A line of the list of premade civilizations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CivilizationLine {
    Era(Vec<u8>),
    Civilization(Vec<u8>),
}

impl ListLine for CivilizationLine {
    fn is_heading(&self) -> bool {
        matches!(self, CivilizationLine::Era(_))
    }
}

use ee_base::plat_core::utf8;

use ee_base::ustring::until_nul as before_nul;

fn lower(text: &[u8]) -> Vec<u8> {
    let mut b = text.to_vec();
    utf8::map_in_place(&mut b[..before_nul(text).len()], utf8::fold);
    b
}

/// The first `count` characters, stopping at the first NUL.
fn prefix(text: &[u8], count: usize) -> &[u8] {
    &text[..utf8::bytes_of_chars(before_nul(text), count)]
}

/// Two texts compared with the case folded (`PlatMbsICmp`: the list boxes' alphabetical order).
pub fn compare_no_case(left: &[u8], right: &[u8]) -> Ordering {
    utf8::compare_folded(left, right)
}

/// Two names in a line's order: a name goes after a longer one that starts with it and a space, as the original
/// compared its lines whole, with a '/' after each name.
fn compare_names(left: &[u8], right: &[u8]) -> Ordering {
    let ended = |name: &[u8]| [before_nul(name), b"/"].concat();
    compare_no_case(&ended(left), &ended(right))
}

/// `EECBLineSorter`: the special powers first (the lines whose category starts with that name, both lowered), then
/// by category, a category's heading before its upgrades, and by name. Upgrades of one name (some languages have
/// them) go by the digits of their bonus and their number. `special` is the name as the language gives it.
pub fn line_order(special: &[u8], left: &UpgradeLine, right: &UpgradeLine) -> Ordering {
    let start = lower(special);
    let is_special = |line: &UpgradeLine| prefix(&lower(line.category()), char_count(special)) == start.as_slice();
    let number = |entry: &UpgradeEntry| entry.upgrade.to_record().to_string();
    is_special(right)
        .cmp(&is_special(left))
        .then_with(|| compare_names(left.category(), right.category()))
        .then_with(|| right.is_heading().cmp(&left.is_heading()))
        .then_with(|| match (left.entry(), right.entry()) {
            (Some(left), Some(right)) => compare_names(&left.name, &right.name)
                .then_with(|| left.bonus.to_string().cmp(&right.bonus.to_string()))
                .then_with(|| number(left).cmp(&number(right))),
            _ => Ordering::Equal,
        })
}

/// The characters of a UTF-8 text (`UWideString::GetLength`).
fn char_count(text: &[u8]) -> usize {
    utf8::char_len(before_nul(text))
}

/// `AddLine`: a line, and its category's heading when that is new, sorted.
pub fn add_line<H: CivCatalog>(h: &mut H, l: &mut CivListBox<UpgradeLine>, line: UpgradeLine) {
    let heading = line.entry().filter(|entry| find_category(l, &entry.category).is_none()).map(heading_of);
    l.lines.push(line);
    l.lines.extend(heading);
    sort_lines(h, l);
}

fn heading_of(entry: &UpgradeEntry) -> UpgradeLine {
    UpgradeLine::Category { name: entry.category.clone(), cost: entry.cost }
}

/// `ChangeSelectionIndex`: in upgrade-only mode a header passes the selection to the nearest upgrade line in the
/// direction of travel (none with auto select); with that mode off the selection is reset.
pub fn change_selection<L: ListLine>(l: &mut CivListBox<L>, index: u32, fire: bool) {
    if !l.upgrades_only {
        reset_selection(l);
        return;
    }
    if is_entry(l, index) {
        l.select(index, fire);
        return;
    }
    if l.auto_select {
        return;
    }
    let current = l.current().unwrap_or(0);
    // the direction of travel first (the original's long loops from index + 1 and index - 1)
    let step = if current < index { 1 } else { -1 };
    let index = index as i32 as i64;
    if !search(l, index + step, step, fire) {
        search(l, index - step, -step, fire);
    }
}

/// The first upgrade line from `from` in the direction `step` selected; false when there is none.
fn search<L: ListLine>(l: &mut CivListBox<L>, from: i64, step: i64, fire: bool) -> bool {
    let mut i = from;
    // (the backward loop is bounded by 0 only: a line past the end is no upgrade line)
    while i >= 0 && (step < 0 || i < l.lines.len() as i64) {
        if is_entry(l, i as u32) {
            l.select(i as u32, fire);
            return true;
        }
        i += step;
    }
    false
}

/// `SetUpgrades`: the list rebuilt from upgrades (a formatted line each, a header per category), sorted, the
/// points recomputed (`buy`: costs, else refunds).
pub fn set_upgrades<H: CivCatalog>(
    h: &mut H,
    l: &mut CivListBox<UpgradeLine>,
    upgrades: &[CivUpgrade],
    buy: bool,
    sim_world: &ee_sim::World,
) {
    l.delete_all();
    for &u in upgrades {
        let Some(entry) = format_upgrade(h, u, buy, 0, sim_world) else { continue };
        let heading = find_category(l, &entry.category).is_none().then(|| heading_of(&entry));
        l.lines.push(UpgradeLine::Upgrade(entry));
        l.lines.extend(heading);
    }
    sort_lines(h, l);
    reformat(h, l, buy, sim_world);
}

/// `DeleteLine`: a line deleted, its category's header with it when no upgrade of that category is left.
pub fn delete_line(l: &mut CivListBox<UpgradeLine>, index: u32) {
    let Some(category) = l.lines.get(index as usize).map(|line| line.category().to_vec()) else { return };
    l.delete(index);
    if !l.lines.iter().any(|line| line.is_upgrade_of(&category)) {
        if let Some(heading) = find_category(l, &category) {
            l.delete(heading as u32);
        }
    }
}

/// `ReformatUpgrades`: every upgrade line formatted again with its cost (`buy`) or refund given its place in its
/// category.
pub fn reformat<H: CivCatalog>(h: &mut H, l: &mut CivListBox<UpgradeLine>, buy: bool, sim_world: &ee_sim::World) {
    let mut index = 0;
    for line in &mut l.lines {
        match line {
            UpgradeLine::Category { .. } => index = 0,
            UpgradeLine::Upgrade(entry) => {
                if let Some(new) = format_upgrade(h, entry.upgrade, buy, index, sim_world) {
                    *entry = new;
                }
                index += 1;
            }
        }
    }
}

/// `FormatUpgrade`: an upgrade's line, the points its cost (`buy`) or its refund less the
/// category's cost per place before it; `None` for an upgrade without a level or names.
pub fn format_upgrade<H: CivCatalog>(
    h: &mut H,
    upgrade: CivUpgrade,
    buy: bool,
    index: i32,
    sim_world: &ee_sim::World,
) -> Option<UpgradeEntry> {
    let LevelValues { value, bonus } = h.level(upgrade, sim_world).filter(|l| l.value != 0.0)?;
    let cost = h.extra_cost(upgrade, sim_world);
    let name_id = h.category_name_id(upgrade.category(), sim_world)?;
    let category_name = h.string(name_id).found()?;
    let points = h.edited().map_or(0, |e| {
        if buy {
            e.cost(h, upgrade, sim_world)
        } else {
            e.refund(h, upgrade, sim_world).wrapping_sub(cost.wrapping_mul(index))
        }
    });
    let name_id = h.level_name_id(upgrade.level(), sim_world);
    let upgrade_name = h.string(name_id);
    let value_text = h.percent(value * 100.0);
    Some(UpgradeEntry {
        category: category_name,
        name: upgrade_name.found()?,
        bonus: (bonus * 100.0) as i32,
        upgrade,
        cost,
        points,
        value: value_text,
    })
}

/// `FindCategory`: the heading of a category.
pub fn find_category(l: &CivListBox<UpgradeLine>, category: &[u8]) -> Option<usize> {
    l.lines.iter().position(|line| line.is_heading() && line.category() == category)
}

/// `IsUpgradeAt`: whether the line at `index` is there and no heading.
pub fn is_entry<L: ListLine>(l: &CivListBox<L>, index: u32) -> bool {
    l.lines.get(index as usize).is_some_and(|line| !line.is_heading())
}

/// `FindUpgrade`: the line of an upgrade.
pub fn find_upgrade(l: &CivListBox<UpgradeLine>, upgrade: CivUpgrade) -> Option<u32> {
    l.lines.iter().position(|line| line.upgrade() == Some(upgrade)).map(|i| i as u32)
}

/// What the selection of an upgrade list is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectedLine {
    /// Nothing is selected, or the first line.
    None,
    Heading,
    Upgrade(CivUpgrade),
}

/// `GetSelectedUpgrade`.
pub fn selected_line(l: &CivListBox<UpgradeLine>) -> SelectedLine {
    let Some(selection) = l.current().filter(|&s| s != 0) else { return SelectedLine::None };
    let upgrade = l.lines.get(selection as usize).and_then(UpgradeLine::upgrade);
    upgrade.map_or(SelectedLine::Heading, SelectedLine::Upgrade)
}

/// `SetUpgradesExcept`: every upgrade but the excluded ones, at their costs.
pub fn set_upgrades_except<H: CivCatalog>(
    h: &mut H,
    l: &mut CivListBox<UpgradeLine>,
    excluded: &[CivUpgrade],
    sim_world: &ee_sim::World,
) {
    let mut upgrades = h.upgrades(sim_world);
    upgrades.retain(|u| !excluded.contains(u));
    set_upgrades(h, l, &upgrades, true, sim_world);
}

/// `SetCivilizationUpgrades`: the civilization's upgrades, at their refunds.
pub fn set_civilization_upgrades<H: CivCatalog>(
    h: &mut H,
    l: &mut CivListBox<UpgradeLine>,
    upgrades: &[CivUpgrade],
    sim_world: &ee_sim::World,
) {
    set_upgrades(h, l, upgrades, false, sim_world);
}

/// `ResetSelection`: line 0 selected without an event.
pub fn reset_selection<L>(l: &mut CivListBox<L>) {
    l.select(0, false);
}

/// `SortLines`: the lines sorted when sorting is on.
fn sort_lines<H: CivCatalog>(h: &mut H, l: &mut CivListBox<UpgradeLine>) {
    if l.sort {
        // (the name even when the language lacks it: what the lookup left)
        let special = h.string(IDS_SPECIAL_POWERS).text;
        l.lines.sort_by(|a, b| line_order(&special, a, b));
    }
}

#[cfg(test)]
pub(crate) mod tests;
