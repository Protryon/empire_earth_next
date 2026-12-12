//! Main game and editor shortcuts. Permanent bindings survive closing and reopening the HUD.
//! The selection replaces its own group whenever the command panel refreshes.

use ee_base::input::hotkey::{self, HotKey};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Binding {
    key: HotKey,
    always: bool,
    count: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Groups(Vec<Vec<Binding>>);

impl Groups {
    fn add(&mut self, group: usize, binding: Binding) {
        if self.0.len() <= group {
            self.0.resize_with(group + 1, Vec::new);
        }
        let keys = &mut self.0[group];
        // Fire in reverse, so the newest of equal bindings wins.
        let at =
            keys.partition_point(|other| !hotkey::before(binding.always, binding.count, other.always, other.count));
        keys.insert(at, binding);
    }

    fn group(&self, group: usize) -> &[Binding] {
        self.0.get(group).map(Vec::as_slice).unwrap_or_default()
    }

    fn remove_first(&mut self, group: usize, matches: impl Fn(HotKey) -> bool) -> Option<HotKey> {
        let keys = self.0.get_mut(group)?;
        let index = keys.iter().position(|b| matches(b.key))?;
        Some(keys.remove(index).key)
    }

    fn take(&mut self, group: usize) -> Vec<Binding> {
        self.0.get_mut(group).map(std::mem::take).unwrap_or_default()
    }
}

#[cfg(not(test))]
pub(crate) mod live {
    use super::*;
    use crate::screens::{editor_form::EditorForm, obj_direct, ui14a_direct::Shortcuts};
    use ee_base::input::{
        hotkey::{HotKeyEvent, HotKeyGroups},
        hotkeyobj::{hotkey as lookup, EeUiHotKey},
    };
    use ee_ui::direct::{self, Cpp};

    /// Take only a short borrow for each lookup. Firing an event can change
    /// the selection and synchronously replace the game's command group.
    pub(crate) enum Owner<'a> {
        Hud(Cpp),
        Editor(&'a EditorForm),
    }

    impl Owner<'_> {
        fn with<R>(&self, op: impl FnOnce(&mut Groups) -> R) -> R {
            match self {
                Self::Hud(form) => Shortcuts(*form).with(op),
                Self::Editor(editor) => op(&mut editor.shortcuts.lock().unwrap_or_else(|e| e.into_inner())),
            }
        }

        pub(crate) fn dispatch(mut self) {
            hotkey::fire_hot_keys(&mut self);
        }

        fn publish(&self, group: usize, key: HotKey) {
            let Some(h) = lookup(key) else { return };
            let binding = Binding { key, always: h.always_fire(), count: h.key_count() };
            self.with(|keys| keys.add(group, binding));
        }

        /// Retain each event for the binding. The caller owns the original references.
        pub(crate) fn register(&self, group: u32, scan: u32, modifiers: [u32; 3], events: [usize; 4], always: bool) {
            let target = match self {
                Self::Hud(form) => form.expose_provenance(),
                Self::Editor(editor) => editor.shell(),
            };
            let key = direct::hot_key_new();
            let h = lookup(key).expect("freshly registered hot key");
            h.set_form(target);
            h.set_key(scan);
            for (slot, modifier) in modifiers.into_iter().enumerate() {
                if modifier < hotkey::KEY_NONE {
                    h.set_modifier(modifier, slot);
                }
            }
            use HotKeyEvent::*;
            for (kind, event) in [JustPressed, Pressed, JustUnpressed, DoublePressed].into_iter().zip(events) {
                if event != 0 {
                    h.set_event(kind, event);
                }
            }
            h.set_always_fire(always);
            self.publish(group as usize, key);
        }
    }

    pub(crate) fn copy_command(form: Cpp, key: HotKey) {
        let key = direct::hot_key_copy(form.expose_provenance(), key);
        Owner::Hud(form).publish(2, key);
    }

    pub(crate) fn bind(form: Cpp, group: u32, scan: u32, modifiers: [u32; 3], events: [usize; 4], always: bool) {
        Owner::Hud(form).register(group, scan, modifiers, events, always);
        for event in events.into_iter().filter(|event| *event != 0) {
            obj_direct::ref_release(event);
        }
    }

    /// The local player's dock changes with map type and epoch. Its Ctrl+D
    /// binding is permanent until the next player refresh.
    pub(crate) fn dock(form: Cpp, unit: Option<i32>) {
        use ee_base::input::{bindings::EntityHandle, hotkey::ScanCode};
        use ee_base::lle_enums::ISKeyCode::{kKeyControl, kKeyD, kKeyNone};
        if direct::form(form).is_none() {
            return;
        }
        let scan = kKeyD as u32;
        let modifiers = [kKeyControl as u32, kKeyNone as u32, kKeyNone as u32];
        if let Some(unit) = unit {
            let id = crate::screens::hot_keys::ee_screens_hot_key_unit_selection(unit, false, false, false);
            let event = if id == 0 {
                0
            } else {
                ee_ui::eventobj::event_new(ee_ui::eventobj::EeUiEventKind::Screen, id as usize, 0, 0) as usize
            };
            bind(form, 0, scan, modifiers, [event, 0, 0, 0], false);
            return;
        }
        let entity = |code| EntityHandle::keyboard(ScanCode(code)).0;
        let key = entity(scan);
        let mods = modifiers.map(entity);
        let removed = Shortcuts(form).with(|groups| {
            groups.remove_first(0, |binding| {
                lookup(binding).is_some_and(|h| h.key() == key && [0, 1, 2].map(|i| h.modifier(i)) == mods)
            })
        });
        if let Some(key) = removed {
            EeUiHotKey::destroy(key);
        }
    }

    pub(crate) fn enable(form: Cpp, group: usize, enabled: bool) {
        for b in Shortcuts(form).with(|keys| keys.group(group).to_vec()) {
            if let Some(k) = lookup(b.key) {
                k.set_enabled(enabled);
            }
        }
    }

    pub(crate) fn clear(form: Cpp, group: usize) {
        for binding in Shortcuts(form).with(|keys| keys.take(group)) {
            EeUiHotKey::destroy(binding.key);
        }
    }

    pub(crate) fn destroy(groups: Groups) {
        for binding in groups.0.into_iter().flatten() {
            EeUiHotKey::destroy(binding.key);
        }
    }

    impl HotKeyGroups for Owner<'_> {
        fn groups(&self) -> usize {
            self.with(|keys| keys.0.len())
        }
        fn hot_keys(&self, group: usize) -> usize {
            self.with(|keys| keys.group(group).len())
        }
        fn hot_key(&self, group: usize, index: usize) -> HotKey {
            self.with(|keys| keys.group(group).get(index).map(|b| b.key).unwrap_or_default())
        }
        fn always_fire(&self, key: HotKey) -> bool {
            lookup(key).is_some_and(|k| k.always_fire())
        }
        fn fire(&mut self, key: HotKey) -> bool {
            lookup(key).is_some_and(|k| k.fire_events())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dock_refresh_removes_only_the_first_matching_permanent_shortcut() {
        let mut groups = Groups::default();
        for (group, id) in [(0, 1), (0, 2), (0, 3), (2, 4)] {
            groups.add(group, Binding { key: HotKey(id), always: false, count: 2 });
        }
        assert_eq!(groups.remove_first(0, |key| key.0 > 1), Some(HotKey(2)));
        assert_eq!(groups.group(0).iter().map(|b| b.key.0).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(groups.remove_first(0, |key| key.0 == 4), None);
        assert_eq!(groups.group(2)[0].key, HotKey(4));
    }

    #[test]
    fn selection_shortcuts_sort_by_priority_and_clear_without_removing_permanent_keys() {
        let mut groups = Groups::default();
        let b = |key, always, count| Binding { key: HotKey(key), always, count };
        groups.add(0, b(1, false, 1));
        groups.add(2, b(2, false, 1));
        groups.add(2, b(3, true, 1));
        groups.add(2, b(4, false, 2));
        groups.add(2, b(5, false, 2));
        let order: Vec<_> = groups.group(2).iter().rev().map(|b| b.key.0).collect();
        assert_eq!(order, [3, 5, 4, 2]);
        assert_eq!(groups.take(2).len(), 4);
        assert!(groups.group(2).is_empty());
        assert_eq!(groups.group(0), [b(1, false, 1)]);
    }
}
