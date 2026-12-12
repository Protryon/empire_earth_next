// The tables (lle_hosts.rs; UI lane round 14): per class, its ops' C++ shims.
tables! {
    /// the manager's calls out (a the form, event, bitmap, texture, lock or sound instance)
    manager {
        MgrFormRect => x chains::mgr_form_rect,
        MgrFormId => x chains::mgr_form_id,
        MgrFormKeyboard => x chains::mgr_form_keyboard,
        MgrFormMouse => x chains::mgr_form_mouse,
        MgrFormCall => x mgr_form_call,
        MgrFormRectCall => x mgr_form_rect_call,
        PartRect => x chains::mgr_part_rect,
        MgrKeyboardShouldUpdate => x input::keyboard_should_update,
        MgrMouseShouldUpdate => x input::mouse_should_update,
        MgrHotKeyPoll => x polls::hot_key,
        MgrHotKeysDelete => x chains::mgr_hot_keys_delete,
        BitmapRelease => x chains::ref_release_a,
    }
    /// the form's calls out (a the control, group, background, hot key, event, table or other object)
    form {
        FormCtlEntityType => x crate::lle_cpp::gecalls::form_ctl_entity_type,
        FormCtlDisplayMode => x chains::form_ctl_display_mode,
        FormCtlDirty => x chains::form_ctl_dirty,
        FormCtlIndex => x chains::form_ctl_index,
        FormCtlId => x chains::form_ctl_id,
        FormCtlTabable => x chains::part_tabable,
        PartRect => x chains::form_part_rect,
        PartCopyData => x chains::part_copy_data,
        FormCtlSetDirty => x chains::ctl_form_ctl_set_dirty,
        FormCtlHide => x chains::part_hide,
        FormCtlTabbedFrom => x chains::part_tabbed_from,
        FormCtlTabbedTo => x chains::part_tabbed_to,
        FormCtlFireTrigger => x chains::form_ctl_fire_trigger,
        FormCtlReleaseMouse => x chains::form_ctl_release_mouse,
        FormCtlReleaseKeyboard => x chains::form_ctl_release_keyboard,
        FormGroupEnabled => x chains::form_group_enabled,
        FormGroupCount => x chains::form_group_count,
        FormGroupEntity => x chains::form_group_entity,
        FormGroupNew => x crate::lle_cpp::gecalls::form_group_new,
        FormGroupDelete => x crate::lle_cpp::gecalls::form_group_delete,
        FormWindowWidth => x crate::lle_cpp::gecalls::form_window_width,
        FormWindowHeight => x crate::lle_cpp::gecalls::form_window_height,
        FormManagerProcessEvents => x chains::form_manager_process_events,
        FormManagerAddDirty => x chains::form_manager_add_dirty,
        FormNow => x own::now,
        RhombusCreate => x ge::rhombus_create,
        RhombusDelete => x ge::rhombus_delete,
    }
}
