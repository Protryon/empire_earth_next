//! The HUD hosts' plain world reads answered from `ee_sim::world`'s views (the UI thread lane, round 1) instead of
//! their C++ cases: the main panel group's (`EEUIFMGMainGroup.cpp`, `ee_screenscpp_main_group`), the icon bar's and
//! the portrait's (`EEUICUnitIconBar.cpp`, `EEUICPortrait.cpp`: their `RustOp`s), the improvement button's
//! (`EEUIBUpgrade.cpp`), the command buttons' (`EEUIFMGStatusButton.cpp`'s `EEStatusButtonOp`), the main game form's
//! (`EEUIFMainGame.cpp`) and the status box's view of the selected unit (`EEUIFMGStatusBox.cpp`'s
//! `EEStatusBoxView`). Each answer is its C++ case's statement over the views; an op that is not here goes on to the
//! C++ host (`None`).
//!
//! Units come as handles (`EEUnit*` or `EEComplexUnit*`: the same address, the views' unit handle). The C++ ran on a
//! NULL pointer where a view finds none; the views answer 0 there.
//!
//! Threads: the HUD runs on the UI thread, under the world's read lock (`UpdateUI`, the forms' updates) or its write
//! lock (an action); the token takes no lock, so it is right in both.

// (the casts of the records' `long`s are no-ops on Windows and conversions on LP64)
#![allow(clippy::unnecessary_cast)]

use crate::hud::resource::Resource;
use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::{GroupId, PlayerId, TechnologyId, UnitHandle};
#[cfg(test)]
use ee_sim::records::{EeRtsWorldFields, EeWorldFields};
use ee_sim::unit_ids::EEUnitCategory;
use ee_sim::units::group_obj::PlayerGroups;
use ee_sim::world::{GroupView, PlayerView, UnitView, WorldRead};

use ee_base::math::types::Ge3DPoint;

use crate::computer_menu::ComputerChoice;
use crate::hud::attributes::EeScreensHudUnit;
use crate::hud::icon_bar::{IconUnit, UNKNOWN_ICON};
use crate::hud::main_group::{PanelUnit, UnitTraits};

use crate::input::hot_keys::*;
use crate::menu::diplomacy::EeScreensDiplomacyPlayer;

/// `kUnitTypeAirport`, `kUnitTypeMarketCP`.
const TYPE_AIRPORT: u64 = ee_data::known::unit::B_AIRPORT as u64;
const TYPE_MARKET_CP: u64 = ee_data::known::unit::B_MARKET_CP as u64;

/// One synchronous HUD read. The published world is a
/// fixed-address object. Its player slots, map and units may all be replaced
/// during dispatch, so read them at the point of use.
pub(crate) struct ScreenWorld<'t> {
    #[cfg(test)]
    world: &'t ee_sim::World,
    live: Option<ee_sim::world::WorldView<'t>>,
}

impl<'t> ScreenWorld<'t> {
    /// Takes the World itself: the scope of a panel's call keeps no World to read from.
    pub(crate) fn new(world: &'t ee_sim::World) -> Self {
        Self {
            #[cfg(test)]
            world,
            live: ee_sim::world::WorldView::header_of(world),
        }
    }

    pub(crate) fn in_cinematic(&self) -> bool {
        self.hud().is_some_and(|w| w.in_cinematic())
    }

    #[cfg(not(test))]
    fn hud(&self) -> Option<ee_sim::world::WorldView<'t>> {
        self.live
    }

    #[cfg(test)]
    fn hud(&self) -> Option<HudWorld<'t>> {
        let published = || self.live.map(|view| (*view.rts().get(), *view.fields().get()));
        let (rts, fields) = TEST_WORLD.get().or_else(published)?;
        Some(HudWorld { rts, fields, world: self.world })
    }
}

#[cfg(test)]
#[derive(Clone, Copy)]
struct HudWorld<'t> {
    rts: EeRtsWorldFields,
    fields: EeWorldFields,
    world: &'t ee_sim::World,
}

#[cfg(test)]
impl<'t> HudWorld<'t> {
    fn num_players(&self) -> u64 {
        self.rts.num_players as u64
    }
    fn current_player_index(&self) -> i64 {
        self.fields.current_player as i64
    }
    fn player(&self, index: usize) -> Option<PlayerView<'t>> {
        PlayerView::from_world_handle(self.world, *self.rts.players.get(index)?)
    }
    fn player_handle(&self, index: usize) -> Option<u64> {
        self.rts.players.get(index)?.map(ee_sim::ids::PlayerHandle::raw_u64)
    }
    fn current_player_handle(&self) -> Option<u64> {
        self.player_handle(self.current_player_index().try_into().ok()?)
    }
    fn current_player(&self) -> Option<PlayerView<'t>> {
        usize::try_from(self.current_player_index()).ok().and_then(|i| self.player(i))
    }
    fn victory_enabled(&self) -> bool {
        self.fields.victory_enabled
    }
    fn in_cinematic(&self) -> bool {
        self.fields.in_cinematic
    }
    fn using_carbon(&self) -> bool {
        self.fields.using_carbon
    }
}

#[cfg(test)]
thread_local! {
    static TEST_WORLD: std::cell::Cell<Option<(EeRtsWorldFields, EeWorldFields)>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) struct TestWorldGuard(Option<(EeRtsWorldFields, EeWorldFields)>);

#[cfg(test)]
impl Drop for TestWorldGuard {
    fn drop(&mut self) {
        TEST_WORLD.set(self.0);
    }
}

#[cfg(test)]
pub(crate) fn with_test_world(rts: &EeRtsWorldFields, fields: &EeWorldFields) -> TestWorldGuard {
    TestWorldGuard(TEST_WORLD.replace(Some((*rts, *fields))))
}

/// `gWorld.GetCurrentPlayer()`.
fn current(world: &ee_sim::World) -> Option<PlayerView<'_>> {
    PlayerView::from_world_handle(world, ScreenWorld::new(world).hud()?.current_player_handle()?)
}

fn current_handle(world: &ee_sim::World) -> u64 {
    ScreenWorld::new(world).hud().and_then(|v| v.current_player_handle()).unwrap_or(0)
}

/// Resolve the saved player-local ID and its arena generation in one read.
pub(crate) fn local_unit(id: u32, world: &ee_sim::World) -> Option<(UnitHandle, ee_sim::ids::UnitId)> {
    let player = ee_sim::ids::PlayerHandle::from_u64(current_handle(world))?;
    let handle = ee_sim::units::player_units::player_unit_in(world, player, id)?.key()?;
    Some((handle, world.units().id_of_handle(handle)?))
}

/// Snapshot the local selection before picking can re-enter the HUD.
pub(crate) fn cursor_selection<'t>(
    owner: Option<&'t crate::sim_world::WorldCell>,
    sim_world: &ee_sim::World,
) -> Option<crate::hud::hud_direct::EeScreensCursorRead<'t>> {
    let player = current(sim_world)?;
    let token = WorldRead::borrowed(sim_world);
    let selected = player.selected_group(&token)?;
    let player = ee_sim::ids::PlayerId::from_index(player.id() as usize);
    let group = Some(selected.id());
    let first = sim_world.units().id_of_handle(selected.first_unit_key());
    Some(crate::hud::hud_direct::EeScreensCursorRead { owner, player, group, first, target: None })
}

pub(crate) fn local_player_id(world: &ee_sim::World) -> i32 {
    current(world).map_or(0, |player| player.id() as i32)
}

pub(crate) fn hot_key_group(index: u32, sim_world: &ee_sim::World) -> Option<GroupId> {
    current(sim_world)?.hot_key_group_id(index as usize)
}

pub(crate) fn computer_player(player: PlayerId, sim_world: &ee_sim::World) -> Option<ee_sim::ids::PlayerHandle> {
    let handle = ScreenWorld::new(sim_world).hud()?.player_handle(player.index())?;
    PlayerView::from_world_handle(sim_world, handle)?.computer_player_key()
}

/// The timer can still be nonzero after the final improvement leaves the queue.
pub(crate) fn portrait_queue(handle: UnitHandle, sim_world: &ee_sim::World) -> (Option<EEImprovementKind>, f32) {
    unit_owner(
        crate::gamecpp::records::UnitKey::of(handle),
        |world, unit, owner| {
            let key = unit.unit.unit_class.and_then(|id| world.class(id)).map_or(0, |c| c.fields.unit_type as u32);
            let (timer, items) = owner.player().fields.queued.map.get(&key)?;
            Some((items.first().and_then(|&improvement| EEImprovementKind::from_id(improvement)), *timer))
        },
        sim_world,
    )
    .unwrap_or((None, 0.0))
}

/// Reads the current player's `selected_group`; `None` without a player or a group.
fn with_group<R>(world: &ee_sim::World, read: impl FnOnce(&GroupView<'_>) -> R) -> Option<R> {
    let token = WorldRead::borrowed(world);
    Some(read(&current(world)?.selected_group(&token)?))
}

/// The unit's `player == gWorld.GetCurrentPlayer()`.
fn is_local(u: &UnitView<'_>, world: &ee_sim::World) -> bool {
    u.player().map_or(0, |p| p.handle()) == current_handle(world)
}

/// The unit's class's `category` (None without a class).
fn category(u: &UnitView<'_>) -> Option<EEUnitCategory> {
    u.class().map(|c| c.category())
}

/// The unit's class's `unit_type` (0 without a class).
fn unit_type(u: &UnitView<'_>) -> u64 {
    u.class().map_or(0, |c| c.unit_type())
}

/// `gWorld.current_player` (0 without a world).
#[cfg(test)]
pub(crate) fn current_player_index(world: &ee_sim::World) -> i64 {
    ScreenWorld::new(world).hud().map_or(0, |w| w.current_player_index())
}

/// The unit `handle`'s `GetUnitID()` (0 for none).
/// A unit's id (0: gone).
pub(crate) fn unit_id(unit: UnitHandle, sim_world: &ee_sim::World) -> u32 {
    UnitView::from_world_handle(sim_world, unit).map_or(0, |u| u.id())
}

pub(crate) fn in_cinematic(world: &ee_sim::World) -> bool {
    ScreenWorld::new(world).in_cinematic()
}

/// The current player's `selected_viewed_unit`.
pub(crate) fn viewed_unit(world: &ee_sim::World) -> Option<PanelUnit> {
    current(world)?.selected_viewed_unit_key().map(PanelUnit)
}

/// The current player's unit with this saved ID.
pub(crate) fn player_unit(id: u32, world: &ee_sim::World) -> Option<PanelUnit> {
    local_unit(id, world).map(|(handle, _)| PanelUnit(handle))
}

/// The main panel group's reads of a unit. A unit that is gone reads as nothing.
impl PanelUnit {
    fn view(self, world: &ee_sim::World) -> Option<UnitView<'_>> {
        UnitView::from_world_handle(world, self.0)
    }

    fn complex_view(self, world: &ee_sim::World) -> Option<UnitView<'_>> {
        self.view(world)?.complex_unit()
    }

    pub(crate) fn hit_points(self, world: &ee_sim::World) -> i32 {
        self.view(world).map_or(0, |unit| unit.hit_points() as i32)
    }

    pub(crate) fn id(self, world: &ee_sim::World) -> u32 {
        self.view(world).map_or(0, |unit| unit.id() as u32)
    }

    pub(crate) fn traits(self, world: &ee_sim::World) -> UnitTraits {
        let local = current_handle(world);
        crate::gamecpp::records::read_unit_in(
            crate::gamecpp::records::UnitKey::of(self.0),
            |world, u| {
                let owner = u.rts.player.map_or(0, |id| world.player_handle(id));
                let class = u.unit.unit_class.and_then(|id| world.class(id));
                Some(UnitTraits {
                    complex: world.units().key_of_opt(u.unit.complex_unit).is_some(),
                    local: owner == local,
                    land_citizen: class.is_some_and(|c| c.fields.category == EEUnitCategory::kUnitCategoryLandCitizen),
                    market: class.is_some_and(|c| c.fields.unit_type as u64 == TYPE_MARKET_CP),
                })
            },
            world,
        )
        .unwrap_or_default()
    }

    pub(crate) fn class_value(self, world: &ee_sim::World) -> i32 {
        self.view(world).and_then(|unit| unit.class()).map_or(0, |class| class.unit_class().fields.l294 as i32)
    }

    pub(crate) fn on_map_and_local(self, world: &ee_sim::World) -> bool {
        self.view(world).is_some_and(|unit| unit.has_tile_node() && is_local(&unit, world))
    }

    pub(crate) fn is_airport(self, world: &ee_sim::World) -> bool {
        self.complex_view(world).is_some_and(|unit| unit_type(&unit) == TYPE_AIRPORT)
    }

    /// The complex unit is the current player's.
    pub(crate) fn is_local(self, world: &ee_sim::World) -> bool {
        self.complex_view(world).is_some_and(|unit| is_local(&unit, world))
    }

    pub(crate) fn is_worker(self, world: &ee_sim::World) -> bool {
        self.complex_view(world).is_some_and(|unit| {
            matches!(
                category(&unit),
                Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
            )
        })
    }

    pub(crate) fn class_command(self, index: usize, world: &ee_sim::World) -> u32 {
        self.complex_view(world)
            .and_then(|unit| unit.class())
            .and_then(|class| class.unit_class().fields.commands.get(index).map(|&command| command as u32))
            .unwrap_or(0)
    }

    pub(crate) fn before_ww2(self, world: &ee_sim::World) -> bool {
        self.complex_view(world)
            .and_then(|unit| unit.player())
            .and_then(|player| player.player().objects.technologies)
            .is_some_and(|tree| {
                world.tech().era(world.tech().tree_fields(tree).current_epoch) < Some(ee_data::era::Era::AtomicWw2)
            })
    }

    /// The production queue's length. A citizen's queued buildings are another queue.
    pub(crate) fn production_len(self, world: &ee_sim::World) -> u32 {
        self.complex_view(world).map_or(0, |unit| unit.build_queue_len() as u32)
    }

    pub(crate) fn production_technology(self, index: usize, world: &ee_sim::World) -> Option<TechnologyId> {
        let technology = self.complex_view(world)?.build_queue_technology(index)?;
        TechnologyId::from_record(technology as i32)
    }
}

/// The icon bar treats a missing local selection as empty.
pub(crate) fn icon_count(world: &ee_sim::World) -> usize {
    with_group(world, |group| group.len()).unwrap_or(0)
}

pub(crate) fn selected_icon(index: usize, world: &ee_sim::World) -> Option<IconUnit> {
    with_group(world, |group| group.unit_key(index))?.map(IconUnit)
}

impl IconUnit {
    fn view(self, world: &ee_sim::World) -> Option<UnitView<'_>> {
        UnitView::from_world_handle(world, self.0)
    }

    pub(crate) fn cargo_count(self, world: &ee_sim::World) -> usize {
        self.view(world).map_or(0, |unit| unit.cargo_len())
    }

    pub(crate) fn cargo(self, index: usize, world: &ee_sim::World) -> Option<Self> {
        self.view(world)?.cargo_key(index).map(Self)
    }

    pub(crate) fn unit_type(self, world: &ee_sim::World) -> u64 {
        self.view(world).map_or(0, |unit| unit_type(&unit))
    }

    pub(crate) fn id(self, world: &ee_sim::World) -> ee_sim::ids::SavedUnitId {
        ee_sim::ids::SavedUnitId::new(self.view(world).map_or(0, |unit| unit.id()))
    }

    pub(crate) fn tile(self, world: &ee_sim::World) -> (i32, i32) {
        self.view(world).map_or((0, 0), |unit| {
            let (x, y) = unit.tile_xy();
            (x as i32, y as i32)
        })
    }

    /// Read the button and health in one visit to the unit and its stats.
    pub(crate) fn icon(self, world: &ee_sim::World) -> (i64, f32) {
        let Some(unit) = self.view(world) else { return UNKNOWN_ICON };
        let (button, max) = unit.stats().map_or((0, 0), |stats| {
            (stats.links().button.map_or(0, |button| button.raw() as i64), stats.max_hit_points() as i32)
        });
        (button, unit.hit_points() as i32 as f32 / max as f32)
    }
}

/// The portrait resolves the selected complex unit on each read.
pub(crate) fn portrait_local(handle: UnitHandle, world: &ee_sim::World) -> bool {
    UnitView::from_world_handle(world, handle).is_some_and(|u| is_local(&u, world))
}

pub(crate) fn portrait_production(handle: UnitHandle, world: &ee_sim::World) -> i32 {
    UnitView::from_world_handle(world, handle).map_or(0, |u| u.complex_fields().production_time as i32)
}

/// The technology the unit researches.
pub(crate) fn portrait_research(handle: UnitHandle, world: &ee_sim::World) -> Option<TechnologyId> {
    TechnologyId::from_record(UnitView::from_world_handle(world, handle)?.current_research() as i32)
}

/// The selected group's size; `None` without a group.
pub(crate) fn group_count(world: &ee_sim::World) -> Option<u32> {
    with_group(world, |group| group.len() as u32)
}

/// The type of the selected group's unit; `None` when it is gone.
pub(crate) fn group_unit_type(index: u32, world: &ee_sim::World) -> Option<i64> {
    let unit = with_group(world, |group| group.unit_key(index as usize))??;
    Some(unit_type(&UnitView::from_world_handle(world, unit)?) as i64)
}

/// The mouse modes' plain reads of the picked unit and of the first selected unit, both held by `call`.
pub(crate) struct Targets<'a, 'scope> {
    pub(crate) call: &'a crate::hud::hud_direct::FormCallHead<'scope>,
    pub(crate) world: &'a ee_sim::World,
}

impl<'a> Targets<'a, '_> {
    fn picked(&self) -> Option<UnitView<'a>> {
        UnitView::from_world_id(self.world, self.call.o.picked?)
    }
    fn first(&self) -> Option<UnitView<'a>> {
        UnitView::from_world_id(self.world, self.call.o.first?)
    }
    fn picked_complex(&self) -> Option<UnitView<'a>> {
        self.picked().and_then(|u| u.complex_unit())
    }
    fn capacity(u: &UnitView<'_>) -> i32 {
        u.class().map_or(0, |c| c.unit_class().fields.garrison_capacity)
    }

    pub(crate) fn picked_id(&self) -> i32 {
        self.picked().map_or(0, |u| u.id() as i32)
    }
    pub(crate) fn picked_family(&self) -> i64 {
        self.picked().and_then(|u| u.class()).map_or(0, |c| i64::from(c.family() as u32))
    }
    pub(crate) fn picked_is_wall(&self) -> bool {
        self.picked().and_then(|u| u.class()).is_some_and(|c| c.wall())
    }
    pub(crate) fn picked_tile(&self) -> [i64; 2] {
        self.picked().map_or([0, 0], |u| u.tile_xy().into())
    }
    pub(crate) fn picked_has_complex(&self) -> bool {
        self.picked_complex().is_some()
    }
    pub(crate) fn picked_built(&self) -> bool {
        self.picked_complex().is_some_and(|u| u.is_built())
    }
    pub(crate) fn picked_garrisons(&self) -> bool {
        self.picked_complex().is_some_and(|u| Self::capacity(&u) != 0)
    }
    pub(crate) fn picked_has_room(&self) -> bool {
        self.picked_complex().is_some_and(|u| Self::capacity(&u) != u.complex_fields().garrison_count)
    }
    /// The first selected and the picked complex unit have the same player, or neither has one.
    pub(crate) fn picked_same_player(&self) -> bool {
        let player = |u: Option<UnitView<'_>>| u.and_then(|u| u.player()).map_or(0, |p| p.handle());
        player(self.first().and_then(|u| u.complex_unit())) == player(self.picked_complex())
    }
    pub(crate) fn first_alive(&self) -> bool {
        self.first().is_some_and(|u| u.hit_points() > 0)
    }
    pub(crate) fn first_has_complex(&self) -> bool {
        self.first().is_some_and(|u| u.complex_key().is_some())
    }
    pub(crate) fn first_can_rally(&self) -> bool {
        self.first().and_then(|u| u.class()).is_some_and(|c| c.unit_class().fields.can_set_rally_point)
    }
}

pub(crate) fn own_live(unit: UnitHandle, sim_world: &ee_sim::World) -> bool {
    UnitView::from_world_handle(sim_world, unit).is_some_and(|u| u.hit_points() > 0 && is_local(&u, sim_world))
}

pub(crate) fn selection_takes_facing(sim_world: &ee_sim::World) -> bool {
    {
        let Some(player) = current(sim_world) else { return false };
        {
            let world = sim_world;
            PlayerGroups::in_world(world, player.handle()).is_some_and(|groups| {
                groups
                    .selected_units()
                    .filter_map(|u| category(&u))
                    .any(|category| crate::input::command_units::FACING_CATEGORIES.contains(&category))
            })
        }
    }
}

pub(crate) fn has_player(world: &ee_sim::World) -> bool {
    current(world).is_some()
}

/// How much of `resource` the current player has.
pub(crate) fn resource(resource: Resource, world: &ee_sim::World) -> i32 {
    current(world).map_or(0, |p| p.player().saved.resource_caps[resource as usize])
}

pub(crate) fn victory_enabled(world: &ee_sim::World) -> bool {
    ScreenWorld::new(world).hud().is_some_and(|w| w.victory_enabled())
}

/// The current player's `game_result`.
pub(crate) fn game_result(world: &ee_sim::World) -> i32 {
    current(world).map_or(0, |p| p.player().saved.game_result as i32)
}

/// `ee_screenscpp_hot_key_units`' snapshot: the current player's units (its `first_unit` list) as the hot keys see
/// them, the aircraft's (`aircraft`) with the squared distances from `target` (the map point under the view's
/// centre, z 0); `complexes` retains matching arena IDs, including empty slots, for centring.
pub(crate) fn hot_key_units(
    aircraft: bool,
    target: [f32; 2],
    complexes: &mut Vec<Option<ee_sim::ids::UnitId>>,
    sim_world: &ee_sim::World,
) -> Vec<EeScreensHotKeyUnit> {
    use crate::gamecpp::records::{read_unit_in, UnitKey};
    complexes.clear();
    {
        let Some(player) = current(sim_world) else { return Vec::new() };
        let first = player.player().objects.first_unit;
        let group = player.selected_group_id();
        let target = Ge3DPoint { x: target[0], y: target[1], z: 0.0 };
        // The selection, unit chain and all related views belong to one world.
        // No host calls or world reacquisition during the walk.
        read_unit_in(
            UnitKey::of(first),
            |world, head| {
                let selected = group.and_then(|id| world.groups().get(id)).map_or(&[][..], |g| g.units.as_slice());
                let mut out = Vec::new();
                let chain = std::iter::successors(Some(head), |u| world.units().get(u.rts.next?));
                for u in chain {
                    let mut r = EeScreensHotKeyUnit { unit_id: u.rts.unit_id, ..Default::default() };
                    let complex = u.unit.complex_unit.and_then(|id| UnitView::from_world_id(world, id));
                    complexes.push(complex.and(u.unit.complex_unit));
                    let Some(c) = complex else {
                        out.push(r);
                        continue;
                    };
                    r.has_complex = true;
                    r.alive = u.unit.hit_points > 0;
                    r.on_tile = u.rts.tile.and_then(|pos| world.map()?.tile_at_pos(pos)).is_some();
                    if r.alive && r.on_tile {
                        // the unit selection's fields
                        r.complex_id = c.id();
                        if let Some(class) = u.unit.unit_class.and_then(|id| world.class(id)) {
                            r.unit_type = class.fields.unit_type as i32;
                            r.category = class.fields.category;
                        }
                        r.command = c.command_type();
                        r.max_velocity = u
                            .unit
                            .stats
                            .and_then(|id| world.upgrade(id.raw() as u64))
                            .map_or(0.0, |s| s.fields.max_velocity);
                    }
                    r.selected = selected.contains(&c.key());
                    // the aircraft's fields (of the complex unit)
                    let cc = c.class();
                    r.c_airplane =
                        cc.is_some_and(|k| k.unit_class().fields.has_role(ee_data::unit_roles::Role::Airplane));
                    r.c_hit_points = c.hit_points() as i32;
                    r.c_commandable = c.commandable();
                    r.c_on_tile = c.tile_xy().0 != -10000;
                    r.c_contained = c.container_id().is_some();
                    r.c_disabled = c.complex_fields().is_disabled;
                    r.c_has_previous_part = c.previous_part_key().is_some();
                    r.c_goal_kind = c.goal().map(|(kind, _)| kind as u32);
                    r.c_family = cc.map_or(0, |k| k.family() as u32);
                    r.c_ammo = cc.map_or(0, |k| k.unit_class().fields.ammo_type as u32);
                    r.c_type = cc.map_or(0, |k| k.unit_type() as i32);
                    r.c_max_hit_points = c
                        .unit_fields()
                        .stats
                        .and_then(|id| world.upgrade(id.raw() as u64))
                        .map_or(0, |s| s.fields.max_hit_points as i32);
                    if aircraft {
                        let at = c.container().unwrap_or(c).location();
                        r.distance = Ge3DPoint { x: at[0], y: at[1], z: 0.0 }.distance_to_squared(target);
                    }
                    out.push(r);
                }
                Some(out)
            },
            sim_world,
        )
        .unwrap_or_default()
    }
}

/// `ee_screenscpp_diplomacy_player`'s fill: player `index` of the world as the diplomacy form reads it (`human`:
/// `IsHuman()`, a virtual the C++ answers); None for an empty entry.
pub(crate) fn diplomacy_player(
    player: PlayerId,
    human: impl FnOnce() -> bool,
    sim_world: &ee_sim::World,
) -> Option<EeScreensDiplomacyPlayer> {
    {
        let p = PlayerView::from_world_handle(
            sim_world,
            ScreenWorld::new(sim_world).hud()?.player_handle(player.index())?,
        )?;
        let saved = &p.player().saved;
        let caps: [i32; 7] = saved.resource_caps;
        let enemies: [u32; 17] = saved.enemies;
        let human = human();
        // port: a computer's AI, as the lobby's engine choice (an AI the manifest does not list: the classic's), and
        // its difficulty (its own, else the game's)
        let game_difficulty =
            || u8::try_from(crate::gamecpp::records::lobby_options(&sim_world.shared).difficulty).unwrap_or(0);
        let computer = (!human && p.player().computer.is_some()).then(|| {
            let ai = ee_sim::ai::next_game::engine_ai_of(p.player());
            let engine = crate::cp_engine::choice_of(&ai).and_then(|c| u8::try_from(c).ok());
            ComputerChoice {
                engine: engine.unwrap_or(crate::cp_engine::CHOICE_CLASSIC as u8),
                difficulty: Some(ee_sim::cp::difficulty::own(p.player()).unwrap_or_else(game_difficulty)),
            }
        });
        Some(EeScreensDiplomacyPlayer {
            player_id: PlayerId::from_index(p.id() as usize)?,
            game_result: saved.game_result,
            observer: p.observer(),
            human,
            has_slot: p.slot() != u8::MAX,
            resources: Resource::ALL.map(|r| caps[r as usize]),
            enemies,
            send_chat: saved.send_chat_message,
            tribute_fee: p.player().fields.tribute_fee,
            computer,
        })
    }
}

/// Resolve the assigned or staged player from the same arena as its unit.
/// Copy the requested fields before any action that can reenter the game.
#[track_caller]
pub(crate) fn unit_owner<R>(
    key: crate::gamecpp::records::UnitKey,
    read: impl FnOnce(&ee_sim::World, &ee_sim::world::unit::Unit, PlayerView<'_>) -> Option<R>,
    sim_world: &ee_sim::World,
) -> Option<R> {
    crate::gamecpp::records::read_unit_in(
        key,
        |world, unit| {
            let player = PlayerView::from_slot_in(world, unit.rts.player?)?;
            read(world, unit, player)
        },
        sim_world,
    )
}

/// What the screens read of the world itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct WorldState {
    pub(crate) current_player: i32,
    /// The current player's slot is taken.
    pub(crate) has_player: bool,
    pub(crate) players: u32,
    pub(crate) ghosts: u32,
    pub(crate) game_speed: f32,
    pub(crate) user_paused: bool,
    pub(crate) teams_locked: bool,
    pub(crate) cheats: bool,
}

/// The world's state in one read, all zero without a world.
pub(crate) fn world_state(sim_world: &ee_sim::World) -> WorldState {
    let Some(w) = ScreenWorld::new(sim_world).hud() else { return WorldState::default() };
    #[cfg(not(test))]
    let (rts, fields) = (*w.rts().get(), *w.fields().get());
    #[cfg(test)]
    let (rts, fields) = (&w.rts, &w.fields);
    let current = usize::try_from(fields.current_player).ok();
    WorldState {
        current_player: fields.current_player,
        has_player: current.and_then(|i| rts.players.get(i)).is_some_and(Option::is_some),
        players: rts.num_players,
        ghosts: ee_sim::app::ghosts::count_in(sim_world) as u32,
        game_speed: rts.game_speed,
        user_paused: fields.user_paused,
        teams_locked: fields.teams_locked,
        cheats: fields.cheats_enabled,
    }
}

/// `read` of the current player, `None` without one.
pub(crate) fn of_current_player<R>(sim_world: &ee_sim::World, read: impl FnOnce(PlayerView<'_>) -> R) -> Option<R> {
    let handle = ScreenWorld::new(sim_world).hud()?.current_player_handle()?;
    PlayerView::from_world_handle(sim_world, handle).map(read)
}

/// An airport is among the player's selected units.
pub(crate) fn airport_selected(player: PlayerView<'_>, sim_world: &ee_sim::World) -> bool {
    PlayerGroups::in_world(sim_world, player.handle())
        .is_some_and(|groups| groups.selected_units().any(|u| unit_type(&u) == TYPE_AIRPORT))
}

pub(crate) fn player_count(sim_world: &ee_sim::World) -> u32 {
    ScreenWorld::new(sim_world).hud().map_or(0, |w| w.num_players() as u32)
}

pub(crate) fn player_exists(player: PlayerId, sim_world: &ee_sim::World) -> bool {
    ScreenWorld::new(sim_world)
        .hud()
        .and_then(|w| PlayerView::from_world_handle(sim_world, w.player_handle(player.index())?))
        .is_some()
}

/// The current player's `civilization_chosen`.
pub(crate) fn civilization_chosen(sim_world: &ee_sim::World) -> bool {
    current(sim_world).is_some_and(|p| p.player().saved.civilization_chosen)
}

/// `EEStatusBoxView`: the unit `handle`'s values the status box shows (`two_bars`: the box has its third and fourth
/// bars; `fill`: the owner's friendliness is read, only when the class carries or garrisons).
pub(crate) fn status_box_view(
    unit: Option<UnitHandle>,
    two_bars: bool,
    fill: bool,
    sim_world: &ee_sim::World,
) -> EeScreensHudUnit {
    use crate::gamecpp::records::{read_unit_in, UnitKey};
    {
        let published = ScreenWorld::new(sim_world).hud();
        read_unit_in(
            UnitKey::of(unit),
            |world, u| {
                let class = world.class(u.unit.unit_class?)?;
                let stats = world.upgrade(u.unit.stats?.raw() as u64)?;
                let sc = stats.class_id().and_then(|id| world.class(id));
                let c = &class.fields;
                let s = &stats.fields;
                let mut v = EeScreensHudUnit {
                    category: c.category,
                    unit_type: c.unit_type,
                    class_hit_points: c.hit_points,
                    hit_points: u.unit.hit_points,
                    max_hit_points: s.max_hit_points,
                    ..Default::default()
                };
                macro_rules! scf {
                    ($f:ident, $d:expr) => {
                        sc.map_or($d, |x| x.fields.$f)
                    };
                }
                v.stats_class_hit_points = scf!(hit_points, 0);
                v.class_attack = c.attack;
                v.stats_attack = s.attack;
                v.stats_class_attack = scf!(attack, 0);
                v.class_range = c.range;
                v.stats_range = s.range;
                v.stats_class_range = scf!(range, 0.0);
                v.class_speed = c.max_velocity;
                v.stats_speed = s.max_velocity;
                v.stats_class_speed = scf!(max_velocity, 0.0);
                v.class_area_effect = c.area_effect;
                v.stats_area_effect = s.area_effect;
                v.stats_class_area_effect = scf!(area_effect, 0.0);
                v.class_repair = c.repair_rate;
                v.stats_repair = s.repair_rate;
                v.stats_class_repair = scf!(repair_rate, 0);
                v.upgrades_range = c.upgrades_range;
                v.upgrades_area_effect = c.upgrades_area_effect;
                v.upgrades_repair = c.upgrades_repair;
                v.upgrades_armor = [
                    c.upgrades_shock_armor,
                    c.upgrades_pierce_armor,
                    c.upgrades_arrow_armor,
                    c.upgrades_gun_armor,
                    c.upgrades_missile_armor,
                    c.upgrades_laser_armor,
                ];
                v.class_transport = c.transport_capacity;
                v.class_flight_time = c.flight_time;
                v.class_garrison = c.garrison_capacity;
                if fill && (v.class_transport > 0 || v.class_garrison > 0) {
                    let me = published.and_then(|w| PlayerView::from_world_handle(world, w.current_player_handle()?));
                    let owner = u.rts.player.and_then(|id| PlayerView::from_slot_in(world, id));
                    v.friendly = owner.map_or(0, |p| p.handle()) == me.map_or(0, |p| p.handle())
                        || match (owner, me) {
                            (Some(o), Some(m)) => o.enemy(m.id() as usize) == 0,
                            _ => false,
                        };
                }
                if let Some(cu) = u.unit.complex_unit.and_then(|id| world.units().get(id)) {
                    let cc = cu.unit.unit_class.and_then(|id| world.class(id));
                    let x = &cu.complex;
                    v.complex = true;
                    v.complex_class_transport = cc.map_or(0, |k| k.fields.transport_capacity);
                    v.complex_class_garrison = cc.map_or(0, |k| k.fields.garrison_capacity);
                    v.cargo_room = x.cargo_room;
                    v.flight_time = x.flight_time;
                    v.stats_flight_time = s.flight_time;
                    v.stats_class_flight_time = scf!(flight_time, 0);
                    v.power = x.power;
                    v.stats_power = s.power;
                    v.stats_class_power = scf!(power, 0);
                    v.garrison_count = x.garrison_count;
                }
                v.two_bars = two_bars;
                v.resource_type = u.unit.resource_type;
                v.resource_amount = u.unit.resource_amount;
                v.carry_amount = s.carry_amount;
                v.using_carbon = published.is_some_and(|w| w.using_carbon());
                Some(v)
            },
            sim_world,
        )
        .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "hud_views_tests.rs"]
mod tests;
