//! Terrain levelling and runway construction.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 on LP64: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::cls_host::ClsGame;
use crate::units::cls_level::{self as lv, LevelHost};
use crate::units::rec::{MapSource, MapWrite};
use crate::units::unit_class_fields::EeUnitsUnitClassFields;

impl LevelHost for ClsGame<'_> {
    type Camera = std::sync::Arc<crate::world::game_hooks::SharedWorld>;
    fn origin(&mut self, x: i64, y: i64) -> Option<(u64, Self::Camera)> {
        self.owner.inspect(|world| {
            let map = MapSource::Published.select(world)?;
            let tile = map.tile(i64::from(x as i32), i64::from(y as i32))?;
            Some((tile.as_handle(), world.shared.clone()))
        })
    }
    fn map_tile(&mut self, x: i64, y: i64) -> u64 {
        self.owner.inspect(|world| {
            let map = MapSource::Published.select(world).map_or(0, |m| m.as_handle());
            MapSource::Active(map)
                .select(world)
                .and_then(|m| m.tile(i64::from(x as i32), i64::from(y as i32)))
                .map_or(0, |t| t.as_handle())
        })
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        self.owner
            .inspect(|world| crate::world::view::TileView::from_world_handle(world, tile).map_or(0., |t| t.height()))
    }
    fn set_tile_height(&mut self, tile: u64, height: f32) {
        if tile != 0 {
            self.owner.update(|world| {
                MapWrite::Plain(MapSource::Active(0)).edit_in(world, |map| {
                    if let Some(t) =
                        map.array_index_of_handle(tile).and_then(|index| map.tile_by_array_index_mut(index as usize))
                    {
                        t.set_height(height);
                    }
                });
            });
        }
    }
    fn mesh_z(&mut self, mesh: u64, x: i64, y: i64) -> f32 {
        self.owner
            .inspect(|w| MapSource::Installed(mesh).select(w).expect("level terrain").terrain.z(x as u32, y as u32))
    }
    fn set_mesh_z(&mut self, mesh: u64, x: i64, y: i64, z: f32) {
        self.owner.update(|w| {
            MapWrite::Plain(MapSource::Installed(mesh))
                .edit_in(w, |m| m.terrain.set_z(x as u32, y as u32, z))
                .expect("level terrain")
        });
    }
    fn map_mesh(&mut self) -> u64 {
        self.owner.inspect(|world| MapSource::Published.select(world).map_or(0, |m| m.as_handle()))
    }
    fn class(&mut self, class: u64) -> EeUnitsUnitClassFields {
        self.owner.inspect(|world| crate::units::host_fwd::class_fields_in(world, class)).unwrap_or_default()
    }
    fn land_building(&mut self, class: u64) -> bool {
        self.owner.inspect(|w| {
            w.unit_classes()
                .by_handle(class)
                .is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.mCategory as usize))
        })
    }
    fn class_of_type(&mut self, unit_type: u64) -> u64 {
        self.owner.inspect(|w| w.unit_classes().handle_at(unit_type as usize).unwrap_or(0))
    }
    fn unit_tile(&mut self, unit: u64) -> [i64; 2] {
        self.owner.inspect(|w| {
            crate::units::rec::unit_in(w, unit).map_or([0, 0], |u| [u.rts.mTileX as i64, u.rts.mTileY as i64])
        })
    }
    fn unit_facing(&mut self, unit: u64) -> (u64, Self::Camera) {
        self.owner.inspect(|world| {
            let heading = world.units().get_by_handle(unit).map_or(0, |u| u.complex.mFacing as u64);
            (heading, world.shared.clone())
        })
    }
    fn unit_class(&mut self, unit: u64) -> u64 {
        self.owner.inspect(|w| crate::units::rec::unit_class_handle_in(w, unit))
    }
    fn create_unit(&mut self, class: u64, x: i64, y: i64, player: i64, foundation: bool, creator: u64) -> u64 {
        let unit = crate::units::uck_dispatch::game::create_unit(
            Some(self.owner),
            class,
            creator,
            [x as i32, y as i32],
            player as i32,
            foundation,
        );
        self.owner.inspect(|w| crate::units::rec::complex_handle_in(w, unit as u64))
    }
    fn link_part(&mut self, unit: u64, other: u64) {
        crate::units::cu_misc::link_part(&mut crate::units::cu_body::game::Game::for_owner(self.owner), unit, other);
    }
    fn set_facing(&mut self, unit: u64, facing: u64) {
        use crate::units::uc_body::{UcHost, UnitEdit};
        crate::units::uc_body::game::Game::for_owner(self.owner).edit_unit(unit, UnitEdit::Facing(facing as u32));
    }
    fn camera_following_off(&mut self, owner: Self::Camera) {
        owner.camera.set_following(false);
    }
}

/// `EEUnitClass::LevelGround(mesh, x, y, z)`.
pub fn ee_units_lv_level_ground(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    mesh: u64,
    x: u64,
    y: u64,
    z: &mut f32,
) {
    lv::level_ground(&mut ClsGame::new(owner), class, mesh, x, y, z);
}

/// `EEUnitClass::CreateRunways(airport, player, foundation)`.
pub fn ee_units_lv_create_runways(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    player: i64,
    foundation: u8,
) {
    lv::create_runways(&mut ClsGame::new(owner), class, unit, player, foundation != 0);
}
