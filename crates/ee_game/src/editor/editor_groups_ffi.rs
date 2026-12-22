//! Scenario editor groups retain shared tabs. A group token identifies the
//! active tab, and dispatch clones it before calling reentrant host code.

use std::sync::{Arc, Mutex, OnceLock};

use crate::editor::editor_elevation::*;
use crate::editor::editor_elevation_ffi::*;
use crate::editor::editor_form::*;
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
use crate::input::mouse_modes::UnitPartsOwner;

enum TabObj {
    Map(Arc<MapTab>),
    Instructions((crate::editor::editor_form::SharedEditorModel, &'static crate::sim_world::WorldCell)),
    Elevation(Arc<ElevationTab>),
    Terrain(Arc<TerrainTab>),
    Units(Arc<UnitTab>),
    Players(Arc<editor_players_ffi::Tab>),
    Triggers(Arc<TriggerPages>),
}

struct GroupState {
    tab: u32,
    // Registration precedes construction. Reentrant reads during setup see no tab.
    obj: OnceLock<TabObj>,
    // Drop after the tab itself, outside the GROUPS lock.
    parts: Option<UnitPartsOwner>,
}

const TAB_COUNT: usize = 7;

static GROUPS: Mutex<[Option<Arc<GroupState>>; TAB_COUNT]> = Mutex::new([const { None }; TAB_COUNT]);

fn group_slot(g: usize) -> Option<usize> {
    let idx = g.checked_sub(1)?;
    (idx < TAB_COUNT).then_some(idx)
}

fn get_group(g: usize) -> Option<Arc<GroupState>> {
    let idx = group_slot(g)?;
    GROUPS.lock().unwrap_or_else(|e| e.into_inner())[idx].clone()
}

/// Returns the active [`MapTab`] for group or tab token `g`, if present.
pub fn map_tab(g: usize) -> Option<Arc<MapTab>> {
    let group = get_group(g)?;
    match group.obj.get()? {
        TabObj::Map(t) => Some(t.clone()),
        _ => None,
    }
}

/// Elevation actions re-anchor the current stroke after the map height changes.
pub(crate) fn store_mouse_tile(sim_world: &ee_sim::World) {
    let Some(group) = get_group(TAB_ELEVATION as usize + 1) else { return };
    if let Some(TabObj::Elevation(t)) = group.obj.get() {
        t.canvas.store_mouse_tile(sim_world);
    }
}

/// Returns the active [`TerrainTab`] for group or tab token `g`, if present.
pub fn terrain_tab(g: usize) -> Option<Arc<TerrainTab>> {
    let group = get_group(g)?;
    match group.obj.get()? {
        TabObj::Terrain(t) => Some(t.clone()),
        _ => None,
    }
}

/// Clone the tab before dispatch. Build and cancellation callbacks can reenter
/// the registry, and the form may already be gone when a queued update arrives.
pub(crate) fn unit_tab(g: usize) -> Option<Arc<UnitTab>> {
    let group = get_group(g)?;
    match group.obj.get()? {
        TabObj::Units(t) => Some(t.clone()),
        _ => None,
    }
}

/// Return a shared tab without retaining the registry lock across a callback.
pub(crate) fn players_tab(g: usize) -> Option<Arc<editor_players_ffi::Tab>> {
    let group = get_group(g)?;
    match group.obj.get()? {
        TabObj::Players(t) => Some(t.clone()),
        _ => None,
    }
}

/// Keep all detail pages alive during trigger dispatch and release the
/// group registry before entering any of the five page callbacks.
pub(crate) fn trigger_tab(g: usize) -> Option<Arc<TriggerPages>> {
    let group = get_group(g)?;
    match group.obj.get()? {
        TabObj::Triggers(t) => Some(t.clone()),
        _ => None,
    }
}

/// Register a tab, then construct its model without retaining the registry lock.
pub(crate) fn create(tab: u32, form: usize, parts: usize, index: &mut u32, sim_world: &mut ee_sim::World) -> usize {
    let idx = tab as usize;
    if idx >= TAB_COUNT {
        return 0;
    }
    let id = idx + 1;
    let group = Arc::new(GroupState {
        tab,
        obj: OnceLock::new(),
        parts: (tab == TAB_UNITS).then(|| UnitPartsOwner::take(parts)),
    });
    // Dropping the previous group's trigger pages can call back into the registry.
    let previous = GROUPS.lock().unwrap_or_else(|e| e.into_inner())[idx].replace(group.clone());
    if let Some(TabObj::Units(t)) = previous.as_ref().and_then(|old| old.obj.get()) {
        t.session.editor.hover.unregister(&t.under_mouse);
    }
    drop(previous);

    let obj = match tab {
        TAB_MAP => TabObj::Map(mount_map(form, index)),
        TAB_ELEVATION => TabObj::Elevation(mount_elevation(form, index)),
        TAB_TERRAIN => TabObj::Terrain(mount_terrain(form, index, sim_world)),
        TAB_UNITS => TabObj::Units(ee_screens_seun_new(parts, form, index, sim_world)),
        TAB_TRIGGERS => TabObj::Triggers(Arc::new(TriggerPages::new(form, index, sim_world))),
        TAB_PLAYERS => TabObj::Players(editor_players_ffi::create(form, index, sim_world)),
        TAB_INSTRUCTIONS => TabObj::Instructions(editor_instructions_ffi::create(form, index)),
        _ => unreachable!("validated scenario editor tab index"),
    };
    // Only this constructor can initialize this particular group.
    let _ = group.obj.set(obj);
    if let Some(TabObj::Units(t)) = group.obj.get() {
        // The constructor can reenter and replace or remove this group.
        let shared = &t.session;
        let groups = GROUPS.lock().unwrap_or_else(|e| e.into_inner());
        if groups[idx].as_ref().is_some_and(|current| Arc::ptr_eq(current, &group)) {
            shared.editor.hover.register(&t.under_mouse);
        }
    }
    id
}

/// Unregister before callbacks. The last GroupState owner releases the tools.
pub(crate) fn remove(g: usize, sim_world: &mut ee_sim::World) {
    let Some(idx) = group_slot(g) else { return };
    let group = GROUPS.lock().unwrap_or_else(|e| e.into_inner())[idx].take();
    let Some(group) = group else { return };
    match group.obj.get() {
        Some(TabObj::Elevation(t)) => t.canvas.cancel(),
        Some(TabObj::Terrain(t)) => t.canvas.cancel(),
        Some(TabObj::Units(t)) => {
            t.session.editor.hover.unregister(&t.under_mouse);
            ee_screens_seun_free(t, sim_world)
        }
        _ => {}
    }
}

/// Resolve a one-based group token, returning zero while the tab is still being made.
pub(crate) fn initialized(g: usize) -> usize {
    let Some(group) = get_group(g) else { return 0 };
    if group.obj.get().is_some() {
        g
    } else {
        0
    }
}

/// The Units placement tools for the scripted editor.
pub(crate) fn unit_parts(g: usize) -> usize {
    get_group(g).and_then(|group| group.parts.as_ref().map(UnitPartsOwner::id)).unwrap_or_default()
}

pub(crate) fn dispatch(g: usize, call: GroupCall, sim_world: &mut ee_sim::World) {
    let Some(group) = get_group(g) else { return };
    if !overrides(group.tab, call) {
        return;
    }
    let Some(obj) = group.obj.get() else { return };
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
