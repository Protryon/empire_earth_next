use super::*;
use std::collections::HashMap;

/// `pow2` equals the `powi` it replaced wherever that was exact, and the hex scan's `f32` everywhere.
#[test]
#[allow(clippy::disallowed_methods)] // the comparison with the replaced call
fn pow2_equals_the_old_powi() {
    for e in -1200..1200 {
        let old = 2f64.powi(e);
        if e >= -1023 {
            assert_eq!(pow2(e).to_bits(), old.to_bits(), "{e}");
        }
        for m in [1u64, 0xabc, (1 << 60) - 1] {
            assert_eq!((m as f64 * pow2(e)) as f32, (m as f64 * old) as f32, "{e} {m}");
        }
    }
}

/// Files by name, and the draws as a log (`draw_float` returns the midpoint).
#[derive(Default)]
struct TestHost {
    files: HashMap<Vec<u8>, Vec<u8>>,
    draws: Vec<String>,
    /// `draw_long`'s answer, clamped to the range (`minimum` when unset)
    long_answer: Option<i32>,
}

impl ScriptHost for TestHost {
    fn read(&mut self, name: &[u8]) -> Option<Vec<u8>> {
        self.files.get(name).cloned()
    }
    fn draw_long(&mut self, minimum: i32, maximum: i32) -> i32 {
        self.draws.push(format!("L{minimum},{maximum}"));
        self.long_answer.map_or(minimum, |a| a.clamp(minimum, maximum))
    }
    fn draw_float(&mut self, minimum: f32, maximum: f32) -> f32 {
        self.draws.push(format!("F{minimum},{maximum}"));
        (minimum + maximum) * 0.5
    }
}

fn run(host: &mut TestHost, script: &str) -> (EeRmapScriptScalars, [[u32; 2]; 7], ScriptLists) {
    host.files.insert(b"main".to_vec(), script.as_bytes().to_vec());
    let tables = ScriptTables {
        units: vec![(b"Villager".to_vec(), 1), (b"TownCenter".to_vec(), 4), (b"Wall".to_vec(), 1)],
        terrains: vec![(b"Grass".to_vec(), 7)],
        cliffs: vec![(b"RockCliff".to_vec(), 3)],
    };
    let mut s = EeRmapScriptScalars { map_size: 2, start_epoch: 1, player_count: 4, ..Default::default() };
    let mut spacing = [[9; 2]; 7];
    let lists = read_script(host, &tables, &mut s, &mut spacing, b"main");
    (s, spacing, lists)
}

#[test]
fn scanf_numbers() {
    assert_eq!(scan_long(b"42"), Some(42));
    assert_eq!(scan_long(b"-7abc"), Some(-7));
    assert_eq!(scan_long(b"+3"), Some(3));
    assert_eq!(scan_long(b"0xFFFFFFFF"), Some(0));
    assert_eq!(scan_long(b"abc"), None);
    assert_eq!(scan_long(b"-"), None);
    assert_eq!(scan_long(b"4294967297"), Some(1));
    assert_eq!(scan_float(b".76"), Some(0.76));
    assert_eq!(scan_float(b"75.0"), Some(75.0));
    assert_eq!(scan_float(b"5."), Some(5.0));
    assert_eq!(scan_float(b"-2.5e1x"), Some(-25.0));
    assert_eq!(scan_float(b"1e"), Some(1.0));
    assert_eq!(scan_float(b"0xFFFFFFFF"), Some(4_294_967_296.0));
    assert_eq!(scan_float(b"0x1.8p1"), Some(3.0));
    assert_eq!(scan_float(b"inf"), Some(f32::INFINITY));
    assert!(scan_float(b"nan").unwrap().is_nan());
    assert_eq!(scan_float(b"."), None);
    assert_eq!(scan_float(b"x"), None);
    assert_eq!(float_to_long(3.9), 3);
    assert_eq!(float_to_long(-3.9), -3);
    assert_eq!(float_to_long(f32::NAN), i32::MIN);
    assert_eq!(float_to_long(3e9), i32::MIN);
}

#[test]
fn defaults_and_rescaling() {
    let mut host = TestHost::default();
    let (s, spacing, lists) = run(&mut host, "");
    assert_eq!(spacing, [[0, u32::MAX as u32]; 7]);
    assert_eq!(s.elevation_unit, 1.0 / 30.0);
    assert_eq!(s.flat_elevation, (0.0 + 10.0) * (1.0f32 / 30.0));
    assert_eq!(s.shallows_elevation, (-1.0f32 + 10.0) * (1.0f32 / 30.0) - 0.00001);
    assert_eq!(s.max_tree_elevation, 30.0 * (1.0f32 / 30.0));
    assert_eq!(s.resource_terrain_texture, [-1; 7]);
    assert_eq!(s.max_angle_between_team_members, 360.0);
    assert!(s.filter_height_map);
    assert_eq!(lists, ScriptLists::default());
    assert!(host.draws.is_empty());
}

#[test]
fn attributes_defines_and_includes() {
    let mut host = TestHost::default();
    host.files.insert(
        b"inc".to_vec(),
        b"#define (kLand, Between(.5, .7))\n#define (kOnce, 1)\n#define (kOnce, 2)\nPercentLand kLand\n".to_vec(),
    );
    let script = "// a comment line\n\
        #include \"inc\"\n\
        MaxIntElevation 40\n\
        NumMoons kOnce\n\
        MaxAngleBetweenTeamMembers 90\n\
        PlaceUnit (TownCenter, 3, -2, 45)\n\
        PlaceWorldUnitInRing (Villager, 1, 1)\n\
        PlaceWall (Wall, 5, 1, -4, 6)\n\
        DeclareRandomMapTerrain (Grass, 11)\n\
        DeclareRandomMapTerrain (Grass, 12)\n\
        RandomMapTerrainRange (Grass, -10, -9, 99)\n\
        TerrainRegion (0, 50, Grass)\n\
        TerrainRegion (0, 50, 8)\n\
        DefineForest (5, 2, 0, 1)\n\
        DefineForest (6, 2)\n\
        AvailableForests (6, 5, 5)\n\
        ResourcePlacementLimit (Gold, 3, 4)\n\
        ResourcePerPlayer (Iron, 2)\n\
        ResourcePerPlayer (-1, 2)\n\
        DefineHerd (1, Villager, 9, 2, 3)\n\
        HerdPerPlayer (1, 2)\n\
        RandomHerdPerNeutral (1)\n\
        PlaceResourceInRing (Fish, 1, 2)\n\
        PlaceResourceInRing (7, 1, 2)\n\
        MapCharacteristics (WaterlessMap, EarthMap)\n\
        CliffTexture RockCliff\n\
        AvailableAnimals (1, 2)\n\
        UseMapGenerator \"Default\"\n";
    let (s, spacing, l) = run(&mut host, script);
    assert_eq!(host.draws, ["F0.5,0.7"]);
    assert_eq!(s.percent_land, 0.6);
    assert_eq!(s.max_int_elevation, 40);
    assert_eq!(s.num_moons, 1);
    assert_eq!(s.max_angle_between_team_members, 90.0 * DEGREES);
    assert_eq!(s.map_characteristics.bits(), 10);
    assert_eq!(s.cliff_texture, 3);
    assert_eq!(s.resource_per_player[6], 2);
    assert_eq!(spacing[1], [9, 16]);
    assert_eq!(l.features.len(), 2);
    assert_eq!((l.features[0].unit_type, l.features[0].x, l.features[0].y), (1, 3.0, -2.0));
    assert_eq!(l.features[0].angle, 45.0 * DEGREES);
    assert!(l.features[1].is_world_unit && l.features[1].in_ring && l.features[1].angle == PI);
    assert_eq!(l.walls, [EeRmapScriptWall { unit_type: 2, start_x: 5, start_y: 1, end_x: -4, end_y: 6 }]);
    assert_eq!(l.terrains.len(), 1);
    assert_eq!(&l.terrains[0].textures[..3], &[99, 99, 11]);
    assert_eq!(l.regions, [EeRmapScriptRegion { from: 0, to: 50, terrain: 0 }]);
    assert_eq!(l.forests.len(), 1);
    assert_eq!(l.forest_trees, [0, 1]);
    assert_eq!(l.tree_types, [0, 0]);
    assert_eq!(l.kinds, [EeRmapScriptKind { id: 1, unit_type: 0, area: 9, minimum: 2, maximum: 3 }]);
    assert_eq!(l.slots.len(), 3);
    assert!(l.slots[0].per_player && !l.slots[2].per_player && l.slots[2].random_kind);
    assert_eq!(l.rules, [EeRmapScriptRule { kind: MapObject::Fish, minimum: 1, maximum: 2 }]);
    assert_eq!(l.animals, [1, 2]);
    // the town centre (size 4) at (3, -2) and the wall from (-4, 1) to (5, 6)
    assert_eq!(l.flat_area, [6.0, -4.0, -2.0, 7.0]);
    let scale = 1.0f32 / 50.0;
    assert_eq!(s.elevation_unit, scale);
}

#[test]
fn conditions_and_expressions() {
    let mut host = TestHost { long_answer: Some(30), ..Default::default() };
    let script = "#if EQ($PlayerCount, 4)\nNumMoons 1\n#elif 1\nNumMoons 2\n#else\nNumMoons 3\n#endif\n\
        #if 0\nMoonSize 1\n#if 1\nMoonSize 2\n#endif\n#elif PERCENT(50)\nMoonSize 3\n#endif\n\
        #if DEFINED(Gold)\nMoonResources OneOf(4, 5, 6)\n#endif\n\
        #if NOTDEFINED(Gold)\nRiverWidth 9\n#endif\n\
        #if AND(1, 0)\nWaterBorder 1\n#else\nWaterBorder Between(2, 8)\n#endif\n\
        ShallowsWidth OneOf(x, 7)\n\
        #endif\n#endif\n#else\nMaxLoopCount\n";
    let (s, _, _) = run(&mut host, script);
    assert_eq!(s.num_moons, 1);
    assert_eq!(s.moon_size, 3);
    assert_eq!(host.draws, ["L0,99", "L0,2", "L2,8", "L0,1"]);
    assert_eq!(s.moon_resources, 6);
    assert_eq!(s.river_width, 0);
    assert_eq!(s.water_border, 8);
    assert_eq!(s.shallows_width, 7);
    // a bare attribute reads an empty list: 0
    assert_eq!(s.max_loop_count, 0);
}

#[test]
fn fgets_lines() {
    let mut host = TestHost::default();
    let mut script = vec![b' '; 600];
    script[..10].copy_from_slice(b"NumMoons 5");
    script[511..519].copy_from_slice(b"MoonSize");
    script.extend_from_slice(b" 7\nMoon\0Resources 9\n");
    host.files.insert(b"main".to_vec(), script);
    let tables = ScriptTables::default();
    let mut s = EeRmapScriptScalars::default();
    let mut spacing = [[0; 2]; 7];
    read_script(&mut host, &tables, &mut s, &mut spacing, b"main");
    assert_eq!(s.num_moons, 5);
    assert_eq!(s.moon_size, 7);
    assert_eq!(s.moon_resources, 5);
}
