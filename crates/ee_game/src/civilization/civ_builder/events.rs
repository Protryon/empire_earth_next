use crate::menu::menu_event::screen_events;

screen_events! {
    /// An event of a control of the builder or of its load, save or name dialog.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub enum CivBuilderEvent {
        ShowChangeName = 0x0701,
        AcceptChangeName = 0x0702,
        ShowLoad = 0x0703,
        AcceptLoad = 0x0704,
        ShowSave = 0x0705,
        CancelSave = 0x0706,
        CancelLoad = 0x0707,
        CancelName = 0x0708,
        AcceptSave = 0x0709,
        SaveNameSelected = 0x070a,
        PurchasedSelected = 0x070b,
        PotentialSelected = 0x070c,
        Purchase = 0x070d,
        Returned = 0x070e,
        UpdateControls = 0x070f,
        CancelChanges = 0x0710,
        AcceptChanges = 0x0711,
        /// The load and save dialogs' delete buttons.
        Delete = 0x0712,
    }
}
