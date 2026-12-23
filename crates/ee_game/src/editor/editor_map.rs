//! Scenario editor map controls. The graphical editor and simulation share the draft, row layout,
//! and table IDs. Only creation and table discovery cross into the world.

mod draft;
mod rows;
pub(crate) use draft::MapDraft;
pub use rows::{MapChoice, MapEdit, MapLevel, MapRow};

use crate::editor::editor_form::SharedEditorModel;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MapAction {
    Blank { width: i32, height: i32, terrain: i32 },
    Random { size: i32, style: i32 },
}

pub(super) trait MapHost {
    fn create(&mut self, action: MapAction);
    fn draw_seed(&mut self) -> i32;
    fn set_seed(&mut self, seed: i32);
}

/// The map sizes the width and height combo boxes offer (0x4c4f40).
pub const MAP_SIZES: [i32; 25] = [
    15, 25, 50, 60, 70, 75, 80, 90, 100, 125, 130, 135, 140, 145, 150, 155, 160, 165, 175, 200, 225, 250, 300, 350, 400,
];

/// The map creation policy selected by the map tab's radio group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapMode {
    #[default]
    Blank,
    Random,
    Seeded,
}

impl MapMode {
    pub const ALL: [Self; 3] = [Self::Blank, Self::Random, Self::Seeded];
}

/// One blank-map elevation import. The base name is in the game's encoding, without an extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MapElevation {
    pub file: Vec<u8>,
    pub water_cutoff: i32,
    pub water_depth: i32,
    pub land_height: i32,
    pub land_cutoff: i32,
}

/// Table IDs for the rows of the map draft's terrain picker.
#[derive(Clone)]
pub struct MapTab {
    pub(super) model: SharedEditorModel,
    pub terrains: Vec<i32>,
}

impl MapTab {
    pub(super) fn from_tables(model: SharedEditorModel, rows: impl IntoIterator<Item = (i32, u32, bool)>) -> Self {
        let (terrains, names) =
            rows.into_iter().filter(|&(id, _, visible)| id >= 0 && visible).map(|(id, name, _)| (id, name)).unzip();
        model.edit().map_mut().terrain_names = names;
        Self { model, terrains }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_show_their_controls() {
        let shown = |draft: &MapDraft, mode| MapRow::all().filter(|row| row.visible(draft, mode)).collect::<Vec<_>>();
        let mut draft = MapDraft::default();
        draft.refresh_files(vec![b"ridge.dat".to_vec()]);
        // the three modes and Create Map always show
        for (mode, count) in [(MapMode::Random, 5), (MapMode::Blank, 8), (MapMode::Seeded, 5)] {
            let rows = shown(&draft, mode);
            assert_eq!(rows.len(), 4 + count, "{mode:?}");
            assert_eq!(rows.contains(&MapRow::Choice(MapChoice::ElevationFile)), mode == MapMode::Blank);
            assert_eq!(rows.contains(&MapRow::Edit(MapEdit::Seed)), mode == MapMode::Seeded);
            assert_eq!(rows.contains(&MapRow::DrawnSeed), mode == MapMode::Random);
        }
        // an elevation file brings its levels and takes the height away
        draft.pick(MapChoice::ElevationFile, 1);
        assert_eq!(shown(&draft, MapMode::Blank).len(), 4 + 8 - 2 + 8);
        assert_eq!(shown(&draft, MapMode::Random).len(), 4 + 5);
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Step {
        Create(MapAction),
        Draw,
        Seed(i32),
    }

    #[derive(Default)]
    struct Rec(Vec<Step>);

    impl MapHost for Rec {
        fn create(&mut self, action: MapAction) {
            self.0.push(Step::Create(action));
        }
        fn draw_seed(&mut self) -> i32 {
            self.0.push(Step::Draw);
            9876
        }
        fn set_seed(&mut self, seed: i32) {
            self.0.push(Step::Seed(seed));
        }
    }

    #[test]
    fn terrain_names_keep_picker_order_and_skip_hidden_and_invalid_rows() {
        let tab = MapTab::from_tables(
            SharedEditorModel::default(),
            [(11, 22, true), (21, 42, false), (-1, 33, true), (5, 8, true)],
        );
        assert_eq!(tab.terrains, [11, 5]);
        assert_eq!(tab.model.edit().map.terrain_names, [22, 8]);
    }

    #[test]
    fn mode_controls_match_the_scripted_editor() {
        let golden =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/sim_editor/expected.txt"))
                .unwrap();
        assert_eq!(MapRow::from_id(0), None);
        for (step, radio, mode) in
            [(1375, 0x6e, MapMode::Blank), (1377, 0x6f, MapMode::Random), (1379, 0x6d, MapMode::Seeded)]
        {
            assert_eq!(MapRow::from_id(radio), Some(MapRow::Mode(mode)));
            let start = format!("step {step} form 0 999 1");
            let rows = golden
                .lines()
                .skip_while(|line| *line != start)
                .skip(1)
                .take_while(|line| line.starts_with("  c"))
                .collect::<Vec<_>>();
            assert_eq!(rows.len(), MapRow::COUNT as usize);
            for (i, line) in rows.iter().enumerate() {
                let index = 12 + i as u32;
                let descriptor = MapRow::at(12, index).unwrap();
                assert!(line.contains(&format!(" id={:#x} ix={index} ", descriptor.id())));
                assert!(line.contains(&format!(" h={} ", descriptor.help_id())));
                assert_eq!(line.contains(" m=1 "), descriptor.visible(&MapDraft::default(), mode));
            }
            for shown in MapMode::ALL {
                let id = MapRow::Mode(shown).id();
                let row = rows.iter().find(|row| row.contains(&format!(" id={id:#x} "))).unwrap();
                assert_eq!(row.contains(" k=1 "), shown == mode);
            }
        }
    }

    #[test]
    fn random_map_publishes_seed_before_reentrant_submission() {
        struct Reentrant(SharedEditorModel);
        impl MapHost for Reentrant {
            fn draw_seed(&mut self) -> i32 {
                self.0.edit().map_mut().styles.push("Next".into());
                4242
            }

            fn set_seed(&mut self, _: i32) {
                panic!("a random request draws its own seed");
            }

            fn create(&mut self, action: MapAction) {
                assert_eq!(action, MapAction::Random { size: 0, style: 0 });
                let m = self.0.edit();
                assert_eq!(m.map.text(MapRow::DrawnSeed, &mut |_| unreachable!()), "4242");
                assert_eq!(m.map.styles, ["Next"]);
            }
        }

        let model = SharedEditorModel::default();
        model.edit().map_mode = MapMode::Random;
        let tab = MapTab::from_tables(model.clone(), []);
        tab.create_from_model(&mut Reentrant(model));
    }

    #[test]
    fn draft_creation_uses_only_world_actions_and_keeps_the_request_stable() {
        let mut h = Rec::default();
        let tab = MapTab::from_tables(SharedEditorModel::default(), [(100, 7, true), (101, 7, false), (102, 7, true)]);
        assert_eq!(tab.terrains, [100, 102]);

        {
            let mut model = tab.model.edit();
            let draft = model.map_mut();
            draft.refresh_files(vec![b"ridge.dat".to_vec()]);
            draft.styles = vec!["A".into(), "B".into()];
            draft.sizes = vec![11, 12, 13];
            for (id, row) in [
                (MapChoice::Width, 2),
                (MapChoice::Height, 3),
                (MapChoice::Terrain, 1),
                (MapChoice::ElevationFile, 1),
                (MapChoice::Style, 1),
                (MapChoice::Size, 2),
                (MapChoice::Width, usize::MAX),
            ] {
                draft.pick(id, row);
            }
            for (id, text) in [
                (MapEdit::Level(MapLevel::WaterCutoff), "20"),
                (MapEdit::Level(MapLevel::WaterDepth), "15"),
                (MapEdit::Level(MapLevel::LandHeight), "25"),
                (MapEdit::Level(MapLevel::LandCutoff), "40"),
                (MapEdit::Seed, "004321"),
            ] {
                draft.edit(id, text.into());
            }
        }
        tab.create_from_model(&mut h);
        assert_eq!(h.0, [Step::Create(MapAction::Blank { width: 50, height: 60, terrain: 102 }), Step::Draw]);
        tab.model.edit().map_mut().pick(MapChoice::ElevationFile, 0);
        assert_eq!(
            tab.model.edit().map_elevation,
            Some(MapElevation {
                file: b"ridge".to_vec(),
                water_cutoff: 20,
                water_depth: 15,
                land_height: 25,
                land_cutoff: 40
            })
        );
        for (mode, seed_call) in [(MapMode::Seeded, Step::Seed(4321)), (MapMode::Random, Step::Draw)] {
            tab.model.edit().map_mode = mode;
            h.0.clear();
            tab.create_from_model(&mut h);
            assert_eq!(h.0, [seed_call, Step::Create(MapAction::Random { size: 2, style: 1 })]);
            assert!(tab.model.edit().map_elevation.is_none());
        }
        assert_eq!(tab.model.edit().map.text(MapRow::DrawnSeed, &mut |_| unreachable!()), "9876");
    }

    #[test]
    fn elevation_input_reads_only_the_picked_file_and_its_levels() {
        let mut draft = MapDraft::default();
        draft.refresh_files(vec![b"Coast\xe9.dat".to_vec()]);
        assert_eq!(draft.elevation(), None);
        draft.pick(MapChoice::ElevationFile, 0);
        assert_eq!(draft.elevation(), None);
        draft.pick(MapChoice::ElevationFile, 1);
        for (id, text) in [
            (MapEdit::Level(MapLevel::WaterCutoff), "12"),
            (MapEdit::Level(MapLevel::WaterDepth), "-24"),
            (MapEdit::Level(MapLevel::LandHeight), "35"),
            (MapEdit::Level(MapLevel::LandCutoff), "8"),
        ] {
            draft.edit(id, text.into());
        }
        let input = draft.elevation().unwrap();
        assert_eq!(
            input,
            MapElevation {
                file: b"Coast\xe9".to_vec(),
                water_cutoff: 12,
                water_depth: -24,
                land_height: 35,
                land_cutoff: 8
            }
        );
    }
}
