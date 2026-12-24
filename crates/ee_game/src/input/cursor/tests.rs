use super::*;

#[derive(Clone, Default)]
struct Unit {
    kind: UnitKinds,
    attack: bool,
    built: bool,
    on_map: bool,
    cargo: u32,
    unit_type: ClassId,
    air_base: bool,
    crusader: bool,
    priest: bool,
    complex: bool,
    pos: [f32; 3],
    min_range: f32,
    can_attack: bool,
    convert: bool,
    shields: bool,
}

/// One golden case: what the original's world answers (`build/sc21/cursor/driver.cpp`'s "W" line).
#[derive(Clone, Default)]
struct World {
    mouse_ok: bool,
    in_view: bool,
    pick: bool,
    seen: bool,
    targetable: bool,
    heal: bool,
    flags: UnitKinds,
    first: i32,
    gather: [u32; 2],
    /// A mod does not let them gather.
    refused: bool,
    medic: bool,
    t_kind: UnitKinds,
    t_disabled: bool,
    t_owner: i32,
    t_hp: i32,
    t_max_hp: i32,
    t_attack: bool,
    t_type: ClassId,
    t_tower: bool,
    t_category: Option<EEUnitCategory>,
    t_enterable: bool,
    t_complex: bool,
    aim: [f32; 3],
    units: Vec<(Unit, Vec<Unit>)>,
    result: i32,
    trace: String,
}

struct Host<'a> {
    w: &'a World,
    trace: String,
}

fn point([x, y, z]: [f32; 3]) -> Ge3DPoint {
    Ge3DPoint { x, y, z }
}

impl<'a> Host<'a> {
    fn unit(&self, unit: u32) -> &'a Unit {
        &self.w.units[unit as usize].0
    }
    fn cargo(&self, unit: u32, cargo: u32) -> &'a Unit {
        &self.w.units[unit as usize].1[cargo as usize]
    }
    fn tr(&mut self, s: String) {
        self.trace.push_str(&s);
        self.trace.push(';');
    }
}

impl CursorHost for Host<'_> {
    fn mouse_ok(&mut self) -> bool {
        self.w.mouse_ok
    }
    fn first(&mut self, _: &ee_sim::World) -> FirstUnit {
        match self.w.first {
            0 => FirstUnit::None,
            1 => FirstUnit::Alive,
            2 => FirstUnit::Dead,
            other => panic!("first {other}"),
        }
    }
    fn flags(&mut self, _: &ee_sim::World) -> UnitKinds {
        self.w.flags
    }
    fn in_view(&mut self) -> bool {
        self.w.in_view
    }
    fn pick(&mut self, citizens: bool, _: &mut ee_sim::World) -> bool {
        self.tr(format!("pick {}", u8::from(citizens)));
        self.w.pick
    }
    fn release(&mut self, _: &mut ee_sim::World) {
        self.tr("release".into());
    }
    fn seen(&mut self, _: &ee_sim::World) -> bool {
        self.tr("seen".into());
        self.w.seen
    }
    fn can_gather(&mut self, kind: UnitKinds, _: &ee_sim::World) -> bool {
        // the group's FindUnitWithFlags: the first selected unit with one of the flags
        let k = self.w.units.iter().position(|u| u.0.kind.has_any(kind)).expect("a unit with the flags");
        self.tr(format!("gather {} {k}", kind.bits()));
        (if kind == UnitKinds::CITIZEN { self.w.gather[0] } else { self.w.gather[1] }) != 0
    }
    fn may_gather(&mut self, _: &ee_sim::World) -> bool {
        !self.w.refused
    }
    fn can_heal(&mut self, _: &ee_sim::World) -> bool {
        self.tr("heal".into());
        self.w.heal
    }
    fn first_is_medic(&mut self, _: &ee_sim::World) -> bool {
        self.w.medic
    }
    fn target_targetable(&mut self, _: &ee_sim::World) -> bool {
        self.tr("targetable".into());
        self.w.targetable
    }
    fn target_owner(&mut self, _: &ee_sim::World) -> TargetOwner {
        match self.w.t_owner {
            0 => TargetOwner::LocalPlayer,
            1 => TargetOwner::Enemy,
            2 => TargetOwner::Other,
            other => panic!("owner {other}"),
        }
    }
    fn target_kind(&mut self, _: &ee_sim::World) -> UnitKinds {
        self.w.t_kind
    }
    fn target_disabled(&mut self, _: &ee_sim::World) -> bool {
        self.w.t_disabled
    }
    fn target_hit_points(&mut self, _: &ee_sim::World) -> i32 {
        self.w.t_hp
    }
    fn target_max_hit_points(&mut self, _: &ee_sim::World) -> i32 {
        self.w.t_max_hp
    }
    fn target_attacks(&mut self, _: &ee_sim::World) -> bool {
        self.w.t_attack
    }
    fn target_type(&mut self, _: &ee_sim::World) -> ClassId {
        self.w.t_type
    }
    fn target_is_tower(&mut self, _: &ee_sim::World) -> bool {
        self.w.t_tower
    }
    fn target_category(&mut self, _: &ee_sim::World) -> Option<EEUnitCategory> {
        self.w.t_category
    }
    fn target_enterable(&mut self, _: &ee_sim::World) -> bool {
        self.w.t_enterable
    }
    fn target_is_complex(&mut self, _: &ee_sim::World) -> bool {
        self.w.t_complex
    }
    fn target_aim(&mut self, _: &ee_sim::World) -> Ge3DPoint {
        point(self.w.aim)
    }
    fn unit_count(&mut self, _: &ee_sim::World) -> u32 {
        self.w.units.len() as u32
    }
    fn unit_kind(&mut self, unit: u32, _: &ee_sim::World) -> UnitKinds {
        self.unit(unit).kind
    }
    fn unit_attacks(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.unit(unit).attack
    }
    fn unit_built(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.unit(unit).built
    }
    fn unit_on_map(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.unit(unit).on_map
    }
    fn unit_cargo_count(&mut self, unit: u32, _: &ee_sim::World) -> u32 {
        self.unit(unit).cargo
    }
    fn unit_type(&mut self, unit: u32, _: &ee_sim::World) -> ClassId {
        self.unit(unit).unit_type
    }
    fn unit_is_air_base(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.unit(unit).air_base
    }
    fn unit_is_crusader(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.unit(unit).crusader
    }
    fn unit_stores_missiles(&mut self, unit: u32, world: &ee_sim::World) -> bool {
        ee_data::unit_roles::Role::StoresMissiles.is_given(self.unit_type(unit, world), None)
    }
    fn unit_is_priest(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.unit(unit).priest
    }
    fn unit_is_complex(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.unit(unit).complex
    }
    fn unit_min_range(&mut self, unit: u32, _: &ee_sim::World) -> f32 {
        self.unit(unit).min_range
    }
    fn unit_position(&mut self, unit: u32, _: &ee_sim::World) -> Ge3DPoint {
        point(self.unit(unit).pos)
    }
    fn unit_can_attack(&mut self, unit: u32, _: &ee_sim::World) -> bool {
        self.tr(format!("attack {unit}"));
        self.unit(unit).can_attack
    }
    fn unit_convert(&mut self, unit: u32, shielded: bool, _: &mut ee_sim::World) -> Conversion {
        self.tr(format!("convert {unit} {}", shielded as u32));
        let u = self.unit(unit);
        Conversion { converts: u.convert, shielded: shielded || u.shields }
    }
    fn cargo_can_attack(&mut self, unit: u32, cargo: u32, _: &ee_sim::World) -> bool {
        self.tr(format!("cattack {unit} {cargo}"));
        self.cargo(unit, cargo).can_attack
    }
    fn cargo_attacks(&mut self, unit: u32, cargo: u32, _: &ee_sim::World) -> bool {
        self.cargo(unit, cargo).attack
    }
    fn cargo_position(&mut self, unit: u32, cargo: u32, _: &ee_sim::World) -> Ge3DPoint {
        point(self.cargo(unit, cargo).pos)
    }
    fn cargo_min_range(&mut self, unit: u32, cargo: u32, _: &ee_sim::World) -> f32 {
        self.cargo(unit, cargo).min_range
    }
}

struct Tok<'a>(std::str::SplitWhitespace<'a>);

impl<'a> Tok<'a> {
    fn n(&mut self) -> &'a str {
        self.0.next().expect("a token")
    }
}

fn parse(line: &str) -> World {
    // the trace after the result holds spaces: "... R <result> <trace>"
    let (head, tail) = line.split_once(" R ").expect("a result");
    let (result, trace) = tail.split_once(' ').unwrap_or((tail, ""));
    let mut t = Tok(head.split_whitespace());
    fn b(s: &str) -> bool {
        s != "0"
    }
    fn hex(s: &str) -> u32 {
        u32::from_str_radix(s, 16).unwrap()
    }
    fn fl(s: &str) -> f32 {
        f32::from_bits(hex(s))
    }
    fn int(s: &str) -> i32 {
        s.parse().unwrap()
    }
    fn class(s: &str) -> ClassId {
        ClassId::new(s.parse().unwrap())
    }
    let mut w = World::default();
    assert_eq!(t.n(), "W");
    w.mouse_ok = b(t.n());
    w.in_view = b(t.n());
    w.pick = b(t.n());
    w.seen = b(t.n());
    w.targetable = b(t.n());
    w.heal = b(t.n());
    w.flags = UnitKinds::from_bits(hex(t.n()));
    w.first = int(t.n());
    w.gather = [int(t.n()) as u32, int(t.n()) as u32];
    w.medic = b(t.n());
    assert_eq!(t.n(), "T");
    w.t_kind = UnitKinds::from_bits(hex(t.n()));
    w.t_disabled = b(t.n());
    w.t_owner = int(t.n());
    w.t_hp = int(t.n());
    w.t_max_hp = int(t.n());
    w.t_attack = b(t.n());
    w.t_type = class(t.n());
    w.t_tower = b(t.n());
    w.t_category = EEUnitCategory::from_id(int(t.n()) as u32);
    w.t_enterable = b(t.n());
    w.t_complex = b(t.n());
    w.aim = [fl(t.n()), fl(t.n()), fl(t.n())];
    assert_eq!(t.n(), "S");
    let n = int(t.n());
    while let Some(tag) = t.0.next() {
        let u = Unit {
            kind: UnitKinds::from_bits(hex(t.n())),
            attack: b(t.n()),
            built: b(t.n()),
            on_map: b(t.n()),
            cargo: int(t.n()) as u32,
            unit_type: class(t.n()),
            air_base: b(t.n()),
            crusader: b(t.n()),
            priest: b(t.n()),
            complex: b(t.n()),
            pos: [fl(t.n()), fl(t.n()), fl(t.n())],
            min_range: fl(t.n()),
            can_attack: b(t.n()),
            convert: b(t.n()),
            shields: b(t.n()),
        };
        if tag == "U" {
            w.units.push((u, Vec::new()));
        } else {
            w.units.last_mut().unwrap().1.push(u);
        }
    }
    assert_eq!(w.units.len(), n as usize);
    w.result = int(result);
    w.trace = trace.to_string();
    w
}

fn run(w: &World, sim_world: &mut ee_sim::World) -> (i32, String) {
    let mut h = Host { w, trace: String::new() };
    let r = cursor_kind(&mut h, sim_world);
    (r as i32, h.trace)
}

const GOLDEN: &str = include_str!("../golden_cursor.txt");

/// `build/sc21/cursor/driver.cpp 1 N golden`: the original's cursor kind and its predicate calls, per world.
#[test]
fn golden_cursor() {
    let sim_world = &mut ee_sim::World::new();
    let mut n = 0;
    for (k, line) in GOLDEN.lines().enumerate() {
        let w = parse(line);
        let (r, trace) = run(&w, sim_world);
        assert_eq!((r, trace.as_str()), (w.result, w.trace.as_str()), "case {k}: {line}");
        n += 1;
    }
    assert!(n >= 2000);
}

#[test]
fn golden_reaches_every_kind() {
    let mut seen = std::collections::BTreeSet::new();
    for line in GOLDEN.lines() {
        seen.insert(parse(line).result);
    }
    for kind in [0, 1, 2, 3, 4, 5, 7, 10, 0xb, 0x10, 0x12, 0x14] {
        assert!(seen.contains(&kind), "kind {kind:#x} never in the golden");
    }
}

#[test]
fn can_enter_unit_pairs() {
    assert!(can_enter_unit(UnitKinds::from_bits(0x400), UnitKinds::from_bits(0x80)));
    assert!(can_enter_unit(UnitKinds::from_bits(0x800), UnitKinds::from_bits(0x100)));
    assert!(can_enter_unit(UnitKinds::from_bits(0x1000), UnitKinds::from_bits(0x200)));
    assert!(can_enter_unit(UnitKinds::from_bits(0x20000), UnitKinds::from_bits(0x10000)));
    assert!(can_enter_unit(UnitKinds::from_bits(0x2000), UnitKinds::from_bits(0x4000)));
    assert!(!can_enter_unit(UnitKinds::from_bits(0x400), UnitKinds::from_bits(0x100)));
    assert!(!can_enter_unit(UnitKinds::from_bits(0), UnitKinds::from_bits(0x4000 | 0x80)));
    assert!(!can_enter_unit(UnitKinds::from_bits(0x3fc00), UnitKinds::from_bits(0)));
}

fn soldier_world() -> World {
    let unit = Unit {
        kind: UnitKinds::from_bits(2),
        attack: true,
        on_map: true,
        complex: true,
        can_attack: true,
        min_range: 2.0,
        ..Unit::default()
    };
    World {
        mouse_ok: true,
        in_view: true,
        pick: true,
        targetable: true,
        flags: UnitKinds::from_bits(2),
        first: 1,
        t_kind: UnitKinds::from_bits(2),
        t_owner: 1,
        t_hp: 10,
        t_max_hp: 10,
        t_complex: true,
        aim: [2.0, 0.0, 0.0],
        units: vec![(unit, Vec::new())],
        ..World::default()
    }
}

#[test]
fn military_over_an_enemy_by_range() {
    let sim_world = &mut ee_sim::World::new();
    let mut w = soldier_world();
    // exactly the minimum range away: in range (>=)
    assert_eq!(run(&w, sim_world), (1, "pick 0;seen;targetable;attack 0;release;".to_string()));
    w.aim = [1.5, 0.0, 0.0];
    assert_eq!(run(&w, sim_world).0, 3);
    // unseen (allowed dead) with long range: 7
    w.aim = [3.0, 0.0, 0.0];
    w.flags = UnitKinds::from_bits(0x8002);
    w.seen = false;
    assert_eq!(run(&w, sim_world).0, 7);
    w.seen = true;
    assert_eq!(run(&w, sim_world).0, 1);
}

#[test]
fn nothing_without_a_live_first_or_outside_the_view() {
    let sim_world = &mut ee_sim::World::new();
    let mut w = soldier_world();
    w.first = 2;
    assert_eq!(run(&w, sim_world), (0, String::new()));
    let mut w = soldier_world();
    w.in_view = false;
    assert_eq!(run(&w, sim_world), (0, String::new()));
    let mut w = soldier_world();
    w.t_disabled = true;
    assert_eq!(run(&w, sim_world), (2, "pick 0;seen;release;".to_string()));
}

#[test]
fn a_mod_that_refuses_a_gather_shows_the_red_x() {
    let sim_world = &mut ee_sim::World::new();
    let worker = |kind| vec![(Unit { kind, ..Default::default() }, Vec::new())];
    for refused in [false, true] {
        let want = if refused { PointerShape::InvalidCalamity } else { PointerShape::Gather };
        let w = World {
            targetable: true,
            gather: [1, 1],
            refused,
            units: worker(UnitKinds::CITIZEN),
            ..Default::default()
        };
        let mut host = Host { w: &w, trace: String::new() };
        assert_eq!(command_on_unit(&mut host, UnitKinds::default(), UnitKinds::CITIZEN, false, sim_world), want);
        let w = World { units: worker(UnitKinds::NAVAL_CITIZEN), ..w };
        let mut host = Host { w: &w, trace: String::new() };
        assert_eq!(repair_command(&mut host, sim_world), want);
    }
}
