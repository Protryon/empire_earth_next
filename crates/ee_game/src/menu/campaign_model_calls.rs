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
        self.0.cem_scenarios_clear();
        for name in lines {
            self.0.cem_scenarios_add(EeScreensShimText::of(name));
        }
        self.0.cem_set_scenarios();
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
        self.0.cem_lines_clear();
        self.0.cem_kept_clear();
        let ok = self.0.cem_list(sim_world) != 0;
        let error = self.kept();
        let lines = (0..self.0.cem_line_count())
            .map(|i| {
                let mut line = vec![];
                self.0.cem_line(i, EeScreensShimOut::of(&mut line));
                line
            })
            .collect();
        (ok, error, lines)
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
        c.cem_spec_clear();
        c.cem_file_clear();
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
        c.cem_spec_delete();
        c.cem_file_delete();
    }

    /// Show at most one checksum warning during a reset.
    fn check(&mut self, quiet: bool, name: &[u8]) -> bool {
        let c = &mut self.0;
        let t = EeScreensShimText::of(name);
        let mut warned = false;
        if c.cem_find_campaign() != 0 {
            return false;
        }
        let archive = c.cem_archive_new();
        if c.cem_archive_open(archive).is_ok() && c.cem_archive_find(archive, t).is_ok() {
            if c.cem_file_open().is_ok() {
                if let Ok(length) = c.cem_file_length() {
                    let mut sum: u32 = 0;
                    for _ in 0..length {
                        c.cem_file_read();
                        sum = sum.wrapping_add(c.cem_file_byte());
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
            c.cem_file_close();
            c.cem_file_delete();
            c.cem_file_clear();
        }
        c.cem_archive_close(archive);
        c.cem_archive_delete(archive);
        warned
    }
}
#[cfg(test)]
#[path = "campaign_model_calls_tests.rs"]
mod tests;
