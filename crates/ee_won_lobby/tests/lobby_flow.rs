//! Pure-Rust integration tests for `ee_won_lobby` status mapping and event dispatch tables.
#![forbid(unsafe_code)]

use ee_won_lobby::evmap::{ctl_event_of, dlg_event_of, popup_event_of};
use ee_won_lobby::statusstr::status_text;

#[test]
fn status_text_maps_known_and_unknown_codes() {
    let mut specific = 0usize;
    let mut general = 0usize;
    for code in -20000..=2000 {
        let (_res, is_general) = status_text(code);
        if is_general {
            general += 1;
        } else {
            specific += 1;
        }
    }
    assert!(specific >= 18, "expected >=18 specific status codes, got {specific}");
    assert!(general > 20000, "expected >20000 general fallback codes, got {general}");
}

#[test]
fn event_maps_cover_control_dialog_and_popup_events() {
    // Ensure mapping never panics across negative, standard, and high event ids.
    for id in (-10..=2000).chain([0x1000, 0x7fff, i32::MAX]) {
        let _ = ctl_event_of(id);
        let _ = dlg_event_of(id);
        let _ = popup_event_of(id);
    }
}
