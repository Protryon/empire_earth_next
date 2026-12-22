//! Plain screen state of the UI thread.
//! Handle lifetimes still belong to the UI flow that created the object.
use ee_base::fs::path_obj::FsPath;
use ee_sim::world::unit_class_fields::SoundObjectHandle;
use std::cell::Cell;

/// What the screens keep between calls. Each part is used by one sequence of screen calls.
#[derive(Clone, Copy)]
pub(crate) struct Kept {
    /// The random map options' copy of the game options, 0 before the first.
    pub(crate) lobby_copy: usize,
    /// The protocol the summary's reports go through, 0 for none.
    pub(crate) reports_protocol: usize,
    /// The unit the debug sound panel has selected, 0 for none.
    pub(crate) debug_unit: usize,
    /// The sound of that unit's class or model.
    pub(crate) debug_sound: SoundObjectHandle,
}

impl Kept {
    const NONE: Kept = Kept { lobby_copy: 0, reports_protocol: 0, debug_unit: 0, debug_sound: SoundObjectHandle::NONE };
}

thread_local! {
    static KEPT: Cell<Kept> = const { Cell::new(Kept::NONE) };
}

pub(crate) fn kept() -> Kept {
    #[cfg(not(test))]
    crate::ui_runtime::ui_objects::check_ui_thread("the screens' kept values");
    KEPT.get()
}

pub(crate) fn keep(change: impl FnOnce(&mut Kept)) {
    let mut kept = kept();
    change(&mut kept);
    KEPT.set(kept);
}

// Reset and the picker enumerate synchronously on the UI thread. Keep
// the paths on that thread with their result lists and drop the copied
// directory specs at the end of each enumeration.
thread_local! {
    static EDITOR_PATHS: std::cell::RefCell<[FsPath; 2]> = Default::default();
    static PICKER_PATH: std::cell::RefCell<FsPath> = Default::default();
}

pub(crate) fn with_campaign_path<R>(index: u32, f: impl FnOnce(&mut FsPath) -> R) -> R {
    EDITOR_PATHS.with_borrow_mut(|paths| f(&mut paths[index.min(1) as usize]))
}

pub(crate) fn with_picker_path<R>(f: impl FnOnce(&mut FsPath) -> R) -> R {
    PICKER_PATH.with_borrow_mut(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_scenario_and_picker_directories_are_independent() {
        let directory = ee_base::fs::spec::TempSpec::startup();
        with_campaign_path(1, |path| path.add_directory(&directory.0, true));
        assert_eq!(with_campaign_path(0, |path| path.directory_count()), 0);
        assert_eq!(with_picker_path(|path| path.directory_count()), 0);
        assert_eq!(with_campaign_path(u32::MAX, |path| path.directory_count()), 1);
        with_campaign_path(1, |path| *path = FsPath::default());
        assert_eq!(with_campaign_path(1, |path| path.directory_count()), 0);
    }

    #[test]
    fn keeping_a_value_changes_only_that_value() {
        keep(|k| k.lobby_copy = 10);
        keep(|k| k.debug_unit = 11);
        assert_eq!((kept().lobby_copy, kept().debug_unit, kept().reports_protocol), (10, 11, 0));
        keep(|k| k.lobby_copy = 0);
        assert_eq!((kept().lobby_copy, kept().debug_unit), (0, 11));
        assert!(kept().debug_sound.is_null());
    }
}
