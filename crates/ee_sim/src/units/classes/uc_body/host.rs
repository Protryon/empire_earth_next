//! What the units' ticks ask of the game.

use super::*;

/// Data and operations consumed by unit-class behavior.
pub trait UcHost {
    #[cfg(not(test))]
    fn map_records<R>(&mut self, read: impl FnOnce(&crate::World) -> R, sim_world: &crate::World) -> R;
    #[cfg(test)]
    fn map_records<R>(&mut self, _read: impl FnOnce(&crate::World) -> R, _sim_world: &crate::World) -> R {
        panic!("unexpected map query")
    }
    #[cfg(not(test))]
    fn action_owner(&self) -> &dyn crate::world::game_hooks::GameWorld;
    #[cfg(test)]
    fn action_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        panic!("unexpected live action in mock host")
    }
    #[cfg(not(test))]
    fn session_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        Some(self.action_owner())
    }
    #[cfg(test)]
    fn session_owner(&self) -> Option<&dyn crate::world::game_hooks::GameWorld> {
        None
    }
    #[cfg(test)]
    fn idle_draw(&mut self) -> f32 {
        panic!("unexpected idle draw")
    }
    #[cfg(test)]
    fn animation_clock(
        &mut self,
        _class: Option<UnitClassHandle>,
        _unit: Option<UnitHandle>,
        _input: &mut crate::units::animate::EeUnitsAnimateIn,
        _sim_world: &crate::World,
    ) {
        panic!("unexpected animation clock")
    }
    fn fires_over_walls(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.session_owner().is_some_and(|owner| {
            super::super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
                owner,
                |target| target.stats().is_some_and(|stats| stats.can_fire_over_walls),
                sim_world,
            )
        })
    }
    #[cfg(test)]
    fn animation_progress(&mut self, unit: Option<UnitHandle>) -> (u32, bool, u32) {
        panic!("unexpected animation state lookup for {unit:?}")
    }
    /// The pause, the model's frame and the time that the animation clock decided on.
    #[cfg(not(test))]
    fn apply_clock(
        &mut self,
        unit: UnitRef,
        clock: &crate::units::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) {
        let Some(id) = unit.id_in(sim_world.units()) else { return };
        if clock.set_frame {
            crate::units::cu_small::place_animation_frame(sim_world, id, clock.frame);
        }
        let Some(unit) = sim_world.units_mut().get_mut(id) else { return };
        if clock.set_paused {
            unit.complex.is_animation_paused = clock.paused;
        }
        if clock.set_time {
            unit.complex.animation_time = clock.time;
        }
    }
    #[cfg(test)]
    fn apply_clock(
        &mut self,
        unit: UnitRef,
        clock: &crate::units::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) {
        if clock.set_paused {
            self.edit_unit(unit, UnitEdit::AnimationPaused(clock.paused), sim_world);
        }
        if clock.set_frame {
            self.edit_unit(unit.handle, UnitEdit::ModelFrame(clock.frame), sim_world);
        }
        if clock.set_time {
            self.edit_unit(unit, UnitEdit::AnimationTime(clock.time), sim_world);
        }
    }
    #[cfg(not(test))]
    fn start_tick(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        start: TickStart,
        sim_world: &mut crate::World,
    ) -> Option<(u32, bool)>;

    #[cfg(test)]
    fn animation_frame(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        self.session_owner()
            .and_then(|owner| crate::units::rec::with_unit_in(owner, unit, |u| u.physical_model.frame, sim_world))
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn foundation(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.session_owner()
            .and_then(|owner| {
                crate::units::rec::with_unit_in(
                    owner,
                    unit,
                    |u| u.rts.object_kind.is_complex() && u.complex.is_foundation,
                    sim_world,
                )
            })
            .unwrap_or(false)
    }

    #[cfg(not(test))]
    fn advance_orbitals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn advance_orbitals(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        panic!("unexpected advance_orbitals for {unit:?}")
    }

    /// A standalone sound refresh stops before command work. Animal and
    /// armed ticks can continue directly unless they emit a voice adjustment.
    #[cfg(not(test))]
    fn finish_tick(
        &mut self,
        unit: UnitRef,
        sound_class: Option<Option<UnitClassHandle>>,
        command: Option<CommandTick>,
        sim_world: &mut crate::World,
    ) -> EEUnitActionID;
    #[cfg(test)]
    fn finish_tick(
        &mut self,
        unit: UnitRef,
        sound_class: Option<Option<UnitClassHandle>>,
        command: Option<CommandTick>,
        sim_world: &crate::World,
    ) -> EEUnitActionID {
        let unit = unit.handle;
        if let Some(class) = sound_class {
            if let Some(SoundSchedule { tick, id, audio }) = self.sound_schedule(unit) {
                if refresh_due(id, tick, || self.sound_in_view(unit)) {
                    let sample = self.playing_sample(&audio);
                    let sounds = self.model_sounds(unit, None);
                    if let Some(sound) =
                        sounds.into_iter().flatten().find(|&s| self.sample_id(&audio.catalog, s) == sample)
                    {
                        self.adjust_sound(UnitSound { class, unit, sound }, sim_world);
                    }
                }
            }
        }
        let Some(policy) = command else { return EEUnitActionID::kActionInvalid };
        if let CommandTick::Priest { class } = policy {
            self.regenerate_power(class, unit);
        }
        let command = self.unit_command(unit, sim_world);
        match command {
            EEUnitActionID::kActionUnitRotting => {
                self.advance_rot(unit);
            }
            EEUnitActionID::kActionResourcesRotting if matches!(policy, CommandTick::BodyOrResources) => {
                self.decay_resources(unit)
            }
            _ => {}
        }
        command
    }

    #[cfg(test)]
    fn regenerate_power(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) {
        panic!("unexpected priest power for class {class:?}, unit {unit:?}")
    }
    #[cfg(test)]
    fn advance_rot(&mut self, unit: Option<UnitHandle>) -> i32 {
        panic!("unexpected advance_rot for {unit:?}")
    }
    #[cfg(test)]
    fn decay_resources(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected decay_resources for {unit:?}")
    }
    #[cfg(not(test))]
    fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World);
    #[cfg(test)]
    fn advance_combat_timers(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) {
        panic!("unexpected advance_combat_timers for {unit:?}")
    }
    #[cfg(test)]
    fn projectile_class(
        &mut self,
        class: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitClassHandle> {
        self.class_profile(class, sim_world).projectile
    }
    #[cfg(test)]
    fn turn_mounts(
        &mut self,
        unit: Option<UnitHandle>,
        input: super::super::turret::EeUnitsTurretsIn,
        _sim_world: &mut crate::World,
    ) {
        panic!("unexpected turret motion for {unit:?}: {input:?}");
    }
    #[cfg(test)]
    fn attack_animation(&mut self, unit: Option<UnitHandle>) -> crate::units::animate::EeUnitsAnimateIn {
        panic!("unexpected attack model lookup for {unit:?}")
    }

    #[cfg(test)]
    fn begin_dying_animation(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        panic!("unexpected dying animation for {unit:?}")
    }
    fn launch_projectile(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        location: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        crate::units::uck_dispatch::game::launch_projectile(self.action_owner(), class, unit, location, sim_world);
        #[cfg(test)]
        panic!("unexpected launch {class:?} {unit:?} {location:?}");
    }
    #[cfg(test)]
    fn centre_move(
        &mut self,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) -> super::super::uc_create::CentreMove {
        panic!("unexpected centre movement for {unit:?}")
    }
    #[cfg(test)]
    fn initialize_health(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        panic!("unexpected health restoration for {class:?} {unit:?}");
    }
    #[cfg(test)]
    fn initialize_loadout(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _sim_world: &mut crate::World,
    ) {
        panic!("unexpected loadout for {class:?} {unit:?}");
    }
    #[cfg(test)]
    fn launch_site(
        &mut self,
        unit: Option<UnitHandle>,
        _tile: [i32; 2],
        _point: [f32; 3],
        _flaming: bool,
    ) -> ([i32; 2], super::super::uc_create::SpecialShot) {
        panic!("unexpected launch site check for {unit:?}")
    }
    #[cfg(test)]
    fn tick_ms(&mut self) -> i32 {
        0
    }

    /// Return the timer edit to apply after emission has completed.
    #[cfg(not(test))]
    fn trail_reset(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitEdit>;
    #[cfg(test)]
    fn trail_reset(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitEdit> {
        if self.advance_trail(unit, sim_world) {
            return None;
        }
        self.emit_trail(class, unit).map(UnitEdit::TrailTimer)
    }
    #[cfg(test)]
    fn advance_trail(&mut self, unit: Option<UnitHandle>, _sim_world: &mut crate::World) -> bool {
        panic!("unexpected trail tick for {unit:?}")
    }
    #[cfg(test)]
    fn emit_trail(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> Option<i32> {
        panic!("unexpected trail for {class:?}, {unit:?}")
    }
    fn ripple_step(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: UnitRef,
        projectile: bool,
        sim_world: &crate::World,
    ) -> Option<crate::units::uc_anim::RippleStep> {
        #[cfg(not(test))]
        {
            crate::units::uc_anim::RippleStep::read(self.action_owner(), class, unit, projectile, sim_world)
        }
        #[cfg(test)]
        panic!("unexpected ripple timing for {class:?}, {:?} (projectile={projectile})", unit.handle)
    }
    #[cfg(test)]
    fn emit_ripple(&mut self, graphic_effect: GraphicEffectId, at: &ee_base::math::types::GeTransformation) {
        panic!("unexpected ripple for {graphic_effect:?} at {:?}", at.m);
    }
    #[cfg(test)]
    fn unit_velocity(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> f32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.velocity, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn ground_attack(&mut self, location: [f32; 3]) -> GoalId {
        panic!("unexpected ground attack at {location:?}")
    }
    fn assign_unit_goal(&mut self, unit: Option<UnitHandle>, goal: GoalId, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::goals::unit_set_goal_in(
            self.action_owner(),
            unit,
            crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
            false,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected goal {goal} on {unit:?}", goal = GoalId::tag(goal));
    }
    #[cfg(test)]
    fn set_projectile_owner(&mut self, shot: Option<UnitHandle>, owner: Option<UnitHandle>) {
        panic!("unexpected projectile {shot:?} owned by {owner:?}");
    }
    fn muzzle_flash(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GraphicEffectId> {
        crate::units::rec::with_unit_and_class_in(
            self.action_owner(),
            unit,
            |_, _, class| class?.links.muzzle_flash_effect,
            sim_world,
        )
        .flatten()
    }
    #[cfg(test)]
    fn assign_projectile_goal(
        &mut self,
        shot: Option<UnitHandle>,
        target: Option<UnitHandle>,
        point: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        crate::units::goals::CombatOrder::Launch { target, point }.assign(self.action_owner(), shot, sim_world);
    }
    #[cfg(test)]
    fn death_sound(&mut self, unit: Option<UnitHandle>) -> Option<crate::units::audio::Cue> {
        panic!("unexpected death sound for {unit:?}")
    }
    fn play_death_sound(
        &mut self,
        sound: crate::units::audio::Cue,
        parameters: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        sound.play(self.action_owner(), crate::units::audio::Playback::Spatial(parameters), sim_world);
    }
    #[cfg(test)]
    fn building_disabled(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.is_disabled, sim_world)
            .unwrap_or(false)
    }
    #[cfg(test)]
    fn continue_production(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected production queue {unit:?}")
    }
    fn is_land_building(&mut self, class: Option<UnitClassHandle>, sim_world: &crate::World) -> bool {
        crate::units::cls_dispatch::class_is_land_building(class, sim_world)
    }

    #[cfg(test)]
    fn project_ground(&mut self, map: Option<crate::ids::MapHandle>, point: [f32; 3]) -> [f32; 3] {
        panic!("unexpected map projection {map:?} {point:?}")
    }

    /// The forced move used to redirect produced and released units.
    fn new_location(&mut self, [x, y, z]: [f32; 3], sim_world: &mut crate::World) -> GoalId {
        crate::units::goal_calls::goal_new_location_in(
            self.action_owner(),
            false,
            crate::units::location::EeUnitsLocationGoal {
                location: [x, y, z],
                forced_move: true,
                ..Default::default()
            },
            sim_world,
        )
    }

    /// Complex units use their model position, simple units the centre of the tile at its height.
    #[cfg(not(test))]
    fn world_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3];
    #[cfg(test)]
    fn world_position(&mut self, unit: Option<UnitHandle>, _sim_world: &crate::World) -> [f32; 3] {
        panic!("unexpected position query on {unit:?}")
    }
    /// The physical model's translation, without a tile-centre fallback.
    #[cfg(test)]
    fn physical_position(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [f32; 3] {
        let mut m = [[0.; 4]; 4];
        self.read_transform(unit, &mut m, sim_world);
        [m[0][3], m[1][3], m[2][3]]
    }

    fn tile_is_free(&mut self, xy: [i32; 2], sim_world: &crate::World) -> bool {
        self.map_records(|world| super::super::uc_rest::tile_free_in_world(world, xy), sim_world)
    }
    #[cfg(test)]
    fn unit_tile(&mut self, unit: Option<UnitHandle>) -> u64 {
        panic!("unexpected unit_tile query for {unit:?}")
    }
    /// Whether the unit is on the map; no unit counts as one that is.
    fn on_map(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.rts.tile_xy.is_some(), sim_world)
            .unwrap_or(true)
    }
    fn tile_coords(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> [i32; 2] {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.rts.tile_or_far(), sim_world)
            .unwrap_or_default()
    }
    /// Resolve the table row and its construction inputs in one read, before any creation callback.
    #[cfg(not(test))]
    fn class_by_type(
        &mut self,
        unit_type: ClassId,
        sim_world: &crate::World,
    ) -> (Option<UnitClassHandle>, crate::units::uc_create::ClassProfile);
    #[cfg(test)]
    fn class_by_type(
        &mut self,
        unit_type: ClassId,
        _sim_world: &mut crate::World,
    ) -> (Option<UnitClassHandle>, crate::units::uc_create::ClassProfile) {
        let profile = super::super::rec::ClassRef::at(unit_type.index())
            .and_then(super::super::uc_create::ClassProfile::read)
            .unwrap_or_default();
        (profile.handle, profile)
    }
    #[cfg(test)]
    fn class_of_unit(&mut self, unit: Option<UnitHandle>) -> Option<UnitClassHandle> {
        panic!("unexpected class lookup for {unit:?}")
    }
    #[cfg(test)]
    fn passenger_count(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.cargo.len() as u32, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn unit_ground_height(&mut self, unit: Option<UnitHandle>) -> f32 {
        panic!("unexpected ground height query for {unit:?}")
    }
    #[cfg(test)]
    fn tile_at(&mut self, xy: [i32; 2]) -> u64 {
        panic!("unexpected tile query at {xy:?}")
    }

    /// Set the complex unit's transformation, updating tile membership.
    fn apply_transform(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::u12a_small::set_transformation(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            m,
            true,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected transformation of unit {unit:?}: {m:?}");
    }
    fn read_transform(&mut self, unit: Option<UnitHandle>, out: &mut [[f32; 4]; 4], sim_world: &crate::World) {
        if let Some(matrix) =
            crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.physical_model.location.m, sim_world)
        {
            *out = matrix;
        }
    }
    #[cfg(not(test))]
    fn queued_goal_at(
        &mut self,
        unit: Option<UnitHandle>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<Option<GoalId>>;
    #[cfg(test)]
    fn queued_goal_at(
        &mut self,
        _: Option<UnitHandle>,
        _: (usize, usize),
        _sim_world: &mut crate::World,
    ) -> Option<Option<GoalId>> {
        unreachable!("unexpected queued goal read")
    }
    fn first_queued_goal(
        &mut self,
        unit: Option<UnitHandle>,
        queue: usize,
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        self.queued_goal_at(unit, (queue, 0), sim_world).flatten()
    }
    fn read_goal_location(&mut self, goal: Option<GoalId>, point: &mut [f32; 3], sim_world: &mut crate::World) {
        crate::units::goal_calls::goal_point_in(
            self.action_owner(),
            crate::units::rust_goal::GoalAction::Location,
            goal,
            None,
            point,
            true,
            sim_world,
        );
    }

    /// Point placement projects onto the supplied mesh first. Naval
    /// placement starts from the caller's position and applies only the class rule.
    fn ground_location(
        &mut self,
        class: Option<UnitClassHandle>,
        map: Option<crate::ids::MapHandle>,
        at: &mut [f32; 3],
        sim_world: &crate::World,
    ) {
        #[cfg(not(test))]
        self.map_records(
            |world| {
                if map.is_some() {
                    *at = crate::terrain::ground::project_in(world, map, *at);
                }
                crate::units::uck_dispatch::game::ground_location(world, class, at);
            },
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected ground projection on {class:?} map {map:?}: {at:?}");
    }
    fn new_location_2d(&mut self, [x, y]: [f32; 2], sim_world: &mut crate::World) -> GoalId {
        self.new_location([x, y, 0.0], sim_world)
    }
    #[cfg(test)]
    fn next_part(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        panic!("unexpected next_part query for {unit:?}")
    }
    #[cfg(test)]
    fn previous_part(&mut self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        panic!("unexpected previous_part query for {unit:?}")
    }
    #[cfg(test)]
    fn unit_command(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EEUnitActionID {
        self.map_records(
            |world| {
                crate::world::UnitView::from_world_handle(world, unit)
                    .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type())
            },
            sim_world,
        )
    }
    fn unit_player_id(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> crate::ids::PlayerId {
        self.map_records(|world| spawn_owner_in(world, unit), sim_world).unwrap_or(crate::ids::PlayerId::GAIA)
    }
    fn stop_unit_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_misc::play_effect(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            None,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected effect stop on unit {unit:?}");
    }
    fn start_unit_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            action,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected action {action:?} for unit {unit:?}");
    }
    /// Initiating class is explicit at creation, even when the unit record differs.
    fn class_action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        crate::units::uck_kinds::game::action_changed_in(self.action_owner(), class, unit, sim_world);
        #[cfg(test)]
        panic!("unexpected action change for class {class:?} unit {unit:?}");
    }
    fn unit_action_changed(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::uck_kinds::game::current_action(self.action_owner(), unit, true, sim_world);
        #[cfg(test)]
        {
            let class = self.class_of_unit(unit);
            if class.is_some() {
                self.class_action_changed(class, unit, sim_world);
            }
        }
    }
    #[cfg(test)]
    fn unit_type_id(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> ClassId {
        crate::units::rec::with_unit_class_in(self.action_owner(), unit, |_, c| c.fields.unit_type, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn paratrooper_bomber(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::units::rec::with_unit_class_in(
            self.action_owner(),
            unit,
            |_, c| c.fields.is_paratrooper_bomber,
            sim_world,
        )
        .unwrap_or_default()
    }
    fn goal_suits(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        crate::units::goal_obj::invoke_in(
            self.action_owner(),
            goal,
            crate::units::rust_goal::GoalAction::Suits,
            crate::units::rust_goal::GoalArgs::Unit(unit),
            sim_world,
        ) != 0
    }
    fn clone_goal(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Option<GoalId> {
        crate::units::goal_obj::clone_unit_order_in(self.action_owner(), goal, sim_world)
    }
    fn queue_goal(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) {
        #[cfg(test)]
        panic!("unexpected queue of goal {goal} for unit {unit:?}", goal = GoalId::tag(goal));
        #[cfg(not(test))]
        crate::units::goals::unit_queue_goal_in(
            self.action_owner(),
            unit,
            crate::units::goals::QueueEntry { index: 0, goal },
            sim_world,
        );
    }
    fn clear_goal_queue(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_misc::clear_goal_queue(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            0,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected goal clear for unit {unit:?}");
    }
    fn complex_handle(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        self.map_records(|world| crate::units::rec::complex_of(world, unit), sim_world)
    }
    fn current_goal(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GoalId> {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.goal_state, sim_world)
            .unwrap_or_default()
    }
    #[cfg(test)]
    fn goal_type(&mut self, goal: Option<GoalId>, sim_world: &crate::World) -> Option<EEUnitGoalKind> {
        crate::units::goal_obj::goal_base(goal, sim_world).map(|base| base.kind)
    }

    #[cfg(test)]
    fn cinematic(&self) -> bool {
        crate::scenario::world_views::in_cinematic()
    }
    #[cfg(test)]
    fn living(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.unit.hit_points > 0, sim_world)
            .unwrap_or(false)
    }

    #[cfg(test)]
    fn sound_schedule(&self, unit: Option<UnitHandle>) -> Option<SoundSchedule> {
        panic!("unexpected sound refresh on {unit:?}")
    }

    #[cfg(test)]
    fn production_time(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> i32 {
        crate::units::rec::with_unit_in(self.action_owner(), unit, |u| u.complex.production_time, sim_world)
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn instant_build(&self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        super::super::unit_queries::UnitQueries { unit, class: None }.inspect_target_for(
            self.action_owner(),
            |target| target.owner().is_some_and(|p| p.fields.instant_build),
            sim_world,
        )
    }

    fn play_animation(&mut self, unit: Option<UnitHandle>, animation: u32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.action_owner()),
            unit,
            i64::from(animation as i32),
            -1,
            false,
            sim_world,
        );
        #[cfg(test)]
        panic!("unexpected animation {animation} for unit {unit:?}");
    }

    #[cfg(test)]
    fn model_sounds(
        &self,
        unit: Option<UnitHandle>,
        state: Option<usize>,
    ) -> [Option<crate::ids::SoundObjectHandle>; 2] {
        panic!("unexpected model sounds on {unit:?}: {state:?}");
    }
    #[cfg(not(test))]
    fn finish_animation(
        &mut self,
        unit: UnitRef,
        input: &super::super::animate::EeUnitsAnimateIn,
        output: &super::super::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) -> Option<(crate::ids::SoundObjectHandle, crate::units::audio::UnitAudio)>;
    #[cfg(test)]
    fn finish_animation(
        &mut self,
        unit: UnitRef,
        input: &super::super::animate::EeUnitsAnimateIn,
        output: &super::super::animate::EeUnitsAnimateOut,
        sim_world: &mut crate::World,
    ) -> Option<(crate::ids::SoundObjectHandle, crate::units::audio::UnitAudio)> {
        let sound = match output.sound {
            1 | 2 => self.model_sounds(unit.handle, Some(input.state as usize))[output.sound as usize - 1],
            _ => None,
        };
        if !input.paused {
            self.edit_unit(
                unit,
                UnitEdit::AnimationFrame { next: output.next_frame as i32, fraction: output.fraction },
                sim_world,
            );
        }
        sound.map(|sound| (sound, self.unit_audio(unit.handle)))
    }
    #[cfg(test)]
    fn unit_audio(&self, unit: Option<UnitHandle>) -> crate::units::audio::UnitAudio {
        panic!("unexpected playback source for {unit:?}")
    }
    fn sample_id(&self, catalog: &crate::units::audio::Sounds, sound: crate::ids::SoundObjectHandle) -> u32 {
        catalog.sample_id(sound).unwrap_or(u32::MAX)
    }
    fn playing_sample(&mut self, audio: &crate::units::audio::UnitAudio) -> u32 {
        audio.sample().unwrap_or(u32::MAX)
    }
    #[cfg(test)]
    fn adjust_sound(&mut self, source: UnitSound, _sim_world: &crate::World) {
        panic!("unexpected sound adjustment on {:?}", source.unit)
    }
    #[cfg(test)]
    fn sound_in_view(&mut self, unit: Option<UnitHandle>) -> bool {
        panic!("unexpected visibility check on {unit:?}")
    }
    #[cfg(test)]
    fn drop_unit_path(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected path drop on unit {unit:?}");
    }

    fn emit_effect_at(&mut self, request: EffectRequest<'static>, sim_world: &mut crate::World) {
        crate::world::outputs::MediaRequest::effect(request).submit(self.action_owner(), sim_world);
    }
    fn set_unit_hit_points(&mut self, unit: Option<UnitHandle>, hit_points: i32, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        crate::units::eu_body::game::set_hit_points_in(self.action_owner(), unit, i64::from(hit_points), sim_world);
        #[cfg(test)]
        panic!("unexpected hit point update on {unit:?}: {hit_points}");
    }

    #[cfg(not(test))]
    fn heal(&mut self, unit: Option<UnitHandle>, kind: super::super::uc_anim::Healing, sim_world: &mut crate::World);
    #[cfg(test)]
    fn finish_regeneration(
        &mut self,
        unit: Option<UnitHandle>,
        timer: i32,
        healed: bool,
        sim_world: &mut crate::World,
    ) {
        assert!(!healed, "unexpected panel check on {unit:?}");
        self.edit_unit(unit, UnitEdit::RegenerationTimer(timer), sim_world);
    }

    #[cfg(test)]
    fn regeneration_input(
        &mut self,
        unit: Option<UnitHandle>,
        garrison: bool,
        _sim_world: &crate::World,
    ) -> Option<(crate::combat::EeCombatRegenerateIn, FormulaTrace)> {
        panic!("unexpected regeneration of {unit:?}, garrison={garrison}")
    }

    /// Skip empty slots together, returning one capture before any hit-point update.
    #[cfg(test)]
    fn healing_input(
        &mut self,
        scan: &mut GarrisonScan,
        _sim_world: &crate::World,
    ) -> Option<(Option<UnitHandle>, crate::combat::EeCombatHealIn)> {
        self.session_owner().and_then(|owner| owner.inspect(|world| scan.next_in(world, scan.carrier)))
    }

    #[cfg(test)]
    fn animation_model(&mut self, _unit: Option<UnitHandle>, _input: &mut crate::units::animate::EeUnitsAnimateIn) {
        panic!("unexpected model lookup")
    }
    fn attach_effect(
        &mut self,
        unit: Option<UnitHandle>,
        effect: GraphicEffectId,
        keep: bool,
        sim_world: &mut crate::World,
    ) {
        #[cfg(not(test))]
        crate::units::host_fwd::emit_unit_effect(self.action_owner(), unit, Some(effect), keep, sim_world);
        #[cfg(test)]
        panic!("unexpected attachment {effect:?} on {unit:?} (keep={keep})");
    }

    #[cfg(not(test))]
    fn class_profile(
        &mut self,
        class: Option<UnitClassHandle>,
        sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile;
    #[cfg(test)]
    fn class_profile(
        &mut self,
        class: Option<UnitClassHandle>,
        _sim_world: &crate::World,
    ) -> crate::units::uc_create::ClassProfile {
        crate::units::uc_create::ClassProfile::read(class).unwrap_or_default()
    }

    fn terrain_tilt(
        &mut self,
        map: Option<crate::ids::MapHandle>,
        location: &ee_base::math::types::GeTransformation,
        axis: crate::terrain::ground::SlopeAxis,
        sim_world: &crate::World,
    ) -> f32 {
        let (result, recording) = self.map_records(
            |world| {
                let source = crate::units::rec::MapSource::Installed(map);
                crate::terrain::ground::sample_tilt(world, source, location, axis)
            },
            sim_world,
        );
        crate::terrain::ground::record_tilt(recording, result, location, axis)
    }

    fn edit_unit(&mut self, unit: impl Into<UnitRef>, edit: UnitEdit, sim_world: &mut crate::World);

    #[cfg(test)]
    fn snapshot_units(&mut self, _tile: u64) -> Vec<UnitHandle> {
        Vec::new()
    }

    /// Record a formula while inputs and outputs are borrowed from the caller.
    fn capture_formula(&mut self, trace: FormulaTrace, record: crate::combat::captured::UnitCapture<'_>) {
        record.commit(trace);
    }
}

/// Visibility and sound queries run against the same session as the unit action.
pub trait UnitActionHost: UcHost {
    #[cfg(test)]
    fn ripple_source(
        &mut self,
        unit: Option<UnitHandle>,
        _sim_world: &crate::World,
    ) -> Option<super::super::uc_anim::RippleSource> {
        panic!("unexpected ripple points for {unit:?}")
    }
    #[cfg(test)]
    fn ripple_sample(
        &mut self,
        _class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        _model: &ee_base::math::types::GeTransformation,
        _tag: crate::geom::graphic::Tag,
    ) -> Option<(ee_base::math::types::Ge3DPoint, f32, GraphicEffectId)> {
        panic!("unexpected ripple sample for {unit:?}")
    }
    #[cfg(test)]
    fn start_heal_effect(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>) {
        panic!("unexpected heal effect for {unit:?} on goal {goal}", goal = GoalId::tag(goal))
    }
    #[cfg(test)]
    fn transfer_passengers(&mut self, from: Option<UnitHandle>, to: Option<UnitHandle>) {
        panic!("unexpected transfer_passengers {from:?} {to:?}")
    }

    #[cfg(test)]
    fn set_land_planet(&mut self, unit: Option<UnitHandle>) {
        panic!("unexpected planet assignment for unit {unit:?}");
    }

    #[cfg(test)]
    fn attack_unit_target(&mut self, goal: Option<GoalId>) -> Option<UnitHandle> {
        panic!("unexpected attack target query for {goal}", goal = GoalId::tag(goal))
    }
    #[cfg(not(test))]
    fn update_horse_breath(
        &mut self,
        source: (Option<UnitClassHandle>, Option<UnitHandle>),
        state: u32,
        sim_world: &mut crate::World,
    );
    #[cfg(test)]
    fn update_horse_breath(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        state: u32,
        sim_world: &mut crate::World,
    ) {
        if self.class_profile(class, sim_world).horse {
            panic!("unexpected horse breath {unit:?} {state}")
        }
    }
    fn seen_by_current(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::cg_query::seen_by_current(self.action_owner(), unit, sim_world)
        }
        #[cfg(test)]
        panic!("unexpected visibility query on unit {unit:?}");
    }
    fn sound_parameters(&mut self, UnitSound { class, unit, sound }: UnitSound, sim_world: &crate::World) -> [f32; 3] {
        #[cfg(not(test))]
        {
            use super::super::cu_records::RecordQuery;
            super::super::uck_dispatch::SoundClass(crate::units::unit_queries::DispatchClass::Given(class), sound)
                .live_in(self.action_owner(), unit, sim_world)
        }
        #[cfg(test)]
        panic!("unexpected sound parameters for {class:?} {unit:?} {sound:?}");
    }
    #[cfg(test)]
    fn can_reach_patient(&self, unit: Option<UnitHandle>, goal: Option<GoalId>) -> bool {
        panic!("unexpected range query on {unit:?} for goal {goal}", goal = GoalId::tag(goal));
    }
}

#[cfg(not(test))]
impl UnitActionHost for game::SessionGame<'_> {
    fn update_horse_breath(
        &mut self,
        (class, unit): (Option<UnitClassHandle>, Option<UnitHandle>),
        state: u32,
        sim_world: &mut crate::World,
    ) {
        use super::super::eu_more::UnitRecords;
        use super::super::uc_anim::BreathWeather;
        let Some((effects, cold)) = self.records.records(
            |world| {
                if !world.unit_classes().by_handle(class)?.fields.is_horse {
                    return None;
                }
                let model = super::super::host_fwd::UnitModel::linked(world, world.units().get_by_handle(unit));
                model
                    .graphics
                    .part(
                        model.handle,
                        state as u8 as usize,
                        crate::geom::graphic::Tags::Kind(super::super::uc_anim::TAGS_HORSE_BREATH),
                    )
                    .tag_count?;
                let time = crate::world::WorldView::from_world(world).map_or(0.0, |w| w.fields().get().time_of_day);
                let weather = super::super::step::UnitStep::for_tick(world, unit).breath_weather(time);
                let cold = match weather {
                    BreathWeather::Cold => true,
                    BreathWeather::CheckStorm(tile) => world.storms.in_snow(tile),
                    BreathWeather::MissingUnit => false,
                };
                Some((world.shared.graphic_effects.clone(), cold))
            },
            sim_world,
        ) else {
            return;
        };
        if cold && self.seen_by_current(unit, sim_world) {
            let graphic_effect = effects.id(crate::game_ids::EEGraphicEffectID::kGraphicEffectHorseBreathUnits as u32);
            self.emit_effect_at(
                EffectRequest { graphic_effect, place: EffectPlace::BetweenUnits { from: unit, to: unit } },
                sim_world,
            );
        }
    }
}
