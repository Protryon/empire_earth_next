// Operations reached through the live dispatcher in lle_hosts.rs.
tables! {
    manager {
        MgrFormRect => x chains::mgr_form_rect,
        MgrFormId => x chains::mgr_form_id,
        MgrFormCall => x mgr_form_call,
        MgrFormRectCall => x mgr_form_rect_call,
        MgrHotKeysDelete => x chains::mgr_hot_keys_delete,
    }
    form {
        FormManagerProcessEvents => x chains::form_manager_process_events,
        FormNow => x own::now,
    }
}
