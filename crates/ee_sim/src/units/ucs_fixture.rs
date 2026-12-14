use super::ShotHost;
use crate::units::{uc_mock::Mock, ucs_impact::ImpactReads};

#[derive(Debug, PartialEq)]
pub enum Event {
    Pitch([f32; 3]),
    Update,
    Unload(u64),
    Launch(u64, u64),
    Location,
    Flight,
    Launcher,
    Tile([i32; 2]),
    Capture(bool),
    Attack([f32; 3]),
    Decal,
    Place,
    Goal,
    Detail,
}

#[derive(Default)]
pub struct Shots {
    pub events: Vec<Event>,
    pub unit_type: i64,
    pub speed: f32,
    pub pitch: f32,
    pub trail: u64,
    pub flight: i32,
    pub drop_target: u64,
    pub cargo: u64,
    pub tiles: Vec<u64>,
    pub size: i32,
    pub start_z: f32,
    pub position: [f32; 3],
    pub floor: f32,
    pub has_tile: bool,
}
impl ShotHost for Mock {
    fn unit_type(&mut self, _: u64) -> i64 {
        self.shots.unit_type
    }
    fn pitch(&mut self, _: u64, _: [f32; 3], to: [f32; 3]) -> (bool, f32) {
        self.shots.events.push(Event::Pitch(to));
        (true, 0.)
    }
    fn launch_speed(&mut self, _: u64) -> f32 {
        self.shots.speed
    }
    fn launcher(&mut self, _: u64) -> (u64, f32) {
        self.shots.events.push(Event::Launcher);
        (0, self.shots.pitch)
    }
    fn trail(&mut self, _: u64) -> u64 {
        self.shots.trail
    }
    fn ripple(&mut self, _: u64) -> u64 {
        0
    }
    fn detailed(&mut self, _: u64) -> bool {
        self.shots.events.push(Event::Detail);
        true
    }
    fn is_complex(&mut self, target: u64) -> bool {
        target != 0
    }
    fn flight(&mut self, _: u64) -> (i32, f32) {
        self.shots.events.push(Event::Flight);
        (self.shots.flight, self.shots.start_z)
    }
    fn update(&mut self, _: u64, _: u64) {
        self.shots.events.push(Event::Update);
    }
    fn find_drop(&mut self, _: u64) -> (u64, [f32; 3]) {
        (self.shots.drop_target, [0.; 3])
    }
    fn first_cargo(&mut self, _: u64) -> u64 {
        self.shots.cargo
    }
    fn unload(&mut self, _: u64, cargo: u64) {
        self.shots.events.push(Event::Unload(cargo));
    }
    fn launch_cargo(&mut self, launch: super::CargoLaunch) {
        let super::CargoLaunch { class, unit, target, at, cargo } = launch;
        assert_eq!((class, unit, at), (1, 2, [0.; 3]));
        self.shots.events.push(Event::Launch(target, cargo));
    }
    fn tile(&mut self, _: u64) -> u64 {
        if self.shots.tiles.is_empty() {
            0
        } else {
            self.shots.tiles.remove(0)
        }
    }
    fn previous(&mut self, _: u64) -> u64 {
        0
    }
    fn next(&mut self, _: u64) -> u64 {
        0
    }
    fn footprint(&mut self, _: u64) -> ([i32; 2], i32) {
        ([0, 0], self.shots.size)
    }
}
impl ImpactReads for Mock {
    fn ground_z(&mut self, _: [f32; 3]) -> f32 {
        self.shots.floor
    }
    fn tile_height(&mut self, _: u64) -> f32 {
        0.
    }
    fn attack_target(&mut self, _: u64) -> u64 {
        0
    }
    fn building(&mut self, _: u64) -> bool {
        false
    }
    fn goal_location(&mut self, _: u64) -> [f32; 3] {
        [0.; 3]
    }
    fn same_tile(&mut self, _: u64, _: f32, _: f32) -> bool {
        false
    }
    fn can_move(&mut self, _: u64, _: u64) -> bool {
        false
    }
    fn bomb(&mut self, _: u64) -> bool {
        false
    }
    fn position(&mut self, _: u64) -> [f32; 3] {
        self.shots.position
    }
    fn location(&mut self, _: u64) -> [f32; 3] {
        self.shots.events.push(Event::Location);
        self.shots.position
    }
    fn tile_present(&mut self, xy: [i32; 2]) -> bool {
        self.shots.events.push(Event::Tile(xy));
        self.shots.has_tile
    }
    fn shell_hole(&mut self, _: u64) -> bool {
        false
    }
    fn attack_ground(&mut self, _: u64, point: [f32; 3]) {
        self.shots.events.push(Event::Attack(point));
    }
    fn decal(&mut self, _: u64, _: [f32; 3]) {
        self.shots.events.push(Event::Decal);
    }
    fn place(&mut self, _: u64, _: [f32; 3]) {
        self.shots.events.push(Event::Place);
    }
}
