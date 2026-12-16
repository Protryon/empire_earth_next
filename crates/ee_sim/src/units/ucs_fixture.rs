use super::ShotHost;
use crate::units::{uc_mock::Mock, ucs_impact::ImpactActions};

#[derive(Debug, PartialEq)]
pub enum Event {
    Pitch([f32; 3]),
    Update,
    Unload(u64),
    Launch(u64, u64),
    Flight,
    Launcher,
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
    pub speed: f32,
    pub pitch: f32,
    pub trail: u64,
    pub flight: i32,
    pub drop_target: u64,
    pub cargo: u64,
    pub tiles: Vec<u64>,
    pub size: i32,
    pub start_z: f32,
}
impl ShotHost for Mock {
    fn projectile(&mut self, unit: u64, to: [f32; 3]) -> super::ProjectileLaunch {
        use crate::units::uc_body::UcHost;
        let mut transform = ee_base::math::types::GeTransformation::IDENTITY;
        self.read_transform(unit, &mut transform.m);
        self.shots.events.push(Event::Pitch(to));
        let speed = self.launcher(unit).speed.unwrap_or_default();
        super::ProjectileLaunch { transform, reached: true, angle: 0., speed }
    }
    fn launcher(&mut self, _: u64) -> crate::units::player_upgrades::Launcher {
        self.shots.events.push(Event::Launcher);
        crate::units::player_upgrades::Launcher { unit_type: 0, pitch: self.shots.pitch, speed: Some(self.shots.speed) }
    }
    type Emission = u64;
    fn trail(&mut self, _: u64) -> Option<Self::Emission> {
        (self.shots.trail != 0).then_some(self.shots.trail)
    }
    fn ripple(&mut self, _: u64) -> Option<Self::Emission> {
        None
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
    fn footprint(&mut self, unit: u64) -> super::Footprint {
        let size = self.shots.size;
        super::Footprint { origin: [0, 0], size, single_tile: if size == 1 { self.tile(unit) } else { 0 } }
    }
}
impl ImpactActions for Mock {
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
