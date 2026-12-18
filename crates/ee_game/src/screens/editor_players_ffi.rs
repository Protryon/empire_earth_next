//! Live host for the Players tab. The group owns the tab and its model.

use crate::screens::editor_players::{Players, SeplHost};

#[derive(Clone, Copy)]
pub(crate) struct Host(&'static crate::sim_world::WorldCell);

pub(crate) struct Tab {
    pub players: Players,
    pub host: Host,
}

use crate::screens::editor_seplx::CivHost;

impl CivHost for Host {
    fn step(&mut self, op: u32, player: i32, sim_world: &mut ee_sim::World) -> i32 {
        use crate::screens::{editor_more_direct, editor_sefmx_direct, editor_seunx_direct};
        if op == crate::screens::editor_seplx::EE_SCREENS_SEPX_PLAYER_APPLY_CIV {
            let pl = crate::gamecpp::records::player_at(&sim_world.shared, player as usize);
            crate::screens::civ_whole_ffi::apply_player_civilization(self.0, pl, sim_world);
            return 0;
        }
        let mut i = [player, 0, 0, 0];
        editor_sefmx_direct::sepx(op, [0; 3], sim_world)
            .or_else(|| editor_seunx_direct::sepx(op, &mut i, sim_world))
            .or_else(|| editor_more_direct::sepx(op, &i, sim_world))
            .unwrap_or_default()
    }

    fn stem(&self, index: usize) -> Vec<u8> {
        crate::screens::editor_seunx_direct::file_stem(index)
    }

    fn file(&self, player: i32, sim_world: &ee_sim::World) -> Vec<u8> {
        crate::civilization::profile::Text::File
            .read(crate::gamecpp::records::player_at(&sim_world.shared, player as usize) as u64, sim_world)
    }

    fn set_file(&mut self, player: i32, file: &[u8], sim_world: &mut ee_sim::World) {
        crate::civilization::profile::Change::File(file)
            .apply(crate::gamecpp::records::player_at(&sim_world.shared, player as usize) as u64, sim_world);
    }
}

impl SeplHost for Host {
    fn civilizations(
        &mut self,
        _owner: &dyn ee_sim::world::game_hooks::GameWorld,
        sim_world: &mut ee_sim::World,
    ) -> crate::screens::editor_players::civs::Catalog {
        let tables = sim_world.tech().civ_tables().clone();
        crate::screens::editor_seplx::civ_catalog(self, tables.premade_civilizations(), sim_world)
    }

    fn civilization(&mut self, player: u32, sim_world: &ee_sim::World) -> Vec<u8> {
        let mut file = Vec::new();
        crate::screens::editor_world::host(
            crate::sim_world::WorldScope::outputs(sim_world),
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_CIV_SELECT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                file = self.file(player as i32, sim_world);
                0
            },
        );
        file
    }

    fn apply_civilization(&mut self, player: u32, file: Option<&[u8]>, sim_world: &mut ee_sim::World) -> bool {
        crate::screens::editor_world::host(
            crate::sim_world::WorldScope::outputs(sim_world),
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_CIV_APPLY,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| i32::from(crate::screens::editor_seplx::civ_apply(self, player as i32, file, sim_world)),
        ) != 0
    }

    fn technology_lists(
        &mut self,
        request: crate::screens::editor_players::tech::Request,
        sim_world: &mut ee_sim::World,
    ) -> crate::screens::editor_players::tech::Lists {
        request.run(sim_world)
    }

    fn player_changed(&mut self, sim_world: &mut ee_sim::World) {
        crate::screens::editor_form_ffi::player_changed(sim_world);
    }

    fn player_name(&mut self, player: u32, sim_world: &ee_sim::World) -> Vec<u8> {
        let mut name = Vec::new();
        crate::screens::editor_world::host(
            crate::sim_world::WorldScope::outputs(sim_world),
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_NAME_TO_EDIT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::player_at(&sim_world.shared, player as usize);
                name = crate::civilization::profile::Text::Name.read(player as u64, sim_world);
                0
            },
        );
        name
    }

    fn set_player_name(&mut self, player: u32, name: &[u8], sim_world: &mut ee_sim::World) {
        crate::screens::editor_world::host(
            crate::sim_world::WorldScope::outputs(sim_world),
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_NAME_FROM_EDIT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::player_at(&sim_world.shared, player as usize);
                crate::civilization::profile::Change::Name(name).apply(player as u64, sim_world);
                0
            },
        );
    }

    fn diplomacy_name(&mut self, player: u32, sim_world: &ee_sim::World) -> String {
        let mut name = String::new();
        crate::screens::editor_world::host(
            crate::sim_world::WorldScope::outputs(sim_world),
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_DIPLOMACY_NAME,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::player_at(&sim_world.shared, player as usize);
                name =
                    String::from_utf8_lossy(&crate::civilization::profile::Text::Name.read(player as u64, sim_world))
                        .into_owned();
                0
            },
        );
        name
    }

    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4], sim_world: &mut ee_sim::World) -> i32 {
        use crate::screens::editor_players::{
            EE_SCREENS_SEPL_OP_PLAYER_GET, EE_SCREENS_SEPL_OP_PLAYER_SET, EE_SCREENS_SEPL_PV_AI,
            EE_SCREENS_SEPL_PV_CITIZENS,
        };
        if op == super::editor_players::EE_SCREENS_SEPL_OP_WORLD_SET
            && i[0] == super::editor_players::EE_SCREENS_SEPL_WORLD_POPULATION
        {
            crate::gamecpp::world::ee_gamecpp_world_set_count(
                self.0,
                crate::gamecpp::records::world_handle(&sim_world.shared) as *mut core::ffi::c_void,
                true,
                i[1] as u32,
                sim_world,
            );
            return 0;
        }
        // Resolve the editor slot and edit its computer state together,
        // then read back through the usual editor path.
        let op = if op == EE_SCREENS_SEPL_OP_PLAYER_SET
            && (i[1] == EE_SCREENS_SEPL_PV_CITIZENS || (i[1] == EE_SCREENS_SEPL_PV_AI && i[2] == 0))
        {
            ({
                let world = &mut *sim_world;
                let id = ee_sim::ids::PlayerId::from_index(i[0] as usize).expect("editor player slot");
                let cp = world.player(id).expect("editor computer player").objects.mComputerPlayer.raw() as u64;
                if i[1] == EE_SCREENS_SEPL_PV_CITIZENS {
                    ee_sim::cp::player_game::set_citizen_percentage_in(world, cp, i[3] as f32 * 0.01);
                } else {
                    ee_sim::cp::player_ops::set_active_in(world, cp, i[3] != 0);
                }
            });
            EE_SCREENS_SEPL_OP_PLAYER_GET
        } else {
            op
        };
        crate::screens::editor_world::host(crate::sim_world::WorldScope::outputs(sim_world), op, i, f, |i, f| {
            if op == crate::screens::editor_players::EE_SCREENS_SEPL_OP_APPLY_ENGINE {
                if (1..=16).contains(&i[0]) {
                    let cp = (|world: &ee_sim::World| {
                        let id = ee_sim::ids::PlayerId::from_index(i[0] as usize)?;
                        Some(world.player(id)?.objects.mComputerPlayer)
                    })(sim_world);
                    if let Some(cp) = cp.filter(|cp| !cp.is_null()) {
                        crate::ai_host::engine_set(self.0, cp.cast(), i[1] as u64, sim_world);
                    }
                }
                0
            } else if op == crate::screens::editor_players::EE_SCREENS_SEPL_OP_SET_STANCE {
                crate::gamecpp::world::ee_gamecpp_world_set_stance(self.0, i[0] as u32, i[1], i[2], sim_world);
                0
            } else {
                crate::screens::editor_direct::sepl(Some(self.0), op, p, i, f, sim_world)
            }
        })
    }
}

pub(crate) fn create(form: usize, index: &mut u32, sim_world: &mut ee_sim::World) -> std::sync::Arc<Tab> {
    let (model, owner, _) = crate::screens::editor_form_ffi::building_tab(form);
    let mut host = Host(owner);
    let players = Players::new(&mut host, index, model, owner, sim_world);
    std::sync::Arc::new(Tab { players, host })
}
