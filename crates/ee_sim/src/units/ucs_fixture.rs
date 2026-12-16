use super::ShotHost;
use crate::combat::captured::FormulaTrace;
use crate::combat::impact::{EeCombatImpactIn, GroundSample};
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
impl ImpactReads for Mock {
    fn ground(&mut self, _: u64, _: [f32; 3], _: Option<[f32; 2]>) -> GroundSample {
        GroundSample { height: self.shots.floor, same_tile: false }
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
    fn can_move(&mut self, _: u64, _: u64) -> bool {
        false
    }
    fn bomb(&mut self, _: u64) -> bool {
        false
    }
    fn position(&mut self, _: u64) -> ([f32; 3], FormulaTrace) {
        (self.shots.position, Default::default())
    }
    fn missile_state(&mut self, unit: u64) -> ([f32; 3], i32, FormulaTrace) {
        self.shots.events.push(Event::Location);
        (self.shots.position, self.flight(unit).0, Default::default())
    }
    fn projectile_site(&mut self, unit: u64) -> (EeCombatImpactIn, FormulaTrace) {
        let (flight_time, start_z) = self.flight(unit);
        let (at, trace) = self.position(unit);
        let xy = [ee_base::math::um::floor(at[0]) as i32, ee_base::math::um::floor(at[1]) as i32];
        self.shots.events.push(Event::Tile(xy));
        (
            EeCombatImpactIn {
                position: at,
                tile_present: i32::from(self.shots.has_tile),
                flight_time,
                start_z,
                ..Default::default()
            },
            trace,
        )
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
