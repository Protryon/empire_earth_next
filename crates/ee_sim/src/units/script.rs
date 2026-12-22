//! The unit AI scripts whole in Rust (RUST_PLAN R5b.4, the twentieth round): `Unit AI Scripts\<name>.tai` parsed into
//! actions (states) whose triggers name the next action, the action and trigger name tables, the scripts' cache
//! (`EEUnitAction.cpp` 0x22a509..0x22d95f: `EEGetScriptToken`, `EEStripScript`, `RegisterAll` for both tables,
//! `GetActionID`/`GetTriggerID` and the names, `EELoadScript`, `AddTrigger`, `Link`, `GetScript`, `DeleteScripts`).
//!
//! Scripts own boxed actions at stable addresses until teardown. A command handle
//! identifies an action, not a pointer to a standalone action number. The caller
//! provides the archive-aware script source.
//!
//! The parser is the original's, byte for byte: the comment strip and blank folding, the quote-aware tokens, the
//! `anyof(`/`allof(` lists re-read with `", "` after rewinding the cursor, the `true(`/`false(` names cut as
//! `UString::Copy` cut them (start after the parenthesis, `length - 6` characters, ending at the token's end), the
//! includes' names (`#include("X.tai")`: from the 11th character, `length - 16` characters), a `remove()` token
//! ignored, a single-event trigger replacing (or, with no actions, removing) the action's trigger on that event. The
//! name tables keep the first registration of a name and of an id (`std::map::insert`): two triggers share 12007.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::world::addr_map::AddrMap;

include!("script_names.rs");

/// `kActionIdle`
const ACTION_IDLE: i32 = 5000;

/// The action id of a name (0 unknown): the first registration.
pub fn action_id(name: &[u8]) -> i32 {
    lookup_id(&ACTION_NAMES, name)
}

/// The trigger id of a name (0 unknown).
pub fn trigger_id(name: &[u8]) -> i32 {
    lookup_id(&TRIGGER_NAMES, name)
}

fn lookup_id(table: &[(&[u8], u32)], name: &[u8]) -> i32 {
    table.iter().find(|(n, _)| &n[..n.len() - 1] == name).map_or(0, |(_, v)| *v as i32)
}

/// The NUL-terminated name of an action id ("" unknown).
pub fn action_name(id: u32) -> &'static [u8] {
    ACTION_NAMES.iter().find(|(_, v)| *v == id).map_or(b"\0", |(n, _)| n)
}

/// One trigger: its events (all of or any of them), the actions it names (resolved by the link).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trigger {
    pub conditions: Vec<i64>,
    pub any_of: bool,
    pub all_of: bool,
    pub true_id: i32,
    pub false_id: i32,
    pub true_action: u64,
    pub false_action: u64,
}

pub(super) const DEPARTURE: u32 = crate::unit_ids::EEUnitActionID::kActionSendParatrooperPlaneOffMap as u32;

/// A script action and its triggers. The triggers never change once the script is linked, so an evaluation
/// shares them while its conditions run game code.
#[derive(Debug)]
pub struct Action {
    pub kind: u32,
    pub triggers: Arc<Vec<Trigger>>,
}

impl Action {
    pub fn new(kind: u32) -> Self {
        Self { kind, triggers: Arc::default() }
    }

    /// Append a trigger while the script is being made.
    pub fn push_trigger(&mut self, trigger: Trigger) {
        Arc::make_mut(&mut self.triggers).push(trigger);
    }
}
fn new_action(kind: i32) -> Box<Action> {
    Box::new(Action::new(kind as u32))
}

/// A script: its actions by id.
#[derive(Debug, Default)]
pub struct Script {
    pub actions: BTreeMap<i32, Box<Action>>,
}

#[derive(Debug, Default)]
pub(crate) struct Scripts {
    by_name: BTreeMap<Vec<u8>, Box<Script>>,
    by_action: AddrMap<Registered>,
}

/// What a command handle names: an action of a script.
#[derive(Debug)]
struct Registered {
    script: Vec<u8>,
    id: i32,
    triggers: Arc<Vec<Trigger>>,
}

/// `EEStripScript`: the comments (a slash to the line's end) out, white space folded into single blanks (none
/// leading), a comma before the closing bracket of each `anyof(`/`allof(` list.
pub fn strip(text: &[u8]) -> Vec<u8> {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    let text = &text[..end];
    let mut out = Vec::with_capacity(text.len());
    let (mut comment, mut blank, mut in_list) = (false, false, false);
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        if comment {
            if c == b'\n' {
                comment = false;
            }
            i += 1;
        } else if c == b'/' {
            comment = true;
            i += 1;
        } else if c == b'\r' || c == b'\n' || c == b' ' || c == b'\t' {
            if !blank && !out.is_empty() {
                out.push(b' ');
                blank = true;
            }
            i += 1;
        } else {
            if text[i..].starts_with(b"anyof(") || text[i..].starts_with(b"allof(") {
                in_list = true;
            }
            if c == b')' && in_list {
                out.push(b',');
                in_list = false;
            }
            out.push(c);
            i += 1;
            blank = false;
        }
    }
    out
}

/// `EEGetScriptToken`: the next token up to one of the delimiters outside quotes (the delimiter consumed); `None` at
/// the text's end with an empty token.
pub fn token(delimiters: &[u8], text: &[u8], cursor: &mut usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut quoted = false;
    while *cursor < text.len() && text[*cursor] != 0 {
        let c = text[*cursor];
        if delimiters.contains(&c) && !quoted {
            *cursor += 1;
            break;
        }
        if c == b'"' {
            quoted = !quoted;
        }
        out.push(c);
        *cursor += 1;
    }
    (!out.is_empty()).then_some(out)
}

/// `UString::Find`: the first position of `needle`, else the length.
fn find(hay: &[u8], needle: &[u8]) -> usize {
    if needle.len() > hay.len() {
        return hay.len();
    }
    (0..=hay.len() - needle.len()).find(|&i| hay[i..].starts_with(needle)).unwrap_or(hay.len())
}

/// `UString::Copy(token, start, count, 0, false)` as the parser uses it: from `start`, `count` characters (a
/// negative count wraps), ending at the token's end.
fn cut(token: &[u8], start: usize, count: isize) -> Vec<u8> {
    if start > token.len() {
        return Vec::new();
    }
    let end = if count < 0 { token.len() } else { (start + count as usize).min(token.len()) };
    token[start..end.max(start)].to_vec()
}

/// `EEUnitAction::AddTrigger`: a single-event any-of trigger replaces the action's triggers on that one event (or,
/// with no actions, removes them); otherwise it is appended.
pub fn add_trigger(triggers: &mut Vec<Trigger>, t: Trigger) {
    let mut replaced = false;
    if t.any_of && t.conditions.len() == 1 {
        let mut i = 0;
        while i < triggers.len() {
            let e = &triggers[i];
            if !e.any_of || e.conditions.len() != 1 || e.conditions[0] != t.conditions[0] {
                i += 1;
                continue;
            }
            replaced = true;
            if t.true_id == 0 && t.false_id == 0 {
                triggers.remove(i);
            } else {
                triggers[i] = t.clone();
                i += 1;
            }
        }
    }
    if !replaced {
        triggers.push(t);
    }
}

/// Where the parser gets a script's text.
pub trait ScriptSource {
    /// the bytes of `Unit AI Scripts\<name>.tai`, `None` when it is missing or does not open
    fn read(&mut self, name: &[u8]) -> Option<Vec<u8>>;
}

fn action_addr(a: &Action) -> u64 {
    std::ptr::from_ref(a) as u64
}

fn ensure_action(script: &mut Script, id: i32) {
    script.actions.entry(id).or_insert_with(|| new_action(id));
}

/// `EELoadScript`: the file's actions and triggers into the script (the includes first where they stand).
pub fn load(name: &[u8], script: &mut Script, source: &mut (impl ScriptSource + ?Sized)) {
    let Some(bytes) = source.read(name) else { return };
    let result: Result<(), std::convert::Infallible> = parse(&bytes, script, |include, script| {
        load(include, script, source);
        Ok(())
    });
    let Ok(()) = result;
}

fn parse<E>(
    bytes: &[u8],
    script: &mut Script,
    mut read_include: impl FnMut(&[u8], &mut Script) -> Result<(), E>,
) -> Result<(), E> {
    let text = strip(bytes);
    let mut cursor = 0usize;
    let mut delimiters: &[u8] = b" ";
    let mut state = 0;
    let mut pending: Vec<u8> = Vec::new();
    let mut current_action = 0i32;
    let mut trigger = Trigger::default();
    let mut include: Vec<u8> = Vec::new();
    let mut action_name: Vec<u8> = Vec::new();
    loop {
        let t = if !pending.is_empty() {
            std::mem::take(&mut pending)
        } else {
            match token(delimiters, &text, &mut cursor) {
                Some(t) => t,
                None => break,
            }
        };
        match state {
            0 => {
                if find(&t, b"#include(") < t.len() {
                    if 10 <= t.len() + 1 {
                        include = cut(&t, 10, t.len() as isize - 16);
                    }
                    read_include(&include, script)?;
                } else {
                    current_action = action_id(&t);
                    ensure_action(script, current_action);
                    state = 1;
                }
            }
            1 => {
                if t[0] == b'{' {
                    trigger = Trigger { any_of: true, ..Default::default() };
                    state = 2;
                }
            }
            2 => {
                trigger.any_of = find(&t, b"anyof(") < t.len();
                trigger.all_of = find(&t, b"allof(") < t.len();
                if !trigger.any_of && !trigger.all_of {
                    trigger.any_of = true;
                    trigger.conditions.push(i64::from(trigger_id(&t)));
                    state = 4;
                } else {
                    delimiters = b", ";
                    cursor = cursor.wrapping_sub(t.len() - 5);
                    state = 3;
                }
            }
            3 => {
                if t[0] == b')' {
                    delimiters = b" ";
                    state = 4;
                } else {
                    trigger.conditions.push(i64::from(trigger_id(&t)));
                }
            }
            _ => {
                let at = find(&t, b"true(");
                if at < t.len() {
                    action_name = cut(&t, at + 5, t.len() as isize - 6);
                    trigger.true_id = action_id(&action_name);
                } else {
                    let at = find(&t, b"false(");
                    if at < t.len() {
                        action_name = cut(&t, at + 6, t.len() as isize - 7);
                        trigger.false_id = action_id(&action_name);
                    } else if find(&t, b"remove()") >= t.len() {
                        if let Some(act) = script.actions.get_mut(&current_action) {
                            add_trigger(Arc::make_mut(&mut act.triggers), std::mem::take(&mut trigger));
                        }
                        if t[0] == b'}' {
                            state = 0;
                        } else {
                            trigger = Trigger { any_of: true, ..Default::default() };
                            pending = t;
                            state = 2;
                        }
                    }
                }
            }
        }
    }
    let _ = action_name;
    Ok(())
}

/// `EEUnitAction::Link` over the script: every trigger's actions resolved, an empty action made for one missing.
pub fn link(script: &mut Script) {
    let mut needed = Vec::new();
    for act in script.actions.values() {
        for t in act.triggers.iter() {
            if t.true_id != 0 {
                needed.push(t.true_id);
            }
            if t.false_id != 0 {
                needed.push(t.false_id);
            }
        }
    }
    for id in needed {
        ensure_action(script, id);
    }
    let addrs: BTreeMap<i32, u64> = script.actions.iter().map(|(&id, a)| (id, action_addr(a))).collect();
    for act in script.actions.values_mut() {
        for t in Arc::make_mut(&mut act.triggers) {
            if t.true_id != 0 {
                t.true_action = addrs[&t.true_id];
            }
            if t.false_id != 0 {
                t.false_action = addrs[&t.false_id];
            }
        }
    }
}

/// File reads and linking run outside the class owner.
pub fn prepare_script(name: &[u8], source: &mut (impl ScriptSource + ?Sized)) -> Box<Script> {
    let mut script = Box::new(Script::default());
    load(name, &mut script, source);
    finish(script)
}

fn finish(mut script: Box<Script>) -> Box<Script> {
    link(&mut script);
    script.actions.entry(ACTION_IDLE).or_insert_with(|| new_action(ACTION_IDLE));
    script
}

/// Script inputs supplied with a standalone object database. Names omit
/// the .tai suffix and match the case-insensitive native file lookup.
/// Check includes during parsing so repeated, non-recursive includes still
/// replace triggers at their original locations.
#[derive(Default)]
pub struct UnitScripts {
    files: BTreeMap<Vec<u8>, Vec<u8>>,
}

impl UnitScripts {
    pub fn insert(&mut self, name: &[u8], source: Vec<u8>) -> Result<(), &'static str> {
        use std::collections::btree_map::Entry;
        let Entry::Vacant(slot) = self.files.entry(name.to_ascii_lowercase()) else {
            return Err("duplicate unit script");
        };
        slot.insert(source);
        Ok(())
    }

    pub fn prepare(&self, name: &[u8]) -> Result<Box<Script>, &'static str> {
        let mut script = Box::new(Script::default());
        // A cycle-free include graph may still expand exponentially.
        let mut remaining = 8 * 1024 * 1024;
        self.expand(name, &mut script, &mut Vec::new(), &mut remaining)?;
        Ok(finish(script))
    }

    fn expand(
        &self,
        name: &[u8],
        script: &mut Script,
        stack: &mut Vec<Vec<u8>>,
        remaining: &mut usize,
    ) -> Result<(), &'static str> {
        let key = name.to_ascii_lowercase();
        let bytes = self.files.get(&key).ok_or("missing unit script")?;
        if stack.contains(&key) || stack.len() >= 64 {
            return Err("recursive or excessively nested unit script");
        }
        *remaining = remaining.checked_sub(bytes.len()).ok_or("unit script expansion exceeds limit")?;
        stack.push(key);
        parse(bytes, script, |include, script| self.expand(include, script, stack, remaining))?;
        stack.pop();
        Ok(())
    }
}

impl Script {
    /// Install a prepared script in this session. A repeated name keeps
    /// the existing commands and their addresses, as during class loading.
    pub fn install(
        self: Box<Self>,
        world: &mut crate::World,
        name: &[u8],
    ) -> crate::world::unit_class_fields::AiScriptHandle {
        let script = world.scripts.get_or_publish(name, Some(self)).expect("provided script");
        crate::world::unit_class_fields::AiScriptHandle::from_raw(std::ptr::from_ref(script) as usize)
    }
}

impl Scripts {
    /// A cache miss lets the caller release the world for file access. A
    /// recursive load can register the name first, so keep its action index.
    pub(super) fn get_or_publish(&mut self, name: &[u8], loaded: Option<Box<Script>>) -> Option<&Script> {
        let Some(script) = loaded else {
            return self.by_name.get(name).map(Box::as_ref);
        };
        let entry = self.by_name.entry(name.to_vec()).or_insert_with(|| {
            for (&id, act) in &script.actions {
                let entry = Registered { script: name.to_vec(), id, triggers: act.triggers.clone() };
                self.by_action.insert(action_addr(act), entry);
            }
            script
        });
        Some(entry)
    }
}

#[cfg(test)]
pub(super) fn get_script(name: &[u8], source: &mut (impl ScriptSource + ?Sized)) -> u64 {
    let publish = |loaded| {
        crate::world::game_hooks::with_world_mut(|w| {
            Some(std::ptr::from_ref(w.scripts.get_or_publish(name, loaded)?) as u64)
        })
    };
    publish(None).unwrap_or_else(|| publish(Some(prepare_script(name, source))).unwrap())
}

/// Read the script of a class already resolved in this world.
pub fn class_action(world: &crate::World, class: &crate::world::UnitClass, id: i32) -> u64 {
    find_action_in(&world.scripts, class.links.mAIScript.raw() as u64, id)
}

/// Register a leaf command with the same world that will execute the test unit.
#[cfg(any(test, feature = "test-world"))]
pub fn fixture_command(world: &mut crate::World, kind: u32) -> crate::ids::ActionHandle {
    let mut script = Box::<Script>::default();
    let id = kind as i32;
    script.actions.insert(id, new_action(id));
    let script = script.install(world, format!("fixture command {kind}").as_bytes());
    let action = find_action_in(&world.scripts, script.raw() as u64, id);
    crate::ids::ActionHandle::from_u64(action).expect("installed fixture command")
}

#[cfg(test)]
pub(super) fn find_action(script: u64, id: i32) -> u64 {
    crate::world::game_hooks::with_world(|w| find_action_in(&w.scripts, script, id))
}

fn find_action_in(scripts: &Scripts, script: u64, id: i32) -> u64 {
    if script == 0 {
        return 0;
    }
    scripts
        .by_name
        .values()
        .find(|s| std::ptr::from_ref(s.as_ref()) as u64 == script)
        .and_then(|s| s.actions.get(&id))
        .map_or(0, |a| action_addr(a))
}

/// Bind a unit to the destination's linked script. Include the
/// instruction order and branch targets in the definition fingerprint.
/// Script addresses are checked locally but never written to the archive.
#[cfg(not(test))]
pub(super) fn command_signature(
    world: &crate::World,
    class: &crate::world::UnitClass,
    kind: u32,
) -> Option<(crate::ids::ActionHandle, u64)> {
    let handle = class_action(world, class, kind as i32);
    let Registered { script: name, id, .. } = world.scripts.by_action.get(handle)?;
    let script = world.scripts.by_name.get(name)?;
    if name.is_empty() || *id != kind as i32 {
        return None;
    }
    let mut hash = crate::app::capture_record::Fnv::default();
    hash.u32(u32::try_from(name.len()).ok()?);
    hash.bytes(name);
    for (&id, action) in &script.actions {
        if action.kind != id as u32 || action.kind == DEPARTURE {
            return None;
        }
        hash.i32(id);
        hash.u32(u32::try_from(action.triggers.len()).ok()?);
        for trigger in action.triggers.iter() {
            hash.u8(trigger.any_of.into());
            hash.u8(trigger.all_of.into());
            hash.u32(u32::try_from(trigger.conditions.len()).ok()?);
            for condition in &trigger.conditions {
                hash.bytes(&condition.to_le_bytes());
            }
            for (target, link) in [(trigger.true_id, trigger.true_action), (trigger.false_id, trigger.false_action)] {
                let expected = if target == 0 { 0 } else { action_addr(script.actions.get(&target)?) };
                if expected != link {
                    return None;
                }
                hash.i32(target);
            }
        }
    }
    Some((crate::ids::ActionHandle::from_u64(handle)?, hash.0))
}

/// Match a simple command against its class script. The archive can bind a
/// leaf action by script name and kind. Actions with linked triggers or a
/// departure instruction require a wider definition than this pair.
#[cfg(not(test))]
pub(super) fn leaf_command<'w>(
    world: &'w crate::World,
    class: &crate::world::UnitClass,
    kind: u32,
) -> Option<(&'w [u8], crate::ids::ActionHandle)> {
    let scripts = &world.scripts;
    let handle = class_action(world, class, kind as i32);
    let Registered { script: name, id, .. } = scripts.by_action.get(handle)?;
    let action = scripts.by_name.get(name)?.actions.get(id)?;
    if action.kind != kind || !action.triggers.is_empty() || action.kind == DEPARTURE {
        return None;
    }
    Some((name, crate::ids::ActionHandle::from_u64(handle)?))
}

/// The kind (`mType`) of a registered action handle (`None` for 0 or unknown), using a borrowed [`Scripts`].
pub(crate) fn action_kind_in(scripts: &Scripts, action: u64) -> Option<u32> {
    if action == 0 {
        return None;
    }
    scripts.by_action.get(action).map(|a| a.id as u32)
}

/// The registered action, distinguishing an unknown command from action zero.
pub fn registered_command(world: &crate::World, command: Option<crate::ids::ActionHandle>) -> Option<u32> {
    action_kind_in(&world.scripts, crate::ids::ActionHandle::opt_u64(command))
}

/// Resolve an optional unit command while its owning world is already borrowed.
pub fn command_kind(world: &crate::World, command: Option<crate::ids::ActionHandle>) -> u32 {
    registered_command(world, command).unwrap_or(0)
}

/// The triggers of a registered action. Evaluating their conditions can run arbitrary game code, so the caller
/// shares them instead of borrowing the world.
pub(super) fn action_triggers(world: &crate::World, action: u64) -> Option<Arc<Vec<Trigger>>> {
    world.scripts.by_action.get(action).map(|a| a.triggers.clone())
}

/// `EEUnitAction::DeleteScripts`: every script and its actions freed.
pub(crate) fn delete_all(scripts: &mut Scripts) {
    scripts.by_name.clear();
    scripts.by_action.clear();
}

/// One script lookup owns its file until close, including on failed opens.
pub trait ScriptFile {
    fn find(&mut self, path: &[u8]) -> bool;
    fn open(&mut self) -> bool;
    fn length(&self) -> u32;
    fn read_bytes(&mut self, bytes: &mut [u8]);
    fn close(&mut self);
}

pub fn read_script(file: &mut impl ScriptFile, name: &[u8]) -> Option<Vec<u8>> {
    let mut path = b"Unit AI Scripts\\".to_vec();
    path.extend_from_slice(name);
    path.extend_from_slice(b".tai");
    let bytes = if file.find(&path) && file.open() {
        let mut bytes = vec![0; file.length() as usize];
        file.read_bytes(&mut bytes);
        Some(bytes)
    } else {
        None
    };
    file.close();
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_includes_link_and_reject_missing_or_ambiguous_files() {
        let mut scripts = UnitScripts::default();
        scripts.insert(b"Worker", br#"#include("base.tai")"#.to_vec()).unwrap();
        assert!(scripts.prepare(b"worker").is_err());
        assert!(scripts.insert(b"WORKER", vec![]).is_err());
        scripts.insert(b"BASE", b"Idle { AlwaysTrue true(MoveToRepairSite) }".to_vec()).unwrap();
        let script = scripts.prepare(b"worker").unwrap();
        let branch = &script.actions[&ACTION_IDLE].triggers[0];
        assert_eq!(branch.true_id, action_id(b"MoveToRepairSite"));
        assert_ne!(branch.true_action, 0);
        assert_eq!(branch.true_action, action_addr(&script.actions[&branch.true_id]));
        scripts.insert(b"loop", br#"#include("Loop.tai")"#.to_vec()).unwrap();
        assert!(scripts.prepare(b"loop").is_err());
    }

    struct Files(Vec<(&'static str, &'static str)>);

    impl ScriptSource for Files {
        fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
            self.0.iter().find(|(n, _)| n.as_bytes() == name).map(|(_, t)| t.as_bytes().to_vec())
        }
    }

    fn script_action_kind(script: &Script, action: u64) -> u32 {
        script.actions.values().find(|a| action_addr(a) == action).map_or(0, |a| a.kind)
    }

    fn triggers(script: &Script, id: i32) -> Vec<Trigger> {
        script.actions[&id].triggers.to_vec()
    }

    fn free(script: Script) {
        drop(script);
    }

    #[test]
    fn the_name_tables_keep_the_first_registration() {
        assert_eq!(action_id(b"Idle"), 5000);
        assert_eq!(action_id(b"MoveToRepairSite"), 8017);
        assert_eq!(action_id(b"NoSuchAction"), 0);
        assert_eq!(trigger_id(b"BuildingDestroyed"), 2001);
        assert_eq!(action_name(5000), b"Idle\0");
        assert_eq!(action_name(123_456), b"\0");
        // two triggers share 12007: the first registered keeps the id's name
        assert_eq!(trigger_id(b"GarrisonUpgrade"), 12007);
        assert_eq!(trigger_id(b"LoadableUnitLoaded"), 12007);
        let first = TRIGGER_NAMES.iter().find(|(_, v)| *v == 12007).unwrap().0;
        assert_eq!(first, b"GarrisonUpgrade\0");
    }

    #[test]
    fn every_name_is_a_header_enumerator_comment() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let text = String::from_utf8_lossy(&std::fs::read(root.join("unit_ids.rs")).expect("unit_ids.rs")).into_owned();
        for (name, id) in ACTION_NAMES.iter().chain(TRIGGER_NAMES.iter()) {
            let n = std::str::from_utf8(&name[..name.len() - 1]).unwrap();
            assert!(text.contains(&format!("Register(\"{n}\", {id})")), "{n} {id}");
        }
    }

    #[test]
    fn strip_and_tokens() {
        let t = strip(b"// head\n\tA\r\n{\n  anyof(X,  Y) true(B) // c\n}\n");
        assert_eq!(t, b"A { anyof(X, Y,) true(B) } ");
        let mut c = 0;
        assert_eq!(token(b" ", b"#include(\"a b.tai\") X", &mut c).unwrap(), b"#include(\"a b.tai\")");
        assert_eq!(token(b" ", b"#include(\"a b.tai\") X", &mut c).unwrap(), b"X");
        assert_eq!(token(b" ", b"#include(\"a b.tai\") X", &mut c), None);
        assert_eq!(cut(b"true(Idle)", 5, 4), b"Idle");
        // a token that does not start with the keyword: the cut runs to the token's end
        assert_eq!(cut(b"xtrue(Idle)", 6, 5), b"Idle)");
    }

    #[test]
    fn a_script_with_includes_lists_replacements_and_removals() {
        let mut files = Files(vec![
            (
                "main",
                "#include(\"base.tai\")\nIdle\n{\n  allof(BuildingDestroyed,AlwaysTrue) true(MoveToRepairSite)\n  \
                 AlwaysTrue false(RepairBuilding)\n}\nRepairBuilding\n{\n  BuildingDestroyed remove()\n  \
                 BuildingRepaired\n}\n",
            ),
            ("base", "RepairBuilding\n{\n  BuildingDestroyed true(Idle)\n  BuildingRepaired true(Idle) \n}\n"),
        ]);
        let mut s = Script::default();
        load(b"main", &mut s, &mut files);
        link(&mut s);
        assert_eq!(s.actions.keys().copied().collect::<Vec<_>>(), [4002, 5000, 8017]);
        let idle = triggers(&s, 5000);
        assert_eq!(idle.len(), 2);
        assert!(idle[0].all_of && !idle[0].any_of);
        assert_eq!(idle[0].conditions, [2001, i64::from(trigger_id(b"AlwaysTrue"))]);
        assert_eq!((idle[0].true_id, script_action_kind(&s, idle[0].true_action)), (8017, 8017));
        assert_eq!((idle[1].false_id, script_action_kind(&s, idle[1].false_action)), (4002, 4002));
        // the include's BuildingDestroyed trigger: "remove()" is skipped, so the next trigger closes it with no
        // actions and removes it; BuildingRepaired with no actions removes the include's too
        let repair = triggers(&s, 4002);
        assert!(repair.is_empty(), "{repair:?}");
        // the made action (MoveToRepairSite) has no triggers
        assert!(triggers(&s, 8017).is_empty());
        free(s);
    }

    #[test]
    fn a_single_event_trigger_replaces_the_one_before() {
        let one = |c: i64, t: i32| Trigger { conditions: vec![c], any_of: true, true_id: t, ..Default::default() };
        let mut v =
            vec![one(1, 10), Trigger { conditions: vec![1, 2], any_of: true, ..Default::default() }, one(1, 11)];
        add_trigger(&mut v, one(1, 12));
        assert_eq!(v.iter().map(|t| t.true_id).collect::<Vec<_>>(), [12, 0, 12]);
        add_trigger(&mut v, one(1, 0));
        assert_eq!(v.len(), 1);
        add_trigger(&mut v, one(3, 0));
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn departure_is_resolved_only_by_the_session_that_linked_the_action() {
        let name = b"linked departure";
        let mut files = Files(vec![("linked departure", "Idle\n{\n AlwaysTrue true(SendParatrooperPlaneOffMap)\n}\n")]);
        let script = get_script(name, &mut files);
        let idle = find_action(script, ACTION_IDLE);
        let depart = find_action(script, 1023);
        crate::world::game_hooks::with_world(|world| {
            assert_ne!(action_kind_in(&world.scripts, idle), Some(DEPARTURE));
            assert_eq!(action_kind_in(&world.scripts, 0), None);
            assert_eq!(action_triggers(world, idle).unwrap()[0].true_action, depart);
            assert_eq!(action_kind_in(&world.scripts, depart), Some(DEPARTURE));
            assert_eq!(action_kind_in(&Scripts::default(), depart), None);
        });
    }

    #[test]
    fn publishing_after_a_recursive_load_keeps_the_original_indexes() {
        let mut scripts = Scripts::default();
        let name = b"recursive script";
        let first = prepare_script(name, &mut Files(vec![]));
        let second = prepare_script(name, &mut Files(vec![("recursive script", "GetNextPatrolPoint\n{\n}\n")]));
        let discarded: Vec<u64> = second.actions.values().map(|a| action_addr(a)).collect();
        let registered = std::ptr::from_ref(scripts.get_or_publish(name, Some(first)).unwrap());
        assert_eq!(std::ptr::from_ref(scripts.get_or_publish(name, Some(second)).unwrap()), registered);
        let idle = find_action_in(&scripts, registered as u64, ACTION_IDLE);
        assert_eq!(action_kind_in(&scripts, idle), Some(ACTION_IDLE as u32));
        assert!(discarded.into_iter().all(|action| action_kind_in(&scripts, action).is_none()));
    }

    #[test]
    fn class_script_is_resolved_only_in_the_supplied_world() {
        use crate::world::unit_class_fields::AiScriptHandle;
        let mut owner = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        assert_eq!(class_action(&owner, &class, ACTION_IDLE), 0);
        let name = b"world-owned action";
        let script = owner.scripts.get_or_publish(name, Some(prepare_script(name, &mut Files(vec![])))).unwrap();
        class.links.mAIScript = AiScriptHandle::from_raw(std::ptr::from_ref(script) as usize);
        let idle = action_addr(&script.actions[&ACTION_IDLE]);
        assert_eq!(class_action(&owner, &class, ACTION_IDLE), idle);
        assert_eq!(class_action(&crate::World::new(), &class, ACTION_IDLE), 0);
    }

    #[test]
    fn release_drops_both_script_indexes() {
        let mut scripts = Scripts::default();
        let name = b"worker".to_vec();
        let mut script = Box::new(Script::default());
        ensure_action(&mut script, ACTION_IDLE);
        let handle = std::ptr::from_ref(script.as_ref()) as u64;
        let action = action_addr(&script.actions[&ACTION_IDLE]);
        scripts
            .by_action
            .insert(action, Registered { script: name.clone(), id: ACTION_IDLE, triggers: Arc::default() });
        scripts.by_name.insert(name, script);
        assert_eq!(find_action_in(&scripts, handle, ACTION_IDLE), action);
        delete_all(&mut scripts);
        assert_eq!(find_action_in(&scripts, handle, ACTION_IDLE), 0);
        assert_eq!(action_kind_in(&scripts, action), None);
    }

    #[test]
    fn the_cache_the_idle_action_and_the_lookup() {
        let mut files = Files(vec![("cached test script", "Idle\n{\n  AlwaysTrue true(Idle)\n}\n")]);
        let h = get_script(b"cached test script", &mut files);
        assert_eq!(get_script(b"cached test script", &mut Files(vec![])), h);
        let idle = find_action(h, 5000);
        crate::world::game_hooks::with_world(|world| {
            assert_eq!(registered_command(world, crate::ids::ActionHandle::from_u64(idle)), Some(5000));
            assert_eq!(registered_command(world, None), None);
            assert_eq!(registered_command(world, crate::ids::ActionHandle::from_u64(1)), None);
            assert_eq!(command_kind(world, crate::ids::ActionHandle::from_u64(idle)), 5000);
            assert_eq!(command_kind(world, None), 0);
            let triggers = action_triggers(world, idle).unwrap();
            assert_eq!(triggers.len(), 1);
            let first = &triggers[0];
            assert_eq!((first.true_action, first.any_of, first.conditions.len()), (idle, true, 1));
            assert!(action_triggers(world, 1).is_none());
        });
        assert_eq!(find_action(h, 1), 0);
        // a missing file: only the idle action
        let empty = get_script(b"no such script", &mut Files(vec![]));
        assert_ne!(find_action(empty, 5000), 0);
    }
}

#[cfg(test)]
mod file_tests {
    use super::*;

    #[derive(Default)]
    struct File {
        found: bool,
        opens: bool,
        log: Vec<&'static str>,
    }
    impl ScriptFile for File {
        fn find(&mut self, path: &[u8]) -> bool {
            assert_eq!(path, br"Unit AI Scripts\Citizen.tai");
            self.log.push("find");
            self.found
        }
        fn open(&mut self) -> bool {
            self.log.push("open");
            self.opens
        }
        fn length(&self) -> u32 {
            4
        }
        fn read_bytes(&mut self, bytes: &mut [u8]) {
            self.log.push("read");
            bytes.copy_from_slice(b"abcd");
        }
        fn close(&mut self) {
            self.log.push("close");
        }
    }

    #[test]
    fn a_found_file_is_read_whole_then_closed() {
        let mut file = File { found: true, opens: true, ..File::default() };
        assert_eq!(read_script(&mut file, b"Citizen").as_deref(), Some(&b"abcd"[..]));
        assert_eq!(file.log, ["find", "open", "read", "close"]);
    }

    #[test]
    fn a_file_that_does_not_open_is_none_but_still_closed() {
        let mut file = File { found: true, ..File::default() };
        assert_eq!(read_script(&mut file, b"Citizen"), None);
        assert_eq!(file.log, ["find", "open", "close"]);
        let mut file = File::default();
        assert_eq!(read_script(&mut file, b"Citizen"), None);
        assert_eq!(file.log, ["find", "close"]);
    }
}
