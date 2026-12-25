//! Configuration supplied before the first AI operation. A standalone world
//! defaults to the manifest and rules, independent of the process environment.

use super::Session;
use crate::ids::PlayerId;
use std::collections::BTreeMap;

/// Immutable once supplied to a session. Names are the loader's game paths
/// (`ai\lib\example.lua`). Keep exact spellings when a host supports files
/// differing only in case. Otherwise break ties by the byte order of names.
#[derive(Debug, Default)]
pub struct LuaModules {
    files: BTreeMap<String, BTreeMap<String, Option<Vec<u8>>>>,
    /// The AI ids whose scripts may not ask a language model.
    offline: Vec<Vec<u8>>,
}

impl LuaModules {
    /// An opened file whose contents could not be read shadows the same
    /// path in a lower-priority archive, just as a failed module load does.
    pub fn insert(&mut self, path: String, contents: Option<Vec<u8>>) {
        self.files.entry(path.to_ascii_lowercase()).or_default().insert(path, contents);
    }
    pub fn overlay(&mut self, higher: Self) {
        self.files.extend(higher.files);
        self.offline.extend(higher.offline);
    }
    /// `ai.llm` is off for this AI: it sends the script's own text to any address the script names. The scripts of a
    /// mod come from elsewhere, and a game of theirs should not reach the network.
    pub fn keep_offline(&mut self, ai: Vec<u8>) {
        self.offline.push(ai);
    }
    pub fn get(&self, path: &str) -> Option<&[u8]> {
        let versions = self.files.get(&path.to_ascii_lowercase())?;
        versions.get(path).or_else(|| versions.values().next())?.as_deref()
    }
}

#[derive(Debug, Default)]
pub struct Inputs {
    pub scripts: Vec<String>,
    /// The driver can consume LLM outputs and supply their completions before AI turns.
    /// Standalone drivers leave this off unless they supply live or recorded answers.
    pub llm_available: bool,
    pub test_spawn: bool,
    pub save_check: bool,
    /// TEST ONLY (EE_AI_RELOAD=1): every turn runs in a new script host restored from the memory a save would hold, so
    /// a script that keeps state anywhere else plays another game than without this.
    pub reload: bool,
    pub trace: bool,
    pub path_trace: bool,
    pub binding_trace: Option<String>,
    pub personalities: Option<String>,
    pub demand: Option<String>,
    pub cheats: Option<String>,
    pub experiments: Option<String>,
}

impl crate::World {
    /// Map seed supplied to the AI, including games restored from disk.
    pub fn ai_game_seed(&self) -> u32 {
        self.ai_game_seed
    }

    /// Install the map seed at match setup, including saved games and editor
    /// tests. A restored Lua VM loads its modules before restoring memory.
    pub fn set_ai_seed(&mut self, seed: u32) {
        self.ai_game_seed = seed;
    }
}

impl Session {
    /// Configure before publishing the session to players or starting any game threads.
    pub fn configure(&self, inputs: Inputs) {
        self.inputs.set(inputs).expect("AI inputs already in use");
    }

    /// The game resolves its data root after reading the other AI settings.
    /// Install all module inputs before opening any interpreter.
    pub fn configure_modules(&self, modules: LuaModules) {
        assert!(self.modules.set(modules).is_ok(), "AI modules already in use");
    }

    pub(super) fn module(&self, path: &str) -> Option<Vec<u8>> {
        Some(self.modules.get()?.get(path)?.to_vec())
    }

    pub(super) fn is_offline(&self, ai: &[u8]) -> bool {
        self.modules.get().is_some_and(|modules| modules.offline.iter().any(|id| id == ai))
    }

    pub(super) fn inputs(&self) -> &Inputs {
        self.inputs.get_or_init(Inputs::default)
    }
}

impl Inputs {
    /// Nature follows player 1. Empty entries fall back to the manifest.
    pub(super) fn script_override(&self, id: PlayerId) -> Vec<u8> {
        super::switches::pick(&self.scripts, id).map_or_else(Vec::new, |script| script.as_bytes().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_resolve_exact_names_then_stable_case_order_and_overlay_first() {
        let mut base = LuaModules::default();
        base.insert(r"ai\lib\sample.lua".into(), Some(b"lower".to_vec()));
        base.insert(r"ai\lib\Sample.lua".into(), Some(b"mixed".to_vec()));
        assert_eq!(base.get(r"ai\lib\sample.lua"), Some(&b"lower"[..]));
        assert_eq!(base.get(r"ai\lib\SAMPLE.lua"), Some(&b"mixed"[..]));
        let mut higher = LuaModules::default();
        higher.insert(r"ai\Lib\sample.lua".into(), Some(b"override".to_vec()));
        base.overlay(higher);
        assert_eq!(base.get(r"ai\lib\sample.lua"), Some(&b"override"[..]));
        assert_eq!(base.get(r"ai\missing.lua"), None);
        let mut broken = LuaModules::default();
        broken.insert(r"ai\lib\sample.lua".into(), None);
        base.overlay(broken);
        assert_eq!(base.get(r"ai\lib\sample.lua"), None);
    }

    #[test]
    fn worlds_keep_distinct_scripts_and_permissions_across_clear() {
        let seat = |number| PlayerId::new(number).unwrap();
        let mut first = crate::World::new();
        let second = crate::World::new();
        first.ai_session().configure(Inputs {
            scripts: vec!["foo".into(), String::new(), "bar".into()],
            test_spawn: true,
            save_check: true,
            ..Inputs::default()
        });
        let mut modules = LuaModules::default();
        modules.insert(r"ai\foo.lua".into(), Some(b"return {}".to_vec()));
        first.ai_session().configure_modules(modules);
        first.clear();
        assert_eq!(first.ai_session().module(r"ai\foo.lua"), Some(b"return {}".to_vec()));
        assert_eq!(second.ai_session().module(r"ai\foo.lua"), None);
        let configured = first.ai_session().inputs();
        assert_eq!(configured.script_override(seat(0)), b"foo");
        assert_eq!(configured.script_override(seat(1)), b"foo");
        assert!(configured.script_override(seat(2)).is_empty());
        assert_eq!(configured.script_override(seat(3)), b"bar");
        assert_eq!(configured.script_override(seat(4)), b"foo");
        assert!(configured.test_spawn && configured.save_check);
        let other = second.ai_session().inputs();
        assert!(other.script_override(seat(1)).is_empty());
        assert!(!other.test_spawn && !other.save_check);
    }
}
