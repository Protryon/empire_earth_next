//! A player's progress through a campaign (`EECampaignProgress`, world lane round 1) whole in Rust: the completed
//! scenarios, their civilization keys and civ points, read from and written to the player's progress archive
//! (`Users\<player>\<campaign><checksum>.ssa`), and the civilization a campaign scenario starts with.

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::startup::with_data_path;
use crate::ui_host::data_file::DataFile;
use ee_base::fs::archive_obj::ArchiveFile;
use ee_base::fs::path_obj::FsPath;
use ee_base::fs::spec::{FileSpec, TempSpec};
use ee_base::fs::{self, Error, GameFile};
use ee_base::plat_core::utf8::compare_folded;
use ee_base::string_ids;
use ee_base::ustring::{find, load_text, save_wide_text, startup_path, ByteText};
use std::ffi::CString;

/// The error text an operation leaves for its caller. None keeps the text the caller shows already.
pub type ErrorText = Option<Vec<u8>>;

fn c_string(bytes: &[u8]) -> CString {
    CString::new(list_name(bytes)).expect("text ends before its first NUL")
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

const SCENARIO_NAME_KEY: &str = "ScenarioName";
const NUM_SCENARIOS_COMPLETED_KEY: &[u8] = b"NumScenariosCompleted";
const NUM_CIV_POINTS_AVAILABLE_KEY: &str = "NumCivPointsAvailable";
const CHECKSUM_KEY: &[u8] = b"Checksum";
/// The player's folder.
const USER_DIRECTORY: &[u8] = b"Users\\default\\";
/// `gU5656B8`, `gU5656C8`: the campaign civilizations' folder and extension
const CIVILIZATIONS: &[u8] = b"Civilizations";
const CIV_EXTENSION: &[u8] = b".civ";

/// `atoi`: leading white space, a sign, the digits (wrapping as the C runtime's 32-bit `long`).
pub fn atoi(text: &[u8]) -> i32 {
    let mut i = 0;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let negative = match text.get(i) {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let mut value: i32 = 0;
    while let Some(&c) = text.get(i).filter(|c| c.is_ascii_digit()) {
        value = value.wrapping_mul(10).wrapping_add((c - b'0') as i32);
        i += 1;
    }
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

/// `MakeKey`: a saved civilization's key "<campaign>.<scenario>.<checksum>".
pub fn make_key(campaign: &[u8], scenario: &[u8], checksum: u32) -> Vec<u8> {
    cat(&[campaign, b".", scenario, b".", format!("{}", checksum as i32).as_bytes()])
}

/// Whether the files of the player's progress in a campaign (after `scenario`) stay in the player's folder. The names
/// can come from a saved game that another player made.
fn names_files(campaign: &[u8], scenario: &[u8], checksum: u32) -> bool {
    ee_base::fs::is_plain_file_name(&cat(&[&make_key(campaign, scenario, checksum), CIV_EXTENSION]))
}

/// "<name><index, at least three digits>" (`"%s%.03ld"`).
fn indexed(name: &str, index: u32) -> Vec<u8> {
    format!("{}{:03}", name, index as i32).into_bytes()
}

/// A scenario of a campaign that the player completed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompletedScenario {
    pub name: Vec<u8>,
    /// The name of the civilization saved after it ([`make_key`]).
    key: Vec<u8>,
    civ_points: i32,
}

/// The scenarios of a campaign that the player completed, in their order.
#[derive(Debug, Default)]
pub struct CampaignProgress {
    pub completed: Vec<CompletedScenario>,
}

/// The archive's text under a key.
fn tag<'a>(archive: &'a ArchiveFile, name: &[u8]) -> Option<&'a [u8]> {
    archive.get_tag(list_name(name)).map(list_name)
}

/// The number under a key; 0 without one.
fn tag_number(archive: &ArchiveFile, name: &[u8]) -> i32 {
    tag(archive, name).map_or(0, atoi)
}

/// A file of the player's folder.
fn user_spec(file: &[u8]) -> TempSpec {
    new_spec(&cat(&[startup_path(true).bytes(), USER_DIRECTORY]), file)
}

/// A search path of the player's folder.
fn user_path() -> FsPath {
    let mut directory = TempSpec::startup();
    let bytes = cat(&[directory.0.directory.bytes(), USER_DIRECTORY]);
    directory.0.directory.assign_bytes(list_name(&bytes));
    let mut path = FsPath::default();
    path.add_directory(&directory.0, true);
    path
}

/// `spec->Delete()`, the status ignored.
fn remove_file(mut file: TempSpec) {
    let _ = file.0.as_file_mut().delete();
}

/// The file `name` on `path`.
fn find_on(path: &FsPath, name: &[u8]) -> fs::Result<TempSpec> {
    Ok(path.find_owned(list_name(name))?.into_spec())
}

/// Match FSArchive::FindFile's case conversion. The returned file owns
/// the decompressed bytes, even after the archive is closed.
fn archive_member(archive: &ArchiveFile, name: &[u8]) -> fs::Result<ee_base::fs::MemoryBuffer> {
    let mut lower = ByteText::from_bytes(list_name(name));
    lower.change_case(ee_base::plat_core::utf8::fold);
    match archive.find_member(&lower) {
        None => Err(Error::NotFound),
        Some((member, read)) => read.map(|()| member),
    }
}

/// The sum of the bytes of the file `name` in the archive `file`; none when it cannot be read.
pub(crate) fn archived_byte_sum(file: &FileSpec, name: &[u8]) -> Option<u32> {
    let mut archive = ArchiveFile::new(Some(file));
    archive.open().ok()?;
    let mut lower = ByteText::from_bytes(name);
    lower.change_case(ee_base::plat_core::utf8::fold);
    let found = archive.find_member(&lower);
    archive.close();
    let (member, Ok(())) = found? else { return None };
    Some(member.contents().iter().fold(0, |sum: u32, &byte| sum.wrapping_add(byte.into())))
}

/// Hold each record through archive creation. Only the path up to the first
/// NUL was part of the old name. Ordering and duplicates are significant.
fn archive_names<'a>(names: impl IntoIterator<Item = &'a Vec<u8>>) -> Vec<ByteText> {
    names.into_iter().map(|s| ByteText::from_bytes(s)).collect()
}

fn create_archive<'a>(
    archive: &mut ArchiveFile,
    directory: &FileSpec,
    names: impl IntoIterator<Item = &'a Vec<u8>>,
) -> fs::Result<()> {
    archive.create_list(directory, &archive_names(names), 0x1000)
}

fn read_scenario_line(file: &mut dyn ee_base::fs::FsFile) -> Option<Vec<u8>> {
    let mut line = Vec::new();
    load_text(file, &mut line).is_ok().then_some(line)
}

fn write_scenario_line(file: &mut dyn ee_base::fs::FsWrite, name: &[u8]) -> fs::Result<()> {
    save_wide_text(file, name)
}

/// The name of the progress in a campaign, an archive in the player's folder.
fn progress_file(campaign: &[u8], checksum: u32) -> Vec<u8> {
    cat(&[campaign, (checksum as i32).to_string().as_bytes(), gobj::CAMPAIGN_EXTENSION])
}

/// The name of a saved civilization in the progress' archive and in the player's folder.
fn civilization_file(key: &[u8]) -> Vec<u8> {
    cat(&[CIVILIZATIONS, b"\\", key, CIV_EXTENSION])
}

/// A civilization of the progress' archive written to the player's folder.
fn extract_civilization(mut member: ee_base::fs::MemoryBuffer, file: &[u8]) -> fs::Result<()> {
    let destination = cat(&[startup_path(false).bytes(), startup_path(true).bytes(), USER_DIRECTORY, file]);
    member.copy_to_disk(&c_string(&destination), false)
}

impl CampaignProgress {
    /// `Load`: the player's progress archive for a campaign (its completed scenarios, their civ points and saved
    /// civilizations, optionally extracted to the player's folder); cleared on an error; no archive is no error.
    pub fn load(&mut self, campaign: &[u8], checksum: u32, extract: bool) -> fs::Result<()> {
        let loaded = self.load_archive(campaign, checksum, extract);
        if loaded.is_err() {
            self.completed.clear();
        }
        loaded
    }

    fn load_archive(&mut self, campaign: &[u8], checksum: u32, extract: bool) -> fs::Result<()> {
        if !names_files(campaign, b"", checksum) {
            return Err(Error::Failed);
        }
        let Ok(spec) = find_on(&user_path(), &progress_file(campaign, checksum)) else { return Ok(()) };
        let mut archive = ArchiveFile::new(Some(&spec.0));
        archive.open()?;
        self.completed.clear();
        let mut name: Vec<u8> = Vec::new();
        for i in 0..tag_number(&archive, NUM_SCENARIOS_COMPLETED_KEY) as u32 {
            // (a scenario without a name has the last one's, as in the original)
            if let Some(text) = tag(&archive, &indexed(SCENARIO_NAME_KEY, i)) {
                name = text.to_vec();
            }
            let key = make_key(campaign, &name, checksum);
            let civ_points = tag_number(&archive, &indexed(NUM_CIV_POINTS_AVAILABLE_KEY, i));
            let file = civilization_file(&key);
            self.completed.push(CompletedScenario { name: name.clone(), key, civ_points });
            let member = archive_member(&archive, &file)?;
            if extract {
                extract_civilization(member, &file)?;
            }
        }
        Ok(())
    }

    /// `RestoreCivilization`: before a scenario of a player's campaign, the progress loaded and the current player
    /// given the civilization saved after the previous scenario and the civ points then available.
    #[cfg(not(test))]
    pub fn restore_civilization(
        &mut self,
        owner: &crate::sim_world::WorldCell,
        campaign: &[u8],
        scenario: &[u8],
        checksum: u32,
        sim_world: &mut ee_sim::World,
    ) -> fs::Result<()> {
        if built_in_campaign(campaign) != 0 {
            return Ok(());
        }
        self.load(campaign, checksum, false)?;
        let path = user_path();
        let Ok(spec) = find_on(&path, &progress_file(campaign, checksum)) else { return Ok(()) };
        let mut archive = ArchiveFile::new(Some(&spec.0));
        archive.open()?;
        let Some(previous) = self.before(scenario).filter(|previous| !previous.name.is_empty()) else { return Ok(()) };
        let file = civilization_file(&previous.key);
        extract_civilization(archive_member(&archive, &file)?, &file)?;
        let player = crate::gamecpp::map::local(sim_world);
        let applied =
            crate::civilization::civ_whole_ffi::apply_civilization_file(owner, &previous.key, player, sim_world);
        if applied.is_ok() && previous.civ_points != 0 {
            crate::civilization::civ_add_points(crate::gamecpp::map::local(sim_world), previous.civ_points, sim_world);
        }
        if let Ok(temporary) = find_on(&path, &file) {
            remove_file(temporary);
        }
        applied
    }

    /// The scenario completed before this one; the last for one that is not completed yet.
    fn before(&self, scenario: &[u8]) -> Option<&CompletedScenario> {
        let place = self.completed.iter().position(|completed| compare_folded(&completed.name, scenario).is_eq());
        self.completed[..place.unwrap_or(self.completed.len())].last()
    }

    /// `SaveCompletedScenario`: the player's civilization saved under the name that `save_civilization` gets, then the
    /// player's progress archive rewritten with every completed scenario, its civ points and civilization file.
    pub fn save_completed_scenario(
        &mut self,
        campaign: &[u8],
        scenario: &[u8],
        checksum: u32,
        civ_points: i32,
        save_civilization: impl FnOnce(&[u8]),
    ) -> fs::Result<()> {
        if !names_files(campaign, scenario, checksum) {
            return Err(Error::Failed);
        }
        let key = make_key(campaign, scenario, checksum);
        save_civilization(&key);
        let already = self.completed.iter().any(|completed| completed.name == scenario);
        if already {
            for completed in &mut self.completed {
                if compare_folded(&completed.name, scenario).is_eq() {
                    completed.civ_points = civ_points;
                }
            }
        } else {
            self.completed.push(CompletedScenario { name: scenario.to_vec(), key, civ_points });
        }
        let path = user_path();
        let spec = user_spec(&progress_file(campaign, checksum));
        let mut archive = ArchiveFile::new(Some(&spec.0));
        let mut set = |name: &[u8], value: &[u8]| archive.set_tag(list_name(name), list_name(value));
        set(CHECKSUM_KEY, (checksum as i32).to_string().as_bytes());
        set(NUM_SCENARIOS_COMPLETED_KEY, self.completed.len().to_string().as_bytes());
        let mut files: Vec<Vec<u8>> = Vec::new();
        for (i, completed) in (0..).zip(&self.completed) {
            set(&indexed(SCENARIO_NAME_KEY, i), &completed.name);
            set(&indexed(NUM_CIV_POINTS_AVAILABLE_KEY, i), completed.civ_points.to_string().as_bytes());
            let file = civilization_file(&completed.key);
            if find_on(&path, &file).is_err() {
                break;
            }
            files.push(file);
        }
        // (with a civilization missing the old archive stays)
        let complete = files.len() == self.completed.len();
        let created = if complete { create_archive(&mut archive, &spec.0, &files) } else { Ok(()) };
        for file in &files {
            if let Ok(found) = find_on(&path, file) {
                remove_file(found);
            }
        }
        created
    }
}

// ---- EECampaign::Load (a campaign archive's tags, password and scenario list)

/// A campaign: its archive's tags and its scenarios. The picker, the game and the editor each own theirs.
#[derive(Clone, Default)]
pub struct Campaign {
    info: CampaignInfo,
    scenarios: Vec<Vec<u8>>,
}

impl Campaign {
    /// An empty campaign of the game's data directory.
    pub(crate) fn new() -> Self {
        Self::in_directory(ee_base::ustring::startup_path(true).bytes())
    }

    fn in_directory(startup: &[u8]) -> Self {
        let directory = cat(&[list_name(startup), b"data\\"]);
        Self { info: CampaignInfo { directory, ..CampaignInfo::default() }, scenarios: Vec::new() }
    }

    pub(crate) fn field(&self, field: Field) -> &[u8] {
        self.info.field(field)
    }

    pub(crate) fn set_field(&mut self, field: Field, value: &[u8]) {
        *self.info.field_mut(field) = list_name(value).to_vec();
    }

    pub(crate) fn scenarios(&self) -> &[Vec<u8>] {
        &self.scenarios
    }

    pub(crate) fn set_scenarios(&mut self, names: Vec<Vec<u8>>) {
        self.scenarios = names;
    }
}

#[derive(Clone, Default)]
struct CampaignInfo {
    author_email: Vec<u8>,
    author_name: Vec<u8>,
    background: Vec<u8>,
    description: Vec<u8>,
    name: Vec<u8>,
    directory: Vec<u8>,
    password: Vec<u8>,
    required_civ: Vec<u8>,
}

#[derive(Clone, Copy)]
pub(crate) enum Field {
    AuthorEmail,
    AuthorName,
    Background,
    Description,
    Name,
    Directory,
    Password,
    RequiredCiv,
}

impl CampaignInfo {
    fn field(&self, field: Field) -> &[u8] {
        match field {
            Field::AuthorEmail => &self.author_email,
            Field::AuthorName => &self.author_name,
            Field::Background => &self.background,
            Field::Description => &self.description,
            Field::Name => &self.name,
            Field::Directory => &self.directory,
            Field::Password => &self.password,
            Field::RequiredCiv => &self.required_civ,
        }
    }

    fn field_mut(&mut self, field: Field) -> &mut Vec<u8> {
        match field {
            Field::AuthorEmail => &mut self.author_email,
            Field::AuthorName => &mut self.author_name,
            Field::Background => &mut self.background,
            Field::Description => &mut self.description,
            Field::Name => &mut self.name,
            Field::Directory => &mut self.directory,
            Field::Password => &mut self.password,
            Field::RequiredCiv => &mut self.required_civ,
        }
    }
}

fn save_tags(archive: &mut ArchiveFile, info: &CampaignInfo) {
    archive.set_tag(TAG_REQUIRED_CIV, if info.required_civ.is_empty() { b" " } else { &info.required_civ });
    archive.set_tag(TAG_BACKGROUND_IMAGE, &info.background);
    archive.set_tag(TAG_CAMPAIGN_NAME, &info.name);
    archive.set_tag(TAG_DESCRIPTION, &info.description);
    archive.set_tag(TAG_AUTHOR_NAME, &info.author_name);
    archive.set_tag(TAG_AUTHOR_EMAIL, &info.author_email);
    if !info.password.is_empty() {
        archive.set_tag(TAG_PASSWORD, &encrypt_password(&info.password));
    }
}

/// Preserve the original partial update on a missing required tag. The
/// optional background keeps its old value, unlike the civilization and password.
fn load_tags(campaign: &mut Campaign, archive: &ArchiveFile) -> bool {
    let civilization = tag(archive, TAG_REQUIRED_CIV).unwrap_or_default();
    campaign.set_field(Field::RequiredCiv, if civilization == b" " { b"" } else { civilization });
    if let Some(background) = tag(archive, TAG_BACKGROUND_IMAGE) {
        campaign.set_field(Field::Background, background);
    }
    for (key, field) in [
        (TAG_CAMPAIGN_NAME, Field::Name),
        (TAG_DESCRIPTION, Field::Description),
        (TAG_AUTHOR_NAME, Field::AuthorName),
        (TAG_AUTHOR_EMAIL, Field::AuthorEmail),
    ] {
        let Some(text) = tag(archive, key) else { return false };
        campaign.set_field(field, text);
    }
    let password = tag(archive, TAG_PASSWORD).filter(|text| !text.is_empty()).map(decrypt_password);
    campaign.set_field(Field::Password, &password.unwrap_or_default());
    true
}

/// The original removes four characters only from names longer than the extension.
fn scenario_stem(line: &[u8]) -> &[u8] {
    use ee_base::plat_core::utf8::{bytes_of_chars, char_len};
    let name = list_name(line);
    let len = char_len(name);
    if len > 4 {
        &name[..bytes_of_chars(name, len - 4)]
    } else {
        name
    }
}

/// `EECampaign::Load`: the campaign archive's tags (the required civilization, " " for none), its decrypted password
/// and scenario list (each scenario checked on disk when asked, its extension dropped); false with an error text.
pub(crate) fn campaign_load(campaign: &mut Campaign, file: &[u8], error: &mut ErrorText, check: bool) -> bool {
    let mut result = false;
    if let Some(spec) = find_data(file) {
        let mut archive = ArchiveFile::new(Some(&spec.0));
        if archive.open().is_ok() {
            if load_tags(campaign, &archive) {
                let list_file = scenario_list_file();
                if let Ok(mut file) = archive_member(&archive, &list_file) {
                    let mut names = Vec::new();
                    result = true;
                    while let Some(line) = read_scenario_line(&mut file) {
                        if check && !data_exists(&cat(&[b"Scenarios\\", &line])) {
                            format_error(error, string_ids::IDS_SCENARIO_DIDNT_EXIST_ON_DISK, &[&line]);
                            names.clear();
                            result = false;
                            break;
                        }
                        names.push(scenario_stem(&line).to_vec());
                    }
                    campaign.set_scenarios(names);
                } else {
                    set_error(error, string_ids::IDS_THERE_WAS_ERROR_READING_TAG);
                }
            } else {
                set_error(error, string_ids::IDS_THERE_WAS_ERROR_READING_TAG);
            }
        } else {
            set_error(error, string_ids::IDS_FILE_COULDNT_BE_OPENED);
        }
    } else {
        set_error(error, string_ids::IDS_FILE_COULDNT_BE_OPENED);
    }
    result
}

// ---- EECampaign's editor side (the campaign editor's Save and file list)

/// The archive's tag keys (the original's kEECampaign*Key).
const TAG_REQUIRED_CIV: &[u8] = b"RequiredCivName";
const TAG_BACKGROUND_IMAGE: &[u8] = b"BackgroundImage";
const TAG_CAMPAIGN_NAME: &[u8] = b"CampaignName";
const TAG_DESCRIPTION: &[u8] = b"CampaignDescription";
const TAG_AUTHOR_NAME: &[u8] = b"AuthorName";
const TAG_AUTHOR_EMAIL: &[u8] = b"AuthorEmail";
const TAG_PASSWORD: &[u8] = b"CampaignPassword";
const SCENARIO_LIST_KEY: &[u8] = b"ScenarioList.txt";

use ee_base::ustring::until_nul as list_name;

pub(crate) fn list_push(list: &mut Vec<Vec<u8>>, value: &[u8]) {
    list.push(list_name(value).to_vec());
}

fn add_media(files: &mut Vec<Vec<u8>>, file: &[u8]) {
    let name = list_name(file);
    if !files.iter().any(|item| item == name) {
        files.push(name.to_vec());
    }
}

/// The file on the data path.
fn find_data(file: &[u8]) -> Option<TempSpec> {
    DataFile::find(list_name(file)).ok().map(|found| found.0)
}

fn data_exists(file: &[u8]) -> bool {
    with_data_path(|path| path.has_file_bytes(list_name(file))) == Some(true)
}

/// `NotArchived`: the file lies outside the game's archives.
fn not_archived(file: &[u8]) -> bool {
    with_data_path(|path| path.is_archived(list_name(file))).flatten() != Some(true)
}

/// `ToLower` (`PlatMbsLwr`: the UTF-8 fold in place).
fn lower(text: &[u8]) -> Vec<u8> {
    let mut v = text.to_vec();
    ee_base::plat_core::utf8::map_in_place(&mut v, ee_base::plat_core::utf8::fold);
    v
}

/// `gResource->GetString(id, *error)`: a missing string leaves the text as it was.
fn set_error(error: &mut ErrorText, id: u32) {
    if let Some(text) = crate::gamecpp::wstr::resource_text(id.into()) {
        *error = Some(text);
    }
}

/// `sprintf(*error, <string id>, args...)` (at most two `%s` arguments).
fn format_error(error: &mut ErrorText, id: u32, args: &[&[u8]]) {
    let format = crate::gamecpp::wstr::resource_text(id.into()).unwrap_or_default();
    let arg = |i: usize| list_name(args.get(i).copied().unwrap_or(b""));
    *error = Some(format_two_s(&format, arg(0), arg(1)));
}

/// `sprintf(out, format, first, second)` where `format` has at most two `%s` specifiers.
fn format_two_s(format: &[u8], first: &[u8], second: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(format.len() + first.len() + second.len());
    let mut i = 0;
    let mut arg = 0u8;
    while i < format.len() {
        if format[i] == b'%' && i + 1 < format.len() {
            match format[i + 1] {
                b's' => {
                    match arg {
                        0 => out.extend_from_slice(first),
                        1 => out.extend_from_slice(second),
                        _ => {}
                    }
                    arg += 1;
                    i += 2;
                    continue;
                }
                b'%' => {
                    out.push(b'%');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        out.push(format[i]);
        i += 1;
    }
    out
}

/// The codec's text as the C++'s `UString` kept it: up to its first NUL.
fn up_to_nul(mut text: Vec<u8>) -> Vec<u8> {
    if let Some(end) = text.iter().position(|&c| c == 0) {
        text.truncate(end);
    }
    text
}

/// `EECampaign::EncryptPassword` (`UEEncryptUString` of a `UString` made from the text: capacity length + 1).
pub fn encrypt_password(password: &[u8]) -> Vec<u8> {
    let password = up_to_nul(password.to_vec());
    up_to_nul(ee_base::codec::encryption::encrypt_ustring(&password, password.len() + 1))
}

/// `EECampaign::DecryptPassword` (`UEDecryptUString`; a failed checksum still gives its text).
pub fn decrypt_password(password: &[u8]) -> Vec<u8> {
    let password = up_to_nul(password.to_vec());
    up_to_nul(ee_base::codec::encryption::decrypt_ustring(&password).0)
}

/// `GetScenarioListFile`: "Campaigns\<prefix>ScenarioList.txt".
fn scenario_list_file() -> Vec<u8> {
    cat(&[b"Campaigns\\", gobj::CAMPAIGN_FILE_PREFIX, SCENARIO_LIST_KEY])
}

/// A spec of "<startup volume><directory><file>".
fn new_spec(directory: &[u8], file: &[u8]) -> TempSpec {
    let mut spec = TempSpec::startup();
    spec.0.directory.assign_bytes(list_name(directory));
    spec.0.file.assign_bytes(list_name(file));
    spec
}

/// The file name a sound effect's file has on disk: as it is when it ends in .wav or .mp3, else with .wav, else
/// with .mp3; empty when none exists (`exists` answers for the data path).
pub fn sound_file(name: &[u8], exists: &mut dyn FnMut(&[u8]) -> bool) -> Vec<u8> {
    let n = name.len();
    if n > 4 && (name[n - 4..].eq_ignore_ascii_case(b".wav") || name[n - 4..].eq_ignore_ascii_case(b".mp3")) {
        return if exists(name) { name.to_vec() } else { Vec::new() };
    }
    for extension in [&b".wav"[..], b".mp3"] {
        let file = cat(&[name, extension]);
        if exists(&file) {
            return file;
        }
    }
    Vec::new()
}

/// `inPrefixed`'s file name: the prefix inserted where the sound's name starts (unchanged when it is not there).
pub fn prefixed_at(file: &[u8], name: &[u8], prefix: &[u8]) -> Vec<u8> {
    match find(file, name, 0) {
        Some(position) if position < file.len() => cat(&[&file[..position], prefix, &file[position..]]),
        _ => file.to_vec(),
    }
}

/// `ListEffectSound`: an effect's sound (.wav or .mp3, optionally prefixed) into the list
/// unless archived or listed; false with its name as the error when the sound is missing.
fn list_effect_sound(sound: &[u8], files: &mut Vec<Vec<u8>>, error: &mut Vec<u8>, prefixed: bool) -> bool {
    if sound.is_empty() {
        return true;
    }
    let name = cat(&[b"Sounds\\", sound]);
    let mut file = sound_file(&name, &mut |file| data_exists(file));
    if file.is_empty() {
        *error = cat(&[&name, b"\n"]);
        return false;
    }
    if not_archived(&file) {
        if prefixed {
            file = prefixed_at(&file, sound, gobj::CAMPAIGN_FILE_PREFIX);
        }
        add_media(files, &file);
    }
    true
}

/// `ListEffectSounds`: the sounds of every effect of the scenario's saved scenario manager; the missing ones'
/// names appended to `error`.
fn list_effect_sounds(
    file: &[u8],
    files: &mut Vec<Vec<u8>>,
    error: &mut Vec<u8>,
    prefixed: bool,
    sim_world: &mut ee_sim::World,
) -> bool {
    let Ok(sounds) = crate::gamecpp::persist_save::scenario_effect_sounds(file, sim_world) else {
        return false;
    };
    let mut result = true;
    let mut missing = Vec::new();
    for sound in &sounds {
        if !list_effect_sound(sound, files, &mut missing, prefixed) {
            result = false;
            error.extend_from_slice(&missing);
        }
    }
    result
}

/// Resolve a scenario header's sound and map together. Only a complete list
/// is used, but both missing names must be reported in order.
fn header_media(
    names: [Vec<u8>; 2],
    prefix: Option<&[u8]>,
    find: &mut dyn FnMut(&str) -> bool,
) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    use ee_sim::scenario::entry::{media_file, ScenarioMedia};
    let none = ee_base::util::strings::resource_string(string_ids::IDS_SE_MAP_NONE as u16).unwrap_or("");
    let prefix = prefix.map(String::from_utf8_lossy);
    let mut files = Vec::new();
    let mut missing = Vec::new();
    let [sound, picture] = &names;
    for (media, name) in [(ScenarioMedia::Sound, sound), (ScenarioMedia::MapPicture, picture)] {
        let name = String::from_utf8_lossy(name);
        match media_file(&name, none, media, prefix.as_deref(), find) {
            Ok(Some(file)) => files.push(file.to_ascii_lowercase().into_bytes()),
            Ok(None) => {}
            Err(first) => {
                missing.extend_from_slice(first.as_bytes());
                missing.push(b'\n');
            }
        }
    }
    if missing.is_empty() {
        Ok(files)
    } else {
        Err(missing)
    }
}

/// `ListScenarioMedia`: a scenario's media files (lower case) and effect sounds that are not archived into the list
/// (no duplicates); false with an error naming the missing ones (or the differing scenario).
fn list_scenario_media(
    campaign: &Campaign,
    file: &[u8],
    files: &mut Vec<Vec<u8>>,
    error: &mut ErrorText,
    prefixed: bool,
    sim_world: &mut ee_sim::World,
) -> bool {
    let mut media_error = Vec::new();
    let mut result = false;
    let mut media_failed = false;
    if let Some(mut spec) = find_data(file) {
        let mut header = crate::gamecpp::persist_parts::Header::new(sim_world);
        let loaded =
            crate::gamecpp::persist_parts::load_header_file(&mut header, GameFile::of_temp(&mut spec), sim_world);
        if loaded.is_ok() {
            // Copy just the sound and map names, releasing the header before looking up files.
            let names = [&header.media.sound_file, &header.media.map_file].map(|name| name.bytes().to_vec());
            let prefix = prefixed.then_some(gobj::CAMPAIGN_FILE_PREFIX);
            match header_media(names, prefix, &mut |path| data_exists(path.as_bytes())) {
                Ok(media) => {
                    for item in media {
                        if !not_archived(&item) {
                            continue;
                        }
                        add_media(files, &lower(&item));
                    }
                    result = true;
                }
                Err(missing) => {
                    media_error = missing;
                    media_failed = true;
                }
            }
            if !list_effect_sounds(file, files, &mut media_error, prefixed, sim_world) {
                result = false;
                media_failed = true;
            }
        }
        drop(header);
    }
    if !result {
        if media_failed {
            format_error(error, string_ids::IDS_FILES_BELOW_ARE_USED_IN_SCENARIO, &[file]);
            if let Some(text) = error {
                text.extend_from_slice(&cat(&[b"\n\n", list_name(&media_error)]));
            }
        } else {
            let name = campaign.field(Field::Name);
            format_error(error, string_ids::IDS_CAMPAIGN_HAS_SCENARIO_WHICH_DIFFERS, &[name, file]);
        }
    }
    result
}

/// `ListScenarioFiles`: every scenario file (when `add`; optionally prefixed) with its media and sounds, then the
/// background image; false at the first scenario whose files are missing.
pub(crate) fn list_scenario_files(
    campaign: &Campaign,
    files: &mut Vec<Vec<u8>>,
    error: &mut ErrorText,
    add: bool,
    prefixed: bool,
    sim_world: &mut ee_sim::World,
) -> bool {
    let extension = gobj::SCENARIO_EXTENSION;
    let prefix = gobj::CAMPAIGN_FILE_PREFIX;
    let mut result = true;
    for scenario in campaign.scenarios() {
        let file = cat(&[b"Scenarios\\", scenario, extension]);
        if add {
            list_push(
                files,
                &if prefixed { cat(&[b"Scenarios\\", prefix, scenario, extension]) } else { file.clone() },
            );
        }
        if !list_scenario_media(campaign, &file, files, error, prefixed, sim_world) {
            result = false;
            break;
        }
    }
    let none = crate::gamecpp::wstr::resource_text(string_ids::IDS_SE_MAP_NONE.into()).unwrap_or_default();
    let background = campaign.field(Field::Background);
    if !background.is_empty() && background != none.as_slice() {
        list_push(files, &cat(&[b"Scenarios\\", if prefixed { prefix } else { b"" }, background]));
    }
    result
}

/// `CopyScenarioFiles`: each file of `sources` copied beside itself under the prefixed name `copies` gets (the
/// prefixed list, filled here); whether every one was copied.
fn copy_scenario_files(
    campaign: &Campaign,
    sources: &[Vec<u8>],
    copies: &mut Vec<Vec<u8>>,
    sim_world: &mut ee_sim::World,
) -> bool {
    let mut result = false;
    if list_scenario_files(campaign, copies, &mut None, true, true, sim_world) {
        let mut copied = 0;
        for (k, copy) in copies.iter().enumerate() {
            let Some(source) = sources.get(k) else { break };
            let Some(mut spec) = find_data(source) else { break };
            let path = spec.0.full_path_bytes();
            let position = find(&lower(&path), &lower(source), 0).map_or(path.len(), |at| at.min(path.len()));
            let destination = c_string(&cat(&[&path[..position], copy]));
            if spec.0.as_file_mut().copy(&destination, false, false).is_err() {
                break;
            }
            copied += 1;
        }
        result = copied == copies.len();
    }
    result
}

/// `CreateScenarioList`: the scenario list (a scenario file name per line) written to `file` in the campaign's
/// directory; false with an error text.
fn create_scenario_list(campaign: &Campaign, file: &[u8], error: &mut ErrorText) -> bool {
    let mut spec = new_spec(campaign.field(Field::Directory), file);
    let spec = GameFile::of_temp(&mut spec);
    let _ = spec.as_file_mut().delete();
    let mut result =
        spec.as_file_mut().create().and_then(|()| spec.as_file_mut().open(ee_base::lle_enums::FileAccess::Write));
    if result.is_ok() {
        let extension = gobj::SCENARIO_EXTENSION;
        for scenario in campaign.scenarios() {
            result = write_scenario_line(spec, &cat(&[scenario, extension]));
            if result.is_err() {
                break;
            }
        }
        if result.is_err() {
            set_error(error, string_ids::IDS_THERE_WAS_ERROR_WRITING_CAMPAIGN);
        }
    } else {
        set_error(error, string_ids::IDS_COULDNT_OPEN_CAMPAIGN_FOR_WRITING);
    }
    result.is_ok() && spec.as_file_mut().close().is_ok()
}

/// `SaveArchive`: the archive made of the scenario list file and the copies of every scenario file, the copies
/// deleted afterwards.
fn save_archive(
    campaign: &Campaign,
    archive: &mut ArchiveFile,
    error: &mut ErrorText,
    sim_world: &mut ee_sim::World,
) -> bool {
    let mut files = Vec::new();
    let mut copied = Vec::new();
    let mut result = false;
    if list_scenario_files(campaign, &mut files, error, true, false, sim_world) {
        let list_file = scenario_list_file();
        if create_scenario_list(campaign, &list_file, error) {
            if copy_scenario_files(campaign, &files, &mut copied, sim_world) {
                let mut directory = TempSpec::startup();
                directory.0.directory.assign_bytes(list_name(campaign.field(Field::Directory)));
                let names = copied.iter().chain(std::iter::once(&list_file));
                if create_archive(archive, &directory.0, names).is_ok() {
                    result = true;
                } else {
                    set_error(error, string_ids::IDS_THERE_WAS_ERROR_WRITING_CAMPAIGN);
                }
            }
            if !list_file.is_empty() {
                copied.push(list_file);
            }
            for name in copied {
                if let Some(spec) = find_data(&name) {
                    remove_file(spec);
                }
            }
        }
    }
    result
}

/// `EECampaign::Save`: the archive "Campaigns\<name><extension>" in the campaign's directory with its tags (the
/// password encrypted), then its files; needs a name; false with an error text.
pub(crate) fn campaign_save(campaign: &Campaign, error: &mut ErrorText, sim_world: &mut ee_sim::World) -> bool {
    let info = &campaign.info;
    if info.name.is_empty() {
        set_error(error, string_ids::IDS_YOU_MUST_ENTER_NAME_FOR_YOUR_CAMPAIGN);
        return false;
    }
    let extension = gobj::CAMPAIGN_EXTENSION;
    let spec = new_spec(&info.directory, &cat(&[b"Campaigns\\", &info.name, extension]));
    let mut archive = ArchiveFile::new(Some(&spec.0));
    save_tags(&mut archive, info);
    save_archive(campaign, &mut archive, error, sim_world)
}

/// `EECampaignFormManager::UpdateChecksum`: the chosen campaign file's checksum ("Campaigns\<name><extension>" on
/// the data path; 0 when it is missing).
#[cfg(not(test))]
pub(crate) fn campaign_checksum(campaign_name: &[u8]) -> u32 {
    let name = cat(&[campaign_name, gobj::CAMPAIGN_EXTENSION]);
    let Some(mut directory) = find_data(&cat(&[b"Campaigns\\", &name])) else {
        return 0;
    };
    let pattern = CString::new(list_name(&name)).unwrap_or_default();
    directory.0.file.assign_bytes(b"");
    crate::gamecpp::entry::directory_checksum(directory.0.as_file_mut(), &pattern)
}

/// The built-in campaigns: the three of the Art of Conquest, the demo's and the tutorial. Each with the string that
/// holds its file's checksum.
const BUILT_IN_CAMPAIGNS: [(&[u8], u16); 5] = [
    (gobj::CAMPAIGN_ROMAN, 0x32),
    (gobj::CAMPAIGN_PACIFIC, 0x33),
    (gobj::CAMPAIGN_ASIAN, 0x34),
    (gobj::CAMPAIGN_DEMO, 0x37),
    (gobj::CAMPAIGN_LEARNING, 0x36),
];

/// `EECampaignFormManager::GetBuiltInCampaign`: the expected checksum of a built-in campaign, whatever the case of its
/// name, else 0.
pub fn built_in_campaign(name: &[u8]) -> u32 {
    let campaign = BUILT_IN_CAMPAIGNS.iter().find(|(built_in, _)| compare_folded(name, built_in).is_eq());
    campaign.map_or(0, |(_, string)| built_in_checksum(*string))
}

/// The checksum a built-in campaign's file must have (EELoadNetworkSettings); 1 when the string is missing. The
/// catalog is fixed for the process, so there is nothing to keep.
fn built_in_checksum(string: u16) -> u32 {
    ee_base::util::strings::resource_string(string)
        .map_or(1, |text| crate::gamecpp::startup::startup_strtoul(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_built_in_checksums_come_from_their_strings() {
        let sums: Vec<u32> = BUILT_IN_CAMPAIGNS.map(|(_, string)| built_in_checksum(string)).to_vec();
        assert_eq!(sums, [3681773574, 2426336588, 3616364484, 3229516276, 4065261160]);
    }

    #[test]
    fn an_error_text_keeps_the_last_resource_that_exists() {
        let mut error = None;
        set_error(&mut error, string_ids::IDS_FILE_COULDNT_BE_OPENED);
        let text = error.clone();
        assert!(text.as_ref().is_some_and(|t| !t.is_empty() && !t.contains(&0)));
        set_error(&mut error, 0xffff);
        assert_eq!(error, text);
        format_error(&mut error, 0xffff, &[b"unused"]);
        assert_eq!(error.as_deref(), Some(&b""[..]));
        assert_eq!(format_two_s(b"%s: 5%% of %s, %s%d", b"one", b"two"), b"one: 5% of two, %d");
    }

    #[test]
    fn campaigns_own_their_text_and_scenarios() {
        let mut first = Campaign::in_directory(b"C:\\Games\\");
        let second = Campaign::in_directory(b"");
        assert_eq!(first.field(Field::Directory), b"C:\\Games\\data\\");
        assert_eq!(second.field(Field::Directory), b"data\\");
        first.set_field(Field::Name, "Île 灯台\0ignore".as_bytes());
        assert_eq!(first.field(Field::Name), "Île 灯台".as_bytes());
        first.set_scenarios(vec![b"one".to_vec(), b"two".to_vec(), b"one".to_vec()]);
        // a copy that is loaded or saved is not the one the screens change meanwhile
        let saved = first.clone();
        first.set_scenarios(Vec::new());
        first.set_field(Field::Name, b"next");
        assert_eq!(saved.scenarios(), [b"one".to_vec(), b"two".to_vec(), b"one".to_vec()]);
        assert_eq!(saved.field(Field::Name), "Île 灯台".as_bytes());
        assert!(first.scenarios().is_empty() && second.field(Field::Name).is_empty());
    }

    #[test]
    fn campaign_tags_preserve_partial_load_and_optional_field_rules() {
        let mut id = Campaign::in_directory(b"");
        id.set_field(Field::Background, b"previous.jpg");
        id.set_field(Field::RequiredCiv, b"old.civ");
        id.set_field(Field::Description, b"old");
        id.set_field(Field::Password, b"previous");
        let mut archive = ArchiveFile::new(None);
        archive.set_tag(TAG_CAMPAIGN_NAME, b"New");
        archive.set_tag(TAG_REQUIRED_CIV, b" ");
        archive.set_tag(TAG_AUTHOR_NAME, b"Author");
        assert_eq!(tag(&archive, b"absent"), None);
        assert!(!load_tags(&mut id, &archive));
        assert!(id.field(Field::RequiredCiv).is_empty());
        assert_eq!(id.field(Field::Name), b"New");
        assert_eq!(id.field(Field::Description), b"old");
        assert!(id.field(Field::AuthorName).is_empty());
        assert_eq!(id.field(Field::Password), b"previous");
        archive.set_tag(TAG_DESCRIPTION, b"Desc");
        archive.set_tag(TAG_AUTHOR_EMAIL, b"abc@def");
        assert!(load_tags(&mut id, &archive));
        assert_eq!(id.field(Field::Background), b"previous.jpg");
        assert!(id.field(Field::Password).is_empty());
        archive.set_tag(TAG_REQUIRED_CIV, b"player.civ");
        archive.set_tag(TAG_PASSWORD, &encrypt_password(b"secret"));
        archive.set_tag(TAG_BACKGROUND_IMAGE, b"new.jpg");
        assert!(load_tags(&mut id, &archive));
        assert_eq!(id.field(Field::AuthorEmail), b"abc@def");
        assert_eq!(id.field(Field::AuthorName), b"Author");
        assert_eq!(id.field(Field::RequiredCiv), b"player.civ");
        assert_eq!(id.field(Field::Password), b"secret");
        assert_eq!(id.field(Field::Background), b"new.jpg");
    }

    #[test]
    fn campaign_metadata_round_trips_with_encrypted_password_and_blank_civilization() {
        let mut source = Campaign::in_directory(b"source");
        let mut destination = Campaign::in_directory(b"destination");
        let fields = [
            (Field::Name, "Île"),
            (Field::AuthorEmail, "a@example.org"),
            (Field::AuthorName, "作者"),
            (Field::Background, "bg.jpg"),
            (Field::Description, "A story"),
            (Field::Password, "secret"),
        ];
        for (field, text) in fields {
            source.set_field(field, text.as_bytes());
        }
        let mut archive = ArchiveFile::new(None);
        save_tags(&mut archive, &source.info);
        assert_eq!(archive.get_tag(TAG_REQUIRED_CIV), Some(b" ".as_slice()));
        assert_eq!(archive.get_tag(TAG_PASSWORD), Some(encrypt_password(b"secret").as_slice()));
        assert!(archive.get_tag(b"Directory").is_none());
        assert!(load_tags(&mut destination, &archive));
        for (field, text) in fields {
            assert_eq!(destination.field(field), text.as_bytes());
        }
        assert!(destination.field(Field::RequiredCiv).is_empty());
        assert_eq!(destination.field(Field::Directory), b"destinationdata\\");
    }

    #[test]
    fn progress_is_kept_only_under_names_that_stay_in_the_player_s_folder() {
        let unsaved = |_: &[u8]| panic!("a civilization saved");
        let failed = Err(Error::Failed);
        for name in [&b"..\\..\\x"[..], b"a/b", b"C:x"] {
            let one = CompletedScenario { name: b"One".to_vec(), ..Default::default() };
            let mut progress = CampaignProgress { completed: vec![one] };
            assert_eq!(progress.save_completed_scenario(b"Camp", name, 1, 0, unsaved), failed);
            assert_eq!(progress.save_completed_scenario(name, b"Two", 1, 0, unsaved), failed);
            assert_eq!(progress.completed.len(), 1);
            assert_eq!(progress.load(name, 1, true), failed);
            assert!(progress.completed.is_empty());
        }
        assert!(names_files(b"The Greeks", b"1. Coming Ashore", 0xffff_ffff));
    }

    #[test]
    fn civilization_member_is_case_insensitive_and_outlives_its_archive() {
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("ee_campaign_{}_{id}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("start.civ"), b"civilization data").unwrap();
        let native = format!("{}{}", root.display(), std::path::MAIN_SEPARATOR);
        let path = if cfg!(windows) { native } else { format!("C:{}", native.replace('/', "\\")) };
        let (volume, folder) = path.as_bytes().split_at(2);
        let mut directory = TempSpec::new();
        directory.0.volume.assign_bytes(volume);
        directory.0.directory.assign_bytes(folder);
        let mut search = FsPath::default();
        search.add_directory(&directory.0, true);
        assert_eq!(find_on(&search, b"missing.civ").err(), Some(ee_base::fs::Error::NotFound));
        assert_eq!(find_on(&search, b"start.civ").expect("found").0.file.bytes(), b"start.civ");

        let mut target = TempSpec::clone_from(&directory.0);
        target.0.file.assign_bytes(b"progress.ssa");
        let mut archive = ArchiveFile::new(Some(&target.0));
        assert_eq!(create_archive(&mut archive, &directory.0, &[b"start.civ".to_vec()]), Ok(()));
        assert_eq!(archive.open(), Ok(()));
        assert_eq!(archive_member(&archive, b"missing.civ").err(), Some(Error::NotFound));
        let member = archive_member(&archive, b"START.CIV").unwrap();
        drop(archive);
        let sum = b"civilization data".iter().map(|&byte| u32::from(byte)).sum();
        assert_eq!(archived_byte_sum(&target.0, b"START.CIV"), Some(sum));
        assert_eq!(archived_byte_sum(&target.0, b"missing.civ"), None);
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(archived_byte_sum(&target.0, b"START.CIV"), None);
        assert_eq!(member.contents(), b"civilization data");
    }

    #[test]
    fn archive_members_retain_order_duplicates_and_the_original_nul_boundary() {
        let names = [b"prefix\\one.civ\0tail".to_vec(), b"two.civ".to_vec(), b"two.civ".to_vec()];
        let members = archive_names(&names);
        drop(names);
        assert_eq!(
            members.iter().map(|name| name.bytes()).collect::<Vec<_>>(),
            [b"prefix\\one.civ".as_slice(), b"two.civ", b"two.civ"]
        );
    }

    #[test]
    fn scenario_lines_round_trip_and_ignore_an_incomplete_last_record() {
        let mut file = ee_base::fs::MemoryBuffer::new(8, true, 1);
        for name in ["灯台.scn", "two.scn\0tail", ""] {
            assert_eq!(write_scenario_line(&mut file, name.as_bytes()), Ok(()));
        }
        // Four bytes promised, only two present.
        assert_eq!(file.write(&[4, 0, 0, 0, b'x', b'y']), Ok(6));
        assert_eq!(file.set_position(0, 0), Ok(()));
        for name in ["灯台.scn", "two.scn", ""] {
            assert_eq!(read_scenario_line(&mut file).as_deref(), Some(name.as_bytes()));
        }
        assert_eq!(read_scenario_line(&mut file), None);
    }

    #[test]
    fn campaign_names_preserve_order_duplicates_and_character_boundaries() {
        let mut scenarios = Vec::new();
        for line in ["灯台.scn", "Été.scn", "灯台.scn", ".scn", "x.scn\0ignored"] {
            list_push(&mut scenarios, scenario_stem(line.as_bytes()));
        }
        assert_eq!(scenarios, ["灯台", "Été", "灯台", ".scn", "x"].map(|s| s.as_bytes().to_vec()));
    }

    #[test]
    fn scenario_header_keeps_sound_before_map_and_reports_all_missing_files() {
        let names = [b"Voice".to_vec(), b"Island".to_vec()];
        let files = header_media(names.clone(), Some(b"Pre_"), &mut |path| {
            matches!(path, "Sounds\\Voice.mp3" | "Scenarios\\Island.jpg")
        });
        assert_eq!(files, Ok(vec![b"sounds\\pre_voice.mp3".to_vec(), b"scenarios\\pre_island.jpg".to_vec()]));
        assert_eq!(header_media(names, None, &mut |_| false), Err(b"Voice.wav\nIsland.jpg\n".to_vec()));
    }

    #[test]
    fn media_is_unique_by_exact_name_up_to_the_terminator() {
        let mut files = vec![b"voice.wav".to_vec()];
        add_media(&mut files, b"voice.wav\0suffix");
        add_media(&mut files, b"Voice.wav");
        add_media(&mut files, b"\xff.mp3");
        add_media(&mut files, b"\xff.mp3");
        assert_eq!(files, [b"voice.wav".to_vec(), b"Voice.wav".to_vec(), b"\xff.mp3".to_vec()]);
    }

    #[test]
    fn a_sound_is_found_as_named_or_with_an_extension() {
        let have = |names: &'static [&'static [u8]]| move |file: &[u8]| names.contains(&file);
        assert_eq!(sound_file(b"Sounds/a.WAV", &mut have(&[b"Sounds/a.WAV"])), b"Sounds/a.WAV");
        assert_eq!(sound_file(b"Sounds/a.mp3", &mut have(&[])), b"");
        assert_eq!(sound_file(b"Sounds/a", &mut have(&[b"Sounds/a.wav", b"Sounds/a.mp3"])), b"Sounds/a.wav");
        assert_eq!(sound_file(b"Sounds/a", &mut have(&[b"Sounds/a.mp3"])), b"Sounds/a.mp3");
        assert_eq!(sound_file(b"Sounds/a", &mut have(&[])), b"");
        // four characters or fewer never count as an extension
        assert_eq!(sound_file(b".wav", &mut have(&[b".wav.wav"])), b".wav.wav");
    }

    #[test]
    fn the_prefix_goes_where_the_name_starts() {
        assert_eq!(prefixed_at(b"Sounds/a.wav", b"a", b"Pre_"), b"Sounds/Pre_a.wav");
        assert_eq!(prefixed_at(b"Sounds/b.wav", b"x", b"Pre_"), b"Sounds/b.wav");
    }

    #[test]
    fn a_password_survives_its_encryption() {
        for password in [&b"secret"[..], b"a", b"Pass word 123"] {
            let encrypted = encrypt_password(password);
            assert_ne!(encrypted, password);
            assert_eq!(decrypt_password(&encrypted), password);
        }
    }

    #[test]
    fn lower_folds_as_platmbslwr() {
        assert_eq!(lower(b"Scenarios/ABC.Scn"), b"scenarios/abc.scn");
    }

    use super::*;

    #[test]
    fn atoi_reads_as_the_c_runtime() {
        assert_eq!(atoi(b"  42x"), 42);
        assert_eq!(atoi(b"-7"), -7);
        assert_eq!(atoi(b"+3"), 3);
        assert_eq!(atoi(b"abc"), 0);
        assert_eq!(atoi(b""), 0);
    }

    #[test]
    fn keys_and_tags_are_the_sprintf_texts() {
        assert_eq!(make_key(b"Camp", b"Scen 1", 0xffff_ffff), b"Camp.Scen 1.-1".to_vec());
        assert_eq!(make_key(b"A", b"B", 12), b"A.B.12".to_vec());
        assert_eq!(indexed(SCENARIO_NAME_KEY, 7), b"ScenarioName007".to_vec());
        assert_eq!(indexed(NUM_CIV_POINTS_AVAILABLE_KEY, 1234), b"NumCivPointsAvailable1234".to_vec());
    }

    #[test]
    fn a_new_progress_is_empty() {
        assert!(CampaignProgress::default().completed.is_empty());
    }

    #[test]
    fn a_scenario_starts_with_what_the_one_before_it_left() {
        let completed = |name: &[u8]| CompletedScenario { name: name.to_vec(), ..Default::default() };
        let progress = CampaignProgress { completed: vec![completed(b"One"), completed(b"Two")] };
        let before = |name: &[u8]| progress.before(name).map(|scenario| scenario.name.as_slice());
        assert_eq!(before(b"one"), None);
        assert_eq!(before(b"Two"), Some(&b"One"[..]));
        assert_eq!(before(b"Three"), Some(&b"Two"[..]));
    }
}
