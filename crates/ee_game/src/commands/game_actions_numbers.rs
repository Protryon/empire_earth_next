//! The original's numbers for what the game's actions ask (`Actions/EEARust.cpp`'s one entry point: an operation, a
//! field, an object, eight integers and eight floats in and out). The golden log (`golden_game_actions.txt`) recorded
//! them. A [`Numbered`] test host answers them, and is every typed host of `game_actions_host.rs`.
//!
//! The arguments the game never read are not asked for: the log's reader leaves them out (`game_actions_golden.rs`).

use crate::commands::game_actions::CastFeedback;
use ee_base::math::types::{Ge3DPlane, Ge3DPoint, GeRectangle, GeVector};
use ee_sim::game_ids::{EEGraphicEffectID, EEImprovementKind, EESoundID};
use ee_sim::ids::FamilyId;
use ee_sim::ids::{
    CalamityClassHandle, ClassId, NetSlot, PlayerHandle, PlayerId, TechnologyId, TileHandle, UnitClassHandle,
    UnitHandle,
};
use ee_sim::message_ids::GameMessageKind;
use ee_sim::unit_ids::{EEUnitCategory, UnitKinds};
use ee_sim::World;

use crate::commands::game_actions::{ActionValue, EeScreensGaFields, ViewCommand};
use crate::commands::game_actions_host::*;
use crate::editor::{editor_actions::PaintRef, editor_whole::SewActionRef};
use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::gamecpp::mrecord;
use crate::gamecpp::persistent::MemFile;
use crate::lle::nemsg::NetMessage;

/// A quick save that holds the log's number of it.
pub(super) fn numbered_file(number: i64) -> MemFile {
    let mut file = MemFile::new(8, 1);
    file.file().write_text(&number.to_le_bytes()).expect("written");
    file
}

fn file_number(file: &mut MemFile) -> u64 {
    u64::from_le_bytes(file.contents().try_into().expect("a number"))
}

// ---- the operations ----
pub(super) const POST: u32 = 1;
pub(super) const SEND: u32 = 2;
/// The log's destructor gave back the message it had not sent.
pub(super) const MESSAGE_RELEASE: u32 = 3;
pub(super) const SELECT_UNITS: u32 = 4;
/// The log recorded the class count before a lasso.
pub(super) const CLASS_COUNT: u32 = 5;
const SAVED_GROUP_RESET: u32 = 6;
const MOUSE: u32 = 7;
const MOUSE_FROZEN: u32 = 8;
pub(super) const PICK: u32 = 9;
const REFERENCE: u32 = 10;
const RELEASE: u32 = 11;
/// A unit's member (`U_*`; the second integer set: the object is the complex unit).
pub(super) const UNIT: u32 = 12;
/// A unit's class's member (`C_*`).
pub(super) const CLASS: u32 = 13;
pub(super) const GROUP: u32 = 14;
pub(super) const PLAYER: u32 = 15;
pub(super) const FIRST_SELECTED: u32 = 16;
pub(super) const POINT_TILE: u32 = 17;
pub(super) const TILE: u32 = 18;
const CAN_GATHER: u32 = 19;
const FARM_DROP_SITES: u32 = 20;
const CAN_HEAL: u32 = 21;
const MAP: u32 = 22;
const EFFECT: u32 = 23;
pub(super) const WORLD_UNIT: u32 = 24;
pub(super) const TECH: u32 = 25;
pub(super) const CALAMITY: u32 = 26;
pub(super) const CAMERA: u32 = 27;
pub(super) const MINIMAP: u32 = 28;
pub(super) const SCROLL: u32 = 29;
pub(super) const NET: u32 = 30;
pub(super) const EDITOR: u32 = 31;

// ---- the fields the tests name ----
pub(super) const U_ID: i64 = 0;
pub(super) const U_PLAYER_ID: i64 = 1;
pub(super) const U_PLAYER: i64 = 2;
pub(super) const U_COMPLEX: i64 = 3;
pub(super) const U_TILE_NODE: i64 = 4;
pub(super) const U_HIT_POINTS: i64 = 7;
pub(super) const U_BUILT: i64 = 14;
pub(super) const U_FOOTPRINT_VISIBLE: i64 = 16;
pub(super) const U_TILE: i64 = 17;
pub(super) const U_CONTAINER: i64 = 20;
pub(super) const U_POSITION: i64 = 25;
pub(super) const C_TYPE: i64 = 0;
pub(super) const C_TARGETABLE: i64 = 13;
pub(super) const G_COUNT: i64 = 0;
pub(super) const P_HANDLE: i64 = 0;
pub(super) const P_ID: i64 = 1;
pub(super) const P_ENEMY: i64 = 2;
/// The current player's id once more, by the world's index of it.
pub(super) const P_CURRENT_ID: i64 = 3;
pub(super) const T_REMEMBERED_COUNT: i64 = 0;
pub(super) const T_REMEMBERED_BY: i64 = 1;
pub(super) const T_REMEMBERED_UNIT: i64 = 2;
pub(super) const K_CAN_PRODUCE: i64 = 0;
pub(super) const K_TILE_SIZE: i64 = 1;
pub(super) const A_WORLD_POINT: i64 = 0;
pub(super) const S_SPEED: i64 = 0;
pub(super) const S_EDGES: i64 = 1;
pub(super) const S_POLL_RUNNING: i64 = 2;
pub(super) const S_POLL: i64 = 3;
pub(super) const S_POLL_START: i64 = 4;
pub(super) const S_POLL_STOP: i64 = 5;
/// The EE1 lobby's room rejoined, and its answer about a firewall: both gone with that lobby.
pub(super) const N_LOBBY_REJOIN: i64 = 4;
pub(super) const N_FIREWALL: i64 = 12;
pub(super) const N_NEW_CLIENT: i64 = 16;
pub(super) const N_REQUEST: i64 = 22;
pub(super) const E_RESET_COUNT: i64 = 4;
const E_QUICK_SAVE: i64 = 14;
const E_QUICK_WRITE: i64 = 15;
const E_DELETE_FILE: i64 = 18;
pub(super) const E_OBJECT_SELECTION: i64 = 19;
pub(super) const E_LOAD_TEXT: i64 = 20;

/// What the editor's kinds of actions ask of the editor (never in the log).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum EditorCall {
    Click(usize),
    Lasso(usize),
    /// A click at the mouse; the answer: the message that deselects.
    ClickExecute {
        rotating: bool,
    },
    LassoInRectangle {
        rectangle: GeRectangle,
    },
    PaintRun(PaintRef),
    WholeRun(SewActionRef),
}

/// What a calamity's operations carry from one call to the next: the original passed the pointed tile and the world
/// point back into the class, which could move the point. The game's classes ask for neither.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pointed {
    tile: PointedTile,
    /// The point as the action has it, and as the log's class left it.
    world: [f32; 3],
    moved: [f32; 3],
}

/// The message that stands for the log's message `number` (0: none).
pub(super) fn numbered(number: usize) -> Option<NetMessage> {
    let value = mrecord::EeGamecppMrValue::integer(number as i64);
    (number != 0).then(|| mrecord::new_record(GameMessageKind::ReplantFarms, &[value]))
}

pub(super) fn number_of(message: &NetMessage) -> usize {
    mrecord::word(message, 1) as usize
}

/// A host that answers numbers.
pub(super) trait Numbered {
    fn op(&mut self, op: u32, object: u64, i: &mut [i64; 8], f: &mut [f32; 8]) -> i64;
    fn message(&mut self, kind: u32, values: &[ActionValue]) -> usize;
    fn pointed(&mut self) -> &mut Pointed;
    fn view(&mut self, command: ViewCommand);
    fn zoom(&mut self) -> f32;
    fn select(&mut self, rectangle: GeRectangle, class: Option<ClassId>, kind: GameMessageKind) -> usize;
    fn editor(&mut self, call: EditorCall) -> i64;
    /// An action put in the queue, after the question that stands for it in the log.
    fn posted(&mut self, action: GameAction);
    /// The name of a quick save or load.
    fn quick_name(&mut self, _name: &[u8]) {}

    fn call(&mut self, op: u32, object: u64, i: &[i64], f: &[f32]) -> (i64, [i64; 8], [f32; 8]) {
        let (mut ints, mut floats) = ([0; 8], [0.0; 8]);
        ints[..i.len()].copy_from_slice(i);
        floats[..f.len()].copy_from_slice(f);
        let answer = self.op(op, object, &mut ints, &mut floats);
        (answer, ints, floats)
    }
    fn ask(&mut self, op: u32, object: u64, i: &[i64]) -> i64 {
        self.call(op, object, i, &[]).0
    }
    fn of_unit(&mut self, unit: UnitHandle, field: i64) -> i64 {
        self.ask(UNIT, unit.raw(), &[field])
    }
    fn of_class(&mut self, unit: UnitHandle, field: i64) -> i64 {
        self.ask(CLASS, unit.raw(), &[field])
    }
    fn found_unit(&mut self, op: u32, object: u64, i: &[i64]) -> Option<UnitHandle> {
        UnitHandle::from_raw(self.ask(op, object, i) as u64)
    }
    fn net(&mut self, i: &[i64]) -> i64 {
        self.ask(NET, 0, i)
    }
}

impl<T: Numbered> SelectHost for T {
    fn record(&mut self, kind: GameMessageKind, values: &[ActionValue]) -> NetMessage {
        numbered(self.message(kind as u32, values)).unwrap()
    }
    fn select_units(
        &mut self,
        _: &mut EeScreensGaFields,
        rectangle: GeRectangle,
        class: Option<ClassId>,
        kind: GameMessageKind,
        _: &mut World,
    ) -> Option<NetMessage> {
        numbered(self.select(rectangle, class, kind))
    }
    fn post(&mut self, action: GameAction) {
        self.ask(POST, 0, &[]);
        self.posted(action);
    }
    fn mouse(&mut self) -> [f32; 2] {
        let (_, _, f) = self.call(MOUSE, 0, &[], &[]);
        [f[0], f[1]]
    }
    fn pick(&mut self, at: [f32; 2], prefer_resources: bool, _: &mut World) -> Option<UnitHandle> {
        UnitHandle::from_raw(self.call(PICK, 0, &[prefer_resources.into()], &at).0 as u64)
    }
    fn reference(&mut self, unit: UnitHandle, _: &mut World) {
        self.ask(REFERENCE, unit.raw(), &[]);
    }
    fn release(&mut self, unit: UnitHandle, _: &mut World) {
        self.ask(RELEASE, unit.raw(), &[]);
    }
    fn unit_id(&mut self, unit: UnitHandle, _: &World) -> u32 {
        self.of_unit(unit, U_ID) as u32
    }
}

struct TargetQueries<'a, T>(&'a mut T);
impl<T: Numbered> ee_sim::controls::TargetHost for TargetQueries<'_, T> {
    fn can_gather(&mut self, worker: UnitHandle, target: UnitHandle, _: &World) -> bool {
        self.0.ask(CAN_GATHER, worker.raw(), &[target.raw() as i64]) != 0
    }
    fn can_heal(&mut self, healer: Option<UnitHandle>, patient: Option<UnitHandle>, _: &World) -> bool {
        self.0.ask(CAN_HEAL, UnitHandle::opt_raw(healer), &[UnitHandle::opt_raw(patient) as i64]) != 0
    }
    fn category(&mut self, unit: UnitHandle, _: &World) -> Option<EEUnitCategory> {
        EEUnitCategory::from_id(self.0.of_class(unit, 1) as u32)
    }
    fn class(&mut self, unit: UnitHandle, _: &World) -> Option<UnitClassHandle> {
        UnitClassHandle::from_raw(self.0.of_unit(unit, 19) as u64)
    }
    fn complex_unit(&mut self, unit: UnitHandle, _: &World) -> Option<UnitHandle> {
        self.0.found_unit(UNIT, unit.raw(), &[U_COMPLEX])
    }
    fn family(&mut self, unit: UnitHandle, _: &World) -> FamilyId {
        FamilyId::new(self.0.of_class(unit, 2) as i32)
    }
    fn first_selected(&mut self, world: &World) -> Option<UnitHandle> {
        self.0.first_selected(world)
    }
    fn group_contains(&mut self, unit: Option<UnitHandle>, _: &World) -> bool {
        self.0.ask(GROUP, UnitHandle::opt_raw(unit), &[7]) != 0
    }
    fn group_count_of(&mut self, category: EEUnitCategory, world: &World) -> usize {
        self.0.group_count_of(category, world)
    }
    fn group_first_of(&mut self, category: EEUnitCategory, _: &World) -> Option<UnitHandle> {
        self.0.found_unit(GROUP, 0, &[5, category as i64])
    }
    fn group_first_with(&mut self, kind: UnitKinds, _: &World) -> Option<UnitHandle> {
        self.0.found_unit(GROUP, 0, &[6, kind.bits().into()])
    }
    fn group_size(&mut self, world: &World) -> usize {
        self.0.group_size(world)
    }
    fn has_air_traffic(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_class(unit, 4) != 0
    }
    fn has_resource(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_unit(unit, 9) != 0
    }
    fn hit_points(&mut self, unit: UnitHandle, _: &World) -> i64 {
        self.0.of_unit(unit, U_HIT_POINTS)
    }
    fn is_air_base(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_class(unit, 11) != 0
    }
    fn is_animal(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_class(unit, 3) as i32 != ee_sim::world::unit_class_fields::NO_ANIMAL
    }
    fn is_built(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_unit(unit, U_BUILT) != 0
    }
    fn is_complex_built(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.ask(UNIT, unit.raw(), &[U_BUILT, 1]) != 0
    }
    fn is_drop_site(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_class(unit, 9) != 0
    }
    fn is_enemy(&mut self, player: PlayerId, _: &World) -> bool {
        self.0.ask(PLAYER, 0, &[P_ENEMY, player.raw().into()]) != 0
    }
    fn is_land_building(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_class(unit, 8) != 0
    }
    fn is_medic(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_class(unit, 12) != 0
    }
    fn is_transport(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_class(unit, 10) != 0
    }
    fn location(&mut self, unit: UnitHandle, _: &World) -> [f32; 2] {
        let (_, _, f) = self.0.call(UNIT, unit.raw(), &[18], &[]);
        [f[0], f[1]]
    }
    fn max_hit_points(&mut self, unit: UnitHandle, _: &World) -> i64 {
        self.0.of_unit(unit, 8)
    }
    fn on_tile(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.0.of_unit(unit, U_TILE_NODE) != 0
    }
    fn only_drop_site(&mut self, farm: Option<UnitHandle>, _: &World) -> Option<u32> {
        let (count, i, _) = self.0.call(FARM_DROP_SITES, UnitHandle::opt_raw(farm), &[], &[]);
        (count == 1).then_some(i[0] as u32)
    }
    fn resource_amount(&mut self, unit: UnitHandle, _: &World) -> i64 {
        self.0.of_unit(unit, 10)
    }
    fn unit_id(&mut self, unit: UnitHandle, world: &World) -> u32 {
        self.0.unit_id(unit, world)
    }
    fn unit_player(&mut self, unit: UnitHandle, _: &World) -> Option<PlayerHandle> {
        PlayerHandle::from_raw(self.0.of_unit(unit, U_PLAYER) as u64)
    }
    fn unit_player_id(&mut self, unit: UnitHandle, _: &World) -> PlayerId {
        PlayerId::from_index(self.0.of_unit(unit, U_PLAYER_ID) as usize).expect("a player's number")
    }
    fn unit_tile_x(&mut self, unit: UnitHandle, _: &World) -> i32 {
        self.0.of_unit(unit, 5) as i32
    }
    fn unit_tile_y(&mut self, unit: UnitHandle, _: &World) -> i32 {
        self.0.of_unit(unit, 6) as i32
    }
    fn unit_type(&mut self, unit: UnitHandle, _: &World) -> ClassId {
        ClassId::from_record(self.0.of_class(unit, C_TYPE) as i32).unwrap_or_default()
    }
    fn valid_tile(&mut self, at: [i32; 2], world: &World) -> bool {
        self.0.valid_tile(at, world)
    }
    fn world_unit(&mut self, id: i32, world: &World) -> Option<UnitHandle> {
        self.0.world_unit(id, world)
    }
}

impl<T: Numbered> OrderHost for T {
    fn targeting(&mut self) -> impl ee_sim::controls::TargetHost + '_ {
        TargetQueries(self)
    }

    fn send(&mut self, message: NetMessage) {
        self.ask(SEND, number_of(&message) as u64, &[]);
    }
    fn reset_saved_group(&mut self, _: &mut World) {
        self.ask(SAVED_GROUP_RESET, 0, &[]);
    }
    fn click_effect(
        &mut self,
        on: Option<UnitHandle>,
        at: [f32; 3],
        effect: EEGraphicEffectID,
        player: PlayerId,
        _: &mut World,
    ) {
        self.call(EFFECT, UnitHandle::opt_raw(on), &[effect as i64, player.raw().into()], &at);
    }

    fn player(&mut self, _: &World) -> Option<PlayerHandle> {
        PlayerHandle::from_raw(self.ask(PLAYER, 0, &[P_HANDLE]) as u64)
    }
    fn player_id(&mut self, _: &World) -> Option<PlayerId> {
        PlayerId::from_index(self.ask(PLAYER, 0, &[P_ID]) as usize)
    }

    fn group_size(&mut self, _: &World) -> usize {
        self.ask(GROUP, 0, &[G_COUNT]) as usize
    }
    fn group_kinds(&mut self, _: &World) -> UnitKinds {
        UnitKinds::from_bits(self.ask(GROUP, 0, &[1]) as u32)
    }
    fn group_count_of(&mut self, category: EEUnitCategory, _: &World) -> usize {
        self.ask(GROUP, 0, &[2, category as i64]) as usize
    }
    fn group_unit(&mut self, index: usize, _: &World) -> Option<UnitHandle> {
        self.found_unit(GROUP, 0, &[3, index as i64])
    }
    fn group_type_count(&mut self, unit_type: ClassId, _: &World) -> i64 {
        self.ask(GROUP, 0, &[4, unit_type.raw().into()])
    }
    fn group_enters_forest(&mut self, _: &World) -> bool {
        self.ask(GROUP, 0, &[8]) != 0
    }
    fn group_center(&mut self, _: &World) -> [f32; 2] {
        let (_, _, f) = self.call(GROUP, 0, &[9], &[]);
        [f[0], f[1]]
    }
    fn group_first_id(&mut self, _: &World) -> u32 {
        self.ask(GROUP, 0, &[10]) as u32
    }
    fn first_selected(&mut self, _: &World) -> Option<UnitHandle> {
        let (found, i, _) = self.call(FIRST_SELECTED, 0, &[], &[]);
        UnitHandle::from_raw(i[0] as u64).filter(|_| found != 0)
    }

    fn world_unit(&mut self, id: i32, _: &World) -> Option<UnitHandle> {
        self.found_unit(WORLD_UNIT, 0, &[id.into()])
    }
    fn is_animal_on_map(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_unit(unit, 11) != 0
    }
    fn is_disabled(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_unit(unit, 12) != 0
    }
    fn is_protected(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_unit(unit, 13) != 0
    }
    fn is_seen(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_unit(unit, 15) != 0
    }
    fn footprint_visible(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_unit(unit, U_FOOTPRINT_VISIBLE) != 0
    }
    fn unit_tile(&mut self, unit: UnitHandle, _: &World) -> Option<TileHandle> {
        TileHandle::from_raw(self.of_unit(unit, U_TILE) as u64)
    }

    fn can_rally(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_class(unit, 5) != 0
    }
    fn is_tower(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_class(unit, 6) != 0
    }
    fn is_tree(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_class(unit, 7) != 0
    }
    fn is_targetable(&mut self, unit: UnitHandle, _: &World) -> bool {
        self.of_class(unit, C_TARGETABLE) != 0
    }

    fn point_tile(&mut self, at: [f32; 2], water: bool, _: &World) -> PointedTile {
        let (hit, i, _) = self.call(POINT_TILE, 0, &[water.into()], &at);
        let tile =
            PointedTile { hit: hit != 0, tile: TileHandle::from_raw(i[1] as u64), at: [i[2] as i32, i[3] as i32] };
        self.pointed().tile = tile;
        tile
    }
    fn tile_visible(&mut self, tile: TileHandle, _: &World) -> bool {
        self.ask(TILE, tile.raw(), &[3]) != 0
    }
    fn tile_unit(&mut self, tile: TileHandle, index: usize, _: &World) -> Option<UnitHandle> {
        self.found_unit(TILE, tile.raw(), &[4, index as i64])
    }
    fn remembered_count(&mut self, tile: TileHandle, _: &World) -> usize {
        self.ask(TILE, tile.raw(), &[T_REMEMBERED_COUNT]) as usize
    }
    fn remembered_by(&mut self, tile: TileHandle, index: usize, _: &World) -> Option<PlayerHandle> {
        PlayerHandle::from_raw(self.ask(TILE, tile.raw(), &[T_REMEMBERED_BY, index as i64]) as u64)
    }
    fn remembered_unit(&mut self, tile: TileHandle, index: usize, _: &World) -> Option<UnitHandle> {
        self.found_unit(TILE, tile.raw(), &[T_REMEMBERED_UNIT, index as i64])
    }
    fn valid_tile(&mut self, [x, y]: [i32; 2], _: &World) -> bool {
        self.ask(MAP, 0, &[0, x.into(), y.into()]) != 0
    }
    fn mesh_z(&mut self, at: [f32; 2], _: &World) -> f32 {
        self.call(MAP, 0, &[1], &at).2[0]
    }
    fn tile_height(&mut self, [x, y]: [i32; 2], _: &World) -> Option<f32> {
        let (found, _, f) = self.call(MAP, 0, &[2, x.into(), y.into()], &[]);
        (found != 0).then_some(f[0])
    }
    fn closest_tile(&mut self, at: [f32; 2], _: &World) -> [i32; 2] {
        let (_, i, _) = self.call(MAP, 0, &[3], &at);
        [i[0] as i32, i[1] as i32]
    }
}

impl<T: Numbered> CalamityHost for T {
    fn can_produce(&mut self, technology: TechnologyId, _: &mut World) -> bool {
        self.ask(TECH, 0, &[K_CAN_PRODUCE, technology.raw().into()]) != 0
    }
    fn tile_size(&mut self, technology: TechnologyId, _: &World) -> Option<i64> {
        Some(self.ask(TECH, 0, &[K_TILE_SIZE, technology.raw().into()]))
    }
    fn technology_has_type(&mut self, technology: TechnologyId, unit_type: ClassId, _: &World) -> bool {
        self.ask(TECH, 0, &[2, technology.raw().into(), unit_type.raw().into()]) != 0
    }
    fn world_point(&mut self, screen: [f32; 2], _: &World) -> [f32; 3] {
        let (_, _, f) = self.call(CALAMITY, 0, &[A_WORLD_POINT], &screen);
        let point = [f[0], f[1], f[2]];
        (self.pointed().world, self.pointed().moved) = (point, point);
        point
    }
    fn default_target(&mut self, class: Option<CalamityClassHandle>, _: &mut World) -> i32 {
        let Pointed { tile: PointedTile { hit, at: [x, y], .. }, moved, .. } = *self.pointed();
        let class = CalamityClassHandle::opt_raw(class);
        let (id, _, f) = self.call(CALAMITY, class, &[1, x.into(), y.into(), hit.into()], &moved);
        self.pointed().moved = [f[0], f[1], f[2]];
        id as i32
    }
    fn show_order(&mut self, at: [f32; 2], unit: Option<UnitHandle>, _: &mut World) {
        self.call(CALAMITY, 0, &[2, UnitHandle::opt_raw(unit) as i64], &at);
    }
    fn can_cast(&mut self, class: Option<CalamityClassHandle>, cast: &CastAt, _: &World) -> CastFeedback {
        let Pointed { world, moved, .. } = *self.pointed();
        assert_eq!(cast.point, world, "a cast is checked at the pointed place");
        let CastAt { caster, tile: [x, y], on_unit, target, .. } = *cast;
        let target = UnitHandle::opt_raw(target) as i64;
        let i = [3, caster.raw() as i64, x.into(), y.into(), on_unit.into(), target];
        let (valid, _, f) = self.call(CALAMITY, CalamityClassHandle::opt_raw(class), &i, &moved);
        self.pointed().moved = [f[0], f[1], f[2]];
        CastFeedback::from_record(valid as i32)
    }
    fn active_group_size(&mut self, _: &World) -> usize {
        self.ask(GROUP, 0, &[11]) as usize
    }
    fn active_group_unit(&mut self, index: usize, _: &World) -> Option<UnitHandle> {
        self.found_unit(GROUP, 0, &[12, index as i64])
    }
}

impl<T: Numbered> ViewHost for T {
    fn change_view(&mut self, command: ViewCommand, _: &mut World) {
        self.view(command);
    }
    fn camera_zoom(&mut self) -> f32 {
        self.zoom()
    }
    fn minimap_point(&mut self, _: &EeScreensGaFields, _: &World) -> [f32; 2] {
        let (_, _, f) = self.call(MINIMAP, 0, &[], &[]);
        [f[0], f[1]]
    }
    fn has_map(&mut self, _: &World) -> bool {
        self.ask(MAP, 0, &[5]) != 0
    }
    fn side_planes(&mut self, _: &World) -> [Ge3DPlane; 4] {
        [0, 1, 2, 3].map(|side| {
            let (_, _, f) = self.call(MAP, 0, &[4, side], &[]);
            Ge3DPlane { point: Ge3DPoint { x: f[0], y: f[1], z: f[2] }, normal: GeVector::new(f[3], f[4], f[5]) }
        })
    }
    fn next_event(&mut self, _: &mut World) -> Option<[i32; 2]> {
        let (found, i, _) = self.call(PLAYER, 0, &[4], &[]);
        // (the recordings hold -10000 for the event of a unit off the map)
        (found != 0 && !i[..2].contains(&-10000)).then_some([i[0] as i32, i[1] as i32])
    }
    fn container(&mut self, unit: UnitHandle, _: &World) -> Option<UnitHandle> {
        self.found_unit(UNIT, unit.raw(), &[U_CONTAINER, 1])
    }
    fn position(&mut self, unit: UnitHandle, _: &World) -> [f32; 3] {
        let (_, _, f) = self.call(UNIT, unit.raw(), &[U_POSITION, 1], &[]);
        [f[0], f[1], f[2]]
    }
    fn unit_tile_height(&mut self, unit: UnitHandle, _: &World) -> f32 {
        self.call(UNIT, unit.raw(), &[21], &[]).2[0]
    }

    fn mouse_frozen(&mut self) -> bool {
        self.ask(MOUSE_FROZEN, 0, &[]) != 0
    }
    fn scroll_speed(&mut self) -> f32 {
        self.call(SCROLL, 0, &[S_SPEED], &[]).2[0]
    }
    fn scroll_edges(&mut self, _: &EeScreensGaFields) -> GeRectangle {
        let (_, _, f) = self.call(SCROLL, 0, &[S_EDGES], &[]);
        GeRectangle { left: f[0], top: f[1], right: f[2], bottom: f[3] }
    }
    fn scroll_timer_running(&mut self, _: &EeScreensGaFields) -> bool {
        self.ask(SCROLL, 0, &[S_POLL_RUNNING]) != 0
    }
    fn scroll_timer_poll(&mut self, _: &mut EeScreensGaFields) -> u32 {
        self.ask(SCROLL, 0, &[S_POLL]) as u32
    }
    fn scroll_timer_start(&mut self, _: &mut EeScreensGaFields) {
        self.ask(SCROLL, 0, &[S_POLL_START]);
    }
    fn scroll_timer_stop(&mut self, _: &mut EeScreensGaFields) {
        self.ask(SCROLL, 0, &[S_POLL_STOP]);
    }
}

impl<T: Numbered> SessionHost for T {
    fn leave_screen(&mut self, _: &mut World) {
        self.net(&[5]);
    }
    fn show_string(&mut self, id: u32, restart_client: bool) {
        self.net(&[6, id.into(), restart_client.into()]);
    }
    fn is_server(&mut self) -> bool {
        self.net(&[7]) != 0
    }
    fn boot_player(&mut self, _: NetSlot, _: bool, _: bool, _: &mut World) {
        self.net(&[8]);
    }
    fn turns_processed(&mut self) -> bool {
        self.net(&[9]) > 0
    }
    fn user_paused(&mut self, _: &World) -> bool {
        self.net(&[10]) != 0
    }
    fn set_user_paused(&mut self, paused: bool, _: &mut World) {
        self.net(&[11, paused.into()]);
    }

    fn valid_name(&mut self, name: SessionName, _: &[u8]) -> bool {
        self.net(&[13, (name == SessionName::Game).into()]) != 0
    }
    fn has_session(&mut self) -> bool {
        self.net(&[14]) != 0
    }
    fn close_session(&mut self) {
        self.net(&[15]);
    }
    fn start_client(&mut self) {
        self.net(&[N_NEW_CLIENT]);
    }
    fn start_server(&mut self) {
        self.net(&[17]);
    }
    fn is_published(&mut self) -> bool {
        self.net(&[18]) != 0
    }
    fn remember_host(&mut self, _: &[u8], _: &[u8]) {
        self.net(&[19]);
    }
    fn remember_player(&mut self, _: &[u8]) {
        self.net(&[24, 0]);
    }
    fn reset_options(&mut self, _: &mut World) {
        self.net(&[20]);
    }
    fn connect(&mut self, _: &[u8]) -> bool {
        self.net(&[21]) == 0
    }
    fn request_connection(&mut self, _: &[u8], start: bool) {
        self.net(&[N_REQUEST, 0, start.into()]);
    }

    fn begin_migration(&mut self) {
        self.net(&[29]);
    }
    fn has_left_game(&mut self) -> bool {
        self.net(&[30]) != 0
    }
    fn player_count(&mut self, _: &World) -> usize {
        self.net(&[31]) as usize
    }
    fn migration_player(&mut self, index: usize, _: &World) -> MigrationPlayer {
        let (_, i, _) = self.call(NET, 0, &[32, index as i64], &[]);
        MigrationPlayer {
            slot: MigrationSlot::of(NetSlot::from_wire(i[0] as u8)),
            behind_firewall: i[1] != 0,
            human: i[2] != 0,
            current: i[3] != 0,
        }
    }
    fn loading_saved_game(&mut self, _: &World) -> bool {
        self.net(&[33]) != 0
    }
    fn clear_selections(&mut self, _: &mut World) {
        self.net(&[34]);
    }
    fn set_player_slot(&mut self, index: usize, slot: Option<NetSlot>, _: &mut World) {
        self.net(&[35, index as i64, NetSlot::to_wire(slot).into()]);
    }
    fn player_name(&mut self, index: usize, _: &World) -> Vec<u8> {
        self.net(&[36, index as i64, 0]);
        Vec::new()
    }
    fn new_host(&mut self, index: usize, _: &World) -> NewHost {
        self.net(&[36, index as i64, 1]);
        NewHost::default()
    }
    fn become_host(&mut self, _: &[u8], _: &mut World) {
        self.net(&[37]);
    }
    fn wait_for_players(&mut self, players: u32, _: &World) {
        self.net(&[38, players.into()]);
    }
    fn reconnect(&mut self, _: &[u8], _: &NewHost) -> bool {
        self.net(&[39]) == 0
    }
    fn request_reconnection(&mut self, _: &World) {
        self.net(&[40]);
    }
    fn clear_lag(&mut self, _: &mut World) {
        self.net(&[41]);
    }
}

impl<T: Numbered> EditorHost for T {
    fn game_paused(&mut self) -> bool {
        self.ask(EDITOR, 0, &[10]) != 0
    }
    fn pause_server(&mut self, paused: bool) {
        self.ask(EDITOR, 0, &[12, paused.into()]);
    }
    fn update_manufacturing(&mut self) {
        self.ask(EDITOR, 0, &[0]);
    }
    fn mute(&mut self) -> Volumes {
        let (_, _, f) = self.call(EDITOR, 0, &[11], &[]);
        Volumes { master: f[0], music: f[1] }
    }
    fn unmute(&mut self, volumes: Volumes) {
        self.call(EDITOR, 0, &[16], &[volumes.master, volumes.music]);
    }

    fn save_game(&mut self, _: GameSave<'_>, _: &mut World) -> Result<(), Vec<u8>> {
        (self.ask(EDITOR, 0, &[7]) == 0).then_some(()).ok_or_else(Vec::new)
    }
    fn close_form(&mut self) {
        self.ask(EDITOR, 0, &[8]);
    }
    fn show_save_error(&mut self, _: &[u8]) {
        self.ask(EDITOR, 0, &[9]);
    }
    fn quick_load(&mut self, file: &[u8], _: &mut crate::sim_world::ReleasedWorld<'_>) {
        self.quick_name(file);
        self.ask(EDITOR, 0, &[13]);
    }
    fn quick_save(&mut self, file: &[u8], _: &mut World) -> Option<MemFile> {
        self.quick_name(file);
        let saved = self.ask(EDITOR, 0, &[E_QUICK_SAVE]);
        (saved != 0).then(|| numbered_file(saved))
    }
    fn write_quick_save(&mut self, saved: &mut MemFile, _: &[u8]) {
        self.ask(EDITOR, file_number(saved), &[E_QUICK_WRITE]);
    }
    fn delete_file(&mut self, mut file: MemFile) {
        self.ask(EDITOR, file_number(&mut file), &[E_DELETE_FILE]);
    }

    fn held_unit(&mut self, id: u32, _: &World) -> Option<UnitHandle> {
        self.found_unit(UNIT, 0, &[24, 0, id.into()])
    }
    fn unit_hold_id(&mut self, unit: UnitHandle, _: &World) -> u32 {
        self.of_unit(unit, 23) as u32
    }
    fn improvement_level(&mut self, unit: UnitHandle, improvement: EEImprovementKind, _: &World) -> i32 {
        self.ask(UNIT, unit.raw(), &[22, 0, improvement as i64]) as i32
    }
    fn improve(&mut self, unit: UnitHandle, _: EEImprovementKind, lower: bool, _: &mut World) {
        self.ask(EDITOR, unit.raw(), &[1, lower.into()]);
    }
    fn button_sound(&mut self, sound: EESoundID) {
        let sound = match sound {
            EESoundID::kSoundButton1 => 1,
            EESoundID::kSoundButton2 => 2,
            _ => panic!("the improvements have two sounds"),
        };
        self.ask(EDITOR, 0, &[2, sound]);
    }

    fn apply_civilization(&mut self, player: PlayerId, _: &mut World) {
        self.ask(EDITOR, 0, &[3, player.raw().into()]);
    }
    fn reload_technologies(&mut self, player: PlayerId, _: &mut World) {
        self.ask(EDITOR, 0, &[5, player.raw().into()]);
    }

    fn editor_click(&mut self, message: &NetMessage, _: &mut World) {
        self.editor(EditorCall::Click(number_of(message)));
    }
    fn editor_lasso(&mut self, message: &NetMessage, _: &mut World) {
        self.editor(EditorCall::Lasso(number_of(message)));
    }
    fn deselect_at_mouse(&mut self, rotating: bool, _: &mut World) -> Option<NetMessage> {
        numbered(self.editor(EditorCall::ClickExecute { rotating }) as usize)
    }
    fn deselect_in(&mut self, rectangle: GeRectangle, _: &mut World) {
        self.editor(EditorCall::LassoInRectangle { rectangle });
    }
    fn update_object_selection(&mut self, _: &mut World) {
        self.ask(EDITOR, 0, &[E_OBJECT_SELECTION]);
    }
    fn set_load_text(&mut self, _: &[u8]) {
        self.ask(EDITOR, 0, &[E_LOAD_TEXT]);
    }
    fn resume_tab(&mut self, _: &mut World) {
        self.ask(EDITOR, 0, &[17]);
    }
    fn run_paint(&mut self, paint: &PaintRef, _: &mut World) {
        self.editor(EditorCall::PaintRun(paint.clone()));
    }
    fn run_whole(&mut self, action: &SewActionRef, _: &mut World) {
        self.editor(EditorCall::WholeRun(action.clone()));
    }
}
