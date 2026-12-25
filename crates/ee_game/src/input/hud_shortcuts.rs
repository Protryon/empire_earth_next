//! Main game and editor shortcuts. Permanent bindings survive closing and reopening the HUD.
//! The selection replaces its own group whenever the command panel refreshes.

use crate::input::hotkeyobj::HotKey;
use ee_base::input::hotkey::{self, ScanCode};
use ee_base::lle_enums::KeyCode;

/// A form shortcut keeps the position of each modifier. The HUD and
/// editor use two slots, and an editor mod can supply a third.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chord {
    key: KeyCode,
    modifiers: [Option<KeyCode>; 3],
}

impl Chord {
    pub(crate) fn new(key: KeyCode, [first, second]: [Option<KeyCode>; 2]) -> Self {
        Self { key, modifiers: [first, second, None] }
    }

    pub(crate) fn from_mod(key: KeyCode, modifiers: &[KeyCode]) -> Self {
        Self { key, modifiers: std::array::from_fn(|i| modifiers.get(i).copied()) }
    }

    fn scan(self) -> ScanCode {
        ScanCode(self.key as u32)
    }

    fn modifier_scans(self) -> [Option<ScanCode>; 3] {
        self.modifiers.map(|m| m.map(|k| ScanCode(k as u32)).filter(|s| s.0 < hotkey::KEY_NONE))
    }
}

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
    use crate::ui_runtime::game_event::UiEvent;
    use crate::ui_runtime::world_form::FormKey;
    use ee_base::input::hotkey::{HotKeyEvent, HotKeyGroups};

    /// Keep all form-record access scoped to the operation. Firing a shortcut can
    /// issue a new selection and synchronously replace the command group.
    #[derive(Clone, Copy)]
    pub(crate) struct Shortcuts(Option<FormKey>);
    impl Shortcuts {
        pub(crate) fn for_owner(form: Option<FormKey>) -> Self {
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
                Self::Editor(editor) => op(&mut editor.shortcuts.borrow_mut()),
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

        pub(crate) fn register(&self, group: u32, chord: Chord, events: [Option<UiEvent>; 4], always: bool) {
            let target = match self {
                Self::Hud(form) => form.0,
                Self::Editor(editor) => Some(editor.shell()),
            };
            let key = crate::ui_runtime::game_event::shortcuts::bind(target, chord.scan());
            let h = lookup(key).expect("freshly registered hot key");
            for (slot, modifier) in chord.modifier_scans().into_iter().enumerate() {
                if let Some(scan) = modifier {
                    h.set_modifier(scan.0, slot);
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

        pub(crate) fn bind(self, group: u32, chord: Chord, events: [Option<UiEvent>; 4], always: bool) {
            Owner::Hud(self).register(group, chord, events, always);
        }
    }

    /// The local player's dock changes with map type and epoch. Its Ctrl+D
    /// binding is permanent until the next player refresh.
    pub(crate) fn dock(unit: Option<ee_sim::ids::ClassId>) {
        use ee_base::input::entity::Entity;
        use ee_base::lle_enums::KeyCode as K;
        let Some(form) = crate::ui_runtime::ui_objects::main_game_form() else { return };
        if crate::ui_runtime::world_form::get(form).is_none() {
            return;
        }
        let form = Shortcuts::for_owner(Some(form));
        let chord = Chord::new(K::D, [Some(K::Control), None]);
        if unit.is_some() {
            let select = crate::input::hot_keys::Shortcut::units(unit, false, false, false);
            let event = UiEvent::new(crate::ui_runtime::cpp_events::ScreenEvent::Shortcut(select));
            form.bind(0, chord, [Some(event), None, None, None], false);
            return;
        }
        let entity = |scan| Entity::key(scan).ok().flatten().map_or(0, Entity::to_raw);
        let key = entity(chord.scan());
        let mods = chord.modifier_scans().map(|modifier| modifier.map_or(0, entity));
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
    fn a_missing_first_modifier_does_not_move_the_second_into_its_slot() {
        use ee_base::lle_enums::KeyCode as K;
        let chord = Chord::new(K::D, [None, Some(K::Control)]);
        assert_eq!(chord.scan(), ScanCode(0x20));
        assert_eq!(chord.modifier_scans(), [None, Some(ScanCode(0xe0)), None]);
        let empty = Chord::new(K::Escape, [Some(K::NoKey), None]);
        assert_eq!(empty.modifier_scans(), [None; 3]);
    }

    #[test]
    fn editor_mods_keep_up_to_three_modifiers_in_order() {
        use ee_base::lle_enums::KeyCode as K;
        let mods = [K::Shift, K::Alt, K::Control, K::D];
        for len in 0..=4 {
            let chord = Chord::from_mod(K::T, &mods[..len]);
            assert_eq!(chord.scan(), ScanCode(0x14));
            assert_eq!(
                chord.modifier_scans(),
                std::array::from_fn(|i| {
                    if i < len {
                        Some(ScanCode(mods[i] as u32))
                    } else {
                        None
                    }
                })
            );
        }
    }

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
