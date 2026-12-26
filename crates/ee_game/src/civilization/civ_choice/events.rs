/// An event of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CivChoiceEvent {
    Open,
    /// The form's close event (empty).
    Close,
    /// The civilization list's selection changed.
    Select,
    /// Ok (its button, Enter, the keypad's Enter, a double click on the list).
    Ok,
    Cancel,
    /// A button pressed on the civilization list: the statistics cleared without a selection past the first line.
    Clear,
    /// The posted load of the selected civilization, by its file's slot in [`PostedLoads`].
    Load(u8),
}
