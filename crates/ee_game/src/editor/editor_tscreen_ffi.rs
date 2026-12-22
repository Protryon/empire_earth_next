//! Trigger tab lifetime and dispatch to the five detail pages.
//! The surrounding form owns the model shared by their iced views.

use core::ffi::c_void;

use crate::editor::editor_tscreen::*;
use crate::editor::editor_tsubs::*;

struct Host<'a>(&'a TriggerPages);

use crate::editor::{
    editor_area_ffi::AreaPage,
    editor_object_ffi::ObjectPage,
    editor_subscreens_ffi::{ConditionPage, EffectPage},
    editor_trigger_ffi::TriggerPage,
};

impl TriggerHost for Host<'_> {
    fn set_view(&mut self, editor: usize, enter: bool, sim_world: &mut ee_sim::World) {
        crate::editor::editor_trigx_ffi::sets_view(self.0.owner, editor, enter, &self.0.camera, sim_world);
    }
    fn entry_names(&mut self, page: i32, sim_world: &mut ee_sim::World) -> Vec<String> {
        use ee_sim::scenario::lists::*;
        let list = match page as usize {
            SUB_TRIGGER => NameList::Triggers,
            SUB_CONDITION => NameList::UserConditions,
            SUB_EFFECT => NameList::UserEffects,
            SUB_OBJECT => NameList::UserObjects,
            SUB_AREA => NameList::UserAreas,
            _ => return Vec::new(),
        };
        crate::editor::editor_trigx_ffi::display_names(self.0.owner, list, sim_world)
    }

    fn op(
        &mut self,
        op: u32,
        _p: [usize; 3],
        i: &mut [i32; 4],
        f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        match op {
            EE_SCREENS_SETS_OP_SCREEN => {
                self.0.route(i[0], i[1], f[0], f[1], sim_world);
            }
            EE_SCREENS_SETS_OP_SELECTION => return self.0.pages.selection(i[0], &mut i[1]),
            EE_SCREENS_SETS_OP_SET_SELECTION => self.0.pages.set_selection(i[0], i[1], i[2]),
            EE_SCREENS_SETS_OP_REDRAW => crate::editor::editor_hosts::redraw_all(),
            EE_SCREENS_SETS_OP_STORING => {
                sim_world.shared.editor.showing_trigger.store(i[0] == 0, std::sync::atomic::Ordering::Release);
            }
            EE_SCREENS_SETS_OP_DEBUG_IDS => {
                return ee_sim::ids::ScenarioManagerId::from_raw(
                    crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager as u64,
                )
                .and_then(|mid| {
                    let world = &*sim_world;
                    world.scenario().manager(mid).map(|mgr| mgr.fields.mShowDebugIDs as i32)
                })
                .unwrap_or(0);
            }
            _ => {}
        }
        0
    }
}

/// All five detail pages live until the last dispatch has returned.
pub(crate) struct TriggerPages {
    owner: &'static crate::sim_world::WorldCell,
    camera: std::sync::Arc<ee_sim::world::camera_targets::CameraTargets>,
    // Fields drop in declaration order. The object page releases its selection
    // actions while the area page and the parent tab are still alive.
    trigger: TriggerPage,
    condition: ConditionPage,
    effect: EffectPage,
    object: ObjectPage,
    area: AreaPage,
    tab: TriggerTab,
    pages: Subs,
}

impl TriggerPages {
    /// Reserve the logical slots and create the pages in the original order.
    pub(crate) fn new(form: *mut c_void, index: &mut u32, sim_world: &mut ee_sim::World) -> Self {
        let (model, owner, session) = crate::editor::editor_form_ffi::building_tab(form as usize);
        let tab = TriggerTab::new(form as usize, index, model.clone());
        let pages = Self {
            owner,
            camera: session.camera.clone(),
            trigger: TriggerPage::new(owner, index, model.clone()),
            condition: ConditionPage::new(index, model.clone(), owner, session.graphic_effects.clone()),
            effect: EffectPage::new(index, model.clone(), owner, session.graphic_effects.clone()),
            object: ObjectPage::new(index, model.clone(), owner, sim_world),
            area: AreaPage::new(owner, index, model),
            tab,
            pages: Subs::default(),
        };
        pages.tab.finish();
        pages
    }

    pub(crate) fn sub(&self, k: u32) -> Option<(i32, bool)> {
        Some(self.pages.get(k as i32)?.current())
    }

    pub(crate) fn select(&self, k: u32, selection: i32) {
        if let Some(sub) = self.pages.get(k as i32) {
            sub.set(Some(selection), None);
        }
    }

    pub(crate) fn sub_op(&self, k: u32, what: u32, a: u32, b: u32, sim_world: &mut ee_sim::World) -> u32 {
        let Some((selection, _)) = self.sub(k) else { return 0 };
        let args = op_args(k as usize, what, a, b, selection);
        self.dispatch(k as usize, what, args, sim_world)
    }

    fn dispatch(&self, k: usize, what: u32, (a, b): (u32, u32), sim_world: &mut ee_sim::World) -> u32 {
        match k {
            SUB_TRIGGER => self.trigger.call(what, a, b, sim_world),
            SUB_CONDITION => self.condition.call(what, a as i32, sim_world),
            SUB_EFFECT => self.effect.call(what, a as i32, sim_world),
            SUB_OBJECT => return self.object.call(what, a, b, sim_world),
            SUB_AREA => self.area.call(what, a as i32, b as i32, sim_world),
            _ => {}
        }
        0
    }

    fn route(&self, k: i32, slot: i32, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        let Some(sub) = self.pages.get(k) else { return };
        let selection = sub.current().0;
        match route(k as usize, slot) {
            Route::None => {}
            Route::MouseMove => match k as usize {
                SUB_OBJECT => self.object.mouse_move(x, y, sim_world),
                SUB_AREA => self.area.mouse_move(x, y, sim_world),
                _ => {}
            },
            Route::Call(what, a, b) => {
                self.dispatch(k as usize, what, (arg(a, selection), arg(b, selection)), sim_world);
            }
        }
    }

    pub(crate) fn sub_call(&self, k: u32, slot: i32, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        self.route(k as i32, slot, x, y, sim_world);
    }

    pub(crate) fn handle(&self, command: TriggerCommand, sim_world: &mut ee_sim::World) {
        let t = &self.tab;
        let h = &mut Host(self);
        match command {
            TriggerCommand::AlphaSort => t.alpha_sort(h, sim_world),
            TriggerCommand::SelectEntry => t.select_entry(h, sim_world),
            TriggerCommand::Leave => t.leave(h, sim_world),
            TriggerCommand::Update => t.update(h, sim_world),
            TriggerCommand::DecPriority => t.dec_priority(h, sim_world),
            TriggerCommand::DeleteEntry => t.delete_entry(h, sim_world),
            TriggerCommand::DuplicateEntry => t.duplicate_entry(h, sim_world),
            TriggerCommand::ShowTab(a) => t.show_tab(h, a, sim_world),
            TriggerCommand::StoreEntry => t.store_entry(h, sim_world),
            TriggerCommand::Disable => t.disable(h, sim_world),
            TriggerCommand::ShowText(show) => t.show_text(show),
            TriggerCommand::ShowAlphaSort(show) => t.show_alpha_sort(show),
            TriggerCommand::ShowSelection => t.show_selection(h, sim_world),
            TriggerCommand::IncPriority => t.inc_priority(h, sim_world),
            TriggerCommand::NewEntry => t.new_entry(h, sim_world),
            TriggerCommand::Enter => t.enter(h, sim_world),
            TriggerCommand::SelectName => t.select_name(h, sim_world),
            TriggerCommand::Enable => t.enable(h, sim_world),
            TriggerCommand::UpdateKeys => t.when_selected(
                h,
                crate::editor::editor_tscreen::EE_SCREENS_SETS_SCREEN_UPDATE_KEYS,
                0.0,
                0.0,
                sim_world,
            ),
            TriggerCommand::MouseMove([x, y]) => {
                t.when_selected(h, crate::editor::editor_tscreen::EE_SCREENS_SETS_SCREEN_MOUSE_MOVE, x, y, sim_world)
            }
            TriggerCommand::RefreshScreen => {
                t.when_selected(h, crate::editor::editor_tscreen::EE_SCREENS_SETS_SCREEN_REFRESH, 0.0, 0.0, sim_world)
            }
            TriggerCommand::ChooseEntry(a) => t.choose_entry(h, a, sim_world),
        }
    }
}
