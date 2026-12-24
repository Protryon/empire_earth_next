use super::*;

/// A host that logs every call and answers by op from a table (unset ops answer the default).
#[derive(Default)]
struct Host {
    log: Vec<EeAreaEffectCall>,
    answers: Vec<(EeAreaEffectOp, EeAreaEffectReply)>,
    continents: Vec<((i32, i32), i32)>,
}

impl Host {
    fn answer(mut self, op: EeAreaEffectOp, ok: bool, value: i32, x: f32) -> Self {
        self.answers.push((op, EeAreaEffectReply { ok, value, x, ..Default::default() }));
        self
    }
    fn related(mut self, relation: PlayerRelation) -> Self {
        self.answers.push((EeAreaEffectOp::Relation, EeAreaEffectReply { ok: true, relation, ..Default::default() }));
        self
    }
    fn position(mut self, x: f32, y: f32) -> Self {
        self.answers.push((EeAreaEffectOp::TargetPosition, EeAreaEffectReply { ok: true, x, y, ..Default::default() }));
        self
    }
    fn continent(mut self, tile: (i32, i32), value: i32) -> Self {
        self.continents.push((tile, value));
        self
    }
    fn ops(&self) -> Vec<EeAreaEffectOp> {
        self.log.iter().map(|c| c.op).collect()
    }
}

impl AreaEffectHost for Host {
    fn call(&mut self, call: &EeAreaEffectCall) -> EeAreaEffectReply {
        self.log.push(*call);
        if call.op == EeAreaEffectOp::Continent {
            let v = self.continents.iter().find(|(t, _)| *t == (call.a, call.b)).map_or(0, |(_, v)| *v);
            return EeAreaEffectReply { ok: true, value: v, ..Default::default() };
        }
        self.answers.iter().rev().find(|(op, _)| *op == call.op).map(|(_, r)| *r).unwrap_or_default()
    }
}

fn kind(number: u32) -> EEAreaEffectKind {
    EEAreaEffectKind::from_id(number).unwrap()
}

fn template(number: u32) -> EeAreaEffectTemplateFields {
    let kind = Some(kind(number));
    EeAreaEffectTemplateFields { kind, radius: 4.0, unit_set: 4, level: 3, max_level: 6, ..template_reset() }
}

fn effect(number: u32) -> EeAreaEffectFields {
    init(kind(number), 6, 2)
}

#[test]
fn the_template_constructor_and_init_fill_every_number() {
    let t = template_reset();
    assert_eq!((t.shape, t.mode, t.radius, t.unit_set, t.level), (1, 2, 1.0, -1, -1));
    assert_eq!((t.color_red, t.color_alpha, t.red, t.b64), (1.0, 0.15, -1.0, false));
    let mut d = EeAreaEffectData {
        id: 9,
        kind: 5,
        shape: 2,
        unit_set: 7,
        mode: 1,
        max_level: 4,
        level: 2,
        unused_value1: 11,
        unused_value3: 13,
        radius: 6.5,
        red: 0.25,
        green: 0.5,
        blue: 0.75,
        alpha: 0.3,
        unused_float: 1.5,
        unused_flag2: true,
        ..EeAreaEffectData::default()
    };
    d.name[0] = b'x' as c_char;
    let mut t = template_reset();
    template_init(&mut t, &d);
    assert_eq!((kind_number(t.kind), t.id, t.shape, t.unit_set, t.mode), (5, 9, 2, 7, 1));
    assert_eq!((t.max_level, t.level, t.l44, t.l48, t.l4c), (4, 2, 11, 0, 13));
    assert_eq!((t.radius, t.f60, t.b65, t.b64), (6.5, 1.5, true, false));
    assert_eq!((t.color_red, t.color_green, t.color_blue, t.color_alpha), (0.25, 0.5, 0.75, 0.3));
}

#[test]
fn the_kinds_and_the_morale_group() {
    assert!(!known_kind(0) && known_kind(1) && known_kind(8) && !known_kind(9));
    let e = init(EEAreaEffectKind::kAreaEffectMoraleFromBuildings, 6, 2);
    assert_eq!((e.max, e.count, e.dirty), (8, 0, true));
    assert_eq!(
        init(EEAreaEffectKind::kAreaEffectHealing, 6, 2),
        EeAreaEffectFields { kind: Some(kind(1)), ..Default::default() }
    );
    let grouped = |a, b| same_group(Some(kind(a)), Some(kind(b)));
    assert!(grouped(2, 5) && grouped(6, 2) && grouped(1, 1) && !grouped(1, 2) && !grouped(7, 8));
    assert!(is_immunity(&effect(3)) && is_immunity(&effect(4)) && !is_immunity(&effect(1)));
}

#[test]
fn the_player_modes() {
    let mut t = template(1);
    let mut h = Host::default().related(PlayerRelation { allied: true, ..Default::default() });
    t.mode = 2;
    assert!(affects_player(&mut h, &t, 1, 2));
    t.mode = 1;
    assert!(!affects_player(&mut h, &t, 1, 2) && affects_player(&mut h, &t, 2, 2));
    t.mode = 3;
    assert!(!affects_player(&mut h, &t, 1, 2));
    let mut war = Host::default().related(PlayerRelation { at_war: true, ..Default::default() });
    assert!(affects_player(&mut war, &t, 1, 2));
    let mut same = Host::default().related(PlayerRelation { at_war: true, same: true, ..Default::default() });
    assert!(!affects_player(&mut same, &t, 1, 1));
    t.mode = 4;
    assert!(affects_player(&mut h, &t, 1, 2));
    // reversed: 1 the others, 2 the enemies, 3 the friends
    t.mode = 1;
    assert!(affects_player_reversed(&mut h, &t, 1, 2) && !affects_player_reversed(&mut h, &t, 2, 2));
    t.mode = 2;
    assert!(affects_player_reversed(&mut war, &t, 1, 2) && !affects_player_reversed(&mut h, &t, 1, 2));
    t.mode = 3;
    assert!(affects_player_reversed(&mut same, &t, 1, 1) && !affects_player_reversed(&mut war, &t, 1, 2));
    t.mode = 4;
    assert!(!affects_player_reversed(&mut h, &t, 1, 2));
}

#[test]
fn the_area_tests_and_the_continents() {
    let mut t = template(1);
    let c = Ge2DPoint { x: 10.5, y: 10.5 };
    let mut h = Host::default();
    // a square of 4 * 1.5 = 6
    assert!(is_within(&mut h, &t, c, Ge2DPoint { x: 16.5, y: 4.5 }, 1.5, false));
    assert!(!is_within(&mut h, &t, c, Ge2DPoint { x: 16.6, y: 10.5 }, 1.5, false));
    assert!(h.log.is_empty(), "unit set 4: no continent test");
    t.shape = 2;
    assert!(!is_within(&mut h, &t, c, Ge2DPoint { x: 15.0, y: 15.0 }, 1.5, false));
    assert!(is_within(&mut h, &t, c, Ge2DPoint { x: 14.0, y: 14.0 }, 1.5, false));
    t.shape = 3;
    assert!(!is_within(&mut h, &t, c, c, 1.0, false));
    t.radius = 0.0;
    assert!(is_within(&mut h, &t, c, Ge2DPoint { x: 99.0, y: 99.0 }, 1.0, false));
    // other continents: false, unless a carried dock is on that planet
    let mut t = template(1);
    t.unit_set = 3;
    let mut h = Host::default().continent((12, 9), 5).continent((10, 10), 6);
    assert!(!is_within(&mut h, &t, c, Ge2DPoint { x: 12.9, y: 9.2 }, 1.0, true));
    assert_eq!(h.ops(), [EeAreaEffectOp::Continent, EeAreaEffectOp::Continent, EeAreaEffectOp::TargetCarrierPlanet]);
    assert_eq!((h.log[0].a, h.log[0].b, h.log[1].a, h.log[1].b), (12, 9, 10, 10));
    let mut h = Host::default().continent((12, 9), 5).continent((10, 10), 6).answer(
        EeAreaEffectOp::TargetCarrierPlanet,
        true,
        5,
        0.0,
    );
    assert!(is_within(&mut h, &t, c, Ge2DPoint { x: 12.9, y: 9.2 }, 1.0, true));
    let mut h = Host::default().continent((10, 10), 6);
    assert!(is_within(&mut h, &t, c, Ge2DPoint { x: 12.9, y: 9.2 }, 1.0, true), "continent 0: no second test");
    assert_eq!(h.log.len(), 1);
}

#[test]
fn strength_level_and_the_modifiers_by_kind() {
    let t = template(1);
    let mut h = Host::default()
        .answer(EeAreaEffectOp::OwnerHitPoints, true, 5, 0.0)
        .answer(EeAreaEffectOp::OwnerLeadership, true, 0, 4.5)
        .answer(EeAreaEffectOp::OwnerGarrisonBonus, true, 0, 1.25);
    assert_eq!(strength(&mut h, &effect(1), &t), 3);
    assert_eq!(strength(&mut h, &effect(2), &t), 3);
    assert_eq!(strength(&mut h, &effect(3), &t), 0);
    assert_eq!(strength(&mut h, &effect(8), &t), 6);
    assert_eq!(strength(&mut h, &effect(6), &t), 4, "lrintf(4.5) = 4");
    assert_eq!(strength(&mut h, &effect(7), &t), 12);
    let mut m = effect(5);
    m.count = 11;
    assert_eq!(level(&mut h, &m, &t), 8);
    m.count = 5;
    assert_eq!(strength(&mut h, &m, &t), 5);
    // damage less a tenth per level, the gather amount by the rate, the cloaking's strength
    assert_eq!(modify(&mut h, &m, &t, AreaModify::Damage, 1000), Some(500));
    assert_eq!(modify(&mut h, &m, &t, AreaModify::Gather, 1000), None);
    assert_eq!(modify(&mut h, &effect(7), &t, AreaModify::Gather, 1000), Some(1250));
    assert_eq!(modify(&mut h, &effect(8), &t, AreaModify::Cloak, 1000), Some(6));
    assert_eq!(modify(&mut h, &effect(1), &t, AreaModify::Damage, 1000), None);
    m.count = 30;
    m.max = 30;
    assert_eq!(modify(&mut h, &m, &t, AreaModify::Damage, 37), Some(0), "the level capped at 10");
    m.count = -3;
    assert_eq!(modify(&mut h, &m, &t, AreaModify::Damage, 37), Some(37), "and at 0");
    let mut dead = Host::default().answer(EeAreaEffectOp::OwnerLeadership, true, 0, 4.5);
    assert_eq!(level(&mut dead, &effect(6), &t), 0);
    assert_eq!(dead.ops(), [EeAreaEffectOp::OwnerHitPoints]);
    let mut big = Host::default().answer(EeAreaEffectOp::OwnerGarrisonBonus, true, 0, 30.0);
    assert_eq!(strength(&mut big, &effect(7), &t), 100);
    let mut low = Host::default().answer(EeAreaEffectOp::OwnerGarrisonBonus, true, 0, -2.0);
    assert_eq!(modify(&mut low, &effect(7), &t, AreaModify::Gather, 1000), Some(0));
}

#[test]
fn covers_by_kind_in_the_originals_order() {
    let mut t = template(2);
    t.unit_set = 9;
    let point = Ge2DPoint { x: 10.0, y: 10.0 };
    let all = || {
        Host::default()
            .answer(EeAreaEffectOp::TargetInSet, true, 0, 0.0)
            .related(PlayerRelation { allied: true, ..Default::default() })
            .answer(EeAreaEffectOp::TargetBuilt, true, 0, 0.0)
            .answer(EeAreaEffectOp::TargetRepairable, true, 0, 0.0)
            .answer(EeAreaEffectOp::OwnerScale, true, 0, 2.0)
            .position(17.0, 10.0)
    };
    use EeAreaEffectOp::*;
    let mut h = all();
    assert!(covers(&mut h, &effect(2), &t, 1, 2, point));
    assert_eq!(h.ops(), [OwnerScale, TargetInSet, Relation, TargetBuilt, TargetPosition, Continent]);
    assert_eq!(h.log[1].a, 9);
    let mut h = all();
    assert!(covers(&mut h, &effect(1), &t, 1, 2, point));
    assert_eq!(h.ops()[..2], [TargetRepairable, OwnerScale]);
    let mut h = all().answer(TargetRepairable, false, 0, 0.0);
    assert!(!covers(&mut h, &effect(1), &t, 1, 2, point));
    assert_eq!(h.ops(), [TargetRepairable]);
    // the cloaking: no built test, the tech node test, the scale after the position
    let mut h = all().answer(TargetBuilt, false, 0, 0.0);
    assert!(covers(&mut h, &effect(8), &t, 1, 2, point));
    assert_eq!(h.ops(), [TargetInSet, TargetTechKind4, Relation, TargetPosition, OwnerScale, Continent]);
    let mut h = all().answer(TargetTechKind4, true, 0, 0.0);
    assert!(!covers(&mut h, &effect(8), &t, 1, 2, point));
    // outside the doubled square, not built
    let mut h = all().position(22.5, 10.0);
    assert!(!covers(&mut h, &effect(2), &t, 1, 2, point));
    let mut h = all().answer(TargetBuilt, false, 0, 0.0);
    assert!(!covers(&mut h, &effect(5), &t, 1, 2, point));
    // radius 0: everyone in the set
    t.radius = 0.0;
    let mut h = all();
    assert!(covers(&mut h, &effect(3), &t, 1, 2, point));
    assert!(!h.ops().contains(&TargetPosition));
}

#[test]
fn the_world_steps_by_kind() {
    assert!(affects_cloak(&effect(8)));
    assert!(!affects_cloak(&effect(1)));
    assert!(!affects_cloak(&effect(5)));
    assert!(camouflage_active(true, 0x8000_0000, false));
    assert!(!camouflage_active(true, 0x8000_0001, false));
    assert!(!camouflage_active(false, 0, false));
    assert!(camouflage_active(false, 1, true));
    assert_eq!(healed_points((50, 100), false, 3, 2000.0), Some(56));
    assert_eq!(healed_points((98, 100), false, 3, 100.0), Some(99));
    assert_eq!(healed_points((98, 100), false, 3, 9000.0), Some(100));
    assert_eq!(healed_points((0, 100), false, 3, 2000.0), None);
    assert_eq!(healed_points((5, 100), true, 3, 2000.0), None);
}

#[test]
fn the_building_count() {
    use EeAreaEffectOp::*;
    let mut t = template(5);
    t.radius = 3.0;
    let mut e = effect(5);
    // the tile's middle: the rectangle one larger to the right and the bottom
    let mut h = Host::default().answer(OwnerScale, true, 0, 1.0);
    recount(&mut h, &mut e, &t, Ge2DPoint { x: 20.5, y: 30.5 }, |area| {
        assert_eq!(area.rect, (17, 27, 23, 33));
        assert!(area.includes((16, 26), 2));
        assert!(area.includes((23, 33), 1));
        assert!(!area.includes((16, 26), 1));
        assert!(!area.includes((24, 33), 2));
        12
    });
    assert_eq!((e.count, e.dirty), (8, false), "capped at the maximum");
    // not flagged: nothing counted (the radius still read)
    let mut h = Host::default();
    recount(&mut h, &mut e, &t, Ge2DPoint { x: 20.5, y: 30.5 }, |_| panic!());
    assert_eq!(h.ops(), [OwnerScale]);
    mark_dirty(&mut e);
    assert!(e.dirty);
    // the tile's corner, a circle: the range squared from the tile
    t.shape = 2;
    let mut h = Host::default().answer(OwnerScale, true, 0, 1.5);
    recount(&mut h, &mut e, &t, Ge2DPoint { x: 20.0, y: 30.9 }, |area| {
        assert_eq!(area.rect, (16, 26, 23, 33));
        assert_eq!(area.circle, Some((20, 30, 20.25)));
        assert!(area.includes((16, 28), 1));
        assert!(!area.includes((16, 27), 3));
        3
    });
    assert_eq!(e.count, 3);
    // a negative cap counts none
    let mut n = effect(5);
    n.max = -1;
    let mut h = Host::default();
    recount(&mut h, &mut n, &template(5), Ge2DPoint { x: 1.0, y: 1.0 }, |_| 3);
    assert_eq!(n.count, 0);
    let mut h = Host::default();
    let mut other = effect(2);
    recount(&mut h, &mut other, &t, Ge2DPoint { x: 1.0, y: 1.0 }, |_| panic!());
    mark_dirty(&mut other);
    assert!(h.log.is_empty() && !other.dirty);
}

#[test]
fn the_checksum_sums_the_bits_as_long() {
    let mut e = effect(1);
    e.player = 2;
    let x = 1.5f32.to_bits() as i32 as i32;
    let y = (-2.0f32).to_bits() as i32 as i32;
    assert_eq!(checksum(&e, Ge2DPoint { x: 1.5, y: -2.0 }, 7), x.wrapping_add(y).wrapping_add(9));
    assert_eq!(scale(&mut Host::default()), 1.0);
    assert_eq!(radius(&mut Host::default().answer(EeAreaEffectOp::OwnerScale, true, 0, 2.5), &template(1)), 10.0);
}

#[test]
fn clearing_generated_effects_leaves_incoming_effects_in_order() {
    use UnitEffectList::{Affecting, Generated};
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<EeAreaEffectList>();
    assert_send_sync::<EeAreaEffectTemplateList>();
    let mut unit = crate::world::unit_fields::EeUnitsComplexUnitFields::default();
    let first = AreaEffectHandle::from_raw(41).unwrap();
    let second = AreaEffectHandle::from_raw(51).unwrap();
    Generated.get_mut(&mut unit).items.push(first);
    Affecting.get_mut(&mut unit).items.extend([second, first]);
    Generated.get_mut(&mut unit).clear();
    assert!(unit.area_effects.is_empty());
    assert_eq!(Affecting.get(&unit).items(), [second, first]);
    assert_eq!(unit.affecting_area_effects.items(), [second, first]);
    assert_eq!(AreaEffectHandle::from_raw(0), None);
}
