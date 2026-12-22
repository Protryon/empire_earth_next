//! Campaign fields and files over the UI host.
use crate::menu::campaign_model::*;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimOut, EeScreensShimText};

pub(crate) struct CampaignFiles<C>(pub C);
impl<C: Cpp> CampaignFiles<C> {
    fn kept(&mut self) -> Vec<u8> {
        let mut out = vec![];
        self.0.cem_kept(EeScreensShimOut::of(&mut out));
        out
    }
}
impl<C: Cpp> CampaignModelHost for CampaignFiles<C> {
    fn string(&mut self, id: u32) -> (i32, Vec<u8>) {
        self.0.cem_kept_clear();
        (self.0.cem_string(id) as i32, self.kept())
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
        self.0.cem_kept_clear();
        (self.0.cem_load(EeScreensShimText::of(&file), sim_world) != 0, self.kept())
    }
    fn save(&mut self, sim_world: &mut ee_sim::World) -> (bool, Vec<u8>) {
        self.0.cem_kept_clear();
        (self.0.cem_save(sim_world) != 0, self.kept())
    }
    fn list(&mut self, sim_world: &mut ee_sim::World) -> (bool, Vec<u8>, Vec<Vec<u8>>) {
        let mut lines = vec![];
        self.0.cem_kept_clear();
        let ok = self.0.cem_list(&mut lines, sim_world) != 0;
        (ok, self.kept(), lines)
    }
    fn delete(&mut self, name: &[u8]) -> bool {
        let c = &mut self.0;
        c.cem_delete_reset();
        c.cem_delete_volume();
        c.cem_delete_directory();
        c.cem_delete_file(EeScreensShimText::of(name));
        c.cem_delete()
    }
    fn reset_begin(&mut self) {
        let c = &mut self.0;
        c.cem_files_clear();
        c.cem_path_new(0);
        c.cem_path_new(1);
        c.cem_set_directory();
    }
    fn files(&mut self, directory: Directory) -> Vec<Vec<u8>> {
        let c = &mut self.0;
        c.cem_directory_volume();
        match directory {
            Directory::Campaigns => {
                c.cem_directory_campaigns();
                c.cem_path_add(0);
                c.cem_list_campaign_files();
            }
            Directory::Scenarios => {
                c.cem_directory_scenarios();
                c.cem_path_add(1);
                c.cem_list_scenario_files();
            }
        }
        (0..c.cem_file_count())
            .map(|i| {
                let mut file = vec![];
                c.cem_file_name(i, EeScreensShimOut::of(&mut file));
                file
            })
            .collect()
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
    fn reset_end(&mut self) {
        let c = &mut self.0;
        c.cem_path_dereference(0);
        c.cem_path_dereference(1);
    }

    /// Show at most one checksum warning during a reset.
    fn check(&mut self, quiet: bool, name: &[u8]) -> bool {
        let c = &mut self.0;
        let t = EeScreensShimText::of(name);
        let mut warned = false;
        let Ok(campaign) = c.cem_find_campaign() else { return false };
        let archive = c.cem_archive_new(campaign);
        let found = c.cem_archive_open(archive).and_then(|()| c.cem_archive_find(archive, t));
        if let Ok(file) = found {
            if c.cem_file_open(file).is_ok() {
                if let Ok(length) = c.cem_file_length(file) {
                    // a byte that cannot be read counts as the one before it
                    let (mut sum, mut byte) = (0u32, 0);
                    for _ in 0..length {
                        byte = c.cem_file_byte(file).unwrap_or(byte);
                        sum = sum.wrapping_add(byte);
                    }
                    if !quiet && sum as u64 != c.cem_file_checksum(t) {
                        c.cem_differs_format();
                        // the campaign's name, then the message printed (Rust's sprintf: str_direct.rs)
                        let mut name = Vec::new();
                        c.cem_name(EeScreensShimOut::of(&mut name));
                        c.cem_differs_print(t, EeScreensShimText::of(&name));
                        c.cem_differs_show();
                        warned = true;
                    }
                }
            }
            c.cem_file_close(file);
            c.spec_delete(file);
        }
        c.cem_archive_close(archive);
        c.cem_archive_delete(archive);
        c.spec_delete(campaign);
        warned
    }
}
#[cfg(test)]
#[path = "campaign_model_calls_tests.rs"]
mod tests;
