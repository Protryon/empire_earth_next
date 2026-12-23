//! The scenario editor's Units tab. The editor model owns the palette, sort,
//! cargo, upgrades and both world gestures. The tab owns the placement actions
//! and drives the shell's wall and gate tools.
//!
//! The replay adapter retains logical slot numbers even for model-only controls.
//!
//! Build and Cancel can reenter the tab. Release the model lock before calling the host.

use ee_sim::ids::UnitHandle;
use std::sync::{
    atomic::{AtomicI32, Ordering},
    Arc,
};

pub mod build;
pub mod classes;
pub mod status;

use build::{BuildTool, PlaceChoice, Placing};

use crate::editor::editor_object::selection::{Button, Gesture, Pointer, Selection};
use crate::ui_runtime::world_form::FormKey;

use crate::editor::editor_players::*;

// ---- the numbers the editor's world trace (`ui_host::sgvw`) writes for the tab's reads and changes

pub const EE_SCREENS_SEUN_OP_GATE_HIGHLIGHTS: u32 = 314;
pub const EE_SCREENS_SEUN_OP_SHOW_UNIT: u32 = 324;
pub const EE_SCREENS_SEUN_OP_PLACE_INFO: u32 = 334;
pub const EE_SCREENS_SEUN_OP_START_BUILD: u32 = 335;
pub const EE_SCREENS_SEUN_OP_POST_GHOST: u32 = 336;
pub const EE_SCREENS_SEUN_OP_SELECTED_COUNT: u32 = 338;
pub const EE_SCREENS_SEUN_OP_CARGO_COUNT: u32 = 339;
pub const EE_SCREENS_SEUN_OP_CARGO_ADD: u32 = 340;
pub const EE_SCREENS_SEUN_OP_LIST_ADD: u32 = 343;
pub const EE_SCREENS_SEUN_OP_CLASS_COUNT: u32 = 344;
pub const EE_SCREENS_SEUN_OP_CLASS: u32 = 345;
pub const EE_SCREENS_SEUN_OP_PICK: u32 = 348;
pub const EE_SCREENS_SEUN_OP_HOLD_GATE: u32 = 349;
pub const EE_SCREENS_SEUN_OP_DELETE_SELECTION: u32 = 355;

/// A unit class's flags for the palettes: it exists and the editor lists it, gaia or players may place it, a hero
/// (by AI kind or category), its domains, a land building.
pub const EE_SCREENS_SEUN_CLASS_SELECTABLE: i32 = 1;
pub const EE_SCREENS_SEUN_CLASS_GAIA: i32 = 2;
pub const EE_SCREENS_SEUN_CLASS_PLAYER: i32 = 4;
pub const EE_SCREENS_SEUN_CLASS_HERO: i32 = 8;
pub const EE_SCREENS_SEUN_CLASS_AIR: i32 = 16;
pub const EE_SCREENS_SEUN_CLASS_BUILDING: i32 = 32;
pub const EE_SCREENS_SEUN_CLASS_LAND: i32 = 64;
pub const EE_SCREENS_SEUN_CLASS_SEA: i32 = 128;
pub const EE_SCREENS_SEUN_CLASS_SPACE: i32 = 256;

/// The unit palettes (`kUnitPalette*`).
pub const EE_SCREENS_SEUN_PALETTE_LAND: i32 = 0;
pub const EE_SCREENS_SEUN_PALETTE_AIR: i32 = 1;
pub const EE_SCREENS_SEUN_PALETTE_NAVAL: i32 = 2;
pub const EE_SCREENS_SEUN_PALETTE_STRUCTURES: i32 = 3;
pub const EE_SCREENS_SEUN_PALETTE_HEROES: i32 = 4;
pub const EE_SCREENS_SEUN_PALETTE_RESOURCES: i32 = 5;

// ---- the language's strings (`ee/EEStringIDs.h`; the host `static_assert`s them)

pub const EE_SCREENS_SEUN_IDS_ALPHA: u32 = 20536;
pub const EE_SCREENS_SEUN_IDS_CARGO: u32 = 20540;
pub const EE_SCREENS_SEUN_IDS_SORT: u32 = 20541;
pub const EE_SCREENS_SEUN_IDS_WORLD_PLAYER: u32 = 20553;
const IDS_SE_EPOCH: u32 = EE_SCREENS_SEUN_IDS_ALPHA + 1;
const IDS_FAMILY: u32 = EE_SCREENS_SEUN_IDS_ALPHA + 2;

/// The tab's control group.
pub(crate) const GROUP: u32 = 6;

/// Unit list filters. Both selectors always have exactly one active choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitFilters {
    pub world: bool,
    pub sort: UnitSort,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum UnitSort {
    #[default]
    Alpha,
    Epoch,
    Family,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitFilter {
    World,
    Players,
    Sort(UnitSort),
}

impl UnitFilter {
    pub const OWNERS: [Self; 2] = [Self::World, Self::Players];
    pub const SORTS: [Self; 3] =
        [Self::Sort(UnitSort::Alpha), Self::Sort(UnitSort::Epoch), Self::Sort(UnitSort::Family)];

    pub fn select(self, filters: &mut UnitFilters) {
        match self {
            Self::World => filters.world = true,
            Self::Players => filters.world = false,
            Self::Sort(sort) => filters.sort = sort,
        }
    }

    pub fn checked(self, filters: UnitFilters) -> bool {
        match self {
            Self::World => filters.world,
            Self::Players => !filters.world,
            Self::Sort(sort) => filters.sort == sort,
        }
    }

    pub fn string(self) -> u32 {
        match self {
            Self::World => EE_SCREENS_SEUN_IDS_WORLD_PLAYER,
            Self::Players => EE_SCREENS_SEPL_IDS_SE_PLAYERS,
            Self::Sort(UnitSort::Alpha) => EE_SCREENS_SEUN_IDS_ALPHA,
            Self::Sort(UnitSort::Epoch) => IDS_SE_EPOCH,
            Self::Sort(UnitSort::Family) => IDS_FAMILY,
        }
    }

    pub(crate) fn id(self) -> u32 {
        match self {
            Self::World => 1000,
            Self::Players => 0x3ea,
            Self::Sort(sort) => 0x3ee + sort as u32,
        }
    }

    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::OWNERS.into_iter().chain(Self::SORTS).find(|filter| filter.id() == id)
    }

    pub(crate) fn at(first: u32, slot: u32) -> Option<Self> {
        match slot.checked_sub(first)? {
            n @ 1..=2 => Some(Self::OWNERS[(n - 1) as usize]),
            n @ 11..=13 => Some(Self::SORTS[(n - 11) as usize]),
            _ => None,
        }
    }
}

/// The Units panel's icon order and the class filter use the same palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum UnitPalette {
    #[default]
    Land = EE_SCREENS_SEUN_PALETTE_LAND,
    Air = EE_SCREENS_SEUN_PALETTE_AIR,
    Naval = EE_SCREENS_SEUN_PALETTE_NAVAL,
    Structures = EE_SCREENS_SEUN_PALETTE_STRUCTURES,
    Heroes = EE_SCREENS_SEUN_PALETTE_HEROES,
    Resources = EE_SCREENS_SEUN_PALETTE_RESOURCES,
}

impl UnitPalette {
    pub(crate) fn from_id(id: u32) -> Option<Self> {
        Self::ALL.get(id.checked_sub(0x406)? as usize).copied()
    }

    pub(crate) fn at(first: u32, slot: u32) -> Option<Self> {
        Self::ALL.get(slot.checked_sub(first)?.checked_sub(4)? as usize).copied()
    }

    pub(crate) fn help(self) -> u32 {
        [8501, 8505, 8502, 8504, 8503, 8500][self as usize]
    }

    pub const ALL: [Self; 6] = [Self::Land, Self::Air, Self::Naval, Self::Structures, Self::Heroes, Self::Resources];
}

/// The Units tab's rotation is shared by placement, keyboard input and the iced arrow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UnitRotation {
    index: u8,
    held: Option<i32>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RotationInput {
    Step(i32),
    Cancel,
    Press(i32),
    Release(i32),
}

impl UnitRotation {
    pub(crate) fn index(self) -> u32 {
        self.index.into()
    }

    pub(crate) fn yaw(self) -> f32 {
        use core::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
        const ANGLES: [f32; 8] = [FRAC_PI_4, 0.0, -FRAC_PI_4, -FRAC_PI_2, -2.356_194_5, PI, 2.356_194_5, FRAC_PI_2];
        ANGLES[self.index as usize]
    }

    /// Rotate on release, like the original arrow. Ignore releases for a key held outside the tab.
    pub(crate) fn input(&mut self, input: RotationInput) -> Option<f32> {
        let direction = match input {
            RotationInput::Cancel => {
                self.held = None;
                return None;
            }
            RotationInput::Press(direction) => {
                self.held = Some(direction);
                return None;
            }
            RotationInput::Release(direction) if self.held == Some(direction) => direction,
            RotationInput::Release(_) => return None,
            RotationInput::Step(direction) => direction,
        };
        self.held = None;
        self.index = (self.index + if direction < 0 { 7 } else { 1 }) % 8;
        Some(self.yaw())
    }
}

/// The unit tab (`EESEUnit`).
#[derive(Debug)]
pub struct UnitTab {
    #[cfg(not(test))]
    pub(super) owner: &'static crate::sim_world::WorldCell,
    pub(super) session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    /// The World has a copy while this tab is attached (`World::editor`).
    under_mouse: AtomicI32,
    /// Owning form for model updates even while the active editor changes.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) form: FormKey,
    /// The wall and the gate being built.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) tools: crate::input::mouse_modes::UnitTools,
    model: crate::editor::editor_form::SharedEditorModel,
    pub mouse_click: usize,
    pub lasso: usize,
    pub place_unit: usize,
    pub place_gate: usize,
    pub place_wall: usize,
    pub move_unit: usize,
    pub rotate_units: usize,
}

/// A single snapshot for the placement tools and the list they were built from.
/// Host callbacks can reenter this tab, so no guard survives a call into the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UnitState {
    /// the palette, sort and owner the list was last filled for
    pub type_mode: i32,
    pub sort_mode: i32,
    pub layer: i32,
    pub placing: bool,
    pub placing_wall: bool,
    pub placing_gate: bool,
    pub gate_held: bool,
}

/// The actions the tab keeps for its gestures and placements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitTool {
    Click,
    Lasso,
    PlaceUnit,
    PlaceGate,
    PlaceWall,
    Move,
    Rotate,
}

/// The mouse buttons this frame. `pressed` and `released` are the changes, `down` the state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseButtons {
    pub left_double: bool,
    pub left_pressed: bool,
    pub left_released: bool,
    pub left_down: bool,
    pub right_pressed: bool,
    pub right_released: bool,
    pub right_down: bool,
}

/// The unit under the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picked {
    pub id: i32,
    pub gate: bool,
}

/// A unit class as the palettes filter it (`EE_SCREENS_SEUN_CLASS_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassEntry {
    pub unit_type: i32,
    pub flags: i32,
}

/// The tab's world, build tools, mouse and action queue. A `line` is one of the tab's class list, an `action` one
/// that [`UnitHost::make_action`] made, a `player` a slot in the world.
pub trait UnitHost {
    fn make_action(&mut self, tool: UnitTool, sim_world: &mut ee_sim::World) -> usize;
    fn release_action(&mut self, action: usize);

    /// Place the build tool's wall or gate for the player.
    fn place_wall(&mut self, action: usize, player: i32, sim_world: &mut ee_sim::World);
    fn place_gate(&mut self, action: usize, player: i32, sim_world: &mut ee_sim::World);
    fn place_unit(&mut self, action: usize, player: i32, sim_world: &mut ee_sim::World);
    /// Whether the move action holds a unit, and what becomes of it.
    fn is_moving(&mut self, action: usize) -> bool;
    fn pick_up(&mut self, action: usize, unit: i32, sim_world: &mut ee_sim::World);
    fn put_down(&mut self, action: usize, sim_world: &mut ee_sim::World);
    fn cancel_move(&mut self, action: usize, sim_world: &mut ee_sim::World);

    /// Whether the player may place the line's class, and as what.
    fn place_choice(&mut self, player: i32, line: usize, sim_world: &ee_sim::World) -> PlaceChoice;
    /// Set a build tool from the line's class and start it for the player.
    fn start_build(&mut self, tool: BuildTool, player: i32, line: usize, sim_world: &mut ee_sim::World);
    fn cancel_build(&mut self, tool: BuildTool, sim_world: &mut ee_sim::World);
    /// A build tool follows the mouse.
    fn move_build(&mut self, tool: BuildTool, at: ee_base::math::types::Ge2DPoint, sim_world: &mut ee_sim::World);
    /// Lift a gate to place it again: the tool set from it, the gate killed, the tool started.
    fn hold_gate(&mut self, unit: i32, sim_world: &mut ee_sim::World);
    /// The player object a cancelled tool was placing for.
    fn build_player(&mut self, tool: BuildTool, sim_world: &ee_sim::World) -> usize;
    /// Unload the media of a cancelled tool's class for that player.
    fn unload_build_media(&mut self, tool: BuildTool, player: usize, sim_world: &mut ee_sim::World);
    /// Restore the colour of the walls the gate tool highlighted.
    fn clear_gate_highlights(&mut self, sim_world: &mut ee_sim::World);
    /// Have the load thread make the ghost of the line's class.
    fn post_ghost(&mut self, line: usize, player_id: i32, sim_world: &mut ee_sim::World);
    fn preview(&mut self, what: Placing, sim_world: &mut ee_sim::World);
    fn clear_ghosts(&mut self, sim_world: &mut ee_sim::World);
    /// Hold or let go the section the ghosts are kept in.
    fn lock_ghosts(&mut self, lock: bool);

    /// The game drawn right of the panel, or over the full view.
    fn set_game_view(&mut self, beside_panel: bool);
    fn redraw(&mut self);
    fn in_view(&mut self, at: ee_base::math::types::Ge2DPoint) -> bool;
    fn mouse(&mut self) -> MouseButtons;
    fn pick(&mut self, at: ee_base::math::types::Ge2DPoint, sim_world: &mut ee_sim::World) -> Option<Picked>;
    /// Whether Delete was just pressed: then whether Shift is down.
    fn delete_pressed(&mut self) -> Option<bool>;

    fn command_press(
        &mut self,
        listener: usize,
        at: ee_base::math::types::Ge2DPoint,
        sim_world: &mut ee_sim::World,
    ) -> Option<ee_base::math::types::Ge3DPoint>;
    /// The map point under the mouse on the plane at `height`, and the window's width.
    fn command_target(
        &mut self,
        at: ee_base::math::types::Ge2DPoint,
        height: f32,
    ) -> (Option<ee_base::math::types::Ge3DPoint>, f32);
    fn rotate_units(&mut self, action: usize, angle: f32);
    fn delete_at_mouse(&mut self, sim_world: &mut ee_sim::World);
    fn unit_view(&mut self) -> ee_base::math::types::GeRectangle;
    fn selection_bounds(&mut self, rect: Option<ee_base::math::types::GeRectangle>);
    fn select_world(
        &mut self,
        action: usize,
        rect: Option<ee_base::math::types::GeRectangle>,
        sim_world: &mut ee_sim::World,
    );

    fn clear_selection(&mut self, sim_world: &mut ee_sim::World);
    /// Delete the current player's selected units, with their groups when `group`.
    fn delete_selection(&mut self, group: bool, sim_world: &mut ee_sim::World);
    fn selected_count(&mut self, sim_world: &ee_sim::World) -> i32;
    fn unit_status(&mut self, unit: Option<UnitHandle>, sim_world: &ee_sim::World) -> status::UnitStatus;
    /// The cargo of a selected unit: its size, and an item's unit id and name.
    fn cargo_count(&mut self, carrier: i32, sim_world: &ee_sim::World) -> i32;
    fn cargo_row(&mut self, carrier: i32, index: i32, sim_world: &ee_sim::World) -> Option<(u32, Vec<u8>)>;

    fn class_count(&mut self, sim_world: &ee_sim::World) -> i32;
    fn class(&mut self, index: i32, sim_world: &ee_sim::World) -> Option<ClassEntry>;
    fn class_row(&mut self, id: i32, sort: UnitSort, sim_world: &ee_sim::World) -> classes::ClassRow;
}

/// Whether a class with the flags `c` belongs to the palette `mode` (`RefreshUnitList`'s chain: heroes, air,
/// buildings, land, sea, space as air, the rest resources).
pub fn in_palette(c: i32, mode: i32) -> bool {
    let palette = if c & EE_SCREENS_SEUN_CLASS_HERO != 0 {
        EE_SCREENS_SEUN_PALETTE_HEROES
    } else if c & EE_SCREENS_SEUN_CLASS_AIR != 0 {
        EE_SCREENS_SEUN_PALETTE_AIR
    } else if c & EE_SCREENS_SEUN_CLASS_BUILDING != 0 {
        EE_SCREENS_SEUN_PALETTE_STRUCTURES
    } else if c & EE_SCREENS_SEUN_CLASS_LAND != 0 {
        EE_SCREENS_SEUN_PALETTE_LAND
    } else if c & EE_SCREENS_SEUN_CLASS_SEA != 0 {
        EE_SCREENS_SEUN_PALETTE_NAVAL
    } else if c & EE_SCREENS_SEUN_CLASS_SPACE != 0 {
        EE_SCREENS_SEUN_PALETTE_AIR
    } else {
        EE_SCREENS_SEUN_PALETTE_RESOURCES
    };
    palette == mode
}

/// Whether the owner `layer` (0 gaia, 1 players, 2 none) may place a class with the flags `c` that the editor lists.
pub fn placeable(c: i32, layer: i32) -> bool {
    c & EE_SCREENS_SEUN_CLASS_SELECTABLE != 0
        && ((layer == 0 && c & EE_SCREENS_SEUN_CLASS_GAIA != 0)
            || (layer == 1 && c & EE_SCREENS_SEUN_CLASS_PLAYER != 0))
}

impl UnitTab {
    pub(crate) fn state(&self) -> UnitState {
        self.model.lock().unit_state
    }

    pub(crate) fn under_mouse(&self) -> i32 {
        self.under_mouse.load(Ordering::Acquire)
    }

    /// Placing a unit on a transport reads it from the World.
    pub(crate) fn set_under_mouse(&self, id: i32, sim_world: &mut ee_sim::World) {
        self.under_mouse.store(id, Ordering::Release);
        sim_world.editor.unit_under_mouse = id;
    }

    /// Create the placement tools while preserving the form's logical control slots.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new<H: UnitHost + ?Sized>(
        h: &mut H,
        tools: crate::input::mouse_modes::UnitTools,
        form: FormKey,
        index: &mut u32,
        model: crate::editor::editor_form::SharedEditorModel,
        session: Arc<ee_sim::world::game_hooks::SharedWorld>,
        #[cfg(not(test))] owner: &'static crate::sim_world::WorldCell,
        sim_world: &mut ee_sim::World,
    ) -> UnitTab {
        let mut u = UnitTab {
            #[cfg(not(test))]
            owner,
            form,
            model,
            tools,
            session,
            under_mouse: AtomicI32::new(-1),
            mouse_click: 0,
            lasso: 0,
            place_unit: 0,
            place_gate: 0,
            place_wall: 0,
            move_unit: 0,
            rotate_units: 0,
        };
        // The model owns the first seventeen logical slots, through the rotation arrow.
        // The two gestures retain their logical slots for the replay adapter.
        let view = h.unit_view();
        let command = crate::input::command_units::gesture::Gesture::new(
            *index + 18,
            view,
            #[cfg(not(test))]
            &u.owner.camera,
            #[cfg(not(test))]
            u.owner.graphics(),
        );
        {
            let mut model = u.model.lock();
            model.unit_start = Some(*index);
            model.unit_state = UnitState { layer: 2, sort_mode: 3, type_mode: 6, ..Default::default() };
            model.unit_selection = Selection::new(*index + 17, view);
            model.unit_command = command;
        }
        let next = *index + 19;
        u.mouse_click = h.make_action(UnitTool::Click, sim_world);
        u.lasso = h.make_action(UnitTool::Lasso, sim_world);
        u.place_unit = h.make_action(UnitTool::PlaceUnit, sim_world);
        u.place_gate = h.make_action(UnitTool::PlaceGate, sim_world);
        u.place_wall = h.make_action(UnitTool::PlaceWall, sim_world);
        u.move_unit = h.make_action(UnitTool::Move, sim_world);
        u.rotate_units = h.make_action(UnitTool::Rotate, sim_world);
        u.show_cargo(false);
        *index = next + status::SLOTS;
        u
    }

    /// Cancel outstanding gestures and release the placement and selection actions.
    pub fn destroy<H: UnitHost + ?Sized>(&self, h: &mut H) {
        self.release_gestures(h);
        for a in [
            self.mouse_click,
            self.lasso,
            self.place_unit,
            self.place_gate,
            self.place_wall,
            self.move_unit,
            self.rotate_units,
        ] {
            h.release_action(a);
        }
    }

    /// The player the tab places for: 0 with World checked, else the player combo's line + 1.
    pub fn current_player(&self) -> i32 {
        let state = self.model.lock();
        if state.unit_filters.world {
            0
        } else {
            state.player_selector.index() as i32 + 1
        }
    }

    /// `PlaceWall`: the wall from the build tool's start to its end for the tab's player.
    pub fn place_wall<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let player = self.current_player();
        h.place_wall(self.place_wall, player, sim_world);
    }

    /// `EndWall`: the ghosts cleared, the placement ended.
    pub fn end_wall<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        h.clear_ghosts(sim_world);
        {
            let mut model = self.model.lock();
            model.unit_state.placing_wall = false;
            model.unit_state.placing = false;
        }
    }

    /// `Update` (each frame): the unit ghost at the mouse, the wall ghosts, or a gate on the wall under the mouse.
    /// The original's early-out tested the move action, never NULL: it always runs.
    pub fn update<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let state = self.state();
        if !state.placing && self.move_unit == 0 {
            return;
        }
        let what = if state.placing_wall {
            Placing::Wall
        } else if state.placing_gate {
            Placing::Gate
        } else {
            Placing::Unit
        };
        h.preview(what, sim_world);
    }

    /// `PlaceGate`: the gate on the build tool's tile and direction for the tab's player.
    pub fn place_gate<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let player = self.current_player();
        h.place_gate(self.place_gate, player, sim_world);
    }

    /// `EndGate`: the ghosts cleared, the placement ended, the player's walls' colour restored.
    pub fn end_gate<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        h.clear_ghosts(sim_world);
        {
            let mut model = self.model.lock();
            model.unit_state.placing_gate = false;
            model.unit_state.placing = false;
            model.unit_state.gate_held = false;
        }
        h.clear_gate_highlights(sim_world);
    }

    /// The gate tool's `Cancel` (`gate` the C++ `EESEUIBuildGate`): its player read, `EndGate`, the gate class's
    /// media unloaded for that player.
    pub fn cancel_gate<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let player = h.build_player(BuildTool::Gate, sim_world);
        self.end_gate(h, sim_world);
        h.unload_build_media(BuildTool::Gate, player, sim_world);
    }

    /// The wall tool's `Cancel`: its player read, `EndWall`, the wall
    /// technology's class media unloaded for that player.
    pub fn cancel_wall<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let player = h.build_player(BuildTool::Wall, sim_world);
        self.end_wall(h, sim_world);
        h.unload_build_media(BuildTool::Wall, player, sim_world);
    }

    /// `ReselectUnitType`: the list's class picked again while placing.
    pub fn reselect_unit_type<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        if self.state().placing {
            self.select_unit_type(h, sim_world);
        }
    }

    /// `Leave`: the full game view, the player combo hidden, the selection cleared, a move cancelled, the
    /// placement ended and its ghosts cleared.
    pub fn leave<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.release_gestures(h);
        h.set_game_view(false);
        self.model.lock().player_selector.visible = false;
        h.redraw();
        h.clear_selection(sim_world);
        self.set_under_mouse(-1, sim_world);
        if h.is_moving(self.move_unit) {
            h.cancel_move(self.move_unit, sim_world);
        }
        {
            let mut model = self.model.lock();
            model.unit_state.placing = false;
        }
        h.clear_ghosts(sim_world);
    }

    pub fn show_cargo(&self, show: bool) {
        self.model.lock().cargo.shown = show;
    }

    /// `ShowUnitStatus`: the upgrade panel shows the unit.
    pub fn show_unit_status<H: UnitHost + ?Sized>(
        &self,
        h: &mut H,
        unit: Option<UnitHandle>,
        sim_world: &ee_sim::World,
    ) {
        let mut panel = h.unit_status(unit, sim_world);
        let mut state = self.model.lock();
        if unit.is_none() {
            // Hiding the old label did not clear its line.
            panel.name.clone_from(&state.unit_status.name);
        }
        state.unit_status = std::sync::Arc::new(panel);
    }

    pub fn get_layer(&self) -> i32 {
        i32::from(!self.model.lock().unit_filters.world)
    }

    pub fn get_sort_mode(&self) -> i32 {
        self.model.lock().unit_filters.sort as i32
    }

    /// `Enter`: the game view right of the panel, the player combo under the owner radios (shown with Players
    /// checked), the class list refreshed.
    pub fn enter<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        h.set_game_view(true);
        {
            let mut state = self.model.lock();
            state.player_selector.origin = [0, 72];
            state.player_selector.visible = !state.unit_filters.world;
        }
        self.refresh_unit_list(h, sim_world);
    }

    /// `SelectUnitType`: the list's class picked for placing by the tab's player when it may place it (a wall
    /// technology starts the wall tool, a gate the gate tool), then posted to the load thread (its ghost).
    pub fn select_unit_type<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let Some(line) = self.model.lock().unit_classes.selected else { return };
        self.cancel_builds(h, sim_world);
        h.clear_ghosts(sim_world);
        let player = self.current_player();
        let choice = h.place_choice(player, line, sim_world);
        if !choice.placeable {
            return;
        }
        let tool = match choice.kind {
            Placing::Unit => None,
            Placing::Wall => Some(BuildTool::Wall),
            Placing::Gate => Some(BuildTool::Gate),
        };
        {
            let mut model = self.model.lock();
            let state = &mut model.unit_state;
            state.placing_wall = tool == Some(BuildTool::Wall);
            state.placing_gate = tool == Some(BuildTool::Gate);
            state.placing = true;
            if state.placing_gate {
                state.gate_held = false;
            }
        }
        if let Some(tool) = tool {
            h.start_build(tool, player, line, sim_world);
        }
        h.post_ghost(line, choice.player_id, sim_world);
    }

    fn cancel_builds<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        if self.state().placing_gate {
            h.cancel_build(BuildTool::Gate, sim_world);
        }
        if self.state().placing_wall {
            h.cancel_build(BuildTool::Wall, sim_world);
        }
    }

    /// `UpdateSelection`: the cargo list refilled from the selected units' cargo, its selected line kept where it
    /// can be (else the last line).
    pub fn update_selection<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let count = h.selected_count(sim_world);
        let mut entries = Vec::new();
        for k in 0..count {
            let cargo = h.cargo_count(k, sim_world);
            for j in 0..cargo {
                if let Some(entry) = h.cargo_row(k, j, sim_world) {
                    entries.push(entry);
                }
            }
        }
        self.model.lock().cargo.refill(entries);
    }

    /// `RefreshUnitList`: when the palette, owner or sort changed, any placement cancelled and the classes the
    /// editor lists, the owner may place and the palette holds listed (sorted by the list's comparator).
    pub fn refresh_unit_list<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        let (mode, filters, listed) = {
            let model = self.model.lock();
            (model.unit_palette as i32, model.unit_filters, model.unit_state)
        };
        let sort = filters.sort as i32;
        let layer = i32::from(!filters.world);
        if (mode, sort, layer) == (listed.type_mode, listed.sort_mode, listed.layer) {
            return;
        }
        self.cancel_builds(h, sim_world);
        h.lock_ghosts(true);
        h.clear_ghosts(sim_world);
        h.lock_ghosts(false);
        self.model.lock().player_selector.visible = layer != 0;
        let mut rows = Vec::new();
        let count = h.class_count(sim_world);
        for k in 0..count {
            let Some(class) = h.class(k, sim_world) else { continue };
            if placeable(class.flags, layer) && in_palette(class.flags, mode) {
                rows.push(h.class_row(class.unit_type, filters.sort, sim_world));
            }
        }
        let list = classes::UnitClasses::new(rows, filters.sort);
        let mut model = self.model.lock();
        model.unit_classes = list;
        model.unit_state.layer = layer;
        model.unit_state.sort_mode = sort;
        model.unit_state.type_mode = mode;
    }

    fn release_gestures<H: UnitHost + ?Sized>(&self, h: &mut H) {
        let was_active = {
            let mut model = self.model.lock();
            model.unit_command.cancel();
            model.unit_selection.cancel()
        };
        if was_active {
            h.selection_bounds(None);
        }
    }

    /// `MouseMove` over the game view at `x`, `y`: without a placement, selects (left), commands (right) or picks
    /// up a unit (a double click; a gate is held for re-placing); while placing a unit, tracks the unit under the
    /// mouse, places (left) or cancels (right release); the wall and gate tools follow the mouse.
    pub fn mouse_move<H: UnitHost + ?Sized>(&self, h: &mut H, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        let point = ee_base::math::types::Ge2DPoint { x, y };
        let mut command = self.model.lock().unit_command.clone();
        if command.active {
            let buttons = h.mouse();
            let released = buttons.right_released;
            if !released && !buttons.right_down {
                // Losing focus must never turn a cancelled click into a deletion.
                self.model.lock().unit_command.cancel();
                return;
            }
            let (target, width) = h.command_target(point, command.point.z);
            let previous = command.facing;
            let angle = command.update(point, target, width);
            if released {
                command.cancel();
            }
            self.model.lock().unit_command = command;
            // UpdateMouse also runs while stationary. Dispatch a rotation only
            // when the drag changes direction, including its first facing.
            if let Some(changed) = angle.filter(|&yaw| previous != Some(yaw)) {
                h.rotate_units(self.rotate_units, changed);
            } else if released && angle.is_none() {
                h.delete_at_mouse(sim_world);
            }
            return;
        }
        if self.model.lock().unit_selection.active() {
            let buttons = h.mouse();
            let input = Pointer {
                view: h.unit_view(),
                held: [buttons.left_down, false],
                released: [buttons.left_released, false],
                ..Default::default()
            };
            let gesture = self.model.lock().unit_selection.update(point, input);
            if let Some(action) = gesture {
                match action {
                    Gesture::Click(..) => h.select_world(self.mouse_click, None, sim_world),
                    Gesture::Box(_, rect) => h.select_world(self.lasso, Some(rect), sim_world),
                    _ => {}
                }
                h.selection_bounds(None);
            }
            return;
        }
        let moving = h.is_moving(self.move_unit);
        if !self.state().placing && !moving {
            if !h.in_view(point) {
                return;
            }
            let buttons = h.mouse();
            if buttons.left_double {
                let Some(unit) = h.pick(point, sim_world) else { return };
                if !unit.gate {
                    h.pick_up(self.move_unit, unit.id, sim_world);
                } else {
                    {
                        let mut model = self.model.lock();
                        model.unit_state.placing_gate = true;
                        model.unit_state.placing = true;
                        model.unit_state.gate_held = true;
                    }
                    h.hold_gate(unit.id, sim_world);
                }
                return;
            }
            if buttons.left_pressed {
                let view = h.unit_view();
                let input = Pointer { view, press: Some(Button::Left), ..Default::default() };
                let gesture = self.model.lock().unit_selection.update(point, input);
                if gesture == Some(Gesture::Begin) {
                    h.selection_bounds(Some(view));
                }
                return;
            }
            if buttons.right_pressed {
                if let Some(origin) = h.command_press(self.mouse_click, point, sim_world) {
                    self.model.lock().unit_command.begin(point, origin, true);
                }
            }
            return;
        }
        let state = self.state();
        if !state.placing_wall && !state.placing_gate {
            h.lock_ghosts(true);
            let unit = h.pick(point, sim_world);
            self.set_under_mouse(unit.map_or(-1, |unit| unit.id), sim_world);
            if h.in_view(point) {
                let buttons = h.mouse();
                if buttons.left_pressed {
                    let player = self.current_player();
                    if self.state().placing {
                        h.place_unit(self.place_unit, player, sim_world);
                    } else {
                        h.put_down(self.move_unit, sim_world);
                        self.set_under_mouse(-1, sim_world);
                    }
                } else if buttons.right_released {
                    h.clear_ghosts(sim_world);
                    self.set_under_mouse(-1, sim_world);
                    {
                        let mut model = self.model.lock();
                        model.unit_state.placing = false;
                    }
                    h.cancel_move(self.move_unit, sim_world);
                }
            }
            h.lock_ghosts(false);
        } else if state.placing_wall {
            h.move_build(BuildTool::Wall, point, sim_world);
        } else if state.placing_gate {
            if !state.gate_held {
                h.move_build(BuildTool::Gate, point, sim_world);
            } else {
                let buttons = h.mouse();
                if !(buttons.left_released || buttons.left_down || buttons.left_pressed) {
                    {
                        let mut model = self.model.lock();
                        model.unit_state.gate_held = false;
                    }
                }
            }
        }
    }

    /// `UpdateKeys`: Delete deletes the selected units (Shift: the action's group flag).
    pub fn update_keys<H: UnitHost + ?Sized>(&self, h: &mut H, sim_world: &mut ee_sim::World) {
        if h.selected_count(sim_world) != 0 {
            if let Some(group) = h.delete_pressed() {
                h.delete_selection(group, sim_world);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeRectangle};

    /// What the tab changed or asked for. Plain reads are answered and not recorded.
    #[derive(Clone, Debug, PartialEq)]
    enum Event {
        MakeAction(UnitTool),
        Release(usize),
        PlaceWall(i32),
        PlaceGate(i32),
        PlaceUnit(i32),
        PickUp(i32),
        PutDown,
        CancelMove,
        StartBuild(BuildTool, i32, usize),
        CancelBuild(BuildTool),
        MoveBuild(BuildTool),
        HoldGate(i32),
        BuildPlayer(BuildTool),
        UnloadMedia(BuildTool),
        GateHighlights,
        PostGhost(usize, i32),
        Preview(Placing),
        ClearGhosts,
        Lock(bool),
        GameView(bool),
        Redraw,
        ClearSelection,
        DeleteSelection(bool),
    }

    const NONE: MouseButtons = MouseButtons {
        left_double: false,
        left_pressed: false,
        left_released: false,
        left_down: false,
        right_pressed: false,
        right_released: false,
        right_down: false,
    };
    const L_DOUBLE: MouseButtons = MouseButtons { left_double: true, ..NONE };
    const L_PRESSED: MouseButtons = MouseButtons { left_pressed: true, ..NONE };
    const L_RELEASED: MouseButtons = MouseButtons { left_released: true, ..NONE };
    const L_DOWN: MouseButtons = MouseButtons { left_down: true, ..NONE };
    const R_PRESSED: MouseButtons = MouseButtons { right_pressed: true, ..NONE };
    const R_RELEASED: MouseButtons = MouseButtons { right_released: true, ..NONE };
    const R_DOWN: MouseButtons = MouseButtons { right_down: true, ..NONE };

    /// A recording host: the classes, the selection, the mouse and what a pick answers.
    #[derive(Default)]
    struct Rec {
        next: usize,
        classes: Vec<i32>,
        place: Option<PlaceChoice>,
        rotations: Vec<(usize, f32)>,
        deletions: usize,
        capture: bool,
        selections: Vec<(usize, Option<GeRectangle>)>,
        cargo: Vec<i32>,
        buttons: MouseButtons,
        delete: Option<bool>,
        pick: Option<Picked>,
        log: Vec<Event>,
    }

    impl UnitHost for Rec {
        fn make_action(&mut self, tool: UnitTool, _: &mut ee_sim::World) -> usize {
            self.next += 1;
            self.log.push(Event::MakeAction(tool));
            8000 + self.next
        }
        fn release_action(&mut self, action: usize) {
            self.log.push(Event::Release(action));
        }
        fn place_wall(&mut self, _: usize, player: i32, _: &mut ee_sim::World) {
            self.log.push(Event::PlaceWall(player));
        }
        fn place_gate(&mut self, _: usize, player: i32, _: &mut ee_sim::World) {
            self.log.push(Event::PlaceGate(player));
        }
        fn place_unit(&mut self, _: usize, player: i32, _: &mut ee_sim::World) {
            self.log.push(Event::PlaceUnit(player));
        }
        fn is_moving(&mut self, _: usize) -> bool {
            false
        }
        fn pick_up(&mut self, _: usize, unit: i32, _: &mut ee_sim::World) {
            self.log.push(Event::PickUp(unit));
        }
        fn put_down(&mut self, _: usize, _: &mut ee_sim::World) {
            self.log.push(Event::PutDown);
        }
        fn cancel_move(&mut self, _: usize, _: &mut ee_sim::World) {
            self.log.push(Event::CancelMove);
        }
        fn place_choice(&mut self, _: i32, _: usize, _: &ee_sim::World) -> PlaceChoice {
            self.place.expect("a choice to answer")
        }
        fn start_build(&mut self, tool: BuildTool, player: i32, line: usize, _: &mut ee_sim::World) {
            self.log.push(Event::StartBuild(tool, player, line));
        }
        fn cancel_build(&mut self, tool: BuildTool, _: &mut ee_sim::World) {
            self.log.push(Event::CancelBuild(tool));
        }
        fn move_build(&mut self, tool: BuildTool, _: Ge2DPoint, _: &mut ee_sim::World) {
            self.log.push(Event::MoveBuild(tool));
        }
        fn hold_gate(&mut self, unit: i32, _: &mut ee_sim::World) {
            self.log.push(Event::HoldGate(unit));
        }
        fn build_player(&mut self, tool: BuildTool, _: &ee_sim::World) -> usize {
            self.log.push(Event::BuildPlayer(tool));
            0
        }
        fn unload_build_media(&mut self, tool: BuildTool, _: usize, _: &mut ee_sim::World) {
            self.log.push(Event::UnloadMedia(tool));
        }
        fn clear_gate_highlights(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::GateHighlights);
        }
        fn post_ghost(&mut self, line: usize, player_id: i32, _: &mut ee_sim::World) {
            self.log.push(Event::PostGhost(line, player_id));
        }
        fn preview(&mut self, what: Placing, _: &mut ee_sim::World) {
            self.log.push(Event::Preview(what));
        }
        fn clear_ghosts(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::ClearGhosts);
        }
        fn lock_ghosts(&mut self, lock: bool) {
            self.log.push(Event::Lock(lock));
        }
        fn set_game_view(&mut self, beside_panel: bool) {
            self.log.push(Event::GameView(beside_panel));
        }
        fn redraw(&mut self) {
            self.log.push(Event::Redraw);
        }
        fn in_view(&mut self, _: Ge2DPoint) -> bool {
            true
        }
        fn mouse(&mut self) -> MouseButtons {
            self.buttons
        }
        fn pick(&mut self, _: Ge2DPoint, _: &mut ee_sim::World) -> Option<Picked> {
            self.pick
        }
        fn delete_pressed(&mut self) -> Option<bool> {
            self.delete
        }
        fn command_press(&mut self, _: usize, at: Ge2DPoint, _: &mut ee_sim::World) -> Option<Ge3DPoint> {
            (at.x > 250.0).then_some(Ge3DPoint { x: at.x, y: at.y, z: 4.0 })
        }
        fn command_target(&mut self, at: Ge2DPoint, height: f32) -> (Option<Ge3DPoint>, f32) {
            assert_eq!(height, 4.0);
            (Some(Ge3DPoint { x: at.x, y: at.y, z: height }), 1000.)
        }
        fn rotate_units(&mut self, action: usize, angle: f32) {
            self.rotations.push((action, angle));
        }
        fn delete_at_mouse(&mut self, _: &mut ee_sim::World) {
            self.deletions += 1;
        }
        fn unit_view(&mut self) -> GeRectangle {
            GeRectangle::new(225.0, 0.0, 1024.0, 606.0)
        }
        fn selection_bounds(&mut self, rect: Option<GeRectangle>) {
            self.capture = rect.is_some();
        }
        fn select_world(&mut self, action: usize, rect: Option<GeRectangle>, _: &mut ee_sim::World) {
            self.selections.push((action, rect));
        }
        fn clear_selection(&mut self, _: &mut ee_sim::World) {
            self.log.push(Event::ClearSelection);
        }
        fn delete_selection(&mut self, group: bool, _: &mut ee_sim::World) {
            self.log.push(Event::DeleteSelection(group));
        }
        fn selected_count(&mut self, _: &ee_sim::World) -> i32 {
            self.cargo.len() as i32
        }
        fn unit_status(&mut self, _: Option<UnitHandle>, _: &ee_sim::World) -> status::UnitStatus {
            Default::default()
        }
        fn cargo_count(&mut self, carrier: i32, _: &ee_sim::World) -> i32 {
            self.cargo[carrier as usize]
        }
        fn cargo_row(&mut self, carrier: i32, index: i32, _: &ee_sim::World) -> Option<(u32, Vec<u8>)> {
            Some(((carrier * 10 + index) as u32, if carrier == 2 { b"Archer".to_vec() } else { b"Rider".to_vec() }))
        }
        fn class_count(&mut self, _: &ee_sim::World) -> i32 {
            self.classes.len() as i32
        }
        fn class(&mut self, index: i32, _: &ee_sim::World) -> Option<ClassEntry> {
            Some(ClassEntry { unit_type: index + 100, flags: self.classes[index as usize] })
        }
        fn class_row(&mut self, id: i32, _: UnitSort, _: &ee_sim::World) -> classes::ClassRow {
            classes::ClassRow { id, ..Default::default() }
        }
    }

    fn tab(r: &mut Rec, sim_world: &mut ee_sim::World) -> UnitTab {
        let mut index = 55;
        let session = Arc::new(ee_sim::world::game_hooks::SharedWorld::default());
        let u = UnitTab::new(
            r,
            crate::input::mouse_modes::UnitTools::new(),
            FormKey::from_word(2).unwrap(),
            &mut index,
            Default::default(),
            session.clone(),
            sim_world,
        );
        assert!(Arc::ptr_eq(&u.session, &session));
        u.model.lock().player_selector.reset(3);
        assert!(u.model.lock().player_selector.select(2));
        assert_eq!(index, 97);
        u
    }

    #[test]
    fn the_constructor_makes_the_controls_in_order_at_their_indexes() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        assert_eq!(u.model.lock().unit_command.slot, Some(73));
        assert_eq!((u.get_layer(), u.get_sort_mode()), (1, 0));
        assert!(!u.model.lock().cargo.shown);
        assert_eq!((u.state().layer, u.state().sort_mode, u.state().type_mode, u.under_mouse()), (2, 3, 6, -1));
    }

    #[test]
    fn unit_rotation_wraps_and_applies_each_key_on_release() {
        use RotationInput::*;
        let mut r = UnitRotation::default();
        assert_eq!(r.index(), 0);
        assert_eq!(r.yaw(), core::f32::consts::FRAC_PI_4);
        assert_eq!(r.input(Step(-1)), Some(core::f32::consts::FRAC_PI_2));
        assert_eq!(r.index(), 7);
        assert_eq!(r.input(Press(-1)), None);
        assert_eq!(r.input(Cancel), None);
        assert_eq!(r.input(Release(-1)), None);
        assert_eq!(r.input(Press(1)), None);
        assert_eq!(r.input(Release(-1)), None);
        assert_eq!(r.input(Release(1)), Some(core::f32::consts::FRAC_PI_4));
        assert_eq!(r.input(Release(1)), None);
        assert_eq!(r.input(Step(1)), Some(0.0));
        assert_eq!(r.input(Press(-1)), None);
        assert_eq!(r.input(Release(-1)), Some(core::f32::consts::FRAC_PI_4));
        assert_eq!(r.index(), 0);
    }

    #[test]
    fn scripted_filter_rows_match_their_control_ids() {
        for (slot, id) in [(56, 1000), (57, 0x3ea), (66, 0x3ee), (67, 0x3ef), (68, 0x3f0)] {
            assert_eq!(UnitFilter::at(55, slot).unwrap().id(), id);
            assert_eq!(UnitFilter::from_id(id), UnitFilter::at(55, slot));
        }
        assert_eq!(UnitFilter::at(55, 58), None);
        assert_eq!(UnitFilter::from_id(0x3f1), None);
    }

    #[test]
    fn scripted_palette_rows_follow_the_units_tab_start() {
        for (i, palette) in UnitPalette::ALL.into_iter().enumerate() {
            assert_eq!(UnitPalette::at(55, 59 + i as u32), Some(palette));
            assert_eq!(UnitPalette::from_id(0x406 + i as u32), Some(palette));
        }
        assert_eq!(UnitPalette::at(55, 58), None);
        assert_eq!(UnitPalette::at(55, 65), None);
        assert_eq!(UnitPalette::from_id(0x405), None);
    }

    #[test]
    fn palette_changes_refresh_only_the_owning_editor() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        let other = tab(&mut Rec::default(), sim_world);
        let s = EE_SCREENS_SEUN_CLASS_SELECTABLE | EE_SCREENS_SEUN_CLASS_PLAYER;
        r.classes = vec![s | EE_SCREENS_SEUN_CLASS_LAND, s | EE_SCREENS_SEUN_CLASS_SEA];
        u.refresh_unit_list(&mut r, sim_world);
        assert_eq!(u.model.lock().unit_classes.ids.as_ref(), [100]);
        u.model.lock().unit_palette = UnitPalette::Naval;
        u.refresh_unit_list(&mut r, sim_world);
        assert_eq!(u.model.lock().unit_classes.ids.as_ref(), [101]);
        assert_eq!(other.model.lock().unit_palette, UnitPalette::Land);
    }

    #[test]
    fn palettes_follow_the_original_chain() {
        let hero_air = EE_SCREENS_SEUN_CLASS_HERO | EE_SCREENS_SEUN_CLASS_AIR;
        assert!(in_palette(hero_air, EE_SCREENS_SEUN_PALETTE_HEROES));
        let air_building = EE_SCREENS_SEUN_CLASS_AIR | EE_SCREENS_SEUN_CLASS_BUILDING;
        assert!(in_palette(air_building, EE_SCREENS_SEUN_PALETTE_AIR));
        let building_land = EE_SCREENS_SEUN_CLASS_BUILDING | EE_SCREENS_SEUN_CLASS_LAND;
        assert!(in_palette(building_land, EE_SCREENS_SEUN_PALETTE_STRUCTURES));
        assert!(in_palette(EE_SCREENS_SEUN_CLASS_LAND | EE_SCREENS_SEUN_CLASS_SEA, EE_SCREENS_SEUN_PALETTE_LAND));
        assert!(in_palette(EE_SCREENS_SEUN_CLASS_SEA, EE_SCREENS_SEUN_PALETTE_NAVAL));
        assert!(in_palette(EE_SCREENS_SEUN_CLASS_SPACE, EE_SCREENS_SEUN_PALETTE_AIR));
        assert!(in_palette(0, EE_SCREENS_SEUN_PALETTE_RESOURCES));
        let s = EE_SCREENS_SEUN_CLASS_SELECTABLE;
        assert!(placeable(s | EE_SCREENS_SEUN_CLASS_GAIA, 0) && !placeable(s | EE_SCREENS_SEUN_CLASS_GAIA, 1));
        assert!(placeable(s | EE_SCREENS_SEUN_CLASS_PLAYER, 1) && !placeable(s | EE_SCREENS_SEUN_CLASS_PLAYER, 2));
        assert!(!placeable(EE_SCREENS_SEUN_CLASS_GAIA | EE_SCREENS_SEUN_CLASS_PLAYER, 0));
    }

    #[test]
    fn refresh_lists_only_on_a_change_and_selects_the_first_line() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        let s = EE_SCREENS_SEUN_CLASS_SELECTABLE | EE_SCREENS_SEUN_CLASS_PLAYER;
        r.classes =
            vec![s | EE_SCREENS_SEUN_CLASS_LAND, s | EE_SCREENS_SEUN_CLASS_SEA, s, s | EE_SCREENS_SEUN_CLASS_LAND];
        r.log.clear();
        u.refresh_unit_list(&mut r, sim_world);
        assert_eq!(u.model.lock().unit_classes.ids.as_ref(), [100, 103]);
        assert_eq!(u.model.lock().unit_classes.selected, Some(0));
        assert_eq!(r.log, [Event::Lock(true), Event::ClearGhosts, Event::Lock(false)]);
        assert_eq!((u.state().layer, u.state().sort_mode, u.state().type_mode), (1, 0, 0));
        r.log.clear();
        u.refresh_unit_list(&mut r, sim_world);
        assert!(r.log.is_empty());
        // World checked: gaia's classes, the combo hidden
        UnitFilter::World.select(&mut u.model.lock().unit_filters);
        u.refresh_unit_list(&mut r, sim_world);
        assert!(u.model.lock().unit_classes.ids.as_ref().is_empty());
        assert!(!u.model.lock().player_selector.visible);
        assert_eq!(u.current_player(), 0);
        UnitFilter::Players.select(&mut u.model.lock().unit_filters);
        for filter in UnitFilter::SORTS {
            r.log.clear();
            filter.select(&mut u.model.lock().unit_filters);
            u.refresh_unit_list(&mut r, sim_world);
            assert!(u.model.lock().player_selector.visible);
            assert_eq!(u.current_player(), 3);
        }
    }

    #[test]
    fn selecting_a_class_starts_the_right_placement() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        u.select_unit_type(&mut r, sim_world);
        assert!(!u.state().placing);
        {
            let classes = &mut u.model.lock().unit_classes;
            classes.ids = (0..5).collect();
            assert!(classes.select(4));
        }
        r.place = Some(PlaceChoice { player_id: 3, placeable: false, kind: Placing::Unit });
        u.select_unit_type(&mut r, sim_world);
        assert!(!u.state().placing);
        r.place = Some(PlaceChoice { player_id: 3, placeable: true, kind: Placing::Wall });
        r.log.clear();
        u.select_unit_type(&mut r, sim_world);
        assert!(u.state().placing && u.state().placing_wall && !u.state().placing_gate);
        assert_eq!(r.log, [Event::ClearGhosts, Event::StartBuild(BuildTool::Wall, 3, 4), Event::PostGhost(4, 3)]);
        // a gate next: the wall tool cancelled first
        r.place = Some(PlaceChoice { player_id: 3, placeable: true, kind: Placing::Gate });
        r.log.clear();
        u.select_unit_type(&mut r, sim_world);
        assert_eq!(
            r.log,
            [
                Event::CancelBuild(BuildTool::Wall),
                Event::ClearGhosts,
                Event::StartBuild(BuildTool::Gate, 3, 4),
                Event::PostGhost(4, 3),
            ]
        );
        assert!(u.state().placing_gate && !u.state().placing_wall && !u.state().gate_held);
        u.end_gate(&mut r, sim_world);
        assert!(!u.state().placing && !u.state().placing_gate);
    }

    #[test]
    fn the_cargo_keeps_its_line_or_takes_the_last() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        r.cargo = vec![2, 0, 1];
        u.show_cargo(true);
        u.update_selection(&mut r, sim_world);
        {
            let cargo = &mut u.model.lock().cargo;
            assert!(cargo.shown);
            assert_eq!(cargo.ids.as_ref(), [20, 0, 1]);
            assert_eq!(cargo.selected_id(), Some(20));
            cargo.select(2);
        }
        r.cargo = vec![2];
        u.update_selection(&mut r, sim_world);
        assert_eq!(u.model.lock().cargo.selected_id(), Some(1));
        r.cargo.clear();
        u.update_selection(&mut r, sim_world);
        assert_eq!(u.model.lock().cargo.selected, None);
    }

    #[test]
    fn the_tools_cancel_reads_the_player_ends_then_unloads() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        r.log.clear();
        u.cancel_gate(&mut r, sim_world);
        assert_eq!(
            r.log,
            [
                Event::BuildPlayer(BuildTool::Gate),
                Event::ClearGhosts,
                Event::GateHighlights,
                Event::UnloadMedia(BuildTool::Gate),
            ]
        );
        r.log.clear();
        u.cancel_wall(&mut r, sim_world);
        assert_eq!(
            r.log,
            [Event::BuildPlayer(BuildTool::Wall), Event::ClearGhosts, Event::UnloadMedia(BuildTool::Wall)]
        );
    }

    #[test]
    fn clicks_and_lassos_release_once_and_leaving_cancels_the_gesture() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        let mut move_to = |host: &mut Rec, buttons, x, y| {
            host.buttons = buttons;
            u.mouse_move(host, x, y, sim_world);
        };
        move_to(&mut r, L_PRESSED, 300.0, 80.0);
        assert!(r.capture);
        move_to(&mut r, L_RELEASED, 301.0, 81.0);
        assert!(!r.capture);
        assert_eq!(r.selections, [(u.mouse_click, None)]);
        move_to(&mut r, L_PRESSED, 300.0, 80.0);
        move_to(&mut r, L_DOWN, 100.0, 700.0);
        assert!(u.model.lock().unit_selection.outline().is_some());
        move_to(&mut r, L_RELEASED, 100.0, 700.0);
        assert_eq!(r.selections[1].0, u.lasso);
        assert_eq!(r.selections[1].1.unwrap().left, 225.0);
        move_to(&mut r, L_PRESSED, 300.0, 80.0);
        u.leave(&mut r, sim_world);
        assert!(!r.capture);
        assert_eq!(r.selections.len(), 2);
    }

    #[test]
    fn right_click_deletes_but_turning_and_losing_capture_do_not() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        let mut move_to = |host: &mut Rec, buttons, x| {
            host.buttons = buttons;
            u.mouse_move(host, x, 100., sim_world);
        };
        move_to(&mut r, R_PRESSED, 240.);
        assert!(!u.model.lock().unit_command.active);
        move_to(&mut r, R_PRESSED, 300.);
        move_to(&mut r, R_RELEASED, 301.);
        assert_eq!(r.deletions, 1);
        move_to(&mut r, R_PRESSED, 300.);
        move_to(&mut r, R_DOWN, 335.);
        assert_eq!(r.rotations[0].0, u.rotate_units);
        assert_eq!(Some(r.rotations[0].1), u.model.lock().unit_command.facing);
        move_to(&mut r, R_DOWN, 335.);
        move_to(&mut r, R_RELEASED, 301.);
        assert_eq!(r.rotations.len(), 1);
        assert_eq!(u.model.lock().unit_command.facing, None);
        move_to(&mut r, R_PRESSED, 300.);
        move_to(&mut r, NONE, 300.);
        assert!(!u.model.lock().unit_command.active);
        move_to(&mut r, R_PRESSED, 300.);
        u.leave(&mut r, sim_world);
        assert!(!u.model.lock().unit_command.active);
        assert_eq!(r.deletions, 1);
    }

    #[test]
    fn the_mouse_places_cancels_and_holds_gates() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        r.pick = Some(Picked { id: 77, gate: true });
        r.buttons = L_DOUBLE;
        u.mouse_move(&mut r, 300.0, 200.0, sim_world);
        assert!(u.state().placing && u.state().placing_gate && u.state().gate_held);
        assert_eq!(r.log.last(), Some(&Event::HoldGate(77)));
        r.buttons = L_DOWN;
        u.mouse_move(&mut r, 300.0, 200.0, sim_world);
        assert!(u.state().gate_held);
        r.buttons = NONE;
        u.mouse_move(&mut r, 300.0, 200.0, sim_world);
        assert!(!u.state().gate_held);
        u.end_gate(&mut r, sim_world);
        // placing a unit: the unit under the mouse tracked, a right release cancels
        u.model.lock().unit_state.placing = true;
        r.buttons = L_PRESSED;
        r.log.clear();
        u.mouse_move(&mut r, 300.0, 200.0, sim_world);
        assert_eq!(u.under_mouse(), 77);
        assert_eq!(r.log, [Event::Lock(true), Event::PlaceUnit(3), Event::Lock(false)]);
        r.buttons = R_RELEASED;
        u.mouse_move(&mut r, 300.0, 200.0, sim_world);
        assert!(!u.state().placing);
        assert_eq!(u.under_mouse(), -1);
    }

    #[test]
    fn placement_snapshot_retains_transport_id_and_clears_on_leave() {
        let sim_world = &mut ee_sim::World::new();
        fn shared<T: Send + Sync>() {}
        shared::<UnitTab>();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        u.set_under_mouse(73, sim_world);
        assert_eq!(u.under_mouse(), 73);
        u.leave(&mut r, sim_world);
        assert_eq!(u.under_mouse(), -1);
    }

    #[test]
    fn the_destructor_releases_everything_once() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        r.log.clear();
        u.destroy(&mut r);
        assert_eq!(r.log, (8001..=8007).map(Event::Release).collect::<Vec<_>>());
    }

    #[test]
    fn delete_removes_the_selection_and_shift_its_groups() {
        let sim_world = &mut ee_sim::World::new();
        let mut r = Rec::default();
        let u = tab(&mut r, sim_world);
        r.log.clear();
        r.delete = Some(true);
        u.update_keys(&mut r, sim_world);
        assert!(r.log.is_empty(), "nothing is selected");
        r.cargo = vec![0];
        u.update_keys(&mut r, sim_world);
        r.delete = Some(false);
        u.update_keys(&mut r, sim_world);
        r.delete = None;
        u.update_keys(&mut r, sim_world);
        assert_eq!(r.log, [Event::DeleteSelection(true), Event::DeleteSelection(false)]);
    }
}
