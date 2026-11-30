//! The kinds of every Rust-made RefCount (R6 WON lobby and network round 45): the 32 bits after the count in a
//! RefCount whose vtable pointer is NULL, read by `ee_won_gstr_free` (ee_won_gui guistrobj.rs) to free it by its
//! maker. The GUI's kinds (0-11) and the network's (from 32) were constants in seven modules of two crates, kept
//! apart by an assert; one network completion once took the GUI's kind 6 and was freed as a component. They are
//! one enum here, in the lower crate both read: two kinds with the same number fail the build (E0081).

/// A Rust-made RefCount's kind.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonRcKind {
    /// a GUI text (`GUIStringData`, ee_won_gui guistrobj.rs)
    Text = 0,
    /// a window event (ee_won_gui wmobj.rs)
    WindowEvent = 1,
    /// a sound (ee_won_gui soundobj.rs)
    Sound = 2,
    /// a game wrapped text (ee_won_gui wrapobj.rs)
    Wrap = 3,
    /// a listener (ee_won_gui listenobj.rs)
    Listener = 4,
    /// a component event, the lobby's events too (ee_won_gui compobj.rs)
    CompEvent = 5,
    /// the Rust-made components' classes (ee_won_gui compmade.rs `EeWonMadeClass`, in this order)
    Component = 6,
    LayoutPoint = 7,
    Container = 8,
    Button = 9,
    TabBar = 10,
    /// a Rust-made text list item (ee_won_gui compmade.rs)
    TextItem = 11,
    /// a network completion (opobj.rs)
    Completion = 32,
}

impl EeWonRcKind {
    /// The kind's number (the RefCount's 32 bits).
    pub const fn raw(self) -> u32 {
        self as u32
    }
}
