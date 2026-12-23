//! Apply queued editor paint and selection actions to the live world.

use ee_base::math::types::GeRectangle;
use ee_sim::ids::{PlayerId, SavedUnitId, UnitHandle, UnitId};
use ee_sim::message_ids::EEMessageID;
use ee_sim::units::cu_body::game::Game;
use ee_sim::units::player_units;
use ee_sim::World;

use crate::editor::editor_actions::{
    apply_click, apply_lasso, click_execute, first_part, is_path_point, lasso_select, AmbientUnits, Click,
    ElevationChange, Lasso, LassoMode, PaintRef, SeaHost, SeaRect, SelectionHost,
};
use crate::editor::editor_calls::run_form_command;
use crate::editor::editor_form::FormCommand;
use crate::editor::editor_form_ffi;
use crate::editor::editor_unit_ffi::{send_to_unit_tab, UnitEvent};
use crate::gamecpp::map::terrain_in;
use crate::gamecpp::mrecord::{self, EeGamecppMrValue};
use crate::gamecpp::records::{player_at, uc_at_in, unit_handle_opt_in, with_unit_in};
use crate::lle::nemsg;
use crate::sim_world::WorldCell;

struct Host<'a> {
    owner: Option<&'a WorldCell>,
    camera: Option<&'a ee_render::camera::GameCamera>,
}

impl Host<'_> {
    fn owner(&self) -> &WorldCell {
        self.owner.expect("queued paint owner")
    }
}

fn map(world: &World) -> usize {
    world.rts_record.mMap
}

/// Remove a unit as the bulldozer and the deletion do: a resource emptied first, killed, taken from its player.
fn remove(owner: &WorldCell, id: UnitId, world: &mut World) {
    let unit = unit_handle_opt_in(Some(id), world) as u64;
    let class = world.units().get(id).and_then(|unit| world.class(unit.unit.mUnitClass?));
    let category = class.expect("live editor class").fields.mCategory;
    if category == ee_sim::unit_ids::EEUnitCategory::kUnitCategoryResource as u32 {
        world.units_mut().get_mut(id).expect("live editor unit").unit.mResourceAmount = 0;
    }
    kill(owner, unit, world);
    let player = crate::gamecpp::records::unit_player_in(unit as usize, world);
    if let Some(unit) = ee_sim::ids::UnitHandle::from_u64(unit) {
        player_units::kill_unit(owner, player as u64, unit, false, world);
    }
}

fn kill(owner: &WorldCell, unit: u64, world: &mut World) {
    ee_sim::units::unit_calls::game::kill_for(owner, UnitHandle::from_u64(unit), false, false, false, world);
}

impl SeaHost for Host<'_> {
    fn has_tile(&self, [x, y]: [i32; 2], world: &World) -> bool {
        crate::gamecpp::map::map_tile(map(world), x as i64, y as i64, world) != 0
    }
    fn point_height(&self, [x, y]: [i32; 2], world: &World) -> Option<f32> {
        let (x, y) = (x as u32, y as u32);
        let terrain = terrain_in(world);
        terrain.is_valid_point(x, y).then(|| terrain.z(x, y))
    }
    fn ambient(&self, terrain: i32) -> AmbientUnits {
        crate::gamecpp::db_media::editor_terrain(terrain).map_or_else(AmbientUnits::default, |terrain| AmbientUnits {
            only: terrain.ambients_only,
            classes: terrain.classes.len() as i32,
            chance: terrain.chance,
        })
    }
    fn ambient_class(&self, terrain: i32, index: i32) -> i32 {
        crate::gamecpp::db_media::editor_terrain(terrain).and_then(|t| t.class(index)).unwrap_or(0)
    }
    fn seed(&self) -> u32 {
        ee_base::time::current_time() as u32
    }
    fn elevation_tool(&self) -> crate::editor::editor_elevation::ElevationTool {
        editor_form_ffi::editor_snapshot().elevation.tool
    }
    fn raise(&mut self, r: SeaRect, c: ElevationChange, world: &mut World) -> SeaRect {
        let mut bounds = [r.left, r.right, r.top, r.bottom];
        let change = [c.height, c.plateau, c.slope, c.roughness];
        crate::gamecpp::map_more::raise(self.owner(), map(world), &mut bounds, change, c.raise, world);
        let [left, right, top, bottom] = bounds;
        SeaRect { left, right, top, bottom }
    }
    fn stop_follow(&mut self, world: &mut World) {
        world.shared.camera.set_scene_current(false);
        self.camera.expect("queued paint camera").set_following(false);
        world.shared.camera.set_lists_current(false);
    }
    fn paint(&mut self, r: SeaRect, t: i32, x: i32, world: &mut World) {
        let area = [r.left, r.right, r.top, r.bottom];
        let mut left_out = std::collections::BTreeSet::new();
        if crate::mods::editor::asks_paint_tile(world) {
            let tiles = (r.bottom..=r.top).rev().flat_map(|y| (r.left..=r.right).map(move |x| [x, y]));
            let refused =
                |tile: &[i32; 2]| self.has_tile(*tile, world) && !crate::mods::editor::paints_tile(world, *tile);
            left_out.extend(tiles.filter(refused));
        }
        crate::gamecpp::map_more::paint_rect(self.owner(), map(world), area, t, x, &left_out, world);
    }
    fn plant(&mut self, class: i32, tile: [i32; 2], world: &mut World) {
        if crate::mods::editor::asks_paint_tile(world) && !crate::mods::editor::paints_tile(world, tile) {
            return;
        }
        let player = player_at(world, 0);
        if ee_sim::units::uu_ffi::can_build_at(
            self.owner(),
            ee_sim::ids::PlayerHandle::from_u64(player as u64),
            class,
            tile,
            false,
            world,
        ) {
            let player = crate::gamecpp::player_id(player, world) as i32;
            let class = ee_sim::ids::UnitClassHandle::from_raw(uc_at_in(world, class as usize));
            ee_sim::units::uck_dispatch::game::create_unit(self.owner(), class, None, tile, player, false, world);
        }
    }
    fn cliffs(&mut self, r: SeaRect, world: &mut World) {
        let area = [r.left, r.right, r.bottom, r.top];
        crate::gamecpp::map_more::update_cliffs(self.owner(), map(world), area, world);
    }
    fn remove_flat(&mut self, r: SeaRect, world: &mut World) {
        let area = [r.left, r.right, r.bottom, r.top].map(|v| v as u32);
        crate::gamecpp::map_more::remove_flat_cliffs(self.owner(), map(world), area, world);
    }
    fn redraw(&mut self, r: SeaRect, world: &mut World) {
        crate::gamecpp::minimap::ee_gamecpp_minimap_redraw_rect([r.left, r.right, r.top, r.bottom], world);
    }
    fn store_tile(&mut self, world: &mut World) {
        crate::editor::editor_groups_ffi::store_mouse_tile(world);
    }
    fn elevation_changed(&mut self, r: SeaRect, world: &mut World) {
        if let Some(fx) = crate::gamecpp::fx_world::current(world) {
            crate::sim_world::WorldScope::outputs(world).apply(|scope| {
                fx.elevation_changed(scope.token(), r.left.into(), r.top.into(), r.right.into(), r.bottom.into(), world)
            });
        }
    }
    fn tile_units(&mut self, x: i32, y: i32, world: &mut World) -> Vec<(UnitId, bool)> {
        let tile = world
            .map_by_handle(crate::gamecpp::map::map_in(world) as u64)
            .and_then(|map| map.tile(x.into(), y.into()))
            .map(|tile| tile.unit_snapshot())
            .unwrap_or_default();
        let mut units = Vec::new();
        for handle in tile {
            let id = world.units().id_of_handle(handle).expect("live editor unit");
            let first = first_part(world, id);
            let unit = unit_handle_opt_in(Some(first), world);
            crate::gamecpp::unit_reference(self.owner(), unit, world);
            units.push((first, is_path_point(world, first)));
        }
        units
    }
    fn remove_unit(&mut self, id: UnitId, world: &mut World) {
        let unit = unit_handle_opt_in(Some(id), world);
        remove(self.owner(), id, world);
        crate::gamecpp::unit_dereference(self.owner(), unit, world);
    }
}

impl PaintRef {
    pub(crate) fn queue_area(&self, [left, top, right, bottom]: [i32; 4], world: &mut World) -> bool {
        self.with(|paint| {
            paint.set_area(&mut Host { owner: None, camera: None }, SeaRect { left, top, right, bottom }, world)
        })
        .unwrap_or(false)
    }
    pub(crate) fn run(&self, owner: &WorldCell, camera: &ee_render::camera::GameCamera, world: &mut World) {
        self.with(|paint| paint.run(&mut Host { owner: Some(owner), camera: Some(camera) }, world));
    }
}

pub(crate) struct Selection<'a>(pub &'a WorldCell);

impl SelectionHost for Selection<'_> {
    fn selected_count(&self) -> usize {
        editor_form_ffi::selected_unit_count() as usize
    }
    fn selected(&self, index: usize, world: &World) -> Option<UnitId> {
        world.units().id_of_handle(editor_form_ffi::selected_unit(index as u32, world)?.raw_u64())
    }
    fn select(&mut self, unit: UnitId, world: &mut World) {
        let unit = UnitHandle::from_raw(unit_handle_opt_in(Some(unit), world)).expect("live editor unit");
        run_form_command(FormCommand::Select(unit), world);
    }
    fn deselect(&mut self, unit: Option<UnitId>, world: &mut World) {
        run_form_command(FormCommand::Deselect(UnitHandle::from_raw(unit_handle_opt_in(unit, world))), world);
    }
    fn deselect_first(&mut self, world: &mut World) {
        run_form_command(FormCommand::DeselectFirst, world);
    }
    fn clear_selection(&mut self, world: &mut World) {
        run_form_command(FormCommand::ClearSelection, world);
    }
    fn refresh_selection(&mut self, world: &mut World) {
        send_to_unit_tab(UnitEvent::UpdateSelection, world);
    }

    fn unit(&self, id: SavedUnitId, world: &World) -> Option<UnitId> {
        let unit = crate::rts::world::unit(&world.rts_record, id.raw(), world);
        world.units().id_of_handle(unit as u64)
    }
    fn player_unit(&self, player: PlayerId, id: SavedUnitId, world: &World) -> Option<UnitId> {
        let player = player_at(world, player.index());
        let unit = player_units::player_unit_in(world, ee_sim::ids::PlayerHandle::from_raw(player)?, id.raw())?;
        world.units().id_of_handle(unit.as_handle())
    }
    fn pick(&mut self, rectangle: GeRectangle, unit_type: i32, world: &World) -> Vec<SavedUnitId> {
        use crate::gamecpp::picker::{pick_ids, PickScope};
        pick_ids(self.0, &rectangle, PickScope::Pickable, unit_type, world).into_iter().map(SavedUnitId::new).collect()
    }
    fn pick_at_mouse(&mut self, world: &mut World) -> Option<UnitId> {
        crate::gamecpp::editor_actions_host::pick_at_mouse(self.0, world)
    }
    fn release(&mut self, unit: UnitId, world: &mut World) {
        crate::gamecpp::unit_dereference(self.0, unit_handle_opt_in(Some(unit), world), world);
    }

    fn rotate(&mut self, unit: UnitId, yaw: f32, world: &mut World) {
        let unit = unit_handle_opt_in(Some(unit), world);
        let mut t = crate::gamecpp::records::complex_location_in(unit, world);
        t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0.0, 0.0);
        let complex = crate::gamecpp::records::complex_of_in(unit, world);
        ee_sim::units::u12a_small::game::set_transformation_of(
            self.0,
            ee_sim::ids::UnitHandle::from_raw(complex),
            &t.m,
            true,
            world,
        );
    }
    fn remove_simple(&mut self, unit: UnitId, world: &mut World) {
        remove(self.0, unit, world);
    }
    fn leave_air_traffic(&mut self, id: UnitId, world: &mut World) {
        let class = world.units().get(id).and_then(|unit| world.class(unit.unit.mUnitClass?));
        let class = class.expect("live editor class");
        let air_traffic = class.fields.mAirTrafficType as usize;
        if !ee_sim::units::cls_dispatch::class_is_land_building(Some(class.as_handle()), world) {
            return;
        }
        let control = crate::hud::hud_views::unit_owner(
            crate::gamecpp::records::UnitKey::Id(id),
            |_, _, player| player.objects().get().mAirTraffic.get(air_traffic.checked_sub(1)?).copied().flatten(),
            world,
        );
        if let Some(control) = control {
            ee_sim::units::atc::ee_units_atc_remove_airport(self.0, control, id, world);
        }
    }
    fn kill_cargo(&mut self, unit: UnitId, world: &mut World) {
        let unit = unit_handle_opt_in(Some(unit), world) as u64;
        ee_sim::units::cu_cargo::kill_cargo(
            &mut Game::for_owner(self.0),
            ee_sim::ids::UnitHandle::from_u64(unit),
            world,
        );
    }
    fn kill_part(&mut self, unit: UnitId, player: Option<PlayerId>, world: &mut World) {
        let unit = unit_handle_opt_in(Some(unit), world) as u64;
        let player = player.map_or(0, |player| world.player_handle(player));
        kill(self.0, unit, world);
        if let Some(unit) = ee_sim::ids::UnitHandle::from_u64(unit) {
            player_units::kill_unit(self.0, player, unit, false, world);
        }
    }
    fn unload(&mut self, container: UnitId, index: usize, world: &mut World) {
        let container = unit_handle_opt_in(Some(container), world);
        let location = with_unit_in(container, |unit| unit.physical_model.location, world);
        let (container, index) = (container as u64, index as i64);
        ee_sim::units::cu_body::game::unload_cargo_at_matrix(
            self.0,
            ee_sim::ids::UnitHandle::from_u64(container),
            index,
            &location.m,
            world,
        );
    }
}

fn is(message: usize, id: EEMessageID) -> bool {
    nemsg::message_type(message) == id as u8
}

/// The click a selection message stands for; none for any other message.
fn click(message: usize) -> Option<Click> {
    let unit = || SavedUnitId::new(mrecord::word(message, 1));
    if is(message, EEMessageID::kMessageSelectUnit) {
        Some(Click::Select(unit()))
    } else if is(message, EEMessageID::kMessageAddUnitToSelectedGroup) {
        Some(Click::Toggle(unit()))
    } else if is(message, EEMessageID::kMessageAlwaysAddUnitToSelectedGroup) {
        Some(Click::Add(unit()))
    } else if is(message, EEMessageID::kMessageUnselectAllUnits) {
        Some(Click::Clear)
    } else {
        None
    }
}

fn lasso(message: usize) -> Option<Lasso> {
    let mode = if is(message, EEMessageID::kMessageSelectUnits) {
        LassoMode::Replace
    } else if is(message, EEMessageID::kMessageAddUnitsToSelectedGroup) {
        LassoMode::Add
    } else if is(message, EEMessageID::kMessageAddAndRemoveUnitsFromSelectedGroup) {
        LassoMode::Toggle
    } else {
        return None;
    };
    Some(Lasso { mode, rectangle: mrecord::rectangle(message), unit_type: mrecord::word(message, 4) as i32 })
}

impl Selection<'_> {
    /// Apply and release the message of a click action.
    pub(crate) fn click(&mut self, message: usize, world: &mut World) {
        if message != 0 {
            apply_click(self, click(message), world);
            nemsg::release(message);
        }
    }

    /// Apply and release the message of a lasso action.
    pub(crate) fn lasso(&mut self, message: usize, world: &mut World) {
        if message != 0 {
            apply_lasso(self, lasso(message), world);
            nemsg::release(message);
        }
    }

    /// The message of a click at the mouse, for the action that posts it; 0 when it changes nothing.
    pub(crate) fn click_message(&mut self, rotating: bool, world: &mut World) -> usize {
        match click_execute(self, rotating, world) {
            Some(Click::Toggle(unit)) => mrecord::new_record(
                EEMessageID::kMessageAddUnitToSelectedGroup as u8,
                &[EeGamecppMrValue::integer(unit.raw().into())],
            ),
            Some(Click::Clear) => mrecord::new_record(EEMessageID::kMessageUnselectAllUnits as u8, &[]),
            Some(Click::Select(_) | Click::Add(_)) | None => 0,
        }
    }

    /// `EESEALasso::SelectInRectangle`: the selected units in the rectangle deselected, the action posted (the
    /// original's second argument is unused).
    pub(crate) fn deselect_in(&mut self, rectangle: GeRectangle, action: usize, world: &mut World) {
        lasso_select(self, Lasso { mode: LassoMode::Remove, rectangle, unit_type: 0 }, world);
        crate::commands::runtime::post(action);
    }
}
