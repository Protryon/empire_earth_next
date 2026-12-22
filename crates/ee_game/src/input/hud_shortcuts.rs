//! Main game and editor shortcuts. Permanent bindings survive closing and reopening the HUD.
//! The selection replaces its own group whenever the command panel refreshes.

use crate::input::hotkeyobj::HotKey;
use ee_base::input::hotkey;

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
    use crate::editor::editor_form::EditorForm;
    use crate::input::hotkeyobj::{hotkey as lookup, EeUiHotKey};
    use crate::ui_runtime::game_event::{self, EventKey};
    use ee_base::input::hotkey::{HotKeyEvent, HotKeyGroups};

    /// Keep all form-record access scoped to the operation. Firing a shortcut can
    /// issue a new selection and synchronously replace the command group.
    #[derive(Clone, Copy)]
    pub(crate) struct Shortcuts(usize);
    impl Shortcuts {
        pub(crate) fn for_owner(form: usize) -> Self {
            Self(form)
        }

        fn with<R>(&self, f: impl FnOnce(&mut Groups) -> R) -> R {
            crate::hud::main_form_fields::with_shortcuts(self.0, |slot| f(slot.get_or_insert_with(Default::default)))
                .expect("live shortcut HUD")
        }

        pub(crate) fn release(self) {
            if let Some(groups) = crate::hud::main_form_fields::with_shortcuts(self.0, Option::take).flatten() {
                destroy(*groups);
            }
        }
    }

    /// Take only a short borrow for each lookup. Firing an event can change
    /// the selection and synchronously replace the game's command group.
    pub(crate) enum Owner<'a> {
        Hud(Shortcuts),
        Editor(&'a EditorForm),
    }

    impl Owner<'_> {
        fn with<R>(&self, op: impl FnOnce(&mut Groups) -> R) -> R {
            match self {
                Self::Hud(form) => form.with(op),
                Self::Editor(editor) => op(&mut editor.shortcuts.lock().unwrap_or_else(|e| e.into_inner())),
            }
        }

        pub(crate) fn dispatch(self, world: &mut ee_sim::World) {
            hotkey::fire_hot_keys(&mut Dispatch(self, world));
        }

        fn publish(&self, group: usize, key: HotKey) {
            let Some(h) = lookup(key) else { return };
            let binding = Binding { key, always: h.always_fire(), count: h.key_count() };
            self.with(|keys| keys.add(group, binding));
        }

        /// Retain each event for the binding. The caller owns the original references.
        pub(crate) fn register(
            &self,
            group: u32,
            scan: u32,
            modifiers: [u32; 3],
            events: [Option<EventKey>; 4],
            always: bool,
        ) {
            let target = match self {
                Self::Hud(form) => form.0,
                Self::Editor(editor) => editor.shell(),
            };
            let key = crate::ui_runtime::game_event::shortcuts::bind(target, hotkey::ScanCode(scan));
            let h = lookup(key).expect("freshly registered hot key");
            for (slot, modifier) in modifiers.into_iter().enumerate() {
                if modifier < hotkey::KEY_NONE {
                    h.set_modifier(modifier, slot);
                }
            }
            use HotKeyEvent::*;
            for (kind, event) in [JustPressed, Pressed, JustUnpressed, DoublePressed].into_iter().zip(events) {
                if event.is_some() {
                    h.set_event(kind, event);
                }
            }
            h.set_always_fire(always);
            self.publish(group as usize, key);
        }
    }

    impl Shortcuts {
        pub(crate) fn copy_command(self, key: HotKey) {
            let key = crate::ui_runtime::game_event::shortcuts::copy(self.0, Some(key));
            Owner::Hud(self).publish(2, key);
        }

        pub(crate) fn bind(
            self,
            group: u32,
            scan: u32,
            modifiers: [u32; 3],
            events: [Option<EventKey>; 4],
            always: bool,
        ) {
            Owner::Hud(self).register(group, scan, modifiers, events, always);
            for event in events.into_iter().flatten() {
                game_event::release(event);
            }
        }
    }

    /// The local player's dock changes with map type and epoch. Its Ctrl+D
    /// binding is permanent until the next player refresh.
    pub(crate) fn dock(unit: Option<i32>) {
        use ee_base::input::{entity::Entity, hotkey::ScanCode};
        use ee_base::lle_enums::KeyCode as K;
        let Some(form) = crate::ui_runtime::ui_objects::main_game_form() else { return };
        if crate::ui_runtime::world_form::get(form).is_none() {
            return;
        }
        let form = Shortcuts::for_owner(form.get());
        let scan = K::D as u32;
        let modifiers = [K::Control as u32, K::NoKey as u32, K::NoKey as u32];
        if let Some(unit) = unit {
            let id = crate::input::hot_keys::selection_event(unit, false, false, false);
            let event = crate::ui_host::cpp_direct::screen_event_new(id);
            form.bind(0, scan, modifiers, [event, None, None, None], false);
            return;
        }
        let entity = |code| Entity::key(ScanCode(code)).ok().flatten().map_or(0, Entity::to_raw);
        let key = entity(scan);
        let mods = modifiers.map(entity);
        let removed = form.with(|groups| {
            groups.remove_first(0, |binding| {
                lookup(binding).is_some_and(|h| h.key() == key && [0, 1, 2].map(|i| h.modifier(i)) == mods)
            })
        });
        if let Some(key) = removed {
            EeUiHotKey::destroy(key);
        }
    }

    impl Shortcuts {
        pub(crate) fn enable(self, group: usize, enabled: bool) {
            for b in self.with(|keys| keys.group(group).to_vec()) {
                if let Some(k) = lookup(b.key) {
                    k.set_enabled(enabled);
                }
            }
        }

        pub(crate) fn clear(self, group: usize) {
            for binding in self.with(|keys| keys.take(group)) {
                EeUiHotKey::destroy(binding.key);
            }
        }
    }

    pub(crate) fn destroy(groups: Groups) {
        for binding in groups.0.into_iter().flatten() {
            EeUiHotKey::destroy(binding.key);
        }
    }

    struct Dispatch<'a, 'w>(Owner<'a>, &'w mut ee_sim::World);
    impl HotKeyGroups for Dispatch<'_, '_> {
        type Key = Option<HotKey>;
        fn groups(&self) -> usize {
            self.0.with(|keys| keys.0.len())
        }
        fn hot_keys(&self, group: usize) -> usize {
            self.0.with(|keys| keys.group(group).len())
        }
        fn hot_key(&self, group: usize, index: usize) -> Option<HotKey> {
            self.0.with(|keys| keys.group(group).get(index).map(|b| b.key))
        }
        fn always_fire(&self, key: Option<HotKey>) -> bool {
            key.and_then(lookup).is_some_and(|k| k.always_fire())
        }
        fn fire(&mut self, key: Option<HotKey>) -> bool {
            key.and_then(lookup).is_some_and(|k| k.fire_events(self.1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_data::keys::KeyIssuer;

    #[test]
    fn dock_refresh_removes_only_the_first_matching_permanent_shortcut() {
        let mut groups = Groups::default();
        let mut issuer = KeyIssuer::new();
        let [first, second, third, other] = [(); 4].map(|()| issuer.issue());
        for (group, key) in [(0, first), (0, second), (0, third), (2, other)] {
            groups.add(group, Binding { key, always: false, count: 2 });
        }
        assert_eq!(groups.remove_first(0, |key| key > first), Some(second));
        assert_eq!(groups.group(0).iter().map(|b| b.key).collect::<Vec<_>>(), [first, third]);
        assert_eq!(groups.remove_first(0, |key| key == other), None);
        assert_eq!(groups.group(2)[0].key, other);
    }

    #[test]
    fn selection_shortcuts_sort_by_priority_and_clear_without_removing_permanent_keys() {
        let mut groups = Groups::default();
        let mut issuer = KeyIssuer::new();
        let keys: [HotKey; 5] = [(); 5].map(|()| issuer.issue());
        let b = |key: usize, always, count| Binding { key: keys[key - 1], always, count };
        groups.add(0, b(1, false, 1));
        groups.add(2, b(2, false, 1));
        groups.add(2, b(3, true, 1));
        groups.add(2, b(4, false, 2));
        groups.add(2, b(5, false, 2));
        let order: Vec<_> = groups.group(2).iter().rev().map(|b| b.key).collect();
        assert_eq!(order, [3, 5, 4, 2].map(|key: usize| keys[key - 1]));
        assert_eq!(groups.take(2).len(), 4);
        assert!(groups.group(2).is_empty());
        assert_eq!(groups.group(0), [b(1, false, 1)]);
    }
}
