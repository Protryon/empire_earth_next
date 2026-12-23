//! Custom campaign picker. Iced and the driver send the same commands, so the selection, load and error handling is
//! the same for both.

use ee_base::plat_core::utf8;

// ---- texts of the screens' shared view

const CC_IDS_NO_CUSTOM_CAMPAIGNS: u32 = 7175;
const CC_IDS_PLEASE_WAIT: u32 = 31842;

crate::menu::menu_event::screen_events! {
    /// What the form does, by the numbers of its events.
    pub enum Command {
        /// The form opened (from the play campaign screen).
        Open = 0x2201,
        Closed = 0x2202,
        SelectionChanged = 0x2203,
        Accept = 0x2204,
        Cancel = 0x2205,
        /// The player closed the message that there are no campaigns.
        NoneFound = 0x2206,
    }
}

crate::menu::menu_event::screen_events! {
    /// The form's controls, by their `dbuicontrols` numbers.
    pub enum Control {
        Title = 0,
        Description = 1,
        Campaigns = 2,
        Cancel = 3,
        Ok = 4,
        CampaignsLabel = 5,
        DescriptionLabel = 6,
    }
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
    fn files(&mut self, world: &mut ee_sim::World) -> Vec<Vec<u8>>;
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

pub fn execute(host: &mut impl CustomCampaignHost, command: Command, world: &mut ee_sim::World) {
    match command {
        Command::Open => {
            host.reset_list();
            let files = host.files(world);
            let extension = host.extension(world);
            let mut found = false;
            for file in &files {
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
        Command::Cancel | Command::NoneFound => host.close_screen(world),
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
}
