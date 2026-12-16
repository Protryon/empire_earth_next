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
    fn step(&mut self, op: u32, player: i32) -> i32 {
        use crate::screens::{editor_more_direct, editor_sefmx_direct, editor_seunx_direct};
        if op == crate::screens::editor_seplx::EE_SCREENS_SEPX_PLAYER_APPLY_CIV {
            let pl = crate::gamecpp::records::g_player(player as usize);
            crate::screens::civ_whole_ffi::apply_player_civilization(self.0, pl);
            return 0;
        }
        let mut i = [player, 0, 0, 0];
        editor_sefmx_direct::sepx(op, [0; 3])
            .or_else(|| editor_seunx_direct::sepx(op, &mut i))
            .or_else(|| editor_more_direct::sepx(op, &i))
            .unwrap_or_default()
    }

    fn stem(&self, index: usize) -> Vec<u8> {
        crate::screens::editor_seunx_direct::file_stem(index)
    }

    fn file(&self, player: i32) -> Vec<u8> {
        crate::civilization::profile::Text::File.read(self.0, crate::gamecpp::records::g_player(player as usize) as u64)
    }

    fn set_file(&mut self, player: i32, file: &[u8]) {
        crate::civilization::profile::Change::File(file)
            .apply(self.0, crate::gamecpp::records::g_player(player as usize) as u64);
    }
}

impl SeplHost for Host {
    fn civilizations(
        &mut self,
        owner: &dyn ee_sim::world::game_hooks::GameWorld,
    ) -> crate::screens::editor_players::civs::Catalog {
        crate::screens::editor_seplx::civ_catalog(self, &ee_sim::tech::civ::premade_civilizations_in(owner))
    }

    fn civilization(&mut self, player: u32) -> Vec<u8> {
        let mut file = Vec::new();
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_CIV_SELECT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                file = self.file(player as i32);
                0
            },
        );
        file
    }

    fn apply_civilization(&mut self, player: u32, file: Option<&[u8]>) -> bool {
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_CIV_APPLY,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| i32::from(crate::screens::editor_seplx::civ_apply(self, player as i32, file)),
        ) != 0
    }

    fn technology_lists(
        &mut self,
        request: crate::screens::editor_players::tech::Request,
    ) -> crate::screens::editor_players::tech::Lists {
        request.run()
    }

    fn player_changed(&mut self) {
        crate::screens::editor_form_ffi::player_changed();
    }

    fn player_name(&mut self, player: u32) -> Vec<u8> {
        let mut name = Vec::new();
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_NAME_TO_EDIT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::g_player(player as usize);
                name = crate::civilization::profile::Text::Name.read(self.0, player as u64);
                0
            },
        );
        name
    }

    fn set_player_name(&mut self, player: u32, name: &[u8]) {
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_NAME_FROM_EDIT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::g_player(player as usize);
                crate::civilization::profile::Change::Name(name).apply(self.0, player as u64);
                0
            },
        );
    }

    fn diplomacy_name(&mut self, player: u32) -> String {
        let mut name = String::new();
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_DIPLOMACY_NAME,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::g_player(player as usize);
                name = String::from_utf8_lossy(&crate::civilization::profile::Text::Name.read(self.0, player as u64))
                    .into_owned();
                0
            },
        );
        name
    }

    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
        use crate::screens::editor_players::{
            EE_SCREENS_SEPL_OP_PLAYER_GET, EE_SCREENS_SEPL_OP_PLAYER_SET, EE_SCREENS_SEPL_PV_AI,
            EE_SCREENS_SEPL_PV_CITIZENS,
        };
        if op == super::editor_players::EE_SCREENS_SEPL_OP_WORLD_SET
            && i[0] == super::editor_players::EE_SCREENS_SEPL_WORLD_POPULATION
        {
            crate::gamecpp::world::ee_gamecpp_world_set_count(
                self.0,
                crate::gamecpp::records::g_world() as *mut core::ffi::c_void,
                true,
                i[1] as u32,
            );
            return 0;
        }
        // Only the Players tab writes these values. Finish the owner's read before
        // activating a computer player, then read back via the usual editor path.
        let op = if op == EE_SCREENS_SEPL_OP_PLAYER_SET
            && (i[1] == EE_SCREENS_SEPL_PV_CITIZENS || (i[1] == EE_SCREENS_SEPL_PV_AI && i[2] == 0))
        {
            let computer = |world: &ee_sim::World| {
                let id = ee_sim::ids::PlayerId::from_index(i[0] as usize).expect("editor player slot");
                world.player(id).expect("editor computer player").objects.mComputerPlayer.raw() as u64
            };
            if i[1] == EE_SCREENS_SEPL_PV_CITIZENS {
                self.0.update(std::panic::Location::caller(), |world| {
                    let cp = computer(world);
                    ee_sim::cp::player_game::set_citizen_percentage_in(world, cp, i[3] as f32 * 0.01);
                });
            } else {
                let cp = self.0.inspect(std::panic::Location::caller(), computer);
                ee_sim::cp::player_game::set_active_in(self.0, cp, i[3] != 0);
            }
            EE_SCREENS_SEPL_OP_PLAYER_GET
        } else {
            op
        };
        crate::screens::editor_world::host(op, i, f, |i, f| {
            if op == crate::screens::editor_players::EE_SCREENS_SEPL_OP_APPLY_ENGINE {
                if (1..=16).contains(&i[0]) {
                    let cp = self.0.inspect(std::panic::Location::caller(), |world| {
                        let id = ee_sim::ids::PlayerId::from_index(i[0] as usize)?;
                        Some(world.player(id)?.objects.mComputerPlayer)
                    });
                    if let Some(cp) = cp.filter(|cp| !cp.is_null()) {
                        crate::ai_host::engine_set(self.0, cp.cast(), i[1] as u64);
                    }
                }
                0
            } else if op == crate::screens::editor_players::EE_SCREENS_SEPL_OP_SET_STANCE {
                crate::gamecpp::world::ee_gamecpp_world_set_stance(
                    self.0,
                    crate::gamecpp::records::g_world(),
                    i[0] as u32,
                    i[1],
                    i[2],
                );
                0
            } else {
                crate::screens::editor_direct::sepl(Some(self.0), op, p, i, f)
            }
        })
    }
}

pub(crate) fn create(form: usize, index: &mut u32) -> std::sync::Arc<Tab> {
    let (model, owner, _) = crate::screens::editor_form_ffi::building_tab(form);
    let mut host = Host(owner);
    let players = Players::new(&mut host, index, model, owner);
    std::sync::Arc::new(Tab { players, host })
}
