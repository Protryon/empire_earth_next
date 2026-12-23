use super::*;
use crate::geom::graphic::{GraphicPart, Tag};
use crate::ids::{ClassId, UnitHandle};
use crate::world::{Unit, UnitClass};

#[derive(Default)]
pub(crate) struct Mock {
    pub world: crate::World,
    pub part: GraphicPart,
    pub chains: Vec<(Tag, u32)>,
    pub steps: usize,
    boxes: usize,
    models: std::cell::Cell<usize>,
    pub reads: std::cell::Cell<usize>,
    walls: Vec<(i32, i32)>,
    above: bool,
    wall: u64,
    pub capture: bool,
    pub records: Vec<Record>,
}

impl Mock {
    pub fn recording() -> Self {
        Self { capture: true, ..Default::default() }
    }
    pub fn unit(&mut self, id: u32) -> u64 {
        let mut u = Box::new(Unit::new(true));
        u.rts.mUnitID = id;
        u.unit.mHitPoints = 5;
        let (i, h) = self.world.units_mut().insert(u, true);
        self.world.units_mut().get_mut(i).unwrap().unit.mComplexUnit = Some(i);
        h
    }
    pub fn edit(&mut self, h: u64) -> &mut Unit {
        self.world.units_mut().get_by_handle_mut(h).unwrap()
    }
    pub fn tag(&mut self, n: u32) -> Tag {
        let tag = (crate::geom::model_handle::ModelHandle::new(1, std::num::NonZeroU32::MIN), n);
        self.part.points.push(tag);
        self.part.tag_count = Some(self.part.points.len());
        tag
    }
}

impl Mock {
    fn tile_top_above(&mut self, x: i32, y: i32, _height: f32, _bare: bool) -> (bool, Option<UnitHandle>) {
        self.walls.push((x, y));
        (self.above, UnitHandle::from_u64(self.wall))
    }
}

impl LfHost for Mock {
    type Model = u64;
    fn read_line<R>(&self, read: impl FnOnce(&crate::World) -> R, _sim_world: &crate::World) -> R {
        self.reads.set(self.reads.get() + 1);
        read(&self.world)
    }
    fn model(&self, _: &crate::World, _: Option<&Unit>) -> u64 {
        self.models.set(self.models.get() + 1);
        30
    }
    fn weapon(&mut self, model: &u64, sample: WeaponSample) -> WeaponPose {
        let WeaponSample { index, frame, .. } = sample;
        assert_eq!(*model, 30);
        let part = std::mem::take(&mut self.part);
        let chain = part.points.get(index).map(|point| {
            self.chains.push((*point, frame));
            TagChain {
                point: [0.5, 0.25, 1.5],
                transforms: vec![[1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]; self.steps],
            }
        });
        WeaponPose { count: part.tag_count, has_turrets: part.turrets > 0, turret: part.turret_for(index), chain }
    }
    fn box_top(&mut self, model: &u64, _: usize, _: u32) -> [f32; 3] {
        assert_eq!(*model, 30);
        self.boxes += 1;
        [0.5, 0.25, 1.5]
    }
    fn sound_frame(&mut self, model: &u64) -> u32 {
        assert_eq!(*model, 30);
        7
    }
    fn active_capture(&self, w: &crate::World) -> CombatCapture {
        CombatCapture(self.capture.then(|| w.shared.recording.clone()))
    }
    fn commit(&mut self, record: &Record) {
        self.records.push(record.clone());
    }
}

fn words(r: &Record) -> Vec<i32> {
    r.data.chunks(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

#[test]
fn tags_are_first_letter_low() {
    assert_eq!(TAG_CBLB, 0x424c_4243);
    assert_eq!(TAG_CBWP & 0xff, u32::from(b'C'));
    assert_eq!(TAG_CBTL >> 24, u32::from(b'L'));
}

#[test]
fn tile_line_records_its_input_and_tiles() {
    let mut m = Mock { capture: true, ..Default::default() };
    let capture = m.active_capture(&m.world);
    let tiles = tile_line_recorded(|r| m.commit(r), &capture, [0, 0], [3, 0], true, false);
    assert_eq!(tiles, tile_line(0, 0, 3, 0, true, false));
    let w = words(&m.records[0]);
    assert_eq!(&w[..7], &[0, 0, 3, 0, 1, 0, tiles.len() as i32]);
    assert_eq!(w.len(), 7 + 2 * tiles.len());
    let mut m = Mock::default();
    let capture = m.active_capture(&m.world);
    tile_line_recorded(|r| m.commit(r), &capture, [0, 0], [3, 0], true, false);
    assert!(m.records.is_empty());
}

#[test]
fn a_near_or_skipping_shot_asks_nothing_of_the_walls() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { capture: true, ..Default::default() };
    let a = m.unit(10);
    let b = m.unit(20);
    let (blocked, blocker, _, _) = line_to_unit_blocked(
        &mut m,
        UnitHandle::from_u64(a),
        UnitHandle::from_u64(b),
        LineCheck::Shot,
        Mock::tile_top_above,
        sim_world,
    );
    assert!(!blocked);
    assert_eq!(blocker, None);
    assert!(m.walls.is_empty());
    let w = words(&m.records[0]);
    assert_eq!(&w[..2], &[10, 20]);
    assert_eq!(&w[w.len() - 2..], &[0, -1]);
}

#[test]
fn high_fire_skips_range_records_but_not_shot_records() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { capture: true, ..Default::default() };
    let a = m.unit(10);
    let b = m.unit(20);
    let id = ClassId::new(4);
    let mut class = UnitClass::new();
    class.fields.mShootsHigh = true;
    m.edit(a).rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    m.world.unit_classes_mut().insert(id, class);
    m.edit(a).unit.mUnitClass = Some(id);
    assert!(
        !line_to_unit_blocked(
            &mut m,
            UnitHandle::from_u64(a),
            UnitHandle::from_u64(b),
            LineCheck::Range,
            Mock::tile_top_above,
            sim_world
        )
        .0
    );
    assert!(m.records.is_empty());
    assert!(
        !line_to_unit_blocked(
            &mut m,
            UnitHandle::from_u64(a),
            UnitHandle::from_u64(b),
            LineCheck::Shot,
            Mock::tile_top_above,
            sim_world
        )
        .0
    );
    assert_eq!(m.records[0].tag, TAG_CBLB);
}

#[test]
fn a_blocking_wall_is_the_blocker() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock { capture: true, above: true, ..Default::default() };
    let a = m.unit(10);
    let b = m.unit(20);
    m.wall = m.unit(770);
    let id = ClassId::new(4);
    let mut class = UnitClass::new();
    class.fields.mIsMelee = true;
    m.world.unit_classes_mut().insert(id, class);
    m.edit(a).unit.mUnitClass = Some(id);
    m.edit(b).rts.mTileX = 6;
    let (blocked, blocker, _, _) = line_to_unit_blocked(
        &mut m,
        UnitHandle::from_u64(a),
        UnitHandle::from_u64(b),
        LineCheck::Shot,
        Mock::tile_top_above,
        sim_world,
    );
    assert!(blocked);
    assert_eq!(blocker, Some(UnitHandle::from_u64(m.wall)));
    assert!(!m.walls.is_empty());
    // the melee shot is bare: no weapon point, no target top
    assert_eq!(m.models.get(), 0);
    let w = words(m.records.iter().find(|r| r.tag == TAG_CBLB).unwrap());
    assert_eq!(&w[w.len() - 2..], &[1, 770]);
    // the bare start height's CBWP and the tile line's CBTL come first
    assert_eq!(m.records.iter().map(|r| r.tag).collect::<Vec<_>>(), vec![TAG_CBWP, TAG_CBTL, TAG_CBLB]);
}

#[test]
fn the_weapon_point_walks_the_model_chain() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    let a = m.unit(1);
    let tag = m.tag(50);
    m.steps = 2;
    m.edit(a).physical_model.frame = 4;
    let capture = m.active_capture(&m.world);
    assert!(start_height(&mut m, &capture, UnitHandle::from_u64(a), false, sim_world).is_finite());
    assert_eq!(m.reads.get(), 1);
    assert_eq!(m.chains, [(tag, 4)]);
    assert_eq!(m.boxes, 0);
    start_height(&mut m, &capture, UnitHandle::from_u64(a), false, sim_world);
    assert_eq!(m.boxes, 1);
}

#[test]
fn missing_and_empty_tag_lists_capture_distinct_states() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::recording();
    let a = m.unit(1);
    let capture = m.active_capture(&m.world);
    start_height(&mut m, &capture, UnitHandle::from_u64(a), false, sim_world);
    m.part.tag_count = Some(0);
    start_height(&mut m, &capture, UnitHandle::from_u64(a), false, sim_world);
    assert_eq!(m.boxes, 2);
    assert_eq!(words(&m.records[0])[1], 0);
    assert_eq!(words(&m.records[1])[1], 1);
}

#[test]
fn a_turret_reads_its_angle_when_found() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::recording();
    let a = m.unit(1);
    m.edit(a).complex.mTurretAngles.push(0.5);
    let tag = m.tag(9);
    m.part.turrets = 1;
    m.part.turret_models.push(Some(tag.0));
    let capture = m.active_capture(&m.world);
    start_height(&mut m, &capture, UnitHandle::from_u64(a), false, sim_world);
    assert_eq!(&words(&m.records[0])[19..21], &[1, 0.5_f32.to_bits() as i32]);
    assert_eq!(m.chains, [(tag, 0)]);
    m.edit(a).complex.mTurretAngles.clear();
    m.tag(9);
    m.part.turrets = 1;
    start_height(&mut m, &capture, UnitHandle::from_u64(a), false, sim_world);
    assert_eq!(&words(&m.records[1])[19..21], &[0, 0]);
}

#[test]
fn target_top_needs_a_complex_unit() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    let a = m.unit(1);
    m.edit(a).unit.mComplexUnit = None;
    assert_eq!(target_top(&mut m, UnitHandle::from_u64(a), sim_world).present, 0);
    let b = m.unit(2);
    m.edit(b).unit.mHitPoints = 7;
    m.edit(b).physical_model.location.m[2][3] = 4.;
    m.edit(a).unit.mComplexUnit = m.edit(b).unit.mComplexUnit;
    assert_eq!(m.models.get(), 0);
    let t = target_top(&mut m, UnitHandle::from_u64(a), sim_world);
    assert_eq!((m.reads.get(), m.models.get()), (2, 1));
    assert_eq!((t.present, t.box_top, t.hit_points, t.z), (1, 1.5, 7, 4.));
}

#[test]
fn queued_line_commit_keeps_the_original_session() {
    use crate::app::capture::{record_bytes, tests::recorded_as};
    let mut expected = Vec::new();
    let outer = recorded_as("shot", |owner| {
        let capture = CombatCapture::new(owner);
        let mut m = Mock::default();
        tile_line_recorded(|r| m.commit(r), &capture, [1, 1], [3, 2], false, true);
        let record = &m.records[0];
        expected = record_bytes(TAG_CBTL, &record.data);
        let nested = recorded_as("other", |_| record.commit());
        assert!(nested.is_empty());
    });
    assert_eq!(outer, expected);
}
