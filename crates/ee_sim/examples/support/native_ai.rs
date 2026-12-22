//! Freeze the Data/ai tree before native load, including every nested
//! module reachable through the engine's restricted require().
use ee_data::content::{text_extension, Content};
use ee_sim::{
    ai::{llm::ReplyReplay, lua_host::module_name, manifest::Entry, names_db, Inputs, LuaModules},
    tech::civ_file::Civilization,
    units::tick_driver::offline::Scripts,
    World,
};
use std::{cell::RefCell, collections::BTreeMap, fs, io, path::Path};

const AI_TABLES: [&str; 2] = ["dbobjects", "dbtechtree"];

pub struct ScriptsData {
    names: RefCell<Content>,
    modules: BTreeMap<String, Vec<u8>>,
    // Native setup admits already-started managers. Their civilization and
    // upgrades come from the player chunk, with no startup file request.
    civilizations: BTreeMap<Vec<u8>, Civilization>,
}

fn collect(folder: &Path, prefix: &str, modules: &mut BTreeMap<String, Vec<u8>>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else { continue };
        let metadata = fs::symlink_metadata(entry.path())?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
        }
        if metadata.is_dir() {
            let module = format!("{prefix}{name}");
            if !name.contains('.') && module_name(module.as_bytes()) {
                collect(&entry.path(), &format!("{module}."), modules)?;
            }
        } else if metadata.is_file() {
            let Some((stem, extension)) = name.rsplit_once('.') else { continue };
            if extension.eq_ignore_ascii_case("lua")
                && !stem.contains('.')
                && module_name(format!("{prefix}{stem}").as_bytes())
            {
                let path = format!("ai\\{}{name}", prefix.replace('.', "\\"));
                modules.insert(path, fs::read(entry.path())?);
            }
        }
    }
    Ok(())
}

impl ScriptsData {
    pub fn read(root: &Path, engines: &[Entry]) -> io::Result<Self> {
        let mut modules = BTreeMap::new();
        collect(&root.join("ai"), "", &mut modules)?;
        for entry in engines {
            if !module_name(&entry.script) {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid AI script name"));
            }
            let name = String::from_utf8_lossy(&entry.script).replace('.', "\\");
            let path = format!("ai\\{name}.lua");
            if !modules.keys().any(|module| module.eq_ignore_ascii_case(&path)) {
                return Err(io::Error::new(io::ErrorKind::NotFound, path));
            }
        }
        // The connected loader publishes these names before Lua starts.
        // Freeze the epoch layout too, since it determines technology keys.
        let mut files = BTreeMap::new();
        for table in ["epochs", "dbobjects", "dbtechtree"] {
            let extension = text_extension(table.as_bytes()).expect("AI database table");
            files.insert(table, fs::read(root.join("db").join(format!("{table}{extension}")))?);
        }
        let mut names = Content::new(Box::new(move |table| files.remove(table)));
        for table in AI_TABLES {
            names.ids(table).map_err(|e| {
                io::Error::new(io::ErrorKind::InvalidData, format!("{table}: {}", String::from_utf8_lossy(&e.text)))
            })?;
        }
        Ok(Self { names: RefCell::new(names), modules, civilizations: BTreeMap::new() })
    }

    /// The seed comes from chunk 2. Lua runs module initialization on the
    /// per-seat stream before replacing it with the saved EELM stream.
    pub fn install(&self, world: &mut World, seed: u32) {
        let mut modules = LuaModules::default();
        for (name, bytes) in &self.modules {
            modules.insert(name.clone(), Some(bytes.clone()));
        }
        for table in AI_TABLES {
            names_db::capture(world.ai_session(), &mut self.names.borrow_mut(), table.as_bytes());
        }
        world.set_ai_seed(seed);
        world.ai_session().configure(Inputs::default());
        world.ai_session().configure_modules(modules);
    }

    pub fn scripts<'a>(&'a self, catalog: &'a [Entry], replies: &'a mut ReplyReplay) -> Scripts<'a> {
        Scripts { catalog, civilizations: &self.civilizations, replies }
    }
}

#[test]
fn saved_micro_loads_nested_modules_before_restoring_the_seat_rng() {
    use ee_sim::{
        ai::{
            lua_value::{self, OwnedKey, Value},
            next_game::{self, schedule},
            next_save, units_bind, units_save, CpHandle,
        },
        ids::PlayerId,
        units::{
            physics_save::EeUnitsPhysicsSaved,
            player_body::game::PlayerRetirement,
            tick_driver::offline::{self, ComputerSeat, Roster, Seat},
            world_save::SavedSchedule,
        },
        world::game_hooks::WorldStore,
    };
    use std::sync::Arc;

    let root = std::env::temp_dir().join(format!("ee_native_ai_{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::create_dir_all(root.join("ai/lib")).unwrap();
    fs::write(root.join("ai/lib/roll.lua"), b"return ai.random(65536)").unwrap();
    fs::write(
        root.join("ai/saved.lua"),
        br#"
        local opened = require("lib.roll")
        return { step = function() return {} end,
                 micro = function(_, m)
                     m.opened = opened
                     m.resumed = ai.random(65536)
                     m.count = m.count + 1
                 end }
    "#,
    )
    .unwrap();
    // The archive names a different script from the current manifest.
    let catalog = [Entry { id: b"probe".to_vec(), script: b"main".to_vec(), ..Default::default() }];
    assert_eq!(ScriptsData::read(&root, &catalog).err().unwrap().kind(), io::ErrorKind::NotFound);
    fs::write(root.join("ai/main.lua"), b"error('wrong script')").unwrap();
    fs::create_dir(root.join("db")).unwrap();
    fs::write(root.join("db/epochs.yaml"), b"records:\n  - id: stone_age\n    slots: 2\n").unwrap();
    fs::write(root.join("db/dbobjects.csv"), b"#rows 1\nrow,id\n0,scout\n").unwrap();
    fs::write(root.join("db/dbtechtree.csv"), b"epoch,row,id\nmissing,1,tracking\n").unwrap();
    assert_eq!(ScriptsData::read(&root, &catalog).err().unwrap().kind(), io::ErrorKind::InvalidData);
    fs::write(root.join("db/dbtechtree.csv"), b"epoch,row,id\nstone_age,1,tracking\n").unwrap();
    let data = ScriptsData::read(&root, &catalog).unwrap();
    fs::remove_dir_all(root).unwrap();

    let mut world = World::new();
    let seed = 0xabc12345;
    data.install(&mut world, seed);
    assert_eq!(names_db::class_name(world.ai_session(), 0), b"scout");
    assert_eq!(names_db::tech_by_name(world.ai_session(), b"tracking"), 1001);
    let id = PlayerId::new(2).unwrap();
    let computer = ComputerSeat { started: true, active: true, next_population_time: i32::MAX, ..Default::default() };
    Roster { seats: vec![Seat::human(PlayerId::new(1).unwrap()), Seat::computer(id, computer)], teams: vec![] }
        .install(&mut world)
        .unwrap();
    let tree = world.tech_mut().new_tree();
    world.tech_mut().prepare_epoch(tree, 0);
    world.tech_mut().finish_database(tree, 1);
    world.player_mut(id).unwrap().objects.mTechnologies = Some(tree);
    world.set_standalone_rate(2, 1.);
    let later = SavedSchedule { next_player: 0, next_time: 10000 };
    schedule::restore_installed_players(&mut world, later).unwrap();
    let player = world.player_handle(id);
    let cp = CpHandle::from(player);
    assert!(units_bind::units_load(&mut world, cp, &units_save::encode(&Default::default())));
    let store = Arc::new(WorldStore::new(world));
    store.update(|sim_world| next_game::next_state_set_ai(store.as_ref(), cp, b"probe", sim_world));
    let mut memory = b"EELM\x01".to_vec();
    memory.extend(17u64.to_le_bytes());
    let key = |name: &str| OwnedKey::Str(name.as_bytes().to_vec());
    lua_value::encode(&Value::Map(vec![(key("count"), Value::Int(41))]), &mut memory);
    let saved = next_save::NextSave { started: true, script: b"saved".to_vec(), memory, ..Default::default() };
    assert!(store.update(|sim_world| next_game::next_load(store.as_ref(), cp, &next_save::encode(&saved), sim_world)));
    store.update(|w| w.install_legacy_physics(EeUnitsPhysicsSaved { mTicksToProcess: 1, ..w.saved_physics() }));
    let mut replies = ReplyReplay::default();
    let input = offline::Inputs { scripts: Some(data.scripts(&catalog, &mut replies)), ..Default::default() };
    assert!(offline::advance(&store, input).unwrap().is_some());
    replies.finish().unwrap();
    assert_eq!(store.inspect(schedule::snapshot), later);
    let mut bytes = Vec::new();
    assert!(store.inspect(|sim_world| next_game::next_save(store.as_ref(), cp, &mut bytes, sim_world)));
    let mut retirement = Some(PlayerRetirement::reset_scripts(player));
    while let Some(step) = retirement {
        retirement = store
            .update(|sim_world| step.advance(sim_world).continue_value().unwrap().resume(store.as_ref(), sim_world));
    }
    let saved = next_save::decode(&bytes, 0).unwrap();
    assert!(!saved.failed);
    let mut at = 13;
    let Value::Map(fields) = lua_value::decode(&saved.memory, &mut at).unwrap() else { panic!("expected Lua memory") };
    let draw = |mut s| Value::Int(1 + (lua_value::splitmix(&mut s) % 65536) as i64);
    assert!(fields.contains(&(key("opened"), draw(lua_value::seed(seed, 2)))));
    assert!(fields.contains(&(key("resumed"), draw(17))));
    assert!(fields.contains(&(key("count"), Value::Int(42))));
}
