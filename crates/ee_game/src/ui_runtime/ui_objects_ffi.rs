//! UI thread registration, posting, and dispatch.
use std::sync::atomic::Ordering;

use crate::ui_runtime::world_stack;
use ee_base::ts::{Event, SCHEDULER};

use crate::ui_runtime::ui_objects::{self, EeScreensUserInterfaceFields, UiSignal, UI};

pub fn ee_screens_ui_construct(
    owner: &'static crate::sim_world::WorldCell,
    generators: ee_sim::rmap::object::GeneratorCatalog,
    session: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
) {
    let thread = SCHEDULER.current();
    let mut rec = ui_objects::construct(owner, thread, ee_base::time::current_time(), generators, session.clone());
    rec.mMessageQueueDone = Some(Box::new(Event::new(true)));
    let posts = rec.posts.clone();
    UI.register(rec);
    owner.ui.register(&posts);
}

pub fn ee_screens_ui_destroy(rec: &EeScreensUserInterfaceFields, sim_world: &mut ee_sim::World) {
    for queue in 0..3 {
        crate::commands::runtime::clear(queue, sim_world);
    }
    if let Some(owner) = UI.matching(rec) {
        owner.owner.ui.unregister(&owner.posts);
    }
    UI.forget(rec);
}

/// `EEUserInterface::ResumeGraphics`: the graphics thread told to resume, then waited for (1 ms sleeps) until it
/// is not paused.
pub fn ee_screens_ui_resume_graphics() {
    crate::ui_host::gfx_direct::post_resume();
    while crate::ui_runtime::uit_direct::ui_graphics_paused() {
        ee_base::plat_core::time::sleep(1);
    }
}

/// Editor tools post the form identity. Resolve its inline civilization only
/// at dispatch, once the UI has checked that the same form is still open.
pub(crate) fn post_editor_civ_builder(form: usize) -> i32 {
    ui_objects::UiSignal::CivilizationBuilder { source: form, editor: true }.post();
    0
}

/// `EEUserInterface::SetLoadProgress(fraction)` (0x27965e): the percentage to the UI thread (0x40a); in a game of
/// several humans also `EEMLoadPercent(mLocalPlayer, percent)` at every new 20 percent step.
pub fn ee_screens_ui_set_load_progress(rec: &EeScreensUserInterfaceFields, fraction: f32) {
    const MSG_LOAD_PERCENT: u8 = 0x94;
    let (percent, step) = ui_objects::load_progress(fraction);
    if step && crate::ui_host::ui14a_direct::ui_humans() > 1 {
        use crate::hud::hud_sends::{long, send, Msg};
        send(&Msg {
            kind: MSG_LOAD_PERCENT,
            values: vec![long(rec.mLocalPlayer.load(Ordering::Acquire) as i64), long(percent as i64)],
        });
    }
    UiSignal::LoadPercent(percent).post_to(rec);
}

/// `EEUIManager`'s constructor's stores (`EE_SCREENS_UM_OP_FORMS`), on the registered record.
pub(crate) fn manager_forms(sim_world: &mut ee_sim::World) {
    if let Some(m) = ui_objects::manager() {
        let main_game = world_stack::form_by_id(crate::iced_ui::FORM_MAIN_GAME);
        ui_objects::set_forms(&m, main_game, sim_world);
    }
}

/// Model-backed screens enqueue a request before waking the UI. World forms
/// still use the form registry. Switching replaces the current screen.
pub(crate) fn switch_to(id: u32) {
    if crate::iced_ui::request_screen(id, false) {
        UiSignal::ScreenRequest.post();
    } else {
        UiSignal::PushForm(world_stack::form_by_id(id)).post();
    }
}

/// Opening the lobby must also reset its model and run its open event.
pub(crate) fn open_form(id: u32, _world: &mut ee_sim::World) -> u32 {
    if id == crate::lobby::lobby_form::LE_FORM_LOBBY {
        crate::lobby::lobby_form_ffi::post_open();
        0
    } else if crate::iced_ui::request_screen(id, true) {
        UiSignal::ScreenRequest.post();
        0
    } else {
        UiSignal::OpenForm(world_stack::form_by_id(id)).post();
        0
    }
}

pub(crate) fn close_form() -> u32 {
    UiSignal::CloseForm(None).post();
    0
}

pub(crate) fn open_main_game() {
    UiSignal::OpenForm(ui_objects::main_game_form()).post();
}

pub(crate) fn open_civ_builder() {
    UiSignal::GameCivilizationBuilder.post();
}

pub(crate) fn screens(op: u32, a: u32, b: u32) -> Option<u32> {
    use crate::menu::{chat::*, save_load::*, scenario_screens::*};
    use crate::menu::{settings_form::*, splash::*};
    Some(match op {
        EE_SCREENS_GAME_CH_CLOSE => {
            UiSignal::CloseForm(ui_objects::main_game_form()).post();
            0
        }
        EE_SCREENS_OP_DISPLAY_CHANGED => {
            UiSignal::DisplayChanged.post();
            0
        }
        EE_SCREENS_GAME_CHANGE_RASTERIZER => {
            UiSignal::ChangeRasterizer(a as i32, b as i32).post();
            0
        }
        EE_SCREENS_OP_SLEEP => {
            ee_base::plat_core::time::sleep(a);
            0
        }
        EE_SCREENS_GAME_IN_EDITOR => ui_objects::in_scenario_editor() as u32,
        EE_SCREENS_GAME_SS_LOCAL => {
            if let Some(u) = ui_objects::ui() {
                u.mLocalPlayer.store(a as i32, Ordering::Release);
            }
            0
        }
        _ => return None,
    })
}
