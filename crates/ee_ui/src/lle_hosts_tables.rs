// Operations reached through the live dispatcher in lle_hosts.rs.
tables! {
    manager {
        MgrFormRect => x chains::mgr_form_rect,
        MgrFormId => x chains::mgr_form_id,
        MgrFormCall => x mgr_form_call,
        MgrFormRectCall => x mgr_form_rect_call,
        MgrKeyboardShouldUpdate => x input::keyboard_should_update,
        MgrMouseShouldUpdate => x input::mouse_should_update,
        MgrHotKeyPoll => x polls::hot_key,
        MgrHotKeysDelete => x chains::mgr_hot_keys_delete,
    }
    form {
        FormManagerProcessEvents => x chains::form_manager_process_events,
        FormNow => x own::now,
    }
}
