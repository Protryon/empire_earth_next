//! The campaign selection, owned by the screens' mailbox.

/// The campaign picker and the post-game summary share this mailbox-owned
/// selection. A file is read into a copy of the campaign, outside the mailbox.
pub(crate) struct CampaignManager {
    pub(crate) campaign: crate::campaign::Campaign,
    pub(crate) description: Vec<u8>,
    pub(crate) campaign_name: Vec<u8>,
    pub(crate) scenario_name: Vec<u8>,
    pub(crate) first_scenario: Vec<u8>,
    /// Why the last campaign did not load.
    pub(crate) load_error: Vec<u8>,
    pub(crate) difficulty: i32,
    pub(crate) checksum: u32,
    pub(crate) all_scenarios_open: bool,
}

impl CampaignManager {
    #[cfg(not(test))]
    pub(crate) fn new() -> Self {
        Self {
            campaign: crate::campaign::Campaign::new(),
            description: Vec::new(),
            campaign_name: Vec::new(),
            scenario_name: Vec::new(),
            first_scenario: Vec::new(),
            load_error: Vec::new(),
            difficulty: crate::gamecpp::global_objects::with_settings(|p| p.computer_player_difficulty_level),
            checksum: 0,
            all_scenarios_open: false,
        }
    }

    /// Match the wide-string assignment boundary of the campaign file format.
    pub(crate) fn text(bytes: &[u8]) -> Vec<u8> {
        bytes.split(|&b| b == 0).next().unwrap_or_default().to_vec()
    }
}

#[test]
fn campaign_text_copies_the_first_string_without_reencoding() {
    assert_eq!(CampaignManager::text("Île 灯台\0discard".as_bytes()), "Île 灯台".as_bytes());
    assert_eq!(CampaignManager::text(b"\0discard"), b"");
    assert_eq!(CampaignManager::text(b"abc"), b"abc");
}
