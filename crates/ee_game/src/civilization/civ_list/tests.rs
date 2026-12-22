//! The list box's tests: the line format's tokens and numbers, the order, and the list's operations over the
//! builder's fake catalog (`civ_whole::tests::Fake`).

use super::*;
use crate::civilization::civ_whole::tests::Fake;

fn lines_of(l: &CivListBox) -> Vec<String> {
    l.lines.iter().map(|t| String::from_utf8_lossy(t).into_owned()).collect()
}

fn list_with(lines: &[&str]) -> CivListBox {
    let mut list = CivListBox::new(false);
    list.lines = lines.iter().map(|l| l.as_bytes().to_vec()).collect();
    list
}

#[test]
fn list_text_stops_at_nul_and_counts_stray_bytes_as_characters() {
    let text = b"A\xc3\x89\xff\0TAIL";
    assert_eq!(char_count(text), 3);
    assert_eq!(prefix(text, 2), b"A\xc3\x89");
    assert_eq!(prefix(text, 8), b"A\xc3\x89\xff");
    assert_eq!(lower(text), b"a\xc3\xa9\xff\0TAIL");
    assert_eq!(compare_no_case(text, b"a\xc3\xa9\xff"), Ordering::Equal);
}

#[test]
fn tokens_and_numbers() {
    let line = b"Archers/Attack/25/65537/2/7/ 20.00%";
    assert_eq!(token(line, TOKEN_CATEGORY).unwrap(), b"Archers");
    assert_eq!(token(line, TOKEN_VALUE).unwrap(), b" 20.00%");
    assert_eq!(token(line, 7), None);
    assert_eq!(number(line, TOKEN_UPGRADE), Some(65537));
    assert!(is_upgrade_line(line));
    assert!(!is_upgrade_line(b"Archers/2/Category"));
    // empty tokens are skipped (Tokenize): "a//b" has two
    assert_eq!(token(b"a//b", 1).unwrap(), b"b");
    assert_eq!(token(b"/a/", 0).unwrap(), b"a");
    // the predefined civilizations' lines: a blank upgrade token (an upgrade line that does not scan)
    let civ = b"Middle Ages/Austria/ / / / / ";
    assert!(is_upgrade_line(civ));
    assert_eq!(number(civ, TOKEN_UPGRADE), None);
    assert_eq!(scan_unsigned(b"  +12x"), Some(12));
    assert_eq!(scan_unsigned(b"-1"), Some(u32::MAX));
    assert_eq!(scan_unsigned(b" "), None);
    assert_eq!(scan_unsigned(b"x1"), None);
    assert_eq!(header(b"Cat", b"3"), b"Cat/3/Category");
}

#[test]
fn line_order_puts_the_special_powers_first() {
    let sp = b"Special Powers";
    assert!(line_less(sp, b"special powers/x/1", b"Archers/2/Category"));
    assert!(!line_less(sp, b"Archers/2/Category", b"SPECIAL POWERS/15/Category"));
    assert!(line_less(sp, b"archers/2/Category", b"Archers/Attack/1/1/1/1/ 1%"));
    assert!(line_less(sp, b"Archers/Attack", b"archers/hit"));
    assert!(!line_less(sp, b"b", b"A"));
    assert_eq!(line_order(sp, b"abc", b"ABC"), Ordering::Equal);
    let sorted = sorted(sp, &[b"Cav/1".to_vec(), b"Special Powers/Z".to_vec(), b"arch/1".to_vec()]);
    assert_eq!(sorted, vec![b"Special Powers/Z".to_vec(), b"arch/1".to_vec(), b"Cav/1".to_vec()]);
    // an empty name: no line is special
    assert!(line_less(b"", b"a", b"b"));
}

#[test]
fn add_and_delete_keep_one_header_per_category() {
    let mut h = Fake::new();
    let mut l = list_with(&[]);
    add_line(&mut h, &mut l, b"Cav/Attack/1/65537/3/3/ 1%");
    add_line(&mut h, &mut l, b"Arch/Attack/1/1/2/2/ 1%");
    add_line(&mut h, &mut l, b"Cav/Armor/1/65539/3/3/ 1%");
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
    assert_eq!(find_upgrade(&l, 65537), Some(4));
    delete_line(&mut l, 4);
    assert_eq!(lines_of(&l).len(), 4, "the header stays while an armor line is left");
    delete_line(&mut l, 3);
    assert_eq!(lines_of(&l), ["Arch/2/Category", "Arch/Attack/1/1/2/2/ 1%"]);
    delete_line(&mut l, 9);
    assert_eq!(lines_of(&l).len(), 2);
    // unsorted: appended in order, the header after its first line
    l.sort = false;
    add_line(&mut h, &mut l, b"Zed/X/1/131073/9/9/ 1%");
    assert_eq!(lines_of(&l)[2..], ["Zed/X/1/131073/9/9/ 1%".to_string(), "Zed/9/Category".to_string()]);
}

#[test]
fn selection_moves_off_headers() {
    let mut l = list_with(&["A/0/Category", "A/x/ / / / / ", "A/y/ / / / / ", "B/0/Category", "B/z/ / / / / "]);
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
fn the_selected_upgrade_reads_as_the_original() {
    let read = |upgrade, bonus, cost| Some(SelectedUpgrade { upgrade, bonus, cost });
    let none = SelectedUpgrade::default();
    let kept = SelectedUpgrade { upgrade: 5, bonus: 6, cost: 7 };
    let mut l = list_with(&["A/2/Category", "A/x/25/7/2/2/ 1%", "A/y/ / / / / ", "A/z/9/8"]);
    assert_eq!(selected_upgrade(&l, none), None);
    l.select(0, false);
    assert_eq!(selected_upgrade(&l, none), None, "the first line");
    l.select(1, false);
    assert_eq!(selected_upgrade(&l, none), read(7, 25, 2));
    // a blank upgrade token: nothing written
    l.select(2, false);
    assert_eq!(selected_upgrade(&l, kept), Some(kept));
    // no cost token: 0 written for it
    l.select(3, false);
    assert_eq!(selected_upgrade(&l, kept), read(8, 9, 0));
}
