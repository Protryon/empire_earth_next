//! Map choices and edits retained by the editor. Tables follow the game's list order.
use super::*;
use ee_base::string_ids;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MapDraft {
    pub terrain_names: Vec<u32>,
    pub styles: Vec<String>,
    pub sizes: Vec<u32>,
    pub files: Vec<Vec<u8>>,
    width: usize,
    height: usize,
    terrain: usize,
    style: usize,
    size: usize,
    file: Option<usize>,
    seed: String,
    drawn_seed: i32,
    water_depth: String,
    water_cutoff: String,
    land_height: String,
    land_cutoff: String,
}

impl Default for MapDraft {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            terrain: 0,
            style: 0,
            size: 0,
            file: None,
            seed: "0".into(),
            drawn_seed: 0,
            water_depth: "0".into(),
            water_cutoff: "0".into(),
            land_height: "0".into(),
            land_cutoff: "0".into(),
            terrain_names: vec![],
            styles: vec![],
            sizes: vec![],
            files: vec![],
        }
    }
}

impl MapDraft {
    pub(crate) fn refresh_files(&mut self, names: Vec<Vec<u8>>) {
        self.file = None;
        self.files = names
            .into_iter()
            .filter_map(|mut name| {
                if name.len() <= 4 || !name[name.len() - 4..].eq_ignore_ascii_case(b".dat") {
                    return None;
                }
                name.truncate(name.len() - 4);
                Some(name)
            })
            .collect();
    }

    /// The chosen line of the size list.
    pub(crate) fn size_line(&self) -> usize {
        self.size
    }

    pub(crate) fn pick(&mut self, choice: MapChoice, row: usize) {
        match choice {
            MapChoice::Width if row < MAP_SIZES.len() => self.width = row,
            MapChoice::Height if row < MAP_SIZES.len() => self.height = row,
            MapChoice::Terrain if row < self.terrain_names.len() => self.terrain = row,
            MapChoice::Style if row < self.styles.len() => self.style = row,
            MapChoice::Size if row < self.sizes.len() => self.size = row,
            // SetCurrentSelection compares against zero when no list row has been selected yet.
            MapChoice::ElevationFile if row <= self.files.len() && self.file.unwrap_or_default() != row => {
                self.file = Some(row)
            }
            _ => {}
        }
    }

    pub(crate) fn edit(&mut self, edit: MapEdit, text: String) {
        *match edit {
            MapEdit::Seed => &mut self.seed,
            MapEdit::Level(MapLevel::WaterDepth) => &mut self.water_depth,
            MapEdit::Level(MapLevel::WaterCutoff) => &mut self.water_cutoff,
            MapEdit::Level(MapLevel::LandHeight) => &mut self.land_height,
            MapEdit::Level(MapLevel::LandCutoff) => &mut self.land_cutoff,
        } = text;
    }

    pub(crate) fn elevation(&self) -> Option<MapElevation> {
        let file = self.files.get(self.file?.checked_sub(1)?)?.clone();
        Some(MapElevation {
            file,
            water_cutoff: self.water_cutoff.parse().unwrap_or_default(),
            water_depth: self.water_depth.parse().unwrap_or_default(),
            land_height: self.land_height.parse().unwrap_or_default(),
            land_cutoff: self.land_cutoff.parse().unwrap_or_default(),
        })
    }

    /// A blank map takes its heights from the picked elevation file.
    pub(crate) fn raised(&self, mode: MapMode) -> bool {
        mode == MapMode::Blank && self.file.unwrap_or_default() > 0
    }

    pub(crate) fn choices(
        &self,
        choice: MapChoice,
        tr: &mut impl FnMut(u32) -> String,
    ) -> (Vec<String>, Option<usize>) {
        let dimensions = || MAP_SIZES.iter().map(i32::to_string).collect();
        match choice {
            MapChoice::Width => (dimensions(), Some(self.width)),
            MapChoice::Height => (dimensions(), Some(self.height)),
            MapChoice::Terrain => (self.terrain_names.iter().copied().map(tr).collect(), Some(self.terrain)),
            MapChoice::Style => (self.styles.clone(), Some(self.style)),
            MapChoice::Size => (self.sizes.iter().copied().map(tr).collect(), Some(self.size)),
            MapChoice::ElevationFile => {
                let mut lines = vec![tr(20009)];
                lines.extend(self.files.iter().map(|name| String::from_utf8_lossy(name).into_owned()));
                (lines, self.file)
            }
        }
    }

    /// The text of a control that is no drop-down list.
    pub(crate) fn text(&self, row: MapRow, tr: &mut impl FnMut(u32) -> String) -> String {
        tr(match row {
            MapRow::ChoiceLabel(MapChoice::Width) => string_ids::IDS_MAP_WIDTH,
            MapRow::ChoiceLabel(MapChoice::Height) => string_ids::IDS_SE_MAP_MAP_HEIGHT,
            MapRow::ChoiceLabel(MapChoice::Terrain) => string_ids::IDS_DEFAULT_TERRAIN,
            MapRow::ChoiceLabel(MapChoice::Style) => string_ids::IDS_SE_MAP_MAP_TYPE,
            MapRow::ChoiceLabel(MapChoice::Size) => string_ids::IDS_INGAME_MAP_SIZE,
            MapRow::ChoiceLabel(MapChoice::ElevationFile) => string_ids::IDS_ELEVATION_FILE,
            MapRow::Mode(MapMode::Blank) => string_ids::IDS_BLANK,
            MapRow::Mode(MapMode::Seeded) => string_ids::IDS_SEED,
            MapRow::Mode(MapMode::Random) => string_ids::IDS_RANDOM,
            MapRow::LevelLabel(MapLevel::LandCutoff) => string_ids::IDS_LAND_CUTOFF,
            MapRow::LevelLabel(MapLevel::LandHeight) => string_ids::IDS_LAND_HEIGHT,
            MapRow::LevelLabel(MapLevel::WaterDepth) => string_ids::IDS_WATER_DEPTH,
            MapRow::LevelLabel(MapLevel::WaterCutoff) => string_ids::IDS_WATER_CUTOFF,
            MapRow::Create => string_ids::IDS_CREATE_MAP,
            MapRow::DrawnSeed => return self.drawn_seed.to_string(),
            MapRow::Edit(MapEdit::Seed) => return self.seed.clone(),
            MapRow::Edit(MapEdit::Level(MapLevel::WaterDepth)) => return self.water_depth.clone(),
            MapRow::Edit(MapEdit::Level(MapLevel::WaterCutoff)) => return self.water_cutoff.clone(),
            MapRow::Edit(MapEdit::Level(MapLevel::LandHeight)) => return self.land_height.clone(),
            MapRow::Edit(MapEdit::Level(MapLevel::LandCutoff)) => return self.land_cutoff.clone(),
            MapRow::Choice(_) => return String::new(),
        })
    }
}

impl MapTab {
    /// No model guard crosses a world operation. Creating a blank map re-enters the editor for its elevation.
    pub(in crate::editor) fn create_from_model(&self, host: &mut impl MapHost) {
        let (mode, draft) = {
            let mut model = self.model.edit();
            model.map_elevation = if model.map_mode == MapMode::Blank { model.map.elevation() } else { None };
            (model.map_mode, model.map.clone())
        };
        match mode {
            MapMode::Blank => {
                let terrain = self.terrains.get(draft.terrain).copied().unwrap_or_default();
                host.create(MapAction::Blank {
                    width: MAP_SIZES[draft.width],
                    height: MAP_SIZES[draft.height],
                    terrain,
                });
                host.draw_seed();
            }
            MapMode::Random | MapMode::Seeded => {
                if mode == MapMode::Random {
                    let seed = host.draw_seed();
                    self.model.edit().map_mut().drawn_seed = seed;
                } else {
                    host.set_seed(draft.seed.parse().unwrap_or_default());
                }
                host.create(MapAction::Random { size: draft.size as i32, style: draft.style as i32 });
            }
        }
    }
}
