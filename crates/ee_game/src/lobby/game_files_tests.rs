//! The game types' files and folders.

use super::*;

#[test]
fn file_names_and_folders() {
    assert_eq!(folder(GameMode::SavedGame), Some(("Saved Games", ".ees")));
    assert_eq!(folder(GameMode::Scenario), Some(("Scenarios", ".scn")));
    assert_eq!(folder(GameMode::RandomMap), None);
    assert_eq!(display_name("Monday.EES"), "Monday");
    assert_eq!(display_name("a.b.scn"), "a.b");
    assert_eq!(display_name(".hidden"), ".hidden");
    assert!(has_extension("x.SCN", ".scn") && !has_extension(".scn", ".scn") && !has_extension("a\\b.scn", ".scn"));
}
