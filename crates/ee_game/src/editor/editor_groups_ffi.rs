//! An editor's tabs by page. Dispatch clones a tab before calling reentrant host code.

use std::cell::RefCell;
use std::rc::Rc;

use crate::editor::editor_elevation::*;
use crate::editor::editor_elevation_ffi::*;
use crate::editor::editor_form::*;
use crate::editor::editor_form_ffi::{current_tab, editor};
use crate::editor::editor_groups::*;
use crate::editor::editor_instructions_ffi;
use crate::editor::editor_map::*;
use crate::editor::editor_map_ffi::*;
use crate::editor::editor_players_ffi;
use crate::editor::editor_terrain::*;
use crate::editor::editor_terrain_ffi::*;
use crate::editor::editor_tscreen::TriggerCommand;
use crate::editor::editor_tscreen_ffi::TriggerPages;
use crate::editor::editor_unit::UnitTab;
use crate::editor::editor_unit_ffi::*;

#[derive(Clone)]
enum TabObj {
    Map(Rc<MapTab>),
    Instructions((crate::editor::editor_form::SharedEditorModel, &'static crate::sim_world::WorldCell)),
    Elevation(Rc<ElevationTab>),
    Terrain(Rc<TerrainTab>),
    Units(Rc<UnitTab>),
    Players(Rc<editor_players_ffi::Tab>),
    Triggers(Rc<TriggerPages>),
}

/// The tabs an editor form has made and not deleted. Borrowed for one copy or change.
#[derive(Default)]
pub(crate) struct Tabs(RefCell<[Option<TabObj>; EditorPage::ALL.len()]>);

impl Tabs {
    fn get(&self, page: EditorPage) -> Option<TabObj> {
        self.0.borrow()[page.index()].clone()
    }

    /// The tab that was there goes back to the caller: dropping trigger pages can come back here.
    fn replace(&self, page: EditorPage, tab: Option<TabObj>) -> Option<TabObj> {
        std::mem::replace(&mut self.0.borrow_mut()[page.index()], tab)
    }
}

fn find(key: TabKey) -> Option<TabObj> {
    editor(key.form)?.tabs.get(key.page)
}

/// The map tab `key`, if it is one and made.
pub(crate) fn map_tab(key: TabKey) -> Option<Rc<MapTab>> {
    match find(key)? {
        TabObj::Map(t) => Some(t),
        _ => None,
    }
}

/// Elevation actions re-anchor the current stroke after the map height changes.
pub(crate) fn store_mouse_tile(owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) {
    if let Some(TabObj::Elevation(t)) = current_tab(EditorPage::Elevation).and_then(find) {
        t.canvas.store_mouse_tile(owner, sim_world);
    }
}

/// The terrain tab `key`, if it is one and made.
pub(crate) fn terrain_tab(key: TabKey) -> Option<Rc<TerrainTab>> {
    match find(key)? {
        TabObj::Terrain(t) => Some(t),
        _ => None,
    }
}

/// The unit tab `key`, if it is one and made. The form may already be gone when a queued update arrives.
pub(crate) fn unit_tab(key: TabKey) -> Option<Rc<UnitTab>> {
    match find(key)? {
        TabObj::Units(t) => Some(t),
        _ => None,
    }
}

/// The players' tab `key`, if it is one and made.
pub(crate) fn players_tab(key: TabKey) -> Option<Rc<editor_players_ffi::Tab>> {
    match find(key)? {
        TabObj::Players(t) => Some(t),
        _ => None,
    }
}

/// The triggers' tab `key`, if it is one and made: all its detail pages stay alive during a dispatch.
pub(crate) fn trigger_tab(key: TabKey) -> Option<Rc<TriggerPages>> {
    match find(key)? {
        TabObj::Triggers(t) => Some(t),
        _ => None,
    }
}

/// Make the tab `page` of `editor`. Reads that come back here during its setup see no tab.
pub(crate) fn create(editor: &EditorForm, page: EditorPage, index: &mut u32, sim_world: &mut ee_sim::World) {
    let form = editor.shell();
    drop(editor.tabs.replace(page, None));
    if page == EditorPage::Units {
        sim_world.editor.unit_under_mouse = None;
    }

    let tab = match page {
        EditorPage::Map => TabObj::Map(mount_map(form, index)),
        EditorPage::Elevation => TabObj::Elevation(mount_elevation(form, index)),
        EditorPage::Terrain => TabObj::Terrain(mount_terrain(form, index, sim_world)),
        EditorPage::Units => TabObj::Units(units_tab_new(form, index, sim_world)),
        EditorPage::Triggers => TabObj::Triggers(Rc::new(TriggerPages::new(form, index, sim_world))),
        EditorPage::Players => TabObj::Players(editor_players_ffi::create(form, index, sim_world)),
        EditorPage::Instructions => TabObj::Instructions(editor_instructions_ffi::create(form, index)),
    };
    editor.tabs.replace(page, Some(tab));
    if page == EditorPage::Units {
        sim_world.editor.placement_yaw = editor.model.edit().unit_rotation.yaw();
    }
}

/// Unregister before callbacks.
pub(crate) fn remove(editor: &EditorForm, page: EditorPage, sim_world: &mut ee_sim::World) {
    match &editor.tabs.replace(page, None) {
        Some(TabObj::Elevation(t)) => t.canvas.cancel(editor.owner),
        Some(TabObj::Terrain(t)) => t.canvas.cancel(editor.owner),
        Some(TabObj::Units(t)) => {
            sim_world.editor.unit_under_mouse = None;
            sim_world.editor.placement_yaw = 0.0;
            units_tab_free(t)
        }
        _ => {}
    }
}

pub(crate) fn dispatch(key: TabKey, call: GroupCall, sim_world: &mut ee_sim::World) {
    if !overrides(key.page, call) {
        return;
    }
    let Some((owner, tab)) = editor(key.form).and_then(|e| Some((e.owner, e.tabs.get(key.page)?))) else { return };
    match (&tab, call) {
        (TabObj::Map(t), _) => refresh_files(t),
        (TabObj::Elevation(t), GroupCall::Leave) => t.canvas.cancel(owner),
        (TabObj::Elevation(t), GroupCall::MouseMove(at)) => {
            t.mouse_move(&mut CanvasHost, at, sim_world);
            t.canvas.input(owner, at, None, sim_world);
        }
        (TabObj::Elevation(t), _) => {
            t.update(&mut CanvasHost, sim_world);
            t.canvas.tick(owner, sim_world);
        }
        (TabObj::Terrain(t), GroupCall::Leave) => {
            t.canvas.cancel(owner);
            t.leave(&mut CanvasHost, sim_world);
        }
        (TabObj::Terrain(t), GroupCall::Enter) => t.enter(&mut CanvasHost, sim_world),
        (TabObj::Terrain(t), GroupCall::MouseMove(at)) => {
            t.mouse_move(&mut CanvasHost, at, sim_world);
            t.canvas.input(owner, at, Some(t), sim_world);
        }
        (TabObj::Terrain(t), _) => {
            t.update(&mut CanvasHost, sim_world);
            t.canvas.tick(owner, sim_world);
        }
        (TabObj::Units(t), call) => {
            let event = match call {
                GroupCall::Update => UnitEvent::Update,
                GroupCall::Leave => UnitEvent::Leave,
                GroupCall::Enter => UnitEvent::Enter,
                GroupCall::MouseMove(at) => UnitEvent::MouseMove(at),
                _ => UnitEvent::UpdateKeys,
            };
            dispatch_unit(t, event, sim_world);
        }
        (TabObj::Triggers(tab), call) => {
            let command = match call {
                GroupCall::Update => TriggerCommand::Update,
                GroupCall::Leave => TriggerCommand::Leave,
                GroupCall::Disable => TriggerCommand::Disable,
                GroupCall::Load => TriggerCommand::ShowSelection,
                GroupCall::Enter => TriggerCommand::Enter,
                GroupCall::Store => TriggerCommand::StoreEntry,
                GroupCall::Enable => TriggerCommand::Enable,
                GroupCall::MouseMove(at) => TriggerCommand::MouseMove(at),
                GroupCall::UpdateKeys => TriggerCommand::UpdateKeys,
            };
            tab.handle(command, sim_world);
        }
        (TabObj::Players(tab), call) => {
            let mut host = tab.host;
            let h = &mut host;
            let tab = &tab.players;
            match call {
                GroupCall::Leave => tab.leave(h, sim_world),
                GroupCall::Load => tab.load(h, sim_world),
                GroupCall::Enter => tab.enter(h, sim_world),
                _ => tab.store(h, sim_world),
            }
        }
        (TabObj::Instructions((model, _)), GroupCall::Enter) => editor_instructions_ffi::refresh(model),
        (TabObj::Instructions((model, _)), GroupCall::Load) => editor_instructions_ffi::load(model, sim_world),
        // Leaving the tab also stores the current edits.
        (TabObj::Instructions((model, _)), _) => editor_instructions_ffi::store(model, sim_world),
    }
}
