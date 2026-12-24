//! Campaign fields and files over the UI host.
use crate::menu::campaign_model::*;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText};

pub(crate) struct CampaignFiles<C>(pub C);
impl<C: Cpp> CampaignFiles<C> {
    /// A call's answer and the text it gives with it.
    fn with_text<R>(&mut self, call: impl FnOnce(&mut C, EeScreensShimOut) -> R) -> (R, Vec<u8>) {
        let mut text = vec![];
        (call(&mut self.0, EeScreensShimOut::of(&mut text)), text)
    }
}
impl<C: Cpp> CampaignModelHost for CampaignFiles<C> {
    fn string(&mut self, id: u32) -> (i32, Vec<u8>) {
        self.with_text(|c, out| c.cem_string(id, out))
    }
    fn field(&mut self, field: Field) -> Vec<u8> {
        let c = &mut self.0;
        let mut out = vec![];
        match field {
            Field::Name => c.cem_name(EeScreensShimOut::of(&mut out)),
            Field::Author => c.cem_author(EeScreensShimOut::of(&mut out)),
            Field::Email => c.cem_email(EeScreensShimOut::of(&mut out)),
            Field::Background => c.cem_background(EeScreensShimOut::of(&mut out)),
            Field::Civilization => c.cem_civilization(EeScreensShimOut::of(&mut out)),
            Field::Description => c.cem_description(EeScreensShimOut::of(&mut out)),
            Field::Password => c.cem_password(EeScreensShimOut::of(&mut out)),
        }
        out
    }
    fn set_field(&mut self, field: Field, text: &[u8]) {
        let c = &mut self.0;
        let t = EeScreensShimText::of(text);
        match field {
            Field::Name => c.cem_set_name(t),
            Field::Author => c.cem_set_author(t),
            Field::Email => c.cem_set_email(t),
            Field::Background => c.cem_set_background(t),
            Field::Civilization => c.cem_set_civilization(t),
            Field::Description => c.cem_set_description(t),
            Field::Password => c.cem_set_password(t),
        }
    }
    fn scenarios(&mut self) -> Vec<Vec<u8>> {
        (0..self.0.cem_scenario_count())
            .map(|i| {
                let mut name = vec![];
                self.0.cem_scenario(i, EeScreensShimOut::of(&mut name));
                name
            })
            .collect()
    }
    fn set_scenarios(&mut self, lines: &[Vec<u8>]) {
        self.0.cem_set_scenarios(lines);
    }
    fn load(&mut self, name: &[u8], sim_world: &mut ee_sim::World) -> (bool, Vec<u8>) {
        let mut file = b"Campaigns\\".to_vec();
        file.extend_from_slice(name);
        self.with_text(|c, why| c.cem_load(EeScreensShimText::of(&file), why, sim_world) != 0)
    }
    fn save(&mut self, sim_world: &mut ee_sim::World) -> (bool, Vec<u8>) {
        self.with_text(|c, why| c.cem_save(why, sim_world) != 0)
    }
    fn list(&mut self, sim_world: &mut ee_sim::World) -> (bool, Vec<u8>, Vec<Vec<u8>>) {
        let mut lines = vec![];
        let (ok, why) = self.with_text(|c, why| c.cem_list(&mut lines, why, sim_world) != 0);
        (ok, why, lines)
    }
    fn delete(&mut self, name: &[u8]) -> bool {
        self.0.cem_delete(EeScreensShimText::of(name))
    }
    fn reset_begin(&mut self) {
        self.0.cem_set_directory();
    }
    fn files(&mut self, directory: Directory) -> Vec<Vec<u8>> {
        self.0.files_in(directory)
    }
    fn extension(&mut self, directory: Directory) -> Vec<u8> {
        let mut out = vec![];
        match directory {
            Directory::Campaigns => self.0.cem_campaign_extension(EeScreensShimOut::of(&mut out)),
            Directory::Scenarios => self.0.cem_scenario_extension(EeScreensShimOut::of(&mut out)),
        }
        out
    }
    fn built_in(&mut self, name: &[u8], sim_world: &mut ee_sim::World) -> bool {
        self.0.cem_built_in(EeScreensShimText::of(name), sim_world) != 0
    }

    /// Show at most one checksum warning during a reset.
    fn check(&mut self, quiet: bool, name: &[u8]) -> bool {
        let c = &mut self.0;
        let t = EeScreensShimText::of(name);
        let Ok(sum) = c.cem_archived_sum(t) else { return false };
        let differs = !quiet && u64::from(sum) != c.cem_file_checksum(t);
        if differs {
            let mut name = Vec::new();
            c.cem_name(EeScreensShimOut::of(&mut name));
            c.cem_differs_show(t, EeScreensShimText::of(&name));
        }
        differs
    }
}
#[cfg(test)]
#[path = "campaign_model_calls_tests.rs"]
mod tests;
