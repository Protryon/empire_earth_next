//! Custom campaign picker. Iced sends commands and the driver posts legacy events.
//! Both paths use the same selection, load and error handling.

use ee_base::plat_core::utf8;

// ---- the events (EEScreenEvent::mEvent)

/// The form's open event (set by the play campaign screen), its close event (nothing), the campaign list's
/// selection, OK, Cancel, and the no-campaigns message's callback (no event object).
pub const EE_SCREENS_CC_OPEN: u32 = 0x2201;
pub const EE_SCREENS_CC_CLOSE: u32 = 0x2202;
pub const EE_SCREENS_CC_SELECT: u32 = 0x2203;
pub const EE_SCREENS_CC_OK: u32 = 0x2204;
pub const EE_SCREENS_CC_CANCEL: u32 = 0x2205;
pub const EE_SCREENS_CC_NONE_FOUND: u32 = 0x2206;

// ---- the host's ops (ee_screenscpp_call; menus.rs and settings_form.rs have the shared ones)

pub const EE_SCREENS_OP_FORM_LIST_CLEAR: u32 = 0x160; // (form, control) DeleteAllEntries
pub const EE_SCREENS_OP_FORM_LIST_COUNT: u32 = 0x161; // (form, control) -> GetLineCount
pub const EE_SCREENS_OP_FORM_LIST_SELECT: u32 = 0x162; // (form, control, line) ChangeSelectionIndex(line, true, false)
pub const EE_SCREENS_OP_FORM_LIST_SELECTION: u32 = 0x163; // (form, control) -> GetCurrentSelection's selection
/// Texts (ee_screenscpp_text / _put_text).
pub const EE_SCREENS_TEXT_FORM_LIST_DATA: u32 = 0x30; // (form << 24 | control << 16 | line) a list box's line
pub const EE_SCREENS_TEXT_FORM_LIST_APPEND: u32 = 0x31; // put (form << 16 | control) a list box's AppendLine
pub const EE_SCREENS_TEXT_CAMPAIGN_FILES: u32 = 0x32; // the files "*" + extension of data\Campaigns, each ended by 0
pub const EE_SCREENS_TEXT_CAMPAIGN_EXTENSION: u32 = 0x33; // gCampaignExtension
pub const EE_SCREENS_TEXT_CAMPAIGN_BUILT_IN: u32 = 0x34; // put (a name) -> 1 for a built-in campaign
pub const EE_SCREENS_TEXT_CAMPAIGN_ERROR: u32 = 0x35; // the last campaign load's error text
pub const EE_SCREENS_TEXT_MESSAGE_NONE_FOUND: u32 = 0x36; // put: DisplayMessage(text, true, NULL, none found, true)

// the forms, controls, triggers and strings (ee/EEUIManager.h, lle/UIControl.h, ee/EEStringIDs.h)
pub const CC_DESCRIPTION: u32 = 1;
const CC_IDS_NO_CUSTOM_CAMPAIGNS: u32 = 7175;
const CC_IDS_PLEASE_WAIT: u32 = 31842;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Open,
    SelectionChanged,
    Accept,
    Cancel,
    Closed,
}

impl Command {
    pub(crate) fn decode(event: u32) -> Option<Self> {
        Some(match event {
            EE_SCREENS_CC_OPEN => Self::Open,
            EE_SCREENS_CC_SELECT => Self::SelectionChanged,
            EE_SCREENS_CC_OK => Self::Accept,
            EE_SCREENS_CC_CANCEL | EE_SCREENS_CC_NONE_FOUND => Self::Cancel,
            EE_SCREENS_CC_CLOSE => Self::Closed,
            _ => return None,
        })
    }
}

pub fn is_custom_campaign_event(event: u32) -> bool {
    Command::decode(event).is_some()
}

#[derive(Default)]
pub struct Campaign {
    pub name: Vec<u8>,
    pub first: Vec<u8>,
    pub description: Vec<u8>,
}

/// List selection may enqueue a subsequent command. Finish updating the
/// model before doing file I/O or opening another screen.
pub trait CustomCampaignHost {
    fn reset_list(&mut self);
    fn files(&mut self, world: &mut ee_sim::World) -> Vec<u8>;
    fn extension(&mut self, world: &mut ee_sim::World) -> Vec<u8>;
    fn built_in(&mut self, name: &[u8], world: &mut ee_sim::World) -> bool;
    fn append(&mut self, name: &[u8]);
    fn select_first(&mut self);
    fn selected(&mut self) -> Vec<u8>;
    fn load(&mut self, name: &[u8], world: &mut ee_sim::World) -> Result<Campaign, Vec<u8>>;
    fn publish(&mut self, campaign: Campaign, world: &mut ee_sim::World);
    fn show_description(&mut self, text: &[u8]);
    fn no_campaigns(&mut self, text: &[u8], world: &mut ee_sim::World);
    fn prepare_scenarios(&mut self, world: &mut ee_sim::World);
    fn please_wait(&mut self, text: &[u8], world: &mut ee_sim::World);
    fn open_scenarios(&mut self, world: &mut ee_sim::World);
    fn close_screen(&mut self, world: &mut ee_sim::World);
    fn string(&mut self, id: u32, world: &mut ee_sim::World) -> Vec<u8>;
    fn string_checked(&mut self, id: u32, world: &mut ee_sim::World) -> Option<Vec<u8>>;
}

/// `GetIndexedSubstring(first, last)` of a `UWideString`: the characters `first..=last` (`PlatMbsNInc`'s steps).
fn substring(text: &[u8], first: usize, last: usize) -> &[u8] {
    let start = utf8::bytes_of_chars(text, first);
    let rest = &text[start..];
    &rest[..utf8::bytes_of_chars(rest, last + 1 - first)]
}

/// A campaign file's list line: its name without the campaign extension (compared lower-cased, `PlatMbsLwr`), a
/// name of four characters or fewer as it is.
pub fn campaign_name<'a>(file: &'a [u8], extension: &[u8]) -> &'a [u8] {
    let length = utf8::char_len(file);
    if length > 4 {
        let mut tail = substring(file, length - 4, length - 1).to_vec();
        utf8::map_in_place(&mut tail, utf8::fold);
        if tail == extension {
            return substring(file, 0, length - 5);
        }
    }
    file
}

pub fn dispatch(host: &mut impl CustomCampaignHost, event: u32, world: &mut ee_sim::World) -> bool {
    let Some(command) = Command::decode(event) else { return false };
    execute(host, command, world);
    true
}

pub fn execute(host: &mut impl CustomCampaignHost, command: Command, world: &mut ee_sim::World) {
    match command {
        Command::Open => {
            host.reset_list();
            let files = host.files(world);
            let extension = host.extension(world);
            let mut found = false;
            for entry in files.split_inclusive(|&byte| byte == 0) {
                let Some(file) = entry.strip_suffix(&[0]) else { break };
                let name = campaign_name(file, &extension);
                if !host.built_in(name, world) {
                    host.append(name);
                    found = true;
                }
            }
            if found {
                host.select_first();
            } else {
                let text = host.string(CC_IDS_NO_CUSTOM_CAMPAIGNS, world);
                host.no_campaigns(&text, world);
            }
        }
        Command::SelectionChanged => {
            let name = host.selected();
            let (campaign, text) = match host.load(&name, world) {
                Ok(campaign) => {
                    let description = campaign.description.clone();
                    (campaign, description)
                }
                Err(error) => (Campaign::default(), error),
            };
            host.publish(campaign, world);
            host.show_description(&text);
        }
        Command::Accept => {
            host.prepare_scenarios(world);
            if let Some(text) = host.string_checked(CC_IDS_PLEASE_WAIT, world) {
                host.close_screen(world);
                host.please_wait(&text, world);
            }
            host.open_scenarios(world);
        }
        Command::Cancel => host.close_screen(world),
        Command::Closed => {}
    }
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_names() {
        assert_eq!(campaign_name(b"Mine.ssa", b".ssa"), b"Mine");
        assert_eq!(campaign_name(b"Mine.SSA", b".ssa"), b"Mine");
        assert_eq!(campaign_name(b"Mine.ssb", b".ssa"), b"Mine.ssb");
        assert_eq!(campaign_name(b".ssa", b".ssa"), b".ssa"); // four characters: kept
        assert_eq!(campaign_name(b"x.ssa", b".ssa"), b"x");
        assert_eq!(campaign_name("Zo\u{eb}.ssa".as_bytes(), b".ssa"), "Zo\u{eb}".as_bytes());
        assert_eq!(campaign_name("\u{e9}.SSA".as_bytes(), b".ssa"), "\u{e9}".as_bytes());
        // the extension's characters, not bytes: an accented one is lower-cased in place and stays different
        assert_eq!(campaign_name("ab.\u{c9}SA".as_bytes(), b".ssa"), "ab.\u{c9}SA".as_bytes());
    }

    #[test]
    fn substrings_are_characters() {
        assert_eq!(substring("a\u{eb}bc".as_bytes(), 1, 2), "\u{eb}b".as_bytes());
        assert_eq!(substring(b"abc", 0, 5), b"abc");
        assert_eq!(substring(b"abc", 3, 3), b"");
    }

    #[test]
    fn events() {
        assert_eq!(Command::decode(EE_SCREENS_CC_NONE_FOUND), Some(Command::Cancel));
        assert_eq!(Command::decode(EE_SCREENS_CC_CLOSE), Some(Command::Closed));
        assert_eq!(Command::decode(EE_SCREENS_CC_SELECT), Some(Command::SelectionChanged));
        assert!(is_custom_campaign_event(EE_SCREENS_CC_OPEN) && is_custom_campaign_event(EE_SCREENS_CC_NONE_FOUND));
        assert!(!is_custom_campaign_event(0x2200) && !is_custom_campaign_event(0x2207));
    }
}
