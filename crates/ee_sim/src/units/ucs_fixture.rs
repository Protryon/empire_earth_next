use super::ShotHost;
use crate::units::{uc_mock::Mock, ucs_impact::ImpactActions};

#[derive(Debug, PartialEq)]
pub enum Event {
    Pitch([f32; 3]),
    Update,
    Unload(u64),
    Launch(u64, u64),
    Flight,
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
    pub trail: u64,
    pub flight: i32,
    pub drop_target: u64,
    pub cargo: u64,
    pub tiles: Vec<u64>,
    pub size: i32,
    pub start_z: f32,
}
impl ShotHost for Mock {
    fn resolve_arc(
        &mut self,
        input: crate::combat::EeCombatBallisticIn,
        _: crate::units::uu_line::CombatCapture,
    ) -> (bool, f32) {
        self.shots.events.push(Event::Pitch([input.to_x, input.to_y, input.to_z]));
        (true, 0.)
    }
    type Emission = u64;
    fn trail(&mut self, _: u64, unit: u64) -> super::ProjectileTrail<Self::Emission> {
        use crate::units::uc_body::UcHost;
        if !self.living(unit) {
            super::ProjectileTrail::Dead
        } else if self.shots.trail != 0 && self.unit_velocity(unit) != 0. {
            super::ProjectileTrail::Moving(self.shots.trail)
        } else {
            super::ProjectileTrail::None
        }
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
