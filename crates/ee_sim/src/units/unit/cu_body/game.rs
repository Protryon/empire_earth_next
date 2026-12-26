use super::*;

/// Complex unit operations always run against the initiating session.
pub struct Game<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
}

impl<'a> Game<'a> {
    pub fn for_owner(owner: &'a dyn crate::world::game_hooks::GameWorld) -> Self {
        Self { owner }
    }
}

impl crate::units::cu_cargo::CuCargoHost for Game<'_> {
    fn find_placement(
        &mut self,
        p: &crate::units::uc_produce::FindPlacement,
        m: &mut [[f32; 4]; 4],
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_ffi::find_placement_of_in(self.world_owner(), p, m, sim_world)
    }
}

impl CuHost for Game<'_> {
    fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.owner
    }

    fn pm_set_location(&mut self, unit: Option<UnitHandle>, m: &[[f32; 4]; 4], sim_world: &mut crate::World) -> bool {
        crate::units::uc_body::EditTarget::Direct(unit).set_transform_in(self.world_owner(), *m, sim_world).is_some()
    }

    fn set_unit_transformation(
        &mut self,
        _unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        m: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) {
        crate::units::u12a_small::set_transformation(self, target, m, true, sim_world);
    }

    fn ballistic_pitch(&mut self, unit: Option<UnitHandle>, to: [f32; 3], sim_world: &crate::World) -> bool {
        let (from, stats) = crate::units::rec::with_unit_in(
            self.world_owner(),
            unit,
            |u| {
                let m = &u.physical_model.location.m;
                ([m[0][3], m[1][3], m[2][3]], u.unit.stats)
            },
            sim_world,
        )
        .unwrap_or_default();
        crate::units::uu_fill::ballistic_pitch(
            &mut crate::units::uu_line::game::Game::for_owner(self.world_owner()),
            unit,
            stats,
            from,
            to,
            sim_world,
        )
        .0
    }

    fn line_blocked(&mut self, unit: Option<UnitHandle>, x: i64, y: i64, sim_world: &crate::World) -> bool {
        use crate::units::uu_direct::{line_blocked_in, LineOrigin};
        line_blocked_in(self.world_owner(), LineOrigin::Unit(unit), [x as i32, y as i32], sim_world)
    }

    fn unload_cargo_at(
        &mut self,
        unit: Option<UnitHandle>,
        index: i64,
        location: &[[f32; 4]; 4],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        crate::units::cu_cargo::unload_cargo_at(self, unit, index as u32 as i64, location, sim_world)
    }

    fn line_from_blocked(&mut self, units: [Option<UnitHandle>; 2], sim_world: &crate::World) -> bool {
        crate::units::uu_line::line_blocked_for(self.world_owner(), units[1], units[0], sim_world)
    }
}

/// Safe typed `UnloadCargoAt(index, location)` entry point.
pub fn unload_cargo_at_matrix(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    index: i64,
    location: &[[f32; 4]; 4],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    crate::units::cu_cargo::unload_cargo_at(&mut Game { owner }, unit, index as u32 as i64, location, sim_world)
}

/// Safe typed `UnloadCargoByID(id, location)` entry point.
pub fn unload_cargo_by_id_matrix(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    id: i64,
    location: &[[f32; 4]; 4],
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    crate::units::cu_world::unload_cargo_by_id(&mut Game { owner }, unit, id, location, sim_world)
}

/// Removing the built flag does not update sight or send local input.
pub fn clear_built(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    Completion { part: unit, phase: PartPhase::Clear, update_sight: false }.run(owner, None, sim_world);
}

/// The creation or launch visual can replace the complex link. Resolve
/// that link when starting completion, then follow the built parts list.
pub(crate) fn complete_spawned(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    Completion { part: unit, phase: PartPhase::ResolveComplex, update_sight: false }.run(owner, None, sim_world);
}

pub(crate) fn complete_building(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    update_sight: bool,
    sim_world: &mut crate::World,
) {
    Completion { part: unit, phase: PartPhase::Inspect, update_sight }.run(owner, None, sim_world);
}

/// Research may change the unit. Start the completed
/// parts walk against the live building after research has returned.
pub(in crate::units) fn complete_researched(
    owner: &dyn crate::world::game_hooks::GameWorld,
    site: (Option<PlayerHandle>, Option<UnitHandle>),
    sim_world: &mut crate::World,
) {
    Completion { part: site.1, phase: PartPhase::Inspect, update_sight: true }.run(owner, Some(site), sim_world);
}

pub fn set_built(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    built: bool,
    update_sight: bool,
    sim_world: &mut crate::World,
) {
    if built {
        complete_building(owner, unit, update_sight, sim_world);
    } else {
        clear_built(owner, unit, sim_world);
    }
}
