use super::ShotHost;
use crate::ids::UnitHandle;
use crate::units::{uc_mock::Mock, ucs_impact::ImpactActions};

#[derive(Debug, PartialEq)]
pub enum Event {
    Pitch([f32; 3]),
    Unload(Option<UnitHandle>),
    Launch(u64, u64),
    Capture(bool),
    Attack([f32; 3]),
    Decal,
    Place,
    Goal,
}

#[derive(Default)]
pub struct Shots {
    pub events: Vec<Event>,
    pub drop_target: u64,
    pub cargo: Option<UnitHandle>,
    pub tiles: Vec<u64>,
    pub size: i32,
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
    fn find_drop(&mut self, _: Option<UnitHandle>) -> (Option<UnitHandle>, [f32; 3]) {
        (UnitHandle::from_u64(self.shots.drop_target), [0.; 3])
    }
    fn unload_first(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) -> Option<UnitHandle> {
        self.shots.events.push(Event::Unload(self.shots.cargo));
        self.shots.cargo
    }
    fn launch_cargo(&mut self, launch: super::CargoLaunch, _sim_world: &mut crate::World) {
        let super::CargoLaunch { class, unit, target, at, cargo } = launch;
        assert_eq!(
            (class, unit, at),
            (Some(crate::ids::UnitClassHandle::fixture(1)), UnitHandle::from_raw(2), [0.; 3])
        );
        self.shots.events.push(Event::Launch(UnitHandle::opt_u64(target), UnitHandle::opt_u64(cargo)));
    }
    fn tile(&mut self, _: Option<UnitHandle>) -> u64 {
        if self.shots.tiles.is_empty() {
            0
        } else {
            self.shots.tiles.remove(0)
        }
    }
    fn footprint(&mut self, unit: Option<UnitHandle>) -> super::Footprint {
        let size = self.shots.size;
        super::Footprint { origin: [0, 0], size, single_tile: if size == 1 { self.tile(unit) } else { 0 } }
    }
}
impl ImpactActions for Mock {
    fn attack_ground(&mut self, _: Option<UnitHandle>, point: [f32; 3], _sim_world: &mut crate::World) {
        self.shots.events.push(Event::Attack(point));
    }
    fn decal(&mut self, _: Option<UnitHandle>, _: [f32; 3], _sim_world: &mut crate::World) {
        self.shots.events.push(Event::Decal);
    }
    fn place(&mut self, _: Option<UnitHandle>, _: [f32; 3], _sim_world: &mut crate::World) {
        self.shots.events.push(Event::Place);
    }
}
