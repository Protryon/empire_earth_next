//! The list box's tests: the names' order, the lines' order, and the list's operations over the builder's fake catalog
//! (`civ_whole::tests::Fake`).

use super::*;
use crate::civilization::civ_whole::tests::Fake;

pub(crate) fn heading(name: &str, cost: i32) -> UpgradeLine {
    UpgradeLine::Category { name: name.into(), cost }
}

/// An upgrade that costs `points`, the first of its category.
pub(crate) fn upgrade(category: &str, name: &str, bonus: i32, id: u32, points: i32, value: &str) -> UpgradeLine {
    let (category, name, value) = (category.into(), name.into(), value.into());
    UpgradeLine::Upgrade(UpgradeEntry {
        category,
        name,
        bonus,
        upgrade: CivUpgrade::from_record(id),
        cost: points,
        points,
        value,
    })
}

/// A line as the original's text.
pub(crate) fn original_text(line: &UpgradeLine) -> String {
    let text = String::from_utf8_lossy;
    match line {
        UpgradeLine::Category { name, cost } => format!("{}/{cost}/Category", text(name)),
        UpgradeLine::Upgrade(e) => {
            let numbers = format!("{}/{}/{}/{}", e.bonus, e.upgrade.to_record().cast_signed(), e.cost, e.points);
            format!("{}/{}/{numbers}/{}", text(&e.category), text(&e.name), text(&e.value))
        }
    }
}

fn lines_of(l: &CivListBox<UpgradeLine>) -> Vec<String> {
    l.lines.iter().map(original_text).collect()
}

#[test]
fn list_text_stops_at_nul_and_counts_stray_bytes_as_characters() {
    let text = b"A\xc3\x89\xff\0TAIL";
    assert_eq!(char_count(text), 3);
    assert_eq!(prefix(text, 2), b"A\xc3\x89");
    assert_eq!(prefix(text, 8), b"A\xc3\x89\xff");
    assert_eq!(lower(text), b"a\xc3\xa9\xff\0TAIL");
    assert_eq!(compare_no_case(text, b"a\xc3\xa9\xff"), Ordering::Equal);
    assert_eq!(compare_names(text, b"a\xc3\xa9\xff"), Ordering::Equal);
}

#[test]
fn line_order_puts_the_special_powers_first() {
    let order = |left: &UpgradeLine, right: &UpgradeLine| line_order(b"Special Powers", left, right);
    let x = |category: &str, name: &str| upgrade(category, name, 1, 1, 1, " 1%");
    assert_eq!(order(&x("special powers", "x"), &heading("Archers", 2)), Ordering::Less);
    assert_eq!(order(&heading("Archers", 2), &heading("SPECIAL POWERS", 15)), Ordering::Greater);
    assert_eq!(order(&heading("archers", 2), &x("Archers", "Attack")), Ordering::Less);
    assert_eq!(order(&x("Archers", "Attack"), &x("archers", "hit")), Ordering::Less);
    assert_eq!(order(&heading("b", 0), &heading("A", 0)), Ordering::Greater);
    assert_eq!(order(&x("abc", "x"), &x("ABC", "X")), Ordering::Equal);
    // an empty name: no line is special
    assert_eq!(line_order(b"", &heading("a", 0), &heading("b", 0)), Ordering::Less);
}

/// The order is that of the original's texts, compared whole.
#[test]
fn lines_sort_as_the_originals_texts() {
    let mut lines = Vec::new();
    // (French has a name that starts another, German and Spanish have two upgrades of one name)
    for category in ["Archers", "Archers - Foot", "Special Powers", "cavalry"] {
        lines.push(heading(category, 12));
        for (id, (name, bonus)) in
            [("Portée", 5), ("Portée effet", 25), ("Tarnung", 25), ("Tarnung", 5), ("tarnung", 5), ("Tarnung", 100)]
                .into_iter()
                .enumerate()
        {
            lines.push(upgrade(category, name, bonus, 9 + id as u32, 3, " 1%"));
        }
    }
    for left in &lines {
        for right in &lines {
            let special = |line| !original_text(line).starts_with("Special Powers");
            let (a, b) = (original_text(left), original_text(right));
            let expected = special(left).cmp(&special(right)).then_with(|| compare_no_case(a.as_bytes(), b.as_bytes()));
            assert_eq!(line_order(b"Special Powers", left, right), expected, "{a} {b}");
        }
    }
}

#[test]
fn add_and_delete_keep_one_header_per_category() {
    let mut h = Fake::new();
    let mut l = CivListBox::new(false);
    add_line(&mut h, &mut l, upgrade("Cav", "Attack", 1, 65537, 3, " 1%"));
    add_line(&mut h, &mut l, upgrade("Arch", "Attack", 1, 1, 2, " 1%"));
    add_line(&mut h, &mut l, upgrade("Cav", "Armor", 1, 65539, 3, " 1%"));
    assert_eq!(
        lines_of(&l),
        [
            "Arch/2/Category",
            "Arch/Attack/1/1/2/2/ 1%",
            "Cav/3/Category",
            "Cav/Armor/1/65539/3/3/ 1%",
            "Cav/Attack/1/65537/3/3/ 1%"
        ]
    );
    assert_eq!(find_category(&l, b"Cav"), Some(2));
    assert_eq!(find_upgrade(&l, CivUpgrade::new(1, 1)), Some(4));
    delete_line(&mut l, 4);
    assert_eq!(lines_of(&l).len(), 4, "the header stays while an armor line is left");
    delete_line(&mut l, 3);
    assert_eq!(lines_of(&l), ["Arch/2/Category", "Arch/Attack/1/1/2/2/ 1%"]);
    delete_line(&mut l, 9);
    assert_eq!(lines_of(&l).len(), 2);
    // unsorted: appended in order, the header after its first line
    l.sort = false;
    add_line(&mut h, &mut l, upgrade("Zed", "X", 1, 131073, 9, " 1%"));
    assert_eq!(lines_of(&l)[2..], ["Zed/X/1/131073/9/9/ 1%".to_string(), "Zed/9/Category".to_string()]);
}

/// A name with a '/' is one name: the original read the rest of such a line one value off.
#[test]
fn a_name_may_have_a_slash() {
    let mut l = CivListBox::new(false);
    add_line(&mut Fake::new(), &mut l, upgrade("Horse/Camel", "Hit/Miss", 5, 7, 2, " 1%"));
    assert_eq!((find_category(&l, b"Horse/Camel"), find_upgrade(&l, CivUpgrade::new(0, 7))), (Some(0), Some(1)));
    delete_line(&mut l, 1);
    assert!(l.lines.is_empty());
}

#[test]
fn selection_moves_off_headers() {
    use CivilizationLine::{Civilization, Era};
    let mut l = CivListBox::new(false);
    l.lines = vec![
        Era(b"A".to_vec()),
        Civilization(b"x".to_vec()),
        Civilization(b"y".to_vec()),
        Era(b"B".to_vec()),
        Civilization(b"z".to_vec()),
    ];
    // auto select: a header is refused
    l.auto_select = true;
    change_selection(&mut l, 0, false);
    assert!(!l.has_selection);
    l.auto_select = false;
    // no selection (0): a header after it goes forward
    change_selection(&mut l, 3, true);
    assert_eq!(l.selection, 4);
    // from 4, the header 3 goes backward
    change_selection(&mut l, 3, false);
    assert_eq!(l.selection, 2);
    // from 2, header 0: backward finds none, forward the first line
    change_selection(&mut l, 0, false);
    assert_eq!(l.selection, 1);
    change_selection(&mut l, 2, false);
    assert_eq!(l.selection, 2);
    // upgrade-only off: the selection reset to 0
    l.upgrades_only = false;
    change_selection(&mut l, 4, false);
    assert_eq!(l.selection, 0);
}

#[test]
fn the_selected_upgrade_is_none_on_the_first_line() {
    let mut l = CivListBox::new(false);
    l.lines = vec![heading("A", 2), upgrade("A", "x", 25, 7, 2, " 1%"), heading("B", 2)];
    assert_eq!(selected_line(&l), SelectedLine::None);
    l.select(0, false);
    assert_eq!(selected_line(&l), SelectedLine::None, "the first line");
    l.select(1, false);
    assert_eq!(selected_line(&l), SelectedLine::Upgrade(CivUpgrade::new(0, 7)));
    l.select(2, false);
    assert_eq!(selected_line(&l), SelectedLine::Heading);
}
