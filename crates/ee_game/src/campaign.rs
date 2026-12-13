//! A player's progress through a campaign (`EECampaignProgress`, world lane round 1) whole in Rust: the completed
//! scenarios, their civilization keys and civ points, read from and written to the player's progress archive
//! ("Users\<player>\<campaign><checksum>.ssa"), and the civilization a campaign scenario starts with. The C++ class is
//! a handle and one-statement forwards; each C++ call is one operation ([`EeCampaignCpp`]) answered by
//! `ee_campaigncpp` (`src/Empire Earth/Campaign/EECampaignProgress.cpp`).

use std::ffi::c_void;

/// The progress' calls into the file system and the game (p: the object a call names).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeCampaignCpp {
    /// `gStartupVolume` into the sink a0
    StartupVolume = 1,
    StartupDirectory,
    /// the saved-game extension (`gU530B88`, ".ssa")
    ArchiveExtension,
    /// `new FSPath`
    PathNew,
    PathDereference,
    /// `AddDirectory(*(FSFileSpec*)a0, true)`
    PathAddDirectory,
    /// `FindFile(UString(a0), *(FSFileSpec**)a1)`
    PathFindFile,
    SpecDelete,
    /// `Delete()` of the file
    SpecRemove,
    ArchiveNew,
    ArchiveOpen,
    ArchiveClose,
    ArchiveDelete,
    ArchiveSetTag,
    /// `FindFile(UString(a0), *(FSMemoryFile**)a1)`
    ArchiveFindFile,
    /// `Copy(UString(a0), false, true)` of the archived file
    MemoryCopy,
    AvailablePoints,
    AddPoints,
    CivBuilderEdit,
    CivBuilderSave,
    CivBuilderFree,
    /// Apply the civilization named by a0 to the current player.
    ApplyCivilization,
    // ---- EECampaign::Load (p: the EECampaign, or the UWideString or file named)
    MemberRequiredCiv,
    MemberBackgroundImage,
    MemberCampaignName,
    MemberDescription,
    MemberAuthorName,
    MemberAuthorEmail,
    MemberPassword,
    /// `*(UWideString*)p = a0`
    WideAssign,
    /// `gDataPath->FindFile(UString(a0), *(FSFileSpec**)a1)`
    DataPathFindFile,
    DataPathExists,
    /// `GetTag(a0, *(UWideString*)a1)`
    ArchiveGetTagInto,
    MemoryDelete,
    ScenariosClear,
    ScenariosPush,
    ErrorReadingTag,
    ErrorCouldntOpen,
    // ---- EECampaign's editor side (Save, the file lists; p: the object named)
    /// a `UWideString`'s text into the sink a0
    WideText,
    /// `*(UWideString*)p += a0`
    WideAppend,
    /// `new UWideString`
    WideNew,
    WideDelete,
    MemberDirectory,
    ScenarioCount,
    /// Scenario a1 into the sink a0.
    ScenarioAt,
    /// `gScenarioExtension` into the sink a0
    ScenarioExtension,
    /// `gCampaignExtension` into the sink a0
    CampaignExtension,
    /// `gU52A280` (the campaign scenarios' prefix) into the sink a0
    ScenarioPrefix,
    /// `gResource->GetString(a0, *(UWideString*)p)`
    ResourceString,
    /// `sprintf(*(UWideString*)p, *(UWideString*)a0, a1, a2)`
    Sprintf,
    /// `new FSFileSpec`
    SpecNew,
    SpecSetStartupVolume,
    SpecSetDirectory,
    SpecSetFile,
    SpecCreate,
    SpecOpenWrite,
    SpecClose,
    /// `Copy(UString(a0), false, false)`
    SpecCopy,
    /// volume + directory + file into the sink a0
    SpecPathText,
    /// `gDataPath->GetFileArchiveStatus(a0, *(bool*)a1)`
    ArchiveStatus,
    /// `EEGetFileChecksum(*(FSFileSpec*)p, UString(a0), 0)`
    FileChecksum,
    /// built-in campaign a1's name (gCampaignAOCRoman .. gCampaignEELearning) into the sink a0
    BuiltInName,
    /// built-in campaign a0's checksum (gAOCRomanChecksum ..)
    BuiltInChecksum,
}

use EeCampaignCpp as O;

/// The tests run no C++: a call is a bug of the test.
#[cfg(test)]
fn h_impl(op: O, _: P, _: &[i64; 4]) -> i64 {
    panic!("no C++ in the tests ({op:?})")
}

#[cfg(not(test))]
fn h_impl(op: O, p: P, a: &[i64; 4]) -> i64 {
    crate::campaign_host::answer(op, p, a)
}

type P = usize;

/// Case-insensitive UTF-8 comparison (`PlatMbsICmp`).
fn mbs_icmp(a: &[u8], b: &[u8]) -> i32 {
    ee_base::plat_core::utf8::compare_folded(a, b)
}

fn h(op: O, p: P, a: &[i64]) -> i64 {
    let mut ai = [0i64; 4];
    ai[..a.len()].copy_from_slice(a);
    h_impl(op, p, &ai)
}

/// The text sink filled by `campaign_host`.
pub struct EeCampaignText(Vec<u8>);

impl EeCampaignText {
    /// Appends `bytes` to this sink.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn push(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

fn text(op: O, p: P, a: &[i64]) -> Vec<u8> {
    let mut sink = EeCampaignText(Vec::new());
    let mut ai = vec![&mut sink as *mut EeCampaignText as usize as i64];
    ai.extend_from_slice(a);
    h(op, p, &ai);
    sink.0
}

/// A C string for one call.
struct C(Vec<u8>);

impl C {
    fn new(bytes: &[u8]) -> Self {
        let mut v = bytes.split(|&c| c == 0).next().unwrap_or(&[]).to_vec();
        v.push(0);
        C(v)
    }
    fn a(&self) -> i64 {
        self.0.as_ptr() as usize as i64
    }
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

const ERROR_OK: i32 = 0;
const SCENARIO_NAME_KEY: &str = "ScenarioName";
const NUM_SCENARIOS_COMPLETED_KEY: &[u8] = b"NumScenariosCompleted";
const NUM_CIV_POINTS_AVAILABLE_KEY: &str = "NumCivPointsAvailable";
const CHECKSUM_KEY: &[u8] = b"Checksum";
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

/// "<name><index, at least three digits>" (`"%s%.03ld"`).
fn indexed(name: &str, index: u32) -> Vec<u8> {
    format!("{}{:03}", name, index as i32).into_bytes()
}

/// `EECampaignProgress`' lists (the C++ class's handle).
#[derive(Debug, Default)]
pub struct EeCampaignProgress {
    pub completed: Vec<Vec<u8>>,
    pub keys: Vec<Vec<u8>>,
    pub points: Vec<i32>,
    pub count: i32,
}

/// A tag's value through the C++'s `GetTag`, which writes it only when the tag is there (`value` in and out).
fn get_tag(archive: P, name: &[u8], value: &mut Vec<u8>) -> i32 {
    let wide = h(O::WideNew, 0, &[]) as P;
    set_wide(wide, value);
    let result = tag_into(archive, name, wide);
    *value = wide_text(wide);
    h(O::WideDelete, wide, &[]);
    result
}

/// "<startup volume><startup directory>Users\<user>\<file>" as a new spec (the caller deletes it).
fn user_spec(user: &[u8], file: &[u8]) -> P {
    let directory = cat(&[&text(O::StartupDirectory, 0, &[]), b"Users\\", user, b"\\"]);
    new_spec(&directory, file)
}

/// The player's folder added to a path.
fn add_user_directory(path: P, user: &[u8]) {
    let spec = user_spec(user, b"");
    h(O::PathAddDirectory, path, &[spec as i64]);
    h(O::SpecDelete, spec, &[]);
}

/// Hold each record through archive creation. Only the path up to the first
/// NUL was part of the old name. Ordering and duplicates are significant.
fn archive_names<'a>(names: impl IntoIterator<Item = &'a Vec<u8>>) -> Vec<ee_base::ustring::OwnedUString> {
    names.into_iter().map(|s| ee_base::ustring::OwnedUString::from_bytes(list_name(s))).collect()
}

fn create_archive<'a>(archive: P, directory: P, names: impl IntoIterator<Item = &'a Vec<u8>>) -> i32 {
    let owners = archive_names(names);
    let files: Vec<_> = owners.iter().map(|s| ee_base::fs::spec::EeFsString { rec: s.rec }).collect();
    let root = ee_base::fs::CppFile(directory as *mut c_void);
    crate::screens::file_archive::with(archive, |a| a.create_list(root.as_file().as_spec(), &files, 0x1000))
}

fn read_scenario_line(file: &mut dyn ee_base::fs::FsFile) -> Option<Vec<u8>> {
    let mut line = ee_base::ustring::OwnedUString::from_bytes(b"");
    let status = ee_base::ustring::fileio::ustring_load(line.as_record_mut()?, file);
    (status == ERROR_OK).then(|| line.bytes().to_vec())
}

fn write_scenario_line(file: &mut dyn ee_base::fs::FsWrite, name: &[u8]) -> i32 {
    let line = ee_base::ustring::OwnedUString::from_bytes(list_name(name));
    ee_base::ustring::fileio::ustring_save(line.as_record().expect("new scenario line"), file)
}

fn user_file(user: &[u8], tail: &[&[u8]]) -> Vec<u8> {
    let volume = text(O::StartupVolume, 0, &[]);
    let directory = text(O::StartupDirectory, 0, &[]);
    let mut parts: Vec<&[u8]> = vec![&volume, &directory, b"Users\\", user, b"\\"];
    parts.extend_from_slice(tail);
    cat(&parts)
}

impl EeCampaignProgress {
    fn clear(&mut self) {
        self.keys.clear();
        self.completed.clear();
        self.points.clear();
    }

    /// `Load`: the player's progress archive for a campaign (its completed scenarios, their civ points and saved
    /// civilizations, optionally extracted to the player's folder); cleared on an error; no archive is no error.
    pub fn load(&mut self, user: &[u8], campaign: &[u8], checksum: u32, extract: bool) -> i32 {
        let checksum_text = format!("{}", checksum as i32);
        let path = h(O::PathNew, 0, &[]) as P;
        add_user_directory(path, user);
        let file = C::new(&cat(&[campaign, checksum_text.as_bytes(), &text(O::ArchiveExtension, 0, &[])]));
        let mut spec: usize = 0;
        let mut result = h(O::PathFindFile, path, &[file.a(), &mut spec as *mut usize as usize as i64]) as i32;
        let mut archive: P = 0;
        if result == ERROR_OK {
            archive = h(O::ArchiveNew, spec, &[]) as P;
            result = h(O::ArchiveOpen, archive, &[]) as i32;
            if result == ERROR_OK {
                let mut scenario: Vec<u8> = Vec::new();
                let mut points: Vec<u8> = Vec::new();
                get_tag(archive, NUM_SCENARIOS_COMPLETED_KEY, &mut scenario);
                self.count = atoi(&scenario);
                self.completed.clear();
                self.keys.clear();
                self.points.clear();
                let mut i: u32 = 0;
                while i < self.count as u32 {
                    get_tag(archive, &indexed(SCENARIO_NAME_KEY, i), &mut scenario);
                    let key = make_key(campaign, &scenario, checksum);
                    let available =
                        if get_tag(archive, &indexed(NUM_CIV_POINTS_AVAILABLE_KEY, i), &mut points) == ERROR_OK {
                            atoi(&points)
                        } else {
                            0
                        };
                    self.completed.push(scenario.clone());
                    self.keys.push(key.clone());
                    self.points.push(available);
                    let civilization = C::new(&cat(&[CIVILIZATIONS, b"\\", &key, CIV_EXTENSION]));
                    let mut memory: usize = 0;
                    result =
                        h(O::ArchiveFindFile, archive, &[civilization.a(), &mut memory as *mut usize as usize as i64])
                            as i32;
                    if result != ERROR_OK {
                        break;
                    }
                    i += 1;
                    if !extract {
                        continue;
                    }
                    let destination = C::new(&user_file(user, &[CIVILIZATIONS, b"\\", &key, CIV_EXTENSION]));
                    result = h(O::MemoryCopy, memory, &[destination.a()]) as i32;
                    if result != ERROR_OK {
                        break;
                    }
                }
            }
            h(O::ArchiveClose, archive, &[]);
            h(O::SpecDelete, spec, &[]);
        } else {
            result = ERROR_OK;
        }
        if result != ERROR_OK {
            self.clear();
            self.count = 0;
        }
        h(O::ArchiveDelete, archive, &[]);
        crate::screens::obj_direct::ref_release(path);
        result
    }

    /// `RestoreCivilization`: before a scenario of a player's campaign, the progress loaded and the current player
    /// given the civilization saved after the previous scenario and the civ points then available.
    pub fn restore_civilization(&mut self, user: &[u8], campaign: &[u8], scenario: &[u8], checksum: u32) -> i32 {
        let path = h(O::PathNew, 0, &[]) as P;
        if built_in_campaign(campaign) != 0 {
            crate::screens::obj_direct::ref_release(path);
            return ERROR_OK;
        }
        let mut extracted = false;
        let mut key: Vec<u8> = Vec::new();
        let mut result = self.load(user, campaign, checksum, false);
        if result == ERROR_OK {
            let checksum_text = format!("{}", checksum as i32);
            add_user_directory(path, user);
            let file = C::new(&cat(&[campaign, checksum_text.as_bytes(), &text(O::ArchiveExtension, 0, &[])]));
            let mut spec: usize = 0;
            result = h(O::PathFindFile, path, &[file.a(), &mut spec as *mut usize as usize as i64]) as i32;
            if result == ERROR_OK {
                let archive = h(O::ArchiveNew, spec, &[]) as P;
                result = h(O::ArchiveOpen, archive, &[]) as i32;
                if result == ERROR_OK {
                    let mut available: u32 = 0;
                    let mut previous: Vec<u8> = Vec::new();
                    let mut completed = self.completed.clone();
                    if !completed.iter().any(|c| c.as_slice() == scenario) {
                        completed.push(scenario.to_vec());
                    }
                    for i in 0..completed.len() {
                        if i > 0 {
                            previous = completed[i - 1].clone();
                            available = self.points[i - 1] as u32;
                        }
                        if mbs_icmp(&completed[i], scenario) == 0 {
                            break;
                        }
                    }
                    if !previous.is_empty() {
                        key = make_key(campaign, &previous, checksum);
                        let civilization = C::new(&cat(&[CIVILIZATIONS, b"\\", &key, CIV_EXTENSION]));
                        let mut memory: usize = 0;
                        result = h(
                            O::ArchiveFindFile,
                            archive,
                            &[civilization.a(), &mut memory as *mut usize as usize as i64],
                        ) as i32;
                        if result == ERROR_OK {
                            let destination = C::new(&user_file(user, &[CIVILIZATIONS, b"\\", &key, CIV_EXTENSION]));
                            result = h(O::MemoryCopy, memory, &[destination.a()]) as i32;
                            if result == ERROR_OK {
                                extracted = true;
                                result = h(O::ApplyCivilization, 0, &[C::new(&key).a()]) as i32;
                                if result == ERROR_OK && available > 0 {
                                    h(O::AddPoints, 0, &[available as i64]);
                                }
                            }
                        }
                    }
                }
                h(O::ArchiveClose, archive, &[]);
                h(O::ArchiveDelete, archive, &[]);
                h(O::SpecDelete, spec, &[]);
            } else {
                result = ERROR_OK;
            }
            if extracted {
                let temporary_name = C::new(&cat(&[CIVILIZATIONS, b"\\", &key, CIV_EXTENSION]));
                let mut temporary: usize = 0;
                if h(O::PathFindFile, path, &[temporary_name.a(), &mut temporary as *mut usize as usize as i64]) == 0 {
                    h(O::SpecRemove, temporary, &[]);
                    h(O::SpecDelete, temporary, &[]);
                }
            }
        }
        // the search path is released on every path (it was released only when a civilization was extracted)
        crate::screens::obj_direct::ref_release(path);
        result
    }

    /// `SaveCompletedScenario`: the current civilization saved, then the player's progress archive rewritten with
    /// every completed scenario, its civ points and civilization file.
    pub fn save_completed_scenario(&mut self, user: &[u8], campaign: &[u8], scenario: &[u8], checksum: u32) -> i32 {
        let key = make_key(campaign, scenario, checksum);
        let checksum_text = format!("{}", checksum as i32);
        let path = h(O::PathNew, 0, &[]) as P;
        add_user_directory(path, user);
        let available = h(O::AvailablePoints, 0, &[]) as i32;
        let already = self.completed.iter().any(|c| c.as_slice() == scenario);
        h(O::CivBuilderEdit, 0, &[]);
        let key_c = C::new(&key);
        let mut result = h(O::CivBuilderSave, 0, &[key_c.a()]) as i32;
        if result == ERROR_OK {
            if !already {
                self.count = self.count.wrapping_add(1);
                self.completed.push(scenario.to_vec());
                self.keys.push(key.clone());
                self.points.push(available);
            }
            let file = cat(&[campaign, checksum_text.as_bytes(), &text(O::ArchiveExtension, 0, &[])]);
            let spec = user_spec(user, &file);
            let archive = h(O::ArchiveNew, spec, &[]) as P;
            let set = |name: &[u8], value: &[u8]| {
                let (n, v) = (C::new(name), C::new(value));
                h(O::ArchiveSetTag, archive, &[n.a(), v.a()]);
            };
            set(CHECKSUM_KEY, checksum_text.as_bytes());
            set(NUM_SCENARIOS_COMPLETED_KEY, format!("{}", self.count).as_bytes());
            let mut temporary: Vec<Vec<u8>> = Vec::new();
            let mut complete = true;
            let mut i: u32 = 0;
            while i < self.count as u32 {
                let index = i as usize;
                set(&indexed(SCENARIO_NAME_KEY, i), &self.completed[index]);
                let points = if already && mbs_icmp(&self.completed[index], scenario) == 0 {
                    available
                } else {
                    self.points[index]
                };
                set(&indexed(NUM_CIV_POINTS_AVAILABLE_KEY, i), format!("{}", points).as_bytes());
                let file_name = cat(&[CIVILIZATIONS, b"\\", &self.keys[index], CIV_EXTENSION]);
                let file_c = C::new(&file_name);
                let mut found: usize = 0;
                if h(O::PathFindFile, path, &[file_c.a(), &mut found as *mut usize as usize as i64]) != 0 {
                    complete = false;
                    break;
                }
                temporary.push(file_name);
                h(O::SpecDelete, found, &[]);
                i += 1;
            }
            if complete {
                result = create_archive(archive, spec, &temporary);
            }
            for name in &temporary {
                let name_c = C::new(name);
                let mut found: usize = 0;
                if h(O::PathFindFile, path, &[name_c.a(), &mut found as *mut usize as usize as i64]) == 0 {
                    h(O::SpecRemove, found, &[]);
                    h(O::SpecDelete, found, &[]);
                }
            }
            crate::screens::obj_direct::ref_release(path);
            h(O::ArchiveClose, archive, &[]);
            h(O::ArchiveDelete, archive, &[]);
            h(O::SpecDelete, spec, &[]);
        }
        // the edited civilization deleted (ee_screens civ_whole.rs)
        crate::screens::civ_whole::free_editable();
        result
    }
}

// ---- EECampaign::Load (a campaign archive's tags, password and scenario list)

/// A tag into a C++ `UWideString` member (`GetTag(key, *member)`: left as it was when the tag is missing).
fn tag_into(archive: P, key: &[u8], member: P) -> i32 {
    let key = C::new(key);
    h(O::ArchiveGetTagInto, archive, &[key.a(), member as i64]) as i32
}

fn set_wide(member: P, value: &[u8]) {
    let value = C::new(value);
    h(O::WideAssign, member, &[value.a()]);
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
pub fn campaign_load(campaign: P, file: &[u8], error: P, check: bool) -> bool {
    let file = C::new(file);
    let mut spec: usize = 0;
    let mut result = false;
    if h(O::DataPathFindFile, 0, &[file.a(), &mut spec as *mut usize as usize as i64]) as i32 == ERROR_OK {
        let archive = h(O::ArchiveNew, spec, &[]) as P;
        if h(O::ArchiveOpen, archive, &[]) as i32 == ERROR_OK {
            let mut required: Vec<u8> = Vec::new();
            get_tag(archive, b"RequiredCivName", &mut required);
            let member = h(O::MemberRequiredCiv, campaign, &[]) as P;
            set_wide(member, if required.as_slice() == b" " { b"" } else { &required });
            tag_into(archive, b"BackgroundImage", h(O::MemberBackgroundImage, campaign, &[]) as P);
            if tag_into(archive, b"CampaignName", h(O::MemberCampaignName, campaign, &[]) as P) == ERROR_OK
                && tag_into(archive, b"CampaignDescription", h(O::MemberDescription, campaign, &[]) as P) == ERROR_OK
                && tag_into(archive, b"AuthorName", h(O::MemberAuthorName, campaign, &[]) as P) == ERROR_OK
                && tag_into(archive, b"AuthorEmail", h(O::MemberAuthorEmail, campaign, &[]) as P) == ERROR_OK
            {
                let mut password: Vec<u8> = Vec::new();
                get_tag(archive, b"CampaignPassword", &mut password);
                let member = h(O::MemberPassword, campaign, &[]) as P;
                if !password.is_empty() {
                    set_wide(member, &decrypt_password(&password));
                } else {
                    set_wide(member, b"");
                }
                let list_file = C::new(&scenario_list_file());
                let mut list: usize = 0;
                if h(O::ArchiveFindFile, archive, &[list_file.a(), &mut list as *mut usize as usize as i64]) as i32
                    == ERROR_OK
                {
                    h(O::ScenariosClear, campaign, &[]);
                    result = true;
                    let mut file = ee_base::fs::CppFile(list as *mut c_void);
                    while let Some(line) = read_scenario_line(&mut file) {
                        let scenario = C::new(scenario_stem(&line));
                        if check {
                            let path = C::new(&cat(&[b"Scenarios\\", &line]));
                            if h(O::DataPathExists, 0, &[path.a()]) != 0 {
                                h(O::ScenariosPush, campaign, &[scenario.a()]);
                            } else {
                                format_error(error, IDS_SCENARIO_DIDNT_EXIST_ON_DISK, &[&line]);
                                h(O::ScenariosClear, campaign, &[]);
                                result = false;
                                break;
                            }
                        } else {
                            h(O::ScenariosPush, campaign, &[scenario.a()]);
                        }
                    }
                    h(O::MemoryDelete, list, &[]);
                } else {
                    h(O::ErrorReadingTag, error, &[]);
                }
            } else {
                h(O::ErrorReadingTag, error, &[]);
            }
        } else {
            h(O::ErrorCouldntOpen, error, &[]);
        }
        h(O::ArchiveDelete, archive, &[]);
        h(O::SpecDelete, spec, &[]);
    } else {
        h(O::ErrorCouldntOpen, error, &[]);
    }
    result
}

// ---- EECampaign's editor side (the campaign editor's Save and file list)

/// The string ids the editor side reads (ee/EEStringIDs.h).
const IDS_THERE_WAS_ERROR_WRITING_CAMPAIGN: i64 = 7115;
const IDS_YOU_MUST_ENTER_NAME_FOR_YOUR_CAMPAIGN: i64 = 7120;
const IDS_COULDNT_OPEN_CAMPAIGN_FOR_WRITING: i64 = 7125;
const IDS_FILES_BELOW_ARE_USED_IN_SCENARIO: i64 = 7126;
const IDS_SCENARIO_DIDNT_EXIST_ON_DISK: i64 = 7163;
const IDS_SE_MAP_NONE: i64 = 20009;
const IDS_CAMPAIGN_HAS_SCENARIO_WHICH_DIFFERS: i64 = 31847;

/// The archive's tag keys (the original's kEECampaign*Key).
const TAG_REQUIRED_CIV: &[u8] = b"RequiredCivName";
const TAG_BACKGROUND_IMAGE: &[u8] = b"BackgroundImage";
const TAG_CAMPAIGN_NAME: &[u8] = b"CampaignName";
const TAG_DESCRIPTION: &[u8] = b"CampaignDescription";
const TAG_AUTHOR_NAME: &[u8] = b"AuthorName";
const TAG_AUTHOR_EMAIL: &[u8] = b"AuthorEmail";
const TAG_PASSWORD: &[u8] = b"CampaignPassword";
const SCENARIO_LIST_KEY: &[u8] = b"ScenarioList.txt";

fn wide_text(wide: P) -> Vec<u8> {
    text(O::WideText, wide, &[])
}

fn member_text(op: O, campaign: P) -> Vec<u8> {
    wide_text(h(op, campaign, &[]) as P)
}

#[cfg(not(test))]
pub(crate) fn background_image(campaign: P) -> Vec<u8> {
    member_text(O::MemberBackgroundImage, campaign)
}

#[cfg(not(test))]
pub(crate) fn description(campaign: P) -> Vec<u8> {
    member_text(O::MemberDescription, campaign)
}

#[cfg(not(test))]
pub(crate) fn required_civ(campaign: P) -> Vec<u8> {
    member_text(O::MemberRequiredCiv, campaign)
}

fn wide_append(wide: P, value: &[u8]) {
    let value = C::new(value);
    h(O::WideAppend, wide, &[value.a()]);
}

pub(crate) fn scenario_count(campaign: P) -> usize {
    h(O::ScenarioCount, campaign, &[]) as usize
}

pub(crate) fn scenario_at(campaign: P, index: usize) -> Vec<u8> {
    text(O::ScenarioAt, campaign, &[index as i64])
}

pub(crate) fn scenarios(campaign: P) -> Vec<Vec<u8>> {
    (0..scenario_count(campaign)).map(|i| scenario_at(campaign, i)).collect()
}

#[cfg(not(test))]
pub(crate) fn replace_editor_scenarios(names: &[Vec<u8>]) {
    let campaign = crate::campaign_host::editor_campaign();
    h(O::ScenariosClear, campaign, &[]);
    for name in names {
        let name = C::new(name);
        h(O::ScenariosPush, campaign, &[name.a()]);
    }
}

/// Names are byte strings. Keep the original UWideString boundary at the first NUL.
fn list_name(value: &[u8]) -> &[u8] {
    value.split(|&b| b == 0).next().unwrap_or_default()
}

pub(crate) fn list_push(list: &mut Vec<Vec<u8>>, value: &[u8]) {
    list.push(list_name(value).to_vec());
}

fn add_media(files: &mut Vec<Vec<u8>>, file: &[u8]) {
    let name = list_name(file);
    if !files.iter().any(|item| item == name) {
        files.push(name.to_vec());
    }
}

/// `gDataPath->FindFile(UString(file), spec)`: the found spec (the caller deletes it).
fn find_data(file: &[u8]) -> Option<P> {
    let file = C::new(file);
    let mut spec: usize = 0;
    (h(O::DataPathFindFile, 0, &[file.a(), &mut spec as *mut usize as usize as i64]) as i32 == ERROR_OK).then_some(spec)
}

fn data_exists(file: &[u8]) -> bool {
    let file = C::new(file);
    h(O::DataPathExists, 0, &[file.a()]) != 0
}

/// `NotArchived`: the file lies outside the game's archives.
fn not_archived(file: &[u8]) -> bool {
    let file = C::new(file);
    let mut archived = false;
    h(O::ArchiveStatus, 0, &[file.a(), &mut archived as *mut bool as usize as i64]);
    !archived
}

/// `ToLower` (`PlatMbsLwr`: the UTF-8 fold in place).
fn lower(text: &[u8]) -> Vec<u8> {
    let mut v = text.to_vec();
    ee_base::plat_core::utf8::map_in_place(&mut v, ee_base::plat_core::utf8::fold);
    v
}

/// `UString::Find(needle, 0)`: the first position, or the length.
fn find(text: &[u8], needle: &[u8]) -> usize {
    ee_base::ustring::find(text, needle, 0) as usize
}

/// `sprintf(*error, <string id>, args...)` (at most two `%s` arguments).
fn format_error(error: P, id: i64, args: &[&[u8]]) {
    let format = h(O::WideNew, 0, &[]) as P;
    h(O::ResourceString, format, &[id]);
    let first = C::new(args.first().copied().unwrap_or(b""));
    let second = C::new(args.get(1).copied().unwrap_or(b""));
    h(O::Sprintf, error, &[format as i64, first.a(), second.a()]);
    h(O::WideDelete, format, &[]);
}

fn resource_text(id: i64) -> Vec<u8> {
    let wide = h(O::WideNew, 0, &[]) as P;
    h(O::ResourceString, wide, &[id]);
    let value = wide_text(wide);
    h(O::WideDelete, wide, &[]);
    value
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
    cat(&[b"Campaigns\\", &text(O::ScenarioPrefix, 0, &[]), SCENARIO_LIST_KEY])
}

/// A spec of "<startup volume><directory><file>".
fn new_spec(directory: &[u8], file: &[u8]) -> P {
    let spec = h(O::SpecNew, 0, &[]) as P;
    h(O::SpecSetStartupVolume, spec, &[]);
    let directory = C::new(directory);
    h(O::SpecSetDirectory, spec, &[directory.a()]);
    let file = C::new(file);
    h(O::SpecSetFile, spec, &[file.a()]);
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
    let position = find(file, name);
    if position == file.len() {
        return file.to_vec();
    }
    cat(&[&file[..position], prefix, &file[position..]])
}

/// `ListEffectSound`: a play-sound or dialogue effect's sound (.wav or .mp3, optionally prefixed) into the list
/// unless archived or listed; false with its name as the error when the sound is missing.
fn list_effect_sound(
    (ty, action, sound): (i32, i32, &[u8]),
    files: &mut Vec<Vec<u8>>,
    error: &mut Vec<u8>,
    prefixed: bool,
) -> bool {
    use ee_sim::scenario::ids::{
        EE_SCENARIO_SM_EFFECT_MEDIA, EE_SCENARIO_SM_MEDIA_ACTION_PLAY_SOUND, EE_SCENARIO_SM_MEDIA_ACTION_SEND_DIALOGUE,
    };
    if ty != EE_SCENARIO_SM_EFFECT_MEDIA
        || (action != EE_SCENARIO_SM_MEDIA_ACTION_PLAY_SOUND && action != EE_SCENARIO_SM_MEDIA_ACTION_SEND_DIALOGUE)
    {
        return true;
    }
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
            file = prefixed_at(&file, sound, &text(O::ScenarioPrefix, 0, &[]));
        }
        add_media(files, &file);
    }
    true
}

/// `ListEffectSounds`: the sounds of every effect of the scenario's saved scenario manager; the missing ones'
/// names appended to `error`.
fn list_effect_sounds(file: &[u8], files: &mut Vec<Vec<u8>>, error: &mut Vec<u8>, prefixed: bool) -> bool {
    let Ok(effects) = crate::gamecpp::persist_save::load_scenario_effects(file) else {
        return false;
    };
    let mut result = true;
    let mut missing = Vec::new();
    for (ty, action, sound) in &effects {
        if !list_effect_sound((*ty, *action, sound.as_slice()), files, &mut missing, prefixed) {
            result = false;
            error.extend_from_slice(&missing);
        }
    }
    result
}

/// Resolve a scenario header's sound and map together. Only a complete list
/// is used, but both missing names must be reported in order.
fn header_media(
    scenario: &[u8],
    names: [Vec<u8>; 2],
    prefix: Option<&[u8]>,
    find: &mut dyn FnMut(&str) -> bool,
) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    use ee_sim::scenario::entry::{media_file, EE_SCENARIO_IDS_SE_MAP_NONE};
    let none = ee_base::util::strings::resource_string(EE_SCENARIO_IDS_SE_MAP_NONE).unwrap_or("");
    let prefix = prefix.map(String::from_utf8_lossy);
    let mut files = Vec::new();
    let mut missing = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let name = String::from_utf8_lossy(name);
        match media_file(&name, none, index + 1, prefix.as_deref(), find) {
            Ok(Some(file)) => files.push(file.to_ascii_lowercase().into_bytes()),
            Ok(None) => {}
            Err(first) => {
                if ee_base::ustring::tokenize(list_name(scenario), b"/.\\").len() != 3 {
                    ee_base::error::verify_bytes(
                        b"C:\\EEX\\Empire Earth\\Scenario Manager\\EESMMediaStrings.cpp",
                        182,
                        b"theTokens.size() == 3",
                    );
                }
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
fn list_scenario_media(campaign: P, file: &[u8], files: &mut Vec<Vec<u8>>, error: P, prefixed: bool) -> bool {
    let mut media_error = Vec::new();
    let mut result = false;
    let mut media_failed = false;
    if let Some(spec) = find_data(file) {
        let header = crate::gamecpp::persist_parts::ee_gamecpp_hdr_new() as usize;
        let loaded =
            crate::gamecpp::persist_parts::ee_gamecpp_hdr_load_from_file(header as *mut c_void, spec as *mut c_void);
        if loaded == ERROR_OK {
            // Copy just the sound and map names, releasing the header before looking up files.
            let names = crate::gamecpp::persist_parts::hdr_media(header, |src| {
                [src[4].bytes().to_vec(), src[6].bytes().to_vec()]
            });
            let prefix = prefixed.then(|| text(O::ScenarioPrefix, 0, &[]));
            match header_media(file, names, prefix.as_deref(), &mut |path| data_exists(path.as_bytes())) {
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
            if !list_effect_sounds(file, files, &mut media_error, prefixed) {
                result = false;
                media_failed = true;
            }
        }
        crate::gamecpp::persist_parts::ee_gamecpp_hdr_delete(header as *mut core::ffi::c_void);
        h(O::SpecDelete, spec, &[]);
    }
    if !result {
        if media_failed {
            format_error(error, IDS_FILES_BELOW_ARE_USED_IN_SCENARIO, &[file]);
            wide_append(error, &cat(&[b"\n\n", &media_error]));
        } else {
            let name = member_text(O::MemberCampaignName, campaign);
            format_error(error, IDS_CAMPAIGN_HAS_SCENARIO_WHICH_DIFFERS, &[&name, file]);
        }
    }
    result
}

/// `ListScenarioFiles`: every scenario file (when `add`; optionally prefixed) with its media and sounds, then the
/// background image; false at the first scenario whose files are missing.
pub fn list_scenario_files(campaign: P, files: &mut Vec<Vec<u8>>, error: P, add: bool, prefixed: bool) -> bool {
    let extension = text(O::ScenarioExtension, 0, &[]);
    let prefix = text(O::ScenarioPrefix, 0, &[]);
    let mut result = true;
    for scenario in scenarios(campaign) {
        let file = cat(&[b"Scenarios\\", &scenario, &extension]);
        if add {
            list_push(
                files,
                &if prefixed { cat(&[b"Scenarios\\", &prefix, &scenario, &extension]) } else { file.clone() },
            );
        }
        if !list_scenario_media(campaign, &file, files, error, prefixed) {
            result = false;
            break;
        }
    }
    let none = resource_text(IDS_SE_MAP_NONE);
    let background = member_text(O::MemberBackgroundImage, campaign);
    if !background.is_empty() && background != none {
        list_push(files, &cat(&[b"Scenarios\\", if prefixed { &prefix } else { b"" }, &background]));
    }
    result
}

/// `CopyScenarioFiles`: each file of `sources` copied beside itself under the prefixed name `copies` gets (the
/// prefixed list, filled here); whether every one was copied.
fn copy_scenario_files(campaign: P, sources: &[Vec<u8>], copies: &mut Vec<Vec<u8>>) -> bool {
    let error = h(O::WideNew, 0, &[]) as P;
    let mut result = false;
    if list_scenario_files(campaign, copies, error, true, true) {
        let mut copied = 0;
        for (k, copy) in copies.iter().enumerate() {
            let Some(source) = sources.get(k) else { break };
            let Some(spec) = find_data(source) else { break };
            let path = text(O::SpecPathText, spec, &[]);
            let position = find(&lower(&path), &lower(source)).min(path.len());
            let destination = C::new(&cat(&[&path[..position], copy]));
            let failed = h(O::SpecCopy, spec, &[destination.a()]) as i32 != ERROR_OK;
            h(O::SpecDelete, spec, &[]);
            if failed {
                break;
            }
            copied += 1;
        }
        result = copied == copies.len();
    }
    h(O::WideDelete, error, &[]);
    result
}

/// `CreateScenarioList`: the scenario list (a scenario file name per line) written to `file` in the campaign's
/// directory; false with an error text.
fn create_scenario_list(campaign: P, file: &[u8], error: P) -> bool {
    let spec = new_spec(&member_text(O::MemberDirectory, campaign), file);
    h(O::SpecRemove, spec, &[]);
    let mut result = h(O::SpecCreate, spec, &[]) as i32;
    if result == ERROR_OK {
        result = h(O::SpecOpenWrite, spec, &[]) as i32;
    }
    if result == ERROR_OK {
        let extension = text(O::ScenarioExtension, 0, &[]);
        for scenario in scenarios(campaign) {
            if result != ERROR_OK {
                break;
            }
            result =
                write_scenario_line(&mut ee_base::fs::CppFile(spec as *mut c_void), &cat(&[&scenario, &extension]));
        }
        if result != ERROR_OK {
            h(O::ResourceString, error, &[IDS_THERE_WAS_ERROR_WRITING_CAMPAIGN]);
        }
    } else {
        h(O::ResourceString, error, &[IDS_COULDNT_OPEN_CAMPAIGN_FOR_WRITING]);
    }
    let written = result == ERROR_OK && h(O::SpecClose, spec, &[]) as i32 == ERROR_OK;
    h(O::SpecDelete, spec, &[]);
    written
}

/// `SaveArchive`: the archive made of the scenario list file and the copies of every scenario file, the copies
/// deleted afterwards.
fn save_archive(campaign: P, archive: P, error: P) -> bool {
    let mut files = Vec::new();
    let mut copied = Vec::new();
    let mut result = false;
    if list_scenario_files(campaign, &mut files, error, true, false) {
        let list_file = scenario_list_file();
        if create_scenario_list(campaign, &list_file, error) {
            if copy_scenario_files(campaign, &files, &mut copied) {
                let directory = h(O::SpecNew, 0, &[]) as P;
                let path = C::new(&member_text(O::MemberDirectory, campaign));
                h(O::SpecSetDirectory, directory, &[path.a()]);
                if create_archive(archive, directory, copied.iter().chain(std::iter::once(&list_file))) == ERROR_OK {
                    result = true;
                } else {
                    h(O::ResourceString, error, &[IDS_THERE_WAS_ERROR_WRITING_CAMPAIGN]);
                }
                h(O::SpecDelete, directory, &[]);
            }
            if !list_file.is_empty() {
                copied.push(list_file);
            }
            for name in copied {
                if let Some(spec) = find_data(&name) {
                    h(O::SpecRemove, spec, &[]);
                    h(O::SpecDelete, spec, &[]);
                }
            }
        }
    }
    result
}

/// `EECampaign::Save`: the archive "Campaigns\<name><extension>" in the campaign's directory with its tags (the
/// password encrypted), then its files; needs a name; false with an error text.
pub fn campaign_save(campaign: P, error: P) -> bool {
    let name = member_text(O::MemberCampaignName, campaign);
    if name.is_empty() {
        h(O::ResourceString, error, &[IDS_YOU_MUST_ENTER_NAME_FOR_YOUR_CAMPAIGN]);
        return false;
    }
    let extension = text(O::CampaignExtension, 0, &[]);
    let spec = new_spec(&member_text(O::MemberDirectory, campaign), &cat(&[b"Campaigns\\", &name, &extension]));
    let archive = h(O::ArchiveNew, spec, &[]) as P;
    let mut required = member_text(O::MemberRequiredCiv, campaign);
    if required.is_empty() {
        required = b" ".to_vec();
    }
    let set_tag = |key: &[u8], value: &[u8]| {
        let (key, value) = (C::new(key), C::new(value));
        h(O::ArchiveSetTag, archive, &[key.a(), value.a()]) as i32 == ERROR_OK
    };
    let mut result = false;
    if set_tag(TAG_REQUIRED_CIV, &required)
        && set_tag(TAG_BACKGROUND_IMAGE, &member_text(O::MemberBackgroundImage, campaign))
        && set_tag(TAG_CAMPAIGN_NAME, &name)
        && set_tag(TAG_DESCRIPTION, &member_text(O::MemberDescription, campaign))
        && set_tag(TAG_AUTHOR_NAME, &member_text(O::MemberAuthorName, campaign))
        && set_tag(TAG_AUTHOR_EMAIL, &member_text(O::MemberAuthorEmail, campaign))
    {
        let password = member_text(O::MemberPassword, campaign);
        let saved = password.is_empty() || set_tag(TAG_PASSWORD, &encrypt_password(&password));
        if saved {
            result = save_archive(campaign, archive, error);
        }
    }
    h(O::ArchiveDelete, archive, &[]);
    h(O::SpecDelete, spec, &[]);
    result
}

/// `EECampaignFormManager::UpdateChecksum`: the chosen campaign file's checksum ("Campaigns\<name><extension>" on
/// the data path; 0 when it is missing).
#[cfg(not(test))]
pub(crate) fn campaign_checksum(campaign_name: &[u8]) -> u32 {
    let name = cat(&[campaign_name, &text(O::CampaignExtension, 0, &[])]);
    let checksum = match find_data(&cat(&[b"Campaigns\\", &name])) {
        Some(spec) => {
            let (empty, name) = (C::new(b""), C::new(&name));
            h(O::SpecSetFile, spec, &[empty.a()]);
            let checksum = h(O::FileChecksum, spec, &[name.a()]);
            h(O::SpecDelete, spec, &[]);
            checksum
        }
        None => 0,
    };
    checksum as u32
}

/// The built-in campaigns (the three AoC campaigns, the demo, the tutorial: `BuiltInName`'s indices).
const BUILT_IN_CAMPAIGNS: i64 = 5;

/// `EECampaignFormManager::GetBuiltInCampaign`: the expected checksum of a built-in campaign (the last that matches,
/// ignoring case), else 0.
pub fn built_in_campaign(name: &[u8]) -> u32 {
    let mut result: u32 = 0;
    for index in 0..BUILT_IN_CAMPAIGNS {
        let built_in = text(O::BuiltInName, 0, &[index]);
        if mbs_icmp(name, &built_in) == 0 {
            result = h(O::BuiltInChecksum, 0, &[index]) as u32;
        }
    }
    result
}

#[cfg(test)]
mod tests {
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
        let mut file = ee_base::fs::EeFsMemFile::new(8, true, 1);
        for name in ["灯台.scn", "two.scn\0tail", ""] {
            assert_eq!(write_scenario_line(&mut file, name.as_bytes()), ERROR_OK);
        }
        // Four bytes promised, only two present.
        assert_eq!(file.write(&[4, 0, 0, 0, b'x', b'y']), (ERROR_OK, 6));
        assert_eq!(file.set_position(0, 0), ERROR_OK);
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
        let scenario = b"Scenarios\\test.scn";
        let files = header_media(scenario, names.clone(), Some(b"Pre_"), &mut |path| {
            matches!(path, "Sounds\\Voice.mp3" | "Scenarios\\Island.jpg")
        });
        assert_eq!(files, Ok(vec![b"sounds\\pre_voice.mp3".to_vec(), b"scenarios\\pre_island.jpg".to_vec()]));
        assert_eq!(header_media(scenario, names, None, &mut |_| false), Err(b"Voice.wav\nIsland.jpg\n".to_vec()));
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
        assert_eq!(find(b"abcabc", b"c"), 2);
        assert_eq!(find(b"abc", b"d"), 3);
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
        let p = EeCampaignProgress::default();
        assert!(p.completed.is_empty() && p.points.is_empty() && p.count == 0);
    }
}
