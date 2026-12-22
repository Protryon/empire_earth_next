//! Live host for the Players tab. The group owns the tab and its model.

use crate::editor::editor_players::*;
use crate::editor::editor_seplx::CivHost;
use crate::editor::editor_tech as records;
use crate::editor::editor_world::{traced, EditorWorld};
use crate::gamecpp::global_objects::{with_world_fields_mut, with_world_options, world_fields, world_rts};
use crate::gamecpp::records::player_at;
use ee_sim::ids::PlayerHandle;
use ee_sim::records::EeWorldFields;
use ee_sim::world::view::ArenaView;

#[derive(Clone, Copy)]
pub(crate) struct Host(&'static crate::sim_world::WorldCell);

pub(crate) struct Tab {
    pub players: Players,
    pub host: Host,
}

impl CivHost for Host {
    fn custom_files(&mut self) -> Vec<Vec<u8>> {
        use ee_base::fs::path_obj::{FsNameList, FsPath};
        let mut names = FsNameList::new();
        let _ = FsPath::startup_directory_path(br"Users\default\Civilizations\").list_into(c"*.civ", &mut names);
        let stem = |name: &[u8]| name[..name.len().saturating_sub(4)].to_vec();
        names.names().iter().map(|name| stem(name.as_bytes())).collect()
    }

    fn file(&self, player: u32, sim_world: &ee_sim::World) -> Vec<u8> {
        crate::civilization::profile::Text::File.read(player_at(&sim_world.shared, player as usize) as u64, sim_world)
    }

    fn set_file(&mut self, player: u32, file: &[u8], sim_world: &mut ee_sim::World) {
        crate::civilization::profile::Change::File(file)
            .apply(player_at(&sim_world.shared, player as usize) as u64, sim_world);
    }

    fn apply_file(&mut self, player: u32, sim_world: &mut ee_sim::World) {
        let player = player_at(&sim_world.shared, player as usize);
        crate::civilization::civ_whole_ffi::apply_player_civilization(self.0, player, sim_world);
    }
}

/// The player's own name.
fn name(player: u32, sim_world: &ee_sim::World) -> Vec<u8> {
    crate::civilization::profile::Text::Name.read(player_at(&sim_world.shared, player as usize) as u64, sim_world)
}

/// The world's players, or the default while the editor is made without a live world.
fn players<R: Default>(world: &ee_sim::World, read: impl FnOnce(&ArenaView<'_>) -> R) -> R {
    ee_sim::world::WorldView::from_world(world).map(|view| read(&view)).unwrap_or_default()
}

/// Read one of a player's values (`EE_SCREENS_SEPL_PV_*` in the trace, `extra` telling apart its parts).
fn read<R: crate::editor::editor_world::Traced>(
    world: &ee_sim::World,
    player: u32,
    (value, extra): (i32, usize),
    run: impl FnOnce(&ee_sim::World) -> R,
) -> R {
    traced(world, EE_SCREENS_SEPL_OP_PLAYER_GET, [player as i32, value, extra as i32, 0], run)
}

/// Change one of a player's values to `to`. `run` returns the value as it stands afterwards, for the trace.
fn change<R: crate::editor::editor_world::Traced>(
    world: &mut ee_sim::World,
    player: u32,
    (value, extra, to): (i32, usize, i32),
    run: impl FnOnce(&mut ee_sim::World) -> R,
) {
    traced(world, EE_SCREENS_SEPL_OP_PLAYER_SET, [player as i32, value, extra as i32, to], run);
}

/// The player's AI, when it has one.
fn computer(player: u32, sim_world: &ee_sim::World) -> Option<ee_sim::ai::CpHandle> {
    let id = ee_sim::ids::PlayerId::from_index(player as usize)?;
    sim_world.player(id).and_then(ee_sim::ai::CpHandle::for_player)
}

fn set_world(world: &ee_sim::World, what: i32, to: i32, run: impl FnOnce(&ee_sim::World)) {
    traced(world, EE_SCREENS_SEPL_OP_WORLD_SET, [what, to, 0, 0], run);
}

fn world_rule(fields: &mut EeWorldFields, rule: Rule) -> &mut bool {
    match rule {
        Rule::Victory => &mut fields.mVictoryEnabled,
        Rule::TeamsLocked => &mut fields.mTeamsLocked,
        Rule::Cheats => &mut fields.mCheatsEnabled,
        Rule::UnitImprovements => &mut fields.mUnitImprovementsAllowed,
        Rule::Carbon => &mut fields.mUsingCarbon,
    }
}

impl PlayersHost for Host {
    fn civilizations(
        &mut self,
        _owner: &dyn ee_sim::world::game_hooks::GameWorld,
        sim_world: &mut ee_sim::World,
    ) -> civs::Catalog {
        let tables = sim_world.tech().civ_tables().clone();
        crate::editor::editor_seplx::civ_catalog(self, tables.premade_civilizations())
    }

    fn civilization(&mut self, player: u32, sim_world: &ee_sim::World) -> Vec<u8> {
        traced(sim_world, EE_SCREENS_SEPL_OP_CIV_SELECT, [player as i32, 0, 0, 0], |world| self.file(player, world))
    }

    fn apply_civilization(&mut self, player: u32, file: Option<&[u8]>, sim_world: &mut ee_sim::World) -> bool {
        traced(sim_world, EE_SCREENS_SEPL_OP_CIV_APPLY, [player as i32, 0, 0, 0], |world| {
            crate::editor::editor_seplx::civ_apply(self, player, file, world)
        })
    }

    fn engine_count(&mut self) -> u32 {
        crate::cp_engine::ee_cp_engine_choice_count() as u32
    }

    fn player_changed(&mut self, sim_world: &mut ee_sim::World) {
        crate::editor::editor_form_ffi::player_changed(sim_world);
    }

    fn collect_technologies(&mut self, sim_world: &mut ee_sim::World) {
        traced(sim_world, EE_SCREENS_SEPL_OP_TECH_TYPES, [0; 4], crate::editor::editor_seplx::collect_techs);
    }

    fn technology_lists(&mut self, request: tech::Request, sim_world: &mut ee_sim::World) -> tech::Lists {
        request.run(sim_world)
    }

    fn player_name(&mut self, player: u32, sim_world: &ee_sim::World) -> Vec<u8> {
        traced(sim_world, EE_SCREENS_SEPL_OP_NAME_TO_EDIT, [player as i32, 0, 0, 0], |world| name(player, world))
    }

    fn set_player_name(&mut self, player: u32, name: &[u8], sim_world: &mut ee_sim::World) {
        traced(sim_world, EE_SCREENS_SEPL_OP_NAME_FROM_EDIT, [player as i32, 0, 0, 0], |world| {
            let player = player_at(&world.shared, player as usize);
            crate::civilization::profile::Change::Name(name).apply(player as u64, world);
        });
    }

    fn diplomacy_name(&mut self, player: u32, sim_world: &ee_sim::World) -> String {
        traced(sim_world, EE_SCREENS_SEPL_OP_DIPLOMACY_NAME, [player as i32, 0, 0, 0], |world| {
            String::from_utf8_lossy(&name(player, world)).into_owned()
        })
    }

    fn num_players(&mut self, sim_world: &ee_sim::World) -> u32 {
        traced(sim_world, EE_SCREENS_SEPL_OP_NUM_PLAYERS, [0; 4], |world| {
            players(world, |w| EditorWorld::num_players(w) as u32)
        })
    }

    fn max_players(&mut self, sim_world: &ee_sim::World) -> u32 {
        traced(sim_world, EE_SCREENS_SEPL_OP_MAX_PLAYERS, [0; 4], |world| {
            world_fields(&world.shared).mMaxPlayers as u32
        })
    }

    fn player_exists(&mut self, player: u32, sim_world: &ee_sim::World) -> bool {
        traced(sim_world, EE_SCREENS_SEPL_OP_PLAYER_EXISTS, [player as i32, 0, 0, 0], |world| {
            players(world, |w| EditorWorld::player(w, player as usize).is_some())
        })
    }

    fn is_computer(&mut self, player: u32, sim_world: &ee_sim::World) -> bool {
        traced(sim_world, EE_SCREENS_SEPL_OP_IS_COMPUTER, [player as i32, 0, 0, 0], |world| {
            players(world, |w| EditorWorld::is_computer(w, player as usize))
        })
    }

    fn player_id(&mut self, player: u32, sim_world: &ee_sim::World) -> u32 {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_ID, 0), |world| {
            players(world, |w| EditorWorld::player_id(w, player as usize))
        })
    }

    fn is_enemy(&mut self, player: u32, other: u32, sim_world: &ee_sim::World) -> bool {
        let enemy = traced(sim_world, EE_SCREENS_SEPL_OP_ENEMY, [player as i32, other as i32, 0, 0], |world| {
            players(world, |w| EditorWorld::enemy(w, player as usize, other as usize))
        });
        enemy != 0
    }

    fn set_enemy(&mut self, player: u32, other: u32, enemy: bool, sim_world: &mut ee_sim::World) {
        let stance = i32::from(enemy);
        traced(sim_world, EE_SCREENS_SEPL_OP_SET_STANCE, [player as i32, other as i32, stance, 0], |world| {
            crate::gamecpp::world::set_stance(self.0, player, other as i32, stance, world);
        });
    }

    fn post_player_count(&mut self, count: u32, sim_world: &mut ee_sim::World) {
        let kind = crate::editor::editor_whole::SewKind::PlayerCount { count };
        let action = crate::gamecpp::editor_actions_host::sea_new(kind, sim_world);
        crate::commands::runtime::post(action);
        crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
    }

    fn resource_caps(&mut self, player: u32, sim_world: &ee_sim::World) -> [i32; CAPPED_RESOURCES] {
        std::array::from_fn(|column| {
            read(sim_world, player, (EE_SCREENS_SEPL_PV_CAP, column + 2), |world| {
                records::resource_cap(player, column, world)
            })
        })
    }

    fn set_resource_caps(&mut self, player: u32, caps: [i32; CAPPED_RESOURCES], sim_world: &mut ee_sim::World) {
        for cap in caps.into_iter().enumerate() {
            change(sim_world, player, (EE_SCREENS_SEPL_PV_CAP, cap.0 + 2, cap.1), |world| {
                records::set_resource_cap(player, cap, world)
            });
        }
    }

    fn current_epoch(&mut self, player: u32, sim_world: &ee_sim::World) -> u32 {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_CURRENT_EPOCH, 0), |world| records::epochs(player, world).current)
    }

    fn end_epoch(&mut self, player: u32, sim_world: &ee_sim::World) -> u32 {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_END_EPOCH, 0), |world| records::epochs(player, world).end)
    }

    fn set_epochs(&mut self, player: u32, epochs: std::ops::RangeInclusive<u32>, sim_world: &mut ee_sim::World) {
        let args = [player as i32, *epochs.start() as i32, *epochs.end() as i32, 0];
        traced(sim_world, EE_SCREENS_SEPL_OP_EPOCH_RANGE, args, |world| {
            records::set_epochs(self.0, player, epochs, world);
        });
    }

    fn shared_los(&mut self, player: u32, sim_world: &ee_sim::World) -> bool {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_SHARED_LOS, 0), |world| records::shared_los(player, world))
    }

    fn set_shared_los(&mut self, player: u32, shared: bool, sim_world: &mut ee_sim::World) {
        change(sim_world, player, (EE_SCREENS_SEPL_PV_SHARED_LOS, 0, i32::from(shared)), |world| {
            let handle = player_at(&world.shared, player as usize) as u64;
            let owner = crate::editor::editor_form_ffi::editor_owner(0)
                .or_else(|| crate::ui_runtime::ui_objects::ui().map(|ui| ui.owner));
            let refs = owner
                .filter(|_| handle != 0)
                .and_then(|o| ee_sim::units::player::refs_of(o, PlayerHandle::from_u64(handle)));
            if let Some(refs) = refs {
                ee_sim::units::player_diplomacy::set_shared_los(&refs, shared, world);
            }
            records::shared_los(player, world)
        });
    }

    fn apply_color(&mut self, player: u32, color: u32, sim_world: &mut ee_sim::World) -> bool {
        traced(sim_world, EE_SCREENS_SEPL_OP_APPLY_COLOR, [player as i32, color as i32, 0, 0], |world| {
            let rgb = crate::gamecpp::database::data().player_color(color as usize, 0);
            let player = player_at(&world.shared, player as usize);
            if player == 0 {
                return false;
            }
            crate::gamecpp::records::with_player_mut(
                player,
                |p| {
                    let pl = &mut p.objects;
                    let changed = [pl.mColor.red, pl.mColor.green, pl.mColor.blue] != rgb;
                    ee_sim::units::player_rest::set_player_color(&mut pl.mColor, &mut pl.mShadeColor, rgb);
                    changed
                },
                world,
            )
        })
    }

    fn option_color(&mut self, player: u32, sim_world: &ee_sim::World) -> u32 {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_OPTIONS_COLOR, 0), |world| {
            with_world_options(&world.shared, |o| o.player_mut(player as i32).map_or(0, |p| p.mColor))
        })
    }

    fn set_option_color(&mut self, player: u32, color: u32, sim_world: &mut ee_sim::World) {
        change(sim_world, player, (EE_SCREENS_SEPL_PV_OPTIONS_COLOR, 0, color as i32), |world| {
            with_world_options(&world.shared, |options| {
                options.player_mut(player as i32).map_or(0, |p| {
                    p.mColor = color;
                    color
                })
            })
        });
    }

    fn option_cpu_only(&mut self, player: u32, sim_world: &ee_sim::World) -> bool {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_OPTIONS_CPU, 0), |world| {
            with_world_options(&world.shared, |o| o.player_mut(player as i32).is_some_and(|p| p.mB36))
        })
    }

    fn set_option_cpu_only(&mut self, player: u32, cpu_only: bool, sim_world: &mut ee_sim::World) {
        change(sim_world, player, (EE_SCREENS_SEPL_PV_OPTIONS_CPU, 0, i32::from(cpu_only)), |world| {
            with_world_options(&world.shared, |options| {
                options.player_mut(player as i32).is_some_and(|p| {
                    p.mB36 = cpu_only;
                    cpu_only
                })
            })
        });
    }

    fn option_engine(&mut self, player: u32, sim_world: &ee_sim::World) -> u32 {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_OPTIONS_ENGINE, 0), |world| {
            with_world_options(&world.shared, |options| {
                options.player_mut(player.clamp(1, 16) as i32).expect("clamped editor player").mEngine
            })
        })
    }

    fn set_option_engine(&mut self, player: u32, engine: u32, sim_world: &mut ee_sim::World) {
        change(sim_world, player, (EE_SCREENS_SEPL_PV_OPTIONS_ENGINE, 0, engine as i32), |world| {
            with_world_options(&world.shared, |options| {
                options.player_mut(player.clamp(1, 16) as i32).expect("clamped editor player").mEngine = engine;
            });
            engine
        });
    }

    fn ai_flags(&mut self, player: u32, sim_world: &ee_sim::World) -> [bool; EE_SCREENS_SEPL_AI_COUNT] {
        std::array::from_fn(|flag| {
            read(sim_world, player, (EE_SCREENS_SEPL_PV_AI, flag), |world| records::ai_flag(player, flag, world))
        })
    }

    fn set_ai_flags(&mut self, player: u32, flags: [bool; EE_SCREENS_SEPL_AI_COUNT], sim_world: &mut ee_sim::World) {
        let [active, ..] = flags;
        if let Some(cp) = computer(player, sim_world) {
            ee_sim::cp::player_ops::set_active_in(sim_world, cp.player_handle(), active);
        }
        // The trace has the first flag as a read.
        let args = [player as i32, EE_SCREENS_SEPL_PV_AI, 0, i32::from(active)];
        traced(&*sim_world, EE_SCREENS_SEPL_OP_PLAYER_GET, args, |world| records::ai_flag(player, 0, world));
        for (flag, on) in flags.into_iter().enumerate().skip(1) {
            change(sim_world, player, (EE_SCREENS_SEPL_PV_AI, flag, i32::from(on)), |world| {
                records::set_ai_flag(player, flag, on, world);
                records::ai_flag(player, flag, world)
            });
        }
    }

    fn citizens(&mut self, player: u32, sim_world: &ee_sim::World) -> f32 {
        read(sim_world, player, (EE_SCREENS_SEPL_PV_CITIZENS, 0), |world| records::citizens(player, world))
    }

    fn set_citizens(&mut self, player: u32, percent: i32, sim_world: &mut ee_sim::World) {
        if let Some(cp) = computer(player, sim_world) {
            ee_sim::cp::player_game::set_citizen_percentage_in(sim_world, cp.player_handle(), percent as f32 * 0.01);
        }
        // Another read in the trace.
        let args = [player as i32, EE_SCREENS_SEPL_PV_CITIZENS, 0, percent];
        traced(&*sim_world, EE_SCREENS_SEPL_OP_PLAYER_GET, args, |world| records::citizens(player, world));
    }

    fn apply_engine(&mut self, player: u32, engine: u32, sim_world: &mut ee_sim::World) {
        if !(1..=16).contains(&player) {
            return;
        }
        if let Some(cp) = computer(player, sim_world) {
            crate::ai_host::engine_set(self.0, cp, u64::from(engine), sim_world);
        }
    }

    fn unit_limits(&mut self, sim_world: &ee_sim::World) -> UnitLimits {
        use crate::gamecpp::options::{option_rules, rule_long};
        traced(sim_world, EE_SCREENS_SEPL_OP_UNIT_LIMIT_RULES, [0; 4], |_| {
            let rules = option_rules();
            UnitLimits {
                min: rule_long(&rules.unit_limit_minimum) as i32,
                max: rule_long(&rules.unit_limit_maximum) as i32,
                default: rule_long(&rules.unit_limit_default) as i32,
            }
        })
    }

    fn population_limit(&mut self, sim_world: &ee_sim::World) -> i32 {
        traced(sim_world, EE_SCREENS_SEPL_OP_WORLD_GET, [EE_SCREENS_SEPL_WORLD_POPULATION, 0, 0, 0], |world| {
            world_rts(&world.shared).mPopulationLimit
        })
    }

    fn set_population_limit(&mut self, limit: i32, sim_world: &mut ee_sim::World) {
        crate::gamecpp::world::set_population_limit(self.0, limit as u32, sim_world);
    }

    fn wonders_to_win(&mut self, sim_world: &ee_sim::World) -> i32 {
        traced(sim_world, EE_SCREENS_SEPL_OP_WORLD_GET, [EE_SCREENS_SEPL_WORLD_WONDERS, 0, 0, 0], |world| {
            world_fields(&world.shared).mNumberOfWondersToWin as i32
        })
    }

    fn set_wonders_to_win(&mut self, wonders: i32, sim_world: &mut ee_sim::World) {
        set_world(sim_world, EE_SCREENS_SEPL_WORLD_WONDERS, wonders, |world| {
            with_world_fields_mut(&world.shared, |f| f.mNumberOfWondersToWin = wonders as u32);
        });
    }

    fn rule(&mut self, rule: Rule, sim_world: &ee_sim::World) -> bool {
        let what = EE_SCREENS_SEPL_WORLD_VICTORY + rule as i32;
        traced(sim_world, EE_SCREENS_SEPL_OP_WORLD_GET, [what, 0, 0, 0], |world| {
            *world_rule(&mut world_fields(&world.shared), rule)
        })
    }

    fn set_rule(&mut self, rule: Rule, on: bool, sim_world: &mut ee_sim::World) {
        set_world(sim_world, EE_SCREENS_SEPL_WORLD_VICTORY + rule as i32, i32::from(on), |world| {
            with_world_fields_mut(&world.shared, |f| *world_rule(f, rule) = on);
        });
    }

    fn set_option_unit_limit(&mut self, limit: i32, sim_world: &mut ee_sim::World) {
        set_world(sim_world, EE_SCREENS_SEPL_WORLD_OPT_UNIT_LIMIT, limit, |world| {
            with_world_options(&world.shared, |o| o.fields_mut().mUnitLimit = limit as u32);
        });
    }

    fn set_option_wonders(&mut self, wonders: i32, sim_world: &mut ee_sim::World) {
        set_world(sim_world, EE_SCREENS_SEPL_WORLD_OPT_WONDERS, wonders, |world| {
            with_world_options(&world.shared, |o| o.fields_mut().mWondersForVictory = wonders as u32);
        });
    }

    fn set_option_rule(&mut self, rule: Rule, on: bool, sim_world: &mut ee_sim::World) {
        set_world(sim_world, EE_SCREENS_SEPL_WORLD_OPT_VICTORY + rule as i32, i32::from(on), |world| {
            with_world_options(&world.shared, |options| {
                let options = options.fields_mut();
                match rule {
                    Rule::Victory => options.mVictory = on,
                    Rule::TeamsLocked => options.mLockTeams = on,
                    Rule::Cheats => options.mCheatCodes = on,
                    Rule::UnitImprovements | Rule::Carbon => {}
                }
            });
        });
    }

    fn post_job(&mut self, job: PlayerJob, player: u32, sim_world: &mut ee_sim::World) {
        use crate::editor::editor_selt::LoadJob;
        let (number, full) = match job {
            PlayerJob::LoadEpochs => (406, false),
            PlayerJob::ReloadTechTree { full } => (403, full),
            PlayerJob::UnloadEpochs => (407, false),
        };
        let args = [number, player as i32, i32::from(full), 0];
        traced(sim_world, EE_SCREENS_SEPL_OP_LOAD_THREAD, args, |world| {
            let count = || records::epochs(player, world).start;
            let job = match job {
                PlayerJob::LoadEpochs => LoadJob::LoadEpochs { player, count: count() },
                PlayerJob::ReloadTechTree { full } => LoadJob::ReloadTech { player, full },
                PlayerJob::UnloadEpochs => LoadJob::UnloadEpochs { player, count: count() },
            };
            crate::editor::editor_selt_direct::post_editor(job, world);
        });
    }

    fn redraw_minimap(&mut self, sim_world: &mut ee_sim::World) {
        if sim_world.minimap.installed() {
            crate::gamecpp::minimap::ee_gamecpp_minimap_redraw(sim_world);
        }
    }

    fn recolor_minimap(&mut self, sim_world: &mut ee_sim::World) {
        crate::gamecpp::minimap::ee_gamecpp_minimap_recolor(sim_world);
    }
}

pub(crate) fn create(form: usize, index: &mut u32, sim_world: &mut ee_sim::World) -> std::sync::Arc<Tab> {
    let (model, owner, _) = crate::editor::editor_form_ffi::building_tab(form);
    let mut host = Host(owner);
    let players = Players::new(&mut host, index, model, owner, sim_world);
    std::sync::Arc::new(Tab { players, host })
}
