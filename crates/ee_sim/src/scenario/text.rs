//! The trigger text file of the scenario editor's instructions tab (`EEScenarioManager::ExportText`,
//! `ImportTriggerText`, `ValidateText`, `ImportText` and the three `Parse*`): the scenario's translatable texts as
//! "{tag}" lines, each followed by its text.
//!
//! - Export writes the media strings' four sections, then "{<id>_Effect:<name>}" for every effect with a text (a
//!   media effect's description or message, an object effect's new class name), "{<id>_Condition:<name>}" for every
//!   Chat Message Contains condition with a chat text, and "{<n>_Player Name:<name>}" for every player but nature.
//! - Import reads the file 511 bytes at a time (the original's `fgets` into 0x200 bytes: an entry can start inside
//!   a long line), a line splitting at '{' and '}' into exactly two tokens starting an entry; with validation it
//!   lists every bad entry (`import_errors`) and stops, then it applies the entries up to the first bad one.
//!
//! A document borrows its scenario records together. Validation pauses at each error
//! so localization can run outside the borrow. Version 0 files name effects "<id>_<name>".

use super::fields::EeScenarioEffectFields;
use super::kinds::{ConditionKind, EffectAction, EffectKind, MediaKind, ObjectAction};
use super::lists::ScenarioElementKind;
use crate::ids::PlayerId;
use ee_base::plat_core::utf8;

/// Only the effect tags changed between the two scenario localization formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFormat {
    Legacy,
    Tagged,
}

impl TextFormat {
    pub const fn from_version(version: u32) -> Option<Self> {
        match version {
            0 => Some(Self::Legacy),
            1 => Some(Self::Tagged),
            _ => None,
        }
    }

    pub const fn version(self) -> u32 {
        match self {
            Self::Legacy => 0,
            Self::Tagged => 1,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum TextSlot {
    Description,
    Message,
    NewName,
    Chat,
}

/// What the import of a text file did not accept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextError {
    Token,
    EffectId,
    EffectType,
    EffectName,
    ConditionId,
    ConditionType,
    ConditionName,
    Player,
}

/// The editor displays each validation message before deciding whether to retry without checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferError {
    Write,
    UnpairedText,
    Validation,
    Entry(TextError),
}

/// Localizing a message suspends the import so the editor can read the world again.
#[derive(Debug)]
#[must_use]
pub enum TransferStep {
    Localize(ValidationError),
    Finished(Result<(), TransferError>),
}

impl TextError {
    /// The message's string: a format of the id and the line for a wrong id, else of the line and the scenario's name.
    pub(crate) const fn string_id(self) -> u16 {
        match self {
            Self::Token => 10027,
            Self::EffectId => 10028,
            Self::EffectType => 10029,
            Self::EffectName => 10030,
            Self::ConditionType => 10053,
            Self::ConditionId => 10054,
            Self::ConditionName => 10055,
            Self::Player => 10056,
        }
    }
}

/// The media strings' sections (`EESMMediaStrings`' `hints`, `aftermath`, `history`, `instructions`) by the
/// number of their tag.
pub const MEDIA_TAGS: [&[u8]; 4] = [b"0_Hints", b"1_After Math", b"2_History", b"3_Instructions"];

pub(super) trait Text {
    type Key: Copy;
    fn elements(&self, list: ScenarioElementKind) -> &[Self::Key];
    fn id(&self, key: Self::Key) -> u32;
    fn name(&self, key: Self::Key) -> Vec<u8>;
    fn set_name(&mut self, key: Self::Key, name: &[u8]);
    fn effect(&self, key: Self::Key) -> Option<&EeScenarioEffectFields>;
    fn condition_type(&self, key: Self::Key) -> Option<u32>;
    fn find(&self, list: ScenarioElementKind, id: i32) -> Option<Self::Key> {
        self.elements(list).iter().copied().find(|&key| self.id(key) == id as u32)
    }
    fn text(&mut self, slot: TextSlot, element: Self::Key) -> Vec<u8>;
    fn set_text(&mut self, slot: TextSlot, element: Self::Key, text: &[u8]);
    fn players(&self) -> u32;
    fn player_name(&mut self, player: PlayerId) -> Option<Vec<u8>>;
    fn set_player_name(&mut self, player: PlayerId, name: &[u8]);
    /// false on a write error
    fn write(&mut self, text: &[u8]) -> bool;
    fn eof(&mut self) -> bool;
    fn read_line(&mut self) -> Option<Vec<u8>>;
    fn clear_errors(&mut self);
    fn media(&mut self, slot: u32) -> Vec<u8>;
    fn set_media(&mut self, slot: u32, text: &[u8]);
}

/// `EESMMediaStrings::Export`: the aftermath, hints, instructions and history sections.
fn media_export<T: Text + ?Sized>(t: &mut T) -> Result<(), TransferError> {
    for slot in [1, 0, 3, 2] {
        let text = t.media(slot as u32);
        if !t.write(&[b"{", MEDIA_TAGS[slot], b"}\n"].concat()) || !t.write(&[&text[..], b"\n\n"].concat()) {
            return Err(TransferError::Write);
        }
    }
    Ok(())
}

/// `EESMMediaStrings::Validate` and `Import`'s test: the section a line's tag names (the version aside).
fn media_slot(line: &[u8]) -> Option<u32> {
    MEDIA_TAGS.iter().position(|&tag| tag == line).map(|k| k as u32)
}

/// `sprintf("%ld")` of an `unsigned long` id.
fn num(value: u32) -> Vec<u8> {
    (value as i32).to_string().into_bytes()
}

/// The C runtime's `atoi`: white space, a sign, decimal digits; saturating as the Windows C runtime's.
fn atoi(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let negative = i < s.len() && s[i] == b'-';
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        i += 1;
    }
    let mut value = 0i64;
    while i < s.len() && s[i].is_ascii_digit() {
        value = (value * 10 + (s[i] - b'0') as i64).min(1 << 40);
        i += 1;
    }
    if negative {
        value = -value;
    }
    value.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// The field exported for this effect, if it has translatable text.
fn effect_slot(fields: &EeScenarioEffectFields) -> Option<TextSlot> {
    match fields.action()? {
        EffectAction::Media(MediaKind::ChangeText) => Some(TextSlot::Description),
        EffectAction::Media(MediaKind::SendDialogue | MediaKind::SendChat) => Some(TextSlot::Message),
        EffectAction::Object(ObjectAction::ClassName) => Some(TextSlot::NewName),
        _ => None,
    }
}

/// One entry: its "{<id>_<kind>:<name>}" line and its text; false on a write error (the text not written then).
fn write_entry<T: Text + ?Sized>(t: &mut T, id: u32, kind: &[u8], name: &[u8], text: &[u8]) -> bool {
    t.write(&[b"{", &num(id)[..], b"_", kind, b":", name, b"}\n"].concat()) && t.write(&[text, b"\n\n"].concat())
}

/// A media write failure stops the export. A later write failure stops the effect
/// and condition lists, but the exporter still tries each player's name.
pub(super) fn export<T: Text + ?Sized>(t: &mut T) -> Result<(), TransferError> {
    media_export(t)?;
    let mut result = Ok(());
    for (list, label) in [
        (ScenarioElementKind::Effects, b"Effect".as_slice()),
        (ScenarioElementKind::Conditions, b"Condition".as_slice()),
    ] {
        for index in 0..t.elements(list).len() {
            if result.is_err() {
                break;
            }
            let key = t.elements(list)[index];
            let slot = if list == ScenarioElementKind::Effects {
                let Some(slot) = t.effect(key).and_then(effect_slot) else { continue };
                slot
            } else {
                if t.condition_type(key) != Some(ConditionKind::ChatContains.code()) {
                    continue;
                }
                TextSlot::Chat
            };
            let text = t.text(slot, key);
            if text.is_empty() {
                continue;
            }
            let (id, name) = (t.id(key), t.name(key));
            if !write_entry(t, id, label, &name, &text) {
                result = Err(TransferError::Write);
            }
        }
    }
    for p in (1..t.players() as usize).filter_map(PlayerId::from_index) {
        if let Some(name) = t.player_name(p) {
            if !t.write(&[b"{", &num(p.raw().into())[..], b"_Player Name:", &name, b"}\n"].concat()) {
                result = Err(TransferError::Write);
            }
        }
    }
    result
}

/// An entry's text loses up to two final new lines (by character: `theText[GetLength() - 1] == '\n'`).
fn trim(text: &mut Vec<u8>) {
    for _ in 0..2 {
        let n = utf8::char_len(text);
        if n > 0 && text[utf8::bytes_of_chars(text, n - 1)] == b'\n' {
            text.truncate(utf8::bytes_of_chars(text, n - 1));
        }
    }
}

/// The file's entries: each "{tag}" line's tag and the text after it.
struct Entries {
    lines: Vec<Vec<u8>>,
    texts: Vec<Vec<u8>>,
}

/// `ImportTriggerText`'s read: pair each tag with the text that follows it. Text before the
/// first entry and lines of three or more tokens are dropped.
fn read_entries<T: Text + ?Sized>(t: &mut T) -> Result<Entries, TransferError> {
    let mut e = Entries { lines: Vec::new(), texts: Vec::new() };
    let mut text: Vec<u8> = Vec::new();
    let mut in_entry = false;
    while !t.eof() {
        match t.read_line() {
            Some(read) => {
                let tokens = ee_base::ustring::tokenize(&read, b"{}");
                if tokens.len() == 2 {
                    if in_entry {
                        trim(&mut text);
                        e.texts.push(std::mem::take(&mut text));
                        if e.texts.len() != e.lines.len() {
                            return Err(TransferError::UnpairedText);
                        }
                    }
                    e.lines.push(tokens[0].to_vec());
                    text.clear();
                    in_entry = true;
                } else if tokens.len() <= 2 && in_entry {
                    text.extend_from_slice(&read);
                }
            }
            None => {
                if in_entry {
                    trim(&mut text);
                    e.texts.push(text.clone());
                }
                if e.texts.len() != e.lines.len() {
                    return Err(TransferError::UnpairedText);
                }
            }
        }
    }
    Ok(e)
}

/// `Parse*ID`: "<id><tag><name>": the id (`atoi` of the line's first `index` characters, `index` the tag's byte
/// position) and the name after `skip` characters (None when the tag ends the line: the caller's name kept); None
/// when the tag is not in the line after its first byte.
fn parse(line: &[u8], tag: &[u8], skip: usize) -> Option<(i32, Option<Vec<u8>>)> {
    let index = ee_base::ustring::find(line, tag, 0).filter(|&index| index != 0)?;
    let id = atoi(&line[..utf8::bytes_of_chars(line, index)]) as i32;
    let rest = (index + 1 < line.len()).then(|| line[utf8::bytes_of_chars(line, index + skip)..].to_vec());
    Some((id, rest))
}

/// `ParseEffectID`: "<id>_Effect:<name>", version 0 "<id>_<name>".
fn parse_effect(line: &[u8], format: TextFormat) -> Option<(i32, Option<Vec<u8>>)> {
    match format {
        TextFormat::Legacy => parse(line, b"_", 1),
        TextFormat::Tagged => parse(line, b"_Effect:", 8),
    }
}

fn parse_condition(line: &[u8]) -> Option<(i32, Option<Vec<u8>>)> {
    parse(line, b"_Condition:", 11)
}

fn parse_player(line: &[u8]) -> Option<(i32, Option<Vec<u8>>)> {
    parse(line, b"_Player Name:", 13)
}

/// The parsed id, the name kept from the last entry when the line has none.
fn take(parsed: (i32, Option<Vec<u8>>), name: &mut Vec<u8>) -> i32 {
    if let Some(rest) = parsed.1 {
        *name = rest;
    }
    parsed.0
}

#[derive(Debug)]
pub struct ValidationError {
    pub(super) kind: TextError,
    pub(super) id: i32,
    pub(super) line: Vec<u8>,
    pub(super) name: Vec<u8>,
}

/// Validation preserves the previous name across lines, including names
/// immediately before a localization callback.
#[derive(Default)]
pub(super) struct Import {
    entries: Option<Entries>,
    index: usize,
    name: Vec<u8>,
    failed: bool,
}

impl Import {
    pub(super) fn resume<T: Text + ?Sized>(&mut self, t: &mut T, format: TextFormat, check: bool) -> TransferStep {
        if self.entries.is_none() {
            self.entries = Some(match read_entries(t) {
                Ok(entries) => entries,
                Err(error) => return TransferStep::Finished(Err(error)),
            });
            if check {
                t.clear_errors();
            }
        }
        let entries = self.entries.as_ref().unwrap();
        if check {
            while let Some(line) = entries.lines.get(self.index) {
                self.index += 1;
                if let Some(error) = validate_line(t, line, format, &mut self.name) {
                    self.failed = true;
                    return TransferStep::Localize(error);
                }
            }
        }
        if self.failed {
            return TransferStep::Finished(Err(TransferError::Validation));
        }
        TransferStep::Finished(apply(t, &entries.lines, &entries.texts, format))
    }
}

fn validate_line<T: Text + ?Sized>(
    t: &T,
    line: &[u8],
    format: TextFormat,
    name: &mut Vec<u8>,
) -> Option<ValidationError> {
    if media_slot(line).is_some() {
        return None;
    }
    let (error, id, scenario_name) = if let Some(p) = parse_effect(line, format) {
        let id = take(p, name);
        match t.find(ScenarioElementKind::Effects, id) {
            None => (TextError::EffectId, id, Vec::new()),
            Some(e) if t.effect(e).and_then(effect_slot).is_some() => {
                let n = t.name(e);
                if *name == n {
                    return None;
                }
                (TextError::EffectName, 0, n)
            }
            Some(_) => (TextError::EffectType, 0, Vec::new()),
        }
    } else if let Some(p) = parse_condition(line) {
        let id = take(p, name);
        match t.find(ScenarioElementKind::Conditions, id) {
            None => (TextError::ConditionId, id, Vec::new()),
            Some(c) if t.condition_type(c) == Some(ConditionKind::ChatContains.code()) => {
                let n = t.name(c);
                if *name == n {
                    return None;
                }
                (TextError::ConditionName, 0, n)
            }
            Some(_) => (TextError::ConditionType, 0, Vec::new()),
        }
    } else if let Some(p) = parse_player(line) {
        let id = take(p, name);
        if id != 0 && (id as u32) < t.players() {
            return None;
        }
        (TextError::Player, id, Vec::new())
    } else {
        (TextError::Token, 0, Vec::new())
    };
    Some(ValidationError { kind: error, id, line: line.to_vec(), name: scenario_name })
}

/// `ImportText`: each entry to the media strings, else the effect, condition or player it names renamed and its
/// text set; stops at an unknown token or id, or an element whose kind takes no text (an effect is renamed
/// first). A player number out of range is skipped.
fn apply<T: Text + ?Sized>(
    t: &mut T,
    lines: &[Vec<u8>],
    texts: &[Vec<u8>],
    format: TextFormat,
) -> Result<(), TransferError> {
    let mut name: Vec<u8> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        // a last text the file did not end (no final new line): the original read past its list; empty here
        let text = texts.get(i).map_or(&[][..], Vec::as_slice);
        if let Some(slot) = media_slot(line) {
            t.set_media(slot, text);
            continue;
        }
        if let Some(p) = parse_effect(line, format) {
            let id = take(p, &mut name);
            let Some(e) = t.find(ScenarioElementKind::Effects, id) else {
                return Err(TransferError::Entry(TextError::EffectId));
            };
            t.set_name(e, &name);
            if let Some(fields) = t.effect(e) {
                if let Some(slot) = effect_slot(fields) {
                    t.set_text(slot, e, text);
                } else if fields.is(EffectKind::Media) || fields.is(EffectKind::Object) {
                    return Err(TransferError::Entry(TextError::EffectType));
                }
            }
            continue;
        }
        if let Some(p) = parse_condition(line) {
            let id = take(p, &mut name);
            let Some(c) = t.find(ScenarioElementKind::Conditions, id) else {
                return Err(TransferError::Entry(TextError::ConditionId));
            };
            if t.condition_type(c) != Some(ConditionKind::ChatContains.code()) {
                return Err(TransferError::Entry(TextError::ConditionType));
            }
            t.set_name(c, &name);
            t.set_text(TextSlot::Chat, c, text);
            continue;
        }
        let Some(p) = parse_player(line) else {
            return Err(TransferError::Entry(TextError::Token));
        };
        let id = PlayerId::from_index(take(p, &mut name) as u32 as usize);
        let Some(id) = id.filter(|&id| id != PlayerId::GAIA && id.index() < t.players() as usize) else {
            continue;
        };
        if t.player_name(id).is_some() {
            t.set_player_name(id, &name);
        } else {
            return Err(TransferError::Entry(TextError::Player));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::fields::EeScenarioConditionFields;

    /// An element: its name, id and numbers.
    #[derive(Default)]
    struct El {
        name: Vec<u8>,
        id: u32,
        condition: EeScenarioConditionFields,
        effect: EeScenarioEffectFields,
    }

    /// The lists.
    #[derive(Default)]
    struct Mock {
        els: Vec<El>,
        conditions: Vec<usize>,
        effects: Vec<usize>,
    }

    /// The elements' texts (by element, then slot), the players, a file read as `fgets` reads it (511 bytes or
    /// through a new line) and written, the errors, the media strings.
    #[derive(Default)]
    struct Host {
        lists: Mock,
        texts: Vec<[Vec<u8>; 4]>,
        players: Vec<Option<Vec<u8>>>,
        input: Vec<u8>,
        at: usize,
        end: bool,
        out: Vec<u8>,
        fail_writes_after: Option<usize>,
        writes: usize,
        errors: Vec<(TextError, i32, String, String)>,
        media: [Vec<u8>; 4],
    }

    fn s(b: &[u8]) -> String {
        String::from_utf8_lossy(b).into_owned()
    }

    fn import(t: &mut Host, format: TextFormat, check: bool) -> Result<(), TransferError> {
        let mut import = Import::default();
        loop {
            match import.resume(t, format, check) {
                TransferStep::Finished(result) => return result,
                TransferStep::Localize(e) => t.errors.push((e.kind, e.id, s(&e.line), s(&e.name))),
            }
        }
    }

    impl Host {
        fn file(&mut self, text: &[u8]) {
            self.input = text.to_vec();
            self.at = 0;
            self.end = false;
        }
    }

    impl Text for Host {
        type Key = usize;
        fn elements(&self, list: ScenarioElementKind) -> &[usize] {
            if list == ScenarioElementKind::Conditions {
                &self.lists.conditions
            } else {
                &self.lists.effects
            }
        }
        fn id(&self, e: usize) -> u32 {
            self.lists.els[e].id
        }
        fn name(&self, e: usize) -> Vec<u8> {
            self.lists.els[e].name.clone()
        }
        fn set_name(&mut self, e: usize, name: &[u8]) {
            self.lists.els[e].name = name.to_vec();
        }
        fn effect(&self, e: usize) -> Option<&EeScenarioEffectFields> {
            Some(&self.lists.els[e].effect)
        }
        fn condition_type(&self, e: usize) -> Option<u32> {
            Some(self.lists.els[e].condition.kind)
        }
        fn text(&mut self, slot: TextSlot, e: usize) -> Vec<u8> {
            self.texts[e][slot as usize].clone()
        }
        fn set_text(&mut self, slot: TextSlot, e: usize, text: &[u8]) {
            self.texts[e][slot as usize] = text.to_vec();
        }
        fn players(&self) -> u32 {
            self.players.len() as u32
        }
        fn player_name(&mut self, p: PlayerId) -> Option<Vec<u8>> {
            self.players.get(p.index()).cloned().flatten()
        }
        fn set_player_name(&mut self, p: PlayerId, name: &[u8]) {
            self.players[p.index()] = Some(name.to_vec());
        }
        fn write(&mut self, text: &[u8]) -> bool {
            self.writes += 1;
            if self.fail_writes_after.is_some_and(|n| self.writes > n) {
                return false;
            }
            self.out.extend_from_slice(text);
            true
        }
        fn eof(&mut self) -> bool {
            self.end
        }
        fn read_line(&mut self) -> Option<Vec<u8>> {
            if self.at >= self.input.len() {
                self.end = true;
                return None;
            }
            let rest = &self.input[self.at..];
            let mut n = rest.len().min(511);
            if let Some(k) = rest[..n].iter().position(|&b| b == b'\n') {
                n = k + 1;
            }
            self.at += n;
            if self.at >= self.input.len() && rest[n - 1] != b'\n' {
                self.end = true;
            }
            Some(rest[..n].to_vec())
        }
        fn clear_errors(&mut self) {
            self.errors.clear();
        }
        fn media(&mut self, slot: u32) -> Vec<u8> {
            self.media[slot as usize].clone()
        }
        fn set_media(&mut self, slot: u32, text: &[u8]) {
            self.media[slot as usize] = text.to_vec();
        }
    }

    #[test]
    fn the_media_tags_name_their_sections() {
        assert_eq!(media_slot(b"0_Hints"), Some(0));
        assert_eq!(media_slot(b"1_After Math"), Some(1));
        assert_eq!(media_slot(b"2_History"), Some(2));
        assert_eq!(media_slot(b"3_Instructions"), Some(3));
        assert_eq!(media_slot(b"0_hints"), None);
        assert_eq!(media_slot(b"0_Hints "), None);
        assert_eq!(media_slot(b""), None);
    }

    #[allow(clippy::too_many_arguments)]
    fn effect(l: &mut Mock, t: &mut Host, id: u32, name: &str, kind: u32, action: u32, slot: usize, text: &str) {
        let mut e = El { name: name.as_bytes().to_vec(), id, ..Default::default() };
        e.effect.kind = kind;
        if kind == EffectKind::Media.code() {
            e.effect.media_action = action;
        } else {
            e.effect.object_action = action;
        }
        l.els.push(e);
        l.effects.push(l.els.len() - 1);
        let mut texts: [Vec<u8>; 4] = Default::default();
        texts[slot] = text.as_bytes().to_vec();
        t.texts.push(texts);
    }

    fn condition(l: &mut Mock, t: &mut Host, id: u32, name: &str, kind: u32, chat: &str) {
        let mut e = El { name: name.as_bytes().to_vec(), id, ..Default::default() };
        e.condition.kind = kind;
        l.els.push(e);
        l.conditions.push(l.els.len() - 1);
        let mut texts: [Vec<u8>; 4] = Default::default();
        texts[3] = chat.as_bytes().to_vec();
        t.texts.push(texts);
    }

    /// Effects 0 (none), 5 (change text), 2 (dialogue), 3 (class name), 4 (a media action without a text);
    /// conditions 9 (chat), 6 (chat, no text), 1 (another kind); players nature, 1, none, 3.
    fn scenario() -> Host {
        const MEDIA: u32 = EffectKind::Media.code();
        let mut l = Mock::default();
        let mut t = Host {
            players: vec![Some(b"World".to_vec()), Some(b"Human".to_vec()), None, Some(b"Comp".to_vec())],
            ..Default::default()
        };
        effect(&mut l, &mut t, 0, "Do Nothing", 0, 0, 0, "");
        effect(&mut l, &mut t, 5, "<A>", MEDIA, MediaKind::ChangeText.code(), 0, "Briefing \u{fc}\nline 2");
        effect(&mut l, &mut t, 2, "<B>", MEDIA, MediaKind::SendDialogue.code(), 1, "Hello \u{65e5}");
        effect(&mut l, &mut t, 3, "<C>", EffectKind::Object.code(), ObjectAction::ClassName.code(), 2, "Class X");
        effect(&mut l, &mut t, 4, "<D>", MEDIA, 5, 1, "not a text kind");
        condition(&mut l, &mut t, 9, "<E>", ConditionKind::ChatContains.code(), "gg");
        condition(&mut l, &mut t, 6, "<F>", ConditionKind::ChatContains.code(), "");
        condition(&mut l, &mut t, 1, "<G>", 2, "other kind");
        t.media = [b"hint".to_vec(), b"after".to_vec(), b"".to_vec(), b"do".to_vec()];
        t.lists = l;
        t
    }

    #[test]
    fn export_writes_the_media_the_texts_and_the_players() {
        let mut t = scenario();
        assert_eq!(export(&mut t), Ok(()));
        assert_eq!(
            s(&t.out),
            "{1_After Math}\nafter\n\n{0_Hints}\nhint\n\n{3_Instructions}\ndo\n\n{2_History}\n\n\n\
             {5_Effect:<A>}\nBriefing \u{fc}\nline 2\n\n{2_Effect:<B>}\nHello \u{65e5}\n\n{3_Effect:<C>}\nClass X\n\n\
             {9_Condition:<E>}\ngg\n\n{1_Player Name:Human}\n{3_Player Name:Comp}\n"
        );
    }

    #[test]
    fn export_stops_at_a_write_error_but_the_players_loop_goes_on() {
        let mut t = scenario();
        t.fail_writes_after = Some(9);
        assert_eq!(export(&mut t), Err(TransferError::Write));
        // the media's eight writes and the first effect's line, its text not written; then the two players' lines
        assert_eq!(t.writes, 9 + 1 + 2);
        let mut t = scenario();
        t.fail_writes_after = Some(2);
        assert_eq!(export(&mut t), Err(TransferError::Write));
        assert_eq!(t.writes, 3);
    }

    #[test]
    fn an_export_imports_back_unchanged() {
        let mut t = scenario();
        export(&mut t).unwrap();
        let mut t2 = scenario();
        for texts in t2.texts.iter_mut() {
            *texts = Default::default();
        }
        t2.media = Default::default();
        t2.players[1] = Some(b"x".to_vec());
        t2.file(&t.out);
        assert_eq!(import(&mut t2, TextFormat::Tagged, true), Ok(()));
        assert!(t2.errors.is_empty());
        assert_eq!(
            t2.texts,
            t.texts
                .iter()
                .enumerate()
                .map(|(i, x)| if i == 4 || i == 7 { Default::default() } else { x.clone() })
                .collect::<Vec<_>>()
        );
        assert_eq!(t2.media, t.media);
        assert_eq!(t2.players, t.players);
    }

    #[test]
    fn a_text_loses_two_final_new_lines_at_most() {
        let mut t = scenario();
        t.file(b"junk before\n{0_Hints}\na\n\n\n\n{2_History}\n\xc3\xbc\n{3_Instructions}\n\n");
        assert_eq!(import(&mut t, TextFormat::Tagged, false), Ok(()));
        assert_eq!(t.media[0], b"a\n\n");
        assert_eq!(t.media[2], "\u{fc}".as_bytes());
        assert_eq!(t.media[3], b"");
    }

    #[test]
    fn long_lines_are_read_511_bytes_at_a_time() {
        let mut t = scenario();
        let (a, b) = ("a".repeat(600), "b".repeat(511));
        t.file(format!("{{2_History}}\n{a}\n{b}{{3_Effect:<C>}}\nafter\n").as_bytes());
        assert_eq!(import(&mut t, TextFormat::Tagged, true), Ok(()));
        assert_eq!(s(&t.media[2]), format!("{a}\n{b}"));
        assert_eq!(s(&t.texts[3][2]), "after");
    }

    #[test]
    fn lines_of_three_tokens_are_dropped_and_two_start_an_entry() {
        let mut t = scenario();
        t.file(b"{0_Hints}\none\na{b}c\n{a}{b}\n{}\n");
        assert_eq!(import(&mut t, TextFormat::Tagged, false), Ok(()));
        // a line of fewer than two tokens is appended whole, braces included
        assert_eq!(t.media[0], b"one\n{}");
        t.file(b"x{y\n");
        assert_eq!(import(&mut t, TextFormat::Tagged, true), Err(TransferError::Validation));
        assert_eq!(t.errors, vec![(TextError::Token, 0, "x".into(), "".into())]);
    }

    #[test]
    fn validation_lists_every_bad_entry() {
        let mut t = scenario();
        t.file(
            "{3_Effect:Renamed}\nt\n{0_Player Name:Z}\n{4_Player Name:Y}\n{3_Player Name:ok}\n{7_Bogus}\n\
             {99_Effect:x}\n{4_Effect:<D>}\n{99_Condition:x}\n{1_Condition:<G>}\n{9_Condition:Wrong}\n\
             {\u{fc}3_Effect:x}\n{0_Hints}\nfine\n"
                .as_bytes(),
        );
        let before = t.media.clone();
        assert_eq!(import(&mut t, TextFormat::Tagged, true), Err(TransferError::Validation));
        assert_eq!(t.media, before);
        let e = |k, id, line: &str, name: &str| (k, id, line.to_string(), name.to_string());
        assert_eq!(
            t.errors,
            vec![
                e(TextError::EffectName, 0, "3_Effect:Renamed", "<C>"),
                e(TextError::Player, 0, "0_Player Name:Z", ""),
                e(TextError::Player, 4, "4_Player Name:Y", ""),
                e(TextError::Token, 0, "7_Bogus", ""),
                e(TextError::EffectId, 99, "99_Effect:x", ""),
                e(TextError::EffectType, 0, "4_Effect:<D>", ""),
                e(TextError::ConditionId, 99, "99_Condition:x", ""),
                e(TextError::ConditionType, 0, "1_Condition:<G>", ""),
                e(TextError::ConditionName, 0, "9_Condition:Wrong", "<E>"),
                // "ü3": the tag's byte index (3) taken as characters: the id is atoi("ü3_") = 0
                e(TextError::EffectType, 0, "\u{fc}3_Effect:x", ""),
            ]
        );
    }

    #[test]
    fn applying_stops_at_the_first_bad_entry_an_effect_renamed_first() {
        let mut t = scenario();
        t.file(
            b"{3_Effect:New}\nnew class\n{0_Player Name:Z}\n{9_Player Name:Y}\n{3_Player Name:P3}\n\
              {4_Effect:Media}\nx\n{0_Hints}\nlate\n",
        );
        assert_eq!(import(&mut t, TextFormat::Tagged, false), Err(TransferError::Entry(TextError::EffectType)));
        assert_eq!(s(&t.lists.els[3].name), "New");
        assert_eq!(s(&t.texts[3][2]), "new class");
        assert_eq!(t.players[3].as_deref(), Some(&b"P3"[..]));
        // the media effect whose action takes no text: renamed, then the stop
        assert_eq!(s(&t.lists.els[4].name), "Media");
        assert_eq!(t.media[0], b"hint");
        // a missing player in range stops too
        t.file(b"{2_Player Name:P2}\n{0_Hints}\nlate\n");
        assert_eq!(import(&mut t, TextFormat::Tagged, false), Err(TransferError::Entry(TextError::Player)));
        assert_eq!(t.media[0], b"hint");
    }

    #[test]
    fn an_unchecked_import_reports_the_first_invalid_entry() {
        for (tag, reason) in [
            ("garbage", TextError::Token),
            ("99_Effect:x", TextError::EffectId),
            ("99_Condition:x", TextError::ConditionId),
            ("1_Condition:x", TextError::ConditionType),
        ] {
            let mut t = scenario();
            t.file(format!("{{{tag}}}\nignored\n{{0_Hints}}\nlate\n").as_bytes());
            assert_eq!(import(&mut t, TextFormat::Tagged, false), Err(TransferError::Entry(reason)));
            assert_eq!(t.media[0], b"hint");
        }
    }

    #[test]
    fn the_editor_accepts_only_the_two_known_text_formats() {
        for (version, format) in [(0, TextFormat::Legacy), (1, TextFormat::Tagged)] {
            assert_eq!(TextFormat::from_version(version), Some(format));
            assert_eq!(format.version(), version);
        }
        assert_eq!(TextFormat::from_version(2), None);
        assert_eq!(TextFormat::from_version(u32::MAX), None);
    }

    #[test]
    fn version_0_names_effects_by_the_first_underscore() {
        let mut t = scenario();
        let file = b"{5_<A>}\nzero\n{2_Effect:<B>}\nzero two\n{9_Condition:<E>}\nxx\n";
        t.file(file);
        assert_eq!(import(&mut t, TextFormat::Legacy, true), Err(TransferError::Validation));
        assert_eq!(t.errors[0], (TextError::EffectName, 0, "2_Effect:<B>".into(), "<B>".into()));
        assert_eq!(t.errors[1], (TextError::EffectId, 9, "9_Condition:<E>".into(), "".into()));
        t.file(file);
        assert_eq!(import(&mut t, TextFormat::Legacy, false), Err(TransferError::Entry(TextError::EffectId)));
        assert_eq!(s(&t.texts[1][0]), "zero");
        assert_eq!(s(&t.lists.els[2].name), "Effect:<B>");
        // "<id>_" alone: the name of the entry before is kept
        let mut t = scenario();
        t.file(b"{5_Renamed}\none\n{2_}\ntwo\n");
        assert_eq!(import(&mut t, TextFormat::Legacy, false), Ok(()));
        assert_eq!(s(&t.lists.els[2].name), "Renamed");
        assert_eq!(s(&t.texts[2][1]), "two");
    }

    #[test]
    fn a_file_without_a_final_new_line_gives_its_last_entry_no_text() {
        let mut t = scenario();
        t.file(b"{0_Hints}\none\n{2_History}\nlast");
        assert_eq!(import(&mut t, TextFormat::Tagged, true), Ok(()));
        assert_eq!(t.media[0], b"one");
        assert_eq!(t.media[2], b"");
        t.file(b"");
        assert_eq!(import(&mut t, TextFormat::Tagged, true), Ok(()));
    }

    #[test]
    fn atoi_reads_a_prefix_and_saturates() {
        assert_eq!(atoi(b" -12x"), -12);
        assert_eq!(atoi(b"+7"), 7);
        assert_eq!(atoi(b"99999999999"), i32::MAX);
        assert_eq!(atoi(b"-99999999999"), i32::MIN);
        assert_eq!(atoi(b"\xc3\xbc3"), 0);
    }
}
