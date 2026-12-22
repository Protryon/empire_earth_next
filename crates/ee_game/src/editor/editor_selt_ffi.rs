//! Connect the editor load thread to the game world and dispatch owned localization jobs.

use core::ffi::c_void;

use crate::editor::editor_selt::*;
use ee_sim::units::player_rest::EditorClassMedia;

fn sync_class_media(owner: &crate::sim_world::WorldCell, mut media: EditorClassMedia, sim_world: &mut ee_sim::World) {
    while let Some(work) = {
        let world = &mut *sim_world;
        media.advance(world)
    } {
        work.apply(owner, sim_world);
    }
}

/// `kFPPrecision53` (`_PC_53`).
const FP_PRECISION53: u32 = 0x10000;

/// Acquires [`crate::gamecpp::world_write_lock`] when the calling thread holds no [`crate::sim_world`] guard yet.
pub(crate) struct WorldWriteIfUnlocked {
    acquired: bool,
}

impl WorldWriteIfUnlocked {
    pub(crate) fn acquire() -> Self {
        if crate::sim_world::is_locked_on_current_thread() {
            Self { acquired: false }
        } else {
            crate::gamecpp::world_write_lock(true);
            Self { acquired: true }
        }
    }
}

impl Drop for WorldWriteIfUnlocked {
    fn drop(&mut self) {
        if self.acquired {
            crate::gamecpp::world_write_lock(false);
        }
    }
}

/// Dispatch one synchronous operation while its borrowed inputs and outputs are live.
fn statement(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: [usize; 2],
    a: [i64; 2],
    transfer: Transfer<'_>,
    sim_world: &mut ee_sim::World,
) -> i64 {
    use ee_base::util::fp;
    match op {
        EE_SCREENS_SELTX_TERRAIN => {
            let Transfer::Terrain(media) = transfer else { return 0 };
            let Some((terrain, name_id, classes)) = crate::gamecpp::db_media::editor_terrain_media(a[0] as i32) else {
                return 0;
            };
            *media = TerrainMedia { name_id, classes };
            terrain as i64
        }
        EE_SCREENS_SELTX_CLASS => {
            let _world = crate::gamecpp::WorldReadGuard::acquire();
            let project = |class: ee_sim::world::view::ClassView<'_>| PlacementClass {
                name_id: class.fields().get().mNameStringID as i64,
                unit_type: class.unit_type() as i64,
                land_building: is_land_building(class.category() as u32),
            };
            let found = crate::gamecpp::records::with_class_at_in(sim_world, a[0] as usize, project);
            let present = found.is_some();
            if let (Some(info), Transfer::Class(out)) = (found, transfer) {
                *out = info;
            }
            i64::from(present)
        }
        EE_SCREENS_SELTX_R_FP_IS53 => (fp::precision() == FP_PRECISION53) as i64,
        EE_SCREENS_SELTX_R_FP_SET53 => {
            fp::set_precision(FP_PRECISION53);
            0
        }
        EE_SCREENS_SELTX_R_FP_ROUNDING => fp::rounding() as i64,
        EE_SCREENS_SELTX_R_FP_ROUND0 => {
            fp::set_rounding(0);
            0
        }
        EE_SCREENS_SELTX_RELEASE_EVENT => {
            crate::ui_runtime::game_event::release(p[1]);
            0
        }
        // a loaded object's release (UReferenceCounter's: Rust's)
        EE_SCREENS_SELTX_DEREFERENCE => {
            crate::gamecpp::game_actions_cpp_host::release(p[1], sim_world);
            0
        }
        EE_SCREENS_SELTX_MAP_EXISTS => {
            let _world = crate::gamecpp::WorldReadGuard::acquire();
            i64::from(crate::gamecpp::records::world_rts(&sim_world.shared).mMap != 0)
        }
        EE_SCREENS_SELTX_R_SLEEP => {
            ee_base::plat_core::time::sleep(1);
            0
        }
        EE_SCREENS_SELTX_R_EDIT_TEXT => {
            let Transfer::Output(out) = transfer else { return 0 };
            *out = crate::editor::editor_instructions_ffi::draft(p[0]).localization.clone();
            out.len() as i64
        }
        EE_SCREENS_SELTX_LOCALIZATION => {
            use crate::menu::dialog::request::{Answer, Request};
            let Transfer::Localization(job, prompt) = transfer else { return 0 };
            if let Some(text) = prompt {
                let request = Request::new(text.to_vec(), [Some(Answer::Localization(job)), None]);
                crate::menu::dialog_inputs_ffi::show(crate::menu::dialog::EE_SCREENS_DIALOG_QUESTION, request, false);
            } else {
                post_localization(job, sim_world);
            }
            0
        }
        EE_SCREENS_SELTX_TEXT_VERSION => EE_SCREENS_SELT_TEXT_VERSION,
        // the manager's import errors (its Rust record): their count, error a0 into p2's a3 bytes
        EE_SCREENS_SELTX_ERROR_COUNT | EE_SCREENS_SELTX_ERROR => {
            use crate::editor::editor_world::current_manager;
            let _world = crate::gamecpp::WorldReadGuard::acquire();
            let mid = current_manager(sim_world).expect("live manager");
            {
                let world: &ee_sim::World = sim_world;
                world.scenario().manager(mid).map(|mgr| {
                    let errors = &mgr.data.mImportErrors;
                    if op == EE_SCREENS_SELTX_ERROR_COUNT {
                        return errors.items.len() as i64;
                    }
                    let Transfer::Output(out) = transfer else { return 0 };
                    if let Some(error) = errors.items.get(a[0] as usize) {
                        *out = error.bytes_vec();
                    }
                    out.len() as i64
                })
            }
            .unwrap_or(0)
        }
        // the spec p1's file name against the manager's export file name (`UWideString(GetFile())`), or stored there
        EE_SCREENS_SELTX_NAME_CHANGED | EE_SCREENS_SELTX_SET_EXPORT_NAME => {
            use crate::editor::editor_world::current_manager;
            let _world = WorldWriteIfUnlocked::acquire();
            let file = transfer.file().file_name();
            let file = file.as_slice();
            let mid = current_manager(sim_world).expect("live manager");
            ({
                let world = &mut *sim_world;
                world.scenario_mut().manager_mut(mid).map(|mgr| {
                    let name = &mut mgr.data.mExportFileName;
                    if op == EE_SCREENS_SELTX_NAME_CHANGED {
                        i64::from(file != name.bytes_vec().as_slice())
                    } else {
                        name.assign_bytes(file);
                        0
                    }
                })
            })
            .unwrap_or(0)
        }
        EE_SCREENS_SELTX_WRITE_HEADER => {
            crate::editor::editor_more_direct::seltx(op, p, [EE_SCREENS_SELT_TEXT_VERSION, a[1]], transfer, sim_world)
                .unwrap_or(0)
        }
        _ => world(owner, op, p, a, transfer.file(), sim_world)
            .or_else(|| crate::editor::editor_more_direct::seltx(op, p, a, transfer, sim_world))
            .unwrap_or(0),
    }
}

/// The statements on the world, its players and the user interface (were `ee_screenscpp_seltx` cases: each the call
/// the C++ made, on the Rust object it forwarded to); None for the C++'s.
fn world(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: [usize; 2],
    a: [i64; 2],
    spec: ee_base::fs::FileHandle,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    use crate::gamecpp::records;
    let player = p[1];
    use crate::ui_runtime::ui_objects::{self, UiSignal};
    let mesh = || {
        owner
            .or_else(|| crate::editor::editor_form_ffi::editor_owner(0))
            .expect("live editor session")
            .terrain_views
            .write(crate::gamecpp::records::world_rts(&sim_world.shared).mMap)
    };
    match op {
        EE_SCREENS_SELTX_LEAVE_EDITOR => UiSignal::CloseEditor.post(),
        EE_SCREENS_SELTX_START_TEST => UiSignal::SaveAndTest.post(),
        EE_SCREENS_SELTX_START_TEST2 => UiSignal::TestScenario.post(),
        EE_SCREENS_SELTX_POST_EVENT => {
            ui_objects::ui_post_event(p[1]);
        }
        EE_SCREENS_SELTX_SHOW_LOADED => {
            if let Some(ui) = ui_objects::ui().filter(|ui| ui.mThread.is_some()) {
                crate::gamecpp::game_actions_cpp_host::retain(player);
                UiSignal::QuickLoad(player).post_to(&ui);
            }
        }
        EE_SCREENS_SELTX_PLAYER => {
            let _world = crate::gamecpp::WorldReadGuard::acquire();
            return Some(records::player_at(&sim_world.shared, a[0] as usize) as i64);
        }
        EE_SCREENS_SELTX_LOAD_ALL_MEDIA => {
            let _world = WorldWriteIfUnlocked::acquire();
            sync_class_media(
                owner.or_else(|| crate::editor::editor_form_ffi::editor_owner(0)).expect("live editor session"),
                EditorClassMedia::load(player as u64),
                sim_world,
            );
        }

        EE_SCREENS_SELTX_TERRAIN_LOAD => {
            let _world = WorldWriteIfUnlocked::acquire();
            crate::gamecpp::db_media::terrain_mesh(
                crate::gamecpp::db_media::TerrainIndex::from_handle(p[1]),
                &mut mesh(),
                true,
            );
        }
        EE_SCREENS_SELTX_TERRAIN_UNLOAD => {
            let _world = WorldWriteIfUnlocked::acquire();
            crate::gamecpp::db_media::terrain_mesh(
                crate::gamecpp::db_media::TerrainIndex::from_handle(p[1]),
                &mut mesh(),
                false,
            );
        }
        EE_SCREENS_SELTX_REMOVE_KILLED => {
            let _world = WorldWriteIfUnlocked::acquire();
            ee_sim::units::player_roster::remove_killed_units(
                owner.or_else(|| crate::editor::editor_form_ffi::editor_owner(0))?,
                player as u64,
                sim_world,
            );
        }
        EE_SCREENS_SELTX_RELEASE_PENDING => {
            let _world = WorldWriteIfUnlocked::acquire();
            ee_sim::units::player_units::release_pending_units(
                owner
                    .or_else(|| crate::editor::editor_form_ffi::editor_owner(0))
                    .or_else(|| crate::ui_runtime::ui_objects::ui().map(|ui| ui.owner))?,
                player as u64,
                sim_world,
            );
        }
        EE_SCREENS_SELTX_EXPORT_TEXT | EE_SCREENS_SELTX_IMPORT_TEXT => {
            let _world = WorldWriteIfUnlocked::acquire();
            let export = op == EE_SCREENS_SELTX_EXPORT_TEXT;
            return Some(crate::sim_world::WorldScope::outputs(sim_world).apply(|scope| {
                spec.with(|file| {
                    crate::gamecpp::scenario_text::transfer_text(
                        owner.expect("editor text session"),
                        scope.view(),
                        None,
                        file.spec_mut(),
                        if export {
                            ee_sim::scenario::text_file::Action::Export
                        } else {
                            ee_sim::scenario::text_file::Action::Import { kind: a[0] as u32, validate: a[1] != 0 }
                        },
                        sim_world,
                    )
                })
            }) as i64);
        }
        EE_SCREENS_SELTX_REFRESH_GROUP | EE_SCREENS_SELTX_RESUME_GROUP => {
            use crate::editor::editor_form::FormCommand;
            let what =
                if op == EE_SCREENS_SELTX_REFRESH_GROUP { FormCommand::StoreGroup } else { FormCommand::ResumeGroup };
            crate::editor::editor_calls::run_form_command(what, sim_world);
        }
        _ => return None,
    }
    Some(0)
}

/// Post exactly once, either directly for a new file or on confirmation.
pub(crate) fn post_localization(job: Localization, sim_world: &mut ee_sim::World) {
    use crate::editor::editor_whole::{SewAction, SewActionRef, SewKind};
    let action = crate::gamecpp::game_actions_cpp_host::ga_new_with(
        crate::commands::game_actions::ActionKind::EditorWhole,
        |owner| {
            let sew = SewAction { owner: owner.data.owner, kind: SewKind::Text(job) };
            owner.mAction = Some(SewActionRef::from_action(sew));
        },
    );
    crate::commands::runtime::post(action);
    crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
}

pub(crate) fn run_worker(
    inbox: queue::Inbox,
    owner: &'static crate::sim_world::WorldCell,
    preview: &ee_sim::app::ghosts::GhostPreview,
) {
    // A player lookup and a tech reload each span several statements. The
    // worker owns their guards outside individual WorldCell commands. Dropping
    // an inner command must never release the writer under a nested reader.
    use crate::sim_world::WorldScope;
    let mut guard = None;
    main(
        &mut |op, p, a, transfer| {
            match op {
                EE_SCREENS_SELTX_READ_LOCK | EE_SCREENS_SELTX_WRITE_LOCK => {
                    assert!(guard.is_none(), "nested editor loader lock");
                    guard = Some(if op == EE_SCREENS_SELTX_READ_LOCK {
                        WorldScope::read_guard()
                    } else {
                        WorldScope::write_guard()
                    });
                    return 0;
                }
                EE_SCREENS_SELTX_READ_UNLOCK | EE_SCREENS_SELTX_WRITE_UNLOCK => {
                    drop(guard.take().expect("unpaired editor loader unlock"));
                    return 0;
                }
                _ => {}
            }
            owner.command(|sim_world| {
                if matches!(
                    op,
                    EE_SCREENS_SELTX_SET_CLASS_MEDIA
                        | EE_SCREENS_SELTX_LOAD_CLASS_BUTTONS
                        | EE_SCREENS_SELTX_UNLOAD_CLASS_MEDIA
                        | EE_SCREENS_SELTX_UNLOAD_CLASS_BUTTONS
                ) {
                    use ee_sim::units::upgrade_media::{Request, EE_UNITS_UPGRADE_MEDIA_LOAD};
                    let _world = WorldWriteIfUnlocked::acquire();
                    let request = match op {
                        EE_SCREENS_SELTX_SET_CLASS_MEDIA => EE_UNITS_UPGRADE_MEDIA_LOAD,
                        EE_SCREENS_SELTX_LOAD_CLASS_BUTTONS => Request::LoadButtons,
                        EE_SCREENS_SELTX_UNLOAD_CLASS_MEDIA => Request::Unload,
                        _ => Request::UnloadButtons,
                    };
                    crate::gamecpp::player_class_media(owner, p[1], a[0] as i32, request, sim_world);
                    0
                } else if matches!(op, EE_SCREENS_SELTX_TECH_LOAD_MEDIA | EE_SCREENS_SELTX_TECH_UNLOAD_MEDIA) {
                    use crate::tech_tree::objects::{ee_gamecpp_tech_obj_media, get, player_tree};
                    let _world = WorldWriteIfUnlocked::acquire();
                    let node =
                        get(player_tree(p[1], sim_world), a[0] as u32 as i32, sim_world).expect("the tree's tech node");
                    ee_gamecpp_tech_obj_media(
                        owner,
                        node,
                        p[1] as *mut c_void,
                        op == EE_SCREENS_SELTX_TECH_LOAD_MEDIA,
                        sim_world,
                    );
                    0
                } else if op == EE_SCREENS_SELTX_FLUSH_PLACEMENTS {
                    let _world = WorldWriteIfUnlocked::acquire();
                    ee_sim::units::placement::flush_in(owner, sim_world);
                    0
                } else if op == EE_SCREENS_SELTX_UNLOAD_ALL_MEDIA {
                    let _world = WorldWriteIfUnlocked::acquire();
                    sync_class_media(owner, EditorClassMedia::unload(p[1] as u64), sim_world);
                    0
                } else if op == EE_SCREENS_SELTX_ADD_PENDING {
                    let _world = WorldWriteIfUnlocked::acquire();
                    ee_sim::units::player_units::add_pending_units(owner, p[1] as u64, false, false, sim_world);
                    0
                } else if op == EE_SCREENS_SELTX_RELOAD_TECH {
                    let _world = WorldWriteIfUnlocked::acquire();
                    use ee_sim::units::player_rest::{ReloadProgress, TechTreeReload};
                    let player = p[1] as u64;
                    let mut reload = TechTreeReload::new(player, a[0] != 0);
                    loop {
                        let work = {
                            let world = &mut *sim_world;
                            reload.advance(world)
                        };
                        match reload.apply(owner, work, sim_world) {
                            ReloadProgress::Continue => {}
                            ReloadProgress::RefreshPurchased => {
                                crate::civilization::refresh_purchased(owner, player, sim_world)
                            }
                            ReloadProgress::Finished => break,
                        }
                    }
                    0
                } else if op == EE_SCREENS_SELTX_GHOST {
                    let _world = crate::editor::editor_selt_ffi::WorldWriteIfUnlocked::acquire();
                    let rot = if a[1] != 0 {
                        let group = crate::editor::editor_form_ffi::active_handle(
                            crate::editor::editor_form::EE_SCREENS_SEFM_GROUP
                                + crate::editor::editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS as u32,
                        );
                        crate::editor::editor_unit_ffi::ee_screens_seun_angle(group)
                    } else {
                        0.0
                    };
                    ee_sim::units::ghost_make::create(
                        &mut crate::gamecpp::ghost_preview::footprint(owner, preview),
                        a[0],
                        p[1] as u64,
                        rot,
                        false,
                        sim_world,
                    );
                    0
                } else {
                    statement(Some(owner), op, p, a, transfer, sim_world)
                }
            })
        },
        inbox,
        &|| {
            // The loader releases locked_player's guard before reporting progress.
            let _world = crate::gamecpp::WorldReadGuard::acquire();
            owner.inspect(std::panic::Location::caller(), |world| world.tech().epoch_titles())
        },
    );
}

pub(crate) fn discard_post(thread: usize, item: queue::Command, sim_world: &mut ee_sim::World) {
    discard(&mut |op, p, a, t| statement(None, op, p, a, t, sim_world), thread, item);
}

pub(crate) fn run_localization(
    job: &Localization,
    owner: Option<&crate::sim_world::WorldCell>,
    sim_world: &mut ee_sim::World,
) {
    job.run(&mut |op, p, a, t| statement(owner, op, p, a, t, sim_world));
}

pub(crate) fn import_localization(form: usize, sim_world: &mut ee_sim::World) {
    import_event(&mut |op, p, a, t| statement(None, op, p, a, t, sim_world), form);
}

pub(crate) fn export_localization(form: usize, sim_world: &mut ee_sim::World) {
    export_event(&mut |op, p, a, t| statement(None, op, p, a, t, sim_world), form);
}
