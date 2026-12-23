//! The live host of the game actions (`game_actions.rs`), and the entry points of the game and the editor for them.
//! Each call borrows the action record through dispatch.

use core::num::NonZeroUsize;

use ee_base::fs::FileHandle;
use ee_base::math::types::{Ge2DPoint, Ge3DPlane, Ge3DPoint, GeRectangle};
use ee_base::string_ids::{IDS_ATTEMPTING_TO_CONNECT_TO_NEW_HOST, IDS_HOST_IS_GONE};
use ee_base::time::current_time;
use ee_net::msgid::NESlot;
use ee_net::net::ffi_comms::EeNetCommsField;
use ee_sim::game_ids::{EEGraphicEffectID, EESoundID};
use ee_sim::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
use ee_sim::message_ids::EEMessageID;
use ee_sim::unit_ids::{EEUnitCategory, EEUnitKindFlag};
use ee_sim::units::group_obj;
use ee_sim::world::game_hooks::SharedWorld;
use ee_sim::world::{ClassView, PlayerView, TileView, UnitClass, UnitView, WorldView};
use ee_sim::World;

use crate::civilization::profile::Text;
use crate::commands::game_actions::{ActionKind, ActionValue, Click, EeScreensGaFields, Ga, QuickLoad, ViewCommand};
use crate::commands::game_actions_host::{self, *};
use crate::editor::editor_actions_ffi::Selection;
use crate::editor::{editor_actions::PaintRef, editor_whole::SewActionRef};
use crate::editor::{editor_form, editor_form_ffi, editor_ids, editor_selt::LoadJob, editor_selt_direct};
use crate::gamecpp::camera_io::CameraIoHost;
use crate::gamecpp::global_objects::{self, NetworkName};
use crate::gamecpp::{map, msg_direct, net, persist_save, records, session_objs, wstr::add_chat_text};
use crate::hud::hud_direct::resource_string;
use crate::sim_world::{ReleasedWorld, WorldScope};

/// A synchronous command can outlive the UI screen that created it. Resolve
/// the dispatch world once per entry and use the current queue session.
pub(crate) struct CommandContext<'a> {
    owner: Option<&'static crate::sim_world::WorldCell>,
    queued_session: Option<&'a SharedWorld>,
}

impl<'a> CommandContext<'a> {
    pub(crate) fn new(scope: &'a crate::sim_world::WorldScope<'_>) -> Self {
        Self { owner: scope.owner, queued_session: None }
    }
}

fn dispatch<R>(
    owner: Option<&'static crate::sim_world::WorldCell>,
    mut scope: crate::sim_world::WorldScope<'static>,
    run: impl FnOnce(&mut CommandContext<'_>) -> R,
) -> R {
    scope.owner = owner;
    run(&mut CommandContext::new(&scope))
}

impl CommandContext<'_> {
    fn action_owner(&self) -> &'static crate::sim_world::WorldCell {
        self.owner.expect("game action without a session owner")
    }

    fn action_session(&self) -> &SharedWorld {
        self.queued_session.expect("camera operation outside the UI action queue")
    }

    fn action_camera(&self, sim_world: &ee_sim::World) -> CameraIoHost<'_> {
        CameraIoHost::new(sim_world, self.action_owner(), &self.action_owner().camera)
    }
}

fn minimap_matrix(owner: &crate::sim_world::WorldCell) -> [f32; 6] {
    let m = owner.minimap.layout().pixel_to_map.m;
    [m[0][0], m[0][1], m[0][3], m[1][0], m[1][1], m[1][3]]
}

fn unit_view(unit: UnitHandle, world: &World) -> Option<UnitView<'_>> {
    UnitView::from_world_handle(world, unit.raw_u64())
}

/// The complex unit of a unit; a complex unit's own one is itself.
fn complex_view(unit: UnitHandle, world: &World) -> Option<UnitView<'_>> {
    unit_view(unit, world)?.complex_unit()
}

fn class_view(unit: UnitHandle, world: &World) -> Option<ClassView<'_>> {
    unit_view(unit, world)?.class()
}

/// One fact of a unit's class (its zero for a unit that is gone).
fn of_class<R: Default>(unit: UnitHandle, world: &World, read: impl FnOnce(&UnitClass) -> R) -> R {
    class_view(unit, world).map(|class| read(class.unit_class())).unwrap_or_default()
}

fn current_player(world: &World) -> Option<PlayerView<'_>> {
    WorldView::from_world(world)?.current_player()
}

fn selected_group(world: &World) -> Option<ee_sim::ids::GroupId> {
    current_player(world)?.player().objects.mSelectedGroup
}

fn active_group(world: &World) -> Option<ee_sim::ids::GroupId> {
    current_player(world)?.player().objects.mActiveGroup
}

/// The technology's node in the current player's tree.
fn with_technology<R>(
    technology: i32,
    world: &World,
    read: impl FnOnce(&ee_sim::tech::store::TechNodeData) -> R,
) -> Option<R> {
    let tree = current_player(world)?.player().objects.mTechnologies.expect("a live tech tree");
    let node = world.tech().tree_get(tree, technology).expect("the tree's tech node");
    Some(read(world.tech().node_data(node).expect("a loaded tech node's data")))
}

fn handle(unit: u64) -> Option<UnitHandle> {
    UnitHandle::from_u64(unit)
}

/// The player in a slot of the world as the older record calls take it.
fn player_in_slot(index: usize, world: &World) -> usize {
    records::player_at(world, index)
}

impl SelectHost for CommandContext<'_> {
    fn record(&mut self, kind: EEMessageID, values: &[ActionValue]) -> MessageRef {
        let message = crate::gamecpp::mrecord::action_record(kind as u32, values);
        MessageRef::new(message).expect("a record has a handle")
    }
    fn select_units(
        &mut self,
        action: &mut EeScreensGaFields,
        rectangle: GeRectangle,
        unit_type: i32,
        kind: EEMessageID,
        world: &mut World,
    ) -> Option<MessageRef> {
        MessageRef::new(crate::gamecpp::msg_objs::ee_gamecpp_msg_select_units(
            action,
            self.action_owner(),
            rectangle,
            unit_type,
            kind as u8,
            world,
        ))
    }
    fn post(&mut self, action: usize) {
        assert_ne!(action, 0, "cannot post a standalone action");
        crate::commands::runtime::post(action);
    }
    fn mouse(&mut self) -> [f32; 2] {
        let position = msg_direct::mouse_position();
        [position.x, position.y]
    }
    fn pick(&mut self, at: [f32; 2], prefer_resources: bool, world: &mut World) -> Option<UnitHandle> {
        let picked = crate::gamecpp::picker::pick_default_at(self.owner?, at, prefer_resources.into(), true, world);
        UnitHandle::from_raw(picked)
    }
    fn reference(&mut self, unit: UnitHandle, world: &mut World) {
        crate::gamecpp::unit_reference(self.action_owner(), unit.raw(), world);
    }
    fn release(&mut self, unit: UnitHandle, world: &mut World) {
        crate::gamecpp::unit_dereference(self.action_owner(), unit.raw(), world);
    }
    fn unit_id(&mut self, unit: UnitHandle, world: &World) -> u32 {
        unit_view(unit, world).map_or(0, |unit| unit.id())
    }
}

impl OrderHost for CommandContext<'_> {
    fn send(&mut self, message: MessageRef) {
        net::global().local_input(message.get(), NESlot::kSlotNone as u8).ok();
    }
    fn release_message(&mut self, message: MessageRef) {
        crate::lle::nemsg::release(message.get());
    }
    fn reset_saved_group(&mut self, world: &mut World) {
        let player = records::current_player_in(world) as u64;
        let time = records::PhysicsStatus::of(world).game_ms as u32;
        crate::gamecpp::world_stats::record_context(world).saved_group_reset(
            world,
            PlayerHandle::from_u64(player),
            time,
        );
    }
    fn click_effect(
        &mut self,
        on: Option<UnitHandle>,
        [x, y, z]: [f32; 3],
        effect: EEGraphicEffectID,
        player: u32,
        world: &mut World,
    ) {
        use crate::gamecpp::fx_world;
        let made = WorldScope::outputs(world).apply(|scope| {
            let effects = fx_world::current(world)?;
            effects.target_marker(scope.token(), on, Ge3DPoint { x, y, z }, effect as u32, world)
        });
        // no effect was made: 0 is none's handle
        if let Some(effects) = fx_world::current(world) {
            effects.set_local(made.unwrap_or(0), player as i32);
        }
    }

    fn player(&mut self, world: &World) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(current_player(world)?.handle())
    }
    fn player_id(&mut self, world: &World) -> u32 {
        current_player(world).map_or(0, |player| player.id())
    }
    fn is_enemy(&mut self, player: u32, world: &World) -> bool {
        let enemies = current_player(world).map(|current| current.player().saved.mEnemies);
        enemies.is_some_and(|enemies| enemies.get(player as usize).is_some_and(|&enemy| enemy != 0))
    }

    fn group_size(&mut self, world: &World) -> usize {
        selected_group(world).map_or(0, |group| group_obj::len(world, group))
    }
    fn group_kinds(&mut self, world: &World) -> u32 {
        selected_group(world).map_or(0, |group| group_obj::kind_flags_of(world, group) as u32)
    }
    fn group_count_of(&mut self, category: EEUnitCategory, world: &World) -> usize {
        selected_group(world).map_or(0, |group| group_obj::count_units_of_kind(world, group, category as i64) as usize)
    }
    fn group_unit(&mut self, index: usize, world: &World) -> Option<UnitHandle> {
        group_obj::unit_at(world, selected_group(world)?, index)
    }
    fn group_type_count(&mut self, unit_type: i64, world: &World) -> i64 {
        selected_group(world).map_or(0, |group| group_obj::unit_type_count(world, group, unit_type))
    }
    fn group_first_of(&mut self, category: EEUnitCategory, world: &World) -> Option<UnitHandle> {
        group_obj::find_unit_of_category(world, selected_group(world)?, category as i64)
    }
    fn group_first_with(&mut self, kind: EEUnitKindFlag, world: &World) -> Option<UnitHandle> {
        group_obj::find_unit_with_flags(world, selected_group(world)?, kind as u32)
    }
    fn group_contains(&mut self, unit: Option<UnitHandle>, world: &World) -> bool {
        selected_group(world).is_some_and(|group| group_obj::contains(world, group, unit))
    }
    fn group_enters_forest(&mut self, world: &World) -> bool {
        const FOREST: usize = 4;
        selected_group(world).is_some_and(|group| group_obj::flags(world, group)[FOREST] != 0)
    }
    fn group_center(&mut self, world: &World) -> [f32; 2] {
        let mut bounds = [0.0; 4];
        if selected_group(world).is_some() {
            if let Some(player) = current_player(world) {
                group_obj::selected_bounds(world, player.key(), &mut bounds);
            }
        }
        game_actions_host::bounds_center(bounds)
    }
    fn group_first_id(&mut self, world: &World) -> u32 {
        let first = selected_group(world).and_then(|group| group_obj::first_unit(world, group));
        world.units().get_by_handle(first).map_or(0, |unit| unit.rts.mUnitID)
    }
    fn first_selected(&mut self, world: &World) -> Option<UnitHandle> {
        handle(crate::gamecpp::utilities::first_selected_unit(self.owner?, world)?)
    }

    fn world_unit(&mut self, id: i32, world: &World) -> Option<UnitHandle> {
        UnitHandle::from_raw(map::world_unit(id.into(), world))
    }
    fn unit_player(&mut self, unit: UnitHandle, world: &World) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(unit_view(unit, world)?.player()?.handle())
    }
    fn unit_player_id(&mut self, unit: UnitHandle, world: &World) -> u32 {
        unit_view(unit, world).and_then(|unit| unit.player()).map_or(0, |player| player.id())
    }
    fn complex_unit(&mut self, unit: UnitHandle, world: &World) -> Option<UnitHandle> {
        handle(unit_view(unit, world)?.complex_unit_handle())
    }
    fn on_tile(&mut self, unit: UnitHandle, world: &World) -> bool {
        unit_view(unit, world).is_some_and(|unit| unit.has_tile_node())
    }
    fn unit_tile_x(&mut self, unit: UnitHandle, world: &World) -> i32 {
        unit_view(unit, world).map_or(0, |unit| unit.tile_xy().0 as i32)
    }
    fn unit_tile_y(&mut self, unit: UnitHandle, world: &World) -> i32 {
        unit_view(unit, world).map_or(0, |unit| unit.tile_xy().1 as i32)
    }
    fn hit_points(&mut self, unit: UnitHandle, world: &World) -> i64 {
        unit_view(unit, world).map_or(0, |unit| unit.hit_points())
    }
    fn max_hit_points(&mut self, unit: UnitHandle, world: &World) -> i64 {
        unit_view(unit, world).and_then(|unit| unit.stats()).map_or(0, |stats| stats.max_hit_points())
    }
    fn has_resource(&mut self, unit: UnitHandle, world: &World) -> bool {
        unit_view(unit, world).is_some_and(|unit| unit.resource_type() as u32 != 0)
    }
    fn resource_amount(&mut self, unit: UnitHandle, world: &World) -> i64 {
        unit_view(unit, world).map_or(0, |unit| unit.resource_amount())
    }
    fn is_animal_on_map(&mut self, unit: UnitHandle, world: &World) -> bool {
        self.owner.is_some() && ee_sim::cp::herd_world::game::is_animal_on_map_in(world, unit.raw_u64(), false)
    }
    fn is_disabled(&mut self, unit: UnitHandle, world: &World) -> bool {
        complex_view(unit, world).is_some_and(|unit| unit.complex_fields().mIsDisabled)
    }
    fn is_protected(&mut self, unit: UnitHandle, world: &World) -> bool {
        complex_view(unit, world).is_some_and(|unit| {
            let fields = unit.complex_fields();
            fields.mIsDisabled && matches!(fields.mDisabledReason, 0x1a | 0x1c)
        })
    }
    fn is_built(&mut self, unit: UnitHandle, world: &World) -> bool {
        complex_view(unit, world).is_some_and(|unit| unit.is_built())
    }
    fn is_complex_built(&mut self, unit: UnitHandle, world: &World) -> bool {
        unit_view(unit, world).is_some_and(|unit| unit.is_built())
    }
    fn is_seen(&mut self, unit: UnitHandle, world: &World) -> bool {
        let player = records::current_player_in(world) as u64;
        self.owner.is_some_and(|owner| {
            ee_sim::combat::cg_query::is_seen_by_for(owner, Some(unit), PlayerHandle::from_u64(player), true, world)
        })
    }
    fn footprint_visible(&mut self, unit: UnitHandle, world: &World) -> bool {
        let player = WorldView::from_world(world).and_then(|world| world.current_player_handle()).unwrap_or(0);
        self.owner.is_some()
            && ee_sim::units::uu_ffi::footprint_visible_in(world, Some(unit), PlayerHandle::from_u64(player))
    }
    fn unit_tile(&mut self, unit: UnitHandle, world: &World) -> Option<TileKey> {
        TileKey::new(unit_view(unit, world)?.tile()?.handle() as usize)
    }
    fn location(&mut self, unit: UnitHandle, world: &World) -> [f32; 2] {
        let [x, y, _] = complex_view(unit, world).map_or([0.0; 3], |unit| unit.location());
        [x, y]
    }
    fn can_gather(&mut self, worker: UnitHandle, target: UnitHandle, world: &World) -> bool {
        self.owner.is_some()
            && records::with_unit_in(
                target.raw(),
                |unit| {
                    let units = (worker.raw_u64(), target.raw_u64());
                    let tile = (i64::from(unit.rts.mTileX), i64::from(unit.rts.mTileY));
                    ee_sim::units::eu_body::gather_class_in(world, units, tile, (false, false)).is_some()
                },
                world,
            )
    }
    fn can_heal(&mut self, healer: Option<UnitHandle>, patient: Option<UnitHandle>, world: &World) -> bool {
        use ee_sim::units::uu_fill::game::ee_units_lf_can_heal;
        let (healer, patient) = (UnitHandle::opt_u64(healer), UnitHandle::opt_u64(patient));
        self.owner.is_some_and(|owner| ee_units_lf_can_heal(owner, healer, patient, world) != 0)
    }
    fn only_drop_site(&mut self, farm: Option<UnitHandle>, world: &World) -> Option<u32> {
        match ee_sim::units::uu_ffi::farm_drop_sites_in(world, farm)[..] {
            [site] => Some(records::with_unit(site as usize, |unit| unit.rts.mUnitID, world)),
            _ => None,
        }
    }

    fn class(&mut self, unit: UnitHandle, world: &World) -> Option<UnitClassHandle> {
        class_view(unit, world).map(|class| class.handle())
    }
    fn unit_type(&mut self, unit: UnitHandle, world: &World) -> i64 {
        class_view(unit, world).map_or(0, |class| i64::from(class.unit_type() as i32))
    }
    fn category(&mut self, unit: UnitHandle, world: &World) -> i64 {
        class_view(unit, world).map_or(0, |class| i64::from(class.category() as u32))
    }
    fn family(&mut self, unit: UnitHandle, world: &World) -> i64 {
        class_view(unit, world).map_or(0, |class| i64::from(class.family() as u32))
    }
    fn animal_id(&mut self, unit: UnitHandle, world: &World) -> i32 {
        of_class(unit, world, |class| class.fields.mAnimalID)
    }
    fn has_air_traffic(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.mAirTrafficType != 0)
    }
    fn can_rally(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.mCanSetRallyPoint)
    }
    fn is_tower(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.mIsTower)
    }
    fn is_tree(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.mIsTree)
    }
    fn is_land_building(&mut self, unit: UnitHandle, world: &World) -> bool {
        class_view(unit, world)
            .is_some_and(|class| ee_sim::units::cls_dispatch::is_land_building(class.category() as usize))
    }
    fn is_drop_site(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_drop_site())
    }
    fn is_transport(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_transport())
    }
    fn is_air_base(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.is_air_base())
    }
    fn is_medic(&mut self, unit: UnitHandle, world: &World) -> bool {
        of_class(unit, world, |class| class.fields.mIsMedic)
    }
    fn is_targetable(&mut self, unit: UnitHandle, world: &World) -> bool {
        self.owner.is_some() && of_class(unit, world, ee_sim::units::uu_reads::targetable_class)
    }

    fn point_tile(&mut self, [x, y]: [f32; 2], water: bool, world: &World) -> PointedTile {
        let pick = crate::gamecpp::utilities::point_tile_xy(Ge2DPoint { x, y }, water, world);
        let tile = pick.tile.and_then(|tile| TileKey::new(tile.as_handle() as usize));
        PointedTile { hit: pick.hit, tile, at: pick.position }
    }
    fn tile_visible(&mut self, tile: TileKey, world: &World) -> bool {
        let Some(player) = current_player(world) else { return false };
        TileView::from_world_handle(world, tile.get() as u64)
            .is_some_and(|tile| tile.visibility(player.id() as usize) > 0 || player.sees_all())
    }
    fn tile_unit(&mut self, tile: TileKey, index: usize, world: &World) -> Option<UnitHandle> {
        handle(TileView::from_world_handle(world, tile.get() as u64)?.as_tile().units().get(index).copied()?)
    }
    fn remembered_count(&mut self, tile: TileKey, world: &World) -> usize {
        game_actions_host::remembered(tile, world).len()
    }
    fn remembered_by(&mut self, tile: TileKey, index: usize, world: &World) -> Option<PlayerHandle> {
        game_actions_host::remembered_by(tile, index, world)
    }
    fn remembered_unit(&mut self, tile: TileKey, index: usize, world: &World) -> Option<UnitHandle> {
        game_actions_host::remembered_unit(tile, index, world)
    }
    fn valid_tile(&mut self, [x, y]: [i32; 2], world: &World) -> bool {
        map::terrain_in(world).is_valid_tile(x as u32, y as u32)
    }
    fn mesh_z(&mut self, [x, y]: [f32; 2], world: &World) -> f32 {
        map::terrain_in(world).mesh_z(x, y)
    }
    fn tile_height(&mut self, [x, y]: [i32; 2], world: &World) -> Option<f32> {
        // a coordinate below 0 is off the map
        let tile = WorldView::from_world(world)?.map()?.tile((x as u32).into(), (y as u32).into())?;
        Some(tile.height())
    }
    fn closest_tile(&mut self, [x, y]: [f32; 2], world: &World) -> [i32; 2] {
        map::terrain_in(world).closest_tile_to_point(Ge3DPoint { x, y, z: 0.0 }).into()
    }
}

impl CalamityHost for CommandContext<'_> {
    fn can_produce(&mut self, technology: i32, world: &mut World) -> bool {
        let Some(player) = WorldView::from_world(world).and_then(|world| world.current_player_key()) else {
            return false;
        };
        let order = (technology, 0x20, 1);
        ee_sim::units::player_kind::can_produce(self.action_owner(), player, order, true, 3, None, world)
    }
    fn tile_size(&mut self, technology: i32, world: &World) -> Option<i64> {
        let class = with_technology(technology, world, |data| usize::try_from(data.fields.mUnitClass).ok())??;
        Some(ClassView::from_class(ee_sim::units::rec::ClassRef::at(class)?.resolve(world)?).tile_size())
    }
    fn technology_has_type(&mut self, technology: i32, unit_type: i64, world: &World) -> bool {
        with_technology(technology, world, |data| data.contains_class(unit_type as i32)).unwrap_or(false)
    }
    fn world_point(&mut self, screen: [f32; 2], world: &World) -> [f32; 3] {
        let at = crate::gamecpp::world::screen_to_world(&crate::gamecpp::rast::game_viewport(), screen);
        let Some(world) = WorldView::from_world(world) else { return [screen[0], screen[1], 0.0] };
        let at = world.rts().get().mTransformation.apply_point(Ge3DPoint { x: at[0], y: at[1], z: at[2] });
        [at.x, at.y, at.z]
    }
    fn default_target(&mut self, class: Option<NonZeroUsize>, world: &mut World) -> i32 {
        crate::gamecpp::calamity_objects::ee_gamecpp_calamity_class_default_target(
            self.action_owner(),
            &records::calamity_class(class.map_or(0, NonZeroUsize::get)),
            world,
        )
    }
    fn show_order(&mut self, [x, y]: [f32; 2], unit: Option<UnitHandle>, world: &mut World) {
        let owner = self.action_owner();
        let owned_session;
        let session = match self.queued_session {
            Some(session) => session,
            None => {
                owned_session = owner.shared();
                &owned_session
            }
        };
        let unit = UnitHandle::opt_raw(unit);
        crate::gamecpp::utilities::order_at_cursor(owner, session, &Ge2DPoint { x, y }, unit, world);
    }
    fn can_cast(&mut self, class: Option<NonZeroUsize>, cast: &CastAt, world: &World) -> i32 {
        use ee_sim::tech::calamity_cast_world::Cast;
        let checked = || {
            self.owner?;
            let caster = world.units().get_by_handle(cast.caster.raw_u64())?.as_handle();
            let class = class.map_or(0, NonZeroUsize::get) as u64;
            let check = Cast::prepare(world, [class, caster, UnitHandle::opt_u64(cast.target)])?;
            Some(check.check(&cast.point, cast.tile.map(|v| v as u32), cast.on_unit))
        };
        checked().unwrap_or(1)
    }
    fn active_group_size(&mut self, world: &World) -> usize {
        active_group(world).map_or(0, |group| group_obj::len(world, group))
    }
    fn active_group_unit(&mut self, index: usize, world: &World) -> Option<UnitHandle> {
        group_obj::unit_at(world, active_group(world)?, index)
    }
}

impl ViewHost for CommandContext<'_> {
    fn change_view(&mut self, command: ViewCommand, world: &mut World) {
        match command {
            ViewCommand::SetLocation([x, y, z]) => {
                self.action_camera(world).set_location(Ge3DPoint { x, y, z }, false, true, world);
            }
            ViewCommand::PreserveZoom => {
                let zoom = self.action_owner().camera.zoom();
                self.action_camera(world).set_zoom(zoom, world);
            }
            ViewCommand::MarkChanged => self.action_camera(world).set_changed(),
            ViewCommand::Follow(unit) => {
                for step in follow_steps(unit) {
                    match step {
                        FollowStep::SetZoom(zoom) => self.action_camera(world).set_zoom(zoom, world),
                        FollowStep::SetMode(mode) => self.action_camera(world).set_mode(mode, world),
                        FollowStep::Focus(unit) => {
                            let target = records::complex_of(unit.raw(), world);
                            self.action_camera(world).focus_unit(target, world);
                        }
                        FollowStep::MarkChanged => self.action_camera(world).set_changed(),
                        FollowStep::Update(dt) => {
                            crate::gamecpp::camera_host::update(self.action_owner(), self.action_session(), dt, world);
                        }
                    }
                }
            }
            ViewCommand::Scroll { dx, dy } => self.action_camera(world).scroll(dx, dy, world),
            ViewCommand::StopFollowing => self.action_owner().camera.set_following(false),
        }
    }
    fn camera_zoom(&mut self) -> f32 {
        self.action_owner().camera.zoom()
    }
    fn minimap_point(&mut self, action: &EeScreensGaFields, _: &World) -> [f32; 2] {
        let p = action.data.point;
        crate::hud::mini_map::apply(&minimap_matrix(self.action_owner()), [p.x, p.y])
    }
    fn has_map(&mut self, world: &World) -> bool {
        WorldView::from_world(world).is_some_and(|world| world.map().is_some())
    }
    fn side_planes(&mut self, world: &World) -> [Ge3DPlane; 4] {
        *map::terrain_in(world).planes()
    }
    fn next_event(&mut self, world: &mut World) -> Option<[i32; 2]> {
        let player = records::current_player_in(world) as u64;
        let next = ee_sim::units::player::with_player_mut_in(world, player, |player| {
            player.events.events.as_deref_mut().and_then(ee_sim::units::player_events::ee_units_events_next)
        });
        next.flatten().map(<[i32; 2]>::from)
    }
    fn container(&mut self, unit: UnitHandle, world: &World) -> Option<UnitHandle> {
        handle(unit_view(unit, world)?.container_handle())
    }
    fn position(&mut self, unit: UnitHandle, world: &World) -> [f32; 3] {
        unit_view(unit, world).map_or([0.0; 3], |unit| unit.location())
    }
    fn unit_tile_height(&mut self, unit: UnitHandle, world: &World) -> f32 {
        unit_view(unit, world).and_then(|unit| unit.tile()).map_or(0.0, |tile| tile.height())
    }

    fn mouse_frozen(&mut self) -> bool {
        crate::rts::mouse::with(|m| m.frozen()).unwrap_or(false)
    }
    fn scroll_speed(&mut self) -> f32 {
        global_objects::with_settings(|settings| settings.mSideScrollSpeed)
    }
    fn scroll_edges(&mut self, action: &EeScreensGaFields) -> GeRectangle {
        action.data.edges
    }
    fn scroll_timer_running(&mut self, action: &EeScreensGaFields) -> bool {
        action.data.poll.is_running()
    }
    fn scroll_timer_poll(&mut self, action: &mut EeScreensGaFields) -> u32 {
        action.data.poll.poll()
    }
    fn scroll_timer_start(&mut self, action: &mut EeScreensGaFields) {
        action.data.poll.start();
    }
    fn scroll_timer_stop(&mut self, action: &mut EeScreensGaFields) {
        action.data.poll.stop();
    }
}

/// A chat log line: the string with the name in its `%s`.
fn chat_line(string: u32, name: &[u8]) {
    let format = resource_string(string.into()).unwrap_or_default();
    add_chat_text(&game_actions_host::format_name(format, name));
}

/// The search for games stopped, then the client connected to `address`. (No live client: not connected.)
fn connect_to(address: &[u8]) -> bool {
    let session = net::global();
    // (the search's status is not reported)
    if let Some(server) = session.server {
        server.search_for_game(false).ok();
    } else if let Some(client) = &session.client {
        client.search_for_game(false).ok();
    }
    let address = address.split(|&b| b == 0).next().unwrap_or_default();
    session.client.is_some_and(|client| client.connect_text(address, b"EEService", b"").is_ok())
}

fn delete_session() {
    crate::gamecpp::comm_delete(false);
    session_objs::clear_communications();
}

fn start_server_threads() {
    if let Some(server) = net::global().server {
        server.start_threads().ok();
    }
}

fn pause_server_game(paused: bool) {
    if let Some(server) = net::global().server {
        net::pause_game(server, paused);
    }
    crate::ui_runtime::ui_objects::UiSignal::PauseInformation(paused).post();
}

/// This client becoming the host of its game.
struct Promoted<'a> {
    owner: &'static crate::sim_world::WorldCell,
    world: &'a mut World,
}

impl game_actions_host::Promotion for Promoted<'_> {
    fn chat_line(&mut self, string: u32, name: &[u8]) {
        chat_line(string, name);
    }
    fn client_state(&mut self) -> ClientState {
        let physics = WorldView::from_world(self.world).and_then(|world| world.physics());
        ClientState {
            turns: net::global().get(EeNetCommsField::CtsProcessed),
            tick: physics.map_or(0, |physics| physics.mCurrentTick),
            selection: session_objs::with_current_client(|client| client.mFastSelectionID),
        }
    }
    fn close_session(&mut self) {
        delete_session();
    }
    fn start_migrated_server(&mut self, state: ClientState) {
        let adapter = global_objects::with_settings(|settings| settings.mNetworkAdapter as u32);
        let network = Some(ee_net::net::ffi_server::NetworkGame { announce: false, adapter });
        session_objs::server_new(b"Migrated Server", network, state.turns, state.tick, self.owner);
        start_server_threads();
        self.owner.physics().clear_server_messages();
        net::global().set(EeNetCommsField::IsMultiplayerSession, 1);
        if let Some(server) = net::global().server {
            let player = self.world.world_record.mCurrentPlayer as u8;
            server.set_send_to_slot_for_player(player, NESlot::kSlotServer as u8).ok();
        }
        if let Some(player) = current_player(self.world).map(|player| player.handle()) {
            records::with_player_mut(player as usize, |p| p.rts.mSlot = NESlot::kSlotServer as u8, self.world);
        }
        session_objs::with_current_server(|server| {
            server.mFastSelectionID = state.selection;
            server.mIsMigrating = true;
        });
    }
}

impl SessionHost for CommandContext<'_> {
    fn leave_screen(&mut self, world: &mut World) {
        if !crate::iced_ui::nav_pop(world) {
            crate::ui_runtime::world_stack::pop(world);
        }
    }
    fn show_string(&mut self, id: u32, restart_client: bool) {
        use crate::menu::dialog::request::{Answer, Request};
        use crate::menu::dialog::Display;
        let text = resource_string(id.into()).unwrap_or_default().to_vec();
        let close = restart_client.then(|| Answer::RestartClient(self.owner.expect("restart session")));
        crate::menu::dialog_inputs_ffi::show(Display::Message { show_ok: true }, Request::new(text, [close, None]));
    }
    fn is_server(&mut self) -> bool {
        net::global().is_server()
    }
    fn boot_player(&mut self, slot: u8, booted: bool, exiting: bool) {
        session_objs::boot(session_objs::current().expect("a current session"), slot.into(), booted, exiting);
    }
    fn turns_processed(&mut self) -> bool {
        net::global().get(EeNetCommsField::CtsProcessed) > 0
    }
    fn user_paused(&mut self, world: &World) -> bool {
        WorldView::from_world(world).is_some_and(|world| world.user_paused())
    }
    fn set_user_paused(&mut self, paused: bool, world: &mut World) {
        pause_server_game(paused);
        world.world_record.mUserPaused = paused;
    }

    fn valid_name(&mut self, _: SessionName, text: &[u8]) -> bool {
        crate::menu::single_player_ffi::ee_screens_valid_name(text)
    }
    fn has_session(&mut self) -> bool {
        net::present()
    }
    fn close_session(&mut self) {
        delete_session();
    }
    fn start_client(&mut self) {
        crate::gamecpp::entry_new_client(self.action_owner());
        if let Some(client) = net::global().client {
            client.start_threads().ok();
        }
    }
    fn start_server(&mut self, name: &[u8], publish: bool) {
        let adapter = global_objects::with_settings(|settings| settings.mNetworkAdapter as u32);
        let network = Some(ee_net::net::ffi_server::NetworkGame { announce: publish, adapter });
        session_objs::server_new(name, network, 0, 0, self.action_owner());
        start_server_threads();
    }
    fn is_published(&mut self) -> bool {
        use ee_net::net::ffi_server::EeNetSvGet;
        let published = net::global().server.and_then(|server| server.get(EeNetSvGet::GameWasPublished));
        published.is_some_and(|published| published != 0)
    }
    fn remember_host(&mut self, player: &[u8], game: &[u8]) {
        global_objects::set_network_name(NetworkName::Player, player);
        global_objects::set_network_name(NetworkName::Host, game);
    }
    fn remember_player(&mut self, name: &[u8], as_sierra_id: bool) {
        global_objects::set_network_name(if as_sierra_id { NetworkName::Sierra } else { NetworkName::Player }, name);
    }
    fn reset_options(&mut self, world: &mut World) {
        crate::gamecpp::entry_options_write_lock(true, &world.shared);
        let options = records::lobby_options_ptr(&world.shared);
        let last = global_objects::prefs() + global_objects::SET_OPTIONS;
        crate::gamecpp::options::assign(self.action_owner(), options, last, world);
        records::edit_lobby_options(&world.shared, |options| {
            options.mIsMultiplayer = true;
            options.mCheatCodes = false;
        });
        crate::gamecpp::entry_options_write_lock(false, &world.shared);
    }
    fn connect(&mut self, address: &[u8]) -> bool {
        connect_to(address)
    }
    fn request_connection(&mut self, player: &[u8], start: bool) {
        // (no machine is known to be behind a firewall: only EE1's lobby could tell)
        let request = crate::gamecpp::server_direct::connection_request(false, player);
        if let Some(client) = net::global().client.filter(|_| start) {
            client.send_start_connect_message(request).ok();
        }
        net::global().local_input(request, NESlot::kSlotNone as u8).ok();
    }
    fn detected_count(&mut self) -> u32 {
        // no live client has detected nothing
        net::global().client.and_then(|client| client.detected_game_count()).unwrap_or(0)
    }
    fn detected_game(&mut self, index: u32) -> Option<DetectedGame> {
        let game = net::global().client?.detected_game(index).ok()?;
        Some(DetectedGame { name: game.name, service: game.host, address: game.address })
    }
    fn connect_detected(&mut self, game: &DetectedGame) -> bool {
        net::global().client.is_some_and(|client| client.connect_text(&game.name, &game.service, &game.address).is_ok())
    }

    fn begin_migration(&mut self) {
        session_objs::with_current_client(|client| client.mIsMigrating = true);
    }
    fn has_left_game(&mut self) -> bool {
        session_objs::with_current_client(|client| client.mHasLeftGame)
    }
    fn player_count(&mut self, world: &World) -> usize {
        WorldView::from_world(world).map_or(0, |world| world.num_players() as usize)
    }
    fn migration_player(&mut self, index: usize, world: &World) -> MigrationPlayer {
        let player = WorldView::from_world(world).and_then(|world| world.player(index));
        game_actions_host::migration_player(player, current_player(world).map(|player| player.handle()))
    }
    fn loading_saved_game(&mut self, world: &World) -> bool {
        WorldView::from_world(world).is_some_and(|world| world.loading_saved_game())
    }
    fn clear_selections(&mut self, world: &mut World) {
        use ee_sim::units::group_host::GameGroups;
        let owner = self.action_owner();
        for index in 0..self.player_count(world) {
            let group = WorldView::from_world(world)
                .and_then(|world| world.player(index))
                .and_then(|player| player.player().objects.mActiveGroup);
            if let Some(group) = group {
                group_obj::clear(&mut GameGroups::for_owner(owner), group, world);
            }
        }
        if let (Some(selected), Some(active)) = (selected_group(world), active_group(world)) {
            group_obj::copy_selection(&mut GameGroups::for_owner(owner), selected, active, world);
        }
        session_objs::ee_gamecpp_client_reset_fast();
    }
    fn set_player_slot(&mut self, index: usize, slot: NESlot, world: &mut World) {
        let player = WorldView::from_world(world).and_then(|world| world.player(index)).map(|player| player.handle());
        if let Some(player) = player {
            records::with_player_mut(player as usize, |player| player.rts.mSlot = slot as u8, world);
        }
    }
    fn player_name(&mut self, index: usize, world: &World) -> Vec<u8> {
        Text::Name.read(player_in_slot(index, world) as u64, world)
    }
    fn new_host(&mut self, index: usize, world: &World) -> NewHost {
        let player = player_in_slot(index, world) as u64;
        NewHost { address: Text::Human.read(player, world), name: Text::Name.read(player, world) }
    }
    fn become_host(&mut self, old_host: &[u8], world: &mut World) {
        game_actions_host::promote(&mut Promoted { owner: self.action_owner(), world }, old_host);
    }
    fn wait_for_players(&mut self, players: u32, world: &World) {
        if players == 0 {
            session_objs::reconnect_wait_timed_out(session_objs::current().expect("a current session"), world);
        } else if let Some(server) = net::global().server {
            server.start_waiting_for_reconnects(players).ok();
        }
    }
    fn reconnect(&mut self, old_host: &[u8], host: &NewHost) -> bool {
        ee_base::plat_core::time::sleep(7000);
        chat_line(IDS_HOST_IS_GONE, old_host);
        chat_line(IDS_ATTEMPTING_TO_CONNECT_TO_NEW_HOST, &host.name);
        connect_to(&host.address)
    }
    fn request_reconnection(&mut self, world: &World) {
        let session = net::global();
        session.set(EeNetCommsField::LastTickReceived, -2i32 as u32);
        if let Some(client) = &session.client {
            client.set_my_send_to_slot(NESlot::kSlotNone as u8).ok();
        }
        let turns = i64::from(session.get(EeNetCommsField::CtsProcessed));
        let player = i64::from(world.world_record.mCurrentPlayer);
        let kind = ee_net::msgid::NEMessageID::kNetMessageClientReconnectionRequest as u8;
        let request = crate::lle::netrecord::new_filled(kind, &[turns, player], &[]);
        session.local_input(request, NESlot::kSlotNone as u8).ok();
    }
    fn clear_lag(&mut self, world: &mut World) {
        world.world_record.mLagStatus = 0;
    }
}

/// `file` in the scenario editor's folder.
fn scenario_file(file: &[u8]) -> FileHandle {
    let spec = crate::gamecpp::file_spec_new();
    crate::gamecpp::set_volume_startup(spec);
    crate::ui_host::fs_direct::set_directory_startup(spec, b"data\\Scenarios\\");
    if !spec.is_null() {
        spec.with(|spec| spec.spec_mut().file.assign_bytes(file));
    }
    spec
}

/// An editor tab's handle, while the editor is open.
fn editor_tab(tab: i64) -> usize {
    editor_form_ffi::active_handle(editor_form::EE_SCREENS_SEFM_GROUP + tab as u32)
}

/// How many epochs player `index` starts with.
fn starting_epochs(index: u32, world: &World) -> u32 {
    use crate::tech_tree::objects::{player_tree, with_tree};
    let tree = player_tree(player_in_slot(index as usize, world), world);
    with_tree(tree, |tree| tree.mStartEpoch as u32, world)
}

impl EditorHost for CommandContext<'_> {
    fn game_paused(&mut self) -> bool {
        net::global().get(EeNetCommsField::IsGamePaused) != 0
    }
    fn pause_server(&mut self, paused: bool) {
        pause_server_game(paused);
    }
    fn update_manufacturing(&mut self) {
        msg_direct::ui_update_jit();
    }
    fn mute(&mut self) -> Volumes {
        game_actions_host::mute(persist_save::volume, |music, volume| {
            persist_save::set_volume(music, volume);
        })
    }
    fn unmute(&mut self, volumes: Volumes) {
        persist_save::set_volume(false, volumes.master);
        persist_save::set_volume(true, volumes.music);
        self.action_owner().physics().worker().rts.clear_ticks_owed();
    }

    fn save_game(&mut self, save: GameSave<'_>, world: &mut World) -> bool {
        let time = current_time() as u32;
        persist_save::save_game(self.action_owner(), save.file, time, save.description, world) == 0
    }
    fn close_form(&mut self) {
        msg_direct::ui_close_form();
    }
    fn show_save_error(&mut self) {
        msg_direct::ui_show_load_save_error();
    }
    fn quick_load(&mut self, file: &[u8], world: &mut ReleasedWorld<'_>) {
        let spec = scenario_file(file);
        let failed = persist_save::reload_file(spec, world, self.action_owner()) != 0;
        crate::gamecpp::gfx_resume_pause(true);
        if failed {
            msg_direct::ui_show_load_save_error();
        }
        crate::gamecpp::file_spec_delete(spec);
    }
    fn quick_save(&mut self, file: &[u8], world: &mut World) -> Option<FileHandle> {
        let saved = crate::gamecpp::persistent::MemFile::new(0x400, 1000).into_handle();
        persist_save::write_save(self.action_owner(), file, current_time() as u32, saved, world);
        (!saved.is_null()).then_some(saved)
    }
    fn write_quick_save(&mut self, saved: FileHandle, file: &[u8]) {
        let spec = scenario_file(file);
        game_actions_host::write_memory_file(saved, spec);
        crate::gamecpp::file_spec_delete(spec);
    }
    fn delete_file(&mut self, file: FileHandle) {
        file.free();
    }

    fn held_unit(&mut self, id: u32, world: &World) -> Option<UnitHandle> {
        // an action that holds a unit keeps its session
        self.owner?;
        UnitHandle::from_raw(ee_sim::units::ffi::UnitLookup::Live.resolve_in(world, id))
    }
    fn unit_hold_id(&mut self, unit: UnitHandle, world: &World) -> u32 {
        crate::rts::units::unit_handle_id(&world.units().get_by_handle(unit.raw_u64()).expect("live unit").rts)
    }
    fn improvement_level(&mut self, unit: UnitHandle, improvement: i32, world: &World) -> i32 {
        let level = || {
            let unit = world.units().get_by_handle(unit.raw_u64())?;
            let stats = ee_sim::ids::StatsHandle::opt_u64(unit.unit.mStats);
            world.upgrade(stats)?.levels().get(usize::try_from(improvement).ok()?).copied()
        };
        level().unwrap_or(0)
    }
    fn improve(&mut self, unit: UnitHandle, improvement: i32, lower: bool, world: &mut World) {
        use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
        let (player, unit_type) = records::owner_and_type(unit.raw(), world).expect("live unit class");
        if let Some(refs) = ee_sim::units::player::refs_of(self.action_owner(), PlayerHandle::from_u64(player as u64)) {
            refs.apply_improvement(unit_type as i32, improvement, lower, world);
        }
        let tab = editor_tab(editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS as i64);
        send_unit_event(tab, UnitEvent::ShowUnit(unit.raw()), world);
    }
    fn button_sound(&mut self, sound: EESoundID) {
        let sample = crate::preload_media::sound_sample_id(crate::preload_media::sound_get(sound as u32));
        if let (Some(manager), Some(sample)) = (ee_audio::sound::managerobj::current(), sample) {
            manager.play(sample, 1.0, 0.0, 1.0, false);
        }
    }

    fn apply_civilization(&mut self, player: u32, world: &mut World) {
        let record = player_in_slot(player as usize, world);
        crate::civilization::civ_whole_ffi::apply_player_civilization(self.action_owner(), record, world);
        let count = starting_epochs(player, world);
        editor_selt_direct::post_editor(LoadJob::LoadEpochs { player, count }, world);
    }
    fn reload_technologies(&mut self, player: u32, world: &mut World) {
        editor_selt_direct::post_editor(LoadJob::ReloadTech { player, full: false }, world);
    }
    fn unload_epochs(&mut self, player: u32, world: &mut World) {
        let count = starting_epochs(player, world);
        editor_selt_direct::post_editor(LoadJob::UnloadEpochs { player, count }, world);
    }

    fn editor_click(&mut self, message: MessageRef, world: &mut World) {
        Selection(self.action_owner()).click(message.get(), world);
    }
    fn editor_lasso(&mut self, message: MessageRef, world: &mut World) {
        Selection(self.action_owner()).lasso(message.get(), world);
    }
    fn deselect_at_mouse(&mut self, rotating: bool, world: &mut World) -> Option<MessageRef> {
        MessageRef::new(Selection(self.action_owner()).click_message(rotating, world))
    }
    fn deselect_in(&mut self, rectangle: GeRectangle, action: usize, world: &mut World) {
        Selection(self.action_owner()).deselect_in(rectangle, action, world);
    }
    fn update_object_selection(&mut self, world: &mut World) {
        let tab = editor_tab(editor_ids::EE_SCREENS_SE_EDITOR_TAB_TRIGGERS as i64);
        if let Some(tab) = crate::editor::editor_groups_ffi::trigger_tab(tab) {
            tab.update_object_selection(world);
        }
    }
    fn set_load_text(&mut self, text: &[u8]) {
        editor_form_ffi::set_load_text(text);
    }
    fn resume_tab(&mut self, world: &mut World) {
        editor_form_ffi::run_form_command(editor_form::FormCommand::ResumeGroup, world);
    }
    fn run_paint(&mut self, paint: &PaintRef, world: &mut World) {
        paint.run(self.action_owner(), &self.action_owner().camera, world);
    }
    fn paint_area(&mut self, paint: &PaintRef, area: [i32; 4], world: &mut World) -> bool {
        paint.queue_area(area, world)
    }
    fn free_paint(&mut self, paint: &PaintRef) {
        paint.clear();
    }
    fn run_whole(&mut self, action: &SewActionRef, world: &mut World) {
        action.run(self.action_owner(), world);
    }
    fn free_whole(&mut self, action: &SewActionRef, world: &mut World) {
        action.free(world);
    }
    fn undo(&mut self, world: &mut World) {
        crate::commands::runtime::undo(world);
    }
    fn redo(&mut self, world: &mut World) {
        crate::commands::runtime::redo(self.action_owner(), self.action_session(), world);
    }
}

fn dispatch_queued(
    owner: &'static crate::sim_world::WorldCell,
    scope: crate::sim_world::WorldScope,
    session: &SharedWorld,
    run: impl FnOnce(&mut CommandContext<'_>),
) {
    {
        let mut h = CommandContext::new(&scope);
        h.owner = Some(owner);
        h.queued_session = Some(session);
        run(&mut h);
    }
}

/// The minimap matrix belongs to the current world. Sample it when processing the queue.
pub(crate) fn run_minimap(
    owner: &'static crate::sim_world::WorldCell,
    action: crate::commands::queue::MinimapAction,
    session: &SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let matrix = minimap_matrix(owner);
    dispatch_queued(owner, crate::sim_world::WorldScope::outputs(sim_world), session, |h| {
        Ga::hud_minimap(h, action, matrix, sim_world)
    });
}

/// The destructor's releases.
pub fn free(r: &mut EeScreensGaFields, sim_world: &mut ee_sim::World) {
    dispatch(r.data.upgrade_owner.as_ref().map(|o| o.0), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).free(sim_world)
    })
}

/// `Virtual4`.
pub fn run(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    session: &SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    dispatch_queued(owner, crate::sim_world::WorldScope::outputs(sim_world), session, |h| Ga::new(r, h).run(sim_world))
}

/// The part of an action that waits for another thread: it runs before the action, with the World let go.
pub(crate) enum Preparation {
    /// Before a new host is chosen the ticks still owed are played, and each takes the World.
    OwedTicks,
    QuickLoad(QuickLoad),
    /// The renderer pauses after its frame, for which it copies the UI.
    PauseGraphics,
}

impl Preparation {
    pub(crate) fn of(r: &EeScreensGaFields) -> Option<Self> {
        let new_map = || r.mAction.as_ref().is_some_and(SewActionRef::makes_a_map);
        match r.mKind {
            ActionKind::Migration => Some(Self::OwedTicks),
            ActionKind::EditorWhole if new_map() => Some(Self::PauseGraphics),
            _ => QuickLoad::of(r).map(Self::QuickLoad),
        }
    }

    pub(crate) fn run(&self, owner: &'static crate::sim_world::WorldCell, world: &mut ReleasedWorld<'_>) {
        match self {
            Self::OwedTicks => owner.physics().run_owed_ticks(world),
            Self::QuickLoad(load) => load.run(&mut CommandContext { owner: Some(owner), queued_session: None }, world),
            Self::PauseGraphics => crate::gamecpp::startup::pause_graphics(),
        }
    }
}

/// The mouse click's `Execute`.
#[allow(clippy::too_many_arguments)]
pub fn click_execute(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    x: f32,
    y: f32,
    mv: bool,
    modifiers: u32,
    rotating: bool,
    facing: f32,
    force: bool,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).click_execute(Click { at: [x, y], moves: mv, modifiers, rotating, facing, force }, sim_world)
    })
}

/// The mouse click's `SelectAtMouse`.
pub fn select_at_mouse(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    modifiers: u32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).select_at_mouse(modifiers, sim_world)
    })
}

/// Select units in a rectangle. The selection message copies the bounds during this call.
pub fn select_units(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    rect: &ee_base::math::types::GeRectangle,
    flags: i32,
    unit_type: Option<u32>,
    patrol_group: i32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).lasso_select(*rect, flags, unit_type, patrol_group, sim_world)
    })
}

/// The build's `BuildGate`.
pub fn build_gate(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    x: f32,
    y: f32,
    side: i32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).build_gate(x, y, side, sim_world)
    })
}

/// The build's `BuildWall`.
pub fn build_wall(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).build_wall(x0, y0, x1, y1, sim_world)
    })
}

/// The camera's `SetLocation`.
pub fn set_location(r: &mut EeScreensGaFields, x: i32, y: i32, sim_world: &mut ee_sim::World) {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| Ga::new(r, h).set_location(x, y, sim_world))
}

/// Resolve the selection by id at dispatch. An expired unit is a no-op.
pub(crate) fn set_camera_unit(r: &mut EeScreensGaFields, id: u32, sim_world: &mut ee_sim::World) {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| {
        let unit = ee_sim::units::ffi::UnitLookup::Live.resolve_in(sim_world, id);
        if let Some(unit) = UnitHandle::from_raw(unit) {
            Ga::new(r, h).set_unit(unit, sim_world);
        }
    })
}

/// The edge scroll's `Update`.
pub fn scroll_update(r: &mut EeScreensGaFields, x: f32, y: f32, sim_world: &mut ee_sim::World) -> bool {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| Ga::new(r, h).scroll_update([x, y]))
}

/// Apply the editor selection tool to the borrowed rectangle.
pub fn select_in_rectangle(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    rect: &ee_base::math::types::GeRectangle,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).select_in_rectangle(*rect, sim_world)
    })
}

/// The editor paint's `SetArea` (left, top, right, bottom, in tiles): whether it queued the area.
pub fn paint_set_area(
    r: &mut EeScreensGaFields,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    sim_world: &mut ee_sim::World,
) -> bool {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).paint_set_area([left, top, right, bottom], sim_world)
    })
}

/// The improvement's constructor: the improvement, raise (else lower) and in-game (else the scenario editor's)
/// flags set, the unit referenced and held, the action posted.
pub(crate) fn upgrade_begin(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    unit: UnitHandle,
    improvement: i32,
    raise: bool,
    in_game: bool,
    sim_world: &mut ee_sim::World,
) {
    r.data.upgrade_owner = Some(crate::gamecpp::game_actions_cpp_host::UpgradeOwner(owner));
    r.mImprovement = improvement;
    r.mRaise = raise;
    r.mIsInGame = in_game;
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).upgrade_begin(unit, sim_world)
    })
}
