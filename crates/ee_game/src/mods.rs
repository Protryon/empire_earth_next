//! Mods in the game (docs/MODS.md): the folders under `Mods` beside `Data` run once, before the first table is read.
//! From then on the tables and the strings they changed stand in for the game's own: [`table`] in front of the text
//! compiler (`gamecpp::db_text`), the strings in `ee_base::util::strings`.
//!
//! `mods` in config.yaml has the mods by folder, in the order they run, each on or off. A mod without an entry comes
//! after them, on when its `mod.ini` says so. The player changes it on the Mods page (`iced_ui::settings`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, OnceLock};

use ee_base::plat_core::config;
use ee_base::util::strings;
use ee_data::mod_events::Property;
use ee_data::traits::{CivilizationMods, Retexture, TextureLayer};
use ee_data::unit_roles::SetRoles;
use ee_mods::manifest::{self, Mod};

#[cfg(not(test))]
pub(crate) mod editor;
pub(crate) mod presentation;
pub(crate) mod running;
pub(crate) mod textures;

/// The scenario editor for the handlers of what this machine shows, while it is open.
fn open_editor(world: &ee_sim::World) -> Option<Box<dyn ee_mods::editor::Editor + '_>> {
    #[cfg(not(test))]
    return editor::open(world);
    #[cfg(test)]
    {
        let _ = world;
        None
    }
}

/// Where the mods' media go in the forms the game reads, a folder for each mod, in the Mods folder.
const IMPORTED: &str = ".imported";

/// What the mods that run made of the game's data.
#[derive(Default)]
pub struct ActiveMods {
    texts: BTreeMap<String, Vec<u8>>,
    /// The mods the simulation depends on, `Id Version` each, in the order they ran.
    pub simulation: Vec<String>,
    /// What they say of civilizations.
    pub civilizations: CivilizationMods,
    /// The roles they gave to unit types.
    pub(crate) roles: Arc<SetRoles>,
    /// The texture layers they lay for every player: a cosmetic mod may, so the players' may differ.
    pub layers: Vec<TextureLayer>,
    /// The random maps they bring, by their scripts' names, the later mods' first.
    maps: Vec<String>,
    /// The numbers of the strings they made, by key.
    string_ids: BTreeMap<String, u32>,
    /// Sums those mods, what they changed of the tables, civilizations and roles, their random map scripts and every
    /// mod's models (the
    /// simulation reads a model's size and tag points): every player of a game needs the same.
    pub checksum: u32,
    /// The folders with the mods' media, laid out as `Data`, in the order the mods ran: a later one's files win.
    media: Vec<PathBuf>,
    /// Their pictures' names (`textures\\amb_bear_00`): the game's texture pack does not stand in for them.
    pub pictures: BTreeSet<Vec<u8>>,
    /// The textures that every player's units are drawn with. Not summed: each player's own.
    pub(crate) retextures: Vec<Retexture>,
    pub(crate) camera: ee_mods::CameraShape,
    /// The mods' own forms and what is on them.
    pub(crate) screens: Arc<ee_mods::ui::Made>,
    /// The scripts that hear the game's events, for each game to come.
    pub(crate) scripts: Option<ee_mods::Scripts>,
    /// The properties that the mods keep in a game.
    pub(crate) properties: Arc<[Property]>,
    /// The computer players they add, in the order the mods ran.
    pub(crate) computers: Vec<ee_mods::Computers>,
    /// The mods that are on and did not run, with why; or why none could.
    pub problems: Vec<String>,
    /// The mods this run of the game found, in the player's order, with the settings it uses.
    pub(crate) found: Vec<Mod>,
    /// The folders of the mods that did not run, with why.
    pub(crate) left_out: Vec<(String, String)>,
}

/// What the Mods page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    /// The mods in the Mods folder now, as the player's files have them.
    pub mods: Vec<Mod>,
    /// The mods as this run of the game started with them.
    pub started: Vec<Mod>,
    /// Those of them that did not run: the folder, and why.
    pub left_out: Vec<(String, String)>,
}

static ACTIVE: OnceLock<ActiveMods> = OnceLock::new();

/// Runs the mods, the first time: when the game's data can be found, before any of its tables is read.
pub fn start() -> &'static ActiveMods {
    let active = ACTIVE.get_or_init(load);
    presentation::begin();
    active
}

/// The mods of this run of the game; none before [`start`].
pub fn active() -> &'static ActiveMods {
    static NONE: LazyLock<ActiveMods> = LazyLock::new(ActiveMods::default);
    ACTIVE.get().unwrap_or_else(|| &NONE)
}

/// A table's text as the mods left it (`None`: it is the game's own).
pub fn table(name: &str) -> Option<Vec<u8>> {
    active().texts.get(name).cloned()
}

/// The unit limits that the set-up screens list: gameoptions.yaml's, in the steps that the mods' handlers of
/// unit_limit_step answer. They are asked once in a run of the game.
#[cfg(not(test))]
pub(crate) fn unit_limits() -> &'static [u32] {
    static LIMITS: OnceLock<Vec<u32>> = OnceLock::new();
    LIMITS.get_or_init(|| {
        use crate::gamecpp::options::rule_long;
        let rules = &crate::gamecpp::database::data().rules.game_options;
        let (least, most) = (rule_long(&rules.unit_limit_minimum), rule_long(&rules.unit_limit_maximum));
        let step = u32::try_from(rules.unit_limit_step).unwrap_or(1).max(1);
        running::unit_limits(least..=most, step).unwrap_or_else(|| (least..=most).step_by(step as usize).collect())
    })
}

/// The folder with the mods, beside `Data`.
fn folder() -> Option<PathBuf> {
    ee_base::plat_core::path::native_data_root().ok().map(|root| root.join("Mods"))
}

fn load() -> ActiveMods {
    let Some(folder) = folder() else { return ActiveMods::default() };
    if !folder.is_dir() {
        return ActiveMods::default();
    }
    let options = ee_mods::Options {
        mods: folder.clone(),
        order: order(),
        language: strings::resource_strings_language(),
        game_text: Arc::new(|id| strings::resource_string(u16::try_from(id).ok()?).map(str::to_string)),
        media: Some(folder.join(IMPORTED)),
        game_ai: ee_base::plat_core::path::native_path(b"Data\\ai").ok(),
        skip_unsupported: false,
    };
    let base: ee_mods::Source = Arc::new(|name| crate::gamecpp::db_text::read_own_table(br"db\", name));
    let (mods, texts, log) = match ee_mods::load(&base, &options) {
        Ok(loaded) => {
            let strings = loaded.strings.iter().filter_map(|s| Some((u16::try_from(s.id).ok()?, s.text.clone())));
            let texts = strings.collect();
            let log = loaded.log.clone();
            (ActiveMods::of(loaded), texts, log)
        }
        Err(why) => {
            let problems = vec![format!("the mods' tables: {why}")];
            let found = manifest::apply_order(manifest::find_mods(&folder, &mut Vec::new()), &options.order);
            (ActiveMods { problems: problems.clone(), found, ..Default::default() }, BTreeMap::new(), problems)
        }
    };
    strings::add_strings(texts);
    // (the log is for the player to read; a folder that cannot be written has none)
    let _ = std::fs::write(folder.join("mods.log"), log.join("\n") + "\n");
    mods
}

/// config.yaml's mods: their folders in order, each on or off.
fn order() -> Vec<(String, bool)> {
    let on = |value: &[u8]| matches!(value.to_ascii_lowercase().as_slice(), b"true" | b"on" | b"yes" | b"1");
    let entries = config::values(b"mods").into_iter();
    entries.filter_map(|(folder, value)| Some((String::from_utf8(folder).ok()?, on(&value)))).collect()
}

/// The mods and settings as the player's files have them now.
pub(crate) fn choice() -> Choice {
    let Some(folder) = folder() else { return Choice::default() };
    let active = active();
    Choice {
        mods: manifest::apply_order(manifest::find_mods(&folder, &mut Vec::new()), &order()),
        started: active.found.clone(),
        left_out: active.left_out.clone(),
    }
}

/// Writes what the player changed from `before` to `now`: the order and the switches to config.yaml, a mod's settings
/// beside its folder. The next start of the game takes them.
pub(crate) fn save(before: &[Mod], now: &[Mod]) -> bool {
    folder().is_some_and(|folder| save_in(&folder, before, now))
}

fn save_in(folder: &Path, before: &[Mod], now: &[Mod]) -> bool {
    for m in now {
        let old = before.iter().find(|b| b.folder == m.folder);
        if old.is_none_or(|old| old.options != m.options) && manifest::save_settings(folder, m).is_err() {
            return false;
        }
    }
    let switches = |mods: &[Mod]| -> Vec<_> { mods.iter().map(|m| (m.folder.clone(), m.enabled)).collect() };
    switches(now) == switches(before) || config::replace_switches(b"mods", &entries(now, order()))
}

/// config.yaml's entries for the mods as they are `now`. A mod whose folder is away keeps its `old` entry, at the end.
fn entries(now: &[Mod], old: Vec<(String, bool)>) -> Vec<(Vec<u8>, bool)> {
    let away = |name: &String| !now.iter().any(|m| m.folder.eq_ignore_ascii_case(name));
    let kept = old.into_iter().filter(|(name, _)| away(name));
    let now = now.iter().map(|m| (m.folder.clone(), m.enabled));
    now.chain(kept).map(|(name, on)| (name.into_bytes(), on)).collect()
}

impl ActiveMods {
    fn of(loaded: ee_mods::Loaded) -> Self {
        let simulation: Vec<String> = loaded
            .running
            .iter()
            .filter(|m| !m.info.cosmetic)
            .map(|m| format!("{} {}", m.info.id, m.info.version).trim_end().to_string())
            .collect();
        let texts: BTreeMap<String, Vec<u8>> =
            loaded.texts.iter().map(|(name, text)| (name.to_string(), text.to_vec())).collect();
        let left_out: Vec<_> = loaded.left_out.iter().map(|(m, why)| (m.folder.clone(), why.clone())).collect();
        let problems = left_out.iter().map(|(folder, why)| format!("{folder}: {why}")).collect();
        let media: Vec<_> = loaded.running.iter().filter_map(|m| m.media.as_ref()).collect();
        let files = || media.iter().flat_map(|m| &m.files);
        let simulated = |name: &str| name.starts_with("models/") || name.starts_with(ee_mods::media::MAPS);
        let simulated: Vec<_> = files().filter(|(name, _)| simulated(name)).collect();
        let mut maps: Vec<String> = Vec::new();
        for map in media.iter().rev().flat_map(|m| &m.maps) {
            if !maps.iter().any(|there| there.eq_ignore_ascii_case(map)) {
                maps.push(map.clone());
            }
        }
        let made = loaded.strings.iter().filter(|s| s.is_new);
        let pictures = files().filter(|(name, _)| name.starts_with("textures/")).filter_map(|(name, _)| {
            let (stem, _) = name.rsplit_once('.')?;
            Some(stem.replace('/', "\\").into_bytes())
        });
        // A startup-only mod has settings too, even when none of the mods
        // registered handlers and the loader has no Scripts object to keep.
        let mut scripts = if let Some(scripts) = &loaded.scripts {
            scripts.identity()
        } else {
            let mut settings = Vec::new();
            for running in &loaded.running {
                running.info.append_simulation_settings(&mut settings);
            }
            settings
        };
        let computers: Vec<_> = loaded.running.iter().filter_map(|m| m.computers.clone()).collect();
        scripts.extend(computers.iter().flat_map(ee_mods::Computers::identity));
        Self {
            checksum: checksum(&simulation, &texts, &loaded.civilizations, &loaded.roles, &simulated, &scripts),
            pictures: pictures.collect(),
            computers,
            media: media.iter().map(|m| m.folder.clone()).collect(),
            civilizations: loaded.civilizations,
            roles: loaded.roles.into(),
            layers: loaded.layers,
            retextures: loaded.retextures,
            screens: loaded.screens,
            camera: loaded.camera,
            maps,
            string_ids: made.map(|s| (s.key.clone(), s.id)).collect(),
            properties: loaded.properties.into(),
            scripts: loaded.scripts,
            texts,
            simulation,
            problems,
            found: loaded.found,
            left_out,
        }
    }

    /// The random maps the mods bring, by their scripts' names: each stands for the game's of that name.
    pub fn maps(&self) -> &[String] {
        &self.maps
    }

    /// The number of a string of the game or of a mod, by its key.
    pub fn string_id(&self, key: &str) -> Option<i64> {
        let made = self.string_ids.get(&key.to_ascii_lowercase()).map(|id| i64::from(*id));
        made.or_else(|| ee_mods::strings::game_string(key))
    }

    /// What the simulation is given of the civilizations: with the premade ones' upgrades, once the game has read their
    /// table.
    pub fn for_simulation(
        &self,
        premades: impl FnOnce() -> Vec<(String, Vec<ee_sim::ids::CivUpgrade>)>,
    ) -> Arc<CivilizationMods> {
        if !self.needs_premades() {
            return Arc::default();
        }
        Arc::new(CivilizationMods { premades: premades(), ..self.civilizations.clone() })
    }

    /// Whether a mod may ask which premade civilization a player has.
    pub(crate) fn needs_premades(&self) -> bool {
        !self.civilizations.is_empty() || self.scripts.is_some()
    }

    /// The media folders as the search path takes them: from the game's folder on, each before the ones ahead of it.
    pub fn media_directories(&self) -> Vec<Vec<u8>> {
        let directory = |folder: &PathBuf| {
            let mod_folder = folder.parent()?.file_name()?.to_str()?;
            Some(format!("Mods\\{IMPORTED}\\{mod_folder}\\Data\\").into_bytes())
        };
        self.media.iter().filter_map(directory).collect()
    }

    /// The file of a picture a mod brings, for a reader that does not go through the search path.
    pub fn picture_file(&self, name: &str) -> Option<PathBuf> {
        let file = format!("textures/{}.png", name.to_ascii_lowercase());
        self.media.iter().rev().map(|folder| folder.join(&file)).find(|file| file.is_file())
    }
}

/// FNV-1a over the mods, the tables, the civilizations, the roles, the `files` the simulation reads, and the scripts
/// with handlers and those of computer players; 0 without any, so that a game without mods is what it was.
fn checksum(
    simulation: &[String],
    texts: &BTreeMap<String, Vec<u8>>,
    civilizations: &CivilizationMods,
    roles: &SetRoles,
    files: &[(&String, &u64)],
    scripts: &[u8],
) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut any = false;
    let mut add = |part: &[u8]| {
        any = true;
        // (an end for each part: no byte of a text is 0xff)
        hash = part.iter().chain(&[0xff]).fold(hash, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    };
    simulation.iter().for_each(|name| add(name.as_bytes()));
    for (name, text) in texts {
        add(name.as_bytes());
        add(text);
    }
    if !civilizations.is_empty() {
        add(format!("{civilizations:?}").as_bytes());
    }
    if !roles.is_empty() {
        add(format!("{roles:?}").as_bytes());
    }
    for (name, file) in files {
        add(name.as_bytes());
        add(&file.to_le_bytes());
    }
    if !scripts.is_empty() {
        add(scripts);
    }
    if any {
        hash
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_data::ids::ClassId;
    use ee_data::unit_roles::Role;

    #[test]
    fn the_checksum_tells_mods_versions_and_tables_apart() {
        let texts = |text: &str| BTreeMap::from([("dbobjects".to_string(), text.as_bytes().to_vec())]);
        let none = CivilizationMods::default();
        let names = |name: &str| vec![name.to_string()];
        let unset = SetRoles::new();
        let farm = SetRoles::from([(ClassId::new(5), [Role::Farm].into_iter().collect())]);
        assert_eq!(checksum(&[], &BTreeMap::new(), &none, &unset, &[], b""), 0);
        let tagged = CivilizationMods { tags: vec![("japan".into(), "asian".into())], ..Default::default() };
        let one = checksum(&names("a 1"), &texts("x"), &none, &unset, &[], b"");
        assert_eq!(one, checksum(&names("a 1"), &texts("x"), &none, &unset, &[], b""));
        let others = [
            checksum(&names("a 1"), &texts("x"), &tagged, &unset, &[], b""),
            checksum(&names("a 2"), &texts("x"), &none, &unset, &[], b""),
            checksum(&names("a 1"), &texts("y"), &none, &unset, &[], b""),
            checksum(&names("a 1"), &BTreeMap::new(), &none, &unset, &[], b""),
            checksum(&names("a 1"), &texts("x"), &none, &farm, &[], b""),
            checksum(&[], &texts("x"), &none, &unset, &[], b""),
            checksum(&names("a 1"), &texts("x"), &none, &unset, &[(&"models/a.cem".to_string(), &1)], b""),
            checksum(&names("a 1"), &texts("x"), &none, &unset, &[(&"models/a.cem".to_string(), &2)], b""),
        ];
        assert!(others.iter().all(|&other| other != one && other != 0));
    }

    #[test]
    fn a_later_mods_random_map_is_ahead_and_every_script_is_in_the_sum() {
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("ee_mod_maps_{}_{id}", std::process::id()));
        let put = |name: &str, text: &str| {
            let file = root.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        for name in ["one", "two"] {
            put(&format!("{name}/mod.ini"), &format!("[Mod]\nid={name}\nversion=1\n"));
        }
        put("one/main.lua", "ee.text('lake_title', 'A Lake')");
        put("one/Data/Random Map Scripts/Lake.rmv", "UseMapGenerator \"Default\"");
        put("one/Data/Random Map Scripts/Hills.rmv", "UseMapGenerator \"Default\"");
        put("two/main.lua", "");
        put("two/Data/Random Map Scripts/LAKE.rmv", "UseMapGenerator \"Default\"");
        put("two/Data/Random Map Scripts/Common/Water.rmv", "// one");
        let db = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
        let base: ee_mods::Source = std::sync::Arc::new(move |name: &str| {
            ["csv", "yaml"].iter().find_map(|e| std::fs::read(db.join(format!("{name}.{e}"))).ok())
        });
        let run = || {
            let options = ee_mods::Options {
                mods: root.clone(),
                order: vec![("one".into(), true), ("two".into(), true)],
                language: ee_mods::strings::ENGLISH,
                game_text: std::sync::Arc::new(|_| None),
                media: Some(root.join(".imported")),
                game_ai: None,
                skip_unsupported: false,
            };
            ActiveMods::of(ee_mods::load(&base, &options).unwrap())
        };
        let mods = run();
        assert!(mods.problems.is_empty(), "{:?}", mods.problems);
        assert_eq!(mods.maps(), ["LAKE", "Hills"]);
        assert!(mods.string_id("Lake_Title").is_some() && mods.string_id("no_title").is_none());
        assert_eq!(run().checksum, mods.checksum);
        assert!(mods.scripts.is_none());
        put("one/config.ini", "[Fast]\nType=toggle\nStartup=1\nDefault=0\n");
        let defaults = run().checksum;
        put("one.ini", "[Settings]\nFast=1\n");
        assert_ne!(defaults, run().checksum, "startup settings must match even without handlers");
        put("one.ini", "[Settings]\nFast=0\n");
        assert_eq!(defaults, run().checksum, "an explicit default is the same setting");
        put("two/Data/Random Map Scripts/Common/Water.rmv", "// two");
        assert_ne!(run().checksum, defaults);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_changed_setting_is_written_and_an_absent_mod_keeps_its_entry() {
        let root = std::env::temp_dir().join(format!("ee_mods_saved_{}", std::process::id()));
        for name in ["one", "two"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("mod.ini"), format!("[Mod]\nid={name}\nversion=1\n")).unwrap();
            std::fs::write(root.join(name).join("config.ini"), "[Fast]\nType = toggle\nDefault = 0\n").unwrap();
        }
        let before = manifest::find_mods(&root, &mut Vec::new());
        let mut now = before.clone();
        now[1].options[0].set("1");
        assert!(save_in(&root, &before, &now));
        assert_eq!(manifest::find_mods(&root, &mut Vec::new()), now);
        // nothing is written for the mod that was left alone
        assert!(root.join("two.ini").is_file() && !root.join("one.ini").exists());
        std::fs::remove_dir_all(&root).unwrap();

        now.swap(0, 1);
        let old = vec![("gone".to_string(), true), ("ONE".to_string(), true)];
        let entry = |name: &str, on: bool| (name.as_bytes().to_vec(), on);
        assert_eq!(entries(&now, old), [entry("two", false), entry("one", false), entry("gone", true)]);
    }

    /// The game's search path over folders of the disk, the first in front.
    fn search_path(folders: &[&std::path::Path]) -> ee_base::fs::path_obj::FsPath {
        let mut path = ee_base::fs::path_obj::FsPath::default();
        for folder in folders {
            let native = format!("{}{}", folder.display(), std::path::MAIN_SEPARATOR);
            let name = if cfg!(windows) { native } else { format!("C:{}", native.replace('/', "\\")) };
            let (volume, directory) = name.as_bytes().split_at(2);
            let mut spec = ee_base::fs::spec::TempSpec::new();
            spec.0.volume.assign_bytes(volume);
            spec.0.directory.assign_bytes(directory);
            path.add_directory(&spec.0, true);
        }
        path
    }

    /// A unit whose model a mod replaces is hit where it is drawn: the catalog the simulation reads takes the same file
    /// as the renderer's load.
    #[test]
    fn the_model_catalog_has_the_model_a_mod_replaces() {
        use ee_render::openformats::find::{FsPathHost, GraphicDefinitions};
        use ee_sim::geom::graphic::ModelKey;
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("ee_mod_models_{}_{id}", std::process::id()));
        // a triangle with one corner at the height given
        let put = |models: PathBuf, name: &str, height: f32| {
            std::fs::create_dir_all(&models).unwrap();
            let points = [0.0, 0.0, height, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0].map(f32::to_le_bytes);
            std::fs::write(models.join(format!("{name}.bin")), [points.as_flattened(), &[0, 1, 2]].concat()).unwrap();
            let gltf = r#"{"asset":{"version":"2.0"},"nodes":[{"name":"NAME","mesh":0}],
                "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
                "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},
                    {"bufferView":1,"componentType":5121,"count":3,"type":"SCALAR"}],
                "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":3}],
                "buffers":[{"byteLength":39,"uri":"NAME.bin"}]}"#;
            std::fs::write(models.join(format!("{name}.gltf")), gltf.replace("NAME", name)).unwrap();
        };
        let data = root.join("Data");
        put(data.join("Models"), "bear", 1.0);
        put(data.join("Models"), "wolf", 2.0);
        put(root.join("Mods/one/Data/Models"), "bear", 5.0);
        std::fs::write(root.join("Mods/one/mod.ini"), "[Mod]\nid=one\nversion=1\nDefaultOn=1\n").unwrap();
        std::fs::write(root.join("Mods/one/main.lua"), "").unwrap();
        let db = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
        let base: ee_mods::Source = Arc::new(move |name| {
            ["yaml", "csv"].iter().find_map(|end| std::fs::read(db.join(format!("{name}.{end}"))).ok())
        });
        let options = ee_mods::Options {
            mods: root.join("Mods"),
            order: Vec::new(),
            language: ee_mods::strings::ENGLISH,
            game_text: Arc::new(|_| None),
            media: Some(root.join("Mods").join(IMPORTED)),
            game_ai: None,
            skip_unsupported: false,
        };
        let mods = ActiveMods::of(ee_mods::load(&base, &options).unwrap());
        assert!(mods.problems.is_empty(), "{:?}", mods.problems);
        assert_ne!(mods.checksum, 0, "a player without the mod's model is refused");

        let mut fields = ee_data::tables::graphic_object_default();
        fields.media_index = 1;
        let names = [&br"models\bear"[..], br"models\wolf"];
        let heights = |folders: &[&std::path::Path]| {
            let path = search_path(folders);
            let mut definitions = GraphicDefinitions::with_catalog(FsPathHost(Some(&path)));
            for (index, name) in names.into_iter().enumerate() {
                definitions.for_row(index, name, Default::default(), &fields);
            }
            let catalog = definitions.finish_catalog();
            let cache = ee_render::model_cache::ModelCache::new();
            [0, 1].map(|index| {
                let hit = catalog.model(catalog.row(index).unwrap().shared.unwrap()).collision.as_ref().unwrap();
                let drawn = cache.load(Some(&path), &ModelKey::unshared(names[index])).unwrap();
                let drawn = cache.mesh(drawn).unwrap();
                let heights: Vec<_> = hit.vertex_arrays[0].iter().map(|point| point.z).collect();
                assert_eq!(heights, [0, 1, 2].map(|i| drawn.point(0, i).unwrap()[2]));
                heights.into_iter().fold(0.0, f32::max)
            })
        };
        assert_eq!(heights(&[&data]), [1.0, 2.0]);
        assert_eq!(heights(&[&mods.media[0], &data]), [5.0, 2.0]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_later_mods_media_go_in_front() {
        let folder = |name: &str| PathBuf::from("root").join("Mods").join(IMPORTED).join(name).join("Data");
        let mods = ActiveMods { media: vec![folder("One"), folder("Extra Animals")], ..Default::default() };
        let want = [&br"Mods\.imported\One\Data\"[..], br"Mods\.imported\Extra Animals\Data\"];
        assert_eq!(mods.media_directories(), want);
    }
}
