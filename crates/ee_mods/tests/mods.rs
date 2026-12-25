//! Small mods over the game's own tables (data/db): the format's rules, and what the merged tables hold after.
//! docs/MODS.md describes the format.

use ee_data::content::Content;
use ee_data::generated::rules_gen::DOCUMENTS;
use ee_data::ids::ClassId;
use ee_data::known;
use ee_data::rules::Rules;
use ee_data::spec::table;
use ee_data::unit_category::EEUnitCategory;
use ee_data::unit_roles::Roles;
use ee_mods::{load, strings, Loaded, Options, Source};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn game_data() -> Source {
    let db = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
    Arc::new(move |name| ["yaml", "csv"].iter().find_map(|ext| fs::read(db.join(format!("{name}.{ext}"))).ok()))
}

/// A Mods folder of its own for each test: each mod's folder, the lines of its mod.ini and its main.lua.
fn mods_folder(test: &str, mods: &[(&str, &str, &str)]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mods").join(test);
    let _ = fs::remove_dir_all(&root);
    for (folder, ini, lua) in mods {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join("mod.ini"), format!("[Mod]\nid={folder}\nversion=1\nDefaultOn=1\n{ini}\n"))
            .unwrap();
        fs::write(root.join(folder).join("main.lua"), lua).unwrap();
    }
    root
}

fn options(mods: PathBuf) -> Options {
    Options {
        mods,
        order: Vec::new(),
        language: strings::ENGLISH,
        game_text: Arc::new(|_| None),
        media: None,
        game_ai: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/ai")),
        skip_unsupported: false,
    }
}

fn run(mods: PathBuf) -> Loaded {
    load(&game_data(), &options(mods)).unwrap()
}

/// Runs one mod that must run.
fn run_one(test: &str, lua: &str) -> Loaded {
    let loaded = run(mods_folder(test, &[("one", "", lua)]));
    assert!(loaded.running.len() == 1 && loaded.left_out.is_empty(), "{:?}", loaded.log);
    loaded
}

fn text(loaded: &Loaded, name: &str) -> String {
    String::from_utf8(loaded.texts[name].clone()).unwrap()
}

/// The merged tables compile.
fn compiles(loaded: &Loaded) {
    let source = loaded.source(&game_data());
    let mut content = Content::new(Box::new(move |name| source(name)));
    for name in loaded.texts.keys().filter(|n| **n != "epochs" && !DOCUMENTS.contains(n)) {
        if let Err(e) = content.compile(table(name)) {
            panic!("{name}: {}", String::from_utf8_lossy(&e.text));
        }
    }
    let loads = ee_data::rules::Rules::default().load(&mut content);
    assert!(loads.is_ok(), "{:?}", loads.err().map(|e| String::from_utf8_lossy(&e.text).into_owned()));
}

/// The rules documents as the game reads them.
fn rules(loaded: &Loaded) -> Rules {
    let source = loaded.source(&game_data());
    let mut rules = Rules::default();
    rules.load(&mut Content::new(Box::new(move |name| source(name)))).expect("the rules load");
    rules
}

#[test]
fn no_mod_changes_nothing() {
    let loaded = run(mods_folder("none", &[]));
    assert!(loaded.texts.is_empty() && loaded.strings.is_empty() && loaded.running.is_empty());
    // a script that only looks changes nothing either
    let loaded = run_one("looks", "for u in unit:rows() do if u.epoch then local n = u.epoch:name() end end");
    assert!(loaded.texts.is_empty());
}

#[test]
fn things_are_made_changed_and_linked() {
    let loaded = run_one(
        "things",
        r#"
        local count = unit:count()
        ee.text("test_tank_name", "Test Tank")
        local tank = unit "Test Tank" {
            based_on = "s08 Imperial Battleship", stats_of = "s09 Royal Battleship",
            hit_points = 1234, epoch = ee.epochs.bronze,
        }
        assert(tank.mName == "Test Tank" and tank:index() == count and unit:count() == count + 1)
        assert(tank.hit_points == 1234 and tank.range == unit("s09 Royal Battleship").range)
        assert(tank.epoch:name() == "bronze" and unit:find("Test Tank"):index() == count)
        assert(unit:find("No Such Thing") == nil)
        tank.epoch = nil
        assert(tank.epoch == nil)
        tank.epoch = ee.epochs.dark

        local tech = technology "Test Research" {
            based_on = "Gas Lamp", name_id = "test_tank_name", epoch = ee.epochs.dark,
            prerequisites = { "Gas Lamp" }, obsolete = ee.epochs.nano,
        }
        assert(tech.epoch:name() == "dark" and tech.obsolete:name() == "nano" and tech.name_id == "test_tank_name")
        assert(#tech.prerequisites == 1 and tech.prerequisites[1] == technology("Gas Lamp").id)
        assert(tech.id ~= technology("Gas Lamp").id)
        tech.obsolete = ee.epochs.renaissance
        assert(tech.obsolete:name() == "renaissance")
        ee.log("done", 1, true)
        "#,
    );
    assert!(loaded.log.contains(&"one: done\t1\ttrue".to_string()), "{:?}", loaded.log);
    compiles(&loaded);
    let objects = text(&loaded, "dbobjects");
    assert!(objects.lines().any(|l| l.contains(",test_tank,") && l.contains("Test Tank")));
    assert!(text(&loaded, "dbtechtree").lines().any(|l| l.contains(",test_research,")));
    let made = loaded.strings.iter().find(|s| s.key == "test_tank_name").unwrap();
    assert!(made.is_new && made.text == "Test Tank");
}

/// The game takes the number of an effect's area effect as it is (`ee_sim`'s an_effect_may_name_an_area_effect_that_the_
/// data_lacks): a mod may leave it out.
#[test]
fn an_effect_may_name_no_area_effect() {
    let loaded = run_one(
        "no_area_effect",
        r#"
        local temple = effect "ancestor_worship_researched_2"
        assert(temple.area_effect ~= nil)
        temple.area_effect = nil
        assert(temple.area_effect == nil)
        "#,
    );
    compiles(&loaded);
}

/// The computer players' lines of units are the table's numbers: a mod may give a unit one that the game has no name
/// for (`ee_sim::unit_ids::AiKind`).
#[test]
fn a_units_line_for_the_computer_players_may_be_a_new_number() {
    use core::mem::offset_of;
    use ee_data::tables::{DbUnitClass, EE_DATA_OBJECT_RECORD};
    let loaded = run_one(
        "new_line",
        r#"unit "Test Tank" { based_on = "s08 Imperial Battleship", mAIKind = 4000, mCounterKind2 = 4001 }"#,
    );
    let source = loaded.source(&game_data());
    let objects = Content::new(Box::new(move |name| source(name))).compile(table("dbobjects")).expect("compiles");
    let tank = &objects[objects.len() - EE_DATA_OBJECT_RECORD..];
    let number = |at: usize| i32::from_le_bytes(tank[at..at + 4].try_into().unwrap());
    assert_eq!(number(offset_of!(DbUnitClass, ai_kind)), 4000);
    assert_eq!(number(offset_of!(DbUnitClass, counter_kind2)), 4001);
}

/// The epochs of the merged epochs.yaml, in order.
fn epochs(loaded: &Loaded) -> Vec<String> {
    let doc = text(loaded, "epochs");
    doc.lines().filter_map(|l| l.strip_prefix("  - id: ")).map(str::to_string).collect()
}

#[test]
fn an_epoch_goes_anywhere_in_the_order_and_everything_follows() {
    let loaded = run_one(
        "epochs",
        r#"
        local E = ee.epochs
        local first = E.add("dawn", "Dawn", { before = E.paleo })
        local mid = E.add("tin", "Tin Age", { after = E.bronze })
        assert(first.next:name() == "paleo" and E.bronze.next:name() == "tin" and mid.next:name() == "dark")
        assert(mid.title == "Tin Age" and mid:name() == "tin" and mid.id == nil)
        E.middle:after(E.renaissance)
        assert(E.renaissance.next:name() == "middle")
        unit("s08 Imperial Battleship").epoch = mid
        unit("s08 Imperial Battleship").hit_points = 7
        "#,
    );
    compiles(&loaded);
    let order = epochs(&loaded);
    let place = |id: &str| order.iter().position(|e| e == id).unwrap_or_else(|| panic!("{id} in {order:?}"));
    assert_eq!(place("dawn"), 0);
    assert_eq!(place("tin"), place("bronze_age") + 1);
    assert_eq!(place("middle_ages"), place("renaissance") + 1);
    // a unit of the Middle Ages is still one, by the epoch's new number
    let units = |t: &str| -> Vec<String> {
        let mut lines = t.lines().skip_while(|l| l.starts_with('#'));
        let header: Vec<&str> = lines.next().unwrap().split(',').collect();
        let at = |name: &str| header.iter().position(|h| *h == name).unwrap();
        let (id, epoch) = (at("id"), at("mEpoch"));
        let cells = lines.map(|l| l.split(',').map(str::to_string).collect::<Vec<_>>());
        cells.map(|c| format!("{} {}", c[id], c[epoch])).collect()
    };
    let before = units(&String::from_utf8(game_data()("dbobjects").unwrap()).unwrap());
    let after = units(&text(&loaded, "dbobjects"));
    let mut compared = 0;
    for line in &before {
        let (id, epoch) = line.split_once(' ').unwrap();
        if id.is_empty() {
            continue;
        }
        let now = after.iter().find_map(|l| l.strip_prefix(&format!("{id} "))).unwrap();
        let wanted = if id == "s08_imperial_battleship" { "tin" } else { epoch };
        // (an empty cell is 0, as `none` is)
        let now = if now.is_empty() { "none" } else { now };
        assert_eq!(now, wanted, "{id}");
        compared += 1;
    }
    assert!(compared > 100, "{compared}");
}

#[test]
fn an_epoch_can_be_left_out() {
    let left = r#"
        local E = ee.epochs
        E.space:remove()
        E.dark:remove()
        assert(E.nano.next == nil and E.bronze.next:name() == "middle")
        unit("s08 Imperial Battleship").epoch = E.dark
        technology "Gas Lamp" { obsolete = E.space }
        technology "Steam Engine Tech" { obsolete = E.nano }
    "#;
    let loaded = run_one("left_out", left);
    compiles(&loaded);
    let order = epochs(&loaded);
    let gone = |id: &str| matches!(id, "space_age" | "dark_age");
    let own: Vec<_> = ee_data::era::Era::ALL.iter().map(|e| e.1.to_string()).filter(|id| !gone(id)).collect();
    assert_eq!(order, own);
    let cell = |table: &str, id: &str, column: &str| {
        let text = text(&loaded, table);
        let mut lines = text.lines().skip_while(|l| l.starts_with('#')).map(|l| l.split(','));
        let at = lines.next().unwrap().position(|h| h == column).unwrap();
        lines.find(|l| l.clone().any(|c| c == id)).map(|mut l| l.nth(at).unwrap().to_string())
    };
    // no unit is of an epoch that is not there, and nothing ends with one; its technologies went with it
    assert!(["", "none"].contains(&&cell("dbobjects", "s08_imperial_battleship", "mEpoch").unwrap()[..]));
    assert_eq!(cell("dbtechtree", "gas_lamp", "mObsoleteEpoch").as_deref(), Some("never"));
    assert_eq!(cell("dbtechtree", "steam_engine_tech", "mObsoleteEpoch").as_deref(), Some("nano_age"));
    assert_eq!(cell("dbtechtree", "inf15_watchman", "id"), None);
    assert!(!text(&loaded, "dbtechtree").lines().any(|l| l.starts_with("space_age,") || l.starts_with("dark_age,")));
}

/// A field that names a row takes the row, its name or its id; what a script writes as numbers stays what it was.
#[test]
fn a_reference_is_given_by_name() {
    let by_name = r#"
        unit "Citizen" { mProjectileType = "Artillery Shell", mShellHoleEffect = -1, mCommand0 = button "Stop" }
        unit "b  Granary" { mProjectileType = unit "Artillery Shell", mAttributes = { [2] = "Gas Lamp", [3] = -1 } }
        event("Epoch Nano").effects:append "@epoch_nano_5"
        event("Epoch Nano").effects:remove(effect "@epoch_nano_6")
        technology "Gas Lamp" { prerequisites = { "@irrigation" } }
        graphic "Arrow" { mSound1Index0 = -1 }
        local list = unit("b  Granary").mAttributes
        assert(list:find("Gas Lamp") == 2 and list:find(technology "Steam Engine Tech") == nil)
        list[4] = "Irrigation"
    "#;
    let by_number = r#"
        local shell, effects = unit("Artillery Shell"):index(), event("Epoch Nano").effects
        unit "Citizen" { mProjectileType = shell, mShellHoleEffect = -1, mCommand0 = 3 }
        local lamp, irrigation = technology("Gas Lamp").mID, technology("Irrigation").mID
        unit "b  Granary" { mProjectileType = shell, mAttributes = { [2] = lamp, [3] = 4294967295, [4] = irrigation } }
        effects:append(effects[5])
        effects:remove(effects[6])
        technology "Gas Lamp" { prerequisites = { irrigation } }
        graphic "Arrow" { mSound1Index0 = 4294967295 }
    "#;
    let (a, b) = (run_one("by_name", by_name), run_one("by_number", by_number));
    assert!(a.texts.len() >= 4 && a.texts == b.texts);
    compiles(&a);
}

/// The mod that comes with the game (mods/, made by tools/eedata/classic.py) still fits the tables in data/db.
#[test]
fn empire_earth_classic_runs_on_the_games_tables() {
    let mods = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    let off = run(mods.clone());
    assert!(off.running.is_empty() && off.texts.is_empty() && off.found.len() == 1, "{:?}", off.log);
    let on = Options { order: vec![("Empire Earth Classic".to_string(), true)], ..options(mods) };
    let loaded = load(&game_data(), &on).unwrap();
    assert!(loaded.running.len() == 1 && loaded.left_out.is_empty(), "{:?}", loaded.log);
    compiles(&loaded);
    assert_eq!(epochs(&loaded).len(), 14);
    assert_eq!(epochs(&loaded).last().map(String::as_str), Some("nano_age"));
    let civilizations = text(&loaded, "dbpremadecivs");
    assert!(!civilizations.contains("Japan") && !civilizations.contains("Korea"));
}

#[test]
fn a_run_gives_the_same_bytes_every_time() {
    let lua = r#"
        ee.epochs.add("tin", "Tin Age", { after = ee.epochs.bronze })
        local t = {}
        for u in unit:rows() do t[u.mName] = u:index() end
        for name, at in pairs(t) do if at % 97 == 3 and name ~= "" then unit(name).hit_points = 50 + at end end
    "#;
    let (a, b) = (run_one("same_a", lua), run_one("same_b", lua));
    assert!(!a.texts.is_empty() && a.texts == b.texts);
}

/// Each script stops with its error, named by file and line, and leaves nothing behind.
#[test]
fn mistakes_are_told_and_undone() {
    let cases = [
        (
            "no_such_row",
            r#"unit "Citizen" { mProjectileType = "Artilery Shell" }"#,
            r#"unit "Citizen": projectile_type: there is no unit "Artilery Shell""#,
        ),
        (
            "row_of_another_kind",
            r#"event("Epoch Nano").effects:append(unit "Citizen")"#,
            r#"event "Epoch Nano": effects: a unit where a effect belongs"#,
        ),
        (
            "no_field",
            r#"unit("s08 Imperial Battleship").hitpoint = 3"#,
            r#"unit "s08 Imperial Battleship" has no field hitpoint"#,
        ),
        ("no_thing", r#"unit("Battelship").hit_points = 3"#, r#"there is no unit "Battelship""#),
        ("no_global", r#"unti "s08 Imperial Battleship" { hit_points = 3 }"#, "unti: there is no such name"),
        ("no_source", r#"unit "New" { hit_points = 3 }"#, "there is no unit of that name (a new one says based_on"),
        ("wrong_source", r#"unit "New" { based_on = "Nothing" }"#, "there is no unit of that name"),
        ("is_there", r#"unit "s08 Imperial Battleship" { based_on = "s08 Imperial Battleship" }"#, "is there already"),
        ("two_names", r#"unit "s08 Imperial Battleship" { hit_points = 3, mHitPoints = 4 }"#, "are one field"),
        ("list_entry", r#"unit "s08 Imperial Battleship" { 3 }"#, "a block's entries are name = value"),
        ("epoch_number", r#"unit("s08 Imperial Battleship").epoch = 3"#, "an epoch is given as itself"),
        ("no_epoch", "ee.epochs.tin:remove()", "there is no epoch tin"),
        ("no_string", r#"technology("Gas Lamp").name_id = "no_such_key""#, "there is no string \"no_such_key\""),
        ("lost_epoch", "ee.epochs.dark.next = ee.epochs.dark", "an epoch's place is set with epoch:after"),
        ("text", r#"unit("s08 Imperial Battleship").hit_points = "many""#, "hit_points"),
        ("event", "ee.on('tick', print)", "there is no event \"tick\" (the events: unit_placed"),
        ("no_member", "ee.txet('a', 'b')", "there is no ee.txet"),
        ("files", "io.open('x')", "io: there is no such name"),
        ("loads", "load('x = 1')", "load: there is no such name"),
        ("random", "local x = math.random(3)", "random"),
        ("endless", "while true do pcall(function() while true do end end) end", "does not end"),
        ("pattern", "while true do pcall(string.find, ('a'):rep(300), ('a*'):rep(30) .. 'b') end", "does not end"),
        ("one_pattern", "local x = ('a'):rep(300):find(('a*'):rep(30) .. 'b')", "too much work for one call"),
        ("greedy", "local t = {} while true do t[#t + 1] = ('x'):rep(1000) .. #t end", "not enough memory"),
        ("no_file", "ee.include('other.lua')", "the mod has no file"),
        ("outside", "ee.include('../fine/main.lua')", "the mod has no file"),
    ];
    let broken: Vec<(String, String)> = cases
        .iter()
        .map(|(n, lua, _)| (n.to_string(), format!("unit('s08 Imperial Battleship').hit_points = 1\n{lua}")))
        .collect();
    let mut mods: Vec<(&str, &str, &str)> = broken.iter().map(|(n, lua)| (n.as_str(), "", lua.as_str())).collect();
    mods.push((
        "fine",
        "",
        "unit('s08 Imperial Battleship').hit_points = unit('s08 Imperial Battleship').hit_points + 1",
    ));
    mods.push(("needs", "requires=no_field", "unit('s08 Imperial Battleship').hit_points = 9"));
    let loaded = run(mods_folder("mistakes", &mods));
    for (name, _, want) in cases {
        let why = loaded.left_out.iter().find(|(m, _)| m.folder == name).map(|(_, why)| why);
        let why = why.unwrap_or_else(|| panic!("{name} ran"));
        assert!(why.contains(want), "{name}: {why}");
        // (the epochs' order is looked at when the scripts have run, and a stop has no line)
        let no_line = ["endless", "pattern", "greedy"].contains(&name);
        assert!(no_line || why.contains(&format!("{name}/main.lua:2:")), "{name}: {why}");
    }
    let needs = &loaded.left_out.iter().find(|(m, _)| m.folder == "needs").unwrap().1;
    assert!(needs.contains("no_field"), "{needs}");
    assert_eq!(loaded.running.iter().map(|m| &m.info.folder[..]).collect::<Vec<_>>(), ["fine"]);
    let alone = run(mods_folder("fine_alone", &[mods[cases.len()]]));
    assert!(!alone.texts.is_empty() && loaded.texts == alone.texts, "what a failed mod did is gone");
}

#[test]
fn a_cosmetic_mod_changes_no_table() {
    let mods = [
        ("tables", "Kind=cosmetic", "unit('s08 Imperial Battleship').hit_points = 1"),
        ("texts", "Kind=cosmetic", "ee.text('test_key', 'Text')"),
    ];
    let loaded = run(mods_folder("cosmetic", &mods));
    assert!(loaded.left_out[0].1.contains("cosmetic mod and changes the table dbobjects"), "{:?}", loaded.left_out);
    assert_eq!((loaded.running.len(), loaded.strings.len(), loaded.texts.len()), (1, 1, 0));
}

/// A 1 x 1 picture of one colour.
fn targa(blue: u8) -> Vec<u8> {
    vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 24, 0, blue, 0, 0]
}

#[test]
fn a_mods_media_are_imported_once_and_again_when_they_change() {
    let mods = mods_folder("media", &[("one", "", "ee.mod.use('Extra')"), ("two", "", "")]);
    let put = |name: &str, data: &[u8]| {
        let file = mods.join("one").join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, data).unwrap();
    };
    put("data/Textures/Bear.TGA", &targa(1));
    put("data/Textures/bear.sst", b"the .tga goes first");
    put("data/Sounds/growl.wav", b"sound");
    put("data/Sounds/notes.txt", b"not for the game");
    put("Extra/Data/Sounds/Growl.wav", b"louder");
    let run = || {
        let mut options = options(mods.clone());
        options.media = Some(mods.join(".imported"));
        load(&game_data(), &options).unwrap()
    };
    let loaded = run();
    assert!(loaded.left_out.is_empty(), "{:?}", loaded.log);
    assert!(loaded.log.iter().any(|l| l == "one: Data/sounds/notes.txt: not a file the game reads"));
    assert!(loaded.running[1].media.is_none());
    let media = loaded.running[0].media.clone().unwrap();
    assert_eq!(media.files.keys().collect::<Vec<_>>(), ["sounds/growl.wav", "textures/bear.tga"]);
    assert_eq!(fs::read(media.folder.join("sounds/growl.wav")).unwrap(), b"louder");
    let picture = media.folder.join("textures/bear.png");
    assert!(fs::read(&picture).unwrap().starts_with(b"\x89PNG"));
    assert_eq!(fs::read(media.folder.join("textures/bear@1.png")).unwrap(), b"");

    // nothing has changed: what is there stays; then one file does
    fs::write(&picture, b"mine").unwrap();
    assert_eq!(run().running[0].media.as_ref(), Some(&media));
    assert_eq!(fs::read(&picture).unwrap(), b"mine");
    put("data/Textures/bear.tga", &targa(2));
    put("data/Textures/Bear.TGA", &targa(2));
    assert_ne!(run().running[0].media.as_ref().unwrap().files, media.files);
    assert!(fs::read(&picture).unwrap().starts_with(b"\x89PNG"));

    // a glTF goes before a .cem of the same name, and comes in with its buffer; a new buffer is a new model
    let gltf = |z: f32| {
        put("data/Models/bear.cem", b"for the other game");
        let points = [0.0, 0.0, z, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0].map(f32::to_le_bytes);
        put("data/Models/Bear.bin", &[points.as_flattened(), &[0, 1, 2]].concat());
        put(
            "data/Models/bear.gltf",
            br#"{"asset":{"version":"2.0"},"nodes":[{"name":"bear","mesh":0}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},
                {"bufferView":1,"componentType":5121,"count":3,"type":"SCALAR"}],
            "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":3}],
            "buffers":[{"byteLength":39,"uri":"bear.bin"}]}"#,
        );
        let loaded = run();
        assert!(loaded.left_out.is_empty(), "{:?}", loaded.left_out);
        let media = loaded.running[0].media.clone().unwrap();
        assert!(media.files.contains_key("models/bear.gltf") && !media.files.contains_key("models/bear.cem"));
        (media.files, fs::read(media.folder.join("models/bear.glb")).unwrap())
    };
    let (one, other) = (gltf(1.0), gltf(2.0));
    assert!(one.0 != other.0 && one.1 != other.1);
    fs::remove_file(mods.join("one/data/Models/Bear.bin")).unwrap();
    assert!(run().left_out[0].1.ends_with("bear.gltf: buffer \"bear.bin\" not found"), "{:?}", run().left_out);
    fs::remove_file(mods.join("one/data/Models/bear.gltf")).unwrap();

    // a file that cannot be read and a folder the game does not know stop the mod
    put("data/Models/bear.cem", b"no model");
    assert!(run().left_out[0].1.ends_with("bear.cem: not a .cem model"), "{:?}", run().left_out);
    fs::remove_file(mods.join("one/data/Models/bear.cem")).unwrap();
    put("data/Textures/lion.png", b"no picture");
    assert!(run().left_out[0].1.ends_with("lion.png: not a PNG file"), "{:?}", run().left_out);
    fs::remove_file(mods.join("one/data/Textures/lion.png")).unwrap();
    put("data/Thumbs.db", b"");
    assert!(run().left_out.is_empty());
    put("data/db/dbobjects.dat", b"");
    assert_eq!(run().left_out[0].1, "its Data/db: this game does not read that from a mod yet");
}

#[test]
fn a_mod_sees_the_mods_before_it_and_its_settings() {
    let mods = [
        ("base", "", "unit('s08 Imperial Battleship').hit_points = 500"),
        (
            "more",
            "requires=base",
            "assert(ee.mods.active('base') and ee.mods.active('unearthed.aoc') and not ee.mods.active('none'))
             assert(unit('s08 Imperial Battleship').hit_points == 500 and ee.mod.id == 'more')
             ee.include('part.lua') ee.include('PART.lua')
             assert(parts == 1)",
        ),
    ];
    let root = mods_folder("order", &mods);
    fs::write(root.join("more/part.lua"), "parts = (rawget(_G, 'parts') or 0) + 1").unwrap();
    let loaded = run(root);
    assert_eq!(loaded.running.len(), 2, "{:?}", loaded.log);
}

#[test]
fn an_upgrade_line_makes_what_the_game_s_own_upgrades_are_made_of() {
    let loaded = run_one(
        "upgrade_line",
        r#"
        local E = ee.epochs
        ee.text("unit_missile_trooper_test", "Trooper")
        unit("x13 Missile Trooper").name_string_id = "unit_missile_trooper_test"
        local upgrade = ee.upgrade_line("AA10 - Stinger Soldier", "x13 Missile Trooper",
            { epoch = E.nano, cost = { food = 115, gold = 120 } })
        assert(upgrade:name() == "x13 Missile Trooper Upgrade" and upgrade.epoch:name() == "nano")
        assert(upgrade.cost2 == 115 and upgrade.cost5 == 120 and upgrade.kind == 7 and not (upgrade.cost3 > 0))
        assert(upgrade.name_id == "unit_missile_trooper_test_upgrade")
        local new = technology "x Inf13 - Trooper Missile13"
        assert(new.prerequisites[1] == upgrade.id and new.obsoleted_by_default == 0)
        assert(new.hot_key == technology("AA10 - Stinger Soldier").hot_key)
        local barracks, found = unit "b  Barracks", 0
        for i = 1, barracks.num_attributes do
            local id = barracks.attributes[i]
            if id == upgrade.id or id == new.id then found = found + 1 end
        end
        assert(found == 2)

        -- a second line out of a unit hides the first; a unit without a technology of its own gets one
        local grenadier = technology "Grenadier Upgrade"
        local second = ee.upgrade_line("Inf08 - Musketeer", "x04 Royal Guard", { epoch = E.industrial })
        assert(second.cost2 == technology("Musketeer Upgrade").cost2 and #second.prerequisites == 1)

        for _, wrong in ipairs {
            function() ee.upgrade_line("Inf08 - Musketeer", "Inf08 - Musketeer", { epoch = E.nano }) end,
            function() ee.upgrade_line("x13 Missile Trooper", "Inf08 - Musketeer", { epoch = E.stone }) end,
            function() ee.upgrade_line("Inf08 - Musketeer", "x04 Royal Guard", {}) end,
            function() ee.upgrade_line("Inf08 - Musketeer", "x04 Royal Guard", { epoch = E.nano, cost = 3 }) end,
        } do
            assert(not pcall(wrong))
        end
        "#,
    );
    compiles(&loaded);
    assert!(text(&loaded, "dbevents").contains("x13 Missile Trooper Upgrade Researched"));
    let said = loaded.log.iter().filter(|l| l.contains("it takes the place of the upgrade")).count();
    assert_eq!(said, 1, "{:?}", loaded.log);
}

const JAPAN: &str = r#"
    local japan = {
        { "Spaceships", "cost_reduction" }, { "Spaceships", "build_time_decrease" },
        { "Spaceships", "civ_bonus_speed" }, { "Mechs - Combat", "build_time_decrease" },
        { "Mechs - Ultra", "cost_reduction" }, { "Civ - Citizens", "civ_bonus_speed" },
        { "Civ - Economy", "iron_mining" }, { "Infantry - Ranged", "civ_bonus_speed" },
        { "Infantry - Ranged", "civ_bonus_armor" }, { "Tanks", "civ_bonus_speed" },
        { "Tanks", "build_time_decrease" }, { "Space Fighters", "civ_bonus_hit_points" },
        { "Mechs - Combat", "cost_reduction" }, { "Civ - General", "civ_bonus_pop_cap" },
        { "Special Powers", "cyber_ninja" }, { "No Such Category", "civ_bonus_speed" },
    }
"#;

/// The upgrades are those of the game's Japan and the letters too, in another order: so is the sum the game knows it by.
#[test]
fn an_added_civilization_is_a_premade_one() {
    let lua = format!(
        r#"{JAPAN}
        local E = ee.epochs
        assert(ee.has_civilization("japan") and not ee.has_civilization("Napaj"))
        ee.text("napaj", "Napaj")
        ee.add_civilization("Napaj", {{
            name = "napaj", era = "digital_age_to_nano_age", upgrades = japan,
            computers = {{ from = E.digital, to = E.nano }},
        }}):tag("Far East")
        assert(ee.has_civilization("Napaj"))
        ee.add_civilization("Japan", {{ name = "napaj", era = "digital_age_to_nano_age", upgrades = {{}} }})
        assert(not pcall(ee.add_civilization, "A", {{ name = "napaj", upgrades = {{}} }}))
        assert(not pcall(ee.add_civilization, "A/B", {{ name = "napaj", era = "napaj", upgrades = {{}} }}))
        assert(not pcall(ee.civilization, "No Such"))
        "#
    );
    let loaded = run_one("added_civilization", &lua);
    compiles(&loaded);
    let row = |file: &str| {
        let rows = text(&loaded, "dbpremadecivs");
        rows.lines().find(|l| l.contains(file)).unwrap().split(',').map(str::to_string).collect::<Vec<_>>()
    };
    assert!(row("Japan").contains(&"16738".to_string()) && row("Napaj").contains(&"16738".to_string()));
    let [napaj] = &loaded.civilizations.declared[..] else { panic!("one civilization") };
    assert_eq!((napaj.file.as_str(), napaj.computers), ("Napaj", Some((12, 13))));
    let (name, keys) = ee_data::civ_text::civ_read(&napaj.text, b"Napaj.civ").unwrap();
    assert_eq!((name.as_slice(), keys.len()), (&b"Napaj"[..], 15));
    assert_eq!(keys[0].0, b"spaceships.cost");
    assert_eq!(keys[14].0, b"special_powers.cyber_ninja");
    assert_eq!(loaded.civilizations.tags_of("Napaj"), ["napaj", "far_east"]);
    let said = |part: &str| loaded.log.iter().any(|l| l.contains(part));
    assert!(said("No Such Category") && said("Japan is left out: the game has it"), "{:?}", loaded.log);
}

#[test]
fn a_mods_upgrade_takes_its_place_in_the_civilization_builder() {
    let loaded = run_one(
        "civ_builder",
        r#"
        local elite = ee.civ_builder.category("Elite Units")
        elite:power("Royal Guard", { cost = 6, replace_unit = { "Inf04 - Short Sword", "x04 Royal Guard" } })
        ee.civ_builder.category("elite units"):power("Asian Houses", { cost = 5, look_of = { "b  House", "x House - Asian" } })
        ee.civ_builder.category("Left Empty")
        ee.text("japanese", "Japanese")
        ee.add_civilization("Samurai", {
            name = "japanese", era = "digital_age_to_nano_age",
            upgrades = { { "Civ - General", "civ_bonus_pop_cap" }, { "Elite Units", "civ_power_asian_houses" } },
        })
        local function refused(why, call, ...)
            local ran, said = pcall(call, ...)
            assert(not ran and said:find(why, 1, true), said)
        end
        refused("the game has a category", ee.civ_builder.category, "Special Powers")
        refused("the game has a category", ee.civ_builder.category, "civ - general")
        refused("1 to 100000", elite.power, elite, "Free", { cost = 0 })
        refused("1 to 100000", elite.power, elite, "Half", { cost = 1.5 })
        refused("a power has a cost", elite.power, elite, "None", {})
        refused("a power has no tags", elite.power, elite, "Tagged", { cost = 1, tags = { "a" } })
        refused("another power has the id", elite.power, elite, "royal guard", { cost = 1 })
        "#,
    );
    compiles(&loaded);
    let mods = &loaded.civilizations;
    let [elite] = &mods.categories[..] else { panic!("{:?}", mods.categories) };
    assert_eq!(elite.id, "mod_one_elite_units");
    let powers: Vec<_> = elite.powers.iter().map(|p| (p.id.as_str(), p.level, p.cost)).collect();
    assert_eq!(powers, [("mod_one_royal_guard", 61, 6), ("mod_one_asian_houses", 62, 5)]);
    let named = loaded.strings.iter().find(|s| s.id as i32 == elite.name).unwrap();
    assert_eq!(named.text, "Elite Units");
    let traits: Vec<_> = mods.traits.iter().map(|t| (t.name.as_str(), t.level, t.replacements.len())).collect();
    assert_eq!(traits, [("one/royal_guard", Some(61), 1), ("one/asian_houses", Some(62), 0)]);
    let attributes = &rules(&loaded).civ_builder.attributes;
    let guard = attributes.iter().find(|a| a.level == 61).unwrap();
    assert!(loaded.strings.iter().any(|s| s.id as i32 == guard.name_id && s.text == "Royal Guard"));
    // the computers' civilization may have it, by the key that a saved civilization's file holds
    let (_, keys) = ee_data::civ_text::civ_read(&mods.declared[0].text, b"Samurai.civ").unwrap();
    assert_eq!((keys.len(), keys[1].0.as_slice()), (2, &b"mod_one_elite_units.mod_one_asian_houses"[..]));
}

#[test]
fn two_mods_do_not_share_a_category() {
    let lua = "ee.civ_builder.category('Elite'):power('Guard', { cost = 1 })";
    let loaded = run(mods_folder("two_categories", &[("a", "", lua), ("b", "", lua), ("c", "Kind=cosmetic", lua)]));
    let why: Vec<_> = loaded.left_out.iter().map(|(m, why)| (m.folder.as_str(), why.as_str())).collect();
    assert!(why.len() == 2 && why[0].0 == "b" && why[0].1.contains("the mod a has it"), "{why:?}");
    assert!(why[1].1.contains("a cosmetic mod changes nothing of a game"), "{why:?}");
    assert_eq!(loaded.civilizations.categories.len(), 1);
}

#[test]
fn roles_go_by_the_unit_type() {
    let lua = r#"
        local farm = unit "b  Farm"
        assert(farm.roles[1] == "farm")
        unit "b  Granary" { roles = { "shore_site", "food_drop_site" } }
        local roles = unit("b  Granary").roles
        assert(#roles == 2 and roles[1] == "shore_site" and roles[2] == "food_drop_site")
        -- a copy of the unit's own type takes no roles that it has not
        unit "Second Farm" { based_on = "b  Farm" }
        assert(unit("Second Farm").roles[1] == "farm")
        unit "Second Farm" { roles = farm.roles }
        -- the block sets the unit type first
        unit "Orchard" { based_on = "b  House", roles = { "farm" }, unit_type = 5000 }
        assert(unit("b  House").roles[1] ~= "farm")
        local function refused(why, call)
            local ran, said = pcall(call)
            assert(not ran and said:find(why, 1, true), said)
        end
        refused('there is no role "fram"', function() farm.roles = { "farm", "fram" } end)
        refused("given whole", function() farm.roles = { a = "farm" } end)
        refused("given whole", function() farm.roles = "farm" end)
        refused("which has other roles", function() farm.roles = {} end)
        refused("before its roles", function() unit("Orchard").unit_type = 5001 end)
        refused("on another unit", function() unit("b  House").unit_type = 5000 end)
        unit("Orchard").unit_type = 5000
    "#;
    let failed = "unit('b  House').roles = { 'farm' } error('no')";
    let loaded = run(mods_folder(
        "roles",
        &[("one", "", lua), ("two", "", failed), ("three", "Kind=cosmetic", "unit('b  House').roles = { 'farm' }")],
    ));
    assert_eq!(loaded.running.len(), 1, "{:?}", loaded.log);
    let why = |folder: &str| &loaded.left_out.iter().find(|(m, _)| m.folder == folder).unwrap().1;
    assert!(why("three").contains("cosmetic mod and sets a unit's roles"), "{}", why("three"));
    let names = |unit_type: ClassId| loaded.roles[&unit_type].iter().map(|r| r.name()).collect::<Vec<_>>();
    let unit = known::unit::B_FARM;
    let farm: Vec<_> =
        Roles::given(unit, Some(EEUnitCategory::kUnitCategoryBuilding)).iter().map(|r| r.name()).collect();
    assert_eq!((names(unit), names(ClassId::new(5000))), (farm, vec!["farm"]));
    assert_eq!(names(known::unit::B_GRANARY), ["shore_site", "food_drop_site"]);
    assert_eq!(loaded.roles.len(), 3);
}

/// What names a row that a mod took out goes with it from the rules documents, and a table may be emptied and filled
/// again.
#[test]
fn rules_and_civilizations_follow_the_rows_that_are_left_out() {
    let lua = r#"
        civ_power("Slavery"):remove()
        technology("LongSword Upgrade (Crusaders)"):remove()
        for c in premade_civ:rows() do c:remove() end
        assert(not ee.has_civilization("Japan"))
        ee.add_civilization("Babylon", {
            name = "babylon", era = "prehistoric_to_dark_ages", upgrades = { { "Civ - Economy", "farming" } },
        })
        ee.leave_out_maps { "Mars", "Earth" }
        assert(not pcall(ee.leave_out_maps, "Mars"))
    "#;
    let loaded = run_one("rules_follow", lua);
    compiles(&loaded);
    let (powers, builder) = (text(&loaded, "civpowers"), text(&loaded, "civbuilder"));
    assert!(!powers.contains("slavery") && powers.contains("power: crusaders"));
    assert!(!powers.contains("longsword_upgrade") && powers.contains("knight_upgrade_crusaders"));
    assert!(!builder.contains("power: slavery") && builder.contains("power: crusaders"));
    let civilizations = text(&loaded, "dbpremadecivs");
    let rows: Vec<&str> = civilizations.lines().filter(|l| l.starts_with(|c: char| c.is_ascii_digit())).collect();
    assert!(rows.len() == 1 && rows[0].contains("Babylon"), "{rows:?}");
    assert_eq!(rules(&loaded).game_options.maps_left_out, [b"Mars".to_vec(), b"Earth".to_vec()]);
}

#[test]
fn traits_name_units_and_epochs_as_the_game_numbers_them() {
    use ee_data::traits::LookModel;
    let loaded = run_one(
        "traits",
        r#"
        local E = ee.epochs
        E.add("dawn", "Dawn", { before = E.paleo })
        ee.trait("Royal Guard", {
            tags = { "Great Britain", "england" },
            replace_unit = { { "Inf04 - Short Sword", "x04 Royal Guard" }, { "Inf06 - LongSword", "x06 Housecarl" } },
            look_of = { { "b  House", "x House - Asian", from = E.space },
                        { "b  Temple", graphic(5), ages = { E.stone, E.paleo } } },
        })
        ee.civilization_tag("Asian"):replace_unit("Inf04 - Phalanx", unit "x04 Chinese Pikeman")
            :look_of("b  House", "x House - Asian")
        ee.civilization("China"):tag("asian"):tag("asian")
        ee.civilization_tag("asian"):replace_unit("Inf06 - LongSword", "x06 Samurai")
        for _, wrong in ipairs {
            { "Royal guard", {} },
            { "a", { replace_unit = { "x06 Samurai", "x06 Samurai" } } },
            { "b", { replace_unit = { "x06 Samurai", "No Such" } } },
            { "c", { look_of = { "b  House", "x Pagoda", from = E.stone, ages = { E.stone } } } },
            { "d", { colour = "red" } },
            { "e", { tags = { " " } } },
        } do
            assert(not pcall(ee.trait, wrong[1], wrong[2]))
        end
        "#
        .replace("graphic(5)", "graphic \"#5\"")
        .as_str(),
    );
    let mods = &loaded.civilizations;
    let names: Vec<_> = mods.traits.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["one/royal_guard", "one/tag_asian"]);
    let guard = &mods.traits[0];
    assert_eq!(guard.tags, ["great_britain", "england"]);
    let place = |id: &str| {
        let objects = text(&loaded, "dbobjects");
        let found = objects.lines().find(|l| l.split(',').nth(1) == Some(id)).map(|l| l.split(',').next().unwrap());
        found.unwrap_or_else(|| panic!("{id}")).parse::<i32>().unwrap()
    };
    let class = |id: &str| ee_data::ids::ClassId::from_record(place(id)).unwrap();
    // (the epoch's change writes dbobjects too: its numbers are the places)
    let new = class("x04_royal_guard");
    let first = guard.replacements[0];
    assert_eq!((first.old, first.new), (class("inf04_short_sword"), new));
    // the new unit's picture at the old one's place, and the name of an upgrade into it
    let buttons = text(&loaded, "dbbuttons");
    assert!(buttons.lines().any(|l| l.starts_with(&format!("{},", first.button.unwrap()))));
    let named = loaded.strings.iter().find(|s| Some(s.id as i32) == first.upgrade_name).unwrap();
    assert!(named.text.starts_with("Upgrade to"), "{}", named.text);
    assert!(guard.looks[0].button.is_some() && guard.looks[1].button.is_none());
    assert_eq!(
        (guard.looks[0].model, &guard.looks[0].epochs[..]),
        (LookModel::Unit(class("x_house_asian")), &[15][..])
    );
    assert_eq!((guard.looks[1].model, &guard.looks[1].epochs[..]), (LookModel::Graphic(5), &[1, 2][..]));
    let asian = &mods.traits[1];
    assert_eq!((asian.replacements.len(), asian.looks[0].epochs.len()), (2, 16));
    assert_eq!(mods.tags, [("china".to_string(), "asian".to_string())]);
}

#[test]
fn texture_layers_are_a_trait_s_a_tag_s_or_every_player_s() {
    use ee_data::traits::LayerMode;
    let layers = r##"
        local E = ee.epochs
        ee.trait("dark", { tags = { "egypt" }, texture_layers = { "Skin", color = "#8D5524" } })
        ee.trait("two", { texture_layers = { { "skin", mode = "tone", colour = { 1, 2, 255 }, from = E.bronze },
                                             { "cloth-2", units = { "x06 Samurai" }, ages = { E.dark, E.stone } } } })
        ee.civilization_tag("china"):texture_layer("skin", { color = "ffffff", mode = "scale" })
        for _, wrong in ipairs {
            { "../skin" }, { "" }, { 5 }, { "skin", 5 }, { "skin", { mode = "tone" } }, { "skin", { mode = "glow" } },
            { "skin", { color = "red" } }, { "skin", { color = { 1, 2 } } }, { "skin", { color = { 1, 2, 256 } } },
            { "skin", { from = E.dark, to = E.stone } }, { "skin", { ages = {} } }, { "skin", { size = 2 } },
            { "skin", { units = { "No Such" } } }, { "skin", { units = {} } }, { "skin", { "cloth", "skin" } },
            { "skin", { from = E.dark, ages = { E.stone } } },
        } do
            assert(not pcall(ee.texture_layer, wrong[1], wrong[2]), _)
        end
    "##;
    let everyone = r#"ee.texture_layer("Dirt") ee.texture_layer("dirt", { mode = "multiply", to = ee.epochs.paleo })"#;
    let mods = mods_folder("layers", &[("one", "", layers), ("two", "Kind=cosmetic", everyone)]);
    let mut options = options(mods.clone());
    options.media = Some(mods.join(".imported"));
    fs::create_dir_all(mods.join("two/Data/Layers/Dirt")).unwrap();
    let picture = [0x10, 0x20, 0x30, 0x80];
    let frame = ee_base::png::PngFrame { width: 1, height: 1, channels: 4, pixels: picture.to_vec() };
    let Ok(png) = ee_base::png::frame_to_png(&frame, None) else { panic!("no PNG") };
    fs::write(mods.join("two/Data/Layers/Dirt/Bear@1.PNG"), &png).unwrap();
    let loaded = load(&game_data(), &options).unwrap();
    assert!(loaded.left_out.is_empty() && loaded.texts.is_empty(), "{:?}", loaded.log);

    let traits = &loaded.civilizations.traits;
    let said = |t: usize| {
        let of = |l: &ee_data::traits::TextureLayer| (l.name.clone(), l.mode, l.color, l.units.len(), l.epochs.clone());
        traits[t].layers.iter().map(of).collect::<Vec<_>>()
    };
    let all: Vec<i32> = (0..=14).collect();
    assert_eq!(said(0), [("skin".into(), LayerMode::Recolor, Some([0x8d, 0x55, 0x24]), 0, all.clone())]);
    assert_eq!(
        said(1),
        [
            ("skin".into(), LayerMode::Tone, Some([1, 2, 255]), 0, all[3..].to_vec()),
            ("cloth-2".into(), LayerMode::Paint, None, 1, vec![1, 4]),
        ]
    );
    assert_eq!(said(2), [("skin".into(), LayerMode::Scale, Some([255; 3]), 0, all.clone())]);
    let dirt: Vec<_> = loaded.layers.iter().map(|l| (l.name.as_str(), l.mode, l.epochs.len())).collect();
    assert_eq!(dirt, [("dirt", LayerMode::Paint, 15), ("dirt", LayerMode::Multiply, 1)]);

    // its pictures come in as they are, a frame of a picture that has no first one too
    let media = loaded.running[1].media.as_ref().unwrap();
    assert_eq!(fs::read(media.folder.join("layers/dirt/bear@1.png")).unwrap(), png);
}

#[test]
fn a_trait_s_units_have_another_texture_with_layers_on_it() {
    let lua = r##"ee.trait("Red", { tags = { "japan" },
        retexture = { "Inf04 - Phalanx", "textures/red_phalanx", from = ee.epochs.bronze },
        texture_layers = { "skin", color = "#8d5524", units = { "Inf04 - Phalanx" } } })"##;
    let loaded = run_one("both", lua);
    let [red] = &loaded.civilizations.traits[..] else { panic!("{:?}", loaded.log) };
    let ([painted], [skin]) = (&red.retextures[..], &red.layers[..]) else { panic!("{red:?}") };
    assert!(skin.units.contains(&painted.unit.raw().into()) && skin.epochs.len() > painted.epochs.len(), "{red:?}");
}

#[test]
fn what_a_failed_or_a_cosmetic_mod_declares_is_not_there() {
    let trait_of = "ee.trait('A', { tags = { 'japan' }, replace_unit = { 'Inf04 - Phalanx', 'x04 Chinese Pikeman' } })";
    let mods = [
        ("a", "", format!("{trait_of} ee.civilization('China'):tag('b') error('no')")),
        ("b", "Kind=cosmetic", trait_of.to_string()),
    ];
    let mods: Vec<_> = mods.iter().map(|(folder, ini, lua)| (*folder, *ini, lua.as_str())).collect();
    let loaded = run(mods_folder("undeclared", &mods));
    assert_eq!(loaded.left_out.len(), 2);
    assert!(loaded.civilizations.is_empty() && loaded.texts.is_empty());
    assert!(loaded.left_out[1].1.contains("a cosmetic mod changes nothing of a game"), "{}", loaded.left_out[1].1);
}

#[test]
fn a_mods_random_maps_are_its_scripts_and_a_cosmetic_mods_are_not_read() {
    let mods = mods_folder(
        "maps",
        &[("hills", "", "ee.mod.use('More')"), ("look", "Kind=cosmetic", ""), ("last", "", "error('no')")],
    );
    let put = |name: &str, data: &str| {
        let file = mods.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, data).unwrap();
    };
    put("hills/Data/Random Map Scripts/_Two Hills.rmv", "UseMapGenerator \"Default\"");
    put("hills/Data/Random Map Scripts/Common/Hills.RMV", "// from its own folder");
    put("hills/Data/Random Map Scripts/read me.txt", "");
    put("hills/More/Data/random map scripts/Lake.rmv", "UseMapGenerator \"Default\"");
    put("hills/More/Data/random map scripts/Common/hills.rmv", "// from the folder on top");
    put("look/Data/Random Map Scripts/Sea.rmv", "UseMapGenerator \"Default\"");
    let run = || load(&game_data(), &Options { media: Some(mods.join(".imported")), ..options(mods.clone()) }).unwrap();
    let loaded = run();
    assert_eq!(loaded.running.len(), 2, "{:?}", loaded.log);
    let media = loaded.running[0].media.clone().unwrap();
    assert_eq!(media.maps, ["_Two Hills", "Lake"]);
    let files = ["_two hills.rmv", "common/hills.rmv", "lake.rmv"].map(|name| format!("random map scripts/{name}"));
    assert_eq!(media.files.keys().collect::<Vec<_>>(), files.iter().collect::<Vec<_>>());
    assert_eq!(fs::read(media.folder.join(&files[1])).unwrap(), b"// from the folder on top");
    assert!(loaded.running[1].media.is_none());
    let said = "look: Data/Random Map Scripts: not read, a cosmetic mod brings no random map";
    assert!(loaded.log.iter().any(|l| l == said), "{:?}", loaded.log);
    // the maps are known when nothing is imported again, and another script is another sum
    assert_eq!(run().running[0].media.as_ref(), Some(&media));
    put("hills/More/Data/random map scripts/Common/hills.rmv", "// changed");
    assert_ne!(run().running[0].media.as_ref().unwrap().files, media.files);
}

#[test]
fn map_sizes_follow_the_games_in_the_order_of_the_mods() {
    let one = r#"
        ee.text("size_enormous", "Enormous!")
        ee.map_size("Enormous", { text = "size_enormous", width = 300, height = 300 })
        ee.map_size("Between", { width = 90, height = 90 })
        local function refused(why, name, size)
            local ok, said = pcall(ee.map_size, name, size)
            assert(not ok and said:find(why, 1, true), said)
        end
        refused("a size of that name", "Enormous", { width = 100, height = 100 })
        refused("42 to 500", "Dot", { width = 41, height = 41 })
        refused("42 to 500", "World", { width = 501, height = 501 })
        refused("42 to 500", "Half", { width = 99.5, height = 99.5 })
        refused("42 to 500", "Line", { width = 100 })
        refused("maps are square", "Strip", { width = 100, height = 200 })
        refused("a text, a width", "Deep", { width = 100, height = 100, depth = 3 })
    "#;
    let two = r#"
        local sizes = ee.rules.gameoptions.map_sizes
        assert(#sizes == 8 and sizes.enormous.tiles == 300 and sizes.between.script_size == 3)
        sizes:remove("tiny")
        ee.rules.gameoptions.defeat_without_recovery = false
        ee.map_size("Enormous", { text = "no such string", width = 220, height = 220 })
        sizes.enormous_2.tiles = 210"#;
    let look = r#"ee.map_size("Small", { width = 50, height = 50 })"#;
    let mods = [("one", "", one), ("two", "Priority=2", two), ("look", "Kind=cosmetic", look)];
    let loaded = run(mods_folder("map_sizes", &mods));
    assert_eq!(loaded.left_out.len(), 1, "{:?}", loaded.log);
    assert!(loaded.left_out[0].1.contains("a cosmetic mod changes nothing of a game"));
    assert_eq!(loaded.texts.keys().collect::<Vec<_>>(), [&"gameoptions"]);
    let (rules, own) = (rules(&loaded), rules(&Loaded::default()));
    let sizes = &rules.game_options.map_sizes;
    assert_eq!(sizes[..5], own.game_options.map_sizes[1..]);
    assert!(!rules.game_options.defeat_without_recovery);
    let title = |id: i32| loaded.strings.iter().find(|s| s.id == id as u32).unwrap().text.as_str();
    let added: Vec<_> = sizes[5..].iter().map(|s| (title(s.name_id), s.tiles, s.script_size)).collect();
    assert_eq!(added, [("Enormous!", 300, 5), ("Between", 90, 3), ("Enormous", 210, 5)]);
}

#[test]
fn rules_are_read_and_changed() {
    let loaded = run_one(
        "rules",
        r#"
        local damage = ee.rules.combat.damage
        assert(damage.minimum == 1 and damage.fanatic_factor == "fanaticism.F2")
        damage.minimum = 3
        assert(damage.minimum == 3 and ee.rules.combat.damage.minimum == 3)
        damage { ally_factor = 0.25, fanatic_factor = 2.5 }

        -- entries of lists: by their ids, by their places, and one of a script's own
        local options = ee.rules.gameoptions
        assert(options.map_sizes.small.tiles == 58 and options.map_sizes[2].id == "small" and options.map_sizes[99] == nil)
        ee.text("vast", "Vast")
        options.map_sizes:append { id = "vast", name = "vast", tiles = 300, script_size = 5 }
        assert(#options.map_sizes == 7 and options.map_sizes.vast.name == "vast")
        options.map_size_default = "vast"
        options.map_sizes:remove("tiny")
        options.difficulties.hard.ai_cheats = { "reveal" }
        local ids = {}
        for _, size in ipairs(options.map_sizes) do ids[#ids + 1] = size.id end
        assert(table.concat(ids, " ") == "small medium large huge gigantic vast")
        assert(options.defeat_without_recovery == true)
        options.defeat_without_recovery = nil

        -- what names rows takes them, a new one too
        local hut = unit "Test Hut" { based_on = "b  House" }
        ee.rules.combat.morale.buildings:append(hut)
        ee.rules.civpowers.powers.exploration.effects:append { ["do"] = "pulse_sight", unit_type = hut }
        assert(ee.rules.combat.morale.buildings[2] == "test_hut")
        assert(#ee.rules.civpowers.powers[civ_power "Exploration"].effects == 3)

        ee.rules.aipersonalities.personalities.balanced.epoch_pressure { start = 0.9, full = 0.95 }
        "#,
    );
    compiles(&loaded);
    let rules = rules(&loaded);
    assert_eq!((rules.combat.minimum_damage, rules.combat.ally_factor), (3, 0.25));
    assert_eq!((rules.combat.fanatic_factor.world_row, rules.combat.fanatic_factor.float), (-1, 2.5));
    assert_eq!(rules.combat.morale_buildings.len(), 2);
    let options = &rules.game_options;
    let vast = options.map_sizes.last().unwrap();
    assert_eq!((&vast.id[..], vast.tiles, options.map_size_default), (&b"vast"[..], 300, 5));
    assert_eq!(vast.name_id as i64, loaded.strings.iter().find(|s| s.key == "vast").unwrap().id as i64);
    assert_eq!(options.difficulties[2].ai_cheats, 2);
    assert_eq!(rules.ai_personalities.personalities[0].epoch_pressure_start, 0.9);
    assert!(!loaded.texts.contains_key("civbuilder") && loaded.texts.contains_key("civpowers"));
}

/// Each wrong write is an error at its line, and leaves the document as it was.
#[test]
fn rules_refuse_what_the_game_cannot_read() {
    let loaded = run_one(
        "rules_refused",
        r#"
        local function refused(why, f, ...)
            local done, message = pcall(f, ...)
            assert(not done and message:find(why, 1, true), why .. ": " .. tostring(message))
        end
        local function set(where, key, value) where[key] = value end
        local R = ee.rules
        refused("no ee.rules.combats", function() return R.combats end)
        refused("does not say \"minimun\"", function() return R.combat.damage.minimun end)
        refused("minimun", set, R.combat.damage, "minimun", 2)
        refused("minimum", set, R.combat.damage, "minimum", 1.5)
        refused("minimum", set, R.combat.damage, "minimum", "many")
        refused("must be a mapping", set, R.combat, "damage", 3)
        refused("nope", set, R.combat.elevation, "attackers", { "land", "nope" })
        refused("no_such_unit", set, R.combat.morale, "buildings", { "no_such_unit" })
        refused("does not name a technology", set, R.combat.morale, "buildings", { technology "Gas Lamp" })
        refused("not an entry of the list", set, R.gameoptions, "speed_default", "warp")
        refused("tiles", set, R.gameoptions.map_sizes.small, "tiles", 0)
        refused("duplicate", R.gameoptions.speeds.append, R.gameoptions.speeds, { id = "slow", factor = 1 })
        refused("0 <= start < full", set, R.aipersonalities.personalities.balanced.epoch_pressure, "start", 0.9)
        refused("has no \"eedata\"", set, R.combat, "eedata", "x")
        refused("there is no string", set, R.gameoptions.speeds.slow, "name", "no_such_string")
        local size = R.gameoptions.map_sizes.tiny
        R.gameoptions.map_sizes:remove("tiny")
        refused("took it out", function() return size.tiles end)
        R.gameoptions.map_sizes:append { id = "tiny", tiles = 42 }
        R.gameoptions.map_sizes:remove("tiny")
        "#,
    );
    let source = game_data();
    let mut own = Rules::default();
    own.load(&mut Content::new(Box::new(move |name| source(name)))).unwrap();
    own.game_options.map_sizes.remove(0);
    own.game_options.map_size_default -= 1;
    assert!(own.dump() == rules(&loaded).dump());
}

/// A cosmetic mod may read them alone, a failed mod's changes go, and an entry goes with the row it names.
#[test]
fn rules_belong_to_simulation_mods() {
    let loaded = run(mods_folder(
        "rules_mods",
        &[
            ("a", "", "ee.rules.combat.damage.minimum = 2"),
            ("b", "Priority=2", "ee.rules.combat.damage.minimum = 9 error('no')"),
            (
                "c",
                "Kind=cosmetic\nPriority=3",
                "assert(ee.rules.combat.damage.minimum == 2) ee.rules.combat.damage.minimum = 5",
            ),
            ("d", "Priority=4", "unit('b  House'):remove()"),
        ],
    ));
    let ran: Vec<_> = loaded.running.iter().map(|m| &m.info.id[..]).collect();
    assert_eq!(ran, ["a", "d"], "{:?}", loaded.log);
    assert!(loaded.left_out[1].1.contains("cosmetic"), "{:?}", loaded.left_out[1].1);
    let combat = rules(&loaded).combat;
    assert_eq!((combat.minimum_damage, combat.morale_buildings.len()), (2, 0));
}

/// Writes a file of a test's mod.
fn put(root: &Path, file: &str, text: &str) {
    fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
    fs::write(root.join(file), text).unwrap();
}

#[test]
fn a_mod_adds_computer_players_and_replaces_none() {
    let mods: Vec<_> = ["a", "b", "c", "d", "e"].map(|name| (name, "", "")).into();
    let root = mods_folder("computers", &mods);
    let ais = r#"{"ais":[{"id":"mine","script":"mine.main"}]}"#;
    put(&root, "a/Data/ai/ais.json", ais);
    put(&root, "a/Data/AI/Mine/Main.lua", "return {}");
    put(&root, "a/Data/ai/readme.txt", "");
    put(&root, "b/Data/ai/ais.json", ais);
    put(&root, "b/Data/ai/BOOM.lua", "return {}");
    put(&root, "c/Data/ai/ais.json", ais);
    put(&root, "c/Data/ai/mine/main.lua", "return {}");
    put(&root, "d/Data/ai/d/main.lua", "return {}");
    put(&root, "e/mod.ini", "[Mod]\nid=e\nversion=1\nDefaultOn=1\nKind=cosmetic\n");
    put(&root, "e/Data/ai/ais.json", ais);
    let loaded = run(root);
    assert_eq!(loaded.running.len(), 1, "{:?}", loaded.log);
    let mine = loaded.running[0].computers.as_ref().unwrap();
    assert_eq!((&mine.folder[..], &mine.manifest[..]), ("a", ais.as_bytes()));
    assert_eq!(mine.scripts.keys().collect::<Vec<_>>(), ["mine/main.lua"]);
    let why: Vec<_> = loaded.left_out.iter().map(|(_, why)| &why[..]).collect();
    for (why, part) in why.iter().zip(["ai/boom.lua", "ai/mine/main.lua", "no ais.json", "cosmetic"]) {
        assert!(why.contains(part), "{why}");
    }
    assert!(loaded.log.contains(&"a: Data/ai/readme.txt: not a file the game reads".to_string()));
}
