//! Connect the editor load thread to the game world and dispatch owned localization jobs.

use crate::editor::editor_form::FormCommand;
use crate::editor::editor_selt::*;
use crate::sim_world::WorldScope;
use crate::ui_runtime::game_event::EventKey;
use crate::ui_runtime::ui_objects::{self, UiSignal};
use ee_base::fs::FileHandle;
use ee_base::util::fp;
use ee_sim::units::player_objects::HumanPlayerHandle;
use ee_sim::units::player_rest::EditorClassMedia;
use ee_sim::units::upgrade_media::{Request, EE_UNITS_UPGRADE_MEDIA_LOAD};

fn sync_class_media(owner: &crate::sim_world::WorldCell, mut media: EditorClassMedia, sim_world: &mut ee_sim::World) {
    while let Some(work) = {
        let world = &mut *sim_world;
        media.advance(world)
    } {
        work.apply(owner, sim_world);
    }
}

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

/// The text actions' files and scenario. A click on the Instructions page has no `owner`: only a queued job, which
/// runs in a world, transfers text.
struct TextFiles<'a> {
    owner: Option<&'a crate::sim_world::WorldCell>,
    world: &'a mut ee_sim::World,
}

impl TextFiles<'_> {
    fn transfer(&mut self, file: FileHandle, action: ee_sim::scenario::text_file::Action) -> bool {
        let owner = self.owner.expect("editor text session");
        let sim_world = &mut *self.world;
        let _world = WorldWriteIfUnlocked::acquire();
        let status = file.with(|file| {
            let (header, file) = (sim_world.published(), file.spec_mut());
            crate::gamecpp::scenario_text::transfer_text(owner, header, None, file, action, sim_world)
        });
        status == 0
    }

    /// The scenario manager's record.
    fn manager<R>(
        &mut self,
        edit: impl FnOnce(&mut ee_sim::scenario::elements::EeScenarioManagerData) -> R,
    ) -> Option<R> {
        let _world = WorldWriteIfUnlocked::acquire();
        let id = crate::editor::editor_world::current_manager(self.world).expect("live manager");
        self.world.scenario_mut().manager_mut(id).map(|manager| edit(&mut manager.data))
    }
}

impl TextHost for TextFiles<'_> {
    fn typed_name(&mut self, form: usize) -> Vec<u8> {
        crate::editor::editor_instructions_ffi::draft(form).localization.clone()
    }

    fn new_file(&mut self, name: &[u8]) -> FileHandle {
        use crate::ui_host::fs_direct;
        let file = fs_direct::spec_new();
        fs_direct::set_volume_startup(file);
        fs_direct::set_directory_startup(file, b"data\\Scenarios\\");
        fs_direct::spec_set_file(file, crate::ui_host::game_cpp::EeScreensShimText::of(name));
        file
    }

    fn delete_file(&mut self, file: FileHandle) {
        crate::ui_host::fs_direct::spec_delete(file);
    }

    fn open(&mut self, file: FileHandle, mode: OpenMode) -> bool {
        let mode = match mode {
            OpenMode::Read => c"r",
            OpenMode::Write => c"w",
        };
        file.with(|f| f.as_file_mut().fopen(mode)).is_ok()
    }

    fn close(&mut self, file: FileHandle) {
        let _ = file.close();
    }

    fn read_line(&mut self, file: FileHandle) -> Option<Vec<u8>> {
        // `fgets`' buffer
        let mut line = [0u8; 0x200];
        let read = file.with(|f| f.spec_mut().read_stream_line(&mut line));
        read.then(|| line.iter().copied().take_while(|&c| c != 0).collect())
    }

    fn write_header(&mut self, file: FileHandle) -> bool {
        let header = format!("{{Version_{EE_SCREENS_SELT_TEXT_VERSION}}}\n\n");
        file.with(|f| f.spec_mut().write_stream(header.as_bytes())) == header.len()
    }

    fn export_text(&mut self, file: FileHandle) -> bool {
        self.transfer(file, ee_sim::scenario::text_file::Action::Export)
    }

    fn import_text(&mut self, file: FileHandle, version: u32, validate: bool) -> bool {
        self.transfer(file, ee_sim::scenario::text_file::Action::Import { kind: version, validate })
    }

    fn import_errors(&mut self) -> Vec<Vec<u8>> {
        self.manager(|data| data.mImportErrors.items.iter().map(|error| error.bytes_vec()).collect())
            .unwrap_or_default()
    }

    fn is_new_export_name(&mut self, file: FileHandle) -> bool {
        let file = file.file_name();
        self.manager(|data| file.as_slice() != data.mExportFileName.bytes_vec().as_slice()).unwrap_or(false)
    }

    fn set_export_name(&mut self, file: FileHandle) {
        let file = file.file_name();
        self.manager(|data| data.mExportFileName.assign_bytes(file.as_slice()));
    }

    fn store_group(&mut self) {
        crate::editor::editor_calls::run_form_command(FormCommand::StoreGroup, self.world);
    }

    fn resume_group(&mut self) {
        crate::editor::editor_calls::run_form_command(FormCommand::ResumeGroup, self.world);
    }

    fn message(&mut self, text: &[u8]) {
        crate::gamecpp::server_direct::error_display(text, None, true);
    }

    fn post(&mut self, job: Localization) {
        post_localization(job, self.world);
    }

    fn ask(&mut self, job: Localization, question: &[u8]) {
        use crate::menu::dialog::request::{Answer, Request};
        let request = Request::new(question.to_vec(), [Some(Answer::Localization(job)), None]);
        crate::menu::dialog_inputs_ffi::show(crate::menu::dialog::EE_SCREENS_DIALOG_QUESTION, request, false);
    }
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

/// The load thread's host. Each call is one command on the world, which holds the world's lock while it runs.
struct Worker<'a> {
    owner: &'static crate::sim_world::WorldCell,
    preview: &'a ee_sim::app::ghosts::GhostPreview,
}

impl LoadHost for Worker<'_> {
    fn rounding(&mut self) -> u32 {
        self.owner.command(|_| fp::rounding())
    }

    fn reset_rounding(&mut self) {
        self.owner.command(|_| fp::round_to_nearest());
    }

    fn sleep(&mut self) {
        self.owner.command(|_| ee_base::plat_core::time::sleep(1));
    }

    // A player lookup and a tech reload each span several commands. The guard is held outside the commands: dropping
    // an inner one must never release the writer under a nested reader.
    fn reading<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        let _guard = WorldScope::read_guard();
        work(self)
    }

    fn writing<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        let _guard = WorldScope::write_guard();
        work(self)
    }

    fn player(&mut self, slot: u32) -> usize {
        self.owner.command(|world| crate::gamecpp::records::player_at(&world.shared, slot as usize) as usize)
    }

    fn class(&mut self, index: u32) -> Option<PlacementClass> {
        self.owner.command(|world| {
            crate::gamecpp::records::with_class_at_in(world, index as usize, |class| PlacementClass {
                name_id: class.fields().get().mNameStringID as i64,
                unit_type: class.unit_type() as i32,
                land_building: is_land_building(class.category() as u32),
            })
        })
    }

    fn terrain(&mut self, index: u32) -> Option<TerrainMedia> {
        self.owner.command(|_| {
            let (terrain, name_id, classes) = crate::gamecpp::db_media::editor_terrain_media(index as i32)?;
            (terrain != 0).then_some(TerrainMedia { terrain, name_id, classes })
        })
    }

    fn has_map(&mut self) -> bool {
        self.owner.command(|world| crate::gamecpp::records::world_rts(&world.shared).mMap != 0)
    }

    fn epoch_titles(&mut self) -> ee_sim::tech::tech_ids::EpochTitles {
        let _world = crate::gamecpp::WorldReadGuard::acquire();
        self.owner.inspect(std::panic::Location::caller(), |world| world.tech().epoch_titles())
    }

    fn all_media(&mut self, player: usize, load: bool) {
        let media = if load { EditorClassMedia::load } else { EditorClassMedia::unload };
        if let Some(player) = ee_sim::ids::PlayerHandle::from_raw(player) {
            self.owner.command(|world| sync_class_media(self.owner, media(player), world));
        }
    }

    fn epoch_media(&mut self, player: usize, epoch: u32, load: bool) {
        use crate::tech_tree::objects::{ee_gamecpp_tech_obj_media, get, player_tree};
        self.owner.command(|world| {
            let node = get(player_tree(player, world), epoch as i32, world).expect("the tree's tech node");
            ee_gamecpp_tech_obj_media(self.owner, node, HumanPlayerHandle::from_raw(player), load, world);
        });
    }

    fn class_media(&mut self, player: usize, class: i32, load: bool) {
        let request = if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { Request::Unload };
        self.owner.command(|world| crate::gamecpp::player_class_media(self.owner, player, class, request, world));
    }

    fn class_buttons(&mut self, player: usize, class: i32, load: bool) {
        let request = if load { Request::LoadButtons } else { Request::UnloadButtons };
        self.owner.command(|world| crate::gamecpp::player_class_media(self.owner, player, class, request, world));
    }

    fn terrain_mesh(&mut self, terrain: usize, load: bool) {
        use crate::gamecpp::db_media::{terrain_mesh, TerrainIndex};
        self.owner.command(|world| {
            let map = crate::gamecpp::records::world_rts(&world.shared).mMap;
            terrain_mesh(TerrainIndex::from_handle(terrain), &mut self.owner.terrain_views.write(map), load);
        });
    }

    fn make_ghost(&mut self, player: usize, unit_type: i32, turned: bool) {
        self.owner.command(|world| {
            let angle = if turned {
                let group = crate::editor::editor_form_ffi::active_handle(
                    crate::editor::editor_form::EE_SCREENS_SEFM_GROUP
                        + crate::editor::editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS as u32,
                );
                crate::editor::editor_unit_ffi::ee_screens_seun_angle(group)
            } else {
                0.0
            };
            let ghosts = &mut crate::gamecpp::ghost_preview::footprint(self.owner, self.preview);
            ee_sim::units::ghost_make::create(ghosts, i64::from(unit_type), player as u64, angle, false, world);
        });
    }

    fn reload_tech(&mut self, player: usize, full: bool) {
        use ee_sim::units::player_rest::{ReloadProgress, TechTreeReload};
        let Some(player) = ee_sim::ids::PlayerHandle::from_raw(player) else { return };
        self.owner.command(|world| {
            let mut reload = TechTreeReload::new(player, full);
            loop {
                let work = reload.advance(world);
                match reload.apply(self.owner, work, world) {
                    ReloadProgress::Continue => {}
                    ReloadProgress::RefreshPurchased => {
                        crate::civilization::refresh_purchased(self.owner, player.raw_u64(), world)
                    }
                    ReloadProgress::Finished => break,
                }
            }
        });
    }

    fn flush_placements(&mut self) {
        self.owner.command(|world| {
            ee_sim::units::placement::flush_in(self.owner, world);
        });
    }

    fn add_pending_units(&mut self, player: usize) {
        let Some(player) = ee_sim::ids::PlayerHandle::from_raw(player) else { return };
        self.owner.command(|world| {
            ee_sim::units::player_units::add_pending_units(self.owner, player, false, false, world);
        });
    }

    fn remove_killed_units(&mut self, player: usize) {
        let Some(player) = ee_sim::ids::PlayerHandle::from_raw(player) else { return };
        self.owner.command(|world| {
            ee_sim::units::player_roster::remove_killed_units(self.owner, player, world);
        });
    }

    fn release_pending_units(&mut self, player: usize) {
        let Some(player) = ee_sim::ids::PlayerHandle::from_raw(player) else { return };
        self.owner.command(|world| {
            ee_sim::units::player_units::release_pending_units(self.owner, player, world);
        });
    }

    fn show_progress(&mut self, text: &[u8]) {
        // Each queued notification owns its text until the UI consumes it.
        self.owner.command(|world| {
            let action = crate::gamecpp::game_actions_cpp_host::ga_new_with(
                crate::commands::game_actions::ActionKind::LoadText,
                |owner| owner.data.text = text.to_vec(),
            );
            crate::editor::es_direct::post_action(action, world);
            crate::gamecpp::game_actions_cpp_host::release(action, world);
        });
    }

    fn leave_editor(&mut self) {
        self.owner.command(|_| UiSignal::CloseEditor.post());
    }

    fn test_from_editor(&mut self) {
        self.owner.command(|_| UiSignal::SaveAndTest.post());
    }

    fn test_from_game(&mut self) {
        self.owner.command(|_| UiSignal::TestScenario.post());
    }

    fn post_event(&mut self, event: usize) {
        self.owner.command(|_| {
            if let Some(event) = EventKey::from_raw(event) {
                ui_objects::ui_post_event(event);
            }
        });
    }

    fn release_event(&mut self, event: usize) {
        self.owner.command(|world| discard_post(LoadJob::PostEvent(event), world));
    }

    fn show_loaded(&mut self, object: usize) {
        self.owner.command(|_| {
            if let Some(ui) = ui_objects::ui().filter(|ui| ui.mThread.is_some()) {
                crate::gamecpp::game_actions_cpp_host::retain(object);
                UiSignal::QuickLoad(object).post_to(&ui);
            }
        });
    }

    fn release_object(&mut self, object: usize) {
        self.owner.command(|world| discard_post(LoadJob::ShowLoaded(object), world));
    }
}

pub(crate) fn run_worker(
    inbox: queue::Inbox,
    owner: &'static crate::sim_world::WorldCell,
    preview: &ee_sim::app::ghosts::GhostPreview,
) {
    main(&mut Worker { owner, preview }, inbox);
}

/// Return the reference a job holds when it will not run, or has run.
pub(crate) fn discard_post(job: LoadJob, sim_world: &mut ee_sim::World) {
    match job {
        LoadJob::PostEvent(event) => {
            if let Some(event) = EventKey::from_raw(event) {
                crate::ui_runtime::game_event::release(event);
            }
        }
        LoadJob::ShowLoaded(object) => crate::gamecpp::game_actions_cpp_host::release(object, sim_world),
        _ => {}
    }
}

pub(crate) fn run_localization(
    job: &Localization,
    owner: Option<&crate::sim_world::WorldCell>,
    world: &mut ee_sim::World,
) {
    job.run(&mut TextFiles { owner, world });
}

pub(crate) fn import_localization(form: usize, world: &mut ee_sim::World) {
    import_event(&mut TextFiles { owner: None, world }, form);
}

pub(crate) fn export_localization(form: usize, world: &mut ee_sim::World) {
    export_event(&mut TextFiles { owner: None, world }, form);
}
