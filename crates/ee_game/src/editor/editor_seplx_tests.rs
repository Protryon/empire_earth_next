use super::*;

const SECOND: PlayerId = PlayerId::new(2).unwrap();

#[derive(Default)]
struct Rec {
    stems: Vec<Vec<u8>>,
    file: Vec<u8>,
    writes: Vec<(PlayerId, Vec<u8>)>,
    applied: Vec<(PlayerId, Vec<u8>)>,
}

impl CivHost for Rec {
    fn custom_files(&mut self) -> Vec<Vec<u8>> {
        self.stems.clone()
    }

    fn apply_file(&mut self, player: PlayerId, _sim_world: &mut ee_sim::World) {
        self.applied.push((player, self.file.clone()));
    }

    fn file(&self, player: PlayerId, _sim_world: &ee_sim::World) -> Vec<u8> {
        assert_eq!(player, SECOND);
        self.file.clone()
    }

    fn set_file(&mut self, player: PlayerId, file: &[u8], _sim_world: &mut ee_sim::World) {
        self.file = file.to_vec();
        self.writes.push((player, self.file.clone()));
    }
}

#[test]
fn civ_catalog_keeps_built_in_and_custom_file_ids_separate_from_labels() {
    let mut r = Rec { stems: vec![b"My Civilization".to_vec()], ..Rec::default() };
    let premade = [b"a.civ", b"b.civ"].map(|name| {
        let mut entry = ee_sim::tech::civ::EeTechCivEntry::default();
        entry.mFileName[..5].copy_from_slice(&name.map(|c| c as core::ffi::c_char));
        entry.mFileName[6] = 1; // Bytes after the terminator are outside the filename.
        entry
    });
    let catalog = civ_catalog(&mut r, &premade);
    assert_eq!(catalog.entries.len(), 4);
    assert_eq!(catalog.entries[3].0, "My Civilization");
    let mut row = civs::Civilization::default();
    for (i, file) in [b"".as_slice(), b"a.civ", b"b.civ", b"My Civilization"].into_iter().enumerate() {
        row.load(catalog.clone(), file);
        assert_eq!(row.index(), i);
        assert_eq!(row.to_save(), Some(file));
    }
}

#[test]
fn civ_select_preserves_missing_files_until_an_explicit_choice() {
    let mut row = civs::Civilization::default();
    row.load(
        Catalog {
            entries: vec![("None".into(), vec![]), ("Ancient Greece".into(), b"greek.civ".to_vec())].into(),
            unknown: "Unknown".into(),
        },
        b"unavailable",
    );
    assert_eq!(row.label(), "Unknown");
    assert_eq!(row.labels()[row.index()], "Unknown");
    row.select(2);
    assert_eq!(row.to_save(), None);
    row.select(0);
    assert_eq!(row.to_save(), Some(b"".as_slice()));
    row.select(1);
    assert_eq!(row.to_save(), Some(b"greek.civ".as_slice()));
}

#[test]
fn civ_apply_sets_clears_or_keeps() {
    let sim_world = &mut ee_sim::World::new();
    let mut r = Rec { file: b"a.civ".to_vec(), ..Rec::default() };
    assert!(!civ_apply(&mut r, SECOND, None, sim_world));
    assert!(!civ_apply(&mut r, SECOND, Some(b"a.civ"), sim_world));
    assert!(r.writes.is_empty());
    assert!(civ_apply(&mut r, SECOND, Some(b"b.civ"), sim_world));
    assert_eq!(r.writes, [(SECOND, b"b.civ".to_vec())]);
    assert!(civ_apply(&mut r, SECOND, Some(b""), sim_world));
    assert_eq!(r.writes.last(), Some(&(SECOND, vec![])));
    assert_eq!(r.applied, [(SECOND, b"b.civ".to_vec())]);
}

#[test]
fn long_non_utf8_file_stem_survives_catalog_and_apply() {
    let sim_world = &mut ee_sim::World::new();
    let name = vec![0xff; 777];
    let mut r = Rec { stems: vec![name.clone()], ..Rec::default() };
    let catalog = civ_catalog(&mut r, &[]);
    assert_eq!(catalog.entries[1].1, name);
    assert!(civ_apply(&mut r, SECOND, Some(&catalog.entries[1].1), sim_world));
    assert_eq!(r.applied, [(SECOND, name)]);
    assert!(!civ_apply(&mut r, SECOND, Some(&catalog.entries[1].1), sim_world));
}

#[test]
fn technologies_sort_by_their_unit_class() {
    assert_eq!(tech_filter(None), TechFilter::Technologies);
    assert_eq!(tech_filter(Some((true, AiKind::HERO))), TechFilter::Buildings, "a building before a hero");
    assert_eq!(tech_filter(Some((false, AiKind::HERO))), TechFilter::Heroes);
    assert_eq!(tech_filter(Some((false, AiKind::SPECIAL))), TechFilter::Units);
}
