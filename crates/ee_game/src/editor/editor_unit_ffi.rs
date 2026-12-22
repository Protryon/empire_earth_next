//! Connect the Units tab to placement actions, the world picker and the editor model.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_more_direct::{unit_gate, unit_wall};
use crate::editor::editor_unit::build::{self, BuildTool, PlaceChoice, Placing};
use crate::editor::editor_unit::*;
use crate::editor::editor_whole::{SewActionRef, SewGate, SewKind, SewWall};
use crate::editor::editor_world::{class_at, class_filters, traced, traced_at};
use crate::gamecpp::ghost_preview::PlacementOwner;
use crate::gamecpp::records::{player_at, try_with_unit_class_in, try_with_unit_in, unit_class_in, unit_player_in};
use crate::ui_host::game_cpp::{Cpp as _, Ffi};
use ee_base::math::types::Ge2DPoint;
use ee_sim::ids::{PlayerId, SavedUnitId};
use ee_sim::units::ucb_gate::{self, game::OwnedGate};
use ee_sim::world::UnitClass;

pub(crate) fn rotate(form: usize, input: RotationInput, sim_world: &mut ee_sim::World) {
    if let Some((angle, owner, session)) = crate::editor::editor_form_ffi::rotate_units(form, input) {
        // Turning the selection may reenter the editor. Release both model locks first.
        crate::menu::shell_calls::rotate(&mut crate::ui_host::game_cpp::Ffi, angle, owner, &session, sim_world);
    }
}

fn rotation_keys(form: usize, sim_world: &mut ee_sim::World) {
    for (key, direction) in [(0, -1), (1, 1)] {
        Ffi.sh_key_load(key);
        if Ffi.sh_key_just_pressed() {
            rotate(form, RotationInput::Press(direction), sim_world);
        } else if Ffi.sh_key_just_unpressed() {
            rotate(form, RotationInput::Release(direction), sim_world);
        }
    }
}

/// The Units page holds keys, never untyped pointers. A placement keeps
/// the actual queue owner alive until its last in-flight callback returns.
/// A click or lasso gets fresh fields per gesture, so a later input cannot
/// change a selection still waiting in the action queue.
pub(super) enum UnitAction {
    Selection(crate::commands::game_actions::ActionKind),
    Placement { _owner: crate::gamecpp::game_actions_cpp_host::GameAction, payload: SewActionRef },
}

static ACTIONS: std::sync::Mutex<std::collections::BTreeMap<usize, Arc<UnitAction>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

impl UnitAction {
    fn register(self) -> usize {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let key = NEXT.fetch_add(1, Ordering::Relaxed);
        let old = ACTIONS.lock().unwrap().insert(key, Arc::new(self));
        assert!(old.is_none());
        key
    }

    fn placement(kind: SewKind, sim_world: &mut ee_sim::World) -> usize {
        let (action, payload) = crate::gamecpp::editor_actions_host::sea_new_with_payload(kind, sim_world);
        Self::Placement { _owner: action, payload }.register()
    }

    fn lookup(key: usize) -> Option<Arc<Self>> {
        ACTIONS.lock().unwrap().get(&key).cloned()
    }

    fn selection(key: usize) -> Option<crate::gamecpp::game_actions_cpp_host::GameAction> {
        match Self::lookup(key)?.as_ref() {
            Self::Selection(kind) => Some(crate::gamecpp::game_actions_cpp_host::GameAction::new(*kind)),
            _ => None,
        }
    }
}

struct Host<'a> {
    session: &'a ee_sim::world::game_hooks::SharedWorld,
    owner: &'static crate::sim_world::WorldCell,
    /// The shell whose build tools the tab drives, and the form of its class list.
    shell: usize,
    form: usize,
}

/// The tech tree id of no technology (`kTechNone`).
const TECH_NONE: i32 = 100000;
/// A tech tree node's kind of a wall.
const NODE_KIND_WALL: i32 = 6;

/// A line of the class list for a player.
struct Choice<'w> {
    /// -1 for a slot without a player.
    player_id: i32,
    class: Option<&'w UnitClass>,
    /// The node of the class's technology in the player's tree.
    node: Option<ee_sim::ids::TechNodeId>,
}

impl Host<'_> {
    fn unit_type(&self, line: usize) -> i32 {
        crate::editor::editor_form_ffi::unit_classes(self.form).ids.get(line).copied().unwrap_or(-1)
    }

    fn choice<'w>(&self, player: i32, line: usize, world: &'w ee_sim::World) -> Choice<'w> {
        use crate::tech_tree::objects::{get, player_tree};
        let player = player_at(&world.shared, player as u32 as usize) as usize;
        let class = class_at(world, self.unit_type(line));
        let technology = class.map_or(TECH_NONE, |c| c.fields.mTechnology);
        Choice {
            player_id: if player == 0 { -1 } else { crate::gamecpp::player_id(player, world) as i32 },
            class,
            node: get(player_tree(player, world), technology, world),
        }
    }

    fn placement(&self) -> PlacementOwner {
        PlacementOwner::new(self.owner, self.session)
    }

    /// The tile under the mouse.
    fn mouse_tile(&self, world: &ee_sim::World) -> [i32; 2] {
        let mouse = crate::gamecpp::msg_direct::mouse_position();
        let at = crate::gamecpp::utilities::point_unit_or_tile(mouse, true, world).position;
        [at.x as i32, at.y as i32]
    }

    fn preview_wall(&mut self, sim_world: &mut ee_sim::World) {
        let mouse = self.mouse_tile(sim_world);
        let wall = unit_wall(self.shell).snapshot();
        let start = match wall.state {
            0 => None,
            1 => Some(Ge2DPoint { x: wall.start.x, y: wall.start.y }),
            _ => return,
        };
        let tiles = build::wall_tiles(start, mouse);
        self.lock_ghosts(true);
        crate::ui_host::ui15a_direct::preview_wall_rust(
            self.owner,
            self.session,
            &tiles,
            wall.technology,
            wall.player,
            sim_world,
        );
        self.lock_ghosts(false);
    }

    /// The gate tool's ghost on the wall under the mouse, else no ghost.
    fn preview_gate(&mut self, sim_world: &mut ee_sim::World) {
        let tile = self.mouse_tile(sim_world);
        let found = ucb_gate::find_gate_wall(&mut OwnedGate(self.owner), tile, sim_world).filter(|d| *d >= 0);
        let Some(found) = found else {
            self.lock_ghosts(true);
            self.clear_ghosts(sim_world);
            self.lock_ghosts(false);
            return;
        };
        let gate = unit_gate(self.shell).snapshot();
        let player = player_at(&sim_world.shared, gate.player as u32 as usize);
        ee_sim::units::ghost_make::create_gate(
            &mut crate::gamecpp::ghost_preview::footprint(self.owner, &self.session.ghost_units),
            0.0,
            gate.unit_class as u64,
            player as u64,
            sim_world,
        );
        // The preview can turn the gate from the direction of the wall it was found on.
        let mut direction = found as i32;
        let mouse = crate::gamecpp::msg_direct::mouse_position();
        crate::gamecpp::ghost_preview::preview_gate_at(self.owner, self.session, mouse, &mut direction, sim_world);
        unit_gate(self.shell).set(|tool| tool.direction = direction);
    }
}

/// The payload of a placement action. The registry's lock is let go before a gesture runs on it.
fn payload<R: Default>(action: usize, run: impl FnOnce(&SewActionRef) -> R) -> R {
    match UnitAction::lookup(action).as_deref() {
        Some(UnitAction::Placement { payload, .. }) => run(payload),
        _ => R::default(),
    }
}

impl UnitHost for Host<'_> {
    fn make_action(&mut self, tool: UnitTool, sim_world: &mut ee_sim::World) -> usize {
        use crate::commands::game_actions::ActionKind;
        let kind = match tool {
            UnitTool::Click => return UnitAction::Selection(ActionKind::EditorClick).register(),
            UnitTool::Lasso => return UnitAction::Selection(ActionKind::EditorLasso).register(),
            UnitTool::PlaceUnit => SewKind::PlaceUnit(Default::default()),
            UnitTool::PlaceGate => SewKind::PlaceGate { gates: Vec::new() },
            UnitTool::PlaceWall => SewKind::PlaceWall { walls: Vec::new() },
            UnitTool::Move => SewKind::MoveUnit(Default::default()),
            UnitTool::Rotate => SewKind::Rotate { yaw: 0. },
        };
        UnitAction::placement(kind, sim_world)
    }

    fn release_action(&mut self, action: usize) {
        let removed = ACTIONS.lock().unwrap().remove(&action);
        drop(removed);
    }

    fn place_wall(&mut self, action: usize, player: i32, sim_world: &mut ee_sim::World) {
        let tool = unit_wall(self.shell).snapshot();
        let wall = SewWall {
            start: (tool.start.x, tool.start.y),
            end: (tool.end.x, tool.end.y),
            player,
            technology: tool.technology,
        };
        payload(action, |payload| payload.place_wall(wall, sim_world));
    }

    fn place_gate(&mut self, action: usize, player: i32, sim_world: &mut ee_sim::World) {
        let tool = unit_gate(self.shell).snapshot();
        let gate =
            SewGate { x: tool.tile_x, y: tool.tile_y, player, technology: tool.technology, direction: tool.direction };
        payload(action, |payload| payload.place_gate(gate, self.placement(), sim_world));
    }

    fn place_unit(&mut self, action: usize, player: i32, sim_world: &mut ee_sim::World) {
        let player = PlayerId::from_index(player as usize).expect("a player slot");
        payload(action, |payload| payload.place_unit(player, self.placement(), sim_world));
    }

    fn is_moving(&mut self, action: usize) -> bool {
        payload(action, SewActionRef::moving)
    }

    fn pick_up(&mut self, action: usize, unit: i32, sim_world: &mut ee_sim::World) {
        payload(action, |payload| payload.pick_up(SavedUnitId::new(unit as u32), self.placement(), sim_world));
    }

    fn put_down(&mut self, action: usize, sim_world: &mut ee_sim::World) {
        payload(action, |payload| payload.put_down(self.placement(), sim_world));
    }

    fn cancel_move(&mut self, action: usize, sim_world: &mut ee_sim::World) {
        payload(action, |payload| payload.cancel(sim_world));
    }

    fn place_choice(&mut self, player: i32, line: usize, sim_world: &ee_sim::World) -> PlaceChoice {
        traced(sim_world, EE_SCREENS_SEUN_OP_PLACE_INFO, [player, line as i32, 0, 0], |world| {
            let choice = self.choice(player, line, world);
            let wall =
                choice.node.is_some_and(|n| crate::tech_tree::objects::nd(n, world).mKind as i32 == NODE_KIND_WALL);
            build::place_choice(choice.player_id, choice.class, wall)
        })
    }

    fn start_build(&mut self, tool: BuildTool, player: i32, line: usize, sim_world: &mut ee_sim::World) {
        let gate = i32::from(tool == BuildTool::Gate);
        traced(sim_world, EE_SCREENS_SEUN_OP_START_BUILD, [player, line as i32, gate, 0], |world| {
            use crate::input::placement_ffi::{ee_screens_gate_initialize, ee_screens_wall_initialize};
            let Choice { player_id, class, node, .. } = self.choice(player, line, world);
            let class = class.map_or(0, |c| c.as_handle() as usize);
            let node = node.expect("a live tech node");
            let technology = crate::tech_tree::objects::nd(node, world).mID as i32;
            match tool {
                BuildTool::Wall => {
                    let wall = unit_wall(self.shell);
                    wall.set(|wall| wall.technology = technology);
                    ee_screens_wall_initialize(self.owner, &wall, player_id, world);
                }
                BuildTool::Gate => {
                    let gate = unit_gate(self.shell);
                    let wall_type = crate::tech_tree::objects::unit_class(node, 0, world);
                    gate.set(|gate| {
                        gate.technology = technology;
                        gate.wall_type = wall_type;
                        gate.unit_class = class;
                    });
                    ee_screens_gate_initialize(self.owner, &gate, player_id, world);
                }
            }
        });
    }

    fn cancel_build(&mut self, tool: BuildTool, sim_world: &mut ee_sim::World) {
        use crate::input::placement_ffi::{ee_screens_gate_cancel, ee_screens_wall_cancel};
        match tool {
            BuildTool::Wall => ee_screens_wall_cancel(&unit_wall(self.shell), sim_world),
            BuildTool::Gate => ee_screens_gate_cancel(&unit_gate(self.shell), sim_world),
        }
    }

    fn move_build(&mut self, tool: BuildTool, at: Ge2DPoint, sim_world: &mut ee_sim::World) {
        use crate::hud::main_form_ffi::{ee_screens_gate_update, ee_screens_wall_update};
        crate::ui_host::ui14a_direct::with_form_call(
            crate::sim_world::WorldScope::outputs(sim_world),
            crate::ui_runtime::ui_objects::main_game_word(),
            |call| match tool {
                BuildTool::Wall => {
                    call.o.mWall = Some(unit_wall(self.shell));
                    ee_screens_wall_update(call, at.x, at.y, sim_world);
                }
                BuildTool::Gate => {
                    call.o.mGate = Some(unit_gate(self.shell));
                    ee_screens_gate_update(call, at.x, at.y, sim_world);
                }
            },
        );
    }

    fn hold_gate(&mut self, unit: i32, sim_world: &mut ee_sim::World) {
        traced(sim_world, EE_SCREENS_SEUN_OP_HOLD_GATE, [unit, 0, 0, 0], |world| {
            use crate::tech_tree::objects::{get, player_tree, unit_class};
            let unit = Ffi.world_unit(unit as u32 as u64, world);
            let gate = unit_gate(self.shell);
            if let Some(technology) = try_with_unit_class_in(unit, |c| c.fields.mTechnology, world) {
                gate.set(|tool| tool.technology = technology);
                let player = unit_player_in(unit, world);
                if player != 0 {
                    let node = get(player_tree(player, world), technology, world).expect("the tree's tech node");
                    let wall_type = unit_class(node, 0, world);
                    gate.set(|tool| tool.wall_type = wall_type);
                }
            }
            let class = unit_class_in(unit, world);
            gate.set(|tool| tool.unit_class = class);
            ee_sim::units::unit_calls::game::kill_for(self.owner, unit as u64, false, false, false, world);
            let player = crate::editor::editor_tech::owner_id(unit, world);
            crate::input::placement_ffi::ee_screens_gate_initialize(self.owner, &gate, player, world);
        });
    }

    fn build_player(&mut self, tool: BuildTool, handle: usize, sim_world: &ee_sim::World) -> usize {
        let slot = match tool {
            BuildTool::Wall => unit_wall(handle).snapshot().player,
            BuildTool::Gate => unit_gate(handle).snapshot().player,
        };
        player_at(&sim_world.shared, slot as u32 as usize) as usize
    }

    fn unload_build_media(&mut self, tool: BuildTool, handle: usize, player: usize, sim_world: &mut ee_sim::World) {
        use crate::tech_tree::objects::{class_type, get, nd, player_tree};
        let class = match tool {
            BuildTool::Wall => {
                let technology = unit_wall(handle).snapshot().technology;
                let node = get(player_tree(player, sim_world), technology, sim_world).expect("the tree's tech node");
                nd(node, sim_world).mUnitClass
            }
            BuildTool::Gate => class_type(unit_gate(handle).snapshot().unit_class, sim_world) as i32,
        };
        let unload = ee_sim::units::upgrade_media::Request::Unload;
        crate::gamecpp::player_class_media(self.owner, player, class, unload, sim_world);
    }

    fn clear_gate_highlights(&mut self, sim_world: &mut ee_sim::World) {
        traced(sim_world, EE_SCREENS_SEUN_OP_GATE_HIGHLIGHTS, [0; 4], |world| {
            let gate = unit_gate(self.shell).snapshot();
            let player = player_at(&world.shared, gate.player as u32 as usize) as u64;
            ucb_gate::clear_gate_highlights(&mut OwnedGate(self.owner), player, i64::from(gate.wall_type), world);
        });
    }

    fn post_ghost(&mut self, line: usize, player_id: i32, sim_world: &mut ee_sim::World) {
        traced(sim_world, EE_SCREENS_SEUN_OP_POST_GHOST, [line as i32, player_id, 0, 0], |world| {
            let class = self.unit_type(line) as u32;
            let job = crate::editor::editor_selt::LoadJob::Ghost { class, player: player_id as u32 };
            crate::editor::editor_selt_direct::post_editor(job, world);
        });
    }

    fn preview(&mut self, what: Placing, sim_world: &mut ee_sim::World) {
        match what {
            Placing::Unit => {
                let mouse = crate::gamecpp::msg_direct::mouse_position();
                crate::gamecpp::ghost_preview::preview_at(self.owner, self.session, mouse, sim_world);
            }
            Placing::Wall => self.preview_wall(sim_world),
            Placing::Gate => self.preview_gate(sim_world),
        }
    }

    fn clear_ghosts(&mut self, sim_world: &mut ee_sim::World) {
        crate::gamecpp::world::clear_ghosts(self.owner, sim_world);
    }

    fn lock_ghosts(&mut self, lock: bool) {
        let section = &self.session.ghost_units.section;
        if lock {
            section.enter();
        } else {
            section.leave();
        }
    }

    fn set_game_view(&mut self, beside_panel: bool, sim_world: &mut ee_sim::World) {
        let left = if beside_panel { 225.0 } else { 0.0 };
        crate::ui_host::cpp_direct::set_game_view(left, 0.0, crate::editor::editor_form::editor_width(), 606.0);
        self.session.camera.set_scene_current(false);
        self.session.camera.set_following(false);
        self.session.camera.set_lists_current(false);
        if sim_world.shared.minimap.installed() {
            crate::gamecpp::minimap::refresh_view(sim_world);
        }
        crate::frame::request_redraw();
    }

    fn redraw(&mut self) {
        crate::frame::request_redraw();
    }

    fn in_view(&mut self, at: Ge2DPoint) -> bool {
        Ffi.view_contains(at.x, at.y)
    }

    fn mouse(&mut self) -> MouseButtons {
        MouseButtons {
            left_double: crate::input::input_direct::mouse_left_just_double_pressed(),
            left_pressed: Ffi.mouse_left_just_pressed(),
            left_released: Ffi.mouse_left_just_unpressed(),
            left_down: Ffi.mouse_left_down(),
            right_pressed: Ffi.mouse_right_just_pressed(),
            right_released: Ffi.mouse_right_just_unpressed(),
            right_down: Ffi.mouse_right_down(),
        }
    }

    fn pick(&mut self, at: Ge2DPoint, sim_world: &mut ee_sim::World) -> Option<Picked> {
        traced_at(sim_world, EE_SCREENS_SEUN_OP_PICK, ([0; 4], [at.x, at.y, 0.0, 0.0]), |world| {
            // The pick references the unit.
            let unit = crate::gamecpp::picker::pick_default_at(self.owner, [at.x, at.y], 0, true, world);
            if unit == 0 {
                return None;
            }
            let id = try_with_unit_in(unit, |u| u.rts.mUnitID as i32, world).filter(|&id| id != -1);
            let gate = try_with_unit_class_in(unit, build::is_gate, world).unwrap_or(false);
            crate::gamecpp::unit_dereference(self.owner, unit, world);
            id.map(|id| Picked { id, gate })
        })
    }

    fn delete_pressed(&mut self) -> Option<bool> {
        use crate::input::input_direct::key;
        use ee_base::input::hotkey::HotKeyEvent;
        let pressed = key(0xd3).is_some_and(|delete| delete.test(HotKeyEvent::JustPressed));
        pressed.then(|| key(0xe1).is_some_and(|shift| shift.value() != 0))
    }

    fn clear_selection(&mut self, sim_world: &mut ee_sim::World) {
        let clear = crate::editor::editor_form::FormCommand::ClearSelection;
        crate::editor::editor_calls::run_form_command(clear, sim_world);
    }

    fn delete_selection(&mut self, group: bool, sim_world: &mut ee_sim::World) {
        traced(sim_world, EE_SCREENS_SEUN_OP_DELETE_SELECTION, [i32::from(group), 0, 0, 0], |world| {
            let player = ee_sim::world::WorldView::from_world(world)
                .and_then(|w| w.current_player())
                .map_or(0, |player| player.id() as i32);
            // Making the action deletes the units.
            let action = crate::gamecpp::editor_actions_host::sea_new(SewKind::delete_selection(player, group), world);
            Ffi.action_dereference(action, world);
        });
    }

    fn selected_count(&mut self, sim_world: &ee_sim::World) -> i32 {
        traced(sim_world, EE_SCREENS_SEUN_OP_SELECTED_COUNT, [0; 4], |_| {
            crate::editor::editor_calls::sefm_selected_count() as i32
        })
    }

    fn cargo_count(&mut self, carrier: i32, sim_world: &ee_sim::World) -> i32 {
        traced(sim_world, EE_SCREENS_SEUN_OP_CARGO_COUNT, [carrier, 0, 0, 0], |world| {
            let id = crate::editor::editor_form_ffi::selected_unit_id(carrier as u32);
            ee_sim::units::ffi::resolve_unit_in(world, id)
                .and_then(|u| world.units().get(u.unit.mComplexUnit?))
                .map_or(0, |u| u.complex.mCargo.len() as i32)
        })
    }

    fn class_count(&mut self, sim_world: &ee_sim::World) -> i32 {
        traced(sim_world, EE_SCREENS_SEUN_OP_CLASS_COUNT, [0; 4], |world| world.class_count() as i32)
    }

    fn class(&mut self, index: i32, sim_world: &ee_sim::World) -> Option<ClassEntry> {
        traced(sim_world, EE_SCREENS_SEUN_OP_CLASS, [index, 0, 0, 0], |world| class_filters(world, index))
    }

    fn command_press(
        &mut self,
        listener: usize,
        at: ee_base::math::types::Ge2DPoint,
        sim_world: &mut ee_sim::World,
    ) -> Option<ee_base::math::types::Ge3DPoint> {
        use crate::input::cu_direct;
        let hit = cu_direct::point_at(at, sim_world);
        if hit.is_none() {
            if let Some(click) = UnitAction::selection(listener) {
                cu_direct::execute_fields(
                    self.owner,
                    &mut click.fields(),
                    None,
                    ee_base::input::system::keyboard_modifiers(),
                    None,
                    false,
                    sim_world,
                );
            }
        }
        hit
    }
    fn command_target(
        &mut self,
        at: ee_base::math::types::Ge2DPoint,
        height: f32,
    ) -> (ee_base::math::types::Ge3DPoint, f32) {
        (
            crate::input::cu_direct::ground(&self.session.camera.frame, at, height),
            crate::ui_host::obj_direct::window_size(false) as f32,
        )
    }
    fn rotate_units(&mut self, action: usize, angle: f32, sim_world: &mut ee_sim::World) {
        if let Some(UnitAction::Placement { payload, .. }) = UnitAction::lookup(action).as_deref() {
            payload.rotate(angle, sim_world);
        }
    }
    fn delete_at_mouse(&mut self, sim_world: &mut ee_sim::World) {
        let unit = crate::ui_host::tk_direct::pick_at_mouse(self.owner, 0, sim_world);
        if unit != 0 {
            crate::ui_host::ui15a_direct::delete_unit(unit, sim_world);
            crate::gamecpp::unit_dereference(self.owner, unit, sim_world);
        }
    }
    fn unit_view(&mut self) -> ee_base::math::types::GeRectangle {
        crate::ui_host::obj_direct::view_rect()
    }
    fn selection_bounds(&mut self, rect: Option<ee_base::math::types::GeRectangle>) {
        use crate::ui_host::{obj_direct::window_size, tk_direct::mouse_set_bounds};
        if let Some(view) = rect {
            mouse_set_bounds(view.left, view.top, view.right, view.bottom);
        } else {
            mouse_set_bounds(0.0, 0.0, window_size(false) as f32, window_size(true) as f32);
        }
    }
    fn select_world(
        &mut self,
        action: usize,
        rect: Option<ee_base::math::types::GeRectangle>,
        sim_world: &mut ee_sim::World,
    ) {
        if let Some(action) = UnitAction::selection(action) {
            crate::ui_host::ui14a_direct::select_world(
                self.owner,
                &mut action.fields(),
                rect,
                ee_base::input::system::keyboard_modifiers(),
                sim_world,
            );
        }
    }
    fn unit_status(&mut self, unit: usize, sim_world: &ee_sim::World) -> status::UnitStatus {
        traced(sim_world, EE_SCREENS_SEUN_OP_SHOW_UNIT, [0; 4], |world| {
            crate::editor::editor_more_direct::unit_status(unit, world)
        })
    }

    fn cargo_row(&mut self, carrier: i32, index: i32, sim_world: &ee_sim::World) -> Option<(u32, Vec<u8>)> {
        traced(sim_world, EE_SCREENS_SEUN_OP_CARGO_ADD, [carrier, index, 0, 0], |world| {
            let id = crate::editor::editor_form_ffi::selected_unit_id(carrier as u32);
            let selected = ee_sim::units::ffi::resolve_unit_in(world, id)?;
            let complex = world.units().get(selected.unit.mComplexUnit?)?;
            let cargo = complex.complex.mCargo.get(index as usize).copied().flatten()?;
            let unit = world.units().get(cargo)?;
            let class = unit.unit.mUnitClass.and_then(|key| world.class(key));
            let name = class.map_or(0, |class| i64::from(class.fields.mNameStringID));
            Some((unit.rts.mUnitID, crate::hud::hud_direct::resource_string(name).unwrap_or_default().to_vec()))
        })
    }

    fn class_row(&mut self, id: i32, sort: UnitSort, sim_world: &ee_sim::World) -> classes::ClassRow {
        traced(sim_world, EE_SCREENS_SEUN_OP_LIST_ADD, [id, 0, 0, 0], |world| {
            let class = class_at(world, id);
            let rank = class.map_or(0, |class| match sort {
                UnitSort::Alpha => 0,
                UnitSort::Epoch => class.fields.mEpoch as i32,
                UnitSort::Family => class.fields.mFamily as i32,
            });
            let name = class.map_or(0, |class| i64::from(class.fields.mNameStringID));
            let name = crate::hud::hud_direct::resource_string(name).unwrap_or_default().to_vec();
            classes::ClassRow { id, rank, name }
        })
    }
}

use crate::editor::editor_groups_ffi::unit_tab;
use std::sync::Arc;

/// Initialize the Units tab for the live form and reserve its logical replay slots.
pub(crate) fn ee_screens_seun_new(
    shell: usize,
    form: usize,
    index: &mut u32,
    sim_world: &mut ee_sim::World,
) -> Arc<UnitTab> {
    let (model, owner, session) = crate::editor::editor_form_ffi::building_tab(form);
    let host = &mut Host { session: &session, owner, shell, form };
    Arc::new(UnitTab::new(host, shell, form, index, model, session.clone(), owner, sim_world))
}

pub(crate) fn ee_screens_seun_free(tab: &UnitTab) {
    tab.destroy(&mut Host { session: &tab.session, owner: tab.owner, shell: tab.shell, form: tab.form });
}

pub(crate) enum UnitEvent {
    Update,
    Leave,
    Enter,
    UpdateKeys,
    PlaceWall,
    PlaceGate,
    Reselect,
    Select,
    UpdateSelection,
    Refresh,
    ShowCargo(bool),
    MouseMove([f32; 2]),
    ShowUnit(usize),
    CancelGate(usize),
    CancelWall(usize),
}

/// The units tab of the open editor.
fn open_tab() -> Option<Arc<UnitTab>> {
    use crate::editor::editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS;
    let group = crate::editor::editor_form::EE_SCREENS_SEFM_GROUP + EE_SCREENS_SE_EDITOR_TAB_UNITS as u32;
    unit_tab(crate::editor::editor_calls::segr_tab(crate::editor::editor_form_ffi::active_handle(group)))
}

pub(super) fn send_to_unit_tab(event: UnitEvent, sim_world: &mut ee_sim::World) {
    if let Some(tab) = open_tab() {
        dispatch_unit(&tab, event, sim_world);
    }
}

pub(super) fn unit_under_mouse() -> Option<SavedUnitId> {
    let unit = open_tab()?.under_mouse();
    (unit != -1).then(|| SavedUnitId::new(unit as u32))
}

pub(crate) fn send_unit_event(group: usize, event: UnitEvent, sim_world: &mut ee_sim::World) {
    if let Some(tab) = unit_tab(group) {
        dispatch_unit(&tab, event, sim_world);
    }
}

pub(crate) fn dispatch_unit(u: &UnitTab, event: UnitEvent, sim_world: &mut ee_sim::World) {
    let h = &mut Host { session: &u.session, owner: u.owner, shell: u.shell, form: u.form };
    match event {
        UnitEvent::Update => u.update(h, sim_world),
        UnitEvent::Leave => {
            rotate(u.form, RotationInput::Cancel, sim_world);
            u.leave(h, sim_world);
        }
        UnitEvent::Enter => u.enter(h, sim_world),
        UnitEvent::UpdateKeys => {
            u.update_keys(h, sim_world);
            rotation_keys(u.form, sim_world);
        }
        UnitEvent::PlaceWall => u.place_wall(h, sim_world),
        UnitEvent::PlaceGate => u.place_gate(h, sim_world),
        UnitEvent::Reselect => u.reselect_unit_type(h, sim_world),
        UnitEvent::Select => u.select_unit_type(h, sim_world),
        UnitEvent::UpdateSelection => u.update_selection(h, sim_world),
        UnitEvent::Refresh => u.refresh_unit_list(h, sim_world),
        UnitEvent::ShowCargo(show) => u.show_cargo(show),
        UnitEvent::MouseMove([x, y]) => u.mouse_move(h, x, y, sim_world),
        UnitEvent::ShowUnit(target) => u.show_unit_status(h, target, sim_world),
        UnitEvent::CancelGate(target) => u.cancel_gate(h, target, sim_world),
        UnitEvent::CancelWall(target) => u.cancel_wall(h, target, sim_world),
    }
}

pub(crate) fn ee_screens_seun_angle(tab: usize) -> f32 {
    let Some(u) = unit_tab(tab) else { return 0. };
    let form = u.form;
    crate::editor::editor_form_ffi::unit_rotation(form).yaw()
}
