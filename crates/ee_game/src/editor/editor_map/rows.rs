//! Logical panel controls, in form index order. Their bounds are inclusive design pixels.
use super::*;
use ee_base::string_ids;

/// A drop-down list of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapChoice {
    Width,
    Height,
    Terrain,
    Style,
    /// A random map's size.
    Size,
    ElevationFile,
}

/// A level of a map made from an elevation file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapLevel {
    WaterDepth,
    WaterCutoff,
    LandHeight,
    LandCutoff,
}

/// A box to type a number in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapEdit {
    Seed,
    Level(MapLevel),
}

/// A control of the map panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapRow {
    ChoiceLabel(MapChoice),
    Choice(MapChoice),
    LevelLabel(MapLevel),
    Edit(MapEdit),
    /// The seed the last random map drew.
    DrawnSeed,
    Mode(MapMode),
    Create,
}

/// The panel's controls in form order, with the ids the editor scripts address them by.
const ROWS: [(u32, MapRow); 26] = {
    use MapChoice::*;
    use MapEdit::*;
    use MapLevel::*;
    use MapRow::*;
    [
        (0x66, ChoiceLabel(Width)),
        (0x67, ChoiceLabel(Height)),
        (0x6b, Choice(Width)),
        (0x6c, Choice(Height)),
        (0x64, ChoiceLabel(Terrain)),
        (0x68, ChoiceLabel(Style)),
        (0x6a, Choice(Style)),
        (0x69, Choice(Terrain)),
        (0x70, Edit(Seed)),
        (0x71, DrawnSeed),
        (0x6e, Mode(MapMode::Blank)),
        (0x6f, Mode(MapMode::Random)),
        (0x6d, Mode(MapMode::Seeded)),
        (0x65, Create),
        (0x73, ChoiceLabel(Size)),
        (0x72, Choice(Size)),
        (0x74, ChoiceLabel(ElevationFile)),
        (0x75, Choice(ElevationFile)),
        (0x7b, LevelLabel(WaterDepth)),
        (0x7c, Edit(Level(WaterDepth))),
        (0x7a, LevelLabel(WaterCutoff)),
        (0x7d, Edit(Level(WaterCutoff))),
        (0x77, LevelLabel(LandHeight)),
        (0x79, Edit(Level(LandHeight))),
        (0x76, LevelLabel(LandCutoff)),
        (0x78, Edit(Level(LandCutoff))),
    ]
};

impl MapRow {
    pub const COUNT: u32 = ROWS.len() as u32;
    pub const GROUP: i32 = 1;
    /// The panel's controls in form order.
    pub fn all() -> impl Iterator<Item = Self> {
        ROWS.into_iter().map(|(_, row)| row)
    }
    pub(crate) fn id(self) -> u32 {
        ROWS.into_iter().find(|&(_, row)| row == self).expect("every control has an id").0
    }
    pub(crate) fn from_id(id: u32) -> Option<Self> {
        ROWS.into_iter().find(|&(k, _)| k == id).map(|(_, row)| row)
    }
    pub(crate) fn at(first: u32, index: u32) -> Option<Self> {
        ROWS.get(index.checked_sub(first)? as usize).map(|&(_, row)| row)
    }
    pub fn help_id(self) -> u32 {
        match self {
            Self::Choice(MapChoice::ElevationFile) => 11006,
            Self::Edit(MapEdit::Level(MapLevel::WaterDepth)) => string_ids::IDS_THIS_IS_MAXIMUM_DEPTH_THAT_WATER,
            Self::Edit(MapEdit::Level(MapLevel::WaterCutoff)) => string_ids::IDS_THIS_IS_DEPTH_IN_METERS,
            Self::Edit(MapEdit::Level(MapLevel::LandHeight)) => string_ids::IDS_THIS_IS_MAXIMUM_HEIGHT_THAT_LAND,
            Self::Edit(MapEdit::Level(MapLevel::LandCutoff)) => string_ids::IDS_THIS_IS_HEIGHT_IN_METERS,
            _ => 0,
        }
    }
    pub(crate) fn visible(self, draft: &MapDraft, mode: MapMode) -> bool {
        let raised = draft.raised(mode);
        match self {
            Self::Mode(_) | Self::Create => true,
            Self::ChoiceLabel(choice) | Self::Choice(choice) => match choice {
                // an elevation file's map is square
                MapChoice::Height => mode == MapMode::Blank && !raised,
                MapChoice::Width | MapChoice::Terrain | MapChoice::ElevationFile => mode == MapMode::Blank,
                MapChoice::Style | MapChoice::Size => mode != MapMode::Blank,
            },
            Self::LevelLabel(_) | Self::Edit(MapEdit::Level(_)) => raised,
            Self::Edit(MapEdit::Seed) => mode == MapMode::Seeded,
            Self::DrawnSeed => mode == MapMode::Random,
        }
    }
    /// The control's text, and a drop-down list's lines and picked line.
    pub(crate) fn value(
        self,
        draft: &MapDraft,
        tr: &mut impl FnMut(u32) -> String,
    ) -> (String, Vec<String>, Option<usize>) {
        let Self::Choice(choice) = self else { return (draft.text(self, tr), Vec::new(), None) };
        let (lines, selected) = draft.choices(choice, tr);
        (lines.get(selected.unwrap_or_default()).cloned().unwrap_or_default(), lines, selected)
    }
    pub(crate) fn bounds(self) -> [f32; 4] {
        use MapChoice::*;
        use MapLevel::*;
        match self {
            Self::Create => [25., 699., 284., 719.],
            Self::ChoiceLabel(Width) => [130., 616., 204., 626.],
            Self::ChoiceLabel(Height) => [210., 616., 284., 626.],
            Self::Choice(Width) => [130., 631., 204., 650.],
            Self::Choice(Height) => [210., 631., 284., 650.],
            Self::ChoiceLabel(Terrain | Style) => [130., 654., 283., 664.],
            Self::Choice(Terrain | Style) => [130., 669., 283., 688.],
            Self::Edit(MapEdit::Seed) | Self::DrawnSeed => [45., 680., 94., 694.],
            Self::Mode(MapMode::Blank) => [25., 616., 124., 635.],
            Self::Mode(MapMode::Random) => [25., 636., 124., 655.],
            Self::Mode(MapMode::Seeded) => [25., 656., 124., 675.],
            Self::ChoiceLabel(Size) => [130., 616., 283., 626.],
            Self::Choice(Size) => [130., 631., 283., 650.],
            Self::ChoiceLabel(ElevationFile) => [299., 616., 498., 626.],
            Self::Choice(ElevationFile) => [299., 631., 498., 650.],
            Self::LevelLabel(WaterDepth) => [299., 656., 448., 670.],
            Self::Edit(MapEdit::Level(WaterDepth)) => [449., 656., 497., 670.],
            Self::LevelLabel(WaterCutoff) => [299., 671., 448., 685.],
            Self::Edit(MapEdit::Level(WaterCutoff)) => [449., 671., 497., 685.],
            Self::LevelLabel(LandHeight) => [299., 686., 448., 700.],
            Self::Edit(MapEdit::Level(LandHeight)) => [449., 686., 497., 700.],
            Self::LevelLabel(LandCutoff) => [299., 701., 448., 715.],
            Self::Edit(MapEdit::Level(LandCutoff)) => [449., 701., 497., 715.],
        }
    }
}
