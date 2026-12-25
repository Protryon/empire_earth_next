//! The goal's host for building sites and places.

use super::*;

impl BuildHost for OpHost<'_> {
    fn build_unit(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> EeUnitsBuildUnit {
        let Some(unit) = unit else { return EeUnitsBuildUnit::default() };
        read_unit_for(self.owner, unit, |w, u| build_unit_in(w, u, false), sim_world)
    }
    fn identity(&mut self, goal: GoalId, sim_world: &crate::World) -> super::super::build::BuildIdentity {
        goal_obj::read_goal(self.owner, goal, super::super::build::BuildIdentity::read, sim_world)
    }
    #[cfg(test)]
    fn count_builder(&mut self, unit: UnitHandle, change: super::super::build::BuilderChange) {
        self.owner.update(|world| change.update(world, Some(unit)));
    }
    #[cfg(test)]
    fn complete_building(&mut self, _worker: UnitHandle, _outer: UnitHandle, _target_type: ClassId) {}
    fn play_effect(&mut self, unit: UnitHandle, effect: Option<TechnologyId>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            super::super::cu_misc::play_effect(
                &mut super::super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                effect,
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, effect);
        }
    }
    #[cfg(test)]
    fn finish_production(&mut self, unit: UnitHandle, goal: GoalId) -> bool {
        self.owner.update(|world| {
            let unit = super::super::step::UnitStep::for_tick(world, unit).goal_unit().expect("a unit handle");
            unit.complex.production_time = 0;
            unit.complex.goal_state == Some(goal)
        })
    }
    fn face_target(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        {
            super::super::cu_more::face_target(
                &mut super::super::cu_body::game::Game::for_owner(self.owner),
                unit.into(),
                target,
                sim_world,
            );
        }
        #[cfg(test)]
        {
            let _ = (unit, target);
        }
    }
    #[cfg(test)]
    fn fill_parts(&mut self, _outer: UnitHandle) {}
    fn next_free_tile(
        &mut self,
        unit: UnitHandle,
        target: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> Option<[f32; 3]> {
        let mut p = [0.0; 3];
        crate::units::uu_direct::find_next_free_tile(self.owner, Some(unit), target, &mut p, sim_world).then_some(p)
    }
    fn remove_foundation(&mut self, outer: UnitHandle, sim_world: &mut crate::World) {
        #[cfg(not(test))]
        super::super::cu_body::kill(
            &mut super::super::cu_body::game::Game::for_owner(self.owner),
            outer.into(),
            false,
            false,
            false,
            sim_world,
        );
        #[cfg(test)]
        let _ = outer;
    }
    fn location_goal(&mut self, unit: UnitHandle, point: [f32; 3], sim_world: &mut crate::World) {
        goals::force_move(self.owner, unit, point, sim_world);
    }
    fn help_build_nearby(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) {
        crate::units::world::help_build_nearby(self, unit, target, sim_world);
    }
    fn tend_next_farm(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::gather_world::tend_next_farm(self, unit, target, sim_world);
    }
    fn gather_near(&mut self, unit: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) {
        crate::units::gather_world::gather_near_building(self, unit, target, sim_world);
    }
    fn build_event(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        use super::super::eu_more::{Game, UnitRecords};
        let mut records = Game::for_owner(self.owner);
        let mut events = None;
        while let Some(boundary) = records.records(
            |world| events.get_or_insert_with(|| super::super::build::site_events(world, goal)).advance(world),
            sim_world,
        ) {
            boundary.deliver(self.owner, sim_world);
        }
    }
    fn abandon_building(&mut self, _unit: UnitHandle, _target: Option<UnitHandle>) {
        // (main's stage 6: the C++ build manager is gone; the Lua verbs send builders to the foundations left
        // without one, data/ai/lib/verbs.lua)
    }
    fn assign_gather(
        &mut self,
        worker: UnitHandle,
        resource: Option<UnitHandle>,
        storage: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        goals::WorkerOrder::Gather { worker, resource, storage }.assign(self.owner, sim_world);
    }
    fn set_goal(&mut self, unit: UnitHandle, goal: GoalId, queue: i32, flag: i32, sim_world: &mut crate::World) {
        if let Ok(index) = usize::try_from(flag) {
            goals::unit_set_goal_in(
                self.owner,
                unit,
                goals::QueueEntry { goal: Some(goal), index },
                queue != 0,
                sim_world,
            );
        }
    }
    fn nearest_site(&mut self, unit: UnitHandle, sim_world: &crate::World) -> Option<UnitHandle> {
        #[cfg(not(test))]
        {
            super::super::unit_queries::UnitQueries { unit: Some(unit), class: None }.inspect_link_for(
                self.owner,
                |world, record| {
                    let player = world.player_key(record?.rts.player?)?;
                    super::super::player_body::nearest_construction_site(world, player, unit)
                },
                sim_world,
            )
        }
        #[cfg(test)]
        {
            let _ = unit;
            None
        }
    }
    fn clear_site(&mut self, target: UnitHandle, sim_world: &mut crate::World) {
        crate::units::uu_direct::clear_site(self.owner, Some(target), sim_world);
    }
    fn friendly(&mut self, player: Option<PlayerHandle>, unit: UnitHandle, sim_world: &crate::World) -> bool {
        // the unit is the player's, or the player is not at war with its owner
        read_unit_for(
            self.owner,
            unit,
            |world, u| {
                let owner = u.player_in(world).expect("a unit's player");
                // A staged player can be absent from the installed player slots.
                crate::world::PlayerView::from_world_handle(world, player)
                    .is_some_and(|p| owner.key() == p.key() || p.enemy(owner.id() as usize) == 0)
            },
            sim_world,
        )
    }
    #[cfg(test)]
    fn foundation_started(&mut self, _site: (Option<UnitHandle>, UnitHandle), _node: Option<crate::ids::TechNodeId>) {}
    fn goal_arg(&mut self, goal: GoalId, sim_world: &crate::World) -> bool {
        goal_obj::GoalOrder::read_for(self.owner, goal, sim_world).base.is_some_and(|base| base.b1c)
    }
    fn deposit(&mut self, unit: UnitHandle, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        LoadHost::deposit(self, unit, target, sim_world);
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}

impl crate::units::location::LocationHost for OpHost<'_> {
    fn start_location(
        &mut self,
        unit: UnitHandle,
        destination: super::super::location::EeUnitsLocationGoal,
        sim_world: &mut crate::World,
    ) {
        let command = super::super::cu_body::MovementCommand::Location(destination);
        #[cfg(not(test))]
        super::super::cu_body::CommandChange::Movement { unit: unit.into(), command }.run(self.owner, sim_world);
        #[cfg(test)]
        {
            let world = &mut *sim_world;
            command.request(&mut super::super::step::UnitStep::for_tick(world, unit))
        };
        super::super::world::WorldHost::action_changed(self, unit, sim_world);
    }
    fn unit_transformation(
        &mut self,
        unit: UnitHandle,
        sim_world: &crate::World,
    ) -> ee_base::math::types::GeTransformation {
        ee_base::math::types::GeTransformation {
            m: read_unit_for(self.owner, unit, |world, u| u.transform_in(world), sim_world),
        }
    }
    fn set_transformation(
        &mut self,
        unit: UnitHandle,
        t: &ee_base::math::types::GeTransformation,
        sim_world: &mut crate::World,
    ) {
        crate::units::uu_direct::with_game(self.owner, |g| g.set_transformation(Some(unit), t, sim_world));
    }
    fn goal_queue_len(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64 {
        goals::queue_len(unit, 0, sim_world).unwrap_or_default() as i64
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file().write_f32(value)
    }
    fn read_f32(&mut self, value: &mut f32) -> i32 {
        self.file().read_f32(value)
    }
}
