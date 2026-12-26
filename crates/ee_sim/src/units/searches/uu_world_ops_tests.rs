use super::*;
use crate::ids::{PlayerHandle, SavedUnitId, UnitClassHandle, UnitHandle};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Event {
    UnitId,
    AddBuildTarget,
    ClearGoals,
    StartIdle,
    ActionChanged,
    IsAmbient,
    ClassType,
    Deletable,
    ResourceAmount,
    Kill,
    PlayerKill,
    StepAside,
    UnitUnderMouse,
    WorldUnit,
    Complex,
    Player,
    TransportCapacity,
    CargoRoom,
    TypeWeight,
    TypeCanEnter,
    CreateUnit,
    RaisedCorners,
    SetHitPoints,
    TileVisibility,
    AddUnseen,
    Pay,
    IsWallNotTower,
    AddConstructionSite,
    MaxHitPoints,
    SpaceWallAvailable,
    SpaceEnergyWall,
    Paid,
    SetPaid,
    Category,
    ComplexBuilt,
    ComplexStatsScale,
    ComplexHitPoints,
    ComplexMaxHitPoints,
    HitPoints,
    HasComplex,
    TopPoint,
    Scale,
    Apply,
    Position,
    GateCarrierPosition,
    GateLinkedPosition,
    BoxTop,
}
use Event::*;

#[derive(Default)]
struct Mock {
    reads: usize,
    log: Vec<(char, Event, u64, i32)>,
    world: HashMap<(Event, u64), u64>,
    world_any: HashMap<Event, u64>,
    floats: HashMap<Event, f32>,
    spots: HashMap<Event, i32>,
    notes: Vec<(i32, i32, i32)>,
    created_tiles: Vec<[i32; 2]>,
    shaped: Vec<(u64, i32, i32)>,
}

impl Mock {
    fn record(&mut self, event: Event, unit: u64, x: i32) -> u64 {
        self.log.push(('w', event, unit, x));
        self.world.get(&(event, unit)).or_else(|| self.world_any.get(&event)).copied().unwrap_or_default()
    }
    fn record_point(&mut self, event: Event, unit: u64) -> i32 {
        self.log.push(('s', event, unit, 0));
        self.spots.get(&event).copied().unwrap_or_default()
    }
}
impl Records for Mock {
    fn top_point(&mut self, unit: Option<UnitHandle>) -> Option<[f32; 3]> {
        (self.record_point(TopPoint, UnitHandle::opt_u64(unit)) != 0).then_some([1., 2., 3.])
    }
    fn box_top(&mut self, unit: Option<UnitHandle>) -> [f32; 3] {
        self.record_point(BoxTop, UnitHandle::opt_u64(unit));
        [0., 0., -7.]
    }
    fn tile_visibility(&mut self, unit: Option<UnitHandle>, _player: Option<PlayerHandle>) -> u32 {
        self.record(TileVisibility, UnitHandle::opt_u64(unit), 0) as u32
    }

    fn unit_id(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.record(UnitId, UnitHandle::opt_u64(unit), 0) as i32
    }
    fn space_wall_available(&mut self, _player: Option<PlayerHandle>) -> bool {
        self.record(SpaceWallAvailable, 0, 0) != 0
    }
    fn class_type(&mut self, unit: Option<UnitHandle>) -> ClassId {
        ClassId::new(self.record(ClassType, UnitHandle::opt_u64(unit), 0) as u16)
    }
    fn deletable(&mut self, unit: Option<UnitHandle>) -> bool {
        self.record(Deletable, UnitHandle::opt_u64(unit), 0) != 0
    }
    fn resource_amount(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.record(ResourceAmount, UnitHandle::opt_u64(unit), 0) as i32
    }
    fn complex(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.record(Complex, UnitHandle::opt_u64(unit), 0))
    }
    fn player(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(self.record(Player, UnitHandle::opt_u64(unit), 0))
    }
    fn transport_capacity(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.record(TransportCapacity, UnitHandle::opt_u64(unit), 0) as i32
    }
    fn cargo_room(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.record(CargoRoom, UnitHandle::opt_u64(unit), 0) as i32
    }
    fn is_wall_not_tower(&mut self, unit: Option<UnitHandle>) -> bool {
        self.record(IsWallNotTower, UnitHandle::opt_u64(unit), 0) != 0
    }
    fn max_hit_points(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.record(MaxHitPoints, UnitHandle::opt_u64(unit), 0) as i32
    }
    fn paid(&mut self, unit: Option<UnitHandle>) -> bool {
        self.record(Paid, UnitHandle::opt_u64(unit), 0) != 0
    }
    fn category(&mut self, unit: Option<UnitHandle>) -> Option<EEUnitCategory> {
        EEUnitCategory::from_id(self.record(Category, UnitHandle::opt_u64(unit), 0) as u32)
    }
    fn complex_built(&mut self, unit: Option<UnitHandle>) -> bool {
        self.record(ComplexBuilt, UnitHandle::opt_u64(unit), 0) != 0
    }
    fn unit_under_mouse(&mut self) -> Option<SavedUnitId> {
        match self.record(UnitUnderMouse, 0, 0) {
            0 => None,
            id => Some(SavedUnitId::new(id as u32)),
        }
    }
    fn world_unit(&mut self, id: SavedUnitId) -> Option<UnitHandle> {
        UnitHandle::from_u64(self.record(WorldUnit, 0, id.raw() as i32))
    }
    fn type_weight(&mut self, kind: ClassId) -> i32 {
        self.record(TypeWeight, 0, kind.raw().into()) as i32
    }
    fn type_can_enter(&mut self, unit: Option<UnitHandle>, kind: ClassId) -> bool {
        self.record(TypeCanEnter, UnitHandle::opt_u64(unit), kind.raw().into()) != 0
    }
    fn stats_scale(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.log.push(('f', ComplexStatsScale, UnitHandle::opt_u64(unit), 0));
        self.floats.get(&ComplexStatsScale).copied().unwrap_or_default()
    }
    fn complex_hp(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.log.push(('f', ComplexHitPoints, UnitHandle::opt_u64(unit), 0));
        self.floats.get(&ComplexHitPoints).copied().unwrap_or_default()
    }
    fn complex_max_hp(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.log.push(('f', ComplexMaxHitPoints, UnitHandle::opt_u64(unit), 0));
        self.floats.get(&ComplexMaxHitPoints).copied().unwrap_or_default()
    }
    fn position(&mut self, unit: Option<UnitHandle>) -> [f32; 3] {
        self.record_point(Position, UnitHandle::opt_u64(unit));
        [7., 8., 9.]
    }
    fn hit_points(&mut self, unit: Option<UnitHandle>) -> i32 {
        self.record_point(HitPoints, UnitHandle::opt_u64(unit))
    }
    fn has_complex(&mut self, unit: Option<UnitHandle>) -> bool {
        self.record_point(HasComplex, UnitHandle::opt_u64(unit)) != 0
    }
    fn is_ambient(&mut self, unit: Option<UnitHandle>) -> bool {
        self.record(IsAmbient, UnitHandle::opt_u64(unit), 0) != 0
    }
    fn gate_positions(&mut self, unit: Option<UnitHandle>) -> [[f32; 3]; 2] {
        self.record_point(GateCarrierPosition, UnitHandle::opt_u64(unit));
        self.record_point(GateLinkedPosition, UnitHandle::opt_u64(unit));
        [[7., 8., 9.], [4., 5., 6.]]
    }
    fn scale(&mut self, unit: Option<UnitHandle>) -> f32 {
        self.record_point(Scale, UnitHandle::opt_u64(unit));
        2.
    }
    fn apply(&mut self, unit: Option<UnitHandle>, point: [f32; 3]) -> [f32; 3] {
        self.record_point(Apply, UnitHandle::opt_u64(unit));
        point.map(|v| v + 10.)
    }
}
impl UuOps for Mock {
    fn read<R>(&mut self, f: impl FnOnce(&mut dyn Records) -> R, _sim_world: &crate::World) -> R {
        self.reads += 1;
        f(self)
    }
    fn add_build_target(
        &mut self,
        unit: Option<UnitHandle>,
        _piece: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        self.record(AddBuildTarget, UnitHandle::opt_u64(unit), 0);
    }
    fn clear_goals(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.record(ClearGoals, UnitHandle::opt_u64(unit), 0);
    }
    fn start_idle(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.record(StartIdle, UnitHandle::opt_u64(unit), 0);
    }
    fn action_changed(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.record(ActionChanged, UnitHandle::opt_u64(unit), 0);
    }
    fn kill(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.record(Kill, UnitHandle::opt_u64(unit), 0);
    }
    fn player_kill(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.record(PlayerKill, UnitHandle::opt_u64(unit), 0);
    }
    fn step_aside(&mut self, movement: crate::units::uu_world::SiteMove, _sim_world: &mut crate::World) {
        self.record(StepAside, UnitHandle::opt_u64(movement.complex), movement.at[0]);
    }
    fn create_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        _player: Option<PlayerHandle>,
        at: [i32; 2],
        _foundation: bool,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        self.created_tiles.push(at);
        UnitHandle::from_u64(self.record(CreateUnit, UnitClassHandle::opt_u64(class), at[0]))
    }
    fn set_hit_points(&mut self, unit: Option<UnitHandle>, amount: i32, _sim_world: &mut crate::World) {
        self.record(SetHitPoints, UnitHandle::opt_u64(unit), amount);
    }
    fn add_unseen(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        self.record(AddUnseen, UnitHandle::opt_u64(unit), 0);
    }
    fn pay(&mut self, class: Option<UnitClassHandle>, _player: Option<PlayerHandle>, _sim_world: &mut crate::World) {
        self.record(Pay, UnitClassHandle::opt_u64(class), 0);
    }
    fn finish_wall(
        &mut self,
        unit: Option<UnitHandle>,
        completed_by: Option<Option<PlayerHandle>>,
        sim_world: &mut crate::World,
    ) {
        if completed_by.is_some_and(|player| self.read(|r| needs_energy_wall(r, unit, player), sim_world)) {
            self.record(SpaceEnergyWall, UnitHandle::opt_u64(unit), 0);
        }
        if completed_by.is_none() && self.read(|r| r.is_wall_not_tower(unit), sim_world) {
            self.record(AddConstructionSite, UnitHandle::opt_u64(unit), 0);
        }
        if !self.read(|r| r.paid(unit), sim_world) {
            self.record(SetPaid, UnitHandle::opt_u64(unit), 0);
        }
    }
    fn note_event(&mut self, [a, b, c]: [i32; 3], _: &crate::World) {
        self.notes.push((a, b, c));
    }
    fn shape_new_wall(
        &mut self,
        piece: Option<UnitHandle>,
        at: [i32; 2],
        corner: i32,
        _sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let complex = self.complex(piece);
        assert_eq!(self.created_tiles.last(), Some(&at));
        let raised = self.record(RaisedCorners, 0, at[0]) as i32;
        self.shaped.push((UnitHandle::opt_u64(complex), corner, raised));
        complex
    }
}

impl Mock {
    fn which(&self) -> Vec<Event> {
        self.log.iter().map(|l| l.1).collect()
    }
}

#[test]
fn notes_come_before_their_statements() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    m.world.insert((UnitId, 5), 50);
    m.world.insert((UnitId, 6), 60);
    let words = build_target_note(&mut m, Some(UnitHandle::fixture(5)), Some(UnitHandle::fixture(6)));
    m.note_event(words, sim_world);
    m.add_build_target(Some(UnitHandle::fixture(5)), Some(UnitHandle::fixture(6)), sim_world);
    assert_eq!(m.reads, 0);
    assert_eq!(m.notes, vec![(50, 60, 1)]);
    assert_eq!(m.which(), vec![UnitId, UnitId, AddBuildTarget]);
    let mut m = Mock::default();
    restart_idle(&mut m, Some(UnitHandle::fixture(5)), sim_world);
    assert_eq!(m.which(), vec![UnitId, ClearGoals, StartIdle, ActionChanged]);
    let mut m = Mock::default();
    let movement = crate::units::uu_world::SiteMove {
        complex: Some(UnitHandle::fixture(5)),
        player: Some(PlayerHandle::fixture(1)),
        class: Some(UnitClassHandle::fixture(2)),
        at: [3, 4],
        force: true,
        id: 50,
    };
    step_aside(&mut m, movement, sim_world);
    assert_eq!(m.reads, 0);
    assert_eq!(m.notes, vec![(50, 3, 4)]);
    assert_eq!(*m.which().last().unwrap(), StepAside);
}

#[test]
fn clear_ambient_only_a_deletable_ambient() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    assert_eq!(ambient_resource(&mut m, Some(UnitHandle::fixture(5))), None);
    assert_eq!(m.which(), vec![IsAmbient]);
    let mut m = Mock::default();
    m.world_any.insert(IsAmbient, 1);
    m.world_any.insert(Deletable, 1);
    m.world_any.insert(ResourceAmount, 3);
    assert_eq!(ambient_resource(&mut m, Some(UnitHandle::fixture(5))), Some(true));
    kill_ambient(&mut m, Some(UnitHandle::fixture(5)), sim_world);
    assert_eq!(m.which(), vec![IsAmbient, ClassType, Deletable, ResourceAmount, Kill, PlayerKill]);
    let mut m = Mock::default();
    m.world_any.insert(IsAmbient, 1);
    m.world_any.insert(ClassType, 0xdf);
    assert_eq!(ambient_resource(&mut m, Some(UnitHandle::fixture(5))), None);
    assert_eq!(m.which(), vec![IsAmbient, ClassType]);
}

#[test]
fn editor_transport_checks_in_order() {
    let mut m = Mock::default();
    assert!(!editor_transport_takes(&mut m, Some(PlayerHandle::fixture(9)), ClassId::new(3)));
    assert_eq!(m.which(), vec![UnitUnderMouse]);
    let mut m = Mock::default();
    m.world_any.insert(UnitUnderMouse, 4);
    m.world_any.insert(WorldUnit, 40);
    m.world_any.insert(Complex, 41);
    m.world_any.insert(Player, 9);
    m.world_any.insert(TransportCapacity, 2);
    m.world_any.insert(CargoRoom, 5);
    m.world_any.insert(TypeWeight, 5);
    m.world_any.insert(TypeCanEnter, 1);
    assert!(editor_transport_takes(&mut m, Some(PlayerHandle::fixture(9)), ClassId::new(3)));
    assert_eq!(m.reads, 0, "all checks use the supplied records");
    assert_eq!(m.log[1], ('w', WorldUnit, 0, 4));
    assert_eq!(m.log.last().unwrap(), &('w', TypeCanEnter, 41, 3));
}

#[test]
fn wall_piece_foundation_and_built() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    m.world_any.insert(CreateUnit, 70);
    m.world_any.insert(Complex, 71);
    m.world_any.insert(RaisedCorners, 2);
    m.world_any.insert(TileVisibility, 1);
    use crate::units::uu_world::WallPlacement;
    make_wall_piece(
        &mut m,
        Some(UnitClassHandle::fixture(1)),
        Some(PlayerHandle::fixture(2)),
        [3, 4],
        5,
        &mut WallPlacement::Foundation,
        sim_world,
    );
    assert_eq!(m.created_tiles, [[3, 4]]);
    assert_eq!(m.shaped, vec![(71, 5, 2)]);
    let w = m.which();
    assert_eq!(w.iter().filter(|&&c| c == TileVisibility).count(), 2);
    assert!(w.contains(&AddUnseen) && w.contains(&Pay));
    assert_eq!(&w[w.len() - 2..], &[Paid, SetPaid]);
    let mut m = Mock::default();
    m.world_any.insert(MaxHitPoints, 300);
    m.world_any.insert(Paid, 1);
    m.world_any.insert(ClassType, 0x2fe);
    m.world_any.insert(SpaceWallAvailable, 1);
    m.world_any.insert(Complex, 71);
    let mut completed = Vec::new();
    make_wall_piece(
        &mut m,
        Some(UnitClassHandle::fixture(1)),
        Some(PlayerHandle::fixture(2)),
        [3, 4],
        5,
        &mut WallPlacement::Complete(&mut |unit, _| completed.push(unit)),
        sim_world,
    );
    assert_eq!(completed, [Some(UnitHandle::fixture(71))]);
    assert!(m.log.contains(&('w', SetHitPoints, 0, 300)));
    let w = m.which();
    assert!(w.contains(&SpaceEnergyWall) && !w.contains(&SetPaid));
}

#[test]
fn wall_rise_of_a_gate_and_of_a_site() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    m.world_any.insert(Category, 0x19);
    m.world_any.insert(ComplexBuilt, 1);
    m.floats.insert(ComplexStatsScale, 2.0);
    assert_eq!(wall_rise(&mut m, Some(UnitHandle::fixture(5)), sim_world), 2.4);
    assert_eq!(m.reads, 1);
    assert!(!m.log.iter().any(|l| l.1 == BoxTop));
    let mut m = Mock::default();
    m.floats.insert(ComplexStatsScale, 2.0);
    m.floats.insert(ComplexHitPoints, 1.0);
    m.floats.insert(ComplexMaxHitPoints, 4.0);
    // the box top (0, 0, -7) through the location (+10): z 3
    assert_eq!(wall_rise(&mut m, Some(UnitHandle::fixture(5)), sim_world), 1.5);
    assert_eq!(m.reads, 1);
    assert_eq!(m.log.iter().filter(|l| l.0 == 's').map(|l| l.1).collect::<Vec<_>>(), vec![BoxTop, Apply]);
}

#[test]
fn drop_point_of_the_dead_and_the_living() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    m.spots.insert(HitPoints, 3);
    assert_eq!(m.read(|r| drop_point(r, Some(UnitHandle::fixture(5))), sim_world), [7.0, 8.0, 9.0]);
    assert_eq!(m.reads, 1);
    assert_eq!(m.which(), [HitPoints, Position]);
    let mut m = Mock::default();
    m.spots.insert(HasComplex, 1);
    assert_eq!(m.read(|r| drop_point(r, Some(UnitHandle::fixture(5))), sim_world), [7.0, 8.0, 9.0]);
    assert_eq!(m.reads, 1);
    assert_eq!(m.which(), [HitPoints, HasComplex, TopPoint, Position]);
    let mut m = Mock::default();
    m.spots.insert(HasComplex, 1);
    m.spots.insert(TopPoint, 1);
    assert_eq!(m.read(|r| drop_point(r, Some(UnitHandle::fixture(5))), sim_world), [12.0, 14.0, 13.0]);
}

#[test]
fn gate_ends_share_one_read() {
    let sim_world = &mut crate::World::new();
    let mut m = Mock::default();
    assert_eq!(
        m.read(|r| r.gate_positions(Some(UnitHandle::fixture(5))), sim_world),
        [[7.0, 8.0, 9.0], [4.0, 5.0, 6.0]]
    );
    assert_eq!(m.reads, 1);
}
