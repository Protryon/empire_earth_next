//! Carry out the editor's unit placements and moves on the live world.

use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_sim::ids::{ClassId, PlayerId, SavedUnitId, UnitHandle, UnitId};
use ee_sim::unit_ids::EEUnitTypeID::kUnitTypeCameraObject;
use ee_sim::units::cls_dispatch::class_is_land_building;
use ee_sim::units::cls_level::LevelSite;
use ee_sim::units::cu_body::game::Game;
use ee_sim::units::ffi::resolve_unit_in;
use ee_sim::units::player_rest::CloakChange;
use ee_sim::units::upgrade_media::{
    Request, EE_UNITS_UPGRADE_MEDIA_LOAD as LOAD, EE_UNITS_UPGRADE_MEDIA_UNLOAD as UNLOAD,
};
use ee_sim::World;

use crate::editor::editor_form::FormCommand;
use crate::editor::editor_place::{parts, transport, unit_power, Boarding, Ghost, MovedUnit, PlacementHost, SepPlaced};
use crate::editor::editor_unit_ffi::UnitEvent;
use crate::editor::editor_whole::SewKind;
use crate::editor::editor_whole_ffi::Host;
use crate::gamecpp::records::{player_at, uc_at_in, unit_handle_opt_in, with_unit_in, with_unit_mut_in};
use crate::sim_world::WorldCell;

/// The handle a simulation call takes for the unit; 0 when it is gone.
fn handle(id: SavedUnitId, world: &World) -> usize {
    resolve_unit_in(world, id.raw()).map_or(0, |unit| unit.as_handle() as usize)
}

/// The handle of the unit's complex unit; 0 for a simple unit and for one that is gone.
fn complex_handle(id: SavedUnitId, world: &World) -> usize {
    crate::gamecpp::records::complex_of_in(handle(id, world), world)
}

fn class_media(owner: &WorldCell, player: PlayerId, class: ClassId, request: Request, world: &mut World) {
    let player = player_at(world, player.index());
    crate::gamecpp::player_class_media(owner, player, class.raw().into(), request, world);
}

/// Load a unit into a transport, both by handle, then select the transport and release it.
fn load(owner: &WorldCell, unit: usize, transport: usize, world: &mut World) {
    let unit = crate::gamecpp::records::complex_of_in(unit, world);
    let game = &mut Game::for_owner(owner);
    ee_sim::units::cu_cargo::load_cargo(
        game,
        ee_sim::ids::UnitHandle::from_u64(transport as u64),
        ee_sim::ids::UnitHandle::from_u64(unit as u64),
        false,
        false,
        world,
    );
    let selected = crate::gamecpp::records::try_with_unit_in(transport, |unit| unit.rts.mIsEditorSelected, world);
    if let Some(transport) = UnitHandle::from_raw(transport).filter(|_| selected != Some(true)) {
        crate::editor::editor_calls::run_form_command(FormCommand::Select(transport), world);
    }
    super::editor_unit_ffi::send_to_unit_tab(UnitEvent::UpdateSelection, world);
    crate::gamecpp::unit_dereference(owner, transport, world);
}

/// A new camera object: made at the world's transformation, cloaked, then put on the tile nearest to `t`.
fn create_camera(
    owner: &WorldCell,
    class: Option<ee_sim::ids::UnitClassHandle>,
    player: PlayerId,
    t: &GeTransformation,
    world: &mut World,
) -> u64 {
    let at = world.rts_record.mTransformation.m;
    let unit = ee_sim::ids::UnitHandle::from_u64(create_at(owner, class, player, at, world)).expect("a new camera");
    CloakChange::Cloakable(true).apply_to_complex(world, unit);
    CloakChange::Cloaked(true).apply_to_complex(world, unit);
    let point = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
    let map = world.rts_record.mMap as u64;
    ee_sim::units::player_units::place_editor_camera(world, unit, map, point);
    unit.raw_u64()
}

fn create_at(
    owner: &WorldCell,
    class: Option<ee_sim::ids::UnitClassHandle>,
    player: PlayerId,
    at: [[f32; 4]; 4],
    world: &mut World,
) -> u64 {
    let player = player.raw().into();
    ee_sim::units::uck_dispatch::game::create_unit_at(owner, class, 0, Some(at), player, 0, world) as u64
}

impl PlacementHost for Host<'_> {
    fn with_placement<R: Default>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        let Some(preview) = &self.0 else { return R::default() };
        let _placement = preview.world.ghost_section.clone().lock_arc();
        work(self)
    }

    fn post(&mut self, action: usize) {
        crate::commands::runtime::post(action);
    }

    fn ghost_count(&self, world: &World) -> usize {
        ee_sim::app::ghosts::count_in(world)
    }

    fn ghost(&self, index: usize, world: &World) -> Option<Ghost> {
        Ghost::read(world, index)
    }

    fn clear_ghosts(&mut self, world: &mut World) {
        if let Some(placement) = &self.0 {
            crate::gamecpp::world::clear_ghosts(placement.world, world);
        }
    }

    fn show_ghost(&mut self, unit: SavedUnitId, yaw: f32, world: &mut World) {
        let Some(preview) = &self.0 else { return };
        let source = (|w: &World| {
            let unit = resolve_unit_in(w, unit.raw())?;
            let player = unit.rts.mPlayer.and_then(|id| w.player_key(id));
            Some((player, w.class(unit.unit.mUnitClass?)?.fields.mUnitType))
        })(world);
        if let Some((player, kind)) = source {
            ee_sim::units::ghost_make::create(
                &mut crate::gamecpp::ghost_preview::footprint(preview.world, &preview.preview),
                i64::from(kind),
                player,
                yaw,
                true,
                world,
            );
        }
    }

    fn tile_height(&self, [x, y]: [i32; 2], world: &World) -> Option<f32> {
        let map = world.map_by_handle(crate::gamecpp::map::map_in(world) as u64)?;
        Some(map.tile(x.into(), y.into())?.height())
    }

    fn class_pitches(&self, class: ClassId, world: &World) -> bool {
        world.class(class).expect("live editor class").fields.mPitchesWithTerrain
    }

    fn terrain_pitch(&self, t: &GeTransformation, world: &World) -> f32 {
        self.world().map_or(0.0, |owner| ee_sim::terrain::ground::editor_pitch(owner, t, world))
    }

    fn board(&mut self, boarding: Boarding, class: ClassId, world: &mut World) -> Option<SavedUnitId> {
        let under = world.editor.unit_under_mouse?;
        let player = match boarding {
            Boarding::Player(player) => Some(player),
            Boarding::OwnerOf(unit) => resolve_unit_in(world, unit.raw()).and_then(|unit| unit.rts.mPlayer),
        };
        let transport = transport(world, resolve_unit_in(world, under.raw())?, player, class)?;
        Some(self.hold(transport, world))
    }

    fn load_class_media(&mut self, player: PlayerId, class: ClassId, world: &mut World) {
        if let Some(owner) = self.world() {
            class_media(owner, player, class, LOAD, world);
        }
    }

    fn create(&mut self, placed: SepPlaced, world: &mut World) {
        let Some(owner) = self.world() else { return };
        let SepPlaced { container, mut t, player, class: id, animation } = placed;
        let class = ee_sim::ids::UnitClassHandle::from_raw(uc_at_in(world, id.index()));
        // none once the transport is gone
        let container = container.map(|id| handle(id, world)).filter(|&container| container != 0);
        let unit = if id.raw() == kUnitTypeCameraObject as u16 {
            create_camera(owner, class, player, &t, world)
        } else {
            if container.is_some() {
                t.m[0][3] = -10000.0;
                t.m[1][3] = -10000.0;
            }
            create_at(owner, class, player, t.m, world)
        } as usize;
        class_media(owner, player, id, UNLOAD, world);
        let on_tile = |world: &World| with_unit_in(unit, |unit| unit.rts.mTileNode.is_some(), world);
        if on_tile(world) && class_is_land_building(class, world) {
            let complex = crate::gamecpp::records::complex_of_in(unit, world) as u64;
            ee_sim::units::cu_body::game::set_built(
                owner,
                ee_sim::ids::UnitHandle::from_u64(complex),
                true,
                false,
                true,
                world,
            );
            let game = &mut Game::for_owner(owner);
            ee_sim::units::cu_body::set_animation(
                game,
                ee_sim::ids::UnitHandle::from_u64(complex),
                animation.into(),
                -1,
                false,
                world,
            );
        }
        if on_tile(world) {
            crate::gamecpp::records::edit_unit_in(
                unit,
                unit_power,
                |target, power| target.complex.mPower = power,
                world,
            );
        }
        if let Some(container) = container {
            // Port: the new unit is inserted first (its id given, as the physics' flush gives it): the transport's
            // cargo holds units by id since R5a.4, and a unit without one resolved to nothing (the next save crashed)
            let player = player_at(world, player.index());
            crate::gamecpp::app_direct_ops::pl_add_pending_units(owner, player, false, true, world);
            load(owner, unit, container, world);
        }
    }

    fn hold_parts(&mut self, unit: SavedUnitId, world: &mut World) -> Vec<SavedUnitId> {
        // the id of no unit
        if unit.raw() == u32::MAX {
            return Vec::new();
        }
        let parts = resolve_unit_in(world, unit.raw()).map_or_else(Vec::new, |unit| parts(world, unit));
        parts.into_iter().map(|part| self.hold(part, world)).collect()
    }

    fn release(&mut self, unit: SavedUnitId, world: &mut World) {
        let unit = handle(unit, world);
        if unit != 0 {
            crate::gamecpp::unit_dereference(self.live_world(), unit, world);
        }
    }

    fn lift(&mut self, unit: SavedUnitId, world: &mut World) {
        let Some(owner) = self.world() else { return };
        let unit = handle(unit, world) as u64;
        ee_sim::units::eu_body::game::move_to_in(owner, unit, (-10000, -10000), true, world);
    }

    fn moved_unit(&self, unit: SavedUnitId, world: &World) -> Option<MovedUnit> {
        MovedUnit::read(world, resolve_unit_in(world, unit.raw())?)
    }

    fn load_into(&mut self, unit: SavedUnitId, transport: SavedUnitId, world: &mut World) {
        let (unit, transport) = (handle(unit, world), handle(transport, world));
        load(self.live_world(), unit, transport, world);
    }

    fn move_to(&mut self, unit: SavedUnitId, [x, y]: [i32; 2], world: &mut World) {
        let Some(owner) = self.world() else { return };
        let target = match complex_handle(unit, world) {
            0 => handle(unit, world),
            complex => complex,
        };
        ee_sim::units::eu_body::game::move_to_in(owner, target as u64, (x.into(), y.into()), true, world);
    }

    fn set_location(&mut self, unit: SavedUnitId, t: &GeTransformation, world: &mut World) {
        let Some(owner) = self.world() else { return };
        ee_sim::units::uc_body::EditTarget::EditorUnit(unit.raw())
            .set_transform_in(owner, t.m, world)
            .expect("live editor unit");
    }

    fn align_airport(&mut self, unit: SavedUnitId, mut z: f32, world: &mut World) -> f32 {
        let turn = |unit: usize, facing: u32, world: &mut World| {
            with_unit_mut_in(unit, |unit| unit.complex.mFacing = facing, world);
        };
        let airport = complex_handle(unit, world);
        let (tile, mut next) =
            with_unit_in(airport, |unit| ([unit.rts.mTileX, unit.rts.mTileY], unit.complex.mNextPart), world);
        let facing = ee_sim::units::ucn_noted::facing_quarter_in(world, tile[0], tile[1]) as u32;
        turn(airport, facing, world);
        let mesh = world.rts_record.mMap as u64;
        while let Some(part) = next {
            let part = unit_handle_opt_in(Some(part), world);
            if part == 0 {
                break;
            }
            turn(part, facing, world);
            LevelSite::Placed(UnitHandle::from_raw(part)).level(world, mesh, &mut z);
            next = with_unit_in(part, |unit| unit.complex.mNextPart, world);
        }
        z
    }

    fn level_ground(&mut self, unit: SavedUnitId, tile: [i32; 2], mut z: f32, world: &mut World) -> f32 {
        let mesh = world.rts_record.mMap as u64;
        LevelSite::Preview { id: unit.raw(), tile: tile.map(|v| v as u64) }.level(world, mesh, &mut z);
        z
    }

    fn delete_unit(&mut self, unit: SavedUnitId, world: &mut World) {
        // Begin either posted its own reference or declined a stale unit.
        let action = crate::gamecpp::editor_actions_host::sea_new(SewKind::delete_unit(unit.raw()), world);
        crate::gamecpp::game_actions_cpp_host::release(action, world);
    }
}

impl Host<'_> {
    /// Reference a unit; the id it is held by.
    fn hold(&self, unit: UnitId, world: &mut World) -> SavedUnitId {
        let unit = unit_handle_opt_in(Some(unit), world);
        crate::gamecpp::unit_reference(self.live_world(), unit, world);
        SavedUnitId::new(with_unit_in(unit, |unit| unit.rts.mUnitID, world))
    }

    pub(super) fn live_world(&self) -> &WorldCell {
        self.world().expect("editor unit operation requires a world")
    }
}
