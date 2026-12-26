//! The game's actions run over one borrowed [`EeScreensGaFields`] record per dispatch.
//! Commands cover selection, orders, camera movement, network transitions,
//! save/load, and editor work. Each action owns its strings, poll, minimap
//! point, and scroll edges. Only the plain state is cloned across host
//! operations, so the next operation sees changes to the original record.

use ee_data::known;
use ee_sim::tech::calamity_cast::CastDecision;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;

use ee_base::math::hull::trunc_long;
use ee_base::math::types::{Ge3DLine, Ge3DPlane, Ge3DPoint, GeRectangle};
use ee_base::math::um::{floor, um_arctan2};
use ee_base::string_ids::{
    IDS_GAME_NAME_ALREADY_EXISTS_ON_SUBNET, IDS_GAME_NAME_IS_INVALID, IDS_PLAYER_NAME_IS_INVALID,
};
use ee_sim::game_ids::{EEGraphicEffectID, EEImprovementKind, EESoundID};
use ee_sim::ids::{CalamityClassHandle, ClassId, NetSlot, PlayerHandle, PlayerId, TechnologyId, UnitHandle};
use ee_sim::message_ids::GameMessageKind;
use ee_sim::unit_ids::{EEUnitCategory, UnitKinds};
use ee_sim::World;

use crate::commands::game_actions_host::*;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::gamecpp::persistent::MemFile;
use crate::lle::nemsg::NetMessage;
use crate::sim_world::ReleasedWorld;

/// Commands dispatched on the UI thread. The discriminants are retained for
/// replaying the reference action traces. New commands use the variants directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Boot = 2,
    Build = 3,
    Calamity = 4,
    CenterCamera = 5,
    Join = 6,
    Lasso = 7,
    MiniMap = 8,
    MouseClick = 9,
    PlayerEvent = 10,
    RemovePlayer = 11,
    ResetPlayers = 12,
    SaveGame = 13,
    Scroll = 14,
    Migration = 15,
    Upgrade = 16,
    Pause = 17,
    Quick = 18,
    EditorQuick = 19,
    EditorClick = 20,
    EditorLasso = 21,
    TriggerClick = 22,
    TriggerLasso = 23,
    LoadText = 24,
    EditorPaint = 25,
    EditorWhole = 26,
}

/// The live command always receives a decision from the simulation. Some
/// original action traces return a different number. The cursor ignores
/// it and the next action record still contains that exact number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastFeedback {
    Checked(CastDecision),
    #[cfg(test)]
    Recorded(i32),
}

#[cfg(test)]
impl CastFeedback {
    pub(crate) fn from_record(number: i32) -> Self {
        match number {
            0 => Self::Checked(CastDecision::Allowed),
            1 => Self::Checked(CastDecision::Refused),
            2 => Self::Checked(CastDecision::Immune),
            other => Self::Recorded(other),
        }
    }

    pub(crate) fn number(self) -> i32 {
        match self {
            Self::Checked(result) => result.number(),
            Self::Recorded(number) => number,
        }
    }
}

/// An action's plain members.
#[derive(Debug, Clone)]
pub struct GaState {
    pub kind: ActionKind,
    /// The message built and not sent yet (the click, lasso, build and calamity).
    pub message: Option<NetMessage>,
    /// The calamity's class.
    pub calamity_class: Option<CalamityClassHandle>,
    /// The editor paint's record (`EESEAPaintRust`'s: `editor_actions.rs`).
    pub paint: Option<crate::editor::editor_actions::PaintRef>,
    /// The editor's whole action (`EESEARust`'s: `editor_whole.rs`).
    pub action: Option<crate::editor::editor_whole::SewActionRef>,
    /// The build's and the calamity's technology.
    pub technology: Option<TechnologyId>,
    pub target_id: i32,
    pub caster_id: i32,
    pub calamity_tile: [i32; 2],
    pub cast_feedback: CastFeedback,
    /// The camera's target (`GE3DPoint`) and the camera object followed (-1: the point).
    pub location: [f32; 3],
    pub unit_id: i32,
    /// The mini map's click: 0 centre the camera, 1 send the group; the key modifiers at the click.
    pub mode: i32,
    pub modifiers: u32,
    /// The edge scroll's last poll.
    pub elapsed: u32,
    /// The edge scroll's speed, one for the action and every copy of it that was posted.
    pub velocity: Option<Arc<ScrollVelocity>>,
    /// The cancelled game's message string (0: none).
    pub string_id: i32,
    /// The improvement and its unit (by id: `EEUnitHandle`, referenced while the action lives).
    pub improvement: Option<EEImprovementKind>,
    pub unit: u32,
    pub join: Join,
    /// The build's queue flag (`EEMBuildUnit`'s).
    pub is_queued: u8,
    pub scroll_left: bool,
    pub scroll_right: bool,
    pub scroll_up: bool,
    pub scroll_down: bool,
    pub accelerate: bool,
    /// The booted player's slot and its flags.
    /// The machine whose player leaves (`RemovePlayer`).
    pub slot: Option<NetSlot>,
    pub b0d: bool,
    pub is_exiting: bool,
    /// The cancelled game keeps the current form.
    pub no_pop: bool,
    /// The improvement raised (else lowered); in a game (else the scenario editor).
    pub raise: bool,
    pub is_in_game: bool,
    /// The saved game's flag.
    pub flag: bool,
    /// The quick save/load: load (else save); a save also written to disk.
    pub is_load: bool,
    pub write_to_file: bool,
}

/// How a game over the network begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// This machine hosts it.
    Host,
    /// The host is at the address in the game's name.
    Address,
}

/// Only the plain state is snapshotted across callbacks. Strings and polling state stay with their owning action.
#[derive(Debug)]
pub struct EeScreensGaFields {
    state: GaState,
    /// The quick save in memory.
    pub(crate) saved: Option<MemFile>,
    pub(crate) selection_tail: Vec<NetMessage>,
    pub(crate) data: crate::gamecpp::game_actions_cpp_host::ActionData,
}

impl EeScreensGaFields {
    pub fn zeroed(kind: ActionKind) -> Self {
        Self { state: GaState::zeroed(kind), saved: None, selection_tail: Vec::new(), data: Default::default() }
    }
}

impl core::ops::Deref for EeScreensGaFields {
    type Target = GaState;

    fn deref(&self) -> &Self::Target {
        &self.state
    }
}

impl core::ops::DerefMut for EeScreensGaFields {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.state
    }
}

impl GaState {
    /// The kind's members that do not start at zero.
    pub fn set_defaults(&mut self) {
        match self.kind {
            ActionKind::Calamity => self.cast_feedback = CastFeedback::Checked(CastDecision::Refused),
            ActionKind::Scroll => self.accelerate = true,
            _ => {}
        }
    }
    /// The C++ constructor's value-initialised record (every member zero, `kind` set).
    pub fn zeroed(kind: ActionKind) -> Self {
        Self {
            kind,
            message: None,
            calamity_class: None,
            paint: None,
            action: None,
            technology: None,
            target_id: 0,
            caster_id: 0,
            calamity_tile: [0, 0],
            cast_feedback: CastFeedback::Checked(CastDecision::Allowed),
            location: [0.0; 3],
            unit_id: 0,
            mode: 0,
            modifiers: 0,
            elapsed: 0,
            velocity: None,
            string_id: 0,
            improvement: None,
            unit: 0,
            join: Join::Host,
            is_queued: 0,
            scroll_left: false,
            scroll_right: false,
            scroll_up: false,
            scroll_down: false,
            accelerate: false,
            slot: None,
            b0d: false,
            is_exiting: false,
            no_pop: false,
            raise: false,
            is_in_game: false,
            flag: false,
            is_load: false,
            write_to_file: false,
        }
    }
}

/// One member of a record message (`EEMRecordValue`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActionValue {
    Int(i64),
    Float(f32),
    Point([f32; 2]),
}

impl From<bool> for ActionValue {
    fn from(v: bool) -> Self {
        Self::Int(v.into())
    }
}
impl From<i32> for ActionValue {
    fn from(v: i32) -> Self {
        Self::Int(v.into())
    }
}
impl From<u32> for ActionValue {
    fn from(v: u32) -> Self {
        Self::Int(v.into())
    }
}
impl From<f32> for ActionValue {
    fn from(v: f32) -> Self {
        Self::Float(v)
    }
}
impl From<[f32; 2]> for ActionValue {
    fn from(v: [f32; 2]) -> Self {
        Self::Point(v)
    }
}

/// The key modifiers (`kModifierShift`, `kModifierControl`).
const SHIFT: u32 = ee_base::lle_enums::ModifierState::Shift as u32;
const CONTROL: u32 = ee_base::lle_enums::ModifierState::Control as u32;

/// Camera changes are applied to the owner of the dispatched action, even
/// when the UI has switched to a different screen since posting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewCommand {
    SetLocation([f32; 3]),
    PreserveZoom,
    MarkChanged,
    Follow(UnitHandle),
    Scroll { dx: f32, dy: f32 },
    StopFollowing,
}

/// The editor's click kinds.
fn is_editor_click(kind: ActionKind) -> bool {
    kind == ActionKind::EditorClick || kind == ActionKind::TriggerClick
}

/// The class a lasso keeps to: none for class 0, which stands for all. A missing slot below the database limit is still
/// a known one.
pub fn lasso_type(unit_type: ClassId, class_count: usize) -> Option<ClassId> {
    (unit_type != ClassId::default() && unit_type.index() < class_count).then_some(unit_type)
}

/// The editor's lasso kinds.
fn is_editor_lasso(kind: ActionKind) -> bool {
    kind == ActionKind::EditorLasso || kind == ActionKind::TriggerLasso
}

/// A right click: the world point, whether it may move the group, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Click {
    pub at: [f32; 2],
    /// Without it the click only orders a target.
    pub moves: bool,
    pub modifiers: u32,
    pub rotating: bool,
    pub facing: f32,
    /// A forced move, whatever is under the mouse.
    pub force: bool,
}

impl Click {
    fn shift(&self) -> bool {
        self.modifiers & SHIFT != 0
    }
    fn control(&self) -> bool {
        self.modifiers & CONTROL != 0
    }
}

/// The selected group as the click found it.
#[derive(Clone, Copy)]
struct Group {
    size: usize,
    kinds: UnitKinds,
}

impl Group {
    fn has(&self, kind: UnitKinds) -> bool {
        self.kinds.has_any(kind)
    }
}

/// What a click onto a unit comes to.
enum Order {
    Send(NetMessage),
    /// A plain move to the clicked point.
    Move,
    Nothing,
}

/// An action's record and the host.
pub struct Ga<'a, H> {
    r: &'a mut EeScreensGaFields,
    h: &'a mut H,
}

impl<'a, H> Ga<'a, H> {
    pub fn new(r: &'a mut EeScreensGaFields, h: &'a mut H) -> Self {
        Ga { r, h }
    }
    fn get(&self) -> GaState {
        self.r.state.clone()
    }
}

/// `EEMPathTo`: the group sent to a point.
#[derive(Clone, Copy)]
struct PathTo {
    facing: f32,
    at: [f32; 2],
    control: bool,
    rotating: bool,
    shift: bool,
    force: bool,
}

impl PathTo {
    /// The click's move, unforced and to another place.
    fn from_click(click: &Click, at: [f32; 2]) -> Self {
        Self {
            facing: click.facing,
            at,
            control: click.control(),
            rotating: click.rotating,
            shift: click.shift(),
            force: false,
        }
    }
}

// ---- the kinds' destructor and runs ----

impl<H: GaHost> Ga<'_, H> {
    /// The destructor: the improvement's unit released, the quick save's file deleted.
    pub fn free(&mut self, world: &mut World) {
        if self.r.kind == ActionKind::Upgrade {
            if let Some(unit) = self.h.held_unit(self.r.unit, world) {
                self.h.release(unit, world);
            }
        }
        if let Some(file) = self.r.saved.take() {
            self.h.delete_file(file);
        }
    }

    /// `Virtual4`: the kind's run.
    pub fn run(&mut self, world: &mut World) {
        match self.r.kind {
            ActionKind::Boot => self.boot(world),
            ActionKind::Build | ActionKind::Lasso | ActionKind::Calamity => {
                if let Some(message) = self.r.message.take() {
                    self.h.send(message);
                    for next in std::mem::take(&mut self.r.selection_tail) {
                        self.h.send(next);
                    }
                }
            }
            ActionKind::MouseClick => {
                let Some(message) = self.r.message.take() else { return };
                self.h.reset_saved_group(world);
                self.h.send(message);
            }
            ActionKind::CenterCamera => self.center_camera(world),
            ActionKind::Join => self.join(world),
            ActionKind::MiniMap => match self.r.mode {
                0 => self.mini_map_center(None, world),
                1 => self.mini_map_send(None, world),
                _ => {}
            },
            ActionKind::PlayerEvent => self.player_event(world),
            ActionKind::RemovePlayer => {
                if self.h.is_server() {
                    if let Some(slot) = self.r.slot {
                        self.h.boot_player(slot, self.r.b0d, self.r.is_exiting, world);
                    }
                }
            }
            ActionKind::ResetPlayers => self.reset_players(world),
            ActionKind::SaveGame => {
                let r = &*self.r;
                let save = GameSave { file: &r.data.file_name, description: &r.data.description };
                match self.h.save_game(save, world) {
                    Ok(()) => self.h.close_form(),
                    Err(why) => self.h.show_save_error(&why),
                }
            }
            ActionKind::Scroll => self.scroll_run(world),
            ActionKind::Migration => self.migrate(world),
            ActionKind::Upgrade => self.upgrade(world),
            ActionKind::Pause => self.pause(world),
            // the load ran while the action was prepared (`quick_load`)
            ActionKind::Quick | ActionKind::EditorQuick if self.r.is_load => {}
            ActionKind::Quick | ActionKind::EditorQuick => self.quick_save(world),
            kind @ (ActionKind::EditorClick
            | ActionKind::TriggerClick
            | ActionKind::EditorLasso
            | ActionKind::TriggerLasso) => self.editor_selection(kind, world),
            ActionKind::LoadText => self.h.set_load_text(&self.r.data.text),
            ActionKind::EditorPaint => {
                if let Some(paint) = self.r.paint.clone() {
                    self.h.run_paint(&paint, world);
                }
            }
            ActionKind::EditorWhole => {
                if let Some(action) = self.r.action.clone() {
                    self.h.run_whole(&action, world);
                }
            }
        }
    }

    /// `Execute`: a right click's order for the selected group, or the editor's: a selected unit under the mouse
    /// toggled off, empty ground clears the selection.
    pub fn click_execute(&mut self, click: Click, world: &mut World) {
        if !is_editor_click(self.r.kind) {
            return self.order_click(click, world);
        }
        if let Some(message) = self.h.deselect_at_mouse(click.rotating, world) {
            self.post_message(message);
        }
    }
}

impl<H: SelectHost + EditorHost> Ga<'_, H> {
    /// The editor's click and lasso (`EESEAMouseClick`, `EESEALasso` and the trigger tab's `EESETSA*`): the queued
    /// message applied to the editor's selection and dropped; the trigger tab's then refresh its object screen (with
    /// or without a message).
    fn editor_selection(&mut self, kind: ActionKind, world: &mut World) {
        if let Some(message) = self.r.message.take() {
            if is_editor_click(kind) {
                self.h.editor_click(&message, world);
            } else {
                self.h.editor_lasso(&message, world);
            }
        }
        if kind == ActionKind::TriggerClick || kind == ActionKind::TriggerLasso {
            self.h.update_object_selection(world);
        }
    }

    /// The lasso's `SelectInRectangle` (a `GERectangle*`): the editor's deselects the selected units in it and posts
    /// itself; the game's does nothing.
    pub fn select_in_rectangle(&mut self, rectangle: GeRectangle, world: &mut World) {
        if is_editor_lasso(self.r.kind) {
            self.h.deselect_in(rectangle, world);
            self.post();
        }
    }

    /// `EEAResetAllPlayerInfo`: each listed player's civilization reloaded, then the refresh requests.
    fn reset_players(&mut self, world: &mut World) {
        let players = self.r.data.players.clone();
        for &player in &players {
            self.h.apply_civilization(player, world);
        }
        for &player in &players {
            self.h.reload_technologies(player, world);
        }
    }
}

impl<H: SessionHost> Ga<'_, H> {
    /// `EEABootClientFromCanceledGame`: the form left, the reason shown.
    fn boot(&mut self, world: &mut World) {
        if !self.r.no_pop {
            self.h.leave_screen(world);
        }
        if self.r.string_id != 0 {
            self.h.show_string(self.r.string_id as u32, false);
        }
    }

    /// `EEAUserPauseGame`: the server's user pause toggled once physics has processed a command turn.
    fn pause(&mut self, world: &mut World) {
        if !self.h.turns_processed() || !self.h.is_server() {
            return;
        }
        let paused = self.h.user_paused(world);
        self.h.set_user_paused(!paused, world);
    }
}

// ---- the selection: the left click (EEAMouseClick) and the box (EEALasso) ----

impl<H: SelectHost> Ga<'_, H> {
    /// What the action holds now goes to the queue. Its message goes with it; the settings stay for the next post.
    fn post(&mut self) {
        let mut state = self.r.state.clone();
        state.message = self.r.message.take();
        let selection_tail = std::mem::take(&mut self.r.selection_tail);
        let upgrade_owner = self.r.data.upgrade_owner.take();
        self.h.post(GameAction::new_with(state.kind, |action| {
            action.state = state;
            action.selection_tail = selection_tail;
            action.data.upgrade_owner = upgrade_owner;
        }));
    }

    fn post_message(&mut self, message: NetMessage) {
        self.r.message = Some(message);
        self.post();
    }

    /// `SelectAtMouse`: select, add or toggle the unit under the mouse, or unselect all on a plain click on nothing.
    pub fn select_at_mouse(&mut self, modifiers: u32, world: &mut World) {
        let at = self.h.mouse();
        let message = if let Some(unit) = self.h.pick(at, false, world) {
            let id = self.h.unit_id(unit, world);
            let kind = if modifiers & SHIFT != 0 {
                GameMessageKind::AlwaysAddUnitToSelectedGroup
            } else if modifiers & CONTROL != 0 {
                GameMessageKind::AddUnitToSelectedGroup
            } else {
                GameMessageKind::SelectUnit
            };
            let message = self.h.record(kind, &[id.into()]);
            self.h.release(unit, world);
            message
        } else {
            if modifiers != 0 {
                return;
            }
            self.h.record(GameMessageKind::UnselectAllUnits, &[])
        };
        self.post_message(message);
    }

    /// `SelectUnits`: the selection message for a lasso over `rect` (flags 0 select, Control add and remove, Shift
    /// add; a known unit type selects that type, the path point type the patrol group) and the action posted.
    pub fn lasso_select(
        &mut self,
        rect: GeRectangle,
        flags: i32,
        class: Option<ClassId>,
        patrol_group: i32,
        world: &mut World,
    ) {
        self.r.message = if class == Some(known::unit::PATHPOINT) {
            Some(self.h.record(GameMessageKind::SelectPatrolGroup, &[patrol_group.into()]))
        } else {
            let kind = if flags as u32 & CONTROL != 0 {
                GameMessageKind::AddAndRemoveUnitsFromSelectedGroup
            } else if flags as u32 & SHIFT != 0 {
                GameMessageKind::AddUnitsToSelectedGroup
            } else {
                GameMessageKind::SelectUnits
            };
            self.h.select_units(self.r, rect, class, kind, world)
        };
        self.post();
    }
}

// ---- the orders: the right click (EEAMouseClick) ----

impl<H: OrderHost> Ga<'_, H> {
    fn path_to(&mut self, to: PathTo) -> NetMessage {
        self.h.record(
            GameMessageKind::PathTo,
            &[
                to.facing.into(),
                to.at[0].into(),
                to.at[1].into(),
                (!to.control).into(),
                to.rotating.into(),
                to.shift.into(),
                to.force.into(),
            ],
        )
    }

    fn is_type(&mut self, unit: UnitHandle, unit_type: ClassId, world: &World) -> bool {
        self.h.unit_type(unit, world) == unit_type
    }
    fn is_category(&mut self, unit: UnitHandle, category: EEUnitCategory, world: &World) -> bool {
        self.h.category(unit, world) == Some(category)
    }

    /// The target under the mouse as the player sees it: a unit it cannot see now is replaced by the unit the player
    /// remembers last on its tile (kept when it is the unit itself), dropped when there is none or its footprint is
    /// hidden.
    fn seen_target(
        &mut self,
        target: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        world: &mut World,
    ) -> Option<UnitHandle> {
        let target = target?;
        let hidden_animal = self.h.unit_player_id(target, world) == PlayerId::GAIA
            && self.h.complex_unit(target, world).is_some()
            && self.h.is_animal_on_map(target, world);
        if hidden_animal || self.h.is_seen(target, world) {
            return Some(target);
        }
        let tile = if self.h.footprint_visible(target, world) { self.h.unit_tile(target, world) } else { None };
        let Some(tile) = tile else {
            self.h.release(target, world);
            return None;
        };
        let mut last = None;
        for j in 0..self.h.remembered_count(tile, world) {
            if self.h.remembered_by(tile, j, world) != player {
                continue;
            }
            last = self.h.remembered_unit(tile, j, world);
            if last == Some(target) {
                return Some(target);
            }
        }
        self.h.release(target, world);
        if let Some(unit) = last {
            self.h.reference(unit, world);
        }
        last
    }

    /// The unit's location for a move onto it: its complex unit's, else its tile's centre.
    fn unit_spot(&mut self, unit: UnitHandle, world: &World) -> [f32; 2] {
        if self.h.complex_unit(unit, world).is_some() {
            self.h.location(unit, world)
        } else {
            self.tile_center(unit, world)
        }
    }
    fn tile_center(&mut self, unit: UnitHandle, world: &World) -> [f32; 2] {
        let x = self.h.unit_tile_x(unit, world) as f32 + 0.5;
        let y = self.h.unit_tile_y(unit, world) as f32 + 0.5;
        [x, y]
    }

    /// `CreateLoadTransportMessage`: the group's transport of the category loads the group, or into the clicked
    /// transport of its class; `None` when nothing fits.
    fn load_transport(&mut self, category: EEUnitCategory, target_id: u32, world: &World) -> Option<NetMessage> {
        let load = |g: &mut Self, transport: u32, into: ActionValue| {
            Some(g.h.record(GameMessageKind::LoadTransport, &[transport.into(), into, 0.into()]))
        };
        let transport = self.h.group_first_of(category, world)?;
        let transport_id = self.h.unit_id(transport, world);
        if transport_id == target_id && self.h.is_complex_built(transport, world) {
            if self.h.group_size(world) > 1 {
                return load(self, transport_id, (-1).into());
            }
            return None;
        }
        if let Some(target) = self.h.world_unit(target_id as i32, world) {
            if self.h.class(target, world) == self.h.class(transport, world)
                && self.h.group_size(world) > 1
                && self.h.on_tile(target, world)
                && self.h.is_built(target, world)
            {
                return load(self, target_id, (-1).into());
            }
        }
        if self.h.is_complex_built(transport, world) {
            load(self, transport_id, target_id.into())
        } else {
            None
        }
    }

    /// The order for a right click at a world point for the selected group (a rally point, a move, an attack, a
    /// gather, a repair, a load...), the click's confirmation effect, and the action posted with it.
    fn order_click(&mut self, click: Click, world: &mut World) {
        let player = self.h.player(world);
        let kinds = self.h.group_kinds(world);
        let group = Group { size: self.h.group_size(world), kinds };
        let screen = self.h.mouse();
        if group.size == 0 {
            return;
        }
        let mut target = None;
        let order = if click.force {
            if click.moves {
                Order::Send(self.path_to(PathTo { force: true, ..PathTo::from_click(&click, click.at) }))
            } else {
                Order::Nothing
            }
        } else if self.h.group_count_of(EEUnitCategory::kUnitCategoryBuilding, world) == group.size
            && group.has(UnitKinds::BUILDING)
        {
            target = self.rally_click(&click, group, player, screen, world);
            Order::Nothing
        } else {
            let first = self.h.group_unit(0, world);
            let can_drop = first.is_some_and(|first| {
                self.h.is_tower(first, world) || self.is_type(first, known::unit::CP_MISSILE_BASE, world)
            });
            target = self.order_target(&click, group, player, screen, world);
            match target {
                Some(unit)
                    if !(self.h.on_tile(unit, world)
                        && self.h.is_disabled(unit, world)
                        && !self.h.is_protected(unit, world)) =>
                {
                    if self.h.is_targetable(unit, world) {
                        self.order_on(unit, player, &click, group, can_drop, world)
                    } else {
                        Order::Nothing
                    }
                }
                _ if click.moves => Order::Move,
                _ => Order::Nothing,
            }
        };
        let message = match order {
            Order::Send(message) => Some(message),
            Order::Move => Some(self.path_to(PathTo::from_click(&click, click.at))),
            Order::Nothing => None,
        };
        let on_unit = target.is_some_and(|unit| {
            self.h.hit_points(unit, world) > 0
                || (self.h.resource_amount(unit, world) != 0
                    && !self.is_category(unit, EEUnitCategory::kUnitCategoryLandCitizen, world)
                    && !self.is_category(unit, EEUnitCategory::kUnitCategoryNavalCitizen, world))
        });
        let effect = if on_unit {
            EEGraphicEffectID::kGraphicEffectCommandConfirmationMouseClickUnit
        } else {
            EEGraphicEffectID::kGraphicEffectCommandConfirmationMouseClickNoUnit
        };
        let [x, y] = click.at;
        let on_map = self.h.valid_tile([trunc_long(x), trunc_long(y)], world);
        let mut z = if on_map { self.h.mesh_z([x, y], world) } else { 0.0 };
        if z < 0.0 {
            z = 0.0;
        }
        if let Some(player) = self.h.player_id(world) {
            self.h.click_effect(target, [x, y, z], effect, player, world);
        }
        if let Some(target) = target {
            self.h.release(target, world);
        }
        if let Some(message) = message {
            self.post_message(message);
        }
    }

    /// A click for a group of buildings: their rally point sent (onto the target as seen), town halls picking
    /// citizens too. The target.
    fn rally_click(
        &mut self,
        click: &Click,
        group: Group,
        player: Option<PlayerHandle>,
        screen: [f32; 2],
        world: &mut World,
    ) -> Option<UnitHandle> {
        const TOWN_HALLS: [ClassId; 3] =
            [known::unit::B_SETTLEMENT, known::unit::B_CAPITOL, known::unit::B_TOWN_CENTER];
        let mut town_halls = true;
        let mut k = 0;
        while k < self.h.group_size(world) && town_halls {
            let unit = self.h.group_unit(k, world);
            town_halls = unit.is_some_and(|unit| TOWN_HALLS.contains(&self.h.unit_type(unit, world)));
            k += 1;
        }
        let citizens = group.has(UnitKinds::CITIZEN);
        let picked = self.h.pick(screen, citizens || town_halls, world);
        let target = self.seen_target(picked, player, world);
        let docks = self.h.group_type_count(known::unit::B_DOCK, world) > 0;
        if self.h.point_tile(screen, docks, world).hit {
            if let Some(selected) = self.h.first_selected(world) {
                if self.h.can_rally(selected, world) {
                    let rally_unit = self.h.complex_unit(selected, world);
                    let target_id = target.map_or(ActionValue::Int(-1), |unit| self.h.unit_id(unit, world).into());
                    let rally_id = rally_unit.map_or(0, |unit| self.h.unit_id(unit, world));
                    let rally = self.h.record(
                        GameMessageKind::SetRallyGoal,
                        &[click.at.into(), target_id, rally_id.into(), click.shift().into()],
                    );
                    self.h.send(rally);
                }
            }
        }
        target
    }

    /// The unit a click orders the group onto: the one seen under the mouse, for citizens moving onto a tile its
    /// first tree; no tree for a group that walks through the forest.
    fn order_target(
        &mut self,
        click: &Click,
        group: Group,
        player: Option<PlayerHandle>,
        screen: [f32; 2],
        world: &mut World,
    ) -> Option<UnitHandle> {
        let citizens = group.has(UnitKinds::CITIZEN);
        let picked = self.h.pick(screen, citizens, world);
        let mut target = self.seen_target(picked, player, world);
        if target.is_none() && citizens && click.moves {
            let pointed = self.h.point_tile(screen, false, world);
            if let Some(tile) = pointed.tile.filter(|_| pointed.hit) {
                if self.h.tile_visible(tile, world) {
                    let mut k = 0;
                    while let Some(unit) = self.h.tile_unit(tile, k, world) {
                        k += 1;
                        if self.h.is_tree(unit, world) {
                            self.h.reference(unit, world);
                            target = Some(unit);
                            break;
                        }
                    }
                }
            }
        }
        let unit = target?;
        if self.h.is_tree(unit, world) && !citizens && self.h.group_enters_forest(world) {
            self.h.release(unit, world);
            return None;
        }
        Some(unit)
    }

    /// The order onto a targetable unit (`Execute`'s middle).
    fn order_on(
        &mut self,
        target: UnitHandle,
        player: Option<PlayerHandle>,
        click: &Click,
        group: Group,
        can_drop: bool,
        world: &mut World,
    ) -> Order {
        let citizens = group.has(UnitKinds::CITIZEN);
        let shift = ActionValue::from(click.shift());
        let owner = self.h.unit_player(target, world);
        let id = self.h.unit_id(target, world);
        let target_id = ActionValue::from(id);
        let worker = self.h.group_first_with(UnitKinds::CITIZEN, world);
        let naval_worker = self.h.group_first_with(UnitKinds::NAVAL_CITIZEN, world);
        let gathers = worker.is_some_and(|worker| self.h.can_gather(worker, target, world))
            || naval_worker.is_some_and(|worker| self.h.can_gather(worker, target, world));
        if gathers {
            if !self.h.may_gather(target, world) {
                return Order::Move;
            }
            if owner != player {
                return self.order(GameMessageKind::GatherResource, &[target_id, shift]);
            }
            if self.needs_repair(target, citizens, world) {
                return self.order(GameMessageKind::RepairUnit, &[target_id, shift]);
            }
            if !self.h.is_land_building(target, world) {
                return Order::Nothing;
            }
            if self.h.group_size(world) > 1 && self.is_type(target, known::unit::B_FARM, world) {
                let farm = self.h.complex_unit(target, world);
                if let Some(site) = self.h.only_drop_site(farm, world) {
                    return self.order(GameMessageKind::SmartFarmers, &[site.into(), shift]);
                }
            }
            return self.order(GameMessageKind::GatherResource, &[target_id, shift]);
        }
        let owner_id = self.h.unit_player_id(target, world);
        if owner != player && self.h.is_enemy(owner_id, world) {
            return self.order_on_enemy(target, owner_id, target_id, click, citizens, can_drop, world);
        }
        if let Some(healer) = self.h.first_selected(world) {
            if self.h.is_medic(healer, world)
                && self.h.hit_points(target, world) > 0
                && self.h.on_tile(healer, world)
                && self.h.on_tile(target, world)
            {
                let healer = self.h.complex_unit(healer, world);
                let patient = self.h.complex_unit(target, world);
                if self.h.can_heal(healer, patient, world) {
                    return self.order(GameMessageKind::HealUnit, &[target_id]);
                }
            }
        }
        if owner != player {
            let at = self.unit_spot(target, world);
            return Order::Send(self.path_to(PathTo::from_click(click, at)));
        }
        // the player's own unit
        if self.needs_repair(target, citizens, world) {
            return self.order(GameMessageKind::RepairUnit, &[target_id, shift]);
        }
        let unit_type = self.h.unit_type(target, world);
        if self.h.is_drop_site(target, world)
            || ((unit_type == known::unit::B_DOCK || self.is_type(target, known::unit::B_NAVY_YARD, world))
                && self.h.group_count_of(EEUnitCategory::kUnitCategoryAirplane, world) < group.size)
        {
            if !self.is_type(target, known::unit::B_GRANARY_IMPROVED, world)
                && !self.is_type(target, known::unit::B_GRANARY, world)
            {
                return self.order(GameMessageKind::DropoffResource, &[target_id]);
            }
            return self.order(GameMessageKind::SmartFarmers, &[target_id, shift]);
        }
        const TRANSPORTS: [(UnitKinds, EEUnitCategory); 5] = [
            (UnitKinds::HELICOPTER_TRANSPORT, EEUnitCategory::kUnitCategoryHelicopterTransport),
            (UnitKinds::LAND_TRANSPORT, EEUnitCategory::kUnitCategoryLandTransport),
            (UnitKinds::NAVAL_TRANSPORT, EEUnitCategory::kUnitCategoryNavalTransport),
            (UnitKinds::SPACE_TRANSPORT, EEUnitCategory::kUnitCategorySpaceTransport),
            (UnitKinds::FORTRESS, EEUnitCategory::kUnitCategoryFortress),
        ];
        if let Some(&(_, category)) = TRANSPORTS.iter().find(|(kind, _)| group.has(*kind)) {
            return self.load_transport(category, id, world).map_or(Order::Nothing, Order::Send);
        }
        if self.h.is_transport(target, world) && self.h.on_tile(target, world) && self.h.is_built(target, world) {
            return self.order(GameMessageKind::LoadTransport, &[target_id, (-1).into(), 0.into()]);
        }
        if self.is_type(target, known::unit::PATHPOINT, world) {
            return Order::Move;
        }
        if self.h.is_air_base(target, world) {
            return self.order(GameMessageKind::ReturnToBase, &[target_id, shift]);
        }
        let complex = self.h.complex_unit(target, world);
        if self.h.group_contains(complex, world) && click.moves {
            return Order::Move;
        }
        let mut at = self.unit_spot(target, world);
        if !self.h.valid_tile(at.map(trunc_long), world) {
            at = self.tile_center(target, world);
        }
        Order::Send(self.path_to(PathTo::from_click(click, at)))
    }

    fn order(&mut self, kind: GameMessageKind, values: &[ActionValue]) -> Order {
        Order::Send(self.h.record(kind, values))
    }

    /// A damaged land building for citizens.
    fn needs_repair(&mut self, unit: UnitHandle, citizens: bool, world: &World) -> bool {
        citizens
            && self.h.is_land_building(unit, world)
            && self.h.hit_points(unit, world) < self.h.max_hit_points(unit, world)
    }

    /// The order onto an enemy's unit: an animal of the wild gathered or hunted, anything alive attacked.
    #[allow(clippy::too_many_arguments)]
    fn order_on_enemy(
        &mut self,
        target: UnitHandle,
        owner_id: PlayerId,
        target_id: ActionValue,
        click: &Click,
        citizens: bool,
        can_drop: bool,
        world: &mut World,
    ) -> Order {
        let shift = ActionValue::from(click.shift());
        let animal = self.h.is_animal(target, world);
        if self.h.has_resource(target, world)
            && owner_id == PlayerId::GAIA
            && self.h.resource_amount(target, world) > 0
            && (!can_drop || !self.h.is_animal(target, world))
        {
            if citizens || animal {
                return self.order(GameMessageKind::GatherResource, &[target_id, shift]);
            }
            let Some(selected) = self.h.first_selected(world) else { return Order::Nothing };
            let unit_type = self.h.unit_type(selected, world);
            let category = self.h.category(selected, world);
            if unit_type == known::unit::B_AIRPORT
                || (matches!(
                    category,
                    Some(EEUnitCategory::kUnitCategoryNavalBuilding | EEUnitCategory::kUnitCategorySpaceBuilding)
                ) && self.h.has_air_traffic(selected, world)
                    && self.h.family(target, world) != known::family::FISH)
            {
                let selected_id = self.h.unit_id(selected, world);
                let rally = [click.at.into(), target_id, selected_id.into(), shift];
                return self.order(GameMessageKind::SetRallyGoal, &rally);
            }
        } else if self.h.hit_points(target, world) > 0 {
            return self.order(GameMessageKind::AttackUnit, &[target_id, shift, false.into()]);
        }
        Order::Send(self.path_to(PathTo::from_click(click, click.at)))
    }
}

// ---- the build (EEABuild) and the calamity (EEACalamity) ----

impl<H: CalamityHost> Ga<'_, H> {
    /// `Build`: the selected building placed at a point (centred for its tile size) and the action posted.
    pub fn build(&mut self, x: f32, y: f32, world: &mut World) {
        let Some(tech) = self.r.technology else { return };
        if !self.h.can_produce(tech, world) {
            return;
        }
        let size = self.h.tile_size(tech, world).unwrap_or(-1);
        let mut offset = 0.0f32;
        if size > 1 {
            offset = if size & 1 != 0 { size as f32 * 0.5 - 0.5 } else { size as f32 * 0.5 };
        }
        let queued = ActionValue::Int(self.r.is_queued.into());
        let values = [[x - offset, y - offset].into(), tech.raw().into(), queued];
        let message = self.h.record(GameMessageKind::BuildUnit, &values);
        self.post_message(message);
    }

    /// `BuildGate`: a gate at a point and wall side, if the player can build it.
    pub fn build_gate(&mut self, x: f32, y: f32, side: i32, world: &mut World) {
        let Some(tech) = self.r.technology else { return };
        if self.h.can_produce(tech, world) {
            let Some(player) = self.h.player_id(world) else { return };
            let values = [[x, y].into(), tech.raw().into(), side.into(), u32::from(player.raw()).into()];
            let message = self.h.record(GameMessageKind::BuildGate, &values);
            self.post_message(message);
        }
    }

    /// `BuildWall`: a wall between two points, if the player can build it.
    pub fn build_wall(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, world: &mut World) {
        let Some(tech) = self.r.technology else { return };
        if self.h.can_produce(tech, world) {
            let Some(player) = self.h.player_id(world) else { return };
            let values = [[x0, y0].into(), [x1, y1].into(), tech.raw().into(), u32::from(player.raw()).into()];
            let message = self.h.record(GameMessageKind::BuildWall, &values);
            self.post_message(message);
        }
    }

    /// The point under the screen point `at`: (on a unit, the world point); `x`, `y` the tile.
    fn calamity_point(&mut self, at: [f32; 2], world: &World) -> (bool, [f32; 3]) {
        let pointed = self.h.point_tile(at, true, world);
        self.r.calamity_tile = pointed.at;
        (pointed.hit, self.h.world_point(at, world))
    }
    /// The unit's tile, else the record's.
    fn tile_or_record(&mut self, unit: Option<UnitHandle>, world: &World) -> [i32; 2] {
        match unit {
            Some(unit) => [self.h.unit_tile_x(unit, world), self.h.unit_tile_y(unit, world)],
            None => self.r.calamity_tile,
        }
    }

    /// `Cast`: the cast message at a screen point (the Conquistador spell at its caster), the order at the cursor
    /// shown, the action posted.
    pub fn cast(&mut self, at: [f32; 2], world: &mut World) {
        let Some(tech) = self.r.technology else { return };
        let at_caster = tech == known::tech::CONQUISTADORS_SPELL;
        let id = if at_caster {
            self.r.caster_id
        } else {
            self.calamity_point(at, world);
            self.r.target_id = self.h.default_target(self.r.calamity_class, world);
            self.r.target_id
        };
        let unit = self.h.world_unit(id, world);
        let [x, y] = self.tile_or_record(unit, world);
        let values = [self.r.caster_id.into(), self.r.target_id.into(), x.into(), y.into(), tech.raw().into()];
        let message = self.h.record(GameMessageKind::CastCalamity, &values);
        if !at_caster {
            self.h.show_order(at, unit, world);
        }
        self.post_message(message);
    }

    /// The first success ends the search. Otherwise the cursor shows
    /// the last eligible caster's refusal.
    pub fn check(&mut self, at: [f32; 2], world: &mut World) -> CastFeedback {
        let caster = self.h.world_unit(self.r.caster_id, world);
        self.r.cast_feedback = CastFeedback::Checked(CastDecision::Refused);
        if caster.and_then(|caster| self.h.complex_unit(caster, world)).is_none() {
            return self.r.cast_feedback;
        }
        let (on_unit, point) = self.calamity_point(at, world);
        let id = self.h.default_target(self.r.calamity_class, world);
        let mut target = self.h.world_unit(id, world);
        if target.is_none() {
            target = self.h.pick(at, false, world);
            if let Some(target) = target {
                self.h.release(target, world);
            }
        }
        let tile = self.tile_or_record(target, world);
        let technology = self.r.technology;
        for k in 0..self.h.active_group_size(world) {
            if self.r.cast_feedback == CastFeedback::Checked(CastDecision::Allowed) {
                break;
            }
            let Some(caster) = self.h.active_group_unit(k, world) else { continue };
            let unit_type = self.h.unit_type(caster, world);
            if technology.is_some_and(|technology| self.h.technology_has_type(technology, unit_type, world)) {
                let cast = CastAt { caster, tile, on_unit, target, point };
                self.r.cast_feedback = self.h.can_cast(self.r.calamity_class, &cast, world);
            }
        }
        self.r.cast_feedback
    }
}

// ---- the camera (EEACenterCamera, EEAPlayerEvent), the mini map (EEAMiniMap) and the edge scroll (EEAScroll) ----

impl<H: ViewHost> Ga<'_, H> {
    /// The camera moved there at the zoom it has.
    fn camera_jump(&mut self, to: [f32; 3], world: &mut World) {
        self.h.change_view(ViewCommand::SetLocation(to), world);
        self.h.change_view(ViewCommand::PreserveZoom, world);
        self.h.change_view(ViewCommand::MarkChanged, world);
    }

    /// `EEACenterCamera::Virtual4`: the camera on the location, or following the camera object.
    fn center_camera(&mut self, world: &mut World) {
        if self.r.unit_id == -1 {
            return self.camera_jump(self.r.location, world);
        }
        let Some(unit) = self.h.world_unit(self.r.unit_id, world) else { return };
        if self.h.on_tile(unit, world) {
            if let Some(complex) = self.h.complex_unit(unit, world) {
                if self.is_type(complex, known::unit::X_CAMERA_OBJECT, world) {
                    self.h.change_view(ViewCommand::Follow(unit), world);
                }
            }
        }
    }

    /// `SetLocation`: a map tile's centre as the target, the action posted (nothing off the map).
    pub fn set_location(&mut self, x: i32, y: i32, world: &mut World) {
        let Some(height) = self.h.tile_height([x, y], world) else {
            return;
        };
        self.r.unit_id = -1;
        self.r.location = [x as f32 + 0.5, y as f32 + 0.5, height];
        self.post();
    }

    /// `SetUnit`: a camera object followed by id, any other unit's outermost container's position, a unit without
    /// a complex unit its tile's centre; the action posted.
    pub fn set_unit(&mut self, unit: UnitHandle, world: &mut World) {
        if let Some(mut complex) = self.h.complex_unit(unit, world) {
            if self.is_type(complex, known::unit::X_CAMERA_OBJECT, world) {
                self.r.unit_id = self.h.unit_id(complex, world) as i32;
            } else {
                self.r.unit_id = -1;
                while let Some(container) = self.h.container(complex, world) {
                    complex = container;
                }
                self.r.location = self.h.position(complex, world);
            }
        } else {
            let [x, y] = self.tile_center(unit, world);
            self.r.location = [x, y, self.h.unit_tile_height(unit, world)];
        }
        self.post();
    }

    /// `EEAPlayerEvent::Virtual4`: the camera to the next player event's source tile.
    fn player_event(&mut self, world: &mut World) {
        let Some([x, y]) = self.h.next_event(world) else { return };
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let z = self.h.mesh_z([x, y], world);
        self.h.change_view(ViewCommand::MarkChanged, world);
        self.h.change_view(ViewCommand::SetLocation([x, y, z]), world);
        self.h.change_view(ViewCommand::StopFollowing, world);
    }

    /// Execute a HUD click under the same locks as other queued game actions. The point comes
    /// from the event itself, so these paths never query an EEAMiniMap object's point.
    pub(crate) fn hud_minimap(
        h: &mut H,
        action: crate::commands::queue::MinimapAction,
        matrix: [f32; 6],
        world: &mut World,
    ) {
        use crate::commands::queue::MinimapAction;
        let mut fields = EeScreensGaFields::zeroed(ActionKind::MiniMap);
        let (point, order) = match action {
            MinimapAction::Camera(point) => (point, false),
            MinimapAction::Order { point, modifiers } => {
                fields.modifiers = modifiers;
                fields.mode = 1;
                (point, true)
            }
        };
        let at = crate::hud::mini_map::apply(&matrix, [point.x, point.y]);
        let mut ga = Ga::new(&mut fields, h);
        if order {
            ga.mini_map_send(Some(at), world);
        } else {
            ga.mini_map_center(Some(at), world);
        }
    }

    /// `SendGroup`: the selected group sent (or its buildings' rally point set) to the clicked mini map point.
    fn mini_map_send(&mut self, point: Option<[f32; 2]>, world: &mut World) {
        let shift = self.r.modifiers & SHIFT != 0;
        let control = self.r.modifiers & CONTROL != 0;
        let center = self.h.group_center(world);
        let [lx, ly] = point.unwrap_or_else(|| self.h.minimap_point(self.r, world));
        let mut tile = [trunc_long(lx), trunc_long(ly)];
        if self.h.tile_height(tile, world).is_none() {
            tile = self.h.closest_tile([lx, ly], world);
        }
        let facing = um_arctan2(-(lx - center[0]), ly - center[1]);
        let buildings = self.h.group_count_of(EEUnitCategory::kUnitCategoryBuilding, world);
        let at = tile.map(|v| v as f32 + 0.5);
        let message = if buildings == self.h.group_size(world) && self.h.group_kinds(world).has_any(UnitKinds::BUILDING)
        {
            let first = self.h.group_first_id(world);
            self.h.record(GameMessageKind::SetRallyGoal, &[at.into(), (-1).into(), first.into(), shift.into()])
        } else {
            self.path_to(PathTo { facing, at, control, rotating: true, shift, force: false })
        };
        self.h.send(message);
    }

    /// `CenterCamera`: the camera on the clicked mini map point, a point off the map clamped to the nearest tile and
    /// into the mesh's side planes.
    fn mini_map_center(&mut self, point: Option<[f32; 2]>, world: &mut World) {
        let mut at = point.unwrap_or_else(|| self.h.minimap_point(self.r, world));
        if self.h.tile_height(at.map(floor), world).is_none() {
            at = self.h.closest_tile(at, world).map(|v| v as f32);
        }
        let z = self.h.mesh_z(at, world);
        let mut target = Ge3DPoint { x: at[0] + 0.5, y: at[1] + 0.5, z };
        if self.h.has_map(world) {
            let clamp = |target: &mut Ge3DPoint, plane: &Ge3DPlane| {
                if !plane.is_point_on_or_below(*target) {
                    return false;
                }
                let line = Ge3DLine { start: *target, direction: plane.normal };
                if let Some(t) = line.intersects_plane(plane) {
                    *target = line.point_at(t);
                }
                true
            };
            let [front, back, left, right] = self.h.side_planes(world);
            if !clamp(&mut target, &front) {
                clamp(&mut target, &back);
            }
            if !clamp(&mut target, &left) {
                clamp(&mut target, &right);
            }
        }
        self.camera_jump([target.x, target.y, target.z], world);
    }

    /// `Virtual4`: the camera scrolled toward the active edges, accelerating up to the side scroll speed.
    fn scroll_run(&mut self, world: &mut World) {
        let max = self.h.scroll_speed() + 0.5;
        let min = SCROLL_MINIMUM_SPEED_FACTOR * max;
        let zoom = self.h.camera_zoom();
        let r = self.get();
        let elapsed = r.elapsed as f32;
        let scale = (zoom + 0.5) * elapsed * SCROLL_SCALE_FACTOR;
        let acceleration = if r.accelerate { elapsed * SCROLL_ACCELERATION_FACTOR * max } else { max + max };
        let mut dx = 0.0f32;
        let mut dy = 0.0f32;
        let [mut vx, mut vy] = r.velocity.as_ref().map_or([0.0; 2], |velocity| velocity.get());
        if r.scroll_left {
            if vx > -min {
                vx = -min;
            }
            vx -= acceleration;
            if vx < -max {
                vx = -max;
            }
            dx = vx * scale;
        } else if r.scroll_right {
            if vx < min {
                vx = min;
            }
            vx += acceleration;
            if vx > max {
                vx = max;
            }
            dx = vx * scale;
        }
        if r.scroll_down {
            if vy > -min {
                vy = -min;
            }
            vy -= acceleration;
            if vy < -max {
                vy = -max;
            }
            dy = vy * scale;
        } else if r.scroll_up {
            if vy < min {
                vy = min;
            }
            vy += acceleration;
            if vy > max {
                vy = max;
            }
            dy = vy * scale;
        }
        if let Some(velocity) = &r.velocity {
            velocity.set([vx, vy]);
        }
        if dx != 0.0 || dy != 0.0 {
            self.h.change_view(ViewCommand::Scroll { dx, dy }, world);
        }
    }

    /// `Update`: which edges the mouse touches (none while it is frozen) and the poll's elapsed time; the action
    /// posted while scrolling, the poll stopped and the velocity zeroed when not; whether any edge scrolls.
    pub fn scroll_update(&mut self, at: [f32; 2]) -> bool {
        let mut scrolling = false;
        let mut elapsed = 1;
        if self.h.scroll_timer_running(self.r) {
            elapsed = self.h.scroll_timer_poll(self.r);
        }
        if !self.h.mouse_frozen() {
            let edges = self.h.scroll_edges(self.r);
            let r = &mut *self.r;
            r.scroll_left = at[0] <= edges.left;
            r.scroll_up = at[1] <= edges.top;
            r.scroll_right = at[0] >= edges.right;
            r.scroll_down = at[1] >= edges.bottom;
            scrolling = r.scroll_left || r.scroll_up || r.scroll_right || r.scroll_down;
        }
        if scrolling {
            if elapsed > 0 {
                self.r.elapsed = elapsed;
                self.r.velocity.get_or_insert_default();
                self.post();
            }
            if !self.h.scroll_timer_running(self.r) {
                self.h.scroll_timer_start(self.r);
            }
        } else if self.h.scroll_timer_running(self.r) {
            self.h.scroll_timer_stop(self.r);
            if let Some(velocity) = &self.r.velocity {
                velocity.set([0.0; 2]);
            }
        }
        scrolling
    }
}

// ---- the improvement (EEAUpgradeImprovement), the quick save and load (EEAQuickSaveLoad, EESEAQuickSaveLoad) ----

impl<H: GaHost> Ga<'_, H> {
    /// The constructor's: the unit referenced and held by id, the action posted.
    pub fn upgrade_begin(&mut self, unit: UnitHandle, world: &mut World) {
        self.h.reference(unit, world);
        self.r.unit = self.h.unit_hold_id(unit, world);
        self.post();
    }

    /// `Virtual4`: raised or lowered by message in a game; in the scenario editor applied directly (a level above 1
    /// to lower, with the buttons' sounds) and its unit tab refreshed.
    fn upgrade(&mut self, world: &mut World) {
        let r = self.get();
        let Some(improvement) = r.improvement else { return };
        let unit = self.h.held_unit(r.unit, world);
        if r.is_in_game {
            let id = unit.map_or(0, |unit| self.h.unit_id(unit, world));
            let kind = if r.raise { GameMessageKind::ImproveUnit } else { GameMessageKind::RemoveImprovement };
            let message = self.h.record(kind, &[id.into(), (improvement as i32).into()]);
            self.h.send(message);
        } else if r.raise {
            // (the unit can be deleted while the action waits in the queue)
            if let Some(unit) = unit {
                self.h.improve(unit, improvement, false, world);
            }
        } else {
            match unit.filter(|&unit| self.h.improvement_level(unit, improvement, world) > 1) {
                Some(unit) => {
                    self.h.improve(unit, improvement, true, world);
                    self.h.button_sound(EESoundID::kSoundButton1);
                }
                None => self.h.button_sound(EESoundID::kSoundButton2),
            }
        }
        self.h.update_manufacturing();
    }

    /// `Virtual4` of a save: the quick save with the sound muted and a hosted game paused (the editor's then resumes
    /// its current tab).
    fn quick_save(&mut self, world: &mut World) {
        let held = HeldGame::hold(self.h);
        let file = crate::gamecpp::persist_text::quick_save_name(&self.r.data.name);
        if let Some(old) = self.r.saved.take() {
            self.h.delete_file(old);
        }
        self.r.saved = self.h.quick_save(&file, world);
        let written = self.r.write_to_file;
        if let Some(saved) = self.r.saved.as_mut().filter(|_| written) {
            self.h.write_quick_save(saved, &file);
        }
        held.release(self.h);
        if self.r.kind == ActionKind::EditorQuick {
            self.h.resume_tab(world);
        }
    }
}

/// The quick load asked for by an action: the file's name as given, and whether the editor's tab is resumed after it.
pub(crate) struct QuickLoad {
    name: Vec<u8>,
    in_editor: bool,
}

impl QuickLoad {
    pub(crate) fn of(r: &EeScreensGaFields) -> Option<Self> {
        let quick = matches!(r.kind, ActionKind::Quick | ActionKind::EditorQuick);
        (quick && r.is_load).then(|| Self { name: r.data.name.clone(), in_editor: r.kind == ActionKind::EditorQuick })
    }

    /// `Virtual4` of a load, as [`Ga::quick_save`]. The media loader takes the World while the load waits for it.
    pub(crate) fn run<H: GaHost>(&self, h: &mut H, world: &mut ReleasedWorld<'_>) {
        let held = HeldGame::hold(h);
        h.quick_load(&crate::gamecpp::persist_text::quick_save_name(&self.name), world);
        held.release(h);
        if self.in_editor {
            world.command(|world| h.resume_tab(world));
        }
    }
}

/// The sound muted and a hosted game paused around a quick save or load.
struct HeldGame {
    was_paused: bool,
    volumes: Volumes,
}

impl HeldGame {
    fn hold<H: GaHost>(h: &mut H) -> Self {
        let was_paused = h.game_paused();
        h.update_manufacturing();
        let volumes = h.mute();
        if !was_paused && h.is_server() {
            h.pause_server(true);
        }
        Self { was_paused, volumes }
    }

    fn release<H: GaHost>(self, h: &mut H) {
        if !self.was_paused && h.is_server() {
            h.pause_server(false);
        }
        h.unmute(self.volumes);
    }
}

// ---- the multiplayer join or host (EEAJoinOrHostAGame), the host migration (EEAServerMigration) ----

impl<H: SessionHost> Ga<'_, H> {
    /// `Virtual4`: the client or server started for the mode, connected or listening, any error shown.
    fn join(&mut self, world: &mut World) {
        let player = self.r.data.player_name.clone();
        let game = self.r.data.game_name.clone();
        if !self.h.valid_name(SessionName::Player, &player) {
            self.h.show_string(IDS_PLAYER_NAME_IS_INVALID, false);
            return;
        }
        let join = self.r.join;
        match join {
            Join::Address => {
                if !self.h.has_session() {
                    self.h.start_client();
                } else if self.h.is_server() {
                    self.h.close_session();
                    self.h.start_client();
                }
            }
            Join::Host => {
                self.h.close_session();
                if self.h.valid_name(SessionName::Game, &game) {
                    self.h.start_server();
                    if self.h.is_published() {
                        self.h.remember_host(&player, &game);
                    } else {
                        self.h.show_string(IDS_GAME_NAME_ALREADY_EXISTS_ON_SUBNET, true);
                        self.h.close_session();
                    }
                } else {
                    self.h.show_string(IDS_GAME_NAME_IS_INVALID, true);
                }
            }
        }
        if !self.h.has_session() {
            return;
        }
        self.h.reset_options(world);
        match join {
            Join::Address => {
                if self.h.connect(&game) {
                    self.h.request_connection(&player, true);
                    self.h.remember_player(&player);
                }
            }
            Join::Host => self.h.request_connection(&player, false),
        }
    }

    /// `Virtual4`: after the server dropped, the first human who can host (not behind a firewall, unless no other
    /// human can) becomes the server; the current player restarts as the server or reconnects to the new one.
    fn migrate(&mut self, world: &mut World) {
        let mut old_host = Vec::new();
        let mut new_host = NewHost::default();
        self.h.begin_migration();
        if !self.h.has_left_game() {
            let mut human_available = false;
            let mut k = 1;
            while !human_available && k < self.h.player_count(world) {
                let p = self.h.migration_player(k, world);
                human_available = p.human && !p.behind_firewall && p.slot == MigrationSlot::Client;
                k += 1;
            }
            if !self.h.loading_saved_game(world) {
                self.h.clear_selections(world);
            }
            let mut count: u32 = 0;
            let mut found = false;
            let mut is_host = false;
            let mut k = 0;
            loop {
                k += 1;
                if k >= self.h.player_count(world) {
                    break;
                }
                let p = self.h.migration_player(k, world);
                if !p.human {
                    continue;
                }
                let hosts = !found && (!p.behind_firewall || !human_available);
                if p.slot == MigrationSlot::Server {
                    self.h.set_player_slot(k, None, world);
                    old_host = self.h.player_name(k, world);
                } else if p.current {
                    if hosts {
                        is_host = true;
                        found = true;
                        self.h.set_player_slot(k, Some(NetSlot::Host), world);
                    }
                    count += 1;
                } else if p.slot == MigrationSlot::Client {
                    if hosts {
                        is_host = false;
                        found = true;
                        new_host = self.h.new_host(k, world);
                        self.h.set_player_slot(k, Some(NetSlot::Host), world);
                    } else {
                        self.h.set_player_slot(k, None, world);
                    }
                    count += 1;
                }
            }
            if is_host {
                self.h.become_host(&old_host, world);
                self.h.wait_for_players(count - 1, world);
            } else if self.h.reconnect(&old_host, &new_host) {
                self.h.request_reconnection(world);
            }
        }
        self.h.clear_lag(world);
    }
}

/// `EEAScroll`'s constants (0x439070, 0x43906c, 0x439074).
const SCROLL_MINIMUM_SPEED_FACTOR: f32 = 0.1;
const SCROLL_SCALE_FACTOR: f32 = 0.1;
const SCROLL_ACCELERATION_FACTOR: f32 = 0.01;

/// The camera's scroll velocity to the right and up, kept from one posted scroll to the next (the bits of `f32`s).
#[derive(Debug, Default)]
pub struct ScrollVelocity([AtomicU32; 2]);

impl ScrollVelocity {
    fn get(&self) -> [f32; 2] {
        self.0.each_ref().map(|part| f32::from_bits(part.load(Relaxed)))
    }

    fn set(&self, velocity: [f32; 2]) {
        for (part, value) in self.0.iter().zip(velocity) {
            part.store(value.to_bits(), Relaxed);
        }
    }
}
