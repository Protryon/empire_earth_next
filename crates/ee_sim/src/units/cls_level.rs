//! Building and runway terrain edits use one world borrow. Runway construction
//! can reenter the simulation, so it consumes a plan after that borrow ends.

use super::rec::MapSource;
use crate::ids::{MapHandle, UnitClassHandle, UnitHandle};
use crate::World;

/// Unit types with special terrain rules.
mod k {
    pub const T_FARM: u64 = ee_data::known::unit::B_FARM as u64;
    pub const T_GRANARY: u64 = ee_data::known::unit::B_GRANARY as u64;
    pub const T_AIRPORT_RUNWAY: u64 = ee_data::known::unit::B_AIRPORT_RUNWAY as u64;
    pub const T_CAMERA_OBJECT: u64 = ee_data::known::unit::X_CAMERA_OBJECT as u64;
    pub const T_VOLCANO: u64 = ee_data::known::unit::VOLCANO as u64;
    pub const T_GRANARY_IMPROVED: u64 = ee_data::known::unit::B_GRANARY_IMPROVED as u64;
    pub const T_SPACE_TURRET: u64 = ee_data::known::unit::B_SPACE_TURRET as u64;
    pub const T_ORBITAL_SPACE_STATION: u64 = ee_data::known::unit::W_ORBITAL_SPACE_STATION as u64;
    /// `kBuildingZOffset`, the turret's and the station's heights (0x4cc9fc, 0x4cca00)
    pub const BUILDING_Z_OFFSET: f32 = 0.01;
    pub const WALL_HEIGHT: f32 = 0.7;
    pub const TOWER_HEIGHT: f32 = 1.5;
}
use k::*;

/// The original sums granary corners in x-major order. For a larger land
/// building the lowest nonnegative corner wins, and underwater tiles survive.
pub fn level_ground(
    world: &mut World,
    cls: Option<UnitClassHandle>,
    mesh: Option<MapHandle>,
    x0: u64,
    y0: u64,
    z: &mut f32,
) {
    let Some(map) = MapSource::Order.select(world) else { return };
    if map.tile(i64::from(x0 as i32), i64::from(y0 as i32)).is_none() {
        return;
    }
    let selected = map.key();
    let mesh = mesh.or(selected);
    let Some(class) = world.unit_classes().by_handle(cls) else { return };
    let c = &class.fields;
    let land = super::cls_dispatch::is_land_building(c.mCategory as usize);
    let unit_type = u64::from(c.mUnitType);
    let size = c.mTileSize as u64;
    let (xe, ye) = (x0.wrapping_add(size), y0.wrapping_add(size));
    if matches!(unit_type, T_GRANARY | T_GRANARY_IMPROVED) {
        let terrain = &world.map_by_handle(mesh).expect("level terrain").terrain;
        let mut sum = 0.0f32;
        let mut count = 0u32;
        for x in x0..=xe {
            for y in y0..=ye {
                sum += terrain.z(x as u32, y as u32);
                count = count.wrapping_add(1);
            }
        }
        *z = sum / count as f32 + BUILDING_Z_OFFSET;
    } else if land && c.mTileSize > 1 && !matches!(unit_type, T_FARM | T_VOLCANO) {
        let terrain = &mut world.map_by_handle_mut(mesh).expect("level terrain").terrain;
        let mut minimum = f32::MAX;
        for x in x0..=xe {
            for y in y0..=ye {
                let corner = terrain.z(x as u32, y as u32);
                if corner < minimum && corner >= 0.0 {
                    minimum = corner;
                }
            }
        }
        if minimum == f32::MAX {
            minimum = 0.;
        }
        for x in x0..=xe {
            for y in y0..=ye {
                if terrain.z(x as u32, y as u32) >= 0. {
                    terrain.set_z(x as u32, y as u32, minimum);
                }
            }
        }
        // An editor map can remain published while a test map is active.
        if let Some(map) = world.map_mut().filter(|map| map.key() == selected) {
            for x in x0..xe {
                for y in y0..ye {
                    if let Some(tile) =
                        map.tile_mut(i64::from(x as i32), i64::from(y as i32)).filter(|t| t.height() >= 0.)
                    {
                        tile.set_height(minimum);
                    }
                }
            }
        }
        *z = BUILDING_Z_OFFSET + minimum;
        world.shared.camera.set_following(false);
    } else if land && c.mTileSize == 1 && !matches!(unit_type, T_FARM | T_VOLCANO | T_CAMERA_OBJECT) {
        *z = world.map_by_handle(mesh).expect("level terrain").terrain.z(x0 as u32, y0 as u32);
    }
    if unit_type == T_SPACE_TURRET {
        *z += WALL_HEIGHT;
    } else if unit_type == T_ORBITAL_SPACE_STATION {
        *z += TOWER_HEIGHT;
    }
}

/// Editor levelling resolves the unit, class and terrain in the same edit.
/// Placed units use their own class. A placement preview uses its complex
/// unit's class at the requested tile.
pub enum LevelSite {
    Placed(Option<UnitHandle>),
    Preview { id: u32, tile: [u64; 2] },
}

impl LevelSite {
    pub fn level(self, world: &mut World, mesh: Option<MapHandle>, z: &mut f32) {
        let (unit, [x, y]) = match self {
            Self::Placed(handle) => {
                let Some(unit) = world.units().get_by_handle(handle) else { return };
                (unit, [unit.rts.mTileX as u64, unit.rts.mTileY as u64])
            }
            Self::Preview { id, tile } => {
                let Some(complex) = super::ffi::resolve_unit_in(world, id)
                    .and_then(|u| u.unit.mComplexUnit)
                    .and_then(|id| world.units().get(id))
                else {
                    return;
                };
                (complex, tile)
            }
        };
        let Some(class) = unit.unit.mUnitClass.and_then(|id| world.class(id)).map(|c| c.as_handle()) else { return };
        level_ground(world, Some(class), mesh, x, y, z);
    }
}

fn level_runway(world: &mut World, [x, y]: [i64; 2], size: i64, heading: u64) {
    let Some(map) = MapSource::Order.select(world) else { return };
    let Some(tile) = map.tile(x, y) else { return };
    let mesh = map.key();
    let active = world.map().is_some_and(|m| m.key() == mesh);
    // The origin height historically resolves through the active tile array.
    let height = if active { tile.height() } else { 0. };
    let (xs, ys) = match heading {
        0 => ((x, x + size), (y, y + size * 4)),
        1 => ((x, x + size), (y - size * 3, y + 1)),
        2 => ((x, x + size * 4), (y, y + size)),
        _ => ((x - size * 3, x + 1), (y, y + size)),
    };
    let map = world.map_by_handle_mut(mesh).expect("runway terrain");
    for y in ys.0..=ys.1 {
        for x in xs.0..=xs.1 {
            map.terrain.set_z(x as u32, y as u32, height);
        }
    }
    if active {
        for y in ys.0..ys.1 {
            for x in xs.0..xs.1 {
                if let Some(tile) = map.tile_mut(i64::from(x as i32), i64::from(y as i32)) {
                    tile.set_height(height);
                }
            }
        }
    }
}

pub trait RunwayHost {
    /// `class->CreateUnit(x, y, player, foundation, creator)->mComplexUnit`
    #[allow(clippy::too_many_arguments)]
    fn create_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        x: i64,
        y: i64,
        player: i64,
        foundation: bool,
        creator: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn finish(&mut self, chain: RunwayChain, sim_world: &mut crate::World);
}

pub struct RunwayChain {
    pub(super) airport: Option<UnitHandle>,
    pub(super) parts: [Option<UnitHandle>; 3],
    pub(super) heading: u32,
}

impl RunwayChain {
    pub(super) fn links(&self) -> [(Option<UnitHandle>, Option<UnitHandle>); 3] {
        let [first, second, third] = self.parts;
        [(third, second), (second, first), (first, self.airport)]
    }

    pub(super) fn construction(&self) -> RunwayConstruction<'_> {
        RunwayConstruction { chain: self, index: 0, link: super::cu_misc::PartLink::Detach }
    }
}

pub(super) struct RunwayConstruction<'a> {
    chain: &'a RunwayChain,
    index: usize,
    link: super::cu_misc::PartLink,
}

impl RunwayConstruction<'_> {
    /// Work from the tail towards the airport. A previous occupant can
    /// require teardown, so remember the current link across callbacks.
    /// Face the pieces only when all links have been installed.
    pub(super) fn advance(&mut self, world: &mut World) -> Option<super::cu_records::FinalRelease> {
        let links = self.chain.links();
        while let Some(&(part, previous)) = links.get(self.index) {
            let step = super::step::UnitStep::for_tick(world, part);
            if let Some(last) = self.link.advance(step, previous, false) {
                return Some(last);
            }
            self.index += 1;
            self.link = super::cu_misc::PartLink::Detach;
        }
        for part in self.chain.parts {
            super::uc_body::UnitEdit::Facing(self.chain.heading).apply_in(world, part);
        }
        None
    }
}

pub struct RunwayPlan {
    unit: Option<UnitHandle>,
    heading: u64,
    origin: [i64; 2],
    step: [i64; 2],
    runway: Option<UnitClassHandle>,
    camera: std::sync::Arc<crate::world::camera_targets::CameraTargets>,
}

pub fn prepare_runways(world: &mut World, cls: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> RunwayPlan {
    let (heading, origin, footprint) = super::rec::unit_and_class_in(world, unit).map_or((0, [0, 0], 0), |(u, c)| {
        (
            u64::from(u.complex.mFacing),
            [i64::from(u.rts.mTileX), i64::from(u.rts.mTileY)],
            c.map_or(0, |c| i64::from(c.fields.mTileSize)),
        )
    });
    // The dispatch class controls spacing. The airport's class controls levelling.
    let size = world.unit_classes().by_handle(cls).map_or(0, |c| i64::from(c.fields.mTileSize));
    let runway = world.unit_classes().handle_at(T_AIRPORT_RUNWAY as usize);
    level_runway(world, origin, footprint, heading);
    let step = match heading {
        0 => [0, size],
        1 => [0, -size],
        2 => [size, 0],
        _ => [-size, 0],
    };
    RunwayPlan { unit, heading, origin, step, runway, camera: world.shared.camera.clone() }
}

impl RunwayPlan {
    pub fn create(self, h: &mut impl RunwayHost, player: i64, foundation: bool, sim_world: &mut crate::World) {
        let Self { unit, heading, origin: [mut x, mut y], step: [dx, dy], runway, camera } = self;
        x += dx;
        y += dy;
        let first = h.create_unit(runway, x, y, player, foundation, unit, sim_world);
        x += dx;
        y += dy;
        let second = h.create_unit(runway, x, y, player, foundation, first, sim_world);
        let third = h.create_unit(runway, x + dx, y + dy, player, foundation, second, sim_world);
        h.finish(RunwayChain { airport: unit, parts: [first, second, third], heading: heading as u32 }, sim_world);
        camera.set_following(false);
    }
}

#[cfg(test)]
#[path = "cls_level_tests.rs"]
mod tests;
