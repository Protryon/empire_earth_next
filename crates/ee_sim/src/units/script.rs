//! The unit AI scripts whole in Rust (RUST_PLAN R5b.4, the twentieth round): `Unit AI Scripts\<name>.tai` parsed into
//! actions (states) whose triggers name the next action, the action and trigger name tables, the scripts' cache
//! (`EEUnitAction.cpp` 0x22a509..0x22d95f: `EEGetScriptToken`, `EEStripScript`, `RegisterAll` for both tables,
//! `GetActionID`/`GetTriggerID` and the names, `EELoadScript`, `AddTrigger`, `Link`, `GetScript`, `DeleteScripts`).
//!
//! Scripts own their actions until teardown. Publishing a script gives each of its
//! actions a key that is never given again, and a unit's command is such a key. The
//! caller provides the archive-aware script source.
//!
//! The parser is the original's, byte for byte: the comment strip and blank folding, the quote-aware tokens, the
//! `anyof(`/`allof(` lists re-read with `", "` after rewinding the cursor, the `true(`/`false(` names cut as
//! `UString::Copy` cut them (start after the parenthesis, `length - 6` characters, ending at the token's end), the
//! includes' names (`#include("X.tai")`: from the 11th character, `length - 16` characters), a `remove()` token
//! ignored, a single-event trigger replacing (or, with no actions, removing) the action's trigger on that event. The
//! name tables keep the first registration of a name and of an id (`std::map::insert`): two triggers share 12007.

use crate::ids::AiScriptHandle;
use crate::ids::{ActionHandle, KeyIssuer};
use crate::unit_ids::EEUnitActionID;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::unit_ids::EEUnitTriggerID;
use crate::world::handle_map::HandleMap;

include!("script_names.rs");

/// The action id of a name (0 unknown): the first registration.
pub fn action_id(name: &[u8]) -> EEUnitActionID {
    lookup_id(&ACTION_NAMES, name).unwrap_or_default()
}

/// The trigger of a name (`kTriggerInvalid` for an unknown one, which nothing answers).
pub fn trigger_id(name: &[u8]) -> EEUnitTriggerID {
    lookup_id(&TRIGGER_NAMES, name).unwrap_or_default()
}

fn lookup_id<T: Copy>(table: &[(&[u8], T)], name: &[u8]) -> Option<T> {
    table.iter().find(|(n, _)| &n[..n.len() - 1] == name).map(|&(_, id)| id)
}

/// The NUL-terminated name of an action id ("" unknown).
pub fn action_name(id: EEUnitActionID) -> &'static [u8] {
    ACTION_NAMES.iter().find(|(_, v)| *v == id).map_or(b"\0", |(n, _)| n)
}

/// One trigger: its events (all of or any of them), the actions it names (resolved by the link).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trigger {
    pub conditions: Vec<EEUnitTriggerID>,
    pub any_of: bool,
    pub all_of: bool,
    pub true_id: EEUnitActionID,
    pub false_id: EEUnitActionID,
    pub true_action: Option<ActionHandle>,
    pub false_action: Option<ActionHandle>,
}

/// A script action and its triggers. The triggers never change once the script is linked, so an evaluation
/// shares them while its conditions run game code.
#[derive(Debug)]
pub struct Action {
    pub kind: EEUnitActionID,
    pub triggers: Arc<Vec<Trigger>>,
    /// Issued by the session that publishes the script.
    key: Option<ActionHandle>,
}

impl Action {
    pub fn new(kind: EEUnitActionID) -> Self {
        Self { kind, triggers: Arc::default(), key: None }
    }

    /// Append a trigger while the script is being made.
    pub fn push_trigger(&mut self, trigger: Trigger) {
        Arc::make_mut(&mut self.triggers).push(trigger);
    }

    /// `None` before a session publishes the script.
    fn handle(&self) -> Option<ActionHandle> {
        self.key
    }
}

fn new_action(kind: EEUnitActionID) -> Box<Action> {
    Box::new(Action::new(kind))
}

/// A script: its actions by id.
#[derive(Debug, Default)]
pub struct Script {
    pub actions: BTreeMap<EEUnitActionID, Box<Action>>,
}

#[derive(Debug)]
struct PublishedScript {
    key: AiScriptHandle,
    script: Box<Script>,
}

#[derive(Debug, Default)]
pub(crate) struct Scripts {
    by_name: BTreeMap<Vec<u8>, PublishedScript>,
    by_action: HandleMap<ActionHandle, Registered>,
    pub(crate) keys: KeyIssuer<AiScriptHandle>,
    pub(crate) action_keys: KeyIssuer<ActionHandle>,
}

/// What a command handle names: an action of a script.
#[derive(Debug)]
struct Registered {
    script: Vec<u8>,
    id: EEUnitActionID,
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
            if t.true_id == EEUnitActionID::kActionInvalid && t.false_id == EEUnitActionID::kActionInvalid {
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

fn ensure_action(script: &mut Script, id: EEUnitActionID) {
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
    let mut current_action = EEUnitActionID::kActionInvalid;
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
                    trigger.conditions.push(trigger_id(&t));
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
                    trigger.conditions.push(trigger_id(&t));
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

/// The first half of `EEUnitAction::Link`: an empty action made for each one a trigger names and the script lacks.
/// [`Script::bind`] resolves the triggers when the script is published.
pub fn link(script: &mut Script) {
    let mut needed = Vec::new();
    for act in script.actions.values() {
        for t in act.triggers.iter() {
            if t.true_id != EEUnitActionID::kActionInvalid {
                needed.push(t.true_id);
            }
            if t.false_id != EEUnitActionID::kActionInvalid {
                needed.push(t.false_id);
            }
        }
    }
    for id in needed {
        ensure_action(script, id);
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
    script.actions.entry(EEUnitActionID::kActionIdle).or_insert_with(|| new_action(EEUnitActionID::kActionIdle));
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
    /// Give every action its key and resolve every trigger's actions to them.
    fn bind(&mut self, keys: &mut KeyIssuer<ActionHandle>) {
        for act in self.actions.values_mut() {
            act.key = Some(keys.issue());
        }
        let handles: BTreeMap<EEUnitActionID, Option<ActionHandle>> =
            self.actions.iter().map(|(&id, a)| (id, a.handle())).collect();
        for act in self.actions.values_mut() {
            for t in Arc::make_mut(&mut act.triggers) {
                if t.true_id != EEUnitActionID::kActionInvalid {
                    t.true_action = handles[&t.true_id];
                }
                if t.false_id != EEUnitActionID::kActionInvalid {
                    t.false_action = handles[&t.false_id];
                }
            }
        }
    }

    /// Install a prepared script in this session. A repeated name keeps
    /// the existing commands and their keys, as during class loading.
    pub fn install(self: Box<Self>, world: &mut crate::World, name: &[u8]) -> AiScriptHandle {
        world.scripts.get_or_publish(name, Some(self)).expect("provided script").0
    }
}

impl Scripts {
    /// A cache miss lets the caller release the world for file access. A
    /// recursive load can register the name first, so keep its action index.
    pub(super) fn get_or_publish(
        &mut self,
        name: &[u8],
        loaded: Option<Box<Script>>,
    ) -> Option<(AiScriptHandle, &Script)> {
        let entry = match loaded {
            None => self.by_name.get(name)?,
            Some(mut script) => self.by_name.entry(name.to_vec()).or_insert_with(|| {
                script.bind(&mut self.action_keys);
                for (&id, act) in &script.actions {
                    let entry = Registered { script: name.to_vec(), id, triggers: act.triggers.clone() };
                    self.by_action.insert(act.key.expect("a bound action"), entry);
                }
                PublishedScript { key: self.keys.issue(), script }
            }),
        };
        Some((entry.key, &entry.script))
    }

    /// Publish a script of one action whose triggers name actions of other scripts, and return the action.
    #[cfg(test)]
    pub(super) fn publish_action(
        &mut self,
        name: &[u8],
        script: Script,
        triggers: Vec<Trigger>,
    ) -> Option<ActionHandle> {
        self.get_or_publish(name, Some(Box::new(script)));
        let action = self.by_name.get_mut(name).unwrap().script.actions.values_mut().next().unwrap();
        action.triggers = Arc::new(triggers);
        self.by_action.get_mut(action.handle().unwrap()).unwrap().triggers = action.triggers.clone();
        action.handle()
    }
}

#[cfg(test)]
pub(super) fn get_script(name: &[u8], source: &mut (impl ScriptSource + ?Sized)) -> AiScriptHandle {
    let publish =
        |loaded| crate::world::game_hooks::with_world_mut(|w| Some(w.scripts.get_or_publish(name, loaded)?.0));
    publish(None).unwrap_or_else(|| publish(Some(prepare_script(name, source))).unwrap())
}

/// Read the script of a class already resolved in this world.
pub fn class_action(world: &crate::World, class: &crate::world::UnitClass, id: EEUnitActionID) -> Option<ActionHandle> {
    find_action_in(&world.scripts, class.links.ai_script?, id)
}

/// Register a leaf command with the same world that will execute the test unit.
#[cfg(any(test, feature = "test-world"))]
pub fn fixture_command(world: &mut crate::World, kind: EEUnitActionID) -> ActionHandle {
    let mut script = Box::<Script>::default();
    script.actions.insert(kind, new_action(kind));
    let script = script.install(world, format!("fixture command {}", kind as u32).as_bytes());
    find_action_in(&world.scripts, script, kind).expect("installed fixture command")
}

#[cfg(test)]
pub(super) fn find_action(script: AiScriptHandle, id: EEUnitActionID) -> Option<ActionHandle> {
    crate::world::game_hooks::with_world(|w| find_action_in(&w.scripts, script, id))
}

fn find_action_in(scripts: &Scripts, script: AiScriptHandle, id: EEUnitActionID) -> Option<ActionHandle> {
    scripts.by_name.values().find(|s| s.key == script).and_then(|s| s.script.actions.get(&id)).and_then(|a| a.handle())
}

/// Bind a unit to the destination's linked script. Include the
/// instruction order and branch targets in the definition fingerprint.
/// Action keys are checked locally but never written to the archive.
pub(super) fn command_signature(
    world: &crate::World,
    class: &crate::world::UnitClass,
    kind: EEUnitActionID,
) -> Option<(ActionHandle, u64)> {
    let handle = class_action(world, class, kind)?;
    let Registered { script: name, id, .. } = world.scripts.by_action.get(handle)?;
    let script = &world.scripts.by_name.get(name)?.script;
    if name.is_empty() || *id != kind {
        return None;
    }
    let mut hash = crate::app::capture_record::Fnv::default();
    hash.u32(u32::try_from(name.len()).ok()?);
    hash.bytes(name);
    for (&id, action) in &script.actions {
        if action.kind != id || action.kind == EEUnitActionID::kActionSendParatrooperPlaneOffMap {
            return None;
        }
        hash.i32(id as i32);
        hash.u32(u32::try_from(action.triggers.len()).ok()?);
        for trigger in action.triggers.iter() {
            hash.u8(trigger.any_of.into());
            hash.u8(trigger.all_of.into());
            hash.u32(u32::try_from(trigger.conditions.len()).ok()?);
            for &condition in &trigger.conditions {
                hash.bytes(&(condition as i64).to_le_bytes());
            }
            for (target, link) in [(trigger.true_id, trigger.true_action), (trigger.false_id, trigger.false_action)] {
                let expected =
                    if target == EEUnitActionID::kActionInvalid { None } else { script.actions.get(&target)?.handle() };
                if expected != link {
                    return None;
                }
                hash.i32(target as i32);
            }
        }
    }
    Some((handle, hash.0))
}

/// Match a simple command against its class script. The archive can bind a
/// leaf action by script name and kind. Actions with linked triggers or a
/// departure instruction require a wider definition than this pair.
pub(super) fn leaf_command<'w>(
    world: &'w crate::World,
    class: &crate::world::UnitClass,
    kind: EEUnitActionID,
) -> Option<(&'w [u8], ActionHandle)> {
    let scripts = &world.scripts;
    let handle = class_action(world, class, kind)?;
    let Registered { script: name, id, .. } = scripts.by_action.get(handle)?;
    let action = scripts.by_name.get(name)?.script.actions.get(id)?;
    if action.kind != kind
        || !action.triggers.is_empty()
        || action.kind == EEUnitActionID::kActionSendParatrooperPlaneOffMap
    {
        return None;
    }
    Some((name, handle))
}

/// The kind (`kind`) of a registered action (`None` for no or an unknown one), using a borrowed [`Scripts`].
pub(crate) fn action_kind_in(scripts: &Scripts, action: Option<ActionHandle>) -> Option<EEUnitActionID> {
    scripts.by_action.get(action?).map(|a| a.id)
}

/// The registered action, distinguishing an unknown command from action zero.
pub fn registered_command(world: &crate::World, command: Option<ActionHandle>) -> Option<EEUnitActionID> {
    action_kind_in(&world.scripts, command)
}

/// Resolve an optional unit command while its owning world is already borrowed.
pub fn command_kind(world: &crate::World, command: Option<ActionHandle>) -> EEUnitActionID {
    registered_command(world, command).unwrap_or_default()
}

/// The triggers of a registered action. Evaluating their conditions can run arbitrary game code, so the caller
/// shares them instead of borrowing the world.
pub(super) fn action_triggers(world: &crate::World, action: Option<ActionHandle>) -> Option<Arc<Vec<Trigger>>> {
    world.scripts.by_action.get(action?).map(|a| a.triggers.clone())
}

/// Whether the command is an idle one whose script checks no condition.
pub(super) fn idles_without_checks(world: &crate::World, command: Option<ActionHandle>) -> bool {
    let action = command.and_then(|command| world.scripts.by_action.get(command));
    action.is_some_and(|a| a.id == EEUnitActionID::kActionIdle && a.triggers.is_empty())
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
        let branch = &script.actions[&EEUnitActionID::kActionIdle].triggers[0];
        assert_eq!(branch.true_id, action_id(b"MoveToRepairSite"));
        let mut published = Scripts::default();
        let script = published.get_or_publish(b"worker", Some(script)).unwrap().1;
        let branch = &script.actions[&EEUnitActionID::kActionIdle].triggers[0];
        assert!(branch.true_action.is_some());
        assert_eq!(branch.true_action, script.actions[&branch.true_id].handle());
        scripts.insert(b"loop", br#"#include("Loop.tai")"#.to_vec()).unwrap();
        assert!(scripts.prepare(b"loop").is_err());
    }

    struct Files(Vec<(&'static str, &'static str)>);

    impl ScriptSource for Files {
        fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
            self.0.iter().find(|(n, _)| n.as_bytes() == name).map(|(_, t)| t.as_bytes().to_vec())
        }
    }

    fn script_action_kind(script: &Script, action: Option<ActionHandle>) -> EEUnitActionID {
        script.actions.values().find(|a| a.handle() == action).map(|a| a.kind).unwrap_or_default()
    }

    fn triggers(script: &Script, id: EEUnitActionID) -> Vec<Trigger> {
        script.actions[&id].triggers.to_vec()
    }

    fn free(script: Script) {
        drop(script);
    }

    #[test]
    fn the_name_tables_keep_the_first_registration() {
        assert_eq!(action_id(b"Idle"), EEUnitActionID::kActionIdle);
        assert_eq!(action_id(b"MoveToRepairSite"), EEUnitActionID::kActionMoveToRepairSite);
        assert_eq!(action_id(b"NoSuchAction"), EEUnitActionID::kActionInvalid);
        assert_eq!(trigger_id(b"BuildingDestroyed"), EEUnitTriggerID::kTriggerBuildingDestroyed);
        assert_eq!(trigger_id(b"NoSuchTrigger"), EEUnitTriggerID::kTriggerInvalid);
        assert_eq!(action_name(EEUnitActionID::kActionIdle), b"Idle\0");
        assert_eq!(action_name(EEUnitActionID::kActionInvalid), b"Invalid\0");
        assert_eq!(EEUnitActionID::from_id(123_456), None);
        // two triggers share 12007: the first registered keeps the id's name
        assert_eq!(trigger_id(b"GarrisonUpgrade") as u32, 12007);
        assert_eq!(trigger_id(b"LoadableUnitLoaded") as u32, 12007);
        let first = TRIGGER_NAMES.iter().find(|(_, v)| *v == EEUnitTriggerID::kTriggerGarrisonUpgrade).unwrap().0;
        assert_eq!(first, b"GarrisonUpgrade\0");
    }

    #[test]
    fn every_name_is_a_header_enumerator_comment() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let text = String::from_utf8_lossy(&std::fs::read(root.join("unit_ids.rs")).expect("unit_ids.rs")).into_owned();
        let actions = ACTION_NAMES.iter().map(|&(name, id)| (name, id as u32));
        let triggers = TRIGGER_NAMES.iter().map(|&(name, id)| (name, id as u32));
        for (name, id) in actions.chain(triggers) {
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
        s.bind(&mut KeyIssuer::default());
        const REPAIR: EEUnitActionID = EEUnitActionID::kActionRepairBuilding;
        const MOVE: EEUnitActionID = EEUnitActionID::kActionMoveToRepairSite;
        assert_eq!(s.actions.keys().copied().collect::<Vec<_>>(), [REPAIR, EEUnitActionID::kActionIdle, MOVE]);
        let idle = triggers(&s, EEUnitActionID::kActionIdle);
        assert_eq!(idle.len(), 2);
        assert!(idle[0].all_of && !idle[0].any_of);
        assert_eq!(
            idle[0].conditions,
            [EEUnitTriggerID::kTriggerBuildingDestroyed, EEUnitTriggerID::kTriggerAlwaysTrue]
        );
        assert_eq!((idle[0].true_id, script_action_kind(&s, idle[0].true_action)), (MOVE, MOVE));
        assert_eq!((idle[1].false_id, script_action_kind(&s, idle[1].false_action)), (REPAIR, REPAIR));
        // the include's BuildingDestroyed trigger: "remove()" is skipped, so the next trigger closes it with no
        // actions and removes it; BuildingRepaired with no actions removes the include's too
        let repair = triggers(&s, REPAIR);
        assert!(repair.is_empty(), "{repair:?}");
        // the made action (MoveToRepairSite) has no triggers
        assert!(triggers(&s, MOVE).is_empty());
        free(s);
    }

    #[test]
    fn a_single_event_trigger_replaces_the_one_before() {
        use EEUnitActionID::{kActionFly as FLY, kActionIdle as IDLE, kActionInvalid as NONE, kActionLand as LAND};
        use EEUnitTriggerID::{kTriggerAlwaysTrue as A, kTriggerBuildingDestroyed as B, kTriggerBuildingRepaired as C};
        let one = |c: EEUnitTriggerID, t: EEUnitActionID| Trigger {
            conditions: vec![c],
            any_of: true,
            true_id: t,
            ..Default::default()
        };
        let mut v =
            vec![one(A, IDLE), Trigger { conditions: vec![A, B], any_of: true, ..Default::default() }, one(A, FLY)];
        add_trigger(&mut v, one(A, LAND));
        assert_eq!(v.iter().map(|t| t.true_id).collect::<Vec<_>>(), [LAND, NONE, LAND]);
        add_trigger(&mut v, one(A, NONE));
        assert_eq!(v.len(), 1);
        add_trigger(&mut v, one(C, NONE));
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn departure_is_resolved_only_by_the_session_that_linked_the_action() {
        let name = b"linked departure";
        let mut files = Files(vec![("linked departure", "Idle\n{\n AlwaysTrue true(SendParatrooperPlaneOffMap)\n}\n")]);
        let script = get_script(name, &mut files);
        let idle = find_action(script, EEUnitActionID::kActionIdle);
        let depart = find_action(script, EEUnitActionID::kActionSendParatrooperPlaneOffMap);
        crate::world::game_hooks::with_world(|world| {
            assert_ne!(action_kind_in(&world.scripts, idle), Some(EEUnitActionID::kActionSendParatrooperPlaneOffMap));
            assert_eq!(action_kind_in(&world.scripts, None), None);
            assert_eq!(action_triggers(world, idle).unwrap()[0].true_action, depart);
            assert_eq!(action_kind_in(&world.scripts, depart), Some(EEUnitActionID::kActionSendParatrooperPlaneOffMap));
            assert_eq!(action_kind_in(&Scripts::default(), depart), None);
        });
    }

    #[test]
    fn publishing_after_a_recursive_load_keeps_the_original_indexes() {
        let mut scripts = Scripts::default();
        let name = b"recursive script";
        let first = prepare_script(name, &mut Files(vec![]));
        let second = prepare_script(name, &mut Files(vec![("recursive script", "GetNextPatrolPoint\n{\n}\n")]));
        let registered = scripts.get_or_publish(name, Some(first)).unwrap().0;
        assert_eq!(scripts.get_or_publish(name, Some(second)).unwrap().0, registered);
        let idle = find_action_in(&scripts, registered, EEUnitActionID::kActionIdle);
        assert_eq!(action_kind_in(&scripts, idle), Some(EEUnitActionID::kActionIdle));
    }

    #[test]
    fn class_script_is_resolved_only_in_the_supplied_world() {
        let mut owner = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        assert_eq!(class_action(&owner, &class, EEUnitActionID::kActionIdle), None);
        let name = b"world-owned action";
        let (key, script) = owner.scripts.get_or_publish(name, Some(prepare_script(name, &mut Files(vec![])))).unwrap();
        class.links.ai_script = Some(key);
        let idle = script.actions[&EEUnitActionID::kActionIdle].handle();
        assert_eq!(class_action(&owner, &class, EEUnitActionID::kActionIdle), idle);
        assert_eq!(class_action(&crate::World::new(), &class, EEUnitActionID::kActionIdle), None);
    }

    #[test]
    fn release_drops_both_script_indexes() {
        let mut scripts = Scripts::default();
        let name = b"worker".to_vec();
        let mut script = Box::new(Script::default());
        ensure_action(&mut script, EEUnitActionID::kActionIdle);
        let (key, script) = scripts.get_or_publish(&name, Some(script)).unwrap();
        let handle = key;
        let action = script.actions[&EEUnitActionID::kActionIdle].handle();
        assert_eq!(find_action_in(&scripts, handle, EEUnitActionID::kActionIdle), action);
        delete_all(&mut scripts);
        assert_eq!(find_action_in(&scripts, handle, EEUnitActionID::kActionIdle), None);
        assert_eq!(action_kind_in(&scripts, action), None);
        // The same script published again gets new keys, so the old ones stay dead.
        let again = scripts.get_or_publish(&name, Some(prepare_script(&name, &mut Files(vec![])))).unwrap().0;
        assert_ne!(again, key);
        assert_eq!(action_kind_in(&scripts, action), None);
    }

    #[test]
    fn the_cache_the_idle_action_and_the_lookup() {
        let mut files = Files(vec![("cached test script", "Idle\n{\n  AlwaysTrue true(Idle)\n}\n")]);
        let h = get_script(b"cached test script", &mut files);
        assert_eq!(get_script(b"cached test script", &mut Files(vec![])), h);
        let idle = find_action(h, EEUnitActionID::kActionIdle);
        crate::world::game_hooks::with_world(|world| {
            assert_eq!(registered_command(world, idle), Some(EEUnitActionID::kActionIdle));
            assert_eq!(registered_command(world, None), None);
            assert_eq!(registered_command(world, Some(ActionHandle::fixture(1))), None);
            assert_eq!(command_kind(world, idle), EEUnitActionID::kActionIdle);
            assert_eq!(command_kind(world, None), EEUnitActionID::kActionInvalid);
            let triggers = action_triggers(world, idle).unwrap();
            assert_eq!(triggers.len(), 1);
            let first = &triggers[0];
            assert_eq!((first.true_action, first.any_of, first.conditions.len()), (idle, true, 1));
            assert!(action_triggers(world, Some(ActionHandle::fixture(1))).is_none());
        });
        assert_eq!(find_action(h, EEUnitActionID::kActionFly), None);
        // a missing file: only the idle action
        let empty = get_script(b"no such script", &mut Files(vec![]));
        assert!(find_action(empty, EEUnitActionID::kActionIdle).is_some());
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
