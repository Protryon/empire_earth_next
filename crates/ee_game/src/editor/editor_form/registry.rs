//! Registered editor models outlive any synchronous callback that borrowed them.

use super::EditorForm;
use crate::editor::editor_groups::{EditorPage, TabKey};
use crate::ui_runtime::world_form::FormKey;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) struct EditorRegistry(Mutex<State>);

struct State {
    by_form: BTreeMap<FormKey, Arc<EditorForm>>,
    current: Option<Arc<EditorForm>>,
}

impl EditorRegistry {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(State { by_form: BTreeMap::new(), current: None }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn register(
        &self,
        shell: FormKey,
        #[cfg(not(test))] owner: &'static crate::sim_world::WorldCell,
        session: Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) -> Arc<EditorForm> {
        let editor = Arc::new(EditorForm::new(
            shell,
            #[cfg(not(test))]
            owner,
            session,
        ));
        let mut state = self.state();
        state.by_form.insert(shell, editor.clone());
        state.current = Some(editor.clone());
        editor
    }

    pub(crate) fn current(&self) -> Option<Arc<EditorForm>> {
        self.state().current.clone()
    }

    /// The editor `form`, also while its resources are released, as long as it is the current one.
    pub(crate) fn find(&self, form: FormKey) -> Option<Arc<EditorForm>> {
        let state = self.state();
        let current = || state.current.as_ref().filter(|editor| editor.shell() == form);
        state.by_form.get(&form).or_else(current).cloned()
    }

    /// The tab `page` of the editor `form`. A command without a form means the current editor, also while
    /// the world stack is still opening it.
    pub(crate) fn tab(&self, form: Option<FormKey>, page: EditorPage) -> Option<TabKey> {
        let state = self.state();
        let editor = match form {
            Some(form) => state.by_form.get(&form),
            None => state.current.as_ref(),
        };
        Some(editor?.tab(page))
    }

    /// Hold the lock for a snapshot so destruction cannot change its source.
    pub(crate) fn read<T>(&self, shell: FormKey, read: impl FnOnce(&EditorForm) -> T) -> Option<T> {
        let state = self.state();
        Some(read(state.by_form.get(&shell)?))
    }

    /// A lifecycle or input callback can switch tabs and reenter the registry.
    pub(crate) fn dispatch<T>(&self, shell: FormKey, callback: impl FnOnce(&EditorForm) -> T) -> Option<T> {
        let editor = self.state().by_form.get(&shell)?.clone();
        Some(callback(&editor))
    }

    /// Stop new dispatch before releasing actions. Release callbacks still need
    /// the current editor and can install another one before returning.
    pub(crate) fn destroy(&self, shell: FormKey, release: impl FnOnce(&EditorForm)) -> Option<()> {
        let editor = self.state().by_form.remove(&shell)?;
        release(&editor);
        let mut state = self.state();
        if state.current.as_ref().is_some_and(|current| Arc::ptr_eq(current, &editor)) {
            state.current = None;
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(key: usize) -> FormKey {
        FormKey::from_word(key).unwrap()
    }

    #[test]
    fn keyed_commands_never_fall_through_to_another_editors_tab() {
        let registry = EditorRegistry::new();
        let page = EditorPage::Elevation;
        registry.register(form(12), Default::default());
        registry.register(form(13), Default::default());
        assert_eq!(registry.tab(Some(form(12)), page), Some(TabKey { form: form(12), page }));
        assert_eq!(registry.tab(None, page), Some(TabKey { form: form(13), page }));
        registry.destroy(form(12), |_| {}).unwrap();
        assert_eq!(registry.tab(Some(form(12)), page), None);
        assert_eq!(registry.tab(Some(form(13)), page), Some(TabKey { form: form(13), page }));
    }

    #[test]
    fn replacing_an_editor_during_release_preserves_the_replacement_and_running_callback() {
        let registry = EditorRegistry::new();
        let session = Arc::new(ee_sim::world::game_hooks::SharedWorld::default());
        let old = Arc::downgrade(&registry.register(form(12), session.clone()));
        registry
            .dispatch(form(12), |editor| {
                registry
                    .destroy(form(12), |released| {
                        assert!(core::ptr::eq(editor, released));
                        assert_eq!(registry.read(form(12), EditorForm::shell), None);
                        assert!(Arc::ptr_eq(&old.upgrade().unwrap(), &registry.current().unwrap()));
                        assert!(core::ptr::eq(released, registry.find(form(12)).unwrap().as_ref()));
                        assert!(registry.find(form(13)).is_none());
                        registry.register(form(12), Default::default());
                    })
                    .unwrap();
                assert!(core::ptr::eq(editor, old.upgrade().unwrap().as_ref()));
                assert!(Arc::ptr_eq(&editor.session, &session));
                assert!(!Arc::ptr_eq(&registry.current().unwrap().session, &session));
                assert_eq!(registry.read(form(12), EditorForm::shell), Some(form(12)));
            })
            .unwrap();
        assert!(old.upgrade().is_none());
        assert_eq!(registry.current().unwrap().shell(), form(12));
        assert!(Arc::ptr_eq(&registry.find(form(12)).unwrap(), &registry.current().unwrap()));
        registry.destroy(form(12), |_| {}).unwrap();
        assert!(registry.current().is_none() && registry.find(form(12)).is_none());
        assert_eq!(registry.destroy(form(12), |_| panic!("released twice")), None);
    }
}
