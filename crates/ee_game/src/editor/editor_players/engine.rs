//! Scenario player AI engines. The saved index includes Classic and Random ahead of manifest entries.

use crate::cp_engine::EngineMenu;
use ee_base::string_ids;
use ee_sim::ai::seat::ComputerEngine;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct EngineChoice {
    pub shown: bool,
    pub count: u32,
    pub highlight: Option<ComputerEngine>,
    choice: ComputerEngine,
}

impl EngineChoice {
    pub(crate) fn row(id: u32) -> Option<usize> {
        let offset = id.checked_sub(431)?;
        (offset < 16 * 24 && offset.is_multiple_of(24)).then_some(1 + (offset / 24) as usize)
    }

    pub(super) fn load(&mut self, choice: ComputerEngine, count: u32) {
        self.count = count;
        self.choice = choice;
        // The old combo had no list highlight on its initial Classic selection.
        self.highlight = (choice != ComputerEngine::Classic && choice.number() < count).then_some(choice);
    }

    pub(crate) fn select(&mut self, choice: ComputerEngine) {
        if choice.number() < self.count && self.choice != choice {
            self.choice = choice;
            self.highlight = Some(choice);
        }
    }

    pub(super) fn to_save(self) -> Option<ComputerEngine> {
        (self.choice.number() < self.count).then_some(self.choice)
    }

    pub(crate) fn select_line(&mut self, line: usize, menu: &EngineMenu) {
        if let Some(&choice) = menu.choices.get(line) {
            self.select(choice);
        }
    }

    pub(crate) fn index(self, menu: &EngineMenu) -> usize {
        if self.count == 0 {
            return 0;
        }
        menu.index(self.choice).unwrap_or(menu.choices.len())
    }

    pub(crate) fn labels(
        self,
        menu: &EngineMenu,
        mut string: impl FnMut(u32) -> String,
        mut ai_name: impl FnMut(ComputerEngine) -> Option<Vec<u8>>,
    ) -> Vec<String> {
        if self.count == 0 {
            return Vec::new();
        }
        let mut labels: Vec<_> = menu
            .choices
            .iter()
            .map(|&choice| {
                let (text, unnamed) = match choice {
                    ComputerEngine::Classic => (string(string_ids::IDS_AI_CLASSIC), "Classic".into()),
                    ComputerEngine::Random => (string(string_ids::IDS_AI_RANDOM), "Random".into()),
                    ComputerEngine::Listed(_) => (
                        String::from_utf8_lossy(&ai_name(choice).unwrap_or_default()).into_owned(),
                        format!("AI #{}", choice.number()),
                    ),
                };
                if text.is_empty() {
                    unnamed
                } else {
                    text
                }
            })
            .collect();
        if menu.index(self.choice).is_none() {
            // Opening a scenario with a different manifest must not silently change an AI.
            labels.push(format!("AI #{} (unavailable)", self.choice.number()));
        }
        labels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ComputerEngine::{Classic, Listed, Random};

    #[test]
    fn localized_and_manifest_choices_retain_their_saved_indices() {
        use ee_sim::ai::manifest::Entry;
        let menu = EngineMenu::new(&[
            Entry { hidden: true, ..Entry::default() },
            Entry::default(),
            Entry { classic: true, ..Entry::default() },
        ]);
        let mut engine = EngineChoice::default();
        engine.load(Listed(1), 5);
        let labels = engine.labels(
            &menu,
            |id| if id == string_ids::IDS_AI_CLASSIC { "Klassisch".into() } else { "Zufall".into() },
            |choice| (choice == Listed(1)).then(|| b"Age of AI".to_vec()),
        );
        assert_eq!(labels, ["Klassisch", "Zufall", "Age of AI"]);
        assert_eq!(labels[engine.index(&menu)], "Age of AI");
        engine.select_line(1, &menu);
        assert_eq!(engine.to_save(), Some(Random));
        engine.select_line(3, &menu);
        assert_eq!(engine.to_save(), Some(Random));
        engine.select_line(2, &menu);
        assert_eq!(engine.to_save(), Some(Listed(1)));
        engine.load(Listed(2), 5);
        assert_eq!(labels[engine.index(&menu)], "Klassisch");
        assert_eq!(engine.to_save(), Some(Listed(2)), "opening a scenario preserves its old Classic alias");
        engine.load(Listed(0), 5);
        let legacy = engine.labels(&menu, |_| String::new(), |_| None);
        assert_eq!(legacy[engine.index(&menu)], "AI #2 (unavailable)");
        engine.select_line(3, &menu);
        assert_eq!(engine.to_save(), Some(Listed(0)));
        engine.select_line(2, &menu);
        assert_eq!(engine.to_save(), Some(Listed(1)));
        assert_eq!(EngineChoice::row(431), Some(1));
        assert_eq!(EngineChoice::row(431 + 15 * 24), Some(16));
        assert_eq!(EngineChoice::row(431 + 16 * 24), None);
        assert_eq!(EngineChoice::row(432), None);
    }

    #[test]
    fn missing_manifest_entry_is_preserved_until_a_valid_replacement_is_picked() {
        let menu = EngineMenu::new(&[]);
        let mut engine = EngineChoice::default();
        engine.load(Listed(3), 2);
        let labels = engine.labels(&menu, |_| String::new(), |_| None);
        assert_eq!(labels[engine.index(&menu)], "AI #5 (unavailable)");
        engine.select_line(2, &menu);
        assert_eq!(engine.to_save(), None);
        engine.select_line(0, &menu);
        assert_eq!(engine.to_save(), Some(Classic));
    }
}
