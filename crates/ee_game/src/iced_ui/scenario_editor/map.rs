//! The map panel in design pixels. The blank and random controls share the same two columns.
use super::{DetailControl, DetailControlKind, MapMode, MAP_TAB_CONTROLS};
use crate::screens::editor_map::MapDraft;

fn rect(id: u32) -> [f32; 4] {
    match id {
        0x66 => [130., 616., 204., 626.],
        0x67 => [210., 616., 284., 626.],
        0x6b => [130., 631., 204., 650.],
        0x6c => [210., 631., 284., 650.],
        0x64 | 0x68 => [130., 654., 283., 664.],
        0x69 | 0x6a => [130., 669., 283., 688.],
        0x70 | 0x71 => [45., 680., 94., 694.],
        0x6e => [25., 616., 124., 635.],
        0x6f => [25., 636., 124., 655.],
        0x6d => [25., 656., 124., 675.],
        0x73 => [130., 616., 283., 626.],
        0x72 => [130., 631., 283., 650.],
        0x74 => [299., 616., 498., 626.],
        0x75 => [299., 631., 498., 650.],
        0x7b => [299., 656., 448., 670.],
        0x7c => [449., 656., 497., 670.],
        0x7a => [299., 671., 448., 685.],
        0x7d => [449., 671., 497., 685.],
        0x77 => [299., 686., 448., 700.],
        0x79 => [449., 686., 497., 700.],
        0x76 => [299., 701., 448., 715.],
        0x78 => [449., 701., 497., 715.],
        _ => unreachable!("map panel control"),
    }
}

pub(crate) fn controls(draft: &MapDraft, mode: MapMode, mut tr: impl FnMut(u32) -> String) -> Vec<DetailControl> {
    MAP_TAB_CONTROLS
        .into_iter()
        .filter(|&(id, _)| draft.visible(mode, id))
        .map(|(id, kind)| {
            let (lines, selected) = draft.choices(id, &mut tr);
            let text = if kind == DetailControlKind::Combo {
                lines.get(selected.unwrap_or_default()).cloned().unwrap_or_default()
            } else {
                draft.text(id, &mut tr)
            };
            DetailControl {
                id,
                kind,
                rect: rect(id),
                text,
                checked: mode.radio_control() == id,
                centered: false,
                lines,
                selected,
                thumb: None,
            }
        })
        .collect()
}

#[test]
fn map_layout_matches_the_scripted_editor() {
    let script = include_str!("../../../../../tools/sim_editor/expected.txt");
    for (id, _) in MAP_TAB_CONTROLS {
        let [l, t, r, b] = rect(id);
        let row =
            script.lines().find(|line| line.contains(&format!(" id=0x{id:x} ")) && line.contains(" g=1 r=")).unwrap();
        assert!(row.contains(&format!(" r={l},{t},{r},{b} ")), "{row}");
    }
}

#[test]
fn mode_and_heightmap_choose_the_visible_fields() {
    let mut map = MapDraft::default();
    map.refresh_files(vec![b"ridge.DAT".to_vec(), b"ridge.txt".to_vec()]);
    let panel = |m: &MapDraft, mode| controls(m, mode, |id| id.to_string());
    let blank = panel(&map, MapMode::Blank);
    assert_eq!(blank.iter().find(|c| c.id == 0x75).unwrap().lines, ["20009", "ridge"]);
    assert!(blank.iter().any(|c| c.id == 0x6c));
    map.pick(0x75, 1);
    map.edit(0x7c, "004".into());
    let raised = panel(&map, MapMode::Blank);
    assert!(!raised.iter().any(|c| c.id == 0x6c || c.id == 0x67));
    assert_eq!(raised.iter().find(|c| c.id == 0x7c).unwrap().text, "004");
    assert!(panel(&map, MapMode::Random).iter().any(|c| c.id == 0x71));
    assert!(panel(&map, MapMode::Seeded).iter().any(|c| c.id == 0x70));
}
