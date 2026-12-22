//! The civilization builder's list box whole (the original `EECBUIListBox.cpp`): its lines are '/'-separated
//! tokens, an upgrade "category/name/bonus/id/cost/points/value text" or a category's header
//! "category/cost/Category"; the lines kept sorted (the special powers first, then case-insensitively), a header per
//! category with upgrades, the selection kept on upgrade lines, the points recomputed as the edited civilization's
//! costs or refunds. The lists are the model-backed screens' ([`CivListBox`], the civilization choice's and the
//! builder's; the screens draw them); the strings and the upgrades' levels and costs come from a [`CivCatalog`].

use core::cmp::Ordering;

use crate::civilization::civ_list_state::CivListBox;
use crate::civilization::civ_whole::{editable, CivCatalog, LevelValues, IDS_SPECIAL_POWERS};

/// The tokens of a line.
pub const TOKEN_CATEGORY: usize = 0;
pub const TOKEN_NAME: usize = 1;
pub const TOKEN_BONUS: usize = 2;
pub const TOKEN_UPGRADE: usize = 3;
pub const TOKEN_COST: usize = 4;
pub const TOKEN_POINTS: usize = 5;
pub const TOKEN_VALUE: usize = 6;

const SEPARATOR: u8 = b'/';
const CATEGORY: &[u8] = b"Category";

/// `GetToken`: the token at `index` of a '/'-separated line (empty tokens skipped, as `UWideString::Tokenize`).
pub fn token(line: &[u8], index: usize) -> Option<Vec<u8>> {
    line.split(|&b| b == SEPARATOR).filter(|t| !t.is_empty()).nth(index).map(<[u8]>::to_vec)
}

/// `sscanf(token, "%lu")`: white space, a sign, at least one digit (an unsigned long wraps).
pub fn scan_unsigned(text: &[u8]) -> Option<u32> {
    let mut i = 0;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let negative = i < text.len() && text[i] == b'-';
    if i < text.len() && (text[i] == b'-' || text[i] == b'+') {
        i += 1;
    }
    let start = i;
    let mut value: u32 = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        value = value.wrapping_mul(10).wrapping_add((text[i] - b'0') as u32);
        i += 1;
    }
    if i == start {
        return None;
    }
    Some(if negative { value.wrapping_neg() } else { value })
}

/// `GetNumber`: the token at `index` as an unsigned number.
pub fn number(line: &[u8], index: usize) -> Option<u32> {
    token(line, index).and_then(|t| scan_unsigned(&t))
}

/// `IsUpgradeLine`: the line has an upgrade token.
pub fn is_upgrade_line(line: &[u8]) -> bool {
    token(line, TOKEN_UPGRADE).is_some()
}

/// A category's header line.
pub fn header(category: &[u8], cost: &[u8]) -> Vec<u8> {
    let mut out = category.to_vec();
    out.push(SEPARATOR);
    out.extend_from_slice(cost);
    out.push(SEPARATOR);
    out.extend_from_slice(CATEGORY);
    out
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

fn mbs_icmp(left: &[u8], right: &[u8]) -> i32 {
    utf8::compare_folded(before_nul(left), before_nul(right))
}

/// Two texts compared with the case folded (`PlatMbsICmp`: the list boxes' alphabetical order).
pub fn compare_no_case(left: &[u8], right: &[u8]) -> Ordering {
    mbs_icmp(left, right).cmp(&0)
}

/// `EECBLineSorter`: whether `left` goes before `right`: the lines that start with the special powers' name
/// (both lowered, the name's character count compared) first, then case-insensitively. `special` is the name as the
/// language gives it.
pub fn line_less(special: &[u8], left: &[u8], right: &[u8]) -> bool {
    let unassigned = lower(special);
    let count = char_count(special);
    let l_special = prefix(&lower(left), count) == unassigned.as_slice();
    let r_special = prefix(&lower(right), count) == unassigned.as_slice();
    if l_special && !r_special {
        true
    } else if !l_special && r_special {
        false
    } else {
        mbs_icmp(left, right) < 0
    }
}

/// [`line_less`] as an order.
pub fn line_order(special: &[u8], left: &[u8], right: &[u8]) -> Ordering {
    if line_less(special, left, right) {
        Ordering::Less
    } else if line_less(special, right, left) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// The characters of a UTF-8 text (`UWideString::GetLength`).
fn char_count(text: &[u8]) -> usize {
    utf8::char_len(before_nul(text))
}

/// The lines sorted by [`line_order`] (no two lines of a list compare equal: their upgrades or categories differ,
/// so this stable sort orders them as the original's `std::sort`).
pub fn sorted(special: &[u8], lines: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out = lines.to_vec();
    out.sort_by(|a, b| line_order(special, a, b));
    out
}

// ---------------------------------------------------------------------------------------------- the list's

/// `GetNumber`'s reading of a token into a value the caller already has: a missing token clears it, one that does
/// not scan leaves it. Whether it was read.
fn read_number(line: &[u8], index: usize, value: &mut u32) -> bool {
    let Some(t) = token(line, index) else {
        *value = 0;
        return false;
    };
    let scanned = scan_unsigned(&t);
    if let Some(v) = scanned {
        *value = v;
    }
    scanned.is_some()
}

/// `AddCategory`: the header of an upgrade line's category, once (then sorted).
pub fn add_category<H: CivCatalog>(h: &mut H, l: &mut CivListBox, line: &[u8]) -> bool {
    let Some(category) = token(line, TOKEN_CATEGORY) else { return false };
    if find_category(l, &category).is_some() {
        return false;
    }
    let Some(cost) = token(line, TOKEN_COST) else { return false };
    l.lines.push(header(&category, &cost));
    sort_lines(h, l);
    true
}

/// `AddLine`: a line (and its category's header when new), sorted.
pub fn add_line<H: CivCatalog>(h: &mut H, l: &mut CivListBox, line: &[u8]) {
    l.lines.push(line.to_vec());
    if !add_category(h, l, line) {
        sort_lines(h, l);
    }
}

/// `ChangeSelectionIndex`: in upgrade-only mode a header passes the selection to the nearest upgrade line in the
/// direction of travel (none with auto select); with that mode off the selection is reset.
pub fn change_selection(l: &mut CivListBox, index: u32, fire: bool) {
    if !l.upgrades_only {
        reset_selection(l);
        return;
    }
    if is_upgrade_at(l, index).is_some() {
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
fn search(l: &mut CivListBox, from: i64, step: i64, fire: bool) -> bool {
    let mut i = from;
    // (the backward loop is bounded by 0 only: a line past the end is no upgrade line)
    while i >= 0 && (step < 0 || i < l.lines.len() as i64) {
        if is_upgrade_at(l, i as u32).is_some() {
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
    l: &mut CivListBox,
    upgrades: &[u32],
    buy: bool,
    sim_world: &ee_sim::World,
) {
    l.delete_all();
    let mut categories: Vec<Vec<u8>> = Vec::new();
    for &u in upgrades {
        let Some(line) = format_upgrade(h, u, buy, 0, sim_world) else { continue };
        l.lines.push(line.clone());
        let Some(category) = token(&line, TOKEN_CATEGORY) else { continue };
        if categories.contains(&category) {
            continue;
        }
        let Some(cost) = token(&line, TOKEN_COST) else { continue };
        l.lines.push(header(&category, &cost));
        categories.push(category);
    }
    sort_lines(h, l);
    reformat(h, l, buy, sim_world);
}

/// `DeleteLine`: a line deleted, its category's header with it when no upgrade of that category is left.
pub fn delete_line(l: &mut CivListBox, index: u32) {
    let Some(category) = l.lines.get(index as usize).and_then(|line| token(line, TOKEN_CATEGORY)) else { return };
    l.delete(index);
    remove_category_if_empty(l, &category);
}

/// `ReformatUpgrades`: every upgrade line formatted again with its cost (`buy`) or refund given its place in its
/// category.
pub fn reformat<H: CivCatalog>(h: &mut H, l: &mut CivListBox, buy: bool, sim_world: &ee_sim::World) {
    let mut index = 0;
    for line in &mut l.lines {
        if !is_upgrade_line(line) {
            index = 0;
            continue;
        }
        if let Some(u) = number(line, TOKEN_UPGRADE) {
            if let Some(new) = format_upgrade(h, u, buy, index, sim_world) {
                *line = new;
            }
            index += 1;
        }
    }
}

/// `FormatUpgrade`: "category/name/bonus/id/cost/points/value", the points its cost (`buy`) or its refund less the
/// category's cost per place before it; `None` for an upgrade without a level or names.
pub fn format_upgrade<H: CivCatalog>(
    h: &mut H,
    upgrade: u32,
    buy: bool,
    index: i32,
    sim_world: &ee_sim::World,
) -> Option<Vec<u8>> {
    let (category, level) = (upgrade >> 16, upgrade & 0xffff);
    let LevelValues { value, bonus } = h.level(upgrade, sim_world).filter(|l| l.value != 0.0)?;
    let cost = h.extra_cost(upgrade, sim_world);
    let name_id = h.category_name_id(category, sim_world)?;
    let category_name = h.string(name_id).found()?;
    let points = editable().map_or(0, |e| {
        if buy {
            e.cost(h, upgrade, sim_world)
        } else {
            e.refund(h, upgrade, sim_world).wrapping_sub(cost.wrapping_mul(index))
        }
    });
    let name_id = h.level_name_id(level, sim_world);
    let upgrade_name = h.string(name_id);
    let value_text = h.percent(value * 100.0);
    let mut out = category_name;
    for part in [
        upgrade_name.found()?,
        ((bonus * 100.0) as i32).to_string().into_bytes(),
        (upgrade as i32).to_string().into_bytes(),
        cost.to_string().into_bytes(),
        points.to_string().into_bytes(),
        value_text,
    ] {
        out.push(SEPARATOR);
        out.extend_from_slice(&part);
    }
    Some(out)
}

/// `FindCategory`: the header line of a category.
pub fn find_category(l: &CivListBox, category: &[u8]) -> Option<usize> {
    l.lines.iter().position(|line| {
        token(line, TOKEN_BONUS).as_deref() == Some(CATEGORY)
            && token(line, TOKEN_CATEGORY).as_deref() == Some(category)
    })
}

/// `IsUpgradeAt`: the line at `index` when it is an upgrade line.
pub fn is_upgrade_at(l: &CivListBox, index: u32) -> Option<&[u8]> {
    l.lines.get(index as usize).map(Vec::as_slice).filter(|line| is_upgrade_line(line))
}

/// `FindUpgrade`: the line of an upgrade.
pub fn find_upgrade(l: &CivListBox, upgrade: u32) -> Option<u32> {
    l.lines.iter().position(|line| number(line, TOKEN_UPGRADE) == Some(upgrade)).map(|i| i as u32)
}

/// An upgrade line's numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectedUpgrade {
    pub upgrade: u32,
    pub bonus: u32,
    pub cost: u32,
}

/// `GetSelectedUpgrade`: the selected line's upgrade, bonus and cost; `None` without a selection or on the first
/// line. A line that does not read whole keeps `init` for what it lacks (the original's out parameters were left as
/// they were).
pub fn selected_upgrade(l: &CivListBox, init: SelectedUpgrade) -> Option<SelectedUpgrade> {
    let selection = l.current().filter(|&s| s != 0)?;
    let mut out = init;
    if let Some(line) = l.lines.get(selection as usize) {
        if let Some(u) = number(line, TOKEN_UPGRADE) {
            out.upgrade = u;
            if read_number(line, TOKEN_BONUS, &mut out.bonus) {
                read_number(line, TOKEN_COST, &mut out.cost);
            }
        }
    }
    Some(out)
}

/// `SetUpgradesExcept`: every upgrade but the excluded ones, at their costs.
pub fn set_upgrades_except<H: CivCatalog>(h: &mut H, l: &mut CivListBox, excluded: &[u32], sim_world: &ee_sim::World) {
    let mut upgrades = h.upgrades(sim_world);
    upgrades.retain(|u| !excluded.contains(u));
    set_upgrades(h, l, &upgrades, true, sim_world);
}

/// `SetCivilizationUpgrades`: the civilization's upgrades, at their refunds.
pub fn set_civilization_upgrades<H: CivCatalog>(
    h: &mut H,
    l: &mut CivListBox,
    upgrades: &[u32],
    sim_world: &ee_sim::World,
) {
    set_upgrades(h, l, upgrades, false, sim_world);
}

/// `RemoveCategory`: the first line of a category (its header) deleted.
fn remove_category(l: &mut CivListBox, category: &[u8]) {
    let header = l.lines.iter().position(|line| token(line, TOKEN_CATEGORY).as_deref() == Some(category));
    if let Some(i) = header {
        l.delete(i as u32);
    }
}

/// `RemoveCategoryIfEmpty`: a category's header removed when no upgrade of it is left.
fn remove_category_if_empty(l: &mut CivListBox, category: &[u8]) {
    let used = |line: &Vec<u8>| is_upgrade_line(line) && token(line, TOKEN_CATEGORY).as_deref() == Some(category);
    if !l.lines.iter().any(used) {
        remove_category(l, category);
    }
}

/// `ResetSelection`: line 0 selected without an event.
pub fn reset_selection(l: &mut CivListBox) {
    l.select(0, false);
}

/// `SortLines`: the lines sorted when sorting is on.
pub fn sort_lines<H: CivCatalog>(h: &mut H, l: &mut CivListBox) {
    if l.sort {
        // (the name even when the language lacks it: what the lookup left)
        let special = h.string(IDS_SPECIAL_POWERS).text;
        l.lines = sorted(&special, &l.lines);
    }
}

#[cfg(test)]
mod tests;
