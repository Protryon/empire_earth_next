//! Build standalone content from the same data directory used by EE-SIM.
mod native_ai;
mod native_geometry;
use ee_data::tables::SimulationData;
use ee_sim::{
    ai::{json, manifest},
    units::{script::UnitScripts, world_save},
    World,
};
pub use native_ai::ScriptsData;
use std::sync::Arc;

/// Simulation assets shared by native replay, offline saves and the browser worker.
/// The caller supplies an installed, validated Data directory or its in-memory equivalent.
pub struct Catalog {
    pub ai: ScriptsData,
    pub objects: world_save::NativeCatalog,
    pub tech: world_save::NativeTechnologies,
    rows: ee_data::saved_rows::Rows,
    events: Vec<u8>,
    effects: Vec<u8>,
    area_effects: Vec<u8>,
    calamities: Vec<u8>,
    graphics: world_save::NativeGraphics,
    graphic_effects: Vec<u8>,
    pub engines: Vec<manifest::Entry>,
    pub data: Arc<SimulationData>,
    families: Vec<u8>,
    sets: Vec<u8>,
    scripts: UnitScripts,
    powers: Vec<u8>,
    categories: Vec<u8>,
}

impl Catalog {
    /// Build a private simulation world with fresh runtime state and the installed tables.
    pub fn world(&self) -> World {
        use ee_sim::tech::civ::CivDatabase;
        let mut world = World::new();
        world.install_data(self.data.clone());
        world.install_native_graphics(&self.graphics).unwrap();
        // Match the default effect detail of the reference EE-SIM session.
        world.shared.graphic_effects.set_detail(2);
        world.install_native_calamity_templates(&self.calamities, &self.graphic_effects).unwrap();
        world.install_native_area_templates(&self.area_effects).unwrap();
        ee_sim::scenario::event::EvTable::from_compiled(&self.events, &self.effects)
            .unwrap()
            .install_in(world.tech_mut());
        let mut world = self
            .objects
            .build_world_from_templates(world, &self.tech, &self.families, &self.sets, &self.scripts)
            .unwrap();
        world.tech_mut().set_rows(self.rows.clone());
        let price = &self.data.rules.civ_builder.powers_cost;
        let cost = if price.world_row < 0 {
            price.long
        } else {
            let entry = self.data.world_entry(price.world_row as u32).unwrap();
            match price.world_value {
                0 => entry.float_value as i32,
                1 => entry.float_value2 as i32,
                2 => entry.long_value,
                _ => entry.long_value2 as i32,
            }
        };
        assert_eq!(CivDatabase::Powers.install(world.tech_mut(), &self.powers), Ok(()));
        let categories = CivDatabase::categories(cost, &self.data.rules, &[]);
        assert_eq!(categories.install(world.tech_mut(), &self.categories), Ok(()));
        assert_eq!(world.tech().epoch_count(), self.tech.epochs());
        assert_eq!(world.unit_classes().iter().count(), self.objects.class_count());
        assert_eq!(world.unit_classes().sorted_types().len(), self.objects.class_count());
        #[cfg(test)]
        {
            use ee_sim::units::script;
            let citizen = world.class(ee_sim::ids::ClassId::new(32)).unwrap();
            assert_eq!(citizen.ai_script_name_str(), "Citizen");
            assert!(citizen.links.behavior.is_some());
            let model = world.graphics().fields(citizen.links.model).unwrap();
            assert!(model.frame_counts.iter().any(|&frames| frames > 1));
            assert!(world.class(ee_sim::ids::ClassId::new(10)).unwrap().fields.is_human);
            assert!(script::class_action(&world, citizen, script::action_id(b"Idle")).is_some());
            assert_eq!(world.unit_classes().damage_factor(ee_sim::ids::FamilyId::default(), 3), 1.);
        }
        world
    }
}

impl Catalog {
    /// Read the trusted installation once. Save bytes are handled separately by NativeSession.
    pub fn read(root: &std::path::Path) -> Self {
        Self::load(root, None)
    }

    /// Restore a game with the tables and mod settings that initialized its UI.
    /// The game keeps its button rows alive. Their keys must be in place when
    /// the class and technology loaders bind portraits and production commands.
    pub fn for_game(root: &std::path::Path, tables: &SimulationData) -> Self {
        let mut data = tables.clone();
        // Graphics belong to the old world. The private checkpoint world
        // installs a new graphics table before it resolves the class links.
        data.media.clear();
        for (_, media) in &mut data.animals {
            *media = 0;
        }
        Self::load(root, Some(data))
    }

    fn load(root: &std::path::Path, tables: Option<SimulationData>) -> Self {
        use ee_data::{
            content::{text_extension, Content},
            spec::find_table,
        };
        let ai = root.join("ai");
        let document = std::fs::read(ai.join("ais.json")).unwrap();
        let manifest =
            manifest::read(json::parse(&document, serde_json::from_slice), b"Data/ai/ais.json", &mut |module| {
                let module = std::str::from_utf8(module).unwrap().replace('.', "/");
                ai.join(module).with_extension("lua").is_file()
            });
        assert!(manifest.listed && !manifest.entries.is_empty());
        let db = root.join("db");
        let mut content = Content::new(Box::new(move |name| {
            let extension = text_extension(name.as_bytes())?;
            std::fs::read(db.join(format!("{name}{extension}"))).ok()
        }));
        let rows = ee_data::saved_rows::Rows::of(&mut content).expect("native catalog row ids");
        let mut compile = |name: &[u8]| content.compile(find_table(name).unwrap()).unwrap();
        let objects = world_save::NativeCatalog::decode(&compile(b"dbobjects")).unwrap();
        let tech = world_save::NativeTechnologies::decode(&compile(b"dbtechtree")).unwrap();
        let calamities = compile(b"dbcalamity");
        let graphics = compile(b"dbgraphics");
        let sound_rows = compile(b"dbsounds");
        let graphic_effects = compile(b"dbgfxeffects");
        let area_effects = compile(b"dbareaeffect");
        let events = compile(b"dbevents");
        let effects = compile(b"dbeffects");
        let families = compile(b"dbfamily");
        let sets = compile(b"dbunitset");
        let powers = compile(b"dbcivpowers");
        let categories = compile(b"dbcivilization");
        let data = if let Some(tables) = tables {
            tables
        } else {
            let mut data = SimulationData::default();
            data.install_world_entries(&compile(b"dbworld")).unwrap();
            data.install_targeting(&compile(b"dbaiunittargeting")).unwrap();
            data.install_hit_factors(&compile(b"dbweapontohit")).unwrap();
            data.install_class_inputs(&compile(b"dbunitbehavior"), &compile(b"dbupgrade"), &compile(b"dbanimals"))
                .unwrap();
            data.install_computer_inputs(
                &compile(b"dbcpbehavior"),
                &std::fs::read(root.join("db/gameoptions.yaml")).unwrap(),
            )
            .unwrap();
            data.install_game_variants(&compile(b"dbgamevariant")).unwrap();
            data.rules.load(&mut content).unwrap();
            data
        };
        let data = Arc::new(data);
        let mut scripts = UnitScripts::default();
        #[cfg(test)]
        {
            assert_eq!(
                objects.build_world(&tech, data.clone(), &families, &sets, &scripts).err(),
                Some("missing unit script")
            );
        }
        for entry in std::fs::read_dir(root.join("Unit AI Scripts")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("tai")) {
                scripts
                    .insert(path.file_stem().unwrap().to_str().unwrap().as_bytes(), std::fs::read(&path).unwrap())
                    .unwrap();
            }
        }
        #[cfg(test)]
        {
            // The first non-empty set includes itself. Reject before any
            // membership lookup can follow the recursive chain.
            let mut bad = sets.clone();
            let link = 4
                + std::mem::size_of::<ee_sim::app::unit_sets::DbUnitSet>()
                + std::mem::offset_of!(ee_sim::app::unit_sets::DbUnitSet, included_set);
            bad[link..link + 4].copy_from_slice(&1i32.to_le_bytes());
            assert_eq!(
                objects.build_world(&tech, data.clone(), &families, &bad, &scripts).err(),
                Some("cyclic native unit set")
            );
        }
        Catalog {
            ai: ScriptsData::read(root, &manifest.entries).unwrap(),
            objects,
            tech,
            rows,
            events,
            effects,
            area_effects,
            calamities,
            graphics: native_geometry::read(root, &graphics, &sound_rows),
            graphic_effects,
            engines: manifest.entries,
            data,
            families,
            sets,
            scripts,
            powers,
            categories,
        }
    }
}

#[test]
fn installed_tables_and_scripts_build_a_world() {
    let Some(root) = std::env::var_os("EE_SIM_DATA_ROOT") else { return };
    Catalog::read(std::path::Path::new(&root)).world();
}
