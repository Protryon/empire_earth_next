//! The screens' pixel goldens (`ee_iced::golden`): a snapshot against its hash in `crates/ee_game/snapshots/`; a
//! missing golden fails unless `EE_ICED_NEW_GOLDENS=1` lets the run write it.

use std::path::Path;

use iced_core::Theme;
use iced_test::simulator::Simulator;

/// The snapshot `name` of `ui` against its golden; returns the golden hash.
pub(crate) fn check<M>(ui: &mut Simulator<'_, M, Theme, iced_tiny_skia::Renderer>, name: &str) -> String {
    let path = format!("{}/snapshots/{name}", env!("CARGO_MANIFEST_DIR"));
    let golden = format!("{path}-tiny-skia.sha256");
    ee_iced::golden::require(Path::new(&golden)).unwrap_or_else(|problem| panic!("{name}: {problem}"));
    let snapshot = ui.snapshot(&Theme::Dark).expect("a snapshot");
    assert!(snapshot.matches_hash(&path).expect("the golden"), "{name}: the pixels changed ({golden})");
    std::fs::read_to_string(golden).expect("the golden")
}
