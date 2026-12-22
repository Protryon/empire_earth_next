//! Live world and placement callbacks for shared scenario editor actions.

use ee_sim::ids::{PlayerId, SavedUnitId};
use ee_sim::units::map_save::GridHeader;
use ee_sim::units::upgrade_media::{
    Request, EE_UNITS_UPGRADE_MEDIA_LOAD as LOAD, EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS as LOAD_BUTTONS,
    EE_UNITS_UPGRADE_MEDIA_UNLOAD as UNLOAD,
};
use ee_sim::World;

use crate::editor::editor_actions::{PaintRef, SePaintKind, SeuDelete};
use crate::editor::editor_actions_ffi::Selection;
use crate::editor::editor_calls::run_form_command;
use crate::editor::editor_form::FormCommand;
use crate::editor::editor_unit_ffi::UnitEvent;
use crate::editor::editor_whole::{
    ActionHost, MapPlayer, RandomMapPlan, SewAction, SewActionRef, SewElevation, SewGate, SewKind, SewWall,
};
use crate::gamecpp::ghost_preview::PlacementOwner;
use crate::gamecpp::map::{map_in, terrain_in, terrain_mut_in};
use crate::gamecpp::minimap;
use crate::gamecpp::records::{current_player_in, player_at, uc_at_in, with_world_fields_mut, world_fields, world_rts};
use crate::sim_world::WorldCell;

fn map(world: &World) -> usize {
    world_rts(&world.shared).mMap
}

#[derive(Default)]
pub(super) struct Host<'a>(pub(super) Option<PlacementOwner>, pub(super) Option<&'a WorldCell>);

impl Host<'_> {
    /// The world of the placement, else of the running action, else of the open editor.
    pub(super) fn world(&self) -> Option<&WorldCell> {
        let own = self.0.as_ref().map(|placement| placement.world).or(self.1);
        own.or_else(|| crate::editor::editor_form_ffi::editor_owner(0))
    }
}

impl Host<'_> {
    /// Load or unload the media of the class that a technology of the database tree builds.
    fn technology_media(&self, player: i32, technology: i32, request: Request, world: &mut World) {
        use crate::tech_tree::objects::{get, global_tree, nd};
        let Some(owner) = self.world() else { return };
        let player = player_at(&world.shared, player as usize);
        let node = get(global_tree(world), technology, world).expect("the database tree's node");
        crate::gamecpp::player_class_media(owner, player, nd(node, world).mUnitClass, request, world);
    }
}

/// Load a pending unit's media; the type of its class when it is a built land building.
fn load_pending(owner: &WorldCell, handle: u64, world: &mut World) {
    let unit = world.units().get_by_handle(handle).expect("live editor unit");
    let complex = unit.rts.mObjectKind.mValue == ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let foundation = complex && unit.complex.mIsFoundation;
    ee_sim::units::unit_calls::game::load_media(owner, handle, foundation, world);
}

/// The class of a built land building, whose buttons its player loads.
fn button_class(world: &World, handle: u64) -> Option<i32> {
    let unit = world.units().get_by_handle(handle)?;
    let class = world.class(unit.unit.mUnitClass?)?;
    let land = ee_sim::units::cls_dispatch::class_is_land_building(Some(class.as_handle()), world);
    let built = land && world.units().get(unit.unit.mComplexUnit?)?.complex.mIsBuilt;
    built.then_some(class.fields.mUnitType as i32)
}

impl ActionHost for Host<'_> {
    fn localize(&mut self, job: &crate::editor::editor_selt::Localization, world: &mut World) {
        crate::editor::editor_selt_ffi::run_localization(job, self.world(), world);
    }
    fn retain_save(&mut self, save: usize) {
        crate::gamecpp::game_actions_cpp_host::retain(save);
    }
    fn release_save(&mut self, save: usize, world: &mut World) {
        crate::gamecpp::game_actions_cpp_host::release(save, world);
    }

    fn exit_editor(&mut self, test: bool, world: &mut World) {
        run_form_command(FormCommand::Exit { test }, world);
    }
    fn store_tab(&mut self, world: &mut World) {
        run_form_command(FormCommand::StoreGroup, world);
    }
    fn in_editor(&self) -> bool {
        crate::ui_runtime::ui_objects::in_scenario_editor()
    }
    fn prepare_save(&mut self, world: &mut World) {
        crate::gamecpp::map::prepare_save(self.live_world(), world);
    }
    fn open_save_screen(&mut self, scenario: bool) {
        use crate::menu::save_load::{EE_SCREENS_SL_SAVE_SCREEN_GAME, EE_SCREENS_SL_SAVE_SCREEN_SCENARIO};
        let screen = if scenario { EE_SCREENS_SL_SAVE_SCREEN_SCENARIO } else { EE_SCREENS_SL_SAVE_SCREEN_GAME };
        if let Some(event) = crate::ui_runtime::cpp_events::screen_event(screen, 0, 0) {
            crate::ui_runtime::ui_objects::ui_post_event(event);
            crate::ui_runtime::game_event::release(event);
        }
    }
    fn fill_tech_list(&mut self, left: bool, first: i32, last: i32, world: &mut World) {
        use crate::editor::editor_players::tech::{live::transfer, Side};
        let side = if left { Side::Enabled } else { Side::Disabled };
        let editor = crate::ui_runtime::ui_objects::editor_word();
        transfer(editor, side, first as usize..=last as usize, world);
    }
    fn rotate_selection(&mut self, yaw: f32, world: &mut World) {
        crate::editor::editor_actions::rotate_selection(&mut Selection(self.live_world()), yaw, world);
    }
    fn delete(&mut self, what: SeuDelete, world: &mut World) {
        crate::editor::editor_actions::delete_units(&mut Selection(self.live_world()), what, world);
    }
    fn set_paint_area(&mut self, rectangle: [i32; 4]) {
        let rectangle = rectangle.map(|v| v as f32);
        crate::editor::editor_form_ffi::update_brush(|brush| brush.rect = rectangle);
    }
    fn unit_player(&self, unit: SavedUnitId, world: &World) -> Option<PlayerId> {
        let unit = crate::rts::world::unit(&world_rts(&world.shared), unit.raw(), world);
        let id = world.units().id_of_handle(unit as u64)?;
        world.units().get(id)?.rts.mPlayer.or(PlayerId::from_index(0))
    }

    fn pause(&mut self) {
        use crate::input::input_direct::{world_write_lock, world_write_unlock};
        crate::gamecpp::gfx_resume_pause(false);
        world_write_unlock();
        crate::frame::leave();
        while !crate::rts::graphics::is_paused() {
            ee_base::plat_core::time::sleep(1);
        }
        crate::frame::enter();
        world_write_lock();
    }
    fn reset_world(&mut self, world: &mut World) {
        let owner = self.live_world();
        crate::gamecpp::world::reset(owner, world);
        crate::gamecpp::editor_actions_host::renew_managers(owner, world);
    }
    fn new_map(&mut self, grid: GridHeader, terrain: i32, world: &mut World) {
        let owner = self.live_world();
        let (map, _session) = crate::gamecpp::map_more::map_new(owner, grid, terrain, world);
        let session = crate::gamecpp::records::world_handle(&world.shared);
        crate::gamecpp::world_set_map(owner, session, map, world);
    }
    fn elevation(&mut self) -> Option<SewElevation> {
        crate::editor::editor_elevation_file::read(crate::editor::editor_map_ffi::elevation_input()?)
    }
    fn clear_continents(&mut self, world: &mut World) {
        crate::gamecpp::app_direct::continents_clear(self.live_world(), map(world), world);
    }
    fn build_continents(&mut self, world: &mut World) {
        crate::gamecpp::app_direct::continents_build_regions(self.live_world(), map(world), world);
    }
    fn scatters_units(&self, terrain: i32) -> bool {
        crate::gamecpp::db_media::editor_terrain(terrain).is_some_and(|terrain| terrain.chance > 0)
    }
    fn post_ambient_paint(&mut self, terrain: i32, size: u32, world: &mut World) {
        let record = crate::gamecpp::db_media::terrain_slot(terrain as usize);
        let texture = record.map_or(0, |record| crate::gamecpp::records::terrain_record(record).mColorType);
        let last = (size as i32).wrapping_sub(1);
        let paint = crate::gamecpp::game_actions_cpp_host::ga_new_with(
            crate::commands::game_actions::ActionKind::EditorPaint,
            |action| {
                action.mPaint = Some(PaintRef::new(SePaintKind::Terrain { terrain, texture }));
                crate::commands::game_actions_ffi::paint_set_area(action, 0, last, last, 0, world);
            },
        );
        crate::commands::runtime::post(paint);
        crate::gamecpp::game_actions_cpp_host::release(paint, world);
    }
    fn create_influence_table(&mut self, world: &mut World) {
        world.create_influence_table();
    }
    fn place_camera(&mut self, [x, y, z]: [f32; 3], world: &mut World) {
        let owner = self.live_world();
        crate::gamecpp::camera_io::ee_screenscpp_camera_set_location(x, y, z, true, true, world, owner);
    }
    fn set_minimap(&mut self, world: &mut World) {
        let minimap = &self.live_world().minimap;
        minimap::ee_gamecpp_minimap_set_map(minimap, map(world), world);
        crate::hud::mini_map_calls::ffi::ee_screens_mm_update(minimap, world);
    }
    fn redraw_minimap(&mut self, world: &mut World) {
        minimap::ee_gamecpp_minimap_redraw_all(world);
        minimap::ee_gamecpp_minimap_redraw(world);
    }
    fn resume(&mut self, world: &mut World) {
        // The editor has already paused drawing. Finish the pair in this
        // edit so that a following UI pause never waits on a scene command
        // queued behind the UI thread's own world writer.
        let owner = self.live_world();
        crate::gamecpp::render_object::release_scene(owner, world);
        crate::gamecpp::render_object::initialise_scene(owner, &owner.camera);
        let _ = crate::rts::graphics::request_pause(false);
    }

    fn map_size(&self, world: &World) -> u32 {
        crate::ui_runtime::uit_direct::map_dimensions(world).size as u32
    }
    fn valid_point(&self, x: u32, y: u32, world: &World) -> bool {
        terrain_in(world).is_valid_point(x, y)
    }
    fn valid_tile(&self, x: u32, y: u32, world: &World) -> bool {
        terrain_in(world).is_valid_tile(x, y)
    }
    fn height(&self, x: u32, y: u32, world: &World) -> f32 {
        terrain_in(world).z(x, y)
    }
    fn set_height(&mut self, x: u32, y: u32, z: f32, world: &mut World) {
        terrain_mut_in(world).set_z(x, y, z);
    }
    fn compute_normal(&mut self, x: u32, y: u32, world: &mut World) {
        terrain_mut_in(world).compute_vertex_normal(x, y);
    }
    fn set_tile(&mut self, x: u32, y: u32, water: bool, z: f32, world: &mut World) {
        terrain_mut_in(world).set_is_water(x, y, water);
        let map = map_in(world) as u64;
        if let Some(tile) = world.map_by_handle_mut(map).and_then(|map| map.tile_mut(x.into(), y.into())) {
            tile.set_height(z);
        }
    }
    fn compute_shorelines(&mut self, x: u32, y: u32, world: &mut World) {
        terrain_mut_in(world).compute_shorelines(x, y);
    }
    fn paint_tile(&mut self, x: u32, y: u32, terrain: i32, world: &mut World) {
        let tile = [x, y].map(|v| v as i32);
        crate::gamecpp::map_more::paint(self.live_world(), map(world), tile, terrain, world);
    }
    fn set_water_color(&mut self, x: u32, y: u32, world: &mut World) {
        terrain_mut_in(world).set_water_color_set(x, y);
    }
    fn update_cliffs(&mut self, size: u32, world: &mut World) {
        let area = [0, size as i32, 0, size as i32];
        crate::gamecpp::map_more::update_cliffs(self.live_world(), map(world), area, world);
    }

    fn player_count(&self, world: &World) -> u32 {
        world_rts(&world.shared).mNumPlayers
    }
    fn player_slots(&self, world: &World) -> i32 {
        world_fields(&world.shared).mMaxPlayers
    }
    fn set_player_slots(&mut self, count: u32, world: &mut World) {
        with_world_fields_mut(&world.shared, |fields| fields.mMaxPlayers = count as i32);
    }
    fn local_player(&self, world: &World) -> i32 {
        crate::gamecpp::player_id(current_player_in(&world.shared), world) as i32
    }
    fn map_dimensions(&self, size: u32) -> (i32, i32) {
        crate::gamecpp::options::map_dimensions(size)
    }
    fn default_terrain(&self) -> i32 {
        crate::gamecpp::db_media::default_terrain()
    }
    fn map_player(&self, slot: usize, world: &World) -> Option<MapPlayer> {
        use ee_sim::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
        let player = player_at(&world.shared, slot);
        (player != 0).then(|| MapPlayer {
            observer: crate::ui_runtime::uit_direct::mg_player_observer(player, world),
            human: kind_of(world, player as u64) == EeUnitsPlayerKindTag::Human,
            start_epoch: crate::editor::editor_tech::start_epoch(player, world),
        })
    }
    fn random_map(&mut self, plan: &RandomMapPlan, world: &mut World) -> [f32; 3] {
        let players: Vec<_> = plan
            .players
            .iter()
            .map(|&slot| ee_sim::ids::PlayerHandle::from_raw(player_at(&world.shared, slot)))
            .collect();
        let (seed, catalog) = {
            let interface = crate::gamecpp::records::user_interface();
            (interface.seed(), interface.generators.clone())
        };
        let mut camera = [0.0; 3];
        crate::gamecpp::rmap_host::create_random_map(
            self.live_world(),
            plan.epoch,
            &players,
            plan.local,
            catalog.script_at(plan.style),
            (seed, map(world)),
            &mut camera,
            world,
        );
        camera
    }
    fn add_pending(&mut self, slot: usize, world: &mut World) {
        use ee_sim::units::player_units::{pending_unit, EditorPending};
        let owner = self.live_world();
        let player = player_at(&world.shared, slot);
        let Some(handle) = ee_sim::ids::PlayerHandle::from_raw(player) else { return };
        // Queuing a unit can add units to the list.
        let mut index = 0;
        while let Some(unit) = pending_unit(world, handle, index) {
            load_pending(owner, unit, world);
            EditorPending { player: handle, index }.queue_in(world);
            if let Some(class) = button_class(world, unit) {
                crate::gamecpp::player_class_media(owner, player, class, LOAD_BUTTONS, world);
            }
            index += 1;
        }
    }

    fn load_technology_media(&mut self, player: i32, technology: i32, world: &mut World) {
        self.technology_media(player, technology, LOAD, world);
    }
    fn unload_technology_media(&mut self, player: i32, technology: i32, world: &mut World) {
        self.technology_media(player, technology, UNLOAD, world);
    }
    fn plan_wall(&mut self, wall: SewWall, world: &mut World) {
        use crate::tech_tree::objects::{get, nd, player_tree};
        use ee_sim::units::uu_world::WallPlacement;
        let owner = self.live_world();
        let player = player_at(&world.shared, wall.player as usize);
        let node = get(player_tree(player, world), wall.technology, world).expect("the tree's tech node");
        let class = uc_at_in(world, nd(node, world).mUnitClass as usize);
        ee_sim::units::uu_ffi::plan_wall_in(
            owner,
            (wall.start.into(), wall.end.into()),
            (
                ee_sim::ids::UnitClassHandle::from_raw(class),
                ee_sim::ids::PlayerHandle::from_raw(player).expect("a player with a technology tree"),
            ),
            WallPlacement::Complete(&mut |unit, world| {
                ee_sim::units::cu_body::game::set_built(
                    owner,
                    ee_sim::ids::UnitHandle::from_u64(unit),
                    true,
                    false,
                    true,
                    world,
                );
            }),
            true,
            &mut Vec::new(),
            world,
        );
    }
    fn build_gate(&mut self, gate: SewGate, world: &mut World) {
        let SewGate { x, y, player, technology, direction } = gate;
        ee_sim::units::ucb_gate::GateOrder { tile: [x, y], player, technology, direction }
            .apply(self.live_world(), world);
    }
    fn select_unit_type(&mut self, world: &mut World) {
        super::editor_unit_ffi::send_to_unit_tab(UnitEvent::Select, world);
    }
}

impl SewActionRef {
    pub(crate) fn new(owner: usize, kind: SewKind) -> Self {
        Self::from_action(SewAction::new(&mut Host::default(), owner, kind))
    }

    /// Run only after the queue can resolve the action's owner.
    pub(crate) fn begin(&self, world: &mut World) {
        self.with(|a| a.begin(&mut Host::default(), world));
    }

    pub(crate) fn run(&self, owner: &WorldCell, world: &mut World) {
        self.with(|a| a.run(&mut Host(self.placement(), Some(owner)), world));
    }

    pub(crate) fn free(&self, world: &mut World) {
        if let Some(action) = self.take() {
            action.free(&mut Host::default(), world);
        }
    }

    pub(crate) fn rotate(&self, yaw: f32) {
        self.with(|a| a.rotate(&mut Host::default(), yaw));
    }
    pub(crate) fn area_corner(&self, [x, y]: [i32; 2]) {
        self.with(|a| a.area_corner(&mut Host::default(), x, y));
    }
    pub(crate) fn place_wall(&self, wall: SewWall, world: &mut World) {
        self.with(|a| a.place_wall(&mut Host::default(), wall, world));
    }
    pub(crate) fn place_gate(&self, gate: SewGate, placement: PlacementOwner, world: &mut World) -> bool {
        self.with(|a| a.place_gate(&mut Host(Some(placement), None), gate, world)).unwrap_or(false)
    }
    pub(crate) fn place_unit(&self, player: PlayerId, placement: PlacementOwner, world: &mut World) -> bool {
        self.with(|a| a.place_unit(&mut Host(Some(placement), None), player, world)).unwrap_or(false)
    }
    /// Keep the same preview section available when the queued move runs later.
    pub(crate) fn pick_up(&self, id: SavedUnitId, placement: PlacementOwner, world: &mut World) {
        self.with(|a| {
            self.retain_placement(&placement);
            a.pick_up(&mut Host(Some(placement), None), id, world);
        });
    }
    pub(crate) fn put_down(&self, placement: PlacementOwner, world: &mut World) {
        self.with(|a| {
            self.retain_placement(&placement);
            a.put_down(&mut Host(Some(placement), None), world);
        });
    }
    pub(crate) fn cancel(&self, world: &mut World) {
        self.with(|a| a.cancel(&mut Host(self.placement(), None), world));
    }
    pub(crate) fn moving(&self) -> bool {
        self.with_ref(SewAction::moving).unwrap_or(false)
    }
    pub(crate) fn place_push(&self, entry: crate::editor::editor_place::SepPlaced) {
        self.with(|a| a.place_push(entry));
    }
}
