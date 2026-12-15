//! Configuration supplied before the first AI operation. A standalone world
//! defaults to the manifest and rules, independent of the process environment.

use super::Session;

#[derive(Debug, Default)]
pub struct Inputs {
    pub scripts_dir: Option<String>,
    pub scripts: Vec<String>,
    pub test_spawn: bool,
    pub save_check: bool,
    pub trace: bool,
    pub binding_trace: Option<String>,
    pub personalities: Option<String>,
    pub demand: Option<String>,
    pub cheats: Option<String>,
    pub experiments: Option<String>,
}

impl Session {
    /// Configure before publishing the session to players or starting any game threads.
    pub fn configure(&self, inputs: Inputs) {
        self.inputs.set(inputs).expect("AI inputs already in use");
    }

    pub(super) fn inputs(&self) -> &Inputs {
        self.inputs.get_or_init(Inputs::default)
    }
}

impl Inputs {
    /// Seat zero follows seat one. Empty entries fall back to the manifest.
    pub(super) fn script_override(&self, id: u32) -> Vec<u8> {
        super::switches::pick(&self.scripts, u64::from(id)).map_or_else(Vec::new, |script| script.as_bytes().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_keep_distinct_scripts_and_permissions_across_clear() {
        let mut first = crate::World::new();
        let second = crate::World::new();
        first.ai_session().configure(Inputs {
            scripts: vec!["foo".into(), String::new(), "bar".into()],
            test_spawn: true,
            save_check: true,
            ..Inputs::default()
        });
        first.clear();
        let configured = first.ai_session().inputs();
        assert_eq!(configured.script_override(0), b"foo");
        assert_eq!(configured.script_override(1), b"foo");
        assert!(configured.script_override(2).is_empty());
        assert_eq!(configured.script_override(3), b"bar");
        assert_eq!(configured.script_override(4), b"foo");
        assert!(configured.test_spawn && configured.save_check);
        let other = second.ai_session().inputs();
        assert!(other.script_override(1).is_empty());
        assert!(!other.test_spawn && !other.save_check);
    }
}
