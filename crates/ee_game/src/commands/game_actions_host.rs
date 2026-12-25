//! What the game's actions (`game_actions.rs`) ask of the game, one method per question or effect, in families: a
//! selection ([`SelectHost`]), an order for the selected group ([`OrderHost`]), a build or a calamity
//! ([`CalamityHost`]), the camera and the edge scroll ([`ViewHost`]), the network session ([`SessionHost`]), the
//! scenario editor and the saved games ([`EditorHost`]). [`GaHost`] is all of them. The live host is
//! `game_actions_ffi.rs`; the pure parts of its longer methods are here, where the tests reach them.

use crate::commands::game_actions::CastFeedback;
use crate::gamecpp::persistent::MemFile;
use ee_base::fs::spec::TempSpec;
use ee_base::fs::GameFile;
use ee_base::math::types::{Ge3DPlane, GeRectangle};
use ee_base::string_ids::{IDS_HOST_IS_GONE, IDS_YOU_ARE_BEING_PROMOTED_TO_HOST};
use ee_sim::game_ids::{EEGraphicEffectID, EEImprovementKind, EESoundID};
use ee_sim::ids::FamilyId;
use ee_sim::ids::{
    CalamityClassHandle, ClassId, DoppelgangerId, NetSlot, PlayerHandle, PlayerId, TechnologyId, TileHandle,
    UnitClassHandle, UnitHandle,
};
use ee_sim::message_ids::GameMessageKind;
use ee_sim::unit_ids::{EEUnitCategory, UnitKinds};
use ee_sim::World;

use crate::commands::game_actions::{ActionValue, EeScreensGaFields, ViewCommand};
use crate::editor::{editor_actions::PaintRef, editor_whole::SewActionRef};
use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::lle::nemsg::NetMessage;
use crate::sim_world::ReleasedWorld;

/// The box selection and the click that selects.
pub trait SelectHost {
    /// A record message (`new EEMRecord(kind, {values})`).
    fn record(&mut self, kind: GameMessageKind, values: &[ActionValue]) -> NetMessage;
    /// The selection message for the units in `rectangle` (copied into it), of `class` or of all. A
    /// lasso too large for one message keeps the others in the action's `selection_tail`.
    fn select_units(
        &mut self,
        action: &mut EeScreensGaFields,
        rectangle: GeRectangle,
        class: Option<ClassId>,
        kind: GameMessageKind,
        world: &mut World,
    ) -> Option<NetMessage>;
    /// Put an action in the UI thread's queue.
    fn post(&mut self, action: GameAction);
    fn mouse(&mut self) -> [f32; 2];
    /// The unit under a screen point, referenced for the caller.
    fn pick(&mut self, at: [f32; 2], prefer_resources: bool, world: &mut World) -> Option<UnitHandle>;
    fn reference(&mut self, unit: UnitHandle, world: &mut World);
    fn release(&mut self, unit: UnitHandle, world: &mut World);
    /// The unit's saved id (0 for one that is gone).
    fn unit_id(&mut self, unit: UnitHandle, world: &World) -> u32;
}

/// The orders of a right click and the mini map for the current player's selected group.
pub trait OrderHost: SelectHost {
    /// The message given as this machine's input (the session's from here).
    fn send(&mut self, message: NetMessage);
    /// The current player's saved group 0x15 reset (`mSavedGroups.Reset(0x15, 1)`).
    fn reset_saved_group(&mut self, world: &mut World);
    /// The click's confirmation effect, shown to `player` only.
    fn click_effect(
        &mut self,
        on: Option<UnitHandle>,
        at: [f32; 3],
        effect: EEGraphicEffectID,
        player: PlayerId,
        world: &mut World,
    );

    fn player(&mut self, world: &World) -> Option<PlayerHandle>;
    fn player_id(&mut self, world: &World) -> Option<PlayerId>;
    /// Whether the current player counts `player` an enemy.
    fn is_enemy(&mut self, player: PlayerId, world: &World) -> bool;

    // the selected group
    fn group_size(&mut self, world: &World) -> usize;
    /// The kinds of all its units together.
    fn group_kinds(&mut self, world: &World) -> UnitKinds;
    fn group_count_of(&mut self, category: EEUnitCategory, world: &World) -> usize;
    fn group_unit(&mut self, index: usize, world: &World) -> Option<UnitHandle>;
    fn group_type_count(&mut self, unit_type: ClassId, world: &World) -> i64;
    fn group_first_of(&mut self, category: EEUnitCategory, world: &World) -> Option<UnitHandle>;
    fn group_first_with(&mut self, kind: UnitKinds, world: &World) -> Option<UnitHandle>;
    fn group_contains(&mut self, unit: Option<UnitHandle>, world: &World) -> bool;
    /// Whether all of it can enter a forest.
    fn group_enters_forest(&mut self, world: &World) -> bool;
    fn group_center(&mut self, world: &World) -> [f32; 2];
    /// Its first unit's id (0 for an empty group).
    fn group_first_id(&mut self, world: &World) -> u32;
    fn first_selected(&mut self, world: &World) -> Option<UnitHandle>;

    // a unit
    fn world_unit(&mut self, id: i32, world: &World) -> Option<UnitHandle>;
    fn unit_player(&mut self, unit: UnitHandle, world: &World) -> Option<PlayerHandle>;
    /// The unit's player. A unit without one counts as Gaia's.
    fn unit_player_id(&mut self, unit: UnitHandle, world: &World) -> PlayerId;
    /// The unit as a complex unit (none for a tree or another plain resource).
    fn complex_unit(&mut self, unit: UnitHandle, world: &World) -> Option<UnitHandle>;
    /// Whether it stands on the map.
    fn on_tile(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn unit_tile_x(&mut self, unit: UnitHandle, world: &World) -> i32;
    fn unit_tile_y(&mut self, unit: UnitHandle, world: &World) -> i32;
    fn hit_points(&mut self, unit: UnitHandle, world: &World) -> i64;
    fn max_hit_points(&mut self, unit: UnitHandle, world: &World) -> i64;
    fn has_resource(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn resource_amount(&mut self, unit: UnitHandle, world: &World) -> i64;
    fn is_animal_on_map(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_disabled(&mut self, unit: UnitHandle, world: &World) -> bool;
    /// Disabled by a protection (it can still be clicked).
    fn is_protected(&mut self, unit: UnitHandle, world: &World) -> bool;
    /// Whether the unit's complex unit is built.
    fn is_built(&mut self, unit: UnitHandle, world: &World) -> bool;
    /// [`Self::is_built`] for a unit that is itself the complex unit.
    fn is_complex_built(&mut self, unit: UnitHandle, world: &World) -> bool;
    /// Whether the current player sees it now.
    fn is_seen(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn footprint_visible(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn unit_tile(&mut self, unit: UnitHandle, world: &World) -> Option<TileHandle>;
    /// Its complex unit's place on the ground.
    fn location(&mut self, unit: UnitHandle, world: &World) -> [f32; 2];
    fn can_gather(&mut self, worker: UnitHandle, target: UnitHandle, world: &World) -> bool;
    /// Whether the mods let the player's workers gather from it.
    fn may_gather(&mut self, _target: UnitHandle, _world: &World) -> bool {
        true
    }
    fn can_heal(&mut self, healer: Option<UnitHandle>, patient: Option<UnitHandle>, world: &World) -> bool;
    /// The id of the farm's drop site when it has exactly one.
    fn only_drop_site(&mut self, farm: Option<UnitHandle>, world: &World) -> Option<u32>;

    // a unit's class
    fn class(&mut self, unit: UnitHandle, world: &World) -> Option<UnitClassHandle>;
    fn unit_type(&mut self, unit: UnitHandle, world: &World) -> ClassId;
    fn category(&mut self, unit: UnitHandle, world: &World) -> Option<EEUnitCategory>;
    fn family(&mut self, unit: UnitHandle, world: &World) -> FamilyId;
    fn is_animal(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn has_air_traffic(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn can_rally(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_tower(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_tree(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_land_building(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_drop_site(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_transport(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_air_base(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_medic(&mut self, unit: UnitHandle, world: &World) -> bool;
    fn is_targetable(&mut self, unit: UnitHandle, world: &World) -> bool;

    // the map
    /// The unit or tile under a screen point; `water` lets a point on water count.
    fn point_tile(&mut self, at: [f32; 2], water: bool, world: &World) -> PointedTile;
    fn tile_visible(&mut self, tile: TileHandle, world: &World) -> bool;
    fn tile_unit(&mut self, tile: TileHandle, index: usize, world: &World) -> Option<UnitHandle>;
    /// The units players remember on a tile in the fog: how many, who remembers one, and which unit it is.
    fn remembered_count(&mut self, tile: TileHandle, world: &World) -> usize;
    fn remembered_by(&mut self, tile: TileHandle, index: usize, world: &World) -> Option<PlayerHandle>;
    fn remembered_unit(&mut self, tile: TileHandle, index: usize, world: &World) -> Option<UnitHandle>;
    fn valid_tile(&mut self, tile: [i32; 2], world: &World) -> bool;
    fn mesh_z(&mut self, at: [f32; 2], world: &World) -> f32;
    /// The tile's height, `None` off the map.
    fn tile_height(&mut self, tile: [i32; 2], world: &World) -> Option<f32>;
    fn closest_tile(&mut self, at: [f32; 2], world: &World) -> [i32; 2];
}

/// What a screen point is over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointedTile {
    pub hit: bool,
    pub tile: Option<TileHandle>,
    pub at: [i32; 2],
}

impl PointedTile {
    /// A miss can still have a tile and coordinates for a wall preview.
    /// Commands that need a direct hit must check the intersection itself.
    pub(crate) fn direct(self) -> Option<[i32; 2]> {
        self.hit.then_some(self.at)
    }
}

/// Building, and casting a calamity.
pub trait CalamityHost: OrderHost {
    /// Whether the current player can produce the technology now.
    fn can_produce(&mut self, technology: TechnologyId, world: &mut World) -> bool;
    /// The tiles a side of the technology's unit class (`None`: it makes none).
    fn tile_size(&mut self, technology: TechnologyId, world: &World) -> Option<i64>;
    /// Whether the technology of the current player is one of this unit type's.
    fn technology_has_type(&mut self, technology: TechnologyId, unit_type: ClassId, world: &World) -> bool;
    fn world_point(&mut self, screen: [f32; 2], world: &World) -> [f32; 3];
    /// The id of the unit the class would strike at the mouse (-1: none, or it strikes a place).
    fn default_target(&mut self, class: Option<CalamityClassHandle>, world: &mut World) -> i32;
    fn show_order(&mut self, at: [f32; 2], unit: Option<UnitHandle>, world: &mut World);
    /// Whether (nonzero) the caster can cast it there.
    fn can_cast(&mut self, class: Option<CalamityClassHandle>, cast: &CastAt, world: &World) -> CastFeedback;
    fn active_group_size(&mut self, world: &World) -> usize;
    fn active_group_unit(&mut self, index: usize, world: &World) -> Option<UnitHandle>;
}

/// A cast to check: who casts it, at which tile and point, onto which unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastAt {
    pub caster: UnitHandle,
    pub tile: [i32; 2],
    pub on_unit: bool,
    pub target: Option<UnitHandle>,
    pub point: [f32; 3],
}

/// The camera, the mini map and the scroll at the screen's edges.
pub trait ViewHost: OrderHost {
    fn change_view(&mut self, command: ViewCommand, world: &mut World);
    fn camera_zoom(&mut self) -> f32;
    /// The action's mini map click as a point of the map.
    fn minimap_point(&mut self, action: &EeScreensGaFields, world: &World) -> [f32; 2];
    fn has_map(&mut self, world: &World) -> bool;
    /// The planes at the map's edges: front, back, left, right.
    fn side_planes(&mut self, world: &World) -> [Ge3DPlane; 4];
    /// The source tile of the current player's next event.
    fn next_event(&mut self, world: &mut World) -> Option<[i32; 2]>;
    /// Whether the unit's complex unit is inside another one, and which.
    fn container(&mut self, unit: UnitHandle, world: &World) -> Option<UnitHandle>;
    /// A complex unit's place in the world.
    fn position(&mut self, unit: UnitHandle, world: &World) -> [f32; 3];
    fn unit_tile_height(&mut self, unit: UnitHandle, world: &World) -> f32;

    fn mouse_frozen(&mut self) -> bool;
    fn scroll_speed(&mut self) -> f32;
    fn scroll_edges(&mut self, action: &EeScreensGaFields) -> GeRectangle;
    fn scroll_timer_running(&mut self, action: &EeScreensGaFields) -> bool;
    /// The milliseconds since the last poll.
    fn scroll_timer_poll(&mut self, action: &mut EeScreensGaFields) -> u32;
    fn scroll_timer_start(&mut self, action: &mut EeScreensGaFields);
    fn scroll_timer_stop(&mut self, action: &mut EeScreensGaFields);
}

/// The network session: joining and hosting, the pause, and the host migration.
pub trait SessionHost {
    /// The screen in front closed.
    fn leave_screen(&mut self, world: &mut World);
    /// A message box with the string; `restart_client`: closing it starts the client again.
    fn show_string(&mut self, id: u32, restart_client: bool);
    fn is_server(&mut self) -> bool;
    fn boot_player(&mut self, slot: NetSlot, booted: bool, exiting: bool, world: &mut World);
    /// Whether the physics has processed a command turn.
    fn turns_processed(&mut self) -> bool;
    fn user_paused(&mut self, world: &World) -> bool;
    fn set_user_paused(&mut self, paused: bool, world: &mut World);

    fn valid_name(&mut self, name: SessionName, text: &[u8]) -> bool;
    fn has_session(&mut self) -> bool;
    fn close_session(&mut self);
    fn start_client(&mut self);
    fn start_server(&mut self);
    fn is_published(&mut self) -> bool;
    /// Both names of a game this machine hosts kept in the settings.
    fn remember_host(&mut self, player: &[u8], game: &[u8]);
    /// The player's name kept in the settings.
    fn remember_player(&mut self, name: &[u8]);
    /// The lobby's options from the last game's: multiplayer, no cheats.
    fn reset_options(&mut self, world: &mut World);
    /// Whether the client is connected to the game at `address`.
    fn connect(&mut self, address: &[u8]) -> bool;
    /// The connection request of `player` given as local input; `start`: announced first.
    fn request_connection(&mut self, player: &[u8], start: bool);

    /// The owed ticks run, the client marked as migrating.
    fn begin_migration(&mut self);
    fn has_left_game(&mut self) -> bool;
    fn player_count(&mut self, world: &World) -> usize;
    fn migration_player(&mut self, index: usize, world: &World) -> MigrationPlayer;
    fn loading_saved_game(&mut self, world: &World) -> bool;
    /// Every active group cleared, the current player's selection copied into its own, the fast selection reset.
    fn clear_selections(&mut self, world: &mut World);
    fn set_player_slot(&mut self, index: usize, slot: Option<NetSlot>, world: &mut World);
    fn player_name(&mut self, index: usize, world: &World) -> Vec<u8>;
    fn new_host(&mut self, index: usize, world: &World) -> NewHost;
    /// This machine takes over from the host that is gone.
    fn become_host(&mut self, old_host: &[u8], world: &mut World);
    /// The new server's wait for the `players` others (none: over at once).
    fn wait_for_players(&mut self, players: u32, world: &World);
    /// Whether the client is connected to the new host.
    fn reconnect(&mut self, old_host: &[u8], host: &NewHost) -> bool;
    fn request_reconnection(&mut self, world: &World);
    fn clear_lag(&mut self, world: &mut World);
}

/// Whose name a join checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionName {
    Player,
    Game,
}

/// The player who hosts after a migration: where the others connect, and the name they are told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewHost {
    pub address: Vec<u8>,
    pub name: Vec<u8>,
}

/// Who has a player's slot of the network session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MigrationSlot {
    /// The host that is gone.
    Server,
    #[default]
    Client,
    /// Not connected.
    Free,
}

impl MigrationSlot {
    pub(super) fn of(slot: Option<NetSlot>) -> Self {
        match slot {
            Some(NetSlot::Host) => Self::Server,
            None => Self::Free,
            Some(_) => Self::Client,
        }
    }
}

/// A player as the host migration sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MigrationPlayer {
    pub slot: MigrationSlot,
    pub behind_firewall: bool,
    pub human: bool,
    pub current: bool,
}

/// The master and music volumes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
}

/// The scenario editor, the improvements and the saved games.
pub trait EditorHost {
    /// Whether the session's game is paused.
    fn game_paused(&mut self) -> bool;
    /// The server's game paused or resumed, and the UI told.
    fn pause_server(&mut self, paused: bool);
    /// The just-in-time manufacturing display refreshed.
    fn update_manufacturing(&mut self);
    /// Both volumes set to 0; what they were.
    fn mute(&mut self) -> Volumes;
    /// The volumes back, and the ticks owed meanwhile dropped.
    fn unmute(&mut self, volumes: Volumes);

    /// Writes the save, or answers what the player is told.
    fn save_game(&mut self, save: GameSave<'_>, world: &mut World) -> Result<(), Vec<u8>>;
    fn close_form(&mut self);
    fn show_save_error(&mut self, why: &[u8]);
    /// The scenario `file` of the editor's folder loaded, an error shown.
    fn quick_load(&mut self, file: &[u8], world: &mut ReleasedWorld<'_>);
    /// The game saved into a new memory file, under the name `file`.
    fn quick_save(&mut self, file: &[u8], world: &mut World) -> Option<MemFile>;
    /// That memory file written to `file` in the editor's folder.
    fn write_quick_save(&mut self, saved: &mut MemFile, file: &[u8]);
    fn delete_file(&mut self, file: MemFile);

    /// The held unit by its handle's id, unless it is gone.
    fn held_unit(&mut self, id: u32, world: &World) -> Option<UnitHandle>;
    /// The id that holds a unit (`EEUnitHandleID`).
    fn unit_hold_id(&mut self, unit: UnitHandle, world: &World) -> u32;
    fn improvement_level(&mut self, unit: UnitHandle, improvement: EEImprovementKind, world: &World) -> i32;
    /// The improvement raised (or lowered) for the unit's owner, and the unit tab refreshed.
    fn improve(&mut self, unit: UnitHandle, improvement: EEImprovementKind, lower: bool, world: &mut World);
    fn button_sound(&mut self, sound: EESoundID);

    /// The player's civilization file applied.
    fn apply_civilization(&mut self, player: PlayerId, world: &mut World);
    fn reload_technologies(&mut self, player: PlayerId, world: &mut World);

    /// The message of a selecting click or lasso applied to the editor's selection and released.
    fn editor_click(&mut self, message: &NetMessage, world: &mut World);
    fn editor_lasso(&mut self, message: &NetMessage, world: &mut World);
    /// The editor's click at the mouse; the message that deselects, if it does.
    fn deselect_at_mouse(&mut self, rotating: bool, world: &mut World) -> Option<NetMessage>;
    /// The selected units in the rectangle deselected.
    fn deselect_in(&mut self, rectangle: GeRectangle, world: &mut World);
    fn update_object_selection(&mut self, world: &mut World);
    fn set_load_text(&mut self, text: &[u8]);
    /// The editor's current tab resumed.
    fn resume_tab(&mut self, world: &mut World);
    fn run_paint(&mut self, paint: &PaintRef, world: &mut World);
    fn run_whole(&mut self, action: &SewActionRef, world: &mut World);
}

/// A saved game to write.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameSave<'a> {
    pub file: &'a [u8],
    pub description: &'a [u8],
}

/// All of the game an action can reach.
pub trait GaHost: CalamityHost + ViewHost + SessionHost + EditorHost {}
impl<T: CalamityHost + ViewHost + SessionHost + EditorHost> GaHost for T {}

/// The camera object must be focused in mode 3 and updated once before
/// returning to mode 2. Switching back early loses the new target.
#[derive(Debug, PartialEq)]
#[cfg_attr(test, allow(dead_code))]
pub(super) enum FollowStep {
    SetZoom(f32),
    SetMode(i32),
    Focus(UnitHandle),
    MarkChanged,
    Update(f32),
}

pub(super) fn follow_steps(unit: UnitHandle) -> [FollowStep; 6] {
    use FollowStep::*;
    [SetZoom(0.0), SetMode(3), Focus(unit), MarkChanged, Update(0.0), SetMode(2)]
}

/// A player's part in the migration. An empty slot is the current player's when that one is empty too.
pub(super) fn migration_player(
    player: Option<ee_sim::world::PlayerView<'_>>,
    current: Option<PlayerHandle>,
) -> MigrationPlayer {
    let current = player.map(|p| p.key()) == current;
    let Some(player) = player else { return MigrationPlayer { current, ..Default::default() } };
    let p = player.player();
    MigrationPlayer {
        slot: MigrationSlot::of(NetSlot::from_wire(p.rts.slot)),
        behind_firewall: p.fields.behind_firewall,
        human: p.objects.human_player.is_some(),
        current,
    }
}

/// The units remembered on a tile, one for each player that does.
pub(super) fn remembered(tile: TileHandle, world: &World) -> Vec<DoppelgangerId> {
    crate::gamecpp::map::tile_doppelgangers(tile, world)
}

/// Who remembers it. Fog orders match the viewer: the remembered fish itself belongs to Gaia.
pub(super) fn remembered_by(tile: TileHandle, index: usize, world: &World) -> Option<PlayerHandle> {
    let image = world.doppelganger(remembered(tile, world)[index])?;
    image.base.player.live()
}

pub(super) fn remembered_unit(tile: TileHandle, index: usize, world: &World) -> Option<UnitHandle> {
    let image = world.doppelganger(remembered(tile, world)[index])?;
    image.base.unit.live()
}

/// The centre of a selection's bounds, in the record's order: bottom, left, right, top.
pub(super) fn bounds_center([bottom, left, right, top]: [f32; 4]) -> [f32; 2] {
    [(right - left) * 0.5 + left, (bottom - top) * 0.5 + top]
}

/// The first `%s` of a format string filled with a name, terminated for the chat log.
pub(super) fn format_name(format: &[u8], name: &[u8]) -> Vec<u8> {
    let mut out = match format.windows(2).position(|w| w == b"%s") {
        Some(at) => [&format[..at], name, &format[at + 2..]].concat(),
        None => format.to_vec(),
    };
    out.push(0);
    out
}

/// Both volumes set to 0; what they were. (`true`: the music's, else the master volume.)
pub(super) fn mute(volume: impl Fn(bool) -> f32, mut set: impl FnMut(bool, f32)) -> Volumes {
    let volumes = Volumes { master: volume(false), music: volume(true) };
    set(false, 0.0);
    set(true, 0.0);
    volumes
}

/// The memory file written to `spec`, behind its length; nothing when the file does not open.
pub(super) fn write_memory_file(memory: &mut MemFile, spec: &mut TempSpec) {
    let file = GameFile::of_temp(spec);
    let _ = file.as_file_mut().create();
    if file.as_file_mut().open(ee_base::lle_enums::FileAccess::Write).is_ok() {
        let _ = memory.save(file);
        let _ = file.as_file_mut().close();
    }
}

/// What a client knows of the game, for the server that takes over from the lost host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ClientState {
    pub turns: u32,
    pub tick: u32,
    pub selection: u8,
}

/// The steps of a client's promotion to host.
pub(super) trait Promotion {
    /// A chat log line: the string, with the name in it if it has a place for one.
    fn chat_line(&mut self, string: u32, name: &[u8]);
    fn client_state(&mut self) -> ClientState;
    fn close_session(&mut self);
    fn start_migrated_server(&mut self, state: ClientState);
}

/// The client's state is read before its session goes.
pub(super) fn promote(host: &mut impl Promotion, old_host: &[u8]) {
    host.chat_line(IDS_HOST_IS_GONE, old_host);
    host.chat_line(IDS_YOU_ARE_BEING_PROMOTED_TO_HOST, b"");
    let state = host.client_state();
    host.close_session();
    host.start_migrated_server(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_keeps_slot_flags_and_compares_handles_even_for_an_empty_slot() {
        use ee_sim::world::{player::Player, PlayerView};
        assert_eq!(migration_player(None, None), MigrationPlayer { current: true, ..Default::default() });
        let (mut world, mut other, mut p) = (World::new(), Player::default(), Player::default());
        world.name_player(&mut other);
        assert_eq!(migration_player(None, Some(other.handle())), MigrationPlayer::default());
        p.rts.slot = 0xfe;
        p.fields.behind_firewall = true;
        world.name_player(&mut p);
        let view = PlayerView::from_player(&p);
        let expected =
            MigrationPlayer { slot: MigrationSlot::Server, behind_firewall: true, human: false, current: true };
        assert_eq!(migration_player(Some(view), Some(view.key())), expected);
    }

    #[test]
    fn camera_follow_in_the_original_order() {
        use FollowStep::*;
        let unit = UnitHandle::from_raw(4).unwrap();
        assert_eq!(follow_steps(unit), [SetZoom(0.0), SetMode(3), Focus(unit), MarkChanged, Update(0.0), SetMode(2)]);
    }

    #[test]
    fn group_center_is_the_bounds_center() {
        // bottom 10, left 2, right 6, top 4
        assert_eq!(bounds_center([10.0, 2.0, 6.0, 4.0]), [4.0, 7.0]);
    }

    #[test]
    fn a_format_takes_the_name_once() {
        assert_eq!(format_name(b"The host '%s' is gone! %s", b"A%sB"), b"The host 'A%sB' is gone! %s\0");
        assert_eq!(format_name(b"100%", b"A"), b"100%\0");
        assert_eq!(format_name(b"", b"A"), b"\0");
    }

    #[test]
    fn mute_answers_the_volumes() {
        let mut set = Vec::new();
        let volumes = mute(|music| if music { 0.25 } else { 0.5 }, |music, volume| set.push((music, volume)));
        assert_eq!(volumes, Volumes { master: 0.5, music: 0.25 });
        assert_eq!(set, [(false, 0.0), (true, 0.0)]);
    }

    #[test]
    fn quick_write_saves_only_when_open() {
        let folder = std::env::temp_dir().join(format!("ee_quick_write_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut memory = MemFile::new(0x40, 100);
        memory.file().write_text(b"game").unwrap();
        let mut write = |path: &std::path::Path| {
            let mut spec = TempSpec::startup();
            // (the game's form of the path: the POSIX layer maps it back)
            let native = path.display().to_string();
            let game = if cfg!(windows) { native } else { format!("C:{}", native.replace('/', "\\")) };
            spec.0.init_path(game.as_bytes(), b"", b"");
            write_memory_file(&mut memory, &mut spec);
            assert!(!spec.0.as_file().is_open());
        };
        write(&folder.join("no folder").join("quick.scn"));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        write(&folder.join("quick.scn"));
        assert_eq!(std::fs::read(folder.join("quick.scn")).unwrap(), b"\x04\0\0\0game");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn promote_keeps_the_ticks_and_selection() {
        #[derive(Default)]
        struct Client {
            closed: bool,
            log: Vec<(u32, Vec<u8>)>,
            server: Option<ClientState>,
        }
        impl Promotion for Client {
            fn chat_line(&mut self, string: u32, name: &[u8]) {
                self.log.push((string, name.to_vec()));
            }
            fn client_state(&mut self) -> ClientState {
                assert!(!self.closed, "the session's state is read before it goes");
                ClientState { turns: 11, tick: 22, selection: 7 }
            }
            fn close_session(&mut self) {
                self.closed = true;
            }
            fn start_migrated_server(&mut self, state: ClientState) {
                assert!(self.closed, "one session at a time");
                self.server = Some(state);
            }
        }
        let mut client = Client::default();
        promote(&mut client, b"Anna");
        let lines = [(IDS_HOST_IS_GONE, b"Anna".to_vec()), (IDS_YOU_ARE_BEING_PROMOTED_TO_HOST, Vec::new())];
        assert_eq!(client.log, lines);
        assert_eq!(client.server, Some(ClientState { turns: 11, tick: 22, selection: 7 }));
    }

    #[test]
    fn fog_target_identifies_each_viewer_of_the_same_resource() {
        use ee_sim::units::obj_fields::ImageLink;

        let mut world = World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        world.name_map(&mut map);
        map.reserve_tiles(1);
        let (index, key) = map.take_next_tile(0.0).unwrap();
        let tile = map.tile_by_array_index_mut(index as usize).unwrap();
        for viewer in [11, 22] {
            let mut image = ee_sim::units::obj_fields::DoppelgangerObj::default();
            image.base.player = ImageLink::to(PlayerHandle::from_raw(viewer));
            image.base.unit = ImageLink::to(UnitHandle::from_raw(33));
            tile.add_doppelganger(world.register_doppelganger(image));
        }
        world.install_map(map);

        let tile = key.unwrap();
        assert_eq!(remembered(tile, &world).len(), 2);
        for (slot, viewer) in [(0, 11), (1, 22)] {
            assert_eq!(remembered_by(tile, slot, &world), PlayerHandle::from_raw(viewer));
            assert_eq!(remembered_unit(tile, slot, &world), UnitHandle::from_raw(33));
        }
    }
}
