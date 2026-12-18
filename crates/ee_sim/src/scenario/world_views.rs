//! Scenario queries and edits over world views. The effect host reads typed
//! positions and classes directly.

// the records keep the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::scenario::host::ScenarioRead;
use crate::world::graphic_effects::GraphicEffectId;

use crate::game_ids::EETerrainType::{kTerrainDeepWater, kTerrainShallowWater};
use crate::scenario::effect::*;

use crate::scenario::unit_change::*;
use crate::unit_ids::EEUnitActionID::kActionGatherResource;
use crate::unit_ids::EEUnitMovementFlag::{kMovementAir, kMovementSea};
use crate::world::view::{ClassView, PlayerView, UnitView, WorldView};

/// Shared read access to the simulation [`crate::World`] at a `scenario` boundary.
#[cfg(test)]
#[track_caller]
pub(crate) fn read_world<R>(f: impl FnOnce(&crate::World) -> R) -> R {
    crate::world::game_hooks::with_world(f)
}

/// Exclusive write access to the simulation [`crate::World`] at a `scenario` boundary.
#[cfg(test)]
#[track_caller]
pub(crate) fn write_world<R>(f: impl FnOnce(&mut crate::World) -> R) -> R {
    crate::world::game_hooks::with_world_mut(f)
}

/// Resolves a unit handle to its typed [`crate::ids::UnitId`] against `w`.
pub(crate) fn unit_id_in(w: &crate::World, handle: u64) -> Option<crate::ids::UnitId> {
    w.units().id_of_handle(handle)
}

/// Resolves a unit's complex unit `(handle, UnitId)` from its [`crate::ids::UnitId`] against `w`.
pub(crate) fn complex_of_id_in(w: &crate::World, id: crate::ids::UnitId) -> Option<(u64, crate::ids::UnitId)> {
    let cid = w.units().get(id)?.unit.mComplexUnit?;
    let ch = w.units().handle_of(cid)?;
    Some((ch, cid))
}

/// A staged player can have a different unit for a saved ID than the global
/// command registry. Resolve its bucket and the complex part in the same arena.
pub(super) enum ScenarioUnit {
    Handle(u64),
    PlayerBucket(u32),
}

impl From<u64> for ScenarioUnit {
    fn from(handle: u64) -> Self {
        Self::Handle(handle)
    }
}

impl ScenarioUnit {
    pub(super) fn complex_in(self, world: &crate::World) -> Option<(u64, crate::ids::UnitId)> {
        let handle = self.handle(world);
        complex_of_id_in(world, unit_id_in(world, handle)?)
    }

    fn handle(self, world: &crate::World) -> u64 {
        match self {
            Self::Handle(handle) => handle,
            Self::PlayerBucket(id) => super::unit_views::SavedUnit::resolve(world, id).handle,
        }
    }
}

/// The attack interval and game time are sampled before the draw. A random
/// observer may reenter the engine, so only owned values cross that boundary.
#[cfg(not(test))]
pub(super) struct AttackPlan {
    player: u64,
    time: u32,
    epochs: i32,
    deathmatch: bool,
    pub(super) interval: (i32, i32),
}
#[cfg(not(test))]
impl AttackPlan {
    pub(super) fn commit(self, edit: &mut ScenarioEdit<'_, '_>, minutes: i32) {
        if let Some(cp) = edit.world.player_by_handle_mut(self.player).and_then(|p| p.computer_mut()) {
            cp.fields.apply_attack_time(self.time, self.epochs, self.deathmatch, minutes);
        }
    }
}

/// A scenario mutation can update only the records for its operation.
/// The calling phase releases this borrow before invoking game services.
pub(super) struct ScenarioEdit<'a, 'view> {
    continents: Option<&'view crate::astar::cm::EeAStarCmRecord>,
    pub(super) offline: Option<super::trigger_members::OfflineTrigger>,
    world: &'a mut crate::World,
    view: Option<WorldView<'view>>,
}

impl<'a, 'view> ScenarioEdit<'a, 'view> {
    pub(super) fn has_outputs(&self) -> bool {
        self.world.has_outputs()
    }

    pub(super) fn snapshot(&self) -> ScenarioRecords<'_> {
        ScenarioRecords { world: self.world, view: self.view, offline: self.offline }
    }

    /// A retained scenario must still refer to the clock behind its
    /// publication. Do not mutate a replacement clock or its header.
    fn clock_view(&self, session: &crate::world::game_hooks::SharedWorld) -> Option<WorldView<'view>> {
        let view = self.view?;
        (std::ptr::eq(session, self.world.shared.as_ref()) && view.observes_clock(&session.clock)).then_some(view)
    }

    pub(super) fn set_daylight_running(self, session: &crate::world::game_hooks::SharedWorld, enabled: bool) {
        if self.clock_view(session).is_some() {
            self.world.set_time_of_day_running(enabled);
        }
    }

    #[cfg(not(test))]
    pub(super) fn set_speed(self, scene: ScenarioContext<'_>, rate: Option<u32>, speed: f32) {
        let Some(view) = self.clock_view(scene.session().shared) else { return };
        let previous = view.game_speed();
        scene.project_header(crate::world::game_hooks::ScenarioHeader::Speed(speed));
        self.world.set_scenario_speed(previous, rate, speed);
    }

    #[cfg(not(test))]
    pub(super) fn change_weather(self, enabled: bool) -> Option<crate::world::environment::WeatherChange> {
        let projection = match self.world.storms.set_weather(enabled)?.try_project() {
            Ok(projection) => projection,
            Err(change) => return Some(change),
        };
        crate::world::outputs::MediaRequest::scenario_weather(projection).queue(self.world);
        None
    }

    #[cfg(not(test))]
    pub(super) fn population_limit(self, slot: i32, rules: Option<crate::units::player_econ::PopulationRules>) -> i32 {
        use crate::cp::player_game::PopulationSeat;
        let seat = if self.offline.is_some() {
            let Some(slot) = crate::ids::PlayerId::from_index(slot as usize) else { return 0 };
            PopulationSeat::Installed { slot, rules: rules.expect("validated population condition") }
        } else {
            let Some(player) = self.view.and_then(|view| view.player(slot as usize)) else { return 0 };
            PopulationSeat::Player(player.handle())
        };
        seat.limit(self.world)
    }

    #[cfg(not(test))]
    pub(super) fn activate_computer(&mut self, computer: u64, active: bool) {
        crate::cp::player_ops::set_active_in(self.world, computer, active);
    }

    #[cfg(not(test))]
    pub(super) fn schedule_attack(
        &self,
        player: u64,
        options: Option<&crate::app::options_fields::EeAppOptionsFields>,
    ) -> AttackPlan {
        let (time, options) = if self.offline.is_some() {
            (self.world.saved_physics().mGameTime as u32, *options.expect("validated AI attack timing"))
        } else {
            // The game retains the original clock view, but samples the
            // currently published options even during roster replacement.
            let time = self.view.map_or(0, |v| v.game_time() as u32);
            let options = WorldView::from_world(self.world).map(|v| *v.game_options().get()).unwrap_or_default();
            (time, options)
        };
        let owner = self.world.player_by_handle(player).expect("registered player");
        AttackPlan {
            player,
            time,
            epochs: options.mEpochEnd - options.mEpochStart + 1,
            deathmatch: crate::cp::player_game::is_deathmatch(&options),
            interval: owner.computer().expect("computer player").fields.attack_interval(),
        }
    }

    /// Eligibility follows the retained slot. Field edits below resolve
    /// the installed player again, as during a staged roster replacement.
    pub(super) fn computer_target(&self, slot: i32) -> Option<u64> {
        use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
        let recipient = self.recipient(slot)?;
        if self.offline.is_some() && recipient.player().computer().is_none() {
            return None;
        }
        let handle = recipient.handle();
        (kind_of(self.world, handle) != EeUnitsPlayerKindTag::Human).then_some(handle)
    }

    pub(super) fn defer_computer_effect(&mut self, player: i32, source: Option<crate::ids::ScenarioElementId>) {
        let Some(manager) =
            self.offline.map(|input| input.manager).or_else(|| super::entry::current_manager_in(self.world))
        else {
            return;
        };
        let Some(slot) = self.recipient(player) else {
            return;
        };
        let choice = slot.id().wrapping_add(6);
        super::technology_effects::queue_for_player(self.world.scenario_mut(), manager, source, choice);
    }

    pub(super) fn archive<'save, F: super::sm_capture::CaptureFiles>(
        &'save mut self,
        files: &'save mut F,
        version: super::sm_capture::EeScenarioCapVersion,
        record: &'save mut crate::app::capture_record::Record,
    ) -> super::sm_capture::Archive<'save, F> {
        super::sm_capture::Archive::new(self.world, files, version, record)
    }

    #[cfg(not(test))]
    pub(super) fn player_result(
        self,
        slot: usize,
        state: i32,
        posted: Option<crate::units::player_rest::ResultChange>,
    ) -> std::ops::ControlFlow<Option<u64>, crate::units::player_rest::GameResult> {
        use std::ops::ControlFlow::{Break, Continue};
        let view = self.view.expect("active scenario");
        let change = posted.unwrap_or_else(|| crate::units::player_rest::ResultChange::Request {
            player: view.player(slot).map_or(0, |pl| pl.handle()),
            state,
        });
        if let Some(message) = change.advance(self.world) {
            return Continue(message);
        }
        // Announcement delivery may change the roster and clock. Re-read both
        // when committing the departure, before ending the cinematic.
        let Some(player) = view.player(slot) else { return Break(None) };
        let departure = crate::units::player_diplomacy::Departure::Finished {
            won: state == 1,
            local: view.current_player_index() == slot as i64,
            scenario: view.game_options().get().mIsScenarioGame,
            time: view.game_time() as u32,
        };
        let handle = player.handle();
        if !departure.record(self.world, handle, slot as u32) {
            return Break(None);
        }
        use crate::world::outputs::{MediaRequest, ScenarioNotice};
        MediaRequest::scenario_notice(ScenarioNotice::SeatOut(slot as u32)).queue(self.world);
        Break(Some(handle))
    }

    #[cfg(not(test))]
    pub(super) fn flare(
        self,
        slot: usize,
        target: super::media_effects::FlareTarget,
        viewer: Option<crate::ids::PlayerId>,
        events: &mut Option<crate::units::player_events::EventBatch>,
    ) -> Option<crate::units::player_events::EventBoundary> {
        if events.is_none() {
            let records = self.snapshot();
            let tile = target.resolve(&records)?;
            let local = self.offline.map(|_| viewer.is_some_and(|id| id.index() == slot));
            let handle = if self.offline.is_some() {
                self.world.player(crate::ids::PlayerId::from_index(slot)?)?.as_handle()
            } else {
                self.view.and_then(|view| view.player(slot)).map_or(0, |p| p.handle())
            };
            *events = Some(crate::units::player_events::EventBatch::scenario_flare(handle, tile, local));
        }
        events.as_mut()?.advance(self.world)
    }

    pub(super) fn event(self) -> super::event::EventMutation<'a, crate::World> {
        super::event::EventMutation::new(self.world)
    }

    pub(super) fn new(world: &'a mut crate::World, view: Option<WorldView<'view>>) -> Self {
        Self { world, view, offline: None, continents: None }
    }

    /// Resolve both endpoints after the final mode change. The target
    /// selected before that callback may no longer be in the roster.
    #[cfg(not(test))]
    pub(super) fn camera_move(
        self,
        ids: [Option<u32>; 2],
        points: [ee_base::math::types::Ge3DPoint; 2],
        tracking: [bool; 2],
        duration: i32,
        zoom: f32,
    ) {
        use crate::world::outputs::{MediaRequest, ScenarioCamera};
        let records = self.snapshot();
        let units = records.endpoints(ids);
        MediaRequest::scenario_camera(ScenarioCamera::Move { units, points, tracking, duration, zoom })
            .queue(self.world);
    }

    /// Token expansion and player selection can change the live effect.
    /// Read its duration only when the local line is actually delivered.
    pub(super) fn chat_log(self, id: crate::ids::ScenarioElementId, text: &[u8]) {
        let effect = self.world.scenario().element(id).and_then(|e| e.as_effect()).expect("live effect");
        let duration_ms = effect.mFields.mDuration.wrapping_mul(1000);
        crate::world::outputs::MediaRequest::scenario_log(text, duration_ms).queue(self.world);
    }

    /// Dialogue speakers are resolved against the currently installed
    /// player roster after the object evaluation returns.
    pub(super) fn dialogue(
        &self,
        effect: crate::ids::ScenarioElementId,
        object: crate::ids::ScenarioElementId,
    ) -> super::media_effects::DialogueMedia {
        super::media_effects::DialogueMedia::read(
            self.world,
            WorldView::from_world(self.world),
            self.offline.is_some(),
            effect,
            object,
        )
    }

    pub(super) fn manager(self, id: crate::ids::ScenarioManagerId) -> Option<&'a mut super::store::ScenarioManager> {
        self.world.scenario_mut().manager_mut(id)
    }

    /// Effects target the manager currently installed in the World. It can
    /// differ from the manager of the round that initiated this operation.
    pub(super) fn current(self) -> Option<(&'a mut super::store::ScenarioStore, crate::ids::ScenarioManagerId)> {
        let id = self.offline.map(|input| input.manager).or_else(|| super::entry::current_manager_in(self.world))?;
        Some((self.world.scenario_mut(), id))
    }

    pub(super) fn area_target(
        self,
        index: u32,
        request: super::host::AreaRequest,
        scope: Option<super::sm_capture::CaptureScope>,
    ) -> Option<(super::host::AreaTarget, Option<crate::app::capture_record::Record>)> {
        use super::host::{AreaRequest, AreaTarget};
        if !matches!(request, AreaRequest::Placement) {
            let records = self.snapshot();
            let lists = records.current_lists();
            let area = &lists.area(index as usize)?.mFields;
            if let AreaRequest::Task(source) = request {
                lists.object(source as usize)?;
            }
            if area.is_unset() {
                return Some((AreaTarget::Unset, None));
            }
            if area.is_off_map() {
                return Some((AreaTarget::OffMap, None));
            }
        }
        let mut area = self.area(index)?;
        let (tiles, tick) = area.refresh_tiles();
        let record = scope.and_then(|scope| {
            let hash = super::object_reads::tiles_hash(tiles.iter().copied());
            area.capture(scope, super::sm_capture::AreaResult::Tiles { time: tick as i32, count: tiles.len(), hash })
        });
        Some((AreaTarget::Tiles(tiles), record))
    }

    pub(super) fn area(self, index: u32) -> Option<super::area::AreaCache<'a, 'view>> {
        let id = match self.offline {
            Some(input) => *self
                .world
                .scenario()
                .manager(input.manager)?
                .lists
                .list(super::lists::ScenarioElementKind::Areas)
                .get(index as usize)?,
            None => super::area::area_id(self.world, index)?,
        };
        Some(super::area::AreaCache::new(self.world, self.view, id, self.continents))
    }

    pub(super) fn install_group_task(
        self,
        state: &mut super::run_state::EeScenarioRunState,
        task: super::group_orders::GroupTask,
    ) -> Option<crate::units::goal_spec::PendingGoal> {
        task.install(self.world, state, self.offline.is_some())
    }

    pub(super) fn prepare_task(self, scan: &mut super::group_orders::TaskScan) -> Option<u32> {
        scan.advance(self.world, self.offline.map(|input| input.manager))
    }

    pub(super) fn group_member(
        self,
        state: &mut super::run_state::EeScenarioRunState,
        members: &super::group_orders::Members<'_>,
        index: usize,
    ) -> Option<u64> {
        members.next_member(self.world, state, index, self.view)
    }

    pub(super) fn patrol(
        self,
        state: &mut super::run_state::EeScenarioRunState,
        phase: super::group_orders::PatrolPhase,
        destination: [f32; 2],
    ) -> Option<(u64, [f32; 2], super::group_orders::PatrolPhase)> {
        phase.advance(self.world, state, destination)
    }

    pub(super) fn transition(self, manager: crate::ids::ScenarioManagerId) -> super::cinematic::Transition<'a, 'view> {
        super::cinematic::Transition::new(self.world, manager, self.view)
    }

    pub(super) fn object(self, id: crate::ids::ScenarioElementId, edit: super::objeval::ObjectEdit<'_>) {
        edit.apply(self.world, self.view, id, self.offline.map(|o| o.manager));
    }

    pub(super) fn start_scan<T>(
        &mut self,
        include_dead: bool,
        seed: Option<u32>,
        select: impl FnOnce(ScenarioRecords<'_>, Option<u32>) -> Option<(super::objeval::Start, T)>,
    ) -> Option<super::objeval::Evaluation<T>> {
        use super::objeval::{Evaluation, Resume, Scan};
        let records = self.snapshot();
        let (start, inputs) = select(records, seed)?;
        let mut scan = Scan::new(include_dead, &start.fields);
        let boundary = self.evaluate_object(start.id, &mut scan, Resume::Start(start.fields), seed.is_some());
        Some(Evaluation { start, scan, boundary, inputs })
    }

    /// Fixed rosters and area membership are pure until capture or a draw
    /// requires delivery. Keep the original area index across callbacks.
    pub(super) fn evaluate_object(
        &mut self,
        id: crate::ids::ScenarioElementId,
        scan: &mut super::objeval::Scan,
        mut resume: super::objeval::Resume,
        capturing: bool,
    ) -> super::objeval::Boundary {
        use super::objeval::{Boundary, Resume};
        let mut members = ObjectMembers { edit: self, id };
        loop {
            let boundary = scan.advance(&mut members, resume);
            let edit = &members.edit;
            if capturing || edit.world.has_outputs() {
                return boundary;
            }
            let records = edit.snapshot();
            let fixed = |choice: u32| records.player_choice((choice as i32).into()).fixed();
            resume = match boundary {
                Boundary::Shuffle(items) if items.len() < 2 => Resume::Shuffled(items),
                Boundary::Area(unit) => {
                    let mut geography = records.geography();
                    geography.continents = edit.continents;
                    let hit = geography.query(&records.current_lists(), scan.area, super::area::AreaPoint::Unit(unit));
                    Resume::Area(unit, super::object_reads::area_result(hit.map(|(_, hit, _)| hit)))
                }
                Boundary::Owners { from_parent, choice } => {
                    let Ok(players) = fixed(choice) else { return boundary };
                    Resume::Owners { from_parent, players }
                }
                Boundary::Selected(candidate, choice) => {
                    let Ok(players) = fixed(choice) else { return Boundary::Selected(candidate, choice) };
                    Resume::Selected(candidate, players)
                }
                Boundary::Visible(id, choice) => {
                    let Ok(players) = fixed(choice) else { return boundary };
                    Resume::Visible(id, players)
                }
                _ => return boundary,
            };
        }
    }

    /// Icons can retire a saved effect count. Resolve and admit one source
    /// under the same borrow, then let presentation run before the next one.
    pub(super) fn place_graphic(
        self,
        placement: GraphicPlacement,
        graphic: GraphicEffectId,
        index: &mut usize,
    ) -> Option<GraphicTarget> {
        use crate::world::effects::{EffectPlace, EffectRequest};
        let target = placement.next(&self.snapshot(), index)?;
        if let (GraphicPlacement::Object { kind: GraphicKind::AreaIcon, .. }, GraphicTarget::Unit(unit)) =
            (placement, &target)
        {
            self.world.emit_effect(EffectRequest {
                graphic_effect: graphic.handle() as u64,
                place: EffectPlace::Unit { unit: *unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
            });
            Some(GraphicTarget::IconQueued)
        } else {
            Some(target)
        }
    }

    pub(super) fn visibility(&mut self, player: i32, enabled: bool, local: bool) {
        if let Some(p) = self.player(player.into()) {
            p.rts.mSeesAll = enabled;
        } else if self.offline.is_some() {
            return;
        }
        if local {
            use crate::world::outputs::{MediaRequest, ScenarioNotice};
            MediaRequest::scenario_notice(ScenarioNotice::RedrawMinimap).queue(self.world);
        }
    }

    pub(super) fn award_points(mut self, slot: i32, amount: u32) {
        use crate::world::outputs::{MediaRequest, ScenarioNotice};
        if let Some(player) = self.player(slot.into()) {
            let civ = &mut player.civilization;
            civ.mAvailablePoints = civ.mAvailablePoints.wrapping_add(amount);
            civ.mMaxPoints = civ.mMaxPoints.wrapping_add(amount);
            civ.mNoPointsAdded = false;
        }
        MediaRequest::scenario_notice(ScenarioNotice::BlinkCivilization).queue(self.world);
    }

    /// Resolve a staged player through the published slot before validating
    /// its handle in the installed player arena.
    pub(super) fn player(&mut self, index: i64) -> Option<&mut crate::world::Player> {
        if self.offline.is_some() {
            return self.world.player_mut(crate::ids::PlayerId::from_index(usize::try_from(index).ok()?)?);
        }
        let handle = WorldView::from_world(self.world)?.player(usize::try_from(index).ok()?)?.handle();
        let id = self.world.player_id_of_addr(handle as usize)?;
        self.world.player_mut(id)
    }

    /// Resolve the retained roster only after the preceding mutation has finished.
    pub(super) fn roster_slot(&self, index: usize) -> Option<u64> {
        RosterSlot::select(self.view, self.offline.is_some(), index)?.resolve(self.world)
    }

    pub(super) fn unit<E: UnitMutation>(&mut self, source: ScenarioUnit, edit: E) -> E::Output {
        let part = source.handle(self.world);
        edit.apply(self.world, part)
    }
}

pub(super) fn unit_transform(world: &crate::World, handle: u64) -> Option<ee_base::math::types::GeTransformation> {
    let complex = UnitView::from_world_handle(world, handle)?.complex_unit_in(world)?;
    Some(ee_base::math::types::GeTransformation { m: complex.transform_in(world) })
}

pub(super) fn graphic_kind(
    table: &crate::world::graphic_effects::GraphicEffects,
    graphic: GraphicEffectId,
) -> GraphicKind {
    let kind = table.active_fields(graphic.handle() as u64).map_or(0, |f| f.mKind);
    GraphicKind::from_id(kind)
}

pub(super) fn placement_point(x: i32, y: i32, height: f32, terrain: i32) -> ee_base::math::types::Ge3DPoint {
    let water = terrain == kTerrainDeepWater as i32 || terrain == kTerrainShallowWater as i32;
    ee_base::math::types::Ge3DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5, z: if water { 0.0 } else { height } }
}

impl super::media_effects::FlareTarget {
    pub(super) fn resolve(self, records: &ScenarioRecords<'_>) -> Option<(i32, i32)> {
        let world = records.world;
        match self {
            Self::Tile(x, y) => Some((x, y)),
            Self::Object(index) => {
                let object = records.current_lists().object(index as usize).expect("live object");
                // Stop at the first existing unit even if its tile is absent.
                let handle = object.mUnits.items.iter().find_map(|&id| {
                    let handle = records.saved(id).handle;
                    UnitView::from_world_handle(world, handle).map(|_| handle)
                })?;
                flare_tile(world, handle)
            }
        }
    }
}

/// A flare follows a carried unit to its container. An absent tile suppresses it.
pub(super) fn flare_tile(world: &crate::World, handle: u64) -> Option<(i32, i32)> {
    let unit = UnitView::from_world_handle(world, handle)?;
    let complex = unit.complex_unit_in(world)?;
    let target = match complex.container_id() {
        Some(id) => UnitView::from_world_id(world, id)?,
        None => unit,
    };
    target.tile_in(world)?;
    let (x, y) = target.tile_xy();
    Some((x as i32, y as i32))
}

/// `(mDomains & flag) != 0`.
fn domains(k: ClassView, flag: u8) -> bool {
    k.unit_class().fields.mDomains & flag != 0
}

/// Set Favorite Units checks movement and attack capabilities on the same class.
pub(super) fn can_favor(w: &crate::World, slot: crate::scenario::effect_types::Favorite, class: i32) -> bool {
    let Ok(index) = usize::try_from(class) else { return false };
    w.unit_classes().at(index).is_some_and(|k| favorite_eligible(slot, &k.fields))
}

fn favorite_eligible(
    slot: crate::scenario::effect_types::Favorite,
    fields: &crate::world::unit_class_fields::EeUnitsUnitClassFields,
) -> bool {
    use crate::scenario::effect_types::Favorite;
    const NOT_LAND: [u32; 22] = [0, 1, 2, 3, 4, 9, 10, 11, 12, 14, 17, 18, 19, 20, 21, 22, 24, 25, 31, 32, 33, 34];
    let moves = fields.mMaxVelocity > 0.;
    if fields.mIsProjectile || !moves {
        return false;
    }
    let air = fields.mDomains & kMovementAir as u8 != 0;
    let sea = fields.mDomains & kMovementSea as u8 != 0;
    match slot {
        Favorite::Air => air && !fields.mIsLandBuildingClass && fields.mAttack > 0,
        Favorite::Land => {
            !sea && !fields.mIsLandBuildingClass
                && !NOT_LAND.contains(&fields.mCategory)
                && (!air || crate::units::cls_dispatch::flies_over(fields.mCategory as usize, fields.mDomains))
        }
        Favorite::Sea => sea && fields.mAttack > 0,
    }
}

/// `gWorld.GetPlayerIndex(player)`: the last world slot below `mNumPlayers` holding it, -1 for none.
fn player_index(w: &WorldView, player: u64) -> i32 {
    let mut result = -1;
    for i in 0..w.num_players() as usize {
        if w.player(i).map_or(0, |p| p.handle()) == player {
            result = i as i32;
        }
    }
    result
}

pub(super) fn effect_unit_in(world: &crate::World, view: Option<&WorldView>, handle: u64) -> Option<EffectUnit> {
    let u = UnitView::from_world_handle(world, handle)?;
    let complex = u.complex_unit_in(world);
    let class = u.class_in(world);
    let player = u.player_in(world);
    let container = complex.and_then(|c| UnitView::from_world_id(world, c.container_id()?));
    let (x, y) = u.tile_xy();
    Some(EffectUnit {
        id: u.id(),
        complex_handle: complex.map_or(0, |c| c.handle()),
        turns: u
            .unit_fields()
            .mComplexUnit
            .and_then(|id| world.units().get(id))
            .is_some_and(|unit| crate::units::pm_flight::rates_in(world, unit).angular.max > 0.),
        hit_points: u.unit_fields().mHitPoints,
        damaged: u.stats().is_some_and(|s| u.hit_points() < s.max_hit_points()),
        tile: (x as i32, y as i32),
        on_tile: u.tile_in(world).is_some(),
        player: player.map_or(-1, |p| p.id() as i32),
        player_index: match view {
            Some(view) => player_index(view, player.map_or(0, |p| p.handle())),
            None => u.player_id().map_or(-1, |id| i32::from(id.raw())),
        },
        unit_type: class.map_or(0, |k| k.unit_type() as i32),
        category: class.map_or(0, |k| k.category() as u32),
        command: complex.map_or(0, |c| c.command_type()),
        disabled: complex.is_some_and(|c| c.complex_fields().mIsDisabled),
        commandable: complex.is_some_and(|c| c.complex_fields().mIsCommandable),
        deletable: class.is_some_and(|k| k.unit_class().fields.mIsDeletable),
        wall: class.is_some_and(|k| k.wall()),
        has_goal: complex.is_some_and(|c| c.goal_handle() != 0),
        tree: class.is_some_and(|k| k.tree()),
        // Plain units historically answered 0 for a missing complex record.
        container: if complex.is_none() { Some(0) } else { container.map(|c| c.id()) },
        container_type: container.and_then(|c| c.class_in(world)).map_or(0, |k| k.unit_type() as i32),
        air: class.is_some_and(|k| domains(k, kMovementAir as u8)),
        land_building: class.is_some_and(|k| k.land_building()),
        transport: class.is_some_and(|k| k.unit_class().fields.is_transport()),
        drop_site: class.is_some_and(|k| k.unit_class().fields.is_drop_site()),
        garrison: class.map_or(0, |k| k.unit_class().fields.mGarrisonCapacity),
        cargo: complex.map_or(0, |c| c.cargo_len()),
    })
}

/// Read one unit and its linked records under a single world borrow. The part
/// owns resource amounts, while its complex owner owns the runtime counters.
pub(super) fn change_state(world: &crate::World, handle: u64) -> Option<ChangeState> {
    let u = UnitView::from_world_handle(world, handle)?;
    let c = u.complex_unit_in(world);
    let k = u.class_in(world).map(|k| &k.unit_class().fields);
    let s = u.stats().map(|s| &s.upgrade().fields);
    Some(ChangeState {
        complex: c.is_some(),
        complex_handle: c.map_or(0, |unit| unit.handle()),
        animation: c.map_or_else(Animation::default, |unit| Animation {
            complex: unit.handle(),
            animation: i64::from(unit.complex_fields().mAnimation),
            frame: unit.model_frame_in(world) as i64,
        }),
        owner: crate::units::rec::player_handle_in(world, u.player_id()),
        population: c.map_or(0, |unit| unit.complex_fields().mGarrisonPopulation as i64),
        hp: u.hit_points() as i32,
        max_hp: u.stats().map_or(0, |s| s.max_hit_points() as i32),
        resource: u.class_in(world).is_some_and(|c| c.category() == 1),
        carry: s.map_or(0, |v| v.mCarryAmount as i32),
        amount: u.resource_amount() as i32,
        gathering: c.is_some_and(|u| u.command_type() == kActionGatherResource as u32),
        resource_type: c.map_or(0, |u| u.resource_type() as u32),
        max_flight: s.map_or(0, |v| v.mFlightTime as i32),
        flight: c.map_or(0, |u| u.complex_fields().mFlightTime as i32),
        capacity: k.map_or(0, |k| k.mGarrisonCapacity as i32),
        garrison: c.map_or(0, |u| u.complex_fields().mGarrisonCount as i32),
        max_ammo: k.map_or(0, |k| k.mAmmunition as u32),
        ammo: c.map_or(0, |u| u.complex_fields().mAmmunition as u32),
        class_scale: k.map_or(0., |k| k.mScale),
        scale: c.map_or(0., |u| u.model_scale()),
        reload: (s.map_or(0, |v| v.mReloadTime as i32), c.map_or(0, |u| u.complex_fields().mReloadTimer as i32)),
        power: (s.map_or(0, |v| v.mPower as i32), c.map_or(0, |u| u.complex_fields().mPower as i32)),
        rotting: (k.map_or(0, |k| k.mRottingTime as i32), c.map_or(0, |u| u.complex_fields().mRottingAwayTime as i32)),
        variables: std::array::from_fn(|i| {
            c.and_then(|u| u.complex_fields().mUnitVariables.get(i).copied()).unwrap_or_default()
        }),
    })
}

/// Only the direct assignments from EEChangeUnit. Virtual actions stay with
/// the host, outside the mutable World borrow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum UnitEdit {
    Scale(f32),
    ResourceAmount(i32),
    ResourceType(u32),
    FlightTime(i32),
    Variable(usize, i32),
    Ammunition(u32),
    ReloadTimer(i32),
    Power(i32),
    Rotting(i32),
}

impl UnitEdit {
    pub(super) fn apply(self, world: &mut crate::World, handle: u64) -> Option<i64> {
        let id = unit_id_in(world, handle);
        let units = world.units_mut();
        let complex = |id| units.get(id)?.unit.mComplexUnit;
        match self {
            // The host consumed these operations even when no target existed.
            Self::ResourceAmount(amount) => {
                if let Some(u) = id.and_then(|id| units.get_mut(id)) {
                    u.unit.mResourceAmount = amount;
                }
            }
            Self::ResourceType(kind) => {
                if let Some(u) = id.and_then(|id| units.get_mut(id)) {
                    u.unit.mResourceType = kind;
                }
            }
            Self::FlightTime(time) => {
                if let Some(u) = id.and_then(complex).and_then(|cid| units.get_mut(cid)) {
                    u.complex.mFlightTime = time;
                }
            }
            Self::Variable(index, value) => {
                if let Some(slot) = id
                    .and_then(complex)
                    .and_then(|cid| units.get_mut(cid))
                    .and_then(|u| u.complex.mUnitVariables.get_mut(index))
                {
                    *slot = value;
                }
            }
            Self::Scale(scale) => units.get_mut(complex(id?)?)?.physical_model.scale = scale,
            Self::Ammunition(n) => units.get_mut(complex(id?)?)?.complex.mAmmunition = n,
            Self::ReloadTimer(t) => units.get_mut(complex(id?)?)?.complex.mReloadTimer = t,
            Self::Power(n) => units.get_mut(complex(id?)?)?.complex.mPower = n,
            Self::Rotting(t) => units.get_mut(complex(id?)?)?.complex.mRottingAwayTime = t,
        }
        Some(0)
    }
}

pub(super) fn object_unit(world: &crate::World, handle: u64) -> Option<crate::scenario::host::ObjectUnit> {
    use crate::scenario::host::ObjectUnit;
    let u = UnitView::from_world_handle(world, handle)?;
    let alive = u.hit_points() as i32 > 0;
    let tree = u.class_in(world).is_some_and(|k| k.tree());
    let complex = u.complex_unit_in(world);
    Some(ObjectUnit {
        alive,
        tree,
        complex: complex.is_some(),
        part: complex
            .and_then(|c| c.previous_part_id())
            .and_then(|id| world.units().handle_of(id))
            .is_some_and(|handle| handle != 0),
    })
}

struct ObjectMembers<'edit, 'a, 'view> {
    edit: &'edit mut ScenarioEdit<'a, 'view>,
    id: crate::ids::ScenarioElementId,
}

impl super::objeval::Members for ObjectMembers<'_, '_, '_> {
    fn selection(&mut self, member: Option<super::objeval::MemberCheck>) -> super::objeval::Selection {
        self.edit.snapshot().object_selection(self.id, member)
    }
    fn edit_object(&mut self, operation: super::objeval::ObjectEdit<'_>) {
        operation.apply(self.edit.world, self.edit.view, self.id, self.edit.offline.map(|o| o.manager));
    }
    fn units(&self) -> Vec<u32> {
        super::store::ScenarioLists::current(self.edit.world)
            .object_by_id(self.id)
            .expect("live object")
            .mUnits
            .items
            .clone()
    }
    fn selected(&self, player: i32, id: i32) -> bool {
        let slot = self.edit.recipient(player).map_or(0, |p| p.handle());
        super::unit_views::SavedUnit::resolve(self.edit.world, id as u32).selected_by(slot)
    }
    fn visible(&self, player: i32, id: i32) -> bool {
        let slot = self.edit.recipient(player).map_or(0, |p| p.handle());
        let handle = super::unit_views::SavedUnit::resolve(self.edit.world, id as u32).handle;
        crate::combat::leaves::seen_by_in(self.edit.world, handle, Some(slot), false)
    }
}

pub(super) struct Catalog<'a>(pub(super) &'a crate::World);
impl super::object::ClassQuery for Catalog<'_> {
    fn read_class(&mut self, op: ScenarioRead, _sim_world: &crate::World) -> i64 {
        self.query(op).expect("scenario class filter query")
    }
}

/// Walk the owners in scenario choice order and preserve each linked list's order.
/// The filter reads class slots by type number, which can differ from the unit's own slot.
pub(super) fn matching_player_units(
    world: &crate::World,
    view: Option<WorldView<'_>>,
    offline_manager: Option<crate::ids::ScenarioManagerId>,
    players: &[i32],
    filter: &super::object::EeScenarioObjectFilter,
    sim_world: &crate::World,
) -> Vec<u32> {
    // A missing publication alone does not select the installed roster.
    if view.is_none() && offline_manager.is_none() {
        return Vec::new();
    }
    let mut catalog = Catalog(world);
    let mut matches = Vec::new();
    for &player in players {
        let Some(owner) = roster_player(world, view, player) else { continue };
        for unit in owner.units_in(world) {
            let class = unit.class_in(world).map_or(0, |k| k.unit_type() as u32);
            if super::object::accepts_class(&mut catalog, filter, class, sim_world) {
                matches.push(unit.id());
            }
        }
    }
    matches
}

/// The saved bucket determines existence. Class and player follow the
/// retained publication, even while a different player is installed.
pub(super) fn matching_parent_units(
    world: &crate::World,
    view: Option<WorldView<'_>>,
    fields: &super::fields::EeScenarioObjectFields,
    members: &[u32],
    owners: &[i32],
    sim_world: &crate::World,
) -> Vec<u32> {
    let filter = super::object::EeScenarioObjectFilter::from(fields);
    let mut catalog = Catalog(world);
    members
        .iter()
        .copied()
        .filter(|&id| {
            let saved = if view.is_some() {
                super::unit_views::SavedUnit::published(world, id)
            } else {
                super::unit_views::SavedUnit::resolve(world, id)
            };
            if UnitView::from_world_handle(world, saved.handle).is_none() {
                return false;
            }
            let handle = view.map_or(saved.handle, |v| crate::units::uu_cases::world_unit_in_view(world, v, id));
            let unit = UnitView::from_world_handle(world, handle);
            let class = unit.as_ref().and_then(|u| u.class_in(world)).map_or(0, |class| class.unit_type() as u32);
            super::object::accepts_class(&mut catalog, &filter, class, sim_world)
                && owners.contains(&unit.and_then(|u| u.player_in(world)).map_or(0, |player| player.id() as i32))
        })
        .collect()
}

pub(super) fn map_size(map: crate::world::MapView<'_>) -> (i32, i32) {
    let r = &map.as_map().rts;
    (r.mL195610 as i32, r.mL195614 as i32)
}

pub(super) fn unit_tile(world: &crate::World, handle: u64) -> (i32, i32) {
    world.units().get_by_handle(handle).map(|u| (u.rts.mTileX as i32, u.rts.mTileY as i32)).unwrap_or_default()
}

pub(super) fn line_of_sight(world: &crate::World, handle: u64) -> f32 {
    let Some(c) = UnitView::from_world_handle(world, handle).and_then(|u| u.complex_unit_in(world)) else {
        return 0.;
    };
    c.stats().map_or(0., |s| s.upgrade().fields.mLineOfSight + c.sight())
}

pub(super) fn placement_source(
    world: &crate::World,
    view: Option<WorldView<'_>>,
    id: u32,
    mode: u32,
) -> super::placement::PlacementSource {
    use super::placement::PlacementSource;
    let handle = match view {
        Some(view) => crate::units::uu_cases::world_unit_in_view(world, view, id),
        None => crate::units::uu_cases::scenario_unit_in(world, id),
    };
    let Some(unit) = UnitView::from_world_handle(world, handle) else { return PlacementSource::Reuse };
    if unit.hit_points() as i32 <= 0 {
        return PlacementSource::Reuse;
    }
    let (x, y) = unit.tile_xy();
    let (x, y) = (x as i32, y as i32);
    match mode {
        0 => PlacementSource::Radius(x, y, line_of_sight(world, handle)),
        1 => PlacementSource::Radius(x, y, unit.stats().map_or(0., |stats| stats.range())),
        2 => PlacementSource::Adjacent(x, y, unit.class_in(world).map_or(0, |class| class.tile_size() as i32)),
        _ => PlacementSource::Clear,
    }
}

pub(super) fn published_manager(view: Option<WorldView<'_>>) -> Option<crate::ids::ScenarioManagerId> {
    crate::ids::ScenarioManagerId::from_raw(view?.fields().get().mScenarioManager as usize as u64)
}

/// A snapshot source for the published scenario. The retained view selects
/// the player buckets and manager. Arena references stay inside this read.
pub(super) struct ScenarioRecords<'a> {
    pub(super) offline: Option<super::trigger_members::OfflineTrigger>,
    world: &'a crate::World,
    view: Option<WorldView<'a>>,
}

impl<'a> ScenarioRecords<'a> {
    fn player_choice(&self, kind: super::condition::PlayerSelector) -> super::condition::PlayerChoice {
        if self.offline.is_some() {
            super::condition::PlayerChoice::installed(self.world, kind)
        } else {
            published_choice(self.view, kind)
        }
    }

    #[cfg(not(test))]
    pub(super) fn installed(world: &'a crate::World, trigger: super::trigger_members::OfflineTrigger) -> Self {
        Self { world, offline: Some(trigger), view: None }
    }

    #[cfg(not(test))]
    pub(super) fn installed_stance(
        &self,
        ids: [u32; 2],
        stance: u32,
    ) -> Option<crate::units::player_diplomacy::WorldStance> {
        let player = |id: u32| self.world.player(crate::ids::PlayerId::from_index(id as usize)?).map(|p| p.as_handle());
        Some(crate::units::player_diplomacy::WorldStance {
            ids,
            players: [player(ids[0])?, player(ids[1])?],
            stance,
            map: self.world.map().is_some(),
        })
    }

    pub(super) fn current_lists(&self) -> super::store::ScenarioLists<'a> {
        match self.offline {
            Some(input) => super::store::ScenarioLists::new(self.world.scenario(), Some(input.manager)),
            None => super::store::ScenarioLists::current(self.world),
        }
    }

    /// The manager is sampled before checksums and other callbacks. Those
    /// callbacks may publish a different manager before this read.
    pub(super) fn capture_lists(&self, manager: u64) -> super::store::ScenarioLists<'a> {
        super::store::ScenarioLists::new(self.world.scenario(), crate::ids::ScenarioManagerId::from_raw(manager))
    }

    pub(super) fn object_selection(
        &self,
        object: crate::ids::ScenarioElementId,
        member: Option<super::objeval::MemberCheck>,
    ) -> super::objeval::Selection {
        use super::objeval::Selection;
        let Some(object) = self.current_lists().object_by_id(object) else { return Selection::default() };
        let fields = object.mFields;
        let candidate = member.and_then(|check| {
            let id = *object.mUnits.items.get(check.index)?;
            self.member_candidate(&fields, check, id)
        });
        Selection { fields, count: object.mUnits.items.len(), candidate }
    }

    fn member_candidate(
        &self,
        fields: &super::fields::EeScenarioObjectFields,
        check: super::objeval::MemberCheck,
        id: u32,
    ) -> Option<super::objeval::Candidate> {
        use super::objeval::{attribute_matches, state_matches, Candidate};
        let saved = self.saved(id);
        let unit = object_unit(self.world, saved.handle).filter(|&u| check.eligible(u))?;
        let command = if fields.mHasStateCheck != 0 && unit.complex {
            let handle =
                self.view.map_or(saved.handle, |v| crate::units::uu_cases::world_unit_in_view(self.world, v, id));
            UnitView::from_world_handle(self.world, handle)
                .and_then(|u| u.complex_unit_in(self.world))
                .map_or(0, |c| c.command_type() as u32)
        } else {
            0
        };
        let passed = state_matches(fields, unit, command)
            && (fields.mHasAttributeCheck == 0
                || attribute_matches(fields, saved.attribute(fields.mAttribute, fields.mIsAttributePercent)));
        Some(Candidate { id: id as i32, passed })
    }

    pub(super) fn capture_effect(
        &self,
        manager: u64,
        record: &mut crate::app::capture_record::Record,
        effect: &super::fields::EeScenarioEffectFields,
        scene: ScenarioContext<'_>,
    ) -> super::sm_capture::CaptureClock {
        let (count, view) = if self.offline.is_some() {
            (installed_player_count(self.world), None)
        } else {
            (self.view.map_or(0, |view| view.num_players() as usize), self.view)
        };
        let players: Vec<_> =
            (0..count).map(|slot| roster_player(self.world, view, slot as i32).map_or(0, |p| p.handle())).collect();
        // SMEW excludes the rolling map window. Read the lockstep inputs
        // directly without publishing a temporary network checksum.
        let sum = scene.physics.map_or(0, |input| {
            crate::units::sync_checksum::ChecksumParts::read(self.world, 0x153, input.processed)
                .finish_in(self.world, 0)
        });
        record.u32(sum);
        super::sm_capture::effect_tail(record, self.world, &self.capture_lists(manager), effect, &players);
        capture_clock(self.world, scene, self.world.storms.enabled_manager().is_some())
    }

    pub(super) fn lists(&self) -> super::store::ScenarioLists<'a> {
        super::store::ScenarioLists::new(
            self.world.scenario(),
            self.offline.map(|o| o.manager).or_else(|| published_manager(self.view)),
        )
    }

    pub(super) fn live_lists(&self) -> super::store::ScenarioLists<'a> {
        let manager =
            self.offline.map(|input| input.manager).or_else(|| published_manager(self.view)).expect("live manager");
        super::store::ScenarioLists::new(self.world.scenario(), Some(manager))
    }

    pub(super) fn calamities(&self, slot: u32) -> super::calamity_effects::CalamityChoices<'a> {
        let published = self.view.and_then(|view| view.player(slot as usize)).map(|p| p.handle());
        super::calamity_effects::CalamityChoices::new(self.world, published, slot)
    }

    #[cfg(not(test))]
    pub(super) fn supports_population(
        &self,
        choice: u32,
        rules: Option<crate::units::player_econ::PopulationRules>,
    ) -> bool {
        rules.is_some_and(|rules| super::condition::PlayerChoice::supports_population(self.world, choice, rules))
    }

    pub(super) fn matches_technology(&self, players: &[i32], technology: i32, any: bool) -> bool {
        let available = players.iter().map(|&player| {
            let Some(published) = roster_player(self.world, self.view, player) else {
                return false;
            };
            super::tech_native::technology_available_in(self.world, published, technology)
        });
        super::condition::technology_matches(available, any)
    }

    pub(super) fn attribute(&self, unit: u32, attribute: u32, percent: bool) -> i32 {
        if self.offline.is_some() {
            return self.saved(unit).attribute(attribute, percent);
        }
        let handle = crate::units::uu_cases::world_unit_in_view(self.world, self.view.expect("live world"), unit);
        super::unit_views::read_attribute(self.world, handle, attribute, percent)
    }

    pub(super) fn placement_sources(&self, object: usize, mode: u32) -> Vec<super::placement::PlacementSource> {
        let lists = self.lists();
        let units = &lists.object(object).expect("live object").mUnits.items;
        units.iter().map(|&id| placement_source(self.world, self.view, id, mode)).collect()
    }

    /// Resolve the active part and its complex unit without passing the
    /// arena through to order handlers.
    pub(super) fn complex(&self, source: impl Into<ScenarioUnit>) -> Option<(u64, &'a crate::world::Unit)> {
        let (handle, id) = source.into().complex_in(self.world)?;
        self.world.units().get(id).map(|unit| (handle, unit))
    }

    pub(super) fn complex_handle(&self, id: u32) -> u64 {
        self.complex(ScenarioUnit::PlayerBucket(id)).map_or(0, |(handle, _)| handle)
    }

    /// Garrison orders keep the group's order and its missing slots. Resolve
    /// each member through the saved player bucket before preparing the goal.
    pub(super) fn garrison_members(&self, group: Option<crate::ids::GroupId>, load: &mut Vec<u64>) {
        load.clear();
        let Some(group) = group else {
            return;
        };
        let members = crate::units::group_obj::members(self.world, group);
        load.extend(members.iter().map(|&unit| self.complex_handle(self.member_id(unit))));
    }

    /// Decide whether to reuse a load goal against the same generation of
    /// the container that will receive a replacement.
    pub(super) fn load_target(&self, source: ScenarioUnit) -> (u64, Option<(u8, crate::ids::GoalId)>) {
        let Some((handle, unit)) = self.complex(source) else { return (0, None) };
        let goal = unit.complex.mGoalState.and_then(|id| self.world.goals().get(id).map(|goal| (goal.kind, id)));
        (handle, goal)
    }

    #[cfg(not(test))]
    pub(super) fn group_worker(&self, group: crate::ids::GroupId, flags: u32) -> u64 {
        crate::units::group_obj::find_unit_with_flags(self.world, group, flags)
    }

    pub(super) fn group_slot(&self, group: Option<crate::ids::GroupId>, index: u32) -> super::group_orders::GroupSlot {
        let Some(group) = group else {
            return super::group_orders::GroupSlot { count: 0, id: None };
        };
        super::group_orders::GroupSlot::read(self.world, group, index)
    }

    pub(super) fn member_id(&self, handle: u64) -> u32 {
        self.world.units().get_by_handle(handle).map_or(u32::MAX, |u| u.rts.mUnitID)
    }

    /// Saved ids follow the currently published player's bucket, which can
    /// differ from the retained view while players are being reloaded.
    pub(super) fn saved(&self, id: u32) -> super::unit_views::SavedUnit<'a> {
        if self.offline.is_some() {
            super::unit_views::SavedUnit::resolve(self.world, id)
        } else {
            super::unit_views::SavedUnit::published(self.world, id)
        }
    }

    pub(super) fn geography(&self) -> super::area::Geography<'_, '_> {
        super::area::Geography::new(self.world, self.view)
    }

    /// A missing endpoint uses its location or the camera's current focus.
    pub(super) fn endpoints(&self, ids: [Option<u32>; 2]) -> [Option<crate::ids::SavedUnitId>; 2] {
        ids.map(|id| id.filter(|id| self.saved(*id).handle != 0).map(crate::ids::SavedUnitId::new))
    }

    pub(super) fn event_targets(&self) -> super::event::EventTargets<'a, crate::World> {
        super::event::EventTargets::new(self.world)
    }

    #[cfg(not(test))]
    pub(super) fn wall_owner(&self, slot: i32, class: u64) -> Option<u64> {
        if self.offline.is_none() && self.view.is_none() {
            return None;
        }
        let owner = roster_player(self.world, self.view, slot)?.handle();
        self.creation().is_wall(owner, class).then_some(owner)
    }

    pub(super) fn creation(&self) -> super::placement_effects::CreationView<'a> {
        super::placement_effects::CreationView::new(self.world)
    }

    pub(super) fn catalog(&self) -> Catalog<'a> {
        Catalog(self.world)
    }
}

impl ScenarioEdit<'_, '_> {
    /// The retained publication selects the recipient. An earlier callback
    /// may have replaced its tree or upgrade array, so bind on every phase.
    fn recipient(&self, slot: i32) -> Option<PlayerView<'_>> {
        roster_player(self.world, self.view, slot)
    }

    pub(super) fn finish_group(
        self,
        finish: &mut super::group_orders::Finishing,
        group: crate::ids::GroupId,
        player: u32,
    ) -> Option<super::group_orders::Repair> {
        finish.advance(self.world, group, player)
    }

    /// Statistic entries target the retained player handle. Saved fields
    /// follow the installed slot, which can differ while loading a scenario.
    pub(super) fn attribute(
        mut self,
        slot: i32,
        source: Option<crate::ids::ScenarioElementId>,
        change: super::player::Change,
    ) {
        use super::player::Change;
        use crate::units::player_stats::{series, Tribute};
        let handle = self.recipient(slot).map_or(0, |p| p.handle());
        let slot = i64::from(slot);
        match change {
            Change::Population { bonus, pending_player, amount } => {
                if let Some(p) = self.attribute_player(slot) {
                    p.fields.mShareBonus = bonus;
                }
                let (store, manager) = self.current().expect("live manager");
                super::read_compose::pending_population(store, manager, source, pending_player, amount);
            }
            Change::AddTribute { received, resource, amount } => {
                Tribute { resource, amount }.record_in(self.world, handle, received)
            }
            Change::StatisticAdd(index, value) => series(handle, index).raise_in(self.world, value),
            Change::StatisticSet(index, value) => series(handle, index).set_in(self.world, value),
            Change::Tribute { index, series: stat, delta, value } => {
                series(handle, stat).raise_in(self.world, delta);
                if let Some(p) = self.attribute_player(slot) {
                    p.saved.mTributes[index] = value;
                }
            }
            Change::Resource(index, value) => {
                if let Some(p) = self.attribute_player(slot) {
                    p.saved.mResourceCaps[index] = value;
                }
            }
            Change::Variable(index, value) => {
                if let Some(p) = self.attribute_player(slot) {
                    p.saved.mScenarioVariables[index] = value;
                }
            }
            Change::MiningLimit(value) => {
                if let Some(p) = self.attribute_player(slot) {
                    p.fields.mMiningLimit = value;
                }
            }
            Change::Difficulty(value) => {
                if let Some(cp) = self.attribute_player(slot).and_then(|p| p.computer.as_deref_mut()) {
                    cp.fields.mDifficulty = value;
                }
            }
        }
    }

    /// A standalone attribute edit targets the installed seat. A retained
    /// live view must never fall back to it during a staged replacement.
    fn attribute_player(&mut self, slot: i64) -> Option<&mut crate::world::Player> {
        if self.view.is_some() {
            return self.player(slot);
        }
        self.world.player_mut(crate::ids::PlayerId::from_index(usize::try_from(slot).ok()?)?)
    }

    pub(super) fn change_technology(
        self,
        slot: i32,
        source: Option<crate::ids::ScenarioElementId>,
        phase: Option<super::technology_effects::TechnologyPhase>,
    ) -> Option<(u64, super::technology_effects::TechnologyAction)> {
        if let Some(phase) = phase {
            let handle = self.recipient(slot).map_or(0, |p| p.handle());
            if let Some(action) = super::technology_effects::advance_technology(self.world, handle, source, phase) {
                return Some((handle, action));
            }
        }
        // Research and obsolescence end with a tree walk outside the borrow.
        // Queue exactly once on their return or when a phase completes here.
        if let Some((store, manager)) = self.current() {
            store.add_pending_copy(manager, source);
        }
        None
    }

    #[cfg(not(test))]
    pub(super) fn change_class(
        self,
        slot: i32,
        ty: Option<u32>,
        change: super::effect_types::AttributeChange,
        phase: super::class_effects::Phase,
        record: Option<&mut super::class_effects::ClassRecord>,
    ) -> Option<super::class_effects::SightAction> {
        let player = self.recipient(slot).map(|p| (p.handle(), p.id() as i32));
        let manager = self.effect_manager();
        phase.advance(self.world, player, manager, ty, change, record)
    }

    fn effect_manager(&self) -> Option<crate::ids::ScenarioManagerId> {
        self.offline.map(|input| input.manager).or_else(|| super::entry::current_manager_in(self.world))
    }

    /// No callbacks can modify the selection during a stance or name edit.
    /// Copy the ids once to free the arena for mutations of each target.
    fn member_ids(&self, object: u32) -> Vec<u32> {
        super::store::ScenarioLists::new(self.world.scenario(), self.effect_manager())
            .object(object as usize)
            .expect("live object")
            .mUnits
            .items
            .clone()
    }

    pub(super) fn favorite(&self, slot: super::effect_types::Favorite, class: i32) -> Option<u32> {
        can_favor(self.world, slot, class).then_some(class as u32)
    }

    pub(super) fn apply_attributes(
        self,
        walk: &mut super::unit_effects::AttributeWalk,
        recording: bool,
    ) -> Option<(UnitIdentity, Option<FollowUp>)> {
        let manager = self.effect_manager();
        walk.advance(self.world, manager, recording)
    }

    pub(super) fn advance_members(
        self,
        effect: super::unit_effects::MemberEffect,
        object: u32,
        scan: &mut super::unit_effects::MemberScan,
        previous: Option<super::unit_effects::MemberAction>,
    ) -> Option<super::unit_effects::MemberAction> {
        let manager = self.effect_manager();
        effect.advance(self.world, manager, object, scan, previous)
    }

    pub(super) fn set_member_stance(self, object: u32, stance: super::unit_effects::Stance) {
        for id in self.member_ids(object) {
            let handle = ScenarioUnit::PlayerBucket(id).handle(self.world);
            super::unit_effects::ComplexEdit::Stance(stance).apply(self.world, handle);
        }
    }

    /// Only an empty selection requests the class fallback. A selection
    /// consisting entirely of dead or missing units still suppresses it.
    pub(super) fn rename(
        self,
        effect: crate::ids::ScenarioElementId,
        target: super::unit_effects::RenameTarget,
    ) -> super::unit_effects::RenameResult {
        use super::unit_effects::{
            RenameResult::{Complete, EmptySelection},
            RenameTarget,
        };
        let name = self.world.scenario().element(effect).and_then(|e| e.as_effect()).map(|e| e.mNewName.clone());
        match target {
            RenameTarget::Members(object) => {
                let ids = self.member_ids(object);
                if ids.is_empty() {
                    return EmptySelection;
                }
                let Some(name) = name else {
                    return Complete;
                };
                for id in ids {
                    let key = if self.offline.is_some() {
                        crate::units::rec::UnitKey::Handle(ScenarioUnit::PlayerBucket(id).handle(self.world))
                    } else {
                        crate::units::rec::UnitKey::PlayerBucket(id)
                    };
                    let Some((_, unit)) = key.resolve(self.world) else {
                        continue;
                    };
                    if unit.unit.mHitPoints > 0 {
                        let stats = crate::ids::StatsHandle::opt_u64(unit.unit.mStats);
                        if let Some(upgrade) = self.world.upgrade_mut(stats) {
                            upgrade.name_mut().assign(&name);
                        }
                    }
                }
            }
            RenameTarget::Class { slot, class } => {
                let Some(name) = name else {
                    return Complete;
                };
                let Some(player) = self.recipient(slot) else {
                    return Complete;
                };
                let Ok(index) = u16::try_from(class) else {
                    return Complete;
                };
                let Some(kind) = self.world.class(crate::ids::ClassId::new(index)) else {
                    return Complete;
                };
                let stats = self
                    .world
                    .player_by_handle(player.handle())
                    .and_then(|p| p.objects.upgrades.get(kind.fields.mUnitType as usize).copied());
                if let Some(upgrade) = stats.and_then(|stats| self.world.upgrade_mut(stats)) {
                    upgrade.name_mut().assign(&name);
                }
            }
        }
        Complete
    }

    pub(super) fn cast(
        self,
        state: &super::run_state::EeScenarioRunState,
        kind: super::calamity_effects::CalamityIndex,
        scan: &mut super::calamity_effects::CastScan,
    ) -> Option<crate::tech::calamity_record::CastAdmission> {
        use super::calamity_effects::{CastScan, CastStep};
        // Only a skipped target can continue under the same borrow. Every
        // issued order, including a rejected one, crosses the delivery boundary.
        loop {
            match scan.step(self.world, state, kind, self.offline)? {
                CastStep::Skip if matches!(scan, CastScan::At { .. }) => return None,
                CastStep::Skip => {}
                CastStep::Issued(admission) => return Some(admission),
            }
        }
    }
}

impl Catalog<'_> {
    pub(super) fn query(&self, op: ScenarioRead) -> Option<i64> {
        super::unit_views::class_read(self.0, op)
    }
}

fn published_choice(
    view: Option<WorldView<'_>>,
    kind: super::condition::PlayerSelector,
) -> super::condition::PlayerChoice {
    use super::condition::PlayerChoice;
    PlayerChoice::read(kind, view.map_or(0, |view| view.num_players() as u32), |slot, human| {
        view.and_then(|view| view.player(slot as usize)).is_some_and(|p| {
            if human {
                !p.player().objects.mHumanPlayer.is_null()
            } else {
                p.has_computer_player()
            }
        })
    })
}

/// Published fields and recursive queries never acquire the record arenas here.
/// The rest of a scalar query runs to completion on a single borrowed generation.
pub(super) fn fixed_player_condition(
    world: &mut crate::World,
    scene: ScenarioContext<'_>,
    condition: &super::condition::EeScenarioCondition,
) -> bool {
    struct FixedPlayers<'a>(ScenarioContext<'a>);
    impl super::host::Host for FixedPlayers<'_> {
        fn read(&mut self, op: ScenarioRead, world: &mut crate::World) -> i64 {
            match op {
                ScenarioRead::CaptureSeed => -1,
                ScenarioRead::Random(..) | ScenarioRead::PopulationLimit(_) => {
                    unreachable!("suspended player condition")
                }
                _ => self.0.records(|records| records.scalar(op).unwrap_or(0), world),
            }
        }
        #[cfg(test)]
        fn select_players(
            &mut self,
            kind: super::condition::PlayerSelector,
            single: bool,
            world: &mut crate::World,
        ) -> (i32, Vec<i32>) {
            self.0
                .records(|r| r.player_choice(kind), world)
                .resolve(single, |_, _| unreachable!("fixed player selector"))
        }
        #[cfg(not(test))]
        fn select_players(
            &mut self,
            kind: super::condition::PlayerSelector,
            single: bool,
            world: &crate::World,
        ) -> (i32, Vec<i32>) {
            self.0.player_choice(kind, world).resolve(single, |_, _| unreachable!("random selector needs a callback"))
        }
    }
    impl super::condition::ConditionHost for FixedPlayers<'_> {
        fn matches_technology(&mut self, players: &[i32], technology: i32, any: bool, world: &crate::World) -> bool {
            self.0.records(|r| r.matches_technology(players, technology, any), world)
        }
    }
    super::condition::evaluate_players(&mut FixedPlayers(scene), condition, world)
}

pub(super) fn read_from(scene: ScenarioContext<'_>, op: ScenarioRead, sim_world: &crate::World) -> Option<i64> {
    use super::area::AreaPoint;
    use ScenarioRead::*;
    let point = match op {
        AreaContainsUnit(index, unit) => Some((index as u32, AreaPoint::Unit(unit))),
        AreaContainsTile(index, x, y) => Some((index as u32, AreaPoint::Tile(x, y))),
        ClassTileSize(_) if scene.view.is_none() && scene.offline.is_none() => return Some(0),
        ObjectExists(_) | ObjectSelectedByCheck(_) if scene.view.is_none() && scene.offline.is_none() => return None,
        ClassCount
        | ClassExists(_)
        | ClassSelectable(_)
        | ClassCategory(_)
        | ClassEpoch(_)
        | ClassFamily(_)
        | ClassAiKind(_)
        | ClassType(_)
        | ClassTileSize(_)
        | CategoryInSet(..)
        | UnitSetCount
        | UnitSetHas(..)
        | ObjectExists(_)
        | ObjectSelectedByCheck(_)
        | Population(_)
        | BlockTakes(..)
        | MapTileDry(..)
        | AreaOffMap(_)
        | ObjectUnitCount(_)
        | ObjectUnitAt(..) => None,
        Random(..) | CaptureSeed | EvaluateObject(..) | PopulationLimit(_) => return None,
        _ if scene.offline.is_none() => return published_field(scene.view, op),
        _ => None,
    };
    let (value, record) = scene.records(
        |records| {
            let Some((index, point)) = point else { return (records.scalar(op), None) };
            let mut geography = records.geography();
            geography.continents = scene.inputs.continents;
            let query = geography.query(&records.current_lists(), index, point);
            let value = match op {
                AreaContainsUnit(..) => super::object_reads::area_result(query.as_ref().map(|v| v.1)),
                _ => i64::from(query.as_ref().expect("live area").1),
            };
            // Number the area against the retained lists before delivering capture.
            let record = query
                .filter(|_| scene.capturing())
                .and_then(|(id, _, result)| super::sm_capture::area(scene.capture_scope, &records.lists(), id, result));
            (Some(value), record)
        },
        sim_world,
    );
    scene.deliver_area(record);
    value
}

impl ScenarioRecords<'_> {
    fn scalar(&self, op: ScenarioRead) -> Option<i64> {
        use ScenarioRead::*;
        Some(match op {
            AreaOffMap(index) => {
                i64::from(self.current_lists().area(index as usize).is_some_and(|area| area.mFields.is_off_map()))
            }
            ObjectUnitCount(index) => {
                self.current_lists().object(index as usize).expect("live object").mUnits.items.len() as i64
            }
            ObjectUnitAt(index, i) => {
                i64::from(self.current_lists().object(index as usize).expect("live object").mUnits.items[i as usize])
            }
            #[cfg(not(test))]
            BlockTakes(class, x, y, span) => {
                i64::from(crate::units::uu_ffi::block_takes_at(self.world, 0, class, [x, y], [span; 2]))
            }
            Population(slot) => {
                let Some(player) = roster_player(self.world, self.view, slot) else {
                    return Some(0);
                };
                let query = crate::units::player_views::TotalPopulation { pending: false, garrisoned: false };
                #[cfg(not(test))]
                let count = crate::units::player_econ::game::population_in(self.world, player.handle(), query);
                #[cfg(test)]
                let count = crate::units::player::PlayerQuery::read(query, self.world, player.handle());
                i64::from(count)
            }
            MapTileDry(x, y) => i64::from(super::object_reads::dry_tile(
                self.geography().tile(x, y).map(crate::world::Tile::terrain_type),
            )),
            ObjectExists(index) => i64::from(self.lists().object(index as u32 as usize).is_some()),
            ObjectSelectedByCheck(index) => {
                self.lists().object(index as u32 as usize).map_or(0, |o| i64::from(o.mFields.mSelectedByCheck))
            }
            PlayerComputer(i) if self.offline.is_some() => {
                i64::from(roster_player(self.world, None, i).is_some_and(|p| p.player().is_computer()))
            }
            MapTileExists(x, y) if self.offline.is_some() => i64::from(self.geography().tile(x, y).is_some()),
            _ => {
                return self
                    .catalog()
                    .query(op)
                    .or_else(|| player_field(op, |i| roster_player(self.world, self.view, i)))
            }
        })
    }
}

/// Published slots can point at staged players. Offline slots refer to
/// installed players and resolve against the operation's existing borrow.
pub(super) enum RosterSlot {
    Published(u64),
    Installed(crate::ids::PlayerId),
}

impl RosterSlot {
    fn select(view: Option<WorldView<'_>>, offline: bool, index: usize) -> Option<Self> {
        if offline {
            crate::ids::PlayerId::from_index(index).map(Self::Installed)
        } else {
            Some(Self::Published(view?.player(index)?.handle()))
        }
    }

    pub(super) fn resolve(self, world: &crate::World) -> Option<u64> {
        match self {
            Self::Published(handle) => Some(handle),
            Self::Installed(slot) => world.player(slot).map(crate::world::Player::as_handle),
        }
    }
}

pub(super) fn roster_player<'a>(
    world: &'a crate::World,
    view: Option<WorldView<'a>>,
    slot: i32,
) -> Option<PlayerView<'a>> {
    let index = usize::try_from(slot).ok()?;
    match view {
        Some(view) => view.player(index),
        None => PlayerView::from_world(world, crate::ids::PlayerId::from_index(index)?),
    }
}
fn published_field(view: Option<WorldView<'_>>, op: ScenarioRead) -> Option<i64> {
    let Some(w) = view else {
        // These queries historically returned zero when no game world was registered.
        return match op {
            ScenarioRead::World => Some(0),
            _ => None,
        };
    };
    // the world's player slot a (none outside the array, as no original index reached)
    let slot = |a: i32| if a < 0 { None } else { w.player(a as usize) };
    let fl = |v: bool| Some(i64::from(v));
    match op {
        ScenarioRead::World => Some(w.handle() as i64),
        ScenarioRead::MapTileExists(a, b) => {
            fl(w.map().and_then(|m| m.tile(a as u32 as i64, b as u32 as i64)).is_some())
        }
        _ => player_field(op, slot),
    }
}
fn player_field<'a>(op: ScenarioRead, slot: impl Fn(i32) -> Option<PlayerView<'a>>) -> Option<i64> {
    let at = |b: i32, len: usize| (b >= 0 && (b as usize) < len).then_some(b as usize);

    let fl = |v: bool| Some(v as i64);
    match op {
        ScenarioRead::PlayerExists(a) => fl(slot(a).is_some()),
        ScenarioRead::Enemy(a, b) => Some(slot(a)?.enemy(at(b, 17)?) as i64),
        ScenarioRead::Resource(a, b) => Some(slot(a)?.player().saved.mResourceCaps[at(b, 7)?] as i64),
        ScenarioRead::Statistic(a, b) => {
            Some(slot(a).map_or(0, |p| p.player().stats_store.last(b as u32 as usize) as i64))
        }
        ScenarioRead::UnitCount(a) => Some(slot(a)?.player().rts.mUnitCount as i64),
        ScenarioRead::Variable(a, b) => Some(slot(a)?.player().saved.mScenarioVariables[at(b, 10)?] as i64),
        ScenarioRead::Tribute(a, b) => Some(slot(a)?.player().saved.mTributes[at(b, 10)?] as i64),
        ScenarioRead::MiningLimit(a) => Some(slot(a)?.player().fields.mMiningLimit as i64),
        ScenarioRead::PlayerId(a) => Some(slot(a)?.player().rts.mPlayerID as i64),
        ScenarioRead::PlayerComputer(a) => fl(slot(a).is_some_and(|p| p.has_computer_player())),
        ScenarioRead::ComputerDifficulty(a) => {
            Some(slot(a).and_then(|p| p.player().computer.as_deref()).map_or(-1, |cp| cp.fields.mDifficulty as i64))
        }
        _ => None,
    }
}

#[cfg(not(test))]
pub(super) struct RebuildCandidates {
    pub members: Vec<u32>,
    pub guaranteed_nonempty: bool,
}

impl ScenarioRecords<'_> {
    /// Test deterministic predicates without issuing commands, recording a
    /// footprint/hull lookup, or drawing from the session's random stream.
    /// Owner and observer choices use the complete list (single = false),
    /// so their order cannot affect membership. The actual Scan still runs
    /// every required draw, even for rejected state/attribute candidates.
    #[cfg(not(test))]
    fn filter_candidates(
        &self,
        fields: &super::fields::EeScenarioObjectFields,
        include_dead: bool,
        ids: &mut Vec<u32>,
        geography: &mut super::area::Geography<'_, '_>,
    ) {
        use super::condition::PlayerChoice;
        let observers = |kind: u32| {
            PlayerChoice::installed_slots(self.world, (kind as i32).into())
                .into_iter()
                .map(|slot| roster_player(self.world, None, slot).map_or(0, |p| p.handle()))
                .collect::<Vec<_>>()
        };
        let selected = (fields.mSelectedByCheck != 0).then(|| observers(fields.mSelectedByPlayer));
        let visible = (fields.mVisibleByCheck != 0).then(|| observers(fields.mVisibleByPlayer));
        let lists = self.current_lists();
        let mut index = 0;
        ids.retain(|&id| {
            let check = super::objeval::MemberCheck { index, include_dead };
            index += 1;
            if !self.member_candidate(fields, check, id).is_some_and(|c| c.passed) {
                return false;
            }
            let saved = self.saved(id);
            if selected
                .as_ref()
                .is_some_and(|players| players.iter().any(|&p| saved.selected_by(p) != (fields.mSelectedByCheck == 1)))
            {
                return false;
            }
            if visible.as_ref().is_some_and(|players| {
                players.iter().any(|&p| {
                    crate::combat::leaves::preview_visibility(self.world, saved.handle, p)
                        != (fields.mVisibleByCheck == 1)
                })
            }) {
                return false;
            }
            if fields.mInAreaCheck != 0 {
                let hit = geography.query(&lists, fields.mArea, super::area::AreaPoint::Unit(id as i32));
                if !hit.is_some_and(|(_, inside, _)| inside == (fields.mInAreaCheck == 1)) {
                    return false;
                }
            }
            fields.mNearCheck == 0 || lists.object(fields.mNearObject as usize).is_some()
        });
    }

    /// Validate every possible retained class. A proximity test can itself
    /// rebuild a selection, and a shuffle can retain any subset up to the
    /// limit. Do not run those operations twice or advance RNG on failure.
    /// For a truncated parent, all surviving IDs remain possible children.
    #[cfg(not(test))]
    pub(super) fn rebuild_candidates(
        &self,
        mut index: u32,
        geography: &mut super::area::Geography<'_, '_>,
        sim_world: &crate::World,
    ) -> Option<RebuildCandidates> {
        use super::condition::PlayerChoice;
        let lists = self.current_lists();
        let mut chain = Vec::new();
        let mut include_dead = false;
        let mut source = loop {
            let object = lists.object(index as usize)?;
            let fields = &object.mFields;
            if fields.mIsSelectOnMap || (!fields.mIsDynamic && !object.mUnits.items.is_empty()) {
                break Some(object.mUnits.items.clone());
            }
            include_dead |= super::objeval::includes_dead(fields);
            chain.push((fields, include_dead));
            if fields.mParent == 0 {
                break None;
            }
            index = fields.mParent;
        };
        let mut uncertain = false;
        let mut guaranteed_nonempty = false;
        let mut limit = usize::MAX;
        for (fields, include_dead) in chain.into_iter().rev() {
            let owners = PlayerChoice::installed_slots(self.world, (fields.mOwner as i32).into());
            let mut ids = match source {
                Some(parent) => matching_parent_units(self.world, None, fields, &parent, &owners, sim_world),
                None => matching_player_units(
                    self.world,
                    None,
                    Some(self.offline?.manager),
                    &owners,
                    &fields.into(),
                    sim_world,
                ),
            };
            self.filter_candidates(fields, include_dead, &mut ids, geography);
            if ids.len().min(limit) < fields.mMinCount as usize || fields.mMaxCount == 0 {
                ids.clear();
            }
            limit = limit.min(fields.mMaxCount as usize).min(ids.len());
            uncertain |= fields.mNearCheck != 0;
            guaranteed_nonempty = !uncertain && !ids.is_empty();
            uncertain |= ids.len() > limit;
            source = Some(ids);
        }
        Some(RebuildCandidates { members: source?, guaranteed_nonempty })
    }

    /// PickUnitType follows filters in the installed manager but tests
    /// parent presence and resolves map units against the retained view.
    pub(super) fn class_pick(
        &self,
        current: &super::store::ScenarioLists<'_>,
        mut index: u32,
        sim_world: &crate::World,
    ) -> super::object::ClassPick {
        use super::object::{ClassPick, EeScenarioObjectFilter};
        let published = self.lists();
        for _ in 0..=published.list(super::lists::ScenarioElementKind::Objects).len() {
            let fields = &current.object(index as usize).expect("live object").mFields;
            let filter = EeScenarioObjectFilter::from(fields);
            let Some(parent) = published.object(filter.parent as usize).filter(|_| filter.parent != 0) else {
                return ClassPick::filtered(&mut self.catalog(), filter, sim_world);
            };
            if parent.mFields.mIsSelectOnMap {
                return ClassPick::Fixed(self.first_unit_type(parent));
            }
            index = filter.parent;
        }
        // A cycle in malformed input cannot resolve to a class.
        ClassPick::Fixed(-1)
    }

    fn first_unit_type(&self, object: &super::elements::EESMObject) -> i32 {
        let Some(id) = super::read_compose::first_unit_id(Some(object)) else { return -1 };
        let handle = if self.offline.is_some() {
            self.saved(id).handle
        } else {
            crate::units::uu_cases::world_unit_in_view(self.world, self.view.expect("live world"), id)
        };
        if handle == 0 {
            return -1;
        }
        UnitView::from_world_handle(self.world, handle)
            .and_then(|unit| unit.class_in(self.world))
            .map_or(0, |class| class.unit_type() as i32)
    }
}

impl ScenarioRecords<'_> {
    fn retained_unit(&self, id: u32) -> Option<UnitView<'_>> {
        let handle = crate::units::uu_cases::world_unit_in_view(self.world, self.view?, id);
        UnitView::from_world_handle(self.world, handle)
    }

    /// Existence and hit points come from the installed bucket. The class
    /// and owner follow the retained publication in live sessions. Standalone
    /// copies use the same installed record as the hit-point check.
    pub(super) fn copy_source(&self, id: u32) -> Option<super::create::Source> {
        let saved = UnitView::from_world_handle(self.world, self.saved(id).handle)?;
        let retained = if self.offline.is_some() { Some(saved) } else { self.retained_unit(id) };
        Some(super::create::Source {
            player: retained.as_ref().and_then(|unit| unit.player_in(self.world)).map_or(0, |p| p.id() as i32),
            class: retained.and_then(|unit| unit.class_in(self.world)).map_or(0, |c| c.unit_type() as i32),
            alive: saved.hit_points() as i32 > 0,
        })
    }

    pub(super) fn copy_player(&self, slot: i32) -> bool {
        (self.offline.is_some() || self.view.is_some()) && roster_player(self.world, self.view, slot).is_some()
    }
}

/// A caller-scoped view of the scenario's published game records. Callbacks
/// may change the current manager, player slots and clock, so retain only the
/// stable world address and read individual fields at the point of use.
#[derive(Clone, Copy, Default)]
pub(crate) struct ScenarioContext<'w> {
    pub(super) inputs: super::round::OfflineInputs<'w>,
    pub(super) offline_speed: Option<f32>,
    /// The live physics driver supplies this at scenario admission. Legacy
    /// standalone saves reconstruct it from tick duration and speed.
    pub(super) physics: Option<super::entry::ScenarioPhysics>,
    #[cfg(not(test))]
    pub(super) offline_local: Option<crate::ids::PlayerId>,
    pub(super) offline: Option<super::trigger_members::OfflineTrigger>,
    // Only live triggers and pending effects access the unit arena.
    // Media, text and snapshot contexts can run without a live world.
    pub(super) owner: Option<&'w dyn crate::world::game_hooks::GameWorld>,
    pub(super) shared: Option<&'w crate::world::game_hooks::SharedWorld>,
    pub view: Option<WorldView<'w>>,
    pub recording: Option<&'w crate::app::capture::Recording>,
    pub(super) calamities: Option<&'w crate::tech::calamity_record::Calamities>,
    pub(super) capture_scope: super::sm_capture::CaptureScope,
}
impl<'w> From<WorldView<'w>> for ScenarioContext<'w> {
    fn from(view: WorldView<'w>) -> Self {
        Self { view: Some(view), ..Default::default() }
    }
}
impl<'w> ScenarioContext<'w> {
    pub(super) fn edit<R>(self, apply: impl FnOnce(ScenarioEdit<'_, '_>) -> R, sim_world: &mut crate::World) -> R {
        {
            let world = &mut *sim_world;
            apply(ScenarioEdit {
                continents: self.inputs.continents,
                offline: self.offline,
                ..ScenarioEdit::new(world, self.view)
            })
        }
    }

    #[cfg(not(test))]
    pub(super) fn live(
        view: WorldView<'w>,
        owner: &'w dyn crate::world::game_hooks::GameWorld,
        shared: &'w crate::world::game_hooks::SharedWorld,
    ) -> Self {
        Self {
            owner: Some(owner),
            shared: Some(shared),
            view: Some(view),
            recording: Some(&shared.recording),
            calamities: Some(&shared.environment.calamities),
            ..Default::default()
        }
    }
    /// Read from the retained publication, even when a nested operation
    /// changes the World's current publication. No record outlives this phase.
    pub(super) fn records<R>(self, read: impl FnOnce(ScenarioRecords<'_>) -> R, sim_world: &crate::World) -> R {
        read(ScenarioRecords { world: sim_world, view: self.view, offline: self.offline })
    }

    #[cfg(not(test))]
    pub(super) fn session(self) -> super::entry::ScenarioSession<'w> {
        super::entry::ScenarioSession { owner: self.owner(), shared: self.shared.expect("live scenario session") }
    }

    /// The game owns and locks its records. Standalone replays can also
    /// install a caller-owned header and run without a game callback.
    #[cfg(not(test))]
    pub(super) fn project_header(self, change: crate::world::game_hooks::ScenarioHeader) {
        use crate::world::game_hooks::Access;
        let view = self.view.expect("live scenario header");
        match self.owner().access(std::panic::Location::caller()) {
            Access::Connected { store, sink } => {
                assert!(view.observes_clock(&store.shared().clock), "foreign scenario header");
                sink.scenario_header(change);
            }
            Access::Standalone(store) => {
                assert!(view.observes_clock(&store.shared().clock), "foreign scenario header");
                assert!(store.borrowed_on_current_thread(), "standalone scenario outside its store");
                view.project_standalone_header(change);
            }
            _ => panic!("scenario header requires a game or standalone session"),
        }
    }

    pub(super) fn owner(self) -> &'w dyn crate::world::game_hooks::GameWorld {
        self.owner.expect("live scenario effect requires its session owner")
    }

    pub(super) fn edit_unit<E: UnitMutation>(
        self,
        source: impl Into<ScenarioUnit>,
        edit: E,
        sim_world: &mut crate::World,
    ) -> E::Output {
        self.edit(|mut phase| phase.unit(source.into(), edit), sim_world)
    }

    pub(super) fn for_object(self) -> Self {
        Self { capture_scope: super::sm_capture::CaptureScope::Object, ..self }
    }

    pub(super) fn deliver_area(self, record: Option<crate::app::capture_record::Record>) {
        if let (Some(sink), Some(record)) = (self.recording, record) {
            sink.commit(record.tag, &record.data);
        }
    }

    pub fn capturing(self) -> bool {
        self.recording.is_some_and(crate::app::capture::Recording::active)
    }

    pub fn seed(self) -> u32 {
        self.shared.map_or(0, |session| session.random.seed())
    }
    pub fn draw_in(self, low: i32, high: i32, world: &mut crate::World) -> i32 {
        let (draw, notice) = self.shared.expect("scenario execution requires its session").random.begin_draw();
        notice.deliver_in(world);
        ee_base::random::RandomStream::integer_from_draw(draw, low, high)
    }
    pub fn draw(self, low: i32, high: i32) -> i32 {
        self.shared.expect("scenario execution requires its session").random.generate_int(low, high)
    }

    /// The table scan is complete and its borrow released before an observer can run.
    pub(super) fn choose_class(self, pick: super::object::ClassPick) -> i32 {
        use super::object::ClassPick;
        match pick {
            ClassPick::Fixed(class) => class,
            ClassPick::Draw(classes) => classes[self.draw(0, classes.len() as i32 - 1) as usize],
        }
    }

    pub fn manager(self) -> Option<crate::ids::ScenarioManagerId> {
        self.offline.map(|o| o.manager).or_else(|| published_manager(self.view))
    }
    pub fn cinematic(self) -> bool {
        self.offline.map_or_else(|| self.view.is_some_and(|view| view.in_cinematic()), |input| input.cinematic)
    }
    /// Read every eligible controller before releasing the roster for
    /// shuffling. Published games use the player links, standalone sessions
    /// use the controller kind installed on each simulation player.
    pub(super) fn player_choice(
        self,
        kind: super::condition::PlayerSelector,
        sim_world: &crate::World,
    ) -> super::condition::PlayerChoice {
        if self.offline.is_some() {
            return self.records(|r| r.player_choice(kind), sim_world);
        }
        published_choice(self.view, kind)
    }
    pub(super) fn player_choice_in(
        self,
        world: &crate::World,
        kind: super::condition::PlayerSelector,
    ) -> super::condition::PlayerChoice {
        ScenarioRecords { world, view: self.view, offline: self.offline }.player_choice(kind)
    }
    pub fn players(self, sim_world: &crate::World) -> usize {
        if self.offline.is_some() {
            return self.records(|r| installed_player_count(r.world), sim_world);
        }
        self.view.map_or(0, |view| view.num_players() as usize)
    }
    pub(super) fn roster_slot(self, index: usize) -> Option<RosterSlot> {
        RosterSlot::select(self.view, self.offline.is_some(), index)
    }
    pub fn time_of_day(self) -> f32 {
        self.offline
            .map_or_else(|| self.view.map_or(0., |view| view.fields().get().mTimeOfDay), |input| input.time_of_day)
    }
}

#[cfg(test)]
pub(crate) fn in_cinematic() -> bool {
    read_world(|world| WorldView::from_world(world).is_some_and(|view| view.in_cinematic()))
}

fn installed_player_count(world: &crate::World) -> usize {
    world.players().last().map_or(0, |(id, _)| usize::from(id.raw()) + 1)
}

fn capture_clock(
    world: &crate::World,
    scene: ScenarioContext<'_>,
    weather: bool,
) -> crate::scenario::sm_capture::CaptureClock {
    use crate::scenario::sm_capture::CaptureClock;
    if let (Some(input), Some(shared)) = (scene.offline, scene.shared) {
        // A serializer can replace the session. Only the matching World
        // owns this scene's clock, otherwise follow its retained publication.
        let (speed, running) = if std::ptr::eq(shared, world.shared.as_ref()) {
            (world.standalone_speed(), world.saved_physics().mTimeOfDayRuns)
        } else {
            shared.clock.standalone_daylight()
        };
        return CaptureClock {
            time: input.time_of_day,
            speed: scene.offline_speed.or(speed).unwrap_or_default(),
            running,
            cinematic: input.cinematic,
            weather,
        };
    }
    let Some(w) = scene.view else { return CaptureClock::default() };
    let fields = w.fields().get();
    CaptureClock {
        time: fields.mTimeOfDay,
        speed: w.game_speed(),
        running: if w.observes_clock(&world.shared.clock) {
            world.clock_is_live() && world.saved_physics().mTimeOfDayRuns
        } else {
            w.physics().is_some_and(|r| r.mTimeOfDayRuns)
        },
        cinematic: w.in_cinematic(),
        weather,
    }
}

#[derive(Default)]
pub(super) struct CapturePlayer {
    pub result: u32,
    pub sees_all: bool,
    pub observer: bool,
    pub enemies: Vec<i32>,
    pub patrols: u32,
    pub available: u32,
    pub maximum: u32,
    pub favorites: Option<[u32; 3]>,
    pub difficulty: i32,
    pub resources: [i32; 7],
    pub share: i32,
    pub variables: [u32; 10],
    pub tributes: [u32; 10],
    pub mining: i32,
}
pub(super) fn capture_player(world: &crate::World, player: u64, players: usize) -> CapturePlayer {
    let Some(p) = world.player_by_handle(player).map(PlayerView::from_player) else {
        return CapturePlayer { difficulty: -1, enemies: vec![0; players], ..Default::default() };
    };
    let d = p.player();
    let cp = p.computer_player_handle();
    let (favorites, difficulty) = if cp == 0 {
        (None, -1)
    } else {
        world.player_by_handle(cp).and_then(|c| c.computer.as_deref()).map_or((Some([0; 3]), 0), |c| {
            let f = &c.fields;
            (
                Some([f.mFavoriteLandType as u32, f.mFavoriteSeaType as u32, f.mFavoriteAirType as u32]),
                f.mDifficulty as i32,
            )
        })
    };
    CapturePlayer {
        result: d.saved.mGameResult as u32,
        sees_all: p.sees_all(),
        observer: p.observer(),
        enemies: (0..players).map(|i| p.enemy(i) as i32).collect(),
        patrols: p.list(crate::units::player_lists::PlayerList::Patrols).len() as u32,
        available: d.civilization.mAvailablePoints as u32,
        maximum: d.civilization.mMaxPoints as u32,
        favorites,
        difficulty,
        resources: d.saved.mResourceCaps,
        share: d.fields.mShareBonus as i32,
        variables: d.saved.mScenarioVariables,
        tributes: d.saved.mTributes,
        mining: d.fields.mMiningLimit as i32,
    }
}

pub(super) fn capture_placed_after(world: &crate::World, previous: Option<u64>) -> std::ops::ControlFlow<u32, u64> {
    let units = world.units();
    let next = match previous {
        None => units.first_placed().map_or(0, |unit| unit.as_handle()),
        Some(handle) => units.get_by_handle(handle).and_then(|unit| unit.tile_node).map_or(0, |node| node.next as u64),
    };
    if next == 0 {
        std::ops::ControlFlow::Break(crate::ai::checksum(world))
    } else {
        std::ops::ControlFlow::Continue(next)
    }
}

pub(super) struct CaptureComplex {
    pub location: [[f32; 4]; 4],
    pub command: u32,
    pub goal_kind: i32,
    pub queues: Vec<Vec<i32>>,
    pub flags: u32,
    pub behavior: u64,
    pub container: i32,
    pub flight: u32,
    pub ammunition: u32,
    pub cargo: u32,
    pub garrison: u32,
    pub scale: f32,
    pub reload: i32,
    pub power: i32,
    pub rotting: i32,
    pub built: bool,
    pub paused: bool,
    pub variables: Vec<i32>,
}

#[derive(Default)]
pub(super) struct CaptureUnit {
    pub name: Vec<u8>,
    pub player: i32,
    pub hp: i32,
    pub x: i32,
    pub y: i32,
    pub amount: i32,
    pub resource: i32,
    pub tile: bool,
    pub complex: Option<CaptureComplex>,
}

/// The checksum runs first. Resolve the upgrade, goal queues and transform
/// from the same unit generation before invoking any further host code.
pub(super) fn capture_unit(w: &crate::World, unit: u64) -> CaptureUnit {
    let Some(u) = UnitView::from_world_handle(w, unit) else {
        return CaptureUnit { player: -1, ..Default::default() };
    };
    let complex = u.unit_fields().mComplexUnit.and_then(|id| {
        let c = UnitView::from_world_id(w, id).filter(UnitView::is_complex)?;
        let data = w.units().get(id)?;
        let f = c.complex_fields();
        let flags = [f.mIsDisabled, f.mIsCommandable, f.mIsDeletable, f.mIsLocked, f.mIsDetachedFromAI]
            .into_iter()
            .enumerate()
            .fold(0, |bits, (i, value)| bits | ((value as u32) << i));
        Some(CaptureComplex {
            location: data.physical_model.location.m,
            command: c.command_type() as u32,
            goal_kind: capture_goal_kind(w, c.goal_handle()),
            queues: (0..data.goal_queues().len())
                .map(|index| {
                    data.owned_goal_queue(index).map_or_else(Vec::new, |queue| {
                        queue.goals.iter().map(|&goal| capture_goal_kind(w, goal)).collect()
                    })
                })
                .collect(),
            flags,
            behavior: crate::world::unit_fields::behavior_handle(w, c.behavior_id()),
            container: c
                .container_id()
                .and_then(|id| UnitView::from_world_id(w, id))
                .map_or(-1, |unit| unit.id() as i32),
            flight: f.mFlightTime as u32,
            ammunition: f.mAmmunition as u32,
            cargo: c.cargo_len() as u32,
            garrison: f.mGarrisonCount as u32,
            scale: data.physical_model.scale,
            reload: f.mReloadTimer as i32,
            power: f.mPower as i32,
            rotting: f.mRottingAwayTime as i32,
            built: f.mIsBuilt,
            paused: f.mIsAnimationPaused,
            variables: f.mUnitVariables.clone(),
        })
    });
    let (x, y) = u.tile_xy();
    let stats = crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats);
    CaptureUnit {
        name: w.upgrade(stats).map(|upgrade| upgrade.name().bytes_vec()).unwrap_or_default(),
        player: u.player_in(w).map_or(-1, |p| p.id() as i32),
        hp: u.hit_points() as i32,
        x: x as i32,
        y: y as i32,
        amount: u.resource_amount() as i32,
        resource: u.resource_type() as i32,
        tile: u.has_tile_node(),
        complex,
    }
}

fn capture_goal_kind(world: &crate::World, goal: u64) -> i32 {
    if goal == 0 {
        -1
    } else {
        crate::units::goal_obj::goal_kind_at_in(world, goal as usize) as i32
    }
}

#[cfg(test)]
#[path = "world_views_tests.rs"]
mod tests;

#[test]
fn scenario_draws_only_advance_the_selected_session() {
    let a = crate::World::new();
    let b = crate::World::new();
    let expected = ee_base::random::RandomStream::default();
    let ctx = ScenarioContext {
        owner: None,
        view: None,
        shared: Some(&a.shared),
        recording: Some(&a.shared.recording),
        ..Default::default()
    };
    let before = b.shared.random.seed();
    assert_eq!(ctx.draw(-2, 8), expected.generate_int(-2, 8));
    assert_eq!(a.shared.random.seed(), expected.seed());
    assert_eq!(ctx.seed(), expected.seed());
    assert_eq!(ScenarioContext::default().seed(), 0);
    assert_ne!(a.shared.random.seed(), before);
    assert_eq!(b.shared.random.seed(), before);
}

#[cfg(test)]
pub(super) struct TestOwner(std::sync::Mutex<crate::world::game_hooks::WorldAccess>);

#[cfg(test)]
impl TestOwner {
    pub(super) fn new() -> Self {
        Self(std::sync::Mutex::new(crate::world::game_hooks::WorldAccess::new(crate::World::new())))
    }

    pub(super) fn inspect<R>(&self, f: impl FnOnce(&crate::World) -> R) -> R {
        self.0.try_lock().expect("non-reentrant scenario World read").inspect(f)
    }

    pub(super) fn update<R>(&self, f: impl FnOnce(&mut crate::World) -> R) -> R {
        self.0.try_lock().expect("non-reentrant scenario World write").update(f)
    }

    pub(super) fn scene(&self) -> ScenarioContext<'_> {
        ScenarioContext { owner: Some(self), ..Default::default() }
    }
}

#[cfg(test)]
impl crate::world::game_hooks::GameWorld for TestOwner {
    fn read(&self, caller: &'static std::panic::Location<'static>, inspect: &mut dyn FnMut(&crate::World)) {
        self.0.try_lock().expect("non-reentrant scenario World read").read(caller, inspect);
    }
    fn write(&self, caller: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
        self.0.try_lock().expect("non-reentrant scenario World write").write(caller, edit);
    }
}

#[cfg(test)]
pub(super) fn fixture_scene(view: Option<WorldView<'_>>) -> ScenarioContext<'_> {
    use std::panic::Location;
    struct Arena;
    impl crate::world::game_hooks::GameWorld for Arena {
        fn read(&self, _: &'static Location<'static>, inspect: &mut dyn FnMut(&crate::World)) {
            read_world(inspect);
        }
        fn write(&self, _: &'static Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
            write_world(edit);
        }
    }
    ScenarioContext { view, owner: Some(&Arena), ..Default::default() }
}
