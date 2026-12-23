//! The map panel in design pixels. The blank and random controls share the same two columns.
use crate::editor::editor_map::{MapDraft, MapMode, MapRow};

/// A shown control of the map tab.
#[derive(Clone, Debug, PartialEq)]
pub struct MapControl {
    pub row: MapRow,
    /// Left, top, right, bottom at 1024 x 768.
    pub rect: [f32; 4],
    pub text: String,
    /// A drop-down list's lines and picked line.
    pub lines: Vec<String>,
    pub selected: Option<usize>,
}

pub(crate) fn controls(draft: &MapDraft, mode: MapMode, mut tr: impl FnMut(u32) -> String) -> Vec<MapControl> {
    MapRow::all()
        .filter(|&row| row != MapRow::Create && row.visible(draft, mode))
        .map(|row| {
            let (text, lines, selected) = row.value(draft, &mut tr);
            MapControl { row, rect: row.bounds(), text, lines, selected }
        })
        .collect()
}

#[test]
fn map_layout_matches_the_scripted_editor() {
    let script = include_str!("../../../../../tools/sim_editor/expected.txt");
    for control in MapRow::all() {
        let id = control.id();
        let [l, t, r, b] = control.bounds();
        let row =
            script.lines().find(|line| line.contains(&format!(" id=0x{id:x} ")) && line.contains(" g=1 r=")).unwrap();
        assert!(row.contains(&format!(" r={l},{t},{r},{b} ")), "{row}");
    }
}

#[cfg(test)]
use crate::editor::editor_map::{MapChoice, MapEdit, MapLevel};

#[test]
fn mode_and_heightmap_choose_the_visible_fields() {
    let mut map = MapDraft::default();
    map.refresh_files(vec![b"ridge.DAT".to_vec(), b"ridge.txt".to_vec()]);
    let panel = |m: &MapDraft, mode| controls(m, mode, |id| id.to_string());
    let find = |rows: &[MapControl], row| rows.iter().find(|c| c.row == row).cloned();
    let blank = panel(&map, MapMode::Blank);
    let file = MapRow::Choice(MapChoice::ElevationFile);
    assert_eq!(find(&blank, file).unwrap().lines, ["20009", "ridge"]);
    assert!(find(&blank, MapRow::Choice(MapChoice::Height)).is_some());
    map.pick(MapChoice::ElevationFile, 1);
    let depth = MapEdit::Level(MapLevel::WaterDepth);
    map.edit(depth, "004".into());
    let raised = panel(&map, MapMode::Blank);
    assert!(find(&raised, MapRow::Choice(MapChoice::Height)).is_none());
    assert!(find(&raised, MapRow::ChoiceLabel(MapChoice::Height)).is_none());
    assert_eq!(find(&raised, MapRow::Edit(depth)).unwrap().text, "004");
    assert!(find(&panel(&map, MapMode::Random), MapRow::DrawnSeed).is_some());
    assert!(find(&panel(&map, MapMode::Seeded), MapRow::Edit(MapEdit::Seed)).is_some());
}
