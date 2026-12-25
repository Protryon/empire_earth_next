use super::*;
use crate::units::uc_body::game::Game;

impl UcCreateRust for crate::units::uc_body::game::SessionGame<'_> {
    fn prepare_launch(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        prefer_turret: bool,
        sim_world: &mut crate::World,
    ) -> LaunchSource {
        use std::ops::ControlFlow::{Break, Continue};
        enum Mount {
            Turret(TurretLaunch),
            Weapon(Shot, crate::units::host_fwd::UnitModel, FormulaTrace),
        }
        // A mounted shot is a pure lookup. The ordinary path publishes
        // any pending outputs before reading the model's weapon chain.
        let source = sim_world.prepare_update(|world| {
            let model = crate::units::host_fwd::UnitModel::linked(world, world.units().get_by_handle(unit));
            let trace = FormulaTrace::for_session(&world.shared);
            if prefer_turret {
                let mounts = model.graphics.weapons(model.handle, model.animation);
                if let Some(part) = mounts.turret_for(model.weapon_tag) {
                    let (location, scale, yaw) = TurretLaunch::read(world, unit, part as usize);
                    let chain = mounts.chain(model.weapon_tag, model.frame);
                    return Break(Mount::Turret(TurretLaunch { chain, location, scale, yaw, trace }));
                }
            }
            Continue(move |world: &mut crate::World| {
                let shot = crate::units::step::UnitStep::for_tick(world, unit).shot(class);
                Mount::Weapon(shot, model, trace)
            })
        });
        match source {
            Mount::Turret(turret) => turret.into_source(),
            Mount::Weapon(shot, model, trace) => {
                let mounts = model.graphics.weapons(model.handle, model.animation);
                shot.prepare(mounts.len(), trace, |index| mounts.chain(index, model.frame))
            }
        }
    }
}

impl FarmHost for crate::units::uc_body::game::SessionGame<'_> {
    fn block_takes(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        at: [i32; 2],
        size: i32,
        sim_world: &crate::World,
    ) -> bool {
        crate::units::uu_ffi::block_takes_in(self.records.owner, player, unit_type, at, [size; 2], sim_world)
    }
}
pub(crate) fn replant(
    owner: &dyn crate::world::game_hooks::GameWorld,
    plot: FarmPlot,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) {
    plant_grid(&mut Game::for_owner(owner), player, plot, sim_world);
}
