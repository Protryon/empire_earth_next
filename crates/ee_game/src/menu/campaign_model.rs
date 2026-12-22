//! The campaign editor's model whole (the original's `EECampaignEditorBehavior`, `Campaign/EECampaignEditorBehavior.cpp`,
//! 0x28d82d..0x28f0cb): the campaigns on disk, the scenarios not in the campaign, the entered password and the
//! new/edited flags, over the edited campaign (`EECampaign`, which stays C++: its file format) and the files, both
//! behind [`CampaignModelHost`] (`UI Events/EEScreens.cpp`'s `ee_screenscpp_ce_campaign`).
//!
//! The editor reads the entered password separately from the password stored in the campaign.
//! Scenario lists are sorted in byte order.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Author,
    Email,
    Background,
    Civilization,
    Description,
    Password,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Directory {
    Campaigns,
    Scenarios,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignList {
    Campaigns,
    Available,
    Scenarios,
    ScenarioList,
}

// the strings (ee/EEStringIDs.h)
const IDS_CAMPAIGN_MUST_HAVE_AT_LEAST: u32 = 7114;
const IDS_YOU_MUST_ENTER_NAME_FOR_YOUR_CAMPAIGN: u32 = 7120;
const IDS_EECAMPAIGN: u32 = 7121;
const IDS_SETUP_NONE_PROVIDED: u32 = 7122;
const IDS_SETUP_NONE_PROVIDED_1BD3: u32 = 7123;
const IDS_NO_DESCRIPTION_PROVIDED: u32 = 7124;
const IDS_CAMPAIGN_COULDNT_BE_DELETED: u32 = 7127;

/// The edited campaign and the disk, as the model reaches them.
pub trait CampaignModelHost {
    fn string(&mut self, id: u32) -> (i32, Vec<u8>);
    fn field(&mut self, field: Field) -> Vec<u8>;
    fn set_field(&mut self, field: Field, text: &[u8]);
    fn scenarios(&mut self) -> Vec<Vec<u8>>;
    fn set_scenarios(&mut self, lines: &[Vec<u8>]);
    fn load(&mut self, name: &[u8], sim_world: &mut ee_sim::World) -> (bool, Vec<u8>);
    fn save(&mut self, sim_world: &mut ee_sim::World) -> (bool, Vec<u8>);
    fn list(&mut self, sim_world: &mut ee_sim::World) -> (bool, Vec<u8>, Vec<Vec<u8>>);
    fn delete(&mut self, name: &[u8]) -> bool;
    fn reset_begin(&mut self);
    fn files(&mut self, directory: Directory) -> Vec<Vec<u8>>;
    fn extension(&mut self, directory: Directory) -> Vec<u8>;
    fn built_in(&mut self, name: &[u8], sim_world: &mut ee_sim::World) -> bool;
    fn check(&mut self, quiet: bool, name: &[u8]) -> bool;
    fn reset_end(&mut self);
}

/// The texts of a list ended each by a 0 byte.
#[cfg(test)]
fn split_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == 0 {
            lines.push(bytes[start..i].to_vec());
            start = i + 1;
        }
    }
    lines
}

/// The lines, each ended by a 0 byte.
#[cfg(test)]
fn join_lines(lines: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for line in lines {
        out.extend_from_slice(line);
        out.push(0);
    }
    out
}

/// The text before its first 0 byte (a C string's view: the comparisons and the length stop there).
fn c_view(text: &[u8]) -> &[u8] {
    text.iter().position(|&b| b == 0).map_or(text, |n| &text[..n])
}

/// `UWideString ==`: `PlatMbsCmp` == 0.
fn same(a: &[u8], b: &[u8]) -> bool {
    c_view(a) == c_view(b)
}

/// Campaign file operations split off the last four characters only when
/// there is a nonempty stem. Use the same UTF-8 stepping as UWideString.
fn split_extension(name: &[u8]) -> Option<(&[u8], &[u8])> {
    use ee_base::plat_core::utf8::{bytes_of_chars, char_len};
    let name = c_view(name);
    let length = char_len(name);
    (length > 4).then(|| name.split_at(bytes_of_chars(name, length - 4)))
}

/// Reset compares the folded suffix against the supplied extension. A name
/// with a different suffix is returned unchanged, including any trailing bytes.
pub fn strip_extension(name: &[u8], extension: &[u8]) -> Vec<u8> {
    use ee_base::plat_core::utf8::{fold, map_in_place};
    if let Some((stem, suffix)) = split_extension(name) {
        let mut suffix = suffix.to_vec();
        map_in_place(&mut suffix, fold);
        if same(&suffix, extension) {
            return stem.to_vec();
        }
    }
    name.to_vec()
}

/// `std::sort` of the scenario names (`operator<`: byte order; the names are distinct).
fn sort(lines: &mut [Vec<u8>]) {
    lines.sort_by(|a, b| c_view(a).cmp(c_view(b)));
}

/// The model's state (`EECampaignEditorBehavior`'s members but the campaign, plus the host's kept results of the
/// editor's last list and error).
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct CampaignModel {
    /// The user campaigns on disk (`mScenarios`).
    pub campaigns: Vec<Vec<u8>>,
    /// The scenarios not in the campaign, sorted (`mAvailableScenarios`).
    pub available: Vec<Vec<u8>>,
    /// The entered password (`mPassword`).
    pub password: Vec<u8>,
    /// A new campaign (`mIsNew`).
    pub is_new: bool,
    /// Edited since the last load or save (`mPasswordEntered`).
    pub password_entered: bool,
    /// The last Save, Load, Delete or scenario list's error (the host's `sCampaignEditorError`).
    pub error: Vec<u8>,
    /// The last scenario list's result.
    pub list_ok: bool,
}

impl CampaignModel {
    /// `AddScenario`: an available scenario to the end of the campaign's list; whether it was available.
    pub fn add_scenario<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H, scenario: &[u8]) -> bool {
        let Some(i) = self.available.iter().position(|s| same(s, scenario)) else {
            return false;
        };
        self.available.remove(i);
        let mut scenarios = h.scenarios();
        scenarios.push(scenario.to_vec());
        h.set_scenarios(&scenarios);
        self.password_entered = true;
        true
    }

    /// `MoveScenario`: a campaign scenario by `delta` places (the original's position arithmetic).
    pub fn move_scenario<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H, scenario: &[u8], delta: i32) -> bool {
        let mut scenarios = h.scenarios();
        let mut found = false;
        let mut index: i32 = 0;
        for s in &scenarios {
            if found {
                break;
            }
            if same(s, scenario) {
                found = true;
            }
            index = index.wrapping_add(1);
        }
        if !found {
            return false;
        }
        let mut position = index.wrapping_add(delta).wrapping_sub(1);
        if position < 0 || position >= scenarios.len() as i32 {
            return false;
        }
        let at = scenarios.iter().position(|s| same(s, scenario)).unwrap_or(0);
        scenarios.remove(at);
        if position > index {
            position -= 1;
        }
        scenarios.insert(position as usize, scenario.to_vec());
        h.set_scenarios(&scenarios);
        self.password_entered = true;
        true
    }

    /// `RemoveScenario`: a campaign scenario back to the sorted available list.
    pub fn remove_scenario<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H, scenario: &[u8]) -> bool {
        let mut scenarios = h.scenarios();
        let Some(i) = scenarios.iter().position(|s| same(s, scenario)) else {
            return false;
        };
        scenarios.remove(i);
        h.set_scenarios(&scenarios);
        self.available.push(scenario.to_vec());
        sort(&mut self.available);
        self.password_entered = true;
        true
    }

    /// `New`: the default texts, no scenarios, no password; the first string error.
    pub fn new_campaign<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H) -> i32 {
        let steps = [
            (IDS_EECAMPAIGN, Field::Name),
            (IDS_SETUP_NONE_PROVIDED, Field::Email),
            (IDS_SETUP_NONE_PROVIDED_1BD3, Field::Author),
            (IDS_NO_DESCRIPTION_PROVIDED, Field::Description),
        ];
        for (id, which) in steps {
            let (r, text) = h.string(id);
            if r != 0 {
                return r;
            }
            h.set_field(which, &text);
        }
        for scenario in h.scenarios() {
            self.remove_scenario(h, &scenario);
        }
        self.password.clear();
        self.password_entered = false;
        self.is_new = true;
        0
    }

    /// `Delete`: a campaign file from the disk and the list; the error when it fails.
    pub fn delete<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H, name: &[u8]) -> bool {
        self.error.clear();
        if !h.delete(name) {
            self.error = h.string(IDS_CAMPAIGN_COULDNT_BE_DELETED).1;
            return false;
        }
        let stem = split_extension(name).map_or_else(|| c_view(name), |(stem, _)| stem);
        if let Some(i) = self.campaigns.iter().position(|s| same(s, stem)) {
            self.campaigns.remove(i);
        }
        self.password_entered = false;
        true
    }

    /// `GetIsUnlocked`: new, no password, or the entered one matches.
    pub fn unlocked<H: CampaignModelHost + ?Sized>(&self, h: &mut H) -> bool {
        let password = h.field(Field::Password);
        self.is_new || same(&password, b"") || same(&self.password, &password)
    }

    /// `Reset`: the user campaigns and the scenarios not in the campaign (sorted); a campaign scenario whose archived
    /// copy differs from the file warns once.
    pub fn reset<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H, sim_world: &mut ee_sim::World) -> bool {
        h.reset_begin();
        let files = h.files(Directory::Campaigns);
        let extension = h.extension(Directory::Campaigns);
        self.campaigns.clear();
        for file in &files {
            let name = strip_extension(file, &extension);
            if !h.built_in(&name, sim_world) {
                self.campaigns.push(name);
            }
        }
        // (the original lists the scenarios into the same set: the campaigns' files come round again)
        let files = h.files(Directory::Scenarios);
        let extension = h.extension(Directory::Scenarios);
        self.available.clear();
        let mut warned = false;
        for file in &files {
            let name = strip_extension(file, &extension);
            if !h.scenarios().iter().any(|s| same(s, &name)) {
                self.available.push(name);
                sort(&mut self.available);
            } else if h.check(warned, &name) {
                warned = true;
            }
        }
        h.reset_end();
        true
    }

    /// `ValidateName`, `ValidateOther` (any) and `ValidateScenarios`: the first error.
    fn validate<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H) -> bool {
        if same(&h.field(Field::Name), b"") {
            self.error = h.string(IDS_YOU_MUST_ENTER_NAME_FOR_YOUR_CAMPAIGN).1;
            return false;
        }
        if h.scenarios().is_empty() {
            self.error = h.string(IDS_CAMPAIGN_MUST_HAVE_AT_LEAST).1;
            return false;
        }
        true
    }

    /// `Save`: validated, the entered password set, saved, the lists rescanned.
    pub fn save<H: CampaignModelHost + ?Sized>(&mut self, h: &mut H, sim_world: &mut ee_sim::World) -> bool {
        self.error.clear();
        if !self.validate(h) {
            return false;
        }
        h.set_field(Field::Password, &self.password);
        let (saved, error) = h.save(sim_world);
        self.error = error;
        if !saved {
            return false;
        }
        let r = self.reset(h, sim_world);
        self.password_entered = false;
        r
    }

    /// `Load`: a campaign by name, the lists rescanned, locked until its password is entered.
    pub fn load<H: CampaignModelHost + ?Sized>(
        &mut self,
        h: &mut H,
        name: &[u8],
        sim_world: &mut ee_sim::World,
    ) -> bool {
        self.error.clear();
        let (loaded, error) = h.load(name, sim_world);
        self.error = error;
        if !loaded {
            return false;
        }
        let r = self.reset(h, sim_world);
        self.password_entered = false;
        self.is_new = false;
        self.password.clear();
        r
    }

    pub fn field(&self, h: &mut impl CampaignModelHost, field: Field) -> Vec<u8> {
        if field == Field::Password {
            self.password.clone()
        } else {
            h.field(field)
        }
    }
    pub fn set_field(&mut self, h: &mut impl CampaignModelHost, field: Field, text: &[u8]) {
        if field == Field::Password {
            self.password = c_view(text).to_vec();
            self.password_entered = true;
        } else {
            h.set_field(field, text);
        }
    }
    pub fn list(
        &mut self,
        h: &mut impl CampaignModelHost,
        list: CampaignList,
        sim_world: &mut ee_sim::World,
    ) -> Vec<Vec<u8>> {
        match list {
            CampaignList::Campaigns => self.campaigns.clone(),
            CampaignList::Available => self.available.clone(),
            CampaignList::Scenarios => h.scenarios(),
            CampaignList::ScenarioList => {
                let (ok, error, lines) = h.list(sim_world);
                self.list_ok = ok;
                self.error = error;
                lines
            }
        }
    }
}
#[cfg(test)]
mod tests;
