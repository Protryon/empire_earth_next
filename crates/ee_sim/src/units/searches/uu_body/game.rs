use super::*;
pub(crate) use crate::units::eu_more::Game;
use crate::units::{
    eu_more::{OwnedGame, UnitRecords},
    step::UnitStep,
};
use crate::world::game_hooks::GameWorld;

/// Place an order's foundation and submit any automatic replant before
/// the caller resolves its network ID and assigns nearby farmers.
pub(in crate::units) fn place(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    unit_type: ClassId,
    [x, y]: [i32; 2],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    make_building(
        &mut Game::for_owner(owner),
        player,
        unit_type,
        x.into(),
        y.into(),
        |_, player, class, sim_world| crate::units::host_fwd::pay_class(owner, player, class, sim_world),
        |_, player, paid_site, sim_world| {
            let cursor = crate::units::player_units::PendingCursor::construction(paid_site);
            crate::units::player_roster::pending_units(owner, player, cursor, sim_world);
            crate::units::placement::flush_in(owner, sim_world);
        },
        sim_world,
    )
}

/// The grant has to finish before the class copy, including for passengers.
pub fn convert(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    player_index: PlayerId,
    conversion: bool,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    convert_unit(&mut Game::for_owner(owner), unit, player_index, conversion, sim_world)
}

pub(crate) fn priest_destination(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    out: &mut [f32; 3],
    sim_world: &crate::World,
) {
    helicopter_priest_destination(&mut Game::for_owner(owner), unit, out, sim_world);
}

pub fn update_tile(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    matrix: &[[f32; 4]; 4],
    sim_world: &mut crate::World,
) -> [i32; 2] {
    use crate::units::step::UnitStep;
    // A snap onto the current tile needs no movement callback. Otherwise
    // resume after the move with fresh class and waypoint links. Keep the
    // utility note alive through all callbacks and drop it outside the borrow.
    let mut pending = None;
    loop {
        let next = owner.update_in(sim_world, |world| {
            let mut step = UnitStep::for_tick(world, unit);
            let (update, movement) = match pending.take() {
                Some(update) => (update, TileMove::Snapped),
                None => TileUpdate::prepare(&mut step, matrix),
            };
            if matches!(movement, TileMove::Snapped) {
                if let Some((class, point)) = TileUpdate::flight_waypoint(step.world, unit) {
                    let height = crate::units::ucn_noted::height_at_in(step.world, class, unit, point);
                    crate::units::eu_more::record::UnitEdit::Height(height).apply_in(step.world, unit);
                }
                let tile = update.tile;
                update.capture_result(step.world, unit);
                return Err(tile);
            }
            Ok((update, movement))
        });
        let (update, movement) = match next {
            Ok(next) => next,
            Err(tile) => return tile,
        };
        match movement {
            TileMove::Transform => {
                let final_pose = crate::units::u12a_small::place_transform(
                    &mut crate::units::cu_body::game::Game::for_owner(owner),
                    unit,
                    matrix,
                    true,
                    sim_world,
                );
                let tile = update.tile;
                update.record_pose(&final_pose, sim_world);
                return tile;
            }
            TileMove::Snap(origin) => {
                let [x, y] = update.tile;
                let to = crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(x, y)
                    .map(|xy| xy.map(i64::from).into());
                crate::units::eu_body::game::finish_move(owner, unit, origin, to, sim_world);
                pending = Some(update);
            }
            TileMove::Snapped => unreachable!("a snapped move has returned"),
        }
    }
}

impl ConstructionHost for OwnedGame<'_> {
    fn create(&mut self, request: Creation, sim_world: &mut crate::World) -> Option<UnitHandle> {
        crate::units::uck_dispatch::game::create_unit(
            self.owner,
            request.class,
            None,
            request.tile,
            request.player,
            request.foundation,
            sim_world,
        )
    }

    fn begin_conversion(
        &mut self,
        unit: Option<UnitHandle>,
        player_index: PlayerId,
        conversion: bool,
        sim_world: &mut crate::World,
    ) -> Conversion {
        let (plan, shuffle) = self.read_site(
            |world| {
                let plan = ConversionPlan::read(world, unit, player_index);
                let shuffle = plan.needs_draw().then(|| world.gameplay_shuffle());
                (plan, shuffle)
            },
            sim_world,
        );
        plan.begin(player_index, conversion, sim_world, |upgrades, sim_world| {
            shuffle.is_none_or(|order| order.apply(self.owner, upgrades, sim_world))
        })
    }
    fn grant_adaptation(&mut self, grant: AdaptationGrant, kind: Acquisition, sim_world: &mut crate::World) {
        let mut resumed = None;
        while let Some((acquired, ready)) =
            self.edit_site(|world| grant.advance(world, kind, resumed.take()), sim_world)
        {
            // Even a missing level counts as purchased once charged.
            let purchased = ready.is_some();
            if let Some(ready) = ready {
                ready.apply_effects(self.owner, sim_world);
            }
            // (one of a mod's gives a trait)
            if let Some(player) = grant.player.filter(|_| purchased) {
                if !sim_world.data().civilizations.categories.is_empty() {
                    crate::tech::traits::apply(self.owner, player, true, sim_world);
                }
            }
            resumed = Some((acquired, purchased));
        }
    }

    fn copy_from(&mut self, unit: Option<UnitHandle>, source: Option<UnitHandle>, sim_world: &mut crate::World) {
        let owner = self.owner;
        crate::units::unit_calls::game::copy_from(
            owner,
            unit,
            source,
            |other, owners, sim_world| {
                let conversion = owners.conversion;
                // Only the command scope is shared with nested conversions.
                let mut child = Game::for_owner(owner);
                move_passengers(
                    &mut child,
                    owners.player,
                    other,
                    |h, mut cargo, player, sim_world| {
                        if conversion {
                            let id = h.read_site(|r| r.player_id(player), sim_world);
                            cargo = convert_unit(h, cargo, id, true, sim_world);
                        }
                        board(owner, unit, cargo, conversion, sim_world);
                    },
                    sim_world,
                );
            },
            sim_world,
        );
    }

    fn rebuild(&mut self, complex: Option<UnitHandle>, sim_world: &mut crate::World) {
        use crate::units::cu_body::game::{clear_built, complete_building};
        clear_built(self.owner, complex, sim_world);
        complete_building(self.owner, complex, false, sim_world);
    }

    fn replace_children(&mut self, unit: Option<UnitHandle>, new: Option<UnitHandle>, sim_world: &mut crate::World) {
        use crate::units::kinds::{class_kinds_of, ClassKinds};
        let class = self.read_site(|r| r.unit_class(unit), sim_world);
        if class.category.is_some_and(|c| class_kinds_of(c).is(ClassKinds::GATE)) {
            let gate = crate::units::unit_queries::UnitQueries { unit, class: class.handle };
            crate::units::ucb_gate::game::on_replaced(
                self.owner,
                gate,
                new,
                |request, sim_world| replace(self, request, false, sim_world),
                sim_world,
            );
        }
    }
}

fn board(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    cargo: Option<UnitHandle>,
    conversion: bool,
    sim_world: &mut crate::World,
) {
    crate::units::cu_cargo::load_cargo(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        unit,
        cargo,
        false,
        conversion,
        sim_world,
    );
}

impl UbHost for OwnedGame<'_> {
    type Site = crate::World;
    fn edit_site<R>(&mut self, edit: impl FnOnce(&mut Self::Site) -> R, sim_world: &mut crate::World) -> R {
        self.records(edit, sim_world)
    }
    fn read_site<R>(&self, read: impl FnOnce(&Self::Site) -> R, sim_world: &crate::World) -> R {
        crate::units::uu_cases::read_records_in(self.owner, |view| read(view.0), sim_world)
    }

    fn utility_result(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> UtilityResult {
        self.read_site(
            |w| {
                let record = crate::units::rec::unit_in(w, unit);
                UtilityResult {
                    id: record.map_or(-2, |u| i64::from(u.rts.unit_id)),
                    kind: record
                        .and_then(|u| w.class(u.unit.unit_class?))
                        .map_or(-2, |c| i64::from(c.fields.unit_type.raw())),
                    hp: record.map_or(0, |u| u.unit.hit_points),
                }
            },
            sim_world,
        )
    }

    fn refresh_health(&mut self, refresh: crate::world::ui_posts::IconRefresh, sim_world: &mut crate::World) {
        refresh.deliver(sim_world);
    }
    fn deselect(&mut self, source: Placement, sim_world: &mut crate::World) {
        let Some(player) = source.player else { return };
        crate::units::selection::deselect_unit(
            &mut crate::units::group_host::GameGroups::for_owner(self.owner),
            player,
            source.complex,
            sim_world,
        );
    }

    fn update_group(
        &mut self,
        group: crate::ids::GroupId,
        unit: Option<UnitHandle>,
        replacement: Option<Option<UnitHandle>>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::{group_host::GameGroups, group_obj};
        let mut groups = GameGroups::for_owner(self.owner);
        let Some(unit) = replacement.unwrap_or(unit) else { return };
        match replacement {
            Some(_) => group_obj::add(&mut groups, group, unit, sim_world),
            None => group_obj::remove_unit(&mut groups, group, unit, sim_world),
        }
    }

    fn swap_queues(
        &mut self,
        unit: Option<UnitHandle>,
        new: Option<UnitHandle>,
        building: Option<Option<UnitClassHandle>>,
        sim_world: &mut crate::World,
    ) -> (Option<UnitHandle>, bool) {
        use crate::units::cu_body;
        use std::ops::ControlFlow::{Break, Continue};
        let mut building = building;
        loop {
            let pending = self.records(
                |world| {
                    if let Some(class) = building.take() {
                        let state = UnitStep::for_tick(world, new).conversion_state(unit, class);
                        if state.is_some() || world.has_outputs() {
                            return Continue(state);
                        }
                    }
                    let old = Placement::read(world, unit).complex;
                    let first_part = Placement::read(world, old).previous.is_none();
                    let pair = crate::world::outputs::UnitSwap {
                        old: world.units().id_of_handle(old).expect("original unit"),
                        new: world.units().id_of_handle(new).expect("replacement unit"),
                    };
                    assert!(world.queue_unit_swap(pair));
                    Break((old, first_part))
                },
                sim_world,
            );
            let state = match pending {
                Break(result) => return result,
                Continue(Some(state)) => state,
                Continue(None) => continue,
            };
            let mut host = cu_body::game::Game::for_owner(self.owner);
            match state {
                WallState::Animation(index) => {
                    cu_body::set_animation(&mut host, new, i64::from(index), -1, false, sim_world)
                }
                WallState::GateCommand(action) => cu_body::start_action(&mut host, new, action, sim_world),
            }
        }
    }

    fn reset_production(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        use crate::units::{cu_body, cu_small, cu_world, tech_cases::ResearchChange};
        let mut host = cu_body::game::Game::for_owner(self.owner);
        cu_small::clear_all_goal_queues(&mut host, unit, sim_world);
        cu_world::clear_production(&mut host, unit, sim_world);
        unit.is_some_and(|unit| ResearchChange::finish_production(self.owner, unit, sim_world))
    }

    fn drop_unsuited_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::goals::drop_unsuited_goals(unit, 0, &mut crate::units::goals::ScopedGoals(self.owner), sim_world);
    }
    fn remove(&mut self, unit: Option<UnitHandle>, reason: Removal, sim_world: &mut crate::World) {
        crate::units::unit_calls::game::kill_for(
            self.owner,
            unit,
            false,
            reason == Removal::Replaced,
            reason == Removal::Converted,
            sim_world,
        );
    }

    fn energy_wall(&mut self, unit: Option<UnitHandle>, gate: bool, sim_world: &mut crate::World) {
        crate::units::uu_cases::UnitGraphic::EnergyWall { gate }.create(self.owner, unit, sim_world);
    }

    fn add_unseen(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        use crate::units::dm_body;
        if let Some(unit) = unit {
            dm_body::add_for_unseen_unit(&mut dm_body::game::Game::for_owner(self.owner), unit, sim_world);
        }
    }

    fn start_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World) {
        crate::units::uai_fwd_view::start_action(self.owner, unit, action, sim_world);
    }
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        crate::units::uck_kinds::game::action_for_owner(self.owner, class, unit, sim_world)
    }
    fn restart_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.start_action(unit, action, sim_world);
        // Starting the action may change the unit's class. Resolve the
        // class and its notification dispatch from one fresh snapshot.
        crate::units::uck_kinds::game::current_action(self.owner, unit, false, sim_world);
    }
    fn assign_farm(
        &mut self,
        worker: Option<UnitHandle>,
        farm: Option<UnitHandle>,
        repair_owner: Option<Option<PlayerHandle>>,
        queued: bool,
        sim_world: &mut crate::World,
    ) {
        use crate::units::{goal_calls, goals};
        let goal = if let Some(player) = repair_owner {
            goal_calls::build_in(self.owner, false, player, farm, sim_world)
        } else {
            goal_calls::gather_in(self.owner, false, farm, None, sim_world)
        };
        let entry = goals::QueueEntry { index: 0, goal: Some(goal) };
        if queued {
            let source = crate::units::unit_queries::UnitQueries { unit: worker, class: None };
            goals::queue_and_refresh(self.owner, source, entry, sim_world);
        } else {
            goals::unit_set_goal_in(self.owner, worker, entry, false, sim_world);
        }
    }
    fn replace_goal_target(
        &mut self,
        goal: Option<GoalId>,
        [old, new]: [Option<UnitHandle>; 2],
        sim_world: &mut crate::World,
    ) {
        crate::units::goal_calls::goal_call3_in(
            self.owner,
            crate::units::rust_goal::GoalAction::ReplaceUnit,
            goal,
            crate::units::rust_goal::GoalArgs::Replace { old, new, owner: None },
            [0, 0, 0],
            sim_world,
        );
    }
    fn reset_path(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        use crate::units::cu_world::PendingLink;
        let mut resume = None;
        while let Some((link, last)) =
            self.records(|world| PendingLink::reset_attack_path(world, unit, resume.take()), sim_world)
        {
            last.finish(self.owner, sim_world);
            resume = Some(link);
        }
    }
    fn ignore_target(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_small::ignore_target(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            unit,
            target,
            sim_world,
        );
    }
    type Nearby =
        (crate::units::uu_search::game::ScreenedSearch, crate::units::uu_search::TargetScreen, Option<GoalId>);

    fn prepare_nearby(
        world: &Self::Site,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        site: TargetSite,
    ) -> Self::Nearby {
        use crate::units::uu_search::{game::ScreenedSearch, TargetScreen};
        let (target, [x, y], radius, goal) = site.search(world, unit, target);
        let search = ScreenedSearch::around(world, (x, y), i32::from(radius));
        (search, TargetScreen::NearOld { target, range: 25.0 }, goal)
    }
    fn search_near_old(
        &mut self,
        unit: Option<UnitHandle>,
        (search, screen, goal): Self::Nearby,
        sim_world: &mut crate::World,
    ) {
        search.run(self.owner, screen, goal, unit, true, sim_world);
    }
    fn ignores_part(
        &mut self,
        unit: Option<UnitHandle>,
        part: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        use crate::units::{cu_body, cu_small};
        cu_small::is_target_ignored(&mut cu_body::game::Game::for_owner(self.owner), unit, part, false, sim_world)
    }
    fn production_classes(
        &self,
        player: Option<PlayerHandle>,
        class: Option<UnitClassHandle>,
        sim_world: &crate::World,
    ) -> Option<(TechnologyId, Vec<ClassId>)> {
        use crate::units::player::PlayerQuery;
        self.read_site(|w| Producers(class).query_in(w, player), sim_world)
    }

    fn append_units(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        units: &mut Vec<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_ffi::units_of_player(
            self.owner,
            unit_type,
            crate::units::uu_ffi::PlayerSource::Handle(player),
            units,
            sim_world,
        ) > 0
    }

    fn replace_research(
        &mut self,
        unit: Option<UnitHandle>,
        old: TechnologyId,
        new: Option<TechnologyId>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::rec::UnitKey;
        if let Some(complex) = self.read_site(
            |w| UnitKey::ComplexOf(unit).resolve(w).and_then(|(_, u)| (u.unit.hit_points > 0).then(|| u.key())),
            sim_world,
        ) {
            crate::units::cu_cargo::replace_research(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                complex,
                old,
                new,
                sim_world,
            );
        }
    }

    fn unload_last(
        &mut self,
        container: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Option<UnitHandle>> {
        let count = self
            .read_site(|w| crate::units::rec::unit_in(w, container).map(|u| u.complex.cargo.len() as u32), sim_world)?;
        unload_last(self.owner, container, count, sim_world)
    }

    fn damage_pair(&self, transfer: DamageTransfer, sim_world: &crate::World) -> Option<DamageEffect> {
        let (source, target, effects) = self.read_site(
            |world| {
                let class = |key| {
                    world
                        .units()
                        .get_by_handle(key)
                        .and_then(|u| u.unit.unit_class)
                        .and_then(|id| world.class(id))
                        .map(ClassSummary::read)
                        .unwrap_or_default()
                };
                let (source, target) = transfer.sources(class, |key| Health::read(world, key).built)?;
                Some((source, target, world.shared.graphic_effects.clone()))
            },
            sim_world,
        )?;
        let threshold = effects.active_fields(source).map_or(0., |f| f.param2);
        Some(DamageEffect { graphic: target, threshold })
    }
    fn create_damage_effect(
        &mut self,
        unit: Option<UnitHandle>,
        effect: GraphicEffectId,
        sim_world: &mut crate::World,
    ) {
        crate::units::host_fwd::emit_unit_effect(self.owner, unit, Some(effect), false, sim_world);
    }
}

#[derive(Clone, Copy)]
pub(in crate::units) enum Search {
    Near([i32; 2], f32),
    Nearby,
    Explore,
}

impl Search {
    pub(in crate::units) fn prepare(
        self,
        step: crate::units::step::UnitStep<'_>,
    ) -> Option<crate::units::uu_search::game::PreparedSearch> {
        let world = step.world;
        let (tile, scale) = match self {
            Self::Explore if world.units().len() <= 1 => return None,
            Self::Explore | Self::Nearby => (None, 1.),
            Self::Near(tile, scale) => (Some(tile), scale),
        };
        let key = step.key?;
        let u = world.units().get(key)?;
        let class = u.unit.unit_class.and_then(|id| world.class(id));
        let profile = TargetProfile::read(world, u, class);
        let plan = profile.search_in(world, tile, scale)?;
        let u = world.units().get(key)?;
        let class = u.unit.unit_class.and_then(|id| world.class(id));
        Some(crate::units::uu_search::game::PreparedSearch::read(world, u, class, plan))
    }
}

/// Resolve the launch point, continent and destination in gameplay order. The
/// location goal may re-enter the simulation before we sample flight parameters.
pub(crate) fn can_ballistic_hit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    use crate::units::{uu_fill, uu_line};
    let mut line = uu_line::game::Game::for_owner(owner);
    let (_, tag) = uu_fill::approach_attach_point(&mut line, unit, sim_world);
    ballistic_from(&mut line, unit, target, tag, sim_world)
}

pub(crate) fn ballistic_from(
    line: &mut crate::units::eu_more::OwnedGame<'_>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    tag: [f32; 3],
    sim_world: &mut crate::World,
) -> bool {
    use crate::units::{cu_body, cu_world, rec, uu_fill, uu_line};
    let owner = line.owner;
    if cu_world::is_on_other_continent_than(&mut cu_body::game::Game::for_owner(owner), unit, target, sim_world) {
        return false;
    }
    use uu_line::LfHost;
    let (_, drop, (arc, capture)) = crate::combat::cg_context::with_stored_query_for(owner, unit, None, |h| {
        crate::combat::leaves::DropPlan::aim(
            h,
            unit,
            target,
            |world| {
                let stats = rec::unit_in(world, unit).and_then(|u| u.unit.stats);
                (uu_fill::ArcParameters::read(world, unit, stats), line.active_capture(world))
            },
            sim_world,
        )
    });
    // The live pitch recorder writes bytes only. No gameplay callback
    // intervenes between sampling the arc and using its wall flags.
    uu_fill::resolve_ballistic(line, arc.input(tag, drop), capture).0
        && (arc.clears_walls || !uu_line::line_blocked_for(owner, unit, target, sim_world))
}

pub(crate) fn can_priest_convert(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    use crate::units::{rec, ucp_people};
    target.is_some()
        && rec::with_unit_and_class_in(
            owner,
            unit,
            |_, _, class| class.is_some_and(|c| c.fields.is_priest()),
            sim_world,
        )
        .unwrap_or(false)
        && ucp_people::game::conversion(owner, unit, target, sim_world).0
}

/// Pack or unpack a building. Its child replacements must use the same
/// command stream as the parent.
pub fn replace_for_owner(
    owner: &dyn crate::world::game_hooks::GameWorld,
    request: Replacement,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    replace(&mut Game::for_owner(owner), request, true, sim_world)
}

fn unload_last(
    owner: &dyn GameWorld,
    container: Option<UnitHandle>,
    count: u32,
    sim_world: &mut crate::World,
) -> Option<Option<UnitHandle>> {
    const OFF_MAP: [[f32; 4]; 4] =
        [[1.0, 0.0, 0.0, -10000.0], [0.0, 1.0, 0.0, -10000.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let index = count.checked_sub(1)?;
    Some(crate::units::cu_body::game::unload_cargo_at_matrix(owner, container, i64::from(index), &OFF_MAP, sim_world))
}

pub(crate) fn transfer_passengers(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    container: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    move_passengers(
        &mut Game::for_owner(owner),
        None,
        container,
        |_, cargo, _, sim_world| board(owner, unit, cargo, false, sim_world),
        sim_world,
    );
}
