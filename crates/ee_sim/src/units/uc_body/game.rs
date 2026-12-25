use super::*;

use crate::units::eu_more::UnitRecords;
pub(crate) struct SessionGame<'a> {
    pub(crate) records: crate::units::eu_more::OwnedGame<'a>,
}

pub(crate) use SessionGame as Game;

impl<'a> SessionGame<'a> {
    /// Only goals with dynamic locations need a callback. Re-resolve
    /// the model and current angles on return, keeping the goal's point.
    pub(crate) fn update_turrets(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cls_status_host::turn_turrets(self.records.owner, unit, sim_world);
    }

    pub(crate) fn for_owner(owner: &'a dyn crate::world::game_hooks::GameWorld) -> Self {
        Self { records: crate::units::eu_more::Game::for_owner(owner) }
    }
}

impl TileSpawn for SessionGame<'_> {
    fn spawn_on_tile(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        tile: [i32; 2],
        player: i32,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        crate::units::uck_dispatch::game::create_unit(
            self.records.owner,
            class,
            creator,
            tile,
            player,
            false,
            sim_world,
        )
    }
}
/// The tile of a place, `None` off the map.
fn named_tile([x, y]: [i32; 2]) -> Option<[i32; 2]> {
    crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(x, y)
}
impl PlacementHost for SessionGame<'_> {
    fn spawn_at(
        &mut self,
        class: Option<UnitClassHandle>,
        creator: Option<UnitHandle>,
        m: [[f32; 4]; 4],
        player: i32,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        crate::units::uck_dispatch::game::create_unit_at(
            self.records.owner,
            class,
            creator,
            Some(m),
            i64::from(player),
            0,
            sim_world,
        )
    }
    fn placement_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.records.owner
    }
    fn created(
        &mut self,
        class: Option<UnitClassHandle>,
        event: crate::units::uc_create::CreationEvent,
        sim_world: &mut crate::World,
    ) {
        event.apply(self, class, sim_world);
    }
    fn allocate_unit(
        &mut self,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
        placement: crate::units::uc_create::Placement,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        use crate::units::uc_create::Placement;
        match placement {
            Placement::Tile { tile, initialize } => {
                let (unit, refresh) = self.records.records(
                    |world| {
                        let unit = crate::units::eu_more::create_simple(world, class, named_tile(tile), player);
                        let refresh = if initialize {
                            crate::units::uck_dispatch::game::initialize_simple(world, class, Some(unit))
                        } else {
                            None
                        };
                        (unit, refresh)
                    },
                    sim_world,
                );
                if let Some((panel, resource)) = refresh {
                    panel.deliver(sim_world);
                    if resource {
                        self.edit_unit(unit, UnitEdit::ResourceFrom(class), sim_world);
                    }
                }
                Some(unit)
            }
            Placement::Complex { matrix, queues } => crate::units::u12a_small::game::cu_create_init(
                self.placement_owner(),
                class,
                &matrix,
                player,
                queues,
                sim_world,
            ),
        }
    }
    fn placement_world(
        &mut self,
        class: Option<UnitClassHandle>,
        slot: usize,
        site: PlacementSite<'_>,
        sim_world: &mut crate::World,
    ) -> PlacementWorld {
        use crate::units::player::PlayerQuery;
        self.records.records(
            |world| {
                let player = crate::ids::PlayerId::from_index(slot)
                    .and_then(|slot| crate::units::rec::order_player(world, slot))
                    .map(|p| p.key());
                let placement = PlacementForClass(class).read(world, player);
                match site {
                    PlacementSite::TileCenter(center) if placement.profile.needs_transform() => {
                        *center = crate::terrain::ground::project_in(world, placement.map, *center);
                    }
                    PlacementSite::Building(tile, point) => {
                        *point =
                            crate::units::ucb_release::building_site(placement.profile.unit_type, tile, |center| {
                                placement_tile(world, tile)?;
                                Some(crate::terrain::ground::project_in(world, placement.map, center))
                            });
                    }
                    PlacementSite::Mine(tile, height) => {
                        *height = placement_tile(world, tile).map_or(0., |(_, tile)| tile.height());
                    }
                    PlacementSite::Matrix | PlacementSite::TileCenter(_) => {}
                }
                placement
            },
            sim_world,
        )
    }
    fn level_ground(
        &mut self,
        class: Option<UnitClassHandle>,
        map: Option<crate::ids::MapHandle>,
        xy: [i32; 2],
        height: &mut f32,
        sim_world: &mut crate::World,
    ) {
        self.records.records(
            |world| {
                crate::units::cls_level::level_ground(
                    world,
                    class,
                    map,
                    xy[0] as u32 as u64,
                    xy[1] as u32 as u64,
                    height,
                );
            },
            sim_world,
        );
    }
    fn move_unit_to(
        &mut self,
        unit: Option<UnitHandle>,
        xy: [i32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnitClassHandle> {
        let to = named_tile(xy).map(|xy| xy.map(i64::from).into());
        let (class, origin) = self.records.records(
            |world| {
                let class = crate::units::rec::unit_class_handle_in(world, unit);
                (class, crate::units::eu_body::begin_move(world, unit, to, true))
            },
            sim_world,
        );
        if let Some(origin) = origin {
            crate::units::eu_body::game::finish_move(self.placement_owner(), unit, origin, to, sim_world);
        }
        class
    }
    fn update_unit_tile(&mut self, unit: Option<UnitHandle>, matrix: &[[f32; 4]; 4], sim_world: &mut crate::World) {
        crate::units::uu_body::game::update_tile(self.placement_owner(), unit, matrix, sim_world);
    }
}
impl TickHost for SessionGame<'_> {
    fn fire_shot(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::ucn_noted::fire_shot(
            self.records.owner,
            crate::units::unit_queries::UnitQueries { class, unit },
            sim_world,
        );
    }
    fn step_physics(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::pm::step_of_class_in(self.records.owner, class, unit, sim_world);
    }
    fn advance_camouflage(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        crate::units::cls_status_host::class_camouflage(self.records.owner, class, unit, sim_world);
    }
    fn advance_effects(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        crate::units::uck_kinds::game::update_effects(self.records.owner, class, unit, sim_world);
    }
}

impl BuildingHost for SessionGame<'_> {
    fn finish_building_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let resume = self.records.records(
            |world| {
                if crate::world::UnitView::from_world_handle(world, unit)
                    .is_some_and(|v| v.command_type() == EEUnitActionID::kActionUnitRotting)
                {
                    let time = crate::units::ucp_people::game::rotting_time(world, unit);
                    copy_rot_time(world, unit, time);
                }
                world
                    .units()
                    .get_by_handle(unit)
                    .is_some_and(|u| u.complex.production_time == 0 && !u.complex.build_queue.is_empty())
            },
            sim_world,
        );
        if resume {
            crate::units::cu_body::start_production(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                unit,
                sim_world,
            );
        }
    }

    fn production_tick(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> ProductionTick {
        match self.records.records(|world| ProductionTick::begin(world, unit), sim_world) {
            ProductionTick::Disabled => ProductionTick::Disabled,
            ProductionTick::Running => ProductionTick::Running,
            ProductionTick::Expired(plan) => {
                ProductionTick::Expired(plan.finish(self.records.owner, sim_world).product)
            }
        }
    }
    fn finish_production(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        made: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        crate::units::uc_produce::produce_unit(self, class, unit, made, true, sim_world)
    }
}

impl UcHost for SessionGame<'_> {
    fn map_records<T>(&mut self, read: impl FnOnce(&crate::World) -> T, sim_world: &crate::World) -> T {
        read(sim_world)
    }
    fn class_by_type(
        &mut self,
        unit_type: ClassId,
        sim_world: &crate::World,
    ) -> (Option<UnitClassHandle>, crate::units::uc_create::ClassProfile) {
        let profile = self
            .map_records(
                |w| {
                    crate::units::uc_create::ClassProfile::in_world(
                        w,
                        crate::units::rec::ClassRef::at(unit_type.index())?,
                    )
                },
                sim_world,
            )
            .unwrap_or_default();
        (profile.handle, profile)
    }
    fn class_profile(
        &mut self,
        class: Option<UnitClassHandle>,
        sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile {
        self.map_records(|w| crate::units::uc_create::ClassProfile::in_world(w, class), sim_world).unwrap_or_default()
    }

    fn advance_orbitals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::uc_rest::update_orbitals(self, unit, sim_world)
    }
    fn finish_tick(
        &mut self,
        unit: UnitRef,
        mut sound_class: Option<Option<UnitClassHandle>>,
        command: Option<CommandTick>,
        sim_world: &mut crate::World,
    ) -> EEUnitActionID {
        use crate::units::ucp_people::game::{resources_rotting, rotting_time};
        loop {
            let result = self.records.records(
                |world| {
                    // Release before reading the command. The audio observer
                    // may replace the goal or remove the unit.
                    if sound_class.take().is_some_and(|class| refresh_voice(world, unit, class)) && command.is_some() {
                        return None;
                    }
                    let Some(policy) = command else { return Some(EEUnitActionID::kActionInvalid) };
                    if let CommandTick::Priest { class } = policy {
                        crate::units::step::UnitStep::for_tick(world, unit).regenerate_power(class);
                    }
                    let command = unit
                        .id_in(world.units())
                        .and_then(|id| crate::world::UnitView::from_world_id(world, id))
                        .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type());
                    match command {
                        EEUnitActionID::kActionUnitRotting => {
                            rotting_time(world, unit);
                        }
                        EEUnitActionID::kActionResourcesRotting if matches!(policy, CommandTick::BodyOrResources) => {
                            resources_rotting(world, unit)
                        }
                        _ => {}
                    }
                    Some(command)
                },
                sim_world,
            );
            if let Some(command) = result {
                return command;
            }
        }
    }
    fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.records.records(|world| crate::units::ucp_people::game::combat_timers(world, unit), sim_world)
    }
    fn heal(&mut self, unit: Option<UnitHandle>, kind: crate::units::uc_anim::Healing, sim_world: &mut crate::World) {
        use crate::units::uc_anim::{HealingPass, HealingPause};
        let mut pass = HealingPass::new(kind);
        while let Some(pause) = self.records.records(|world| pass.advance(world, unit), sim_world) {
            match pause {
                HealingPause::Work(call) => {
                    call.invoke_in(self.records.owner, crate::units::rust_goal::GoalArgs::Unit(unit), sim_world);
                }
                HealingPause::Record(formula) => pass.calculate(unit, formula),
                HealingPause::Refresh(panel) => panel.deliver(sim_world),
            }
        }
    }
    fn finish_animation(
        &mut self,
        unit: UnitRef,
        input: &crate::units::animate::EeUnitsAnimateIn,
        output: &crate::units::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) -> Option<(crate::ids::SoundObjectHandle, crate::units::audio::UnitAudio)> {
        if input.paused && !matches!(output.sound, 1 | 2) {
            return None;
        }
        self.records.records(
            |world| {
                let sound = if matches!(output.sound, 1 | 2) {
                    let model = crate::units::host_fwd::UnitModel::linked(world, unit.get_in(world.units()));
                    model.graphics.part(model.handle, input.state as usize, crate::geom::graphic::Tags::Count).sounds
                        [output.sound as usize - 1]
                } else {
                    None
                };
                if !input.paused {
                    UnitEdit::AnimationFrame { next: output.next_frame as i32, fraction: output.fraction }
                        .apply_in(world, unit);
                }
                sound.map(|sound| (sound, crate::units::audio::UnitAudio::read(world, unit)))
            },
            sim_world,
        )
    }
    fn queued_goal_at(
        &mut self,
        unit: Option<UnitHandle>,
        (queue, index): (usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<Option<GoalId>> {
        self.records.records(
            |world| crate::units::goals::with_queue_in(world, unit, queue, |q| q.goal(index)).flatten(),
            sim_world,
        )
    }
    fn action_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.records.owner
    }

    fn world_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3] {
        crate::units::unit_geom::position_of_in(sim_world, unit)
    }
    fn trail_reset(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitEdit> {
        self.records
            .records(|world| emit_trail_if_due(world, class, unit), sim_world)
            .then_some(UnitEdit::ResetTrailFrom(class))
    }

    fn edit_unit(&mut self, unit: impl Into<UnitRef>, edit: UnitEdit, sim_world: &mut crate::World) {
        self.records.records(|world| edit.apply_in(world, unit), sim_world);
    }

    fn start_tick(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        start: TickStart,
        sim_world: &mut crate::World,
    ) -> Option<(u32, bool)> {
        self.records
            .records(|world| crate::units::step::UnitStep::for_tick(world, unit).start_tick(class, start), sim_world)
    }
}
