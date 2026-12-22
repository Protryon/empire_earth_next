//! campaign_model_calls.rs over the recording fake: each op's C++ calls, in the C++ case's order.

use super::*;
use crate::ui_host::game_cpp::Fake;

#[test]
fn the_fields_and_the_scenarios() {
    let mut f = CampaignFiles(Fake::default());
    f.set_field(Field::Email, b"a@b");
    f.set_scenarios(&[b"one".to_vec(), b"two".to_vec()]);
    f.load(b"x", &mut ee_sim::World::new());
    assert_eq!(
        f.0.calls(),
        "cem_set_email(\"a@b\")\ncem_set_scenarios([[111, 110, 101], [116, 119, 111]])\n\
         cem_kept_clear()\ncem_load(\"Campaigns\\\\x\")\ncem_kept(out)"
    );
}

#[test]
fn the_files() {
    let mut f = CampaignFiles(Fake::default());
    f.0.answer("cem_delete", &[1]);
    assert!(f.delete(b"c.eec"));
    f.files(Directory::Scenarios);
    assert_eq!(
        f.0.calls(),
        "cem_delete_reset()\ncem_delete_volume()\ncem_delete_directory()\ncem_delete_file(\"c.eec\")\ncem_delete()\n\
         cem_directory_volume()\ncem_directory_scenarios()\ncem_path_add(1)\ncem_list_scenario_files()\ncem_file_count()"
    );
}

#[test]
fn the_check_sums_the_archived_copy() {
    let mut f = CampaignFiles(Fake::default());
    f.0.answer("cem_find_campaign", &[7])
        .answer("cem_archive_new", &[9])
        .answer("cem_archive_find", &[8])
        .answer("cem_file_length", &[3])
        .answer("cem_file_byte", &[1, 2, 3])
        .answer("cem_file_checksum", &[7]);
    assert!(f.check(false, b"s"));
    let calls = f.0.calls();
    assert!(calls.contains("cem_differs_format()\ncem_name(out)\ncem_differs_print(\"s\", \"\")\ncem_differs_show()"));
    assert!(calls.ends_with(
        "cem_file_close(FileHandle(8))\nspec_delete(FileHandle(8))\ncem_archive_close(ArchiveKey(9))\n\
         cem_archive_delete(ArchiveKey(9))\nspec_delete(FileHandle(7))"
    ));
    let mut f = CampaignFiles(Fake::default());
    f.0.answer("cem_archive_new", &[9])
        .answer("cem_file_length", &[2])
        .answer("cem_file_byte", &[3, 4])
        .answer("cem_file_checksum", &[7]);
    assert!(!f.check(false, b"s"));
    let mut f = CampaignFiles(Fake::default());
    f.0.answer("cem_find_campaign", &[-1]);
    assert!(!f.check(false, b"s"));
    assert_eq!(f.0.calls(), "cem_find_campaign()");
}

#[test]
fn the_texts() {
    let mut f = CampaignFiles(Fake::default());
    f.0.text("cem_list", b"a").text("cem_list", b"bc");
    assert_eq!(f.list(&mut ee_sim::World::new()).2, [b"a".to_vec(), b"bc".to_vec()]);
    f.0.text("cem_scenario_extension", b".scn");
    assert_eq!(f.extension(Directory::Scenarios), b".scn");
}
