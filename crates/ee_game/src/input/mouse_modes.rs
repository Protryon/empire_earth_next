//! The main game form's mouse modes (`EEUIFMainGame::UpdateMouse`'s test for the interface state, the original's
//! `EEModeNormal` .. `EEModeConvert` in `EEUIFMGStatusButton.cpp`'s range) and the wall and gate placements' mouse
//! (`EEUIBuildWall::Update`, `EEUIBuildGate::Update`), over the main game form's host ([`MouseHost`]): the airport and
//! rally targets, attack ground, building placement, flares, garrison, unload, heal, convert, calamities, the normal
//! mode's selection and command starts, the camera mode.
//!
//! Every read and call on the form and the world is one method, asked where the original asked it; the reads the
//! original repeats (the mouse buttons, the shift key) are pure and read once per decision. The host holds the picked
//! unit ([`MouseHost::pick`], released by [`FormHost::release_picked`]), the first selected unit
//! ([`MouseHost::hold_first`]) and the pointed tile ([`MouseHost::point`]). The wall and gate placements (the game
//! form's and the scenario editor's, whose `Build` and `Cancel` differ) come back here with the placement's members as
//! a record (reached by address and read afresh around every call) over a call of its own (its placement held by the
//! host).

use core::cell::Cell;

use crate::hud::hud_ctl::EeScreensPoint;
use crate::hud::main_form::*;
use ee_base::math::types::Ge2DPoint;
use ee_base::math::um::floor;
use ee_sim::World;
use std::sync::{Arc, Mutex};

/// A mouse button this frame. A complete tap between two frames sets both edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub pressed: bool,
    pub held: bool,
    pub released: bool,
}

impl ButtonState {
    fn down(self) -> bool {
        self.pressed || self.held
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseButtons {
    pub left: ButtonState,
    pub right: ButtonState,
}

impl MouseButtons {
    fn any_pressed(self) -> bool {
        self.left.pressed || self.right.pressed
    }
    fn any_released(self) -> bool {
        self.left.released || self.right.released
    }
}

/// A key the input knows (`gISKeyboard->GetEntity`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyState {
    pub held: bool,
    pub just_pressed: bool,
}

/// `EEGetFirstSelectedUnit(first)`: its answer, and whether it gave a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirstSelected {
    pub found: bool,
    pub present: bool,
}

/// `EECanConvert` of one selected unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversionCheck {
    pub converts: bool,
    pub in_range: bool,
}

/// The unit an order's marker is shown on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderTarget {
    Ground,
    Picked,
    /// The picked unit's complex unit.
    PickedComplex,
}

/// The mouse, the picked and first selected units, the ghosts and the orders, over the form's own host.
pub trait MouseHost: FormHost {
    // ---- the mouse and the keys

    /// `GetIsMouseCaptured()`.
    fn mode_captured(&mut self) -> bool {
        self.mouse_captured()
    }
    /// `GetMouseLocation()` and `mMouseModes[mUIState]`.
    fn mouse_and_mode(&mut self) -> ([f32; 2], MouseMode);
    fn buttons(&mut self) -> MouseButtons;
    /// The shift key's `GetValue()`.
    fn shift(&mut self) -> i32;
    /// `gISKeyboard->GetEntity(code)`.
    fn key(&mut self, code: u32) -> Option<KeyState>;
    /// `gMouse->mPointer = pointer`.
    fn set_pointer(&mut self, pointer: i32);
    /// `UIForm::UpdateMouse`, `UIForm::UpdateKeyboard`: their results.
    fn update_controls(&mut self, world: &mut World) -> i64;
    fn update_shortcuts(&mut self, world: &mut World) -> i64;

    // ---- the view and the map

    /// `gViewport`'s view rectangle contains the location.
    fn in_view(&mut self, at: [f32; 2]) -> bool;
    /// The rasterizer's viewport of `gScreenIndex` contains the location.
    fn in_screen_view(&mut self, at: [f32; 2]) -> bool;
    /// `IsInGameView(at)`.
    fn in_game_view(&mut self, at: [f32; 2]) -> bool;
    /// `EEPointUnitOrTile(at, tile, point, true)`: found, the point (from (0, 0, 0)). The tile is held.
    fn point(&mut self, at: [f32; 2], world: &mut World) -> (bool, [f32; 3]);
    /// `EEPointUnitOrTileXY(at, ...)`: found, the tile (from (-10000, -10000)).
    fn point_tile(&mut self, at: [f32; 2], world: &mut World) -> (bool, [i64; 2]);
    /// The held tile's `IsSeenBy(the current player)`.
    fn tile_seen(&mut self, world: &mut World) -> bool;

    // ---- the picked unit

    /// `gUnitPicker.PickUnit(at, 0)`, held: whether a unit was picked.
    fn pick(&mut self, at: [f32; 2], world: &mut World) -> bool;
    /// `mUnitID`.
    fn picked_id(&mut self, world: &mut World) -> i32;
    /// Another player's unit, the current player's enemy, seen (`EEIsSeenBy(unit, player, true)`).
    fn picked_hostile_seen(&mut self, world: &mut World) -> bool;
    /// Its class's `mFamily`.
    fn picked_family(&mut self, world: &mut World) -> i64;
    fn picked_can_be_attacked(&mut self, world: &mut World) -> bool;
    fn picked_is_wall(&mut self, world: &mut World) -> bool;
    fn picked_position(&mut self, world: &mut World) -> [i64; 2];
    fn picked_has_complex(&mut self, world: &mut World) -> bool;
    /// Its complex unit's `mIsBuilt`.
    fn picked_built(&mut self, world: &mut World) -> bool;
    /// Its complex unit has a garrison capacity.
    fn picked_garrisons(&mut self, world: &mut World) -> bool;
    /// Its complex unit's capacity is not its `mGarrisonCount`.
    fn picked_has_room(&mut self, world: &mut World) -> bool;
    /// The first unit's wonder set holds its complex unit's type.
    fn picked_in_wonder_set(&mut self, world: &mut World) -> bool;
    /// The first unit's complex unit has the same player.
    fn picked_same_player(&mut self, world: &mut World) -> bool;
    /// `EEDamageFactor(family, column)`.
    fn damage_factor(&mut self, family: i64, column: i64, world: &mut World) -> f32;

    // ---- the first selected unit

    /// `EEGetFirstSelectedUnit(first)`, held.
    fn hold_first(&mut self, world: &mut World) -> FirstSelected;
    /// The selected group's `GetFirstUnit()`, held: it exists.
    fn hold_first_of_group(&mut self, world: &mut World) -> bool;
    /// `mHitPoints > 0`.
    fn first_alive(&mut self, world: &mut World) -> bool;
    fn first_has_complex(&mut self, world: &mut World) -> bool;
    /// The point is not nearer than its class's `mMinRange`.
    fn first_in_range(&mut self, point: [f32; 3], world: &mut World) -> bool;
    /// Its class's `mCanSetRallyPoint`.
    fn first_can_rally(&mut self, world: &mut World) -> bool;
    /// `mUnitID == mCalamity->mCasterID`.
    fn first_is_caster(&mut self, world: &mut World) -> bool;
    /// `EECanConvert(the selected group's unit, the picked unit's complex unit, in_range)`.
    fn can_convert(&mut self, unit: u32, in_range: bool, world: &mut World) -> ConversionCheck;

    // ---- the orders (`ProcessLocalUserInput`)

    /// The airport command `command` at `at` on the unit `target` (-1 none), queued.
    fn send_airport(&mut self, command: AirportCommand, at: [f32; 2], target: i32, queued: bool);
    fn send_attack_ground(&mut self, at: [f32; 2]);
    /// Load the first unit's complex unit into the picked unit.
    fn send_load_garrison(&mut self, world: &mut World);
    /// Unload the first unit at the tile.
    fn send_unload(&mut self, tile: [i64; 2], world: &mut World);
    /// Heal the picked unit's complex unit.
    fn send_heal(&mut self, world: &mut World);
    /// Attack (convert) it.
    fn send_convert(&mut self, queued: bool, world: &mut World);
    /// The first unit's rally goal at `at` on the unit `target` (-1 none).
    fn send_rally(&mut self, at: [f32; 2], target: i32, queued: bool, world: &mut World);
    fn send_flare(&mut self, tile: [i64; 2]);
    /// `EEOrderAtCursor(at, unit)`: the order's marker.
    fn show_order(&mut self, at: [f32; 2], target: OrderTarget, world: &mut World);
    /// The current player's `mEvents.AddEvent(tile, 2, player, message, false)`.
    fn add_event(&mut self, tile: [i64; 2], message: i32, world: &mut World);

    // ---- the ghosts, the building and the calamity

    /// `EEPreviewPlacement(GetMouseLocation())`.
    fn preview_ghosts(&mut self, world: &mut World);
    /// `gWorld.GetNumGhostUnits()`.
    fn ghost_count(&mut self, world: &mut World) -> u32;
    fn ghost_can_place(&mut self, ghost: u32, world: &mut World) -> bool;
    fn ghost_type(&mut self, ghost: u32, world: &mut World) -> u32;
    fn ghost_tile(&mut self, ghost: u32, world: &mut World) -> [i64; 2];
    /// `mBuild->mIsQueued = queued`, then `mBuild->Build(at)`.
    fn build(&mut self, queued: bool, at: [f32; 2], world: &mut World);
    /// `mCalamity->Check(at)`: 0 it can be cast, 1 and 2 why not.
    fn check_calamity(&mut self, at: [f32; 2], world: &mut World) -> i32;
    /// `EEMakeCalamityEffect(point, the picked unit)`.
    fn show_calamity_effect(&mut self, point: [f32; 3], world: &mut World);

    // ---- the form

    /// `SetUIState(state)`.
    fn switch_ui_state(&mut self, state: i64, world: &mut World);
    /// The placement's `Cancel()`.
    fn cancel_placement(&mut self, world: &mut World);
    /// `GetEntityGroup(group)->GetIsEnabled()`.
    fn entity_group_enabled(&mut self, group: i64) -> bool;
    /// `SetEntityGroup(group)`.
    fn select_entity_group(&mut self, group: i64, world: &mut World);
    /// The camera's `ClearUnitA()` and `ClearUnitB()`.
    fn clear_camera_targets(&mut self, world: &mut World);
    /// The camera's `Follow(NULL, false, 1, 0, 0)`.
    fn stop_following(&mut self, world: &mut World);
    /// The unit hack's update, `Fn157269(at)` and `PlaceUnit(at)`.
    fn update_unit_hack(&mut self, at: [f32; 2], world: &mut World);
    fn point_unit_hack(&mut self, at: [f32; 2]);
    fn place_unit_hack(&mut self, at: [f32; 2], world: &mut World);
    /// `StartSelection` of the select-units control, `StartCommand` of the command-units one. They read the mouse
    /// themselves.
    fn start_selection(&mut self, world: &mut World);
    fn start_command(&mut self, world: &mut World);

    // ---- the wall and gate placements

    /// The form's `mBuildWall.Update(GetMouseLocation())`, back in [`wall_update`] over a call of its own.
    fn update_wall(&mut self, world: &mut World);
    /// The form's `mBuildGate.Update(GetMouseLocation())`, back in [`gate_update`].
    fn update_gate(&mut self, world: &mut World);
    /// The placement's `Build()`: the scenario editor's builds its own way.
    fn build_wall(&mut self, world: &mut World);
    /// The placement's `Build(at, direction)`.
    fn build_gate(&mut self, at: [f32; 2], direction: i64, world: &mut World);
    /// The gate placement's `ClearGhostUnits()`.
    fn clear_gate_ghosts(&mut self, world: &mut World);
    /// `EEGhostUnit::CreateGate` of the placement's class and player, then `PreviewGate(at, direction)`: the
    /// direction it takes.
    fn preview_gate(&mut self, at: [f32; 2], direction: i64, world: &mut World) -> i64;

    // ---- the cinematic

    /// The end-cinematic event posted.
    fn end_cinematic(&mut self);
    /// The scenario manager's pending cinematic exit.
    fn cinematic_ending(&mut self, world: &mut World) -> bool;
    /// The pause screen event posted.
    fn pause_cinematic(&mut self);
    /// `PostScreenShot(-1, true, false)`.
    fn take_screenshot(&mut self);
}

/// The cinematic's keys (DirectInput's codes: `kKeyEscape`, `kKeyF1`, `kKeyF3`, `kKeyF9`).
pub const EE_SCREENS_MF_KEY_ESCAPE: u32 = 0x01;
pub const EE_SCREENS_MF_KEY_F1: u32 = 0x3b;
pub const EE_SCREENS_MF_KEY_F3: u32 = 0x3d;
pub const EE_SCREENS_MF_KEY_F9: u32 = 0x43;

/// What the mouse does in an interface state (`mMouseModes[state]`), in the original's table order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseMode {
    #[default]
    Normal,
    BomberRally,
    FighterRally,
    AtomicBomberRally,
    Build,
    Rally,
    Unload,
    Garrison,
    Calamity,
    Wall,
    Gate,
    TimedAtomicBomberRally,
    TimedBomberRally,
    TimedFighterRally,
    TimedRally,
    Camera,
    Heal,
    None,
    Flare,
    AttackGround,
    ParatrooperRally,
    Convert,
}

/// What the keyboard does in an interface state (`mKeyboardModes[state]`). The original had two tests that take no
/// key; the constructor gives each to its own states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardMode {
    /// `EEModeKeyboardNone`: the form's keys.
    #[default]
    Form,
    /// `EEFn27C0B4B`, the camera mode's: the form's keys too.
    Nothing,
    Cinematic,
}

/// `kUnitTypeFarm`, `kUnitTypeRoboticFarm` (the build mode's farms may overlap when several are placed).
pub const EE_SCREENS_MF_TYPE_FARM: u32 = 0x2a;
pub const EE_SCREENS_MF_TYPE_ROBOTIC_FARM: u32 = 0x33a;

/// The pointer shapes the modes set (`gMouse->mPointer`).
const EE_SCREENS_MM_PTR_NORMAL: i32 = 0;
const EE_SCREENS_MM_PTR_ATTACK: i32 = 1;
const EE_SCREENS_MM_PTR_NO_RANGE: i32 = 3;
const EE_SCREENS_MM_PTR_UNSEEN: i32 = 7;
const EE_SCREENS_MM_PTR_CONVERT: i32 = 10;
const EE_SCREENS_MM_PTR_CALAMITY: i32 = 0xd;
const EE_SCREENS_MM_PTR_CALAMITY_1: i32 = 0xe;
const EE_SCREENS_MM_PTR_TARGET: i32 = 0xf;
const EE_SCREENS_MM_PTR_CONVERT_RANGE: i32 = 0x10;
const EE_SCREENS_MM_PTR_CALAMITY_2: i32 = 0x11;
const EE_SCREENS_MM_PTR_HEAL: i32 = 0x12;
const EE_SCREENS_MM_PTR_CANNOT: i32 = 0x13;
const EE_SCREENS_MM_PTR_FLARE: i32 = 0x16;

/// The events the refusals add (the language's 0x7c3a "cannot garrison here", 0x7c41 "nothing to garrison in",
/// 0x7c3b "nothing to unload").
const EE_SCREENS_MM_EVENT_GARRISON_FULL: i32 = 0x7c3a;
const EE_SCREENS_MM_EVENT_GARRISON_NONE: i32 = 0x7c41;
const EE_SCREENS_MM_EVENT_UNLOAD_NONE: i32 = 0x7c3b;

/// `EEUIBuildWall` (the C++ name is a typedef of this record; UI lane round 16: the class and its vtable gone): placing
/// (0 no start, 1 dragging), the tile centres, the wall's technology and player; `editor` the scenario editor's
/// placement (the original's `EESEUIBuildWall`, whose Cancel and Build were its own).
/// cbindgen:field-names=[mState, mStart, mEnd, mTechnology, mPlayer, mEditor]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensBuildWallFields {
    pub state: u32,
    pub start: EeScreensPoint,
    pub end: EeScreensPoint,
    pub technology: i32,
    pub player: i32,
    pub editor: bool,
}

/// `EEUIBuildGate` (a typedef of this record, as the wall's): the gate's class, the tile of the last build, the
/// technology, the highlighted walls' type, the gate's direction, the player; `editor` the scenario editor's
/// (`EESEUIBuildGate`).
/// cbindgen:field-names=[mUnitClass, mTileX, mTileY, mTechnology, mWallType, mDirection, mPlayer, mEditor]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeScreensBuildGateFields {
    pub unit_class: usize,
    pub tile_x: i32,
    pub tile_y: i32,
    pub technology: i32,
    pub wall_type: i32,
    pub direction: i32,
    pub player: i32,
    pub editor: bool,
}

/// A tool may remain in use while a nested UI callback closes its tab.
/// Read a snapshot before calling a host. Only local edits take the lock.
#[derive(Clone, Debug)]
pub struct Placement<T> {
    editor_tab: Option<usize>,
    state: Arc<Mutex<T>>,
}

impl<T: Copy> Placement<T> {
    pub(crate) fn new(value: T) -> Self {
        Self { editor_tab: None, state: Arc::new(Mutex::new(value)) }
    }

    pub(crate) fn snapshot(&self) -> T {
        *self.state.lock().unwrap()
    }

    pub(crate) fn get<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        read(&self.snapshot())
    }

    pub(crate) fn set(&self, edit: impl FnOnce(&mut T)) {
        edit(&mut self.state.lock().unwrap());
    }

    pub(crate) fn editor_tab(&self) -> Option<usize> {
        self.editor_tab
    }
}

#[derive(Clone)]
pub(crate) struct EeScreensSeUnitParts {
    pub wall: Placement<EeScreensBuildWallFields>,
    pub gate: Placement<EeScreensBuildGateFields>,
}

/// Owns the registration passed to a Units group during editor construction.
/// Only the last group reference releases it, including when a new group
/// replaces a previous one before the explicit remove operation.
pub(crate) struct UnitPartsOwner(usize);

impl UnitPartsOwner {
    pub(crate) fn take(id: usize) -> Self {
        Self(id)
    }

    pub(crate) fn id(&self) -> usize {
        self.0
    }
}

impl Drop for UnitPartsOwner {
    fn drop(&mut self) {
        let tools = EDITOR_TOOLS.lock().unwrap().remove(&self.0);
        drop(tools);
    }
}

static EDITOR_TOOLS: Mutex<std::collections::BTreeMap<usize, EeScreensSeUnitParts>> =
    Mutex::new(std::collections::BTreeMap::new());

impl EeScreensSeUnitParts {
    pub(crate) fn register() -> usize {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut wall = Placement::new(EeScreensBuildWallFields::new(true));
        let mut gate = Placement::new(EeScreensBuildGateFields::new(true));
        wall.editor_tab = Some(id);
        gate.editor_tab = Some(id);
        EDITOR_TOOLS.lock().unwrap().insert(id, Self { wall, gate });
        id
    }

    pub(crate) fn lookup(id: usize) -> Option<Self> {
        EDITOR_TOOLS.lock().unwrap().get(&id).cloned()
    }
}

/// `kTechNone`: the placements' technology until one is started.
pub const EE_SCREENS_PLACEMENT_TECH_NONE: i32 = 100_000;

impl EeScreensBuildWallFields {
    /// `EEUIBuildWall()`: no start, no points (-99, -99), no technology.
    pub const fn new(editor: bool) -> Self {
        let none = EeScreensPoint { x: -99.0, y: -99.0 };
        Self { state: 0, start: none, end: none, technology: EE_SCREENS_PLACEMENT_TECH_NONE, player: 0, editor }
    }
}

impl EeScreensBuildGateFields {
    /// `EEUIBuildGate()`: no class, no tile (-99), facing 2, no technology.
    pub const fn new(editor: bool) -> Self {
        Self {
            unit_class: 0,
            tile_x: -99,
            tile_y: -99,
            technology: EE_SCREENS_PLACEMENT_TECH_NONE,
            wall_type: 0,
            direction: 2,
            player: 0,
            editor,
        }
    }
}

thread_local! {
    /// The airport commands' and the rally point's shift state (0x5652f0, 0x5652f1; the UI thread's).
    static AIRPORT_SHIFT: Cell<bool> = const { Cell::new(false) };
    static RALLY_SHIFT: Cell<bool> = const { Cell::new(false) };
}

/// The airport queue stores these command numbers. The attack preview
/// derives its damage column from the same command as the eventual send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirportCommand {
    Fighter = 8,
    Bomber = 9,
    AtomicBomber = 10,
    TimedAtomicBomber = 12,
    TimedBomber = 13,
    TimedFighter = 14,
    TimedRally = 15,
    Paratrooper = 20,
}

impl AirportCommand {
    fn damage_column(self) -> Option<i64> {
        match self {
            Self::TimedRally => None,
            Self::Fighter | Self::TimedFighter => Some(0xc),
            Self::Bomber | Self::AtomicBomber | Self::TimedAtomicBomber | Self::TimedBomber | Self::Paratrooper => {
                Some(0)
            }
        }
    }
}

/// The mouse at `at` in the form's interface state's mode (`mMouseTests[mUIState]`).
pub fn mouse(h: &mut impl MouseHost, mode: MouseMode, at: [f32; 2], world: &mut World) {
    let m = Modes { at };
    match mode {
        MouseMode::Normal => m.normal(h, world),
        MouseMode::BomberRally => m.airport(h, AirportCommand::Bomber, world),
        MouseMode::FighterRally => m.airport(h, AirportCommand::Fighter, world),
        MouseMode::AtomicBomberRally => m.airport(h, AirportCommand::AtomicBomber, world),
        MouseMode::Build => m.build(h, world),
        MouseMode::Rally => m.rally(h, world),
        MouseMode::Unload => m.unload(h, world),
        MouseMode::Garrison => m.garrison(h, world),
        MouseMode::Calamity => m.calamity(h, world),
        MouseMode::Wall => {
            h.set_cursor_locked(true);
            if !h.mode_captured() {
                h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
                h.update_wall(world);
            }
        }
        MouseMode::Gate => {
            h.set_cursor_locked(true);
            if !h.mode_captured() {
                h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
                h.update_gate(world);
            }
        }
        MouseMode::TimedAtomicBomberRally => m.airport(h, AirportCommand::TimedAtomicBomber, world),
        MouseMode::TimedBomberRally => m.airport(h, AirportCommand::TimedBomber, world),
        MouseMode::TimedFighterRally => m.airport(h, AirportCommand::TimedFighter, world),
        MouseMode::TimedRally => m.airport(h, AirportCommand::TimedRally, world),
        MouseMode::Camera => m.camera(h, world),
        MouseMode::Heal => m.heal(h, world),
        MouseMode::None => {}
        MouseMode::Flare => m.flare(h, world),
        MouseMode::AttackGround => m.attack_ground(h, world),
        MouseMode::ParatrooperRally => m.airport(h, AirportCommand::Paratrooper, world),
        MouseMode::Convert => m.convert(h, world),
    }
}

/// `EEUIFMainGame::UpdateMouse` (0x2712b8): the unit hack, the form's controls, then the interface state's mode
/// (read after the controls ran: a button may change the state); the last `UpdateMouse` result (the modes answer 0).
pub fn update_mouse(h: &mut impl MouseHost, world: &mut World) -> i64 {
    h.set_b5f0(false);
    if h.ui_state() == EE_SCREENS_MF_STATE_NO_SCROLL {
        return 0;
    }
    let (at, _) = h.mouse_and_mode();
    h.update_unit_hack(at, world);
    if h.mouse_captured() {
        return h.update_controls(world);
    }
    let result = h.update_controls(world);
    if h.mouse_captured() {
        return result;
    }
    let (at, mode) = h.mouse_and_mode();
    mouse(h, mode, at, world);
    0
}

/// `EEUIFMainGame::UpdateKeyboard` (0x271290) in the keyboard mode `mode` (`mKeyboardModes[mUIState]`): the mode's
/// keys, else the form's (`UIForm::UpdateKeyboard`'s result; 0 when the mode took the keys).
pub fn update_keyboard(h: &mut impl MouseHost, mode: KeyboardMode, world: &mut World) -> i64 {
    match mode {
        KeyboardMode::Cinematic => {
            cinematic_keys(h, world);
            0
        }
        KeyboardMode::Form | KeyboardMode::Nothing => h.update_shortcuts(world),
    }
}

/// `EEModeKeyboardCinematic` (0x27115c): Escape or F1 ends the cinematic (unless the game is paused), else F3 pauses
/// (unless the cinematic is ending), else F9 takes a screenshot; it always takes the keys.
fn cinematic_keys(h: &mut impl MouseHost, world: &mut World) {
    let just = |key: Option<KeyState>| key.is_some_and(|k| k.just_pressed);
    let down = |key: Option<KeyState>| key.is_some_and(|k| k.held && k.just_pressed);
    if (down(h.key(EE_SCREENS_MF_KEY_ESCAPE)) || down(h.key(EE_SCREENS_MF_KEY_F1))) && !h.game_paused() {
        h.end_cinematic();
    } else if just(h.key(EE_SCREENS_MF_KEY_F3)) && !h.cinematic_ending(world) {
        h.pause_cinematic();
    } else if just(h.key(EE_SCREENS_MF_KEY_F9)) {
        h.take_screenshot();
    }
}

/// The mouse location of one call.
struct Modes {
    at: [f32; 2],
}

impl Modes {
    /// The mode's end: the normal state, the cursor free.
    fn leave(&self, h: &mut impl MouseHost, world: &mut World) {
        h.switch_ui_state(0, world);
        h.set_cursor_locked(false);
    }

    /// The end of the modes that also put the pointer back, before the cursor is free.
    fn leave_with_pointer(&self, h: &mut impl MouseHost, world: &mut World) {
        h.switch_ui_state(0, world);
        h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
        h.set_cursor_locked(false);
    }

    /// Target a unit or a point. Holding Shift keeps the current mode.
    fn airport(&self, h: &mut impl MouseHost, command: AirportCommand, world: &mut World) {
        let mut target = -1;
        h.set_cursor_locked(true);
        if h.mode_captured() || !h.in_view(self.at) {
            h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
            return;
        }
        let shift = h.shift() > 0;
        h.set_pointer(EE_SCREENS_MM_PTR_TARGET);
        let (_, [x, y, _]) = h.point(self.at, world);
        if let Some(damage_column) = command.damage_column() {
            if h.pick(self.at, world) {
                target = h.picked_id(world);
                if h.picked_hostile_seen(world) {
                    let family = h.picked_family(world);
                    if h.picked_can_be_attacked(world) && h.damage_factor(family, damage_column, world) > 0.0 {
                        h.set_pointer(EE_SCREENS_MM_PTR_ATTACK);
                    }
                }
                h.release_picked(world);
            }
        }
        let b = h.buttons();
        if !b.left.pressed && !b.right.released {
            if shift || !AIRPORT_SHIFT.with(Cell::get) {
                return;
            }
            AIRPORT_SHIFT.with(|s| s.set(false));
        } else {
            AIRPORT_SHIFT.with(|s| s.set(shift));
            h.send_airport(command, [x, y], target, shift);
            if shift {
                return;
            }
        }
        self.leave(h, world);
        h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
    }

    /// `EEModeAttackGround` (0x26ff0c): the range cursor, then an attack-ground order (and the calamity effect) at
    /// the clicked point.
    fn attack_ground(&self, h: &mut impl MouseHost, world: &mut World) {
        if h.mode_captured() {
            return;
        }
        if !h.buttons().any_pressed() {
            let (found, point) = h.point(self.at, world);
            if found {
                let pointer = if !h.tile_seen(world) {
                    EE_SCREENS_MM_PTR_UNSEEN
                } else if !h.hold_first(world).found {
                    EE_SCREENS_MM_PTR_NORMAL
                } else if h.first_in_range(point, world) {
                    EE_SCREENS_MM_PTR_ATTACK
                } else {
                    EE_SCREENS_MM_PTR_NO_RANGE
                };
                h.set_pointer(pointer);
            }
            return;
        }
        let (found, point) = h.point(self.at, world);
        if !found || !h.tile_seen(world) {
            return;
        }
        let picked = h.pick(self.at, world);
        if h.hold_first(world).found {
            if h.first_in_range(point, world) {
                h.send_attack_ground([point[0], point[1]]);
            }
            h.show_calamity_effect(point, world);
        }
        self.leave_with_pointer(h, world);
        if picked {
            h.release_picked(world);
        }
    }

    /// `EEModeBuild` (0x27012b): the building's ghost at the mouse, placed on a left release when every ghost can
    /// be placed (a lone farm too; several farms may overlap); Shift queues and keeps the mode; a right release
    /// cancels.
    fn build(&self, h: &mut impl MouseHost, world: &mut World) {
        if h.mode_captured() {
            return;
        }
        h.preview_ghosts(world);
        h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
        // A complete tap between frames sets both edges. Treat a single-button tap
        // as its release. Keep the usual drag/cancel priority for mixed buttons.
        const TAP: ButtonState = ButtonState { pressed: true, held: false, released: true };
        const RELEASE: ButtonState = ButtonState { pressed: false, held: false, released: true };
        const IDLE: ButtonState = ButtonState { pressed: false, held: false, released: false };
        let mut b = h.buttons();
        match (b.left, b.right) {
            (TAP, IDLE) => b.left = RELEASE,
            (IDLE, TAP) => b.right = RELEASE,
            _ => {}
        }
        if b.left.down() {
            return;
        }
        if b.left.released {
            h.lock_ghosts();
            let count = h.ghost_count(world);
            let blocked = (0..count).any(|i| {
                let ty = h.ghost_type(i, world);
                let farm = ty == EE_SCREENS_MF_TYPE_FARM || ty == EE_SCREENS_MF_TYPE_ROBOTIC_FARM;
                !h.ghost_can_place(i, world) && (farm && count == 1 || !farm)
            });
            if !blocked {
                let shift = h.shift();
                let [x, y] = h.ghost_tile(0, world);
                h.build(shift > 0, [x as i32 as f32, y as i32 as f32], world);
                if shift == 0 {
                    h.clear_ghosts(world);
                    h.switch_ui_state(0, world);
                }
            }
            h.unlock_ghosts();
        } else if !b.right.down() && b.right.released {
            clear_ghosts(h, world);
            h.switch_ui_state(0, world);
        }
    }

    /// `EEModeFlare` (0x2703af): a click on the map sends a flare there and leaves the mode.
    fn flare(&self, h: &mut impl MouseHost, world: &mut World) {
        h.set_cursor_locked(true);
        h.set_pointer(EE_SCREENS_MM_PTR_FLARE);
        if h.mode_captured() || !h.buttons().any_pressed() {
            return;
        }
        let (found, tile) = h.point_tile(self.at, world);
        if found {
            h.show_order(self.at, OrderTarget::Ground, world);
            h.send_flare(tile);
        }
        self.leave_with_pointer(h, world);
    }

    /// The press tests of the garrison and unload modes: not captured, in the rasterizer's view, a press, a tile.
    fn pressed_tile(&self, h: &mut impl MouseHost, world: &mut World) -> Option<[i64; 2]> {
        if h.mode_captured() || !h.in_screen_view(self.at) || !h.buttons().any_pressed() {
            return None;
        }
        let (found, tile) = h.point_tile(self.at, world);
        found.then_some(tile)
    }

    /// `EEModeGarrison` (0x2704c9): garrisons the first selected unit into the clicked building of its player with
    /// room, else an event says why.
    fn garrison(&self, h: &mut impl MouseHost, world: &mut World) {
        let Some(tile) = self.pressed_tile(h, world) else {
            return;
        };
        if h.pick(self.at, world) {
            if let Some(message) = self.garrison_picked(h, world) {
                h.add_event(tile, message, world);
            }
            h.release_picked(world);
        } else {
            h.add_event(tile, EE_SCREENS_MM_EVENT_GARRISON_NONE, world);
        }
        self.leave_with_pointer(h, world);
    }

    /// The order into the picked building, or the message that says why not.
    fn garrison_picked(&self, h: &mut impl MouseHost, world: &mut World) -> Option<i32> {
        let complex = h.picked_has_complex(world);
        if !h.hold_first(world).found {
            return Some(EE_SCREENS_MM_EVENT_GARRISON_NONE);
        }
        if h.first_has_complex(world)
            && complex
            && h.picked_built(world)
            && h.picked_same_player(world)
            && h.picked_has_room(world)
        {
            h.send_load_garrison(world);
            h.show_order(self.at, OrderTarget::PickedComplex, world);
            return None;
        }
        Some(if complex && h.picked_garrisons(world) {
            EE_SCREENS_MM_EVENT_GARRISON_FULL
        } else {
            EE_SCREENS_MM_EVENT_GARRISON_NONE
        })
    }

    /// `EEModeUnload` (0x270703): unloads the selected transport at the clicked tile.
    fn unload(&self, h: &mut impl MouseHost, world: &mut World) {
        let Some(tile) = self.pressed_tile(h, world) else {
            return;
        };
        let picked = h.pick(self.at, world);
        let first = h.hold_first(world);
        if !first.found {
            h.add_event(tile, EE_SCREENS_MM_EVENT_UNLOAD_NONE, world);
        } else if first.present {
            h.send_unload(tile, world);
            h.show_order(self.at, OrderTarget::Picked, world);
        }
        self.leave_with_pointer(h, world);
        if picked {
            h.release_picked(world);
        }
    }

    /// `EEModeHeal` (0x270898): a release on a unit the healer's wonder set holds sends a heal order.
    fn heal(&self, h: &mut impl MouseHost, world: &mut World) {
        h.set_cursor_locked(true);
        h.set_pointer(EE_SCREENS_MM_PTR_HEAL);
        if h.mode_captured() || !h.in_screen_view(self.at) {
            return;
        }
        if !h.hold_first(world).found {
            self.leave(h, world);
            return;
        }
        let picked = h.pick(self.at, world);
        let b = h.buttons();
        let done = if picked && h.picked_has_complex(world) {
            if !h.picked_in_wonder_set(world) {
                h.set_pointer(EE_SCREENS_MM_PTR_CANNOT);
                false
            } else if b.any_released() {
                h.send_heal(world);
                true
            } else {
                false
            }
        } else {
            b.right.released
        };
        if done {
            self.leave(h, world);
        }
        if picked {
            h.release_picked(world);
        }
    }

    /// `EEModeConvert` (0x2709ee): whether a selected unit can convert the unit under the cursor (and is in range),
    /// and the order on a release (Shift keeps the mode).
    fn convert(&self, h: &mut impl MouseHost, world: &mut World) {
        let first = h.hold_first_of_group(world);
        h.set_cursor_locked(true);
        h.set_pointer(EE_SCREENS_MM_PTR_CONVERT);
        if h.mode_captured() || !h.in_screen_view(self.at) {
            return;
        }
        if !first {
            self.leave(h, world);
            return;
        }
        let picked = h.pick(self.at, world);
        if self.convert_picked(h, picked, world) {
            self.leave(h, world);
        }
        if picked {
            h.release_picked(world);
        }
    }

    /// The pointer over the picked unit and the order: whether the mode ends.
    fn convert_picked(&self, h: &mut impl MouseHost, picked: bool, world: &mut World) -> bool {
        if !picked || !h.picked_has_complex(world) {
            if h.buttons().right.released {
                return true;
            }
            h.set_pointer(EE_SCREENS_MM_PTR_CANNOT);
            return false;
        }
        let mut check = ConversionCheck { converts: false, in_range: false };
        let mut unit = 0;
        while unit < h.selected_count(world) && !check.converts {
            if check.in_range {
                h.set_pointer(EE_SCREENS_MM_PTR_CONVERT_RANGE);
                return false;
            }
            check = h.can_convert(unit, check.in_range, world);
            unit += 1;
        }
        if !check.converts {
            h.set_pointer(if check.in_range { EE_SCREENS_MM_PTR_CONVERT_RANGE } else { EE_SCREENS_MM_PTR_CANNOT });
            return false;
        }
        if !h.buttons().any_released() {
            return false;
        }
        let shift = h.shift();
        h.send_convert(shift > 0, world);
        shift == 0
    }

    /// `EEModeCalamity` (0x270c08): the calamity's ghost at the cursor, its cursor by the check, the cast by its
    /// caster on a release; the mode ends when the check passes (or no unit is selected).
    fn calamity(&self, h: &mut impl MouseHost, world: &mut World) {
        h.set_cursor_locked(true);
        if h.mode_captured() {
            return;
        }
        h.preview_ghosts(world);
        if !h.in_screen_view(self.at) {
            h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
            return;
        }
        match h.check_calamity(self.at, world) {
            0 => {
                if h.hold_first(world).found && h.first_alive(world) {
                    h.set_pointer(EE_SCREENS_MM_PTR_CALAMITY);
                    if h.first_is_caster(world) {
                        if !h.buttons().any_released() {
                            return;
                        }
                        h.cast_calamity(world);
                    }
                }
            }
            check @ (1 | 2) => {
                if h.hold_first(world).found {
                    let alive = h.first_alive(world);
                    let shown = if check == 1 { EE_SCREENS_MM_PTR_CALAMITY_1 } else { EE_SCREENS_MM_PTR_CALAMITY_2 };
                    h.set_pointer(if alive { shown } else { EE_SCREENS_MM_PTR_NORMAL });
                    return;
                }
            }
            _ => return,
        }
        clear_ghosts(h, world);
        self.leave(h, world);
    }

    /// `EEModeNormal` (0x270d77): a left press starts the box selection (and the unit hack's pick), its release
    /// places the hack's unit, a right press starts the command drag; a press first brings back the main panel.
    fn normal(&self, h: &mut impl MouseHost, world: &mut World) {
        let in_view = h.in_game_view(self.at);
        if h.mode_captured() {
            return;
        }
        let b = h.buttons();
        if b.left.pressed {
            self.main_panel(h, world);
            h.clear_camera_targets(world);
            if in_view {
                let (found, [x, y, _]) = h.point(self.at, world);
                if found {
                    h.point_unit_hack([x, y]);
                }
                h.start_selection(world);
            }
        } else if b.left.held {
            // the selection follows the mouse itself
        } else if b.left.released {
            let (found, [x, y, _]) = h.point(self.at, world);
            if in_view && found {
                h.place_unit_hack([x, y], world);
            }
        } else if b.right.pressed {
            self.main_panel(h, world);
            if in_view {
                h.start_command(world);
            }
        }
    }

    /// The main panel's entity group back when it is off.
    fn main_panel(&self, h: &mut impl MouseHost, world: &mut World) {
        if !h.entity_group_enabled(1) {
            h.set_current_group(0);
            h.select_entity_group(1, world);
        }
    }

    /// `EEModeRally` (0x270f20): the selected building's rally goal at the clicked point and unit; Shift keeps the
    /// mode.
    fn rally(&self, h: &mut impl MouseHost, world: &mut World) {
        h.set_cursor_locked(true);
        if h.mode_captured() || !h.in_view(self.at) {
            h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
            return;
        }
        h.set_pointer(EE_SCREENS_MM_PTR_TARGET);
        let shift = h.shift() > 0;
        let b = h.buttons();
        if !b.left.pressed && !b.right.released {
            if shift || !RALLY_SHIFT.with(Cell::get) {
                return;
            }
            RALLY_SHIFT.with(|s| s.set(false));
        } else {
            RALLY_SHIFT.with(|s| s.set(shift));
            let selected = h.hold_first(world).found;
            if selected && h.first_can_rally(world) {
                let (_, [x, y, _]) = h.point(self.at, world);
                let target = if h.pick(self.at, world) {
                    let id = h.picked_id(world);
                    h.release_picked(world);
                    id
                } else {
                    -1
                };
                h.send_rally([x, y], target, shift, world);
            }
            if selected && shift {
                return;
            }
        }
        self.leave(h, world);
        h.set_pointer(EE_SCREENS_MM_PTR_NORMAL);
    }

    /// `EEModeCamera` (0x2710d0): a left press stops following a unit and starts the box selection in the view.
    fn camera(&self, h: &mut impl MouseHost, world: &mut World) {
        let in_view = h.in_view(self.at);
        if h.mode_captured() {
            return;
        }
        if h.buttons().left.pressed {
            h.stop_following(world);
            if in_view {
                h.start_selection(world);
            }
        }
    }
}

/// A tile's centre (`theTile.GetX() + 0.5f` of the tile's long).
fn centre(tile: [i64; 2]) -> EeScreensPoint {
    EeScreensPoint { x: tile[0] as i32 as f32 + 0.5, y: tile[1] as i32 as f32 + 0.5 }
}

/// `EEUIBuildWall::Update` (0x2564df): a left release in the view fixes the start (then builds each segment and
/// chains from its end); a right release cancels; a move previews the wall ghosts along the line.
pub fn wall_update(
    h: &mut impl MouseHost,
    wall: &Placement<EeScreensBuildWallFields>,
    at: [f32; 2],
    world: &mut World,
) {
    let (_, tile) = h.point_tile(at, world);
    let b = h.buttons();
    if b.left.down() {
        return;
    }
    if b.left.released && h.in_view(at) {
        match wall.get(|w| w.state) {
            0 => {
                wall.set(|w| {
                    w.state = 1;
                    w.start = centre(tile);
                    w.end = w.start;
                });
                h.build_wall(world);
            }
            1 => {
                wall.set(|w| w.end = centre(tile));
                h.build_wall(world);
                wall.set(|w| w.start = centre(tile));
            }
            _ => {}
        }
    } else if !b.right.down() {
        if b.right.released {
            clear_ghosts(h, world);
            if wall.get(|w| w.state) <= 1 {
                h.cancel_placement(world);
            }
            return;
        }
        let (tx, ty) = (tile[0] as i32 as f32, tile[1] as i32 as f32);
        let (start, end) = wall.get(|w| (w.start, w.end));
        let off = |p: EeScreensPoint| floor(p.x) as f32 != tx || floor(p.y) as f32 != ty;
        if off(start) && off(end) {
            if wall.get(|w| w.state) == 0 {
                preview_wall_tiles(h, &[[tile[0] as i32, tile[1] as i32]], world);
            }
            if wall.get(|w| w.state) == 1 {
                wall.set(|w| w.end = centre(tile));
                let (start, end) = wall.get(|w| (w.start, w.end));
                let mut tiles = Vec::new();
                Ge2DPoint::new(start.x, start.y)
                    .interpolate_to(Ge2DPoint::new(end.x, end.y), 1.0, |p| tiles.push([p.x as i32, p.y as i32]));
                preview_wall_tiles(h, &tiles, world);
            }
        }
    }
}

/// `EEUIBuildGate::Update` (0x25627d): a gate ghost on the wall under the mouse (a picked wall's tile, else the
/// pointed tile), built on a left release (then the mode ends), cancelled on a right release.
pub fn gate_update(
    h: &mut impl MouseHost,
    gate: &Placement<EeScreensBuildGateFields>,
    at: [f32; 2],
    world: &mut World,
) {
    let picked = h.pick(at, world);
    let tile = if picked && h.picked_is_wall(world) { h.picked_position(world) } else { h.point_tile(at, world).1 };
    if picked {
        h.release_picked(world);
    }
    let direction = i64::from(gate.get(|g| g.direction));
    let b = h.buttons();
    if b.left.down() {
        return;
    }
    if b.left.released {
        if let Some(direction) = h.find_gate_wall(tile, direction, world) {
            gate.set(|g| {
                g.tile_x = tile[0] as i32;
                g.tile_y = tile[1] as i32;
            });
            h.build_gate([tile[0] as i32 as f32, tile[1] as i32 as f32], direction, world);
        }
        h.clear_gate_ghosts(world);
        h.cancel_placement(world);
    } else if !b.right.down() {
        if b.right.released {
            h.clear_gate_ghosts(world);
            h.cancel_placement(world);
        } else if gate.get(|g| tile[0] as i32 == g.tile_x && tile[1] as i32 == g.tile_y) {
            // (the original stores the same tile back)
        } else if let Some(direction) = h.find_gate_wall(tile, direction, world) {
            let direction = h.preview_gate(at, direction, world);
            gate.set(|g| g.direction = direction as i32);
        } else {
            clear_ghosts(h, world);
        }
    }
}

#[cfg(test)]
#[path = "mouse_modes/tests.rs"]
mod tests;
