//! `fill.rs` replayed against the unmodified C++ (`golden_fill.txt`, see golden_fill.rs): every frame's world is
//! rebuilt from records in a simulation world. The replay runs `fill_unit_fields` and `fill_object_fields` for every render unit and
//! object the C++'s `FillUnit` / `FillObject` filled, over a host answering what the driver's stand-in world
//! answered. Each entry starts from its pool slot's previous dump (the fill keeps the stale members the original kept)
//! and must end equal to the C++'s, member for member, with its health bars, name, selected and pointed-at lists and
//! debug label.
#![allow(clippy::too_many_lines)]

use ee_sim::game_ids::ResourceType;
use ee_sim::ids::FamilyId;
use ee_sim::unit_ids::{EEUnitActionID, EEUnitCategory};
use std::collections::BTreeMap;

use ee_base::math::types::GeTransformation;
use ee_sim::ids::{ClassId, PlayerHandle, TechnologyId, UnitClassHandle, UnitId};
use ee_sim::world::unit::Unit;
use ee_sim::world::UnitView;

use crate::frame::fill::{fill_object_fields, fill_unit_fields, EeGfxFillFrame, FillHost};
use crate::frame::render_lists::{RenderObject, RenderUnit};
use crate::gfx::effect_reads::Gobj;
use crate::gfx::effects::EeGfxColor;

const GOLDEN: &str = include_str!("golden_fill.txt");

/// The driver also gave its units 6010, which names no action. A unit can't hold it any more, so the replay puts in one
/// that the game knows, for the unit and for what the C++ copied of it. The fill only asks for the dead one (6003).
fn known_action(number: i64) -> EEUnitActionID {
    if number == 6010 {
        EEUnitActionID::kActionFadingOutInSpace
    } else {
        EEUnitActionID::from_id(number as u32).expect("a known action")
    }
}

fn hex(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s.trim_end_matches(']'), 16).expect("a hex word"))
}

fn num<T: std::str::FromStr>(s: &str, prefix: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    s.strip_prefix(prefix).unwrap_or(s).trim_end_matches(']').parse().expect("a number")
}

// ---- registered class and upgrade records

pub(crate) type FClass = ee_sim::world::unit_class::UnitClass;
pub(crate) type FStats = ee_sim::world::unit_class_upgrade::UnitClassUpgrade;

// ---- the golden's tables and frames

#[derive(Clone, Default)]
struct KClass {
    category: EEUnitCategory,
    tile: i32,
    family: FamilyId,
    kind: ClassId,
    selection: f32,
    scale: f32,
    shadow: f32,
    l170: f32,
    ground: f32,
    tree: bool,
    flare: bool,
    obstacle: bool,
    faces: bool,
    land: bool,
    scaffolding: i64,
}

#[derive(Clone, Default)]
struct KStats {
    scale: f32,
    range: f32,
    max: i32,
    power: i32,
    model: u64,
    name: String,
}

#[derive(Clone, Default)]
struct KPlayer {
    color: [f32; 3],
    enemies: [u32; 4],
    human: bool,
    unchanged: bool,
    civ: String,
    name: String,
}

/// A unit's W line (and a complex unit's tail).
#[derive(Clone, Default)]
struct KUnit {
    id: u32,
    class: usize,
    stats: usize,
    player: usize,
    tile: (i32, i32),
    resource: (u32, i32),
    hp: i32,
    editor: bool,
    hidden: u8,
    complex: Option<KComplex>,
}

#[derive(Clone, Default)]
struct KComplex {
    transform: [[f32; 4]; 4],
    scale: f32,
    frame: u32,
    tinted: bool,
    color: [f32; 3],
    built: bool,
    foundation: bool,
    open: f32,
    fraction: f32,
    goal: i64,
    turrets: Vec<f32>,
    orbitals: usize,
    wheels: usize,
    cargo: Vec<u32>,
    power: i32,
    research: i32,
    production: i32,
    next_frame: i32,
    command: Option<EEUnitActionID>,
    animation: u32,
    effects: Vec<(i64, u32)>,
    previous: i64,
    next: i64,
    side: bool,
    waypoint: Option<[f32; 3]>,
}

#[derive(Default)]
struct KFrame {
    free: bool,
    skip: bool,
    music: bool,
    spheres: bool,
    sea: f32,
    current: usize,
    camera: [[f32; 4]; 4],
    units: Vec<KUnit>,
    tiles: Vec<((i32, i32), u32, Vec<u32>)>,
    viewed: i64,
    selected_viewed: i64,
    group: Vec<u32>,
    pointed: i64,
    rect: Vec<u32>,
    sway: u32,
    entries: Vec<Vec<String>>,
    objects: Vec<Vec<String>>,
    selected_units: Vec<usize>,
    selected_objects: Vec<usize>,
    selected_unit: i64,
    debug_unit: i64,
    debug_text: String,
}

struct Golden {
    model_frames: Vec<u64>,
    object_model0: Vec<usize>,
    /// the graphic objects, in the driver's numbers
    graphics: Vec<Gobj>,
    classes: Vec<KClass>,
    stats: Vec<KStats>,
    players: Vec<KPlayer>,
    frames: Vec<KFrame>,
}

fn quoted(t: &[&str], at: usize) -> (String, usize) {
    // a 'quoted' token (no spaces in the golden's names)
    (t[at].trim_matches('\'').to_string(), at + 1)
}

fn parse() -> Golden {
    let mut g = Golden {
        model_frames: vec![],
        object_model0: vec![],
        graphics: vec![],
        classes: vec![],
        stats: vec![],
        players: vec![],
        frames: vec![],
    };
    let mut cur: Option<KFrame> = None;
    let mut pending = KFrame::default();
    for line in GOLDEN.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        let Some(&head) = t.first() else { continue };
        if head.starts_with("MO") {
            g.model_frames.push(t[1].parse().unwrap());
        } else if head.starts_with("OB") {
            g.object_model0.push(num(t[1], "m"));
        } else if head.starts_with('K') {
            let f = t[10].as_bytes();
            g.classes.push(KClass {
                category: EEUnitCategory::from_id(t[1].parse().unwrap()).unwrap(),
                tile: t[2].parse().unwrap(),
                family: FamilyId::new(t[3].parse().unwrap()),
                kind: ClassId::new(t[4].parse().unwrap()),
                selection: hex(t[5]),
                scale: hex(t[6]),
                shadow: hex(t[7]),
                l170: hex(t[8]),
                ground: hex(t[9]),
                tree: f[0] == b'1',
                flare: f[1] == b'1',
                obstacle: f[2] == b'1',
                faces: f[3] == b'1',
                land: f[4] == b'1',
                scaffolding: t[11].parse().unwrap(),
            });
        } else if head.starts_with('Q') {
            g.stats.push(KStats {
                scale: hex(t[1]),
                range: hex(t[2]),
                max: t[3].parse().unwrap(),
                power: t[4].parse().unwrap(),
                model: num(t[5], "o"),
                name: t[6].trim_matches('\'').to_string(),
            });
        } else if head.starts_with("PL") {
            g.players.push(KPlayer {
                color: [hex(t[1]), hex(t[2]), hex(t[3])],
                enemies: [t[5].parse().unwrap(), t[6].parse().unwrap(), t[7].parse().unwrap(), t[8].parse().unwrap()],
                human: t[9] == "h1",
                unchanged: t[10] == "u1",
                civ: t[11].trim_matches('\'').to_string(),
                name: t[12].trim_matches('\'').to_string(),
            });
        } else if head == "SEL" {
            pending.viewed = num(t[1], "v");
            pending.selected_viewed = num(t[2], "sv");
            pending.group = t[4..].iter().map(|s| s.parse().unwrap()).collect();
        } else if head == "E" {
            if let Some(f) = cur.take() {
                g.frames.push(f);
            }
            let mut f = std::mem::take(&mut pending);
            f.free = t[1] == "free1";
            f.music = t[3] == "music1";
            f.spheres = t[4] != "spheres0";
            f.skip = t[6] == "skip1";
            f.sea = hex(&t[10][3..]);
            f.current = num(t[14], "current");
            cur = Some(f);
        } else if head == "CAM" {
            let f = cur.as_mut().unwrap();
            for i in 0..16 {
                f.camera[i / 4][i % 4] = hex(t[1 + i]);
            }
        } else if head.starts_with('W') {
            cur.as_mut().unwrap().units.push(parse_unit(&t));
        } else if let Some(at) = head.strip_prefix('T') {
            let (x, y) = at.split_once(',').unwrap();
            let count = if t[2] == "s1" {
                2
            } else if t[1] == "v1" {
                1
            } else {
                0
            };
            let ids = t[4..].iter().map(|s| s.parse().unwrap()).collect();
            cur.as_mut().unwrap().tiles.push(((x.parse().unwrap(), y.parse().unwrap()), count, ids));
        } else if head.starts_with('F') && head[1..].chars().all(|c| c.is_ascii_digit()) {
            let f = cur.as_mut().unwrap();
            f.pointed = t.iter().find_map(|s| s.strip_prefix("picked").map(|v| v.parse().unwrap())).unwrap_or(-1);
        } else if head.starts_with('U') && head[1..].chars().all(|c| c.is_ascii_digit()) {
            cur.as_mut().unwrap().entries.push(t.iter().map(|s| s.to_string()).collect());
        } else if head.starts_with('S') && head[1..].chars().all(|c| c.is_ascii_digit()) {
            cur.as_mut().unwrap().objects.push(t.iter().map(|s| s.to_string()).collect());
        } else if head == "SU" {
            cur.as_mut().unwrap().selected_units = t[1..].iter().map(|s| s.parse().unwrap()).collect();
        } else if head == "SO" {
            cur.as_mut().unwrap().selected_objects = t[1..].iter().map(|s| s.parse().unwrap()).collect();
        } else if head == "X" {
            let f = cur.as_mut().unwrap();
            f.selected_unit = t[1].parse().unwrap();
            f.debug_unit = t[3].parse().unwrap();
            let (text, at) = quoted(&t, 4);
            f.debug_text = text;
            let sway = t.iter().position(|s| *s == "sway").unwrap();
            f.rect = t[at + 1..sway].iter().map(|s| s.parse().unwrap()).collect();
            f.sway = u32::from_str_radix(t[sway + 1], 16).unwrap();
        }
    }
    if let Some(f) = cur {
        g.frames.push(f);
    }
    g.graphics = graphics(g.object_model0.len());
    g
}

fn parse_unit(t: &[&str]) -> KUnit {
    let (x, y) = t[4][1..].split_once(',').unwrap();
    let (kind, amount) = t[5][1..].split_once(',').unwrap();
    let mut u = KUnit {
        id: num(t[0], "W"),
        class: num(t[1], "c"),
        stats: num(t[2], "s"),
        player: num(t[3], "p"),
        tile: (x.parse().unwrap(), y.parse().unwrap()),
        resource: (kind.parse().unwrap(), amount.parse().unwrap()),
        hp: num(t[6], "hp"),
        editor: t[7] == "e1",
        hidden: num(t[8], "h"),
        complex: None,
    };
    if t.len() > 12 && t[12] == "C" {
        let mut c = KComplex::default();
        for i in 0..16 {
            c.transform[i / 4][i % 4] = hex(t[13 + i]);
        }
        let mut i = 29;
        c.scale = hex(t[i]);
        c.frame = t[i + 1].parse().unwrap();
        c.tinted = t[i + 2] == "tint1";
        c.color = [hex(t[i + 3]), hex(t[i + 4]), hex(t[i + 5])];
        c.built = t[i + 6] == "built1";
        c.foundation = t[i + 7] == "fnd1";
        c.open = hex(&t[i + 8][4..]);
        c.fraction = hex(&t[i + 9][2..]);
        c.goal = num(t[i + 10], "goal");
        i += 12; // past "tur"
        while !t[i].starts_with("orb") {
            c.turrets.push(hex(t[i]));
            i += 1;
        }
        c.orbitals = num(t[i], "orb");
        c.wheels = num(t[i + 1], "wh");
        i += 3; // past "cargo"
        while !t[i].starts_with("pw") {
            c.cargo.push(t[i].parse().unwrap());
            i += 1;
        }
        c.power = num(t[i], "pw");
        c.research = num(t[i + 1], "res");
        c.production = num(t[i + 2], "pt");
        c.next_frame = num(t[i + 3], "nf");
        let command: i64 = num(t[i + 4], "cmd");
        c.command = (command >= 0).then(|| known_action(command));
        c.animation = num(t[i + 5], "an");
        i += 7; // past "ae"
        while !t[i].starts_with("prev") {
            let (k, s) = t[i].split_once(':').unwrap();
            c.effects.push((k.parse().unwrap(), s.parse().unwrap()));
            i += 1;
        }
        c.previous = num(t[i], "prev");
        c.next = num(t[i + 1], "next");
        c.side = t[i + 2] == "side1";
        if t[i + 3] == "wp1" {
            c.waypoint = Some([hex(t[i + 4]), hex(t[i + 5]), hex(t[i + 6])]);
        }
        u.complex = Some(c);
    }
    u
}

// ---- a frame's fake world

// boxed: the fakes' addresses are their handles, taken while the vectors still grow
#[allow(clippy::vec_box)]
struct World {
    sim_world: ee_sim::World,
    unit_ids: Vec<UnitId>,
    unit_handles: Vec<u64>,
    classes: Vec<u64>,
    stats: Vec<u64>,
    players: Vec<ee_sim::ids::PlayerHandle>,
    map: Option<ee_sim::ids::MapHandle>,
    by_id: BTreeMap<u32, usize>,
}

fn build(g: &Golden, f: &KFrame) -> World {
    let mut w = World {
        sim_world: ee_sim::World::new(),
        unit_ids: vec![],
        unit_handles: vec![],
        classes: vec![],
        stats: vec![],
        players: vec![],
        map: None,
        by_id: BTreeMap::new(),
    };
    for (i, k) in g.classes.iter().enumerate() {
        let mut c = FClass::new();
        c.fields.category = k.category;
        c.fields.tile_size = k.tile;
        c.fields.family = k.family;
        c.fields.unit_type = k.kind;
        c.fields.selection_size = k.selection;
        c.fields.scale = k.scale;
        c.fields.shadow_scale = k.shadow;
        c.fields.l170 = k.l170;
        c.fields.is_tree = k.tree;
        c.fields.is_flare = k.flare;
        c.fields.is_obstacle = k.obstacle;
        c.fields.faces_camera = k.faces;
        c.fields.is_land_building_class = k.land;
        let h = w.sim_world.unit_classes_mut().insert(ClassId::new(i as u16), c);
        w.classes.push(h.raw_u64());
    }
    for k in &g.stats {
        let mut s = FStats::new(None);
        s.fields.scale = k.scale;
        s.fields.range = k.range;
        s.fields.max_hit_points = k.max;
        s.fields.power = k.power;
        w.stats.push(w.sim_world.register_upgrade(s).raw_u64());
    }
    for (i, k) in g.players.iter().enumerate() {
        let mut p = Box::new(ee_sim::world::Player::new());
        p.rts.player_id = i as u32;
        p.objects.color = ee_base::math::types::GeColor { red: k.color[0], green: k.color[1], blue: k.color[2] };
        p.saved.enemies[..4].copy_from_slice(&k.enemies);
        let h = w.sim_world.name_player(&mut p);
        w.sim_world.set_player(ee_sim::ids::PlayerId::new(i as u8).unwrap(), p);
        w.players.push(h);
    }
    let mut map = Box::new(ee_sim::world::Map::new(1.0));
    map.rts.size = 64;
    map.rts.u19561c = 4;
    map.reserve_tiles(64 * 64);
    map.reset_grid(64 * 64);
    for i in 0..64 * 64 {
        let (x, y) = (i % 64, i / 64);
        let (idx, _) = map.take_next_tile(map_z(x as f32, y as f32)).unwrap();
        map.set_grid_slot(x, y, Some(idx));
    }
    for ((x, y), count, _) in &f.tiles {
        let tile = map.tile_mut(*x as i64, *y as i64).unwrap();
        tile.set_visibility_word(0, count | count << 16);
        tile.set_visibility_word(1, count | count << 16);
    }
    w.map = Some(w.sim_world.install_map(map));
    for k in &f.units {
        let mut u = Box::new(Unit::new(k.complex.is_some()));
        u.rts.unit_id = k.id;
        u.rts.tile_xy = ee_sim::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(k.tile.0, k.tile.1);
        u.rts.is_editor_selected = k.editor;
        u.unit.resource_type = ResourceType::from_saved(k.resource.0);
        u.unit.resource_amount = k.resource.1;
        u.unit.hit_points = k.hp;
        u.hidden_flags.set(ee_sim::units::hidden::HiddenFlags::from_bits(k.hidden));
        u.rts.object_kind = ee_sim::units::kinds::ObjectKind::Unit;
        u.rts.tile = w
            .sim_world
            .map()
            .and_then(|m| m.tile(k.tile.0 as i64, k.tile.1 as i64))
            .map(|_| ee_sim::ids::TilePos::new(k.tile.0 as u16, k.tile.1 as u16));
        u.rts.player = ee_sim::ids::PlayerId::new(k.player as u8);
        u.unit.unit_class = Some(ClassId::new(k.class as u16));
        u.unit.stats = ee_sim::ids::StatsHandle::from_raw(w.stats[k.stats] as usize);
        if let Some(c) = &k.complex {
            u.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
            u.physical_model.location.m = c.transform;
            u.complex.is_tinted = c.tinted;
            u.complex.is_built = c.built;
            u.complex.is_foundation = c.foundation;
            u.complex.open_fraction = c.open;
            u.complex.animation_fraction = c.fraction;
            u.complex.power = c.power;
            u.complex.current_research = TechnologyId::from_record(c.research);
            u.complex.production_time = c.production;
            u.complex.next_frame = c.next_frame;
            u.complex.animation = c.animation;
            if c.goal >= 0 {
                let kind = ee_sim::unit_ids::EEUnitGoalKind::from_id(c.goal as u32).expect("a goal kind");
                let goal = ee_sim::units::goal_obj::goal_new_in(&mut w.sim_world, kind, false, 0);
                u.complex.active_goal = Some(goal);
            }
            if let Some(action) = c.command {
                u.complex.command = Some(ee_sim::units::script::fixture_command(&mut w.sim_world, action));
            }
        }
        w.by_id.insert(k.id, w.unit_ids.len());
        let (uid, handle) = w.sim_world.units_mut().insert(u, true);
        w.unit_ids.push(uid);
        w.unit_handles.push(handle.raw_u64());
    }
    // the pointers between units: a complex unit is its own, its parts, its cargo
    let handles: Vec<usize> = w.unit_handles.iter().map(|&h| h as usize).collect();
    for (i, k) in f.units.iter().enumerate() {
        if let Some(c) = &k.complex {
            let cargo_ids: Vec<Option<ee_sim::ids::UnitId>> =
                c.cargo.iter().map(|id| Some(w.unit_ids[w.by_id[id]])).collect();
            let prev_id = if c.previous >= 0 { Some(w.unit_ids[w.by_id[&(c.previous as u32)]]) } else { None };
            let next_id = if c.next >= 0 { Some(w.unit_ids[w.by_id[&(c.next as u32)]]) } else { None };
            let uid = w.unit_ids[i];
            let u = w.sim_world.units_mut().get_mut(uid).unwrap();
            u.unit.complex_unit = Some(uid);
            u.complex.previous_part = prev_id;
            u.complex.next_part = next_id;
            u.complex.cargo = cargo_ids;
        }
    }
    for ((x, y), _, ids) in &f.tiles {
        let tile = w.sim_world.map_mut().unwrap().tile_mut(*x as i64, *y as i64).unwrap();
        // the list as printed, first entry first (H5 prepend order)
        for id in ids.iter().rev() {
            tile.add_unit_raw(ee_sim::ids::UnitHandle::from_raw(handles[w.by_id[id]]).unwrap());
        }
    }
    let current = w.sim_world.player_mut(ee_sim::ids::PlayerId::new(f.current as u8).unwrap()).unwrap();
    let viewed = if f.viewed >= 0 { handles[w.by_id[&(f.viewed as u32)]] } else { 0 };
    let selected_viewed = if f.selected_viewed >= 0 { handles[w.by_id[&(f.selected_viewed as u32)]] } else { 0 };
    current.objects.viewed_unit = ee_sim::ids::UnitHandle::from_raw(viewed);
    current.objects.selected_viewed_unit = ee_sim::ids::UnitHandle::from_raw(selected_viewed);
    w
}

fn map_z(x: f32, y: f32) -> f32 {
    x * 0.25 - y * 0.125 + 1.5
}

// ---- the host: the driver's stand-in answers

#[derive(Default)]
struct Out {
    selected: bool,
    pointed: bool,
    label: Option<String>,
    parts: Option<ee_sim::ids::UnitId>,
}

struct Host<'a> {
    g: &'a Golden,
    f: &'a KFrame,
    w: &'a World,
    out: Out,
}

/// `count` rows of a graphic table.
fn graphics(count: usize) -> Vec<Gobj> {
    let mut table = ee_sim::geom::graphic_store::GraphicTable::default();
    let handles = (0..count).map(|_| {
        let mut row = ee_sim::geom::graphic_store::GraphicDefinition::default();
        row.fields.media_index = 1;
        table.push(row)
    });
    let handles: Vec<_> = handles.collect();
    let graphic = |&handle| Gobj::of(&table, handle);
    handles.iter().map(|handle| graphic(handle).unwrap()).collect()
}

impl Golden {
    /// The graphic object of a number of the driver's (-1: none).
    fn graphic(&self, number: i64) -> Option<Gobj> {
        usize::try_from(number).ok().map(|number| self.graphics[number].clone())
    }
    fn number(&self, graphic: &Gobj) -> usize {
        self.graphics.iter().position(|g| g == graphic).expect("a graphic of the driver's")
    }
}

impl Host<'_> {
    fn unit_by_id(&self, id: ee_sim::ids::UnitId) -> &KUnit {
        let i = self.w.unit_ids.iter().position(|&u| u == id).expect("a fake unit");
        &self.f.units[i]
    }
    fn class_of(&self, handle: UnitClassHandle) -> &KClass {
        let i = self.w.classes.iter().position(|&c| c == handle.raw_u64()).expect("a fake class");
        &self.g.classes[i]
    }
}

impl FillHost for Host<'_> {
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        map_z(x, y)
    }
    fn model_frames(&mut self, object: &Gobj, index: usize) -> u32 {
        assert_eq!(index, 0);
        self.g.model_frames[self.g.object_model0[self.g.number(object)]] as u32
    }
    fn water_tile(&mut self, x: i32, y: i32) -> bool {
        ((x + 2 * y) % 7 + 7) % 7 == 0
    }
    fn valid_tile(&mut self, x: i32, y: i32) -> bool {
        (0..64).contains(&x) && (0..64).contains(&y)
    }
    fn ground_z(&mut self, p: [f32; 3]) -> f32 {
        map_z(p[0], p[1]) - 0.25
    }
    fn physical_scale(&mut self, unit: ee_sim::ids::UnitId) -> f32 {
        self.unit_by_id(unit).complex.as_ref().unwrap().scale
    }
    fn physical_frame(&mut self, unit: ee_sim::ids::UnitId) -> u32 {
        self.unit_by_id(unit).complex.as_ref().unwrap().frame
    }
    fn tint(&mut self, unit: ee_sim::ids::UnitId) -> EeGfxColor {
        let c = self.unit_by_id(unit).complex.as_ref().unwrap().color;
        EeGfxColor { red: c[0], green: c[1], blue: c[2] }
    }
    fn side_part(&mut self, unit: ee_sim::ids::UnitId) -> bool {
        self.unit_by_id(unit).complex.as_ref().unwrap().side
    }
    fn land_building(&mut self, class: UnitClassHandle) -> bool {
        self.class_of(class).land
    }
    fn ground_location(&mut self, class: UnitClassHandle, p: [f32; 3]) -> [f32; 3] {
        [p[0], p[1], p[2] + self.class_of(class).ground]
    }
    fn group_contains(&mut self, _player: PlayerHandle, unit: ee_sim::ids::UnitId) -> bool {
        let id = self.unit_by_id(unit).id;
        self.f.group.contains(&id)
    }
    fn parts(&mut self, _out: &mut RenderUnit, unit: ee_sim::ids::UnitId) {
        self.out.parts = Some(unit);
    }
    fn stats_name(&mut self, unit: ee_sim::ids::UnitId) -> Vec<u8> {
        let stats = self.unit_by_id(unit).stats;
        self.g.stats[stats].name.clone().into_bytes()
    }
    fn select(&mut self) {
        self.out.selected = true;
    }
    fn point_at(&mut self) {
        self.out.pointed = true;
    }
    fn label(&mut self, player: PlayerHandle) {
        let i = self.w.players.iter().position(|&p| p == player).unwrap();
        let p = &self.g.players[i];
        self.out.label = Some(if !p.human && !p.unchanged { p.civ.clone() } else { p.name.clone() });
    }
    fn morale(&mut self, unit: ee_sim::ids::UnitId) -> Option<u32> {
        let effects = &self.unit_by_id(unit).complex.as_ref().unwrap().effects;
        effects.iter().find(|(k, _)| *k == 2 || *k == 5 || *k == 6).map(|&(_, s)| s)
    }
    fn scaffolding(&mut self, player: i32, class: UnitClassHandle) -> Option<Gobj> {
        let s = self.class_of(class).scaffolding;
        if s < 0 {
            return None;
        }
        // the upgrade table by type: the last class of the type wins (as the driver filled it)
        let kind = self.g.classes[s as usize].kind;
        let last = self.g.classes.iter().rposition(|c| c.kind == kind).unwrap();
        self.g.graphic(self.g.stats[player as usize * 24 + last].model as i64)
    }
    fn unit(&mut self, _world: &ee_sim::World, id: i32) -> Option<ee_sim::ids::UnitId> {
        u32::try_from(id).ok().and_then(|id| self.w.by_id.get(&id)).map(|&i| self.w.unit_ids[i])
    }
    fn waypoint(&mut self, _world: &ee_sim::World, carrier: ee_sim::ids::UnitId, _x: i32, _y: i32) -> Option<[f32; 3]> {
        self.unit_by_id(carrier).complex.as_ref().unwrap().waypoint
    }
}

// ---- the dumps

/// A U line's render unit, and what of it the host keeps.
#[derive(Clone)]
struct Entry {
    unit: RenderUnit,
    turrets: Vec<f32>,
    /// the unit that the slot is of, and the one it was filled from
    unit_id: i64,
    source_unit: i64,
}

/// The render unit of a slot that was never filled.
fn new_slot() -> RenderUnit {
    RenderUnit { power: Some(0.0), health_bars: vec![0.0], ..RenderUnit::default() }
}

fn parse_entry(g: &Golden, t: &[String]) -> Entry {
    let mut h = new_slot();
    for i in 0..16 {
        h.transformation.m[i / 4][i % 4] = hex(&t[2 + i]);
    }
    h.player_color = [hex(&t[18]), hex(&t[19]), hex(&t[20])];
    h.tint_color = [hex(&t[21]), hex(&t[22]), hex(&t[23])];
    let mut i = 24;
    let mut vectors: Vec<Vec<String>> = vec![];
    for _ in 0..7 {
        let count: usize = t[i].trim_start_matches('[').trim_end_matches(']').parse().unwrap();
        vectors.push(t[i + 1..i + 1 + count].to_vec());
        i += 1 + count;
    }
    let name = t[i].trim_matches('\'').to_string();
    h.name = name.into_bytes();
    h.health_bars = vectors[0].iter().map(|s| hex(s)).collect();
    h.graphic = g.graphic(num(&t[i + 2], "o"));
    h.scaffolding = g.graphic(num(&t[i + 3], "o"));
    let f: Vec<f32> = t[i + 4..i + 14].iter().map(|s| hex(s)).collect();
    (h.scale, h.selection_size, h.shadow_scale, h.ground_z) = (f[0], f[1], f[2], f[4]);
    (h.opacity, h.fraction, h.sub_model_offset_scale, h.fog_scale) = (f[5], f[7], f[8], f[9]);
    // the original wrote -1 for none
    h.power = (f[6] != -1.0).then_some(f[6]);
    let n: Vec<i64> = t[i + 14..i + 27].iter().map(|s| s.parse().unwrap()).collect();
    h.category = EEUnitCategory::from_id(n[0] as u32).unwrap();
    h.unit_class_index = ClassId::new(n[1] as u16);
    h.command = known_action(n[3]);
    h.animation = n[5] as i32;
    h.grid_size = n[6] as i32;
    h.current_frame = n[7] as u32;
    h.next_frame = n[8] as u32;
    h.player_id = n[11] as i32;
    h.area_effect_strength = n[12] as u32;
    let b = t[i + 27].as_bytes();
    h.can_place = b[0] == b'1';
    h.is_fogged = b[1] == b'1';
    h.is_tinted = b[2] == b'1';
    h.has_sub_model_offset = b[3] == b'1';
    h.second_full_opacity = b[4] == b'1';
    Entry {
        unit: h,
        turrets: vectors[1].iter().map(|s| hex(s)).collect(),
        unit_id: n[10] as u32 as i64,
        source_unit: num(&t[1], "u"),
    }
}

fn words(h: &RenderUnit) -> Vec<String> {
    let mut v: Vec<String> = h.transformation.m.iter().flatten().map(|f| format!("{:08x}", f.to_bits())).collect();
    v.extend(h.player_color.iter().chain(h.tint_color.iter()).map(|f| format!("{:08x}", f.to_bits())));
    v.push(format!("graphic {:?} scaffolding {:?}", h.graphic, h.scaffolding));
    for f in [
        h.scale,
        h.selection_size,
        h.shadow_scale,
        h.ground_z,
        h.opacity,
        h.power.unwrap_or(-1.0),
        h.fraction,
        h.sub_model_offset_scale,
        h.fog_scale,
    ] {
        v.push(format!("{:08x}", f.to_bits()));
    }
    for n in [
        h.category as i64,
        h.unit_class_index.raw().into(),
        h.command as i64,
        h.animation as i64,
        h.grid_size as i64,
        h.current_frame as i64,
        h.next_frame as i64,
        h.player_id as i64,
        h.area_effect_strength as i64,
    ] {
        v.push(n.to_string());
    }
    v.push(format!(
        "{} {} {} {} {}",
        h.can_place, h.is_fogged, h.is_tinted, h.has_sub_model_offset, h.second_full_opacity
    ));
    v
}

fn frame_of(f: &KFrame, w: &World) -> EeGfxFillFrame {
    // the yaw: the camera's forward (0, 1, 0), as FillRenderLists turns it
    let m = &f.camera;
    let dx = 0.0 * m[0][2] + 1.0 * m[0][1] + 0.0 * m[0][0];
    let dy = 0.0 * m[1][0] + 0.0 * m[1][2] + 1.0 * m[1][1];
    let yaw = ee_base::math::um::um_arctan2(-dx, dy) - 0.785_398_2;
    let pointed = if f.pointed >= 0 {
        let i = w.by_id[&(f.pointed as u32)];
        if f.units[i].hp > 0 {
            ee_sim::ids::UnitHandle::from_u64(w.unit_handles[i])
        } else {
            None
        }
    } else {
        None
    };
    EeGfxFillFrame {
        yaw,
        free_camera: f.free,
        sway_clock: f.sway,
        player: Some(w.players[f.current]),
        world_player: Some(w.players[0]),
        picked: f.rect.clone(),
        pointed,
        music_follows_battle: f.music,
        collision_spheres: f.spheres,
        sea_level: f.sea,
        space_turret_height: 0.7,
        space_station_height: 1.5,
    }
}

static REPLAY_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_unit_and_object_fields_replay_the_cpp_bit_for_bit() {
    let _lock = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let g = parse();
    assert_eq!(g.frames.len(), 40);
    // the pools' slots as last dumped (the C++'s pool keeps a slot's members between frames)
    let mut pool: Vec<Option<Entry>> = vec![None; 0x200];
    let mut objects: Vec<Option<Vec<String>>> = vec![None; 0x600];
    let (mut units_checked, mut objects_checked) = (0, 0);
    for (k, f) in g.frames.iter().enumerate() {
        let w = build(&g, f);
        let frame = frame_of(f, &w);
        let sw = &w.sim_world;
        {
            for (i, line) in f.entries.iter().enumerate() {
                let want = parse_entry(&g, line);
                let filled = !f.skip && want.source_unit >= 0 && want.unit_id == want.source_unit;
                if filled {
                    let ki = w.by_id[&(want.source_unit as u32)];
                    let unit = UnitView::from_world_id(sw, w.unit_ids[ki]).unwrap();
                    let mut out = pool[i].as_ref().map_or_else(new_slot, |e| e.unit.clone());
                    out.graphic = want.unit.graphic.clone();
                    out.opacity = want.unit.opacity;
                    // set after the fill (FillRenderLists' robotic farm pass)
                    out.second_full_opacity = want.unit.second_full_opacity;
                    out.health_bars.resize(1, 0.0);
                    let mut host = Host { g: &g, f, w: &w, out: Out::default() };
                    fill_unit_fields(sw, unit, &mut out, &frame, &mut host);
                    assert_eq!(words(&out), words(&want.unit), "frame {k} unit entry {i}: {line:?}");
                    let bars = |unit: &RenderUnit| unit.health_bars.iter().map(|b| b.to_bits()).collect::<Vec<_>>();
                    assert_eq!(bars(&out), bars(&want.unit), "frame {k} unit {i}'s bars");
                    assert_eq!(out.name, want.unit.name, "frame {k} unit {i}'s name");
                    assert_eq!(host.out.selected, f.selected_units.contains(&i), "frame {k} unit {i} selected");
                    assert_eq!(host.out.pointed, f.selected_unit == i as i64, "frame {k} unit {i} pointed at");
                    assert_eq!(host.out.label.is_some(), f.debug_unit == i as i64, "frame {k} unit {i} labelled");
                    if let Some(text) = &host.out.label {
                        assert_eq!(text, &f.debug_text);
                    }
                    let c = f.units[ki].complex.as_ref();
                    if host.out.parts.is_some() {
                        assert_eq!(&want.turrets, &c.unwrap().turrets, "frame {k} unit {i}'s turrets");
                    }
                    units_checked += 1;
                }
                pool[i] = Some(want);
            }
            for (i, line) in f.objects.iter().enumerate() {
                let source: i64 = num(&line[1], "u");
                let fogged = line[16] == "1";
                if !f.skip && source >= 0 && !fogged {
                    let ki = w.by_id[&(source as u32)];
                    let unit = UnitView::from_world_id(sw, w.unit_ids[ki]).unwrap();
                    let mut out = RenderObject {
                        location: [0.0; 3],
                        graphic: g.graphic(num(&line[5], "o")),
                        model_scale: 0.0,
                        selection_size: 0.0,
                        shadow_scale: 0.0,
                        health: 0.0,
                        opacity: hex(&line[11]),
                        fraction: 0.0,
                        model_index: 0,
                        current_frame: 0,
                        next_frame: 0,
                        is_fogged: true,
                    };
                    // the slot's earlier selection size (written only for a selected object)
                    out.selection_size = objects[i].as_ref().map_or(0.0, |p| hex(&p[7]));
                    let mut transformation = GeTransformation::default();
                    let mut host = Host { g: &g, f, w: &w, out: Out::default() };
                    let selected = fill_object_fields(sw, unit, &mut out, &frame, &mut transformation, &mut host);
                    let got = format!(
                        "{:08x} {:08x} {:08x} o{} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {} {} {} {}",
                        out.location[0].to_bits(),
                        out.location[1].to_bits(),
                        out.location[2].to_bits(),
                        g.number(out.graphic.as_ref().unwrap()),
                        out.model_scale.to_bits(),
                        out.selection_size.to_bits(),
                        out.shadow_scale.to_bits(),
                        out.health.to_bits(),
                        out.opacity.to_bits(),
                        out.fraction.to_bits(),
                        out.model_index,
                        out.current_frame,
                        out.next_frame,
                        out.is_fogged as i32
                    );
                    // (the original's second shadow number, which nothing reads, is not in the port)
                    let want = [&line[2..9], &line[10..]].concat().join(" ");
                    assert_eq!(got, want, "frame {k} object {i}");
                    assert_eq!(selected, f.selected_objects.contains(&i), "frame {k} object {i} selected");
                    objects_checked += 1;
                }
                objects[i] = Some(line.clone());
            }
        }
    }
    assert!(units_checked > 200 && objects_checked > 40, "{units_checked} units, {objects_checked} objects");
}

#[test]
// c_long is 32 or 64 bits by the data model
#[allow(clippy::unnecessary_cast)]
fn the_effect_readers_and_the_drawn_facts_read_the_golden_world() {
    let _lock = REPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use crate::frame::fill::unit_drawn_facts;
    use crate::gfx::effect_views;
    use ee_sim::world::{PlayerView, TileView};
    let g = parse();
    let mut checked = 0;
    for f in g.frames.iter().take(12) {
        let w = build(&g, f);
        let current = w.players[f.current];
        let sw = &w.sim_world;
        for (i, k) in f.units.iter().enumerate() {
            let class = &g.classes[k.class];
            let stats = &g.stats[k.stats];
            {
                let u = UnitView::from_world_id(sw, w.unit_ids[i]);
                let p = PlayerView::from_world_handle(sw, current);
                assert_eq!(effect_views::unit_scale(u).to_bits(), stats.scale.to_bits());
                assert_eq!(effect_views::selection_size(sw, u).to_bits(), class.selection.to_bits());
                assert_eq!(effect_views::max_hit_points(u), stats.max as i32);
                assert_eq!(effect_views::unit_class_scale(sw, u).to_bits(), class.scale.to_bits());
                assert_eq!(effect_views::has_complex(sw, u), k.complex.is_some());
                let tile = effect_views::unit_tile(sw, u);
                assert_eq!((tile.size, tile.x, tile.y), (class.tile as f32, k.tile.0 as f32, k.tile.1 as f32));
                let owner = &g.players[k.player];
                let enemy = k.player != f.current && g.players[f.current].enemies[k.player] != 0 && k.player != 0;
                assert_eq!(effect_views::confirm_enemy(sw, u, p), enemy);
                if let Some(c) = &k.complex {
                    assert_eq!(effect_views::unit_location(sw, u).m, c.transform);
                    let color = effect_views::player_color(sw, u);
                    assert_eq!([color.red, color.green, color.blue], owner.color);
                    let complex = u.unwrap().complex_unit_in(sw).unwrap();
                    assert_eq!(
                        ee_sim::world::effect_store::IconFrame::owned_by(sw, complex, p),
                        k.player == f.current && c.built
                    );
                    let vent = effect_views::vent_unit(sw, u);
                    assert_eq!(
                        (vent.dead, vent.max_hit_points),
                        (c.command == Some(EEUnitActionID::kActionDead), stats.max as f32)
                    );
                    let farm = effect_views::farm_unit(sw, u);
                    assert_eq!(
                        (farm.tile, farm.tile_size, farm.built),
                        (
                            ee_sim::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(
                                k.tile.0 as i32,
                                k.tile.1 as i32
                            ),
                            class.tile as i32,
                            c.built
                        )
                    );
                    assert_eq!(
                        effect_views::market_unbuilt(sw, u),
                        class.kind == ClassId::new(0x321) && !c.built && !c.foundation
                    );
                }
                // the drawn facts of a unit on its tile
                let raw_tile = sw.units().get(w.unit_ids[i]).unwrap().rts.tile;
                let tile_handle = raw_tile.and_then(|pos| sw.map()?.tile_at_pos(pos)).and_then(|t| t.key());
                let words =
                    sw.map().unwrap().tile(k.tile.0 as i64, k.tile.1 as i64).unwrap().visibility_word(0).unwrap_or(0);
                let Some(tile_handle) = tile_handle else {
                    checked += 1;
                    continue;
                };
                let unit = u.unwrap();
                let tile = TileView::from_world_handle(sw, tile_handle).unwrap();
                let player = p.unwrap();
                let facts = unit_drawn_facts(sw, unit, tile, player, f.free, 7, 9);
                assert_eq!(facts.seen, (words >> ((f.current & 1) << 4) & 0xff) > 1);
                assert_eq!(
                    (facts.food, facts.has_complex, facts.category, facts.owner_id, facts.unit_type, facts.tile_size),
                    (
                        k.resource.0 == 2 && k.resource.1 > 0,
                        k.complex.is_some(),
                        class.category,
                        k.player as i32,
                        class.kind,
                        class.tile as i32
                    )
                );
                assert_eq!(
                    (facts.mine, facts.id, facts.unit_count, facts.object_count),
                    (k.player == f.current, k.id as i32, 7, 9)
                );
                assert_eq!(facts.path_marker, class.kind == ClassId::new(0x104) || class.kind == ClassId::new(0xdf));
            }
            checked += 1;
        }
    }
    assert!(checked > 200, "{checked}");
}
