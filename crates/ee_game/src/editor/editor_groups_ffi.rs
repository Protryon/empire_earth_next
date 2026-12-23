//! The open editors' tabs by editor and page. Dispatch clones a tab before
//! calling reentrant host code.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::editor::editor_elevation::*;
use crate::editor::editor_elevation_ffi::*;
use crate::editor::editor_form::*;
use crate::editor::editor_form_ffi::current_tab;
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

enum TabObj {
    Map(Arc<MapTab>),
    Instructions((crate::editor::editor_form::SharedEditorModel, &'static crate::sim_world::WorldCell)),
    Elevation(Arc<ElevationTab>),
    Terrain(Arc<TerrainTab>),
    Units(Arc<UnitTab>),
    Players(Arc<editor_players_ffi::Tab>),
    Triggers(Arc<TriggerPages>),
}

/// A registered tab. Registration precedes construction: reentrant reads during setup see no tab.
type Slot = Arc<OnceLock<TabObj>>;

static TABS: Mutex<BTreeMap<TabKey, Slot>> = Mutex::new(BTreeMap::new());

fn tabs() -> MutexGuard<'static, BTreeMap<TabKey, Slot>> {
    TABS.lock().unwrap_or_else(|e| e.into_inner())
}

fn find(key: TabKey) -> Option<Slot> {
    tabs().get(&key).cloned()
}

/// The map tab `key`, if it is one and made.
pub(crate) fn map_tab(key: TabKey) -> Option<Arc<MapTab>> {
    match find(key)?.get()? {
        TabObj::Map(t) => Some(t.clone()),
        _ => None,
    }
}

/// Elevation actions re-anchor the current stroke after the map height changes.
pub(crate) fn store_mouse_tile(sim_world: &ee_sim::World) {
    let Some(tab) = current_tab(EditorPage::Elevation).and_then(find) else { return };
    if let Some(TabObj::Elevation(t)) = tab.get() {
        t.canvas.store_mouse_tile(sim_world);
    }
}

/// The terrain tab `key`, if it is one and made.
pub(crate) fn terrain_tab(key: TabKey) -> Option<Arc<TerrainTab>> {
    match find(key)?.get()? {
        TabObj::Terrain(t) => Some(t.clone()),
        _ => None,
    }
}

/// Clone the tab before dispatch. Build and cancellation callbacks can reenter
/// the registry, and the form may already be gone when a queued update arrives.
pub(crate) fn unit_tab(key: TabKey) -> Option<Arc<UnitTab>> {
    match find(key)?.get()? {
        TabObj::Units(t) => Some(t.clone()),
        _ => None,
    }
}

/// Return a shared tab without retaining the registry lock across a callback.
pub(crate) fn players_tab(key: TabKey) -> Option<Arc<editor_players_ffi::Tab>> {
    match find(key)?.get()? {
        TabObj::Players(t) => Some(t.clone()),
        _ => None,
    }
}

/// Keep all detail pages alive during trigger dispatch and release the
/// group registry before entering any of the five page callbacks.
pub(crate) fn trigger_tab(key: TabKey) -> Option<Arc<TriggerPages>> {
    match find(key)?.get()? {
        TabObj::Triggers(t) => Some(t.clone()),
        _ => None,
    }
}

/// Register the tab `key`, then construct its model without retaining the registry lock.
pub(crate) fn create(key: TabKey, index: &mut u32, sim_world: &mut ee_sim::World) {
    let form = key.form;
    let slot = Slot::default();
    // The guard ends here: dropping trigger pages can call back into the registry.
    let previous = tabs().insert(key, slot.clone());
    drop(previous);
    if key.page == EditorPage::Units {
        sim_world.editor.unit_under_mouse = -1;
    }

    let obj = match key.page {
        EditorPage::Map => TabObj::Map(mount_map(form, index)),
        EditorPage::Elevation => TabObj::Elevation(mount_elevation(form, index)),
        EditorPage::Terrain => TabObj::Terrain(mount_terrain(form, index, sim_world)),
        EditorPage::Units => TabObj::Units(ee_screens_seun_new(form, index, sim_world)),
        EditorPage::Triggers => TabObj::Triggers(Arc::new(TriggerPages::new(form, index, sim_world))),
        EditorPage::Players => TabObj::Players(editor_players_ffi::create(form, index, sim_world)),
        EditorPage::Instructions => TabObj::Instructions(editor_instructions_ffi::create(form, index)),
    };
    // Only this constructor can initialize this particular slot.
    let _ = slot.set(obj);
    if let Some(TabObj::Units(t)) = slot.get() {
        // The constructor can reenter and replace or remove this tab.
        if find(key).is_some_and(|current| Arc::ptr_eq(&current, &slot)) {
            sim_world.editor.unit_under_mouse = t.under_mouse();
        }
    }
}

/// Unregister before callbacks.
pub(crate) fn remove(key: TabKey, sim_world: &mut ee_sim::World) {
    let removed = tabs().remove(&key);
    let Some(slot) = removed else { return };
    match slot.get() {
        Some(TabObj::Elevation(t)) => t.canvas.cancel(),
        Some(TabObj::Terrain(t)) => t.canvas.cancel(),
        Some(TabObj::Units(t)) => {
            sim_world.editor.unit_under_mouse = -1;
            ee_screens_seun_free(t)
        }
        _ => {}
    }
}

pub(crate) fn dispatch(key: TabKey, call: GroupCall, sim_world: &mut ee_sim::World) {
    if !overrides(key.page, call) {
        return;
    }
    let Some(slot) = find(key) else { return };
    let Some(obj) = slot.get() else { return };
    match (obj, call) {
        (TabObj::Map(t), _) => refresh_files(t),
        (TabObj::Elevation(t), GroupCall::Leave) => t.canvas.cancel(),
        (TabObj::Elevation(t), GroupCall::MouseMove(at)) => {
            t.mouse_move(&mut CanvasHost, at, sim_world);
            t.canvas.input(at, None, sim_world);
        }
        (TabObj::Elevation(t), _) => {
            t.update(&mut CanvasHost, sim_world);
            t.canvas.tick(sim_world);
        }
        (TabObj::Terrain(t), GroupCall::Leave) => {
            t.canvas.cancel();
            t.leave(&mut CanvasHost, sim_world);
        }
        (TabObj::Terrain(t), GroupCall::Enter) => t.enter(&mut CanvasHost, sim_world),
        (TabObj::Terrain(t), GroupCall::MouseMove(at)) => {
            t.mouse_move(&mut CanvasHost, at, sim_world);
            t.canvas.input(at, Some(t), sim_world);
        }
        (TabObj::Terrain(t), _) => {
            t.update(&mut CanvasHost, sim_world);
            t.canvas.tick(sim_world);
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
