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
    f.0.text("files_in", b"a.scn").text("files_in", b"b.scn");
    assert_eq!(f.files(Directory::Scenarios), [b"a.scn", b"b.scn"]);
    assert_eq!(f.0.calls(), "cem_delete(\"c.eec\")\nfiles_in(Scenarios)");
}

#[test]
fn the_check_sums_the_archived_copy() {
    let mut f = CampaignFiles(Fake::default());
    f.0.answer("cem_archived_sum", &[6]).answer("cem_file_checksum", &[7]);
    assert!(f.check(false, b"s"));
    assert!(f.0.calls().ends_with("cem_name(out)\ncem_differs_show(\"s\", \"\")"));
    let mut f = CampaignFiles(Fake::default());
    f.0.answer("cem_archived_sum", &[7]).answer("cem_file_checksum", &[7]);
    assert!(!f.check(false, b"s"));
    let mut f = CampaignFiles(Fake::default());
    f.0.answer("cem_archived_sum", &[-1]);
    assert!(!f.check(false, b"s"));
    assert_eq!(f.0.calls(), "cem_archived_sum(\"s\")");
}

#[test]
fn the_texts() {
    let mut f = CampaignFiles(Fake::default());
    f.0.text("cem_list", b"a").text("cem_list", b"bc");
    assert_eq!(f.list(&mut ee_sim::World::new()).2, [b"a".to_vec(), b"bc".to_vec()]);
    f.0.text("cem_scenario_extension", b".scn");
    assert_eq!(f.extension(Directory::Scenarios), b".scn");
}
