//! The kinds of every Rust-made RefCount (R6 WON lobby and network round 45): the 32 bits after the count in a
//! RefCount whose vtable pointer is NULL, read by `ee_won_gstr_free` (ee_won_gui guistrobj.rs) to free it by its
//! maker. The GUI's kinds (0-25) and the network's (from 32) were constants in seven modules of two crates, kept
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
    /// a Rust-made layout (ee_won_gui layoutobj.rs, R6 WON GUI round 49)
    Layout = 12,
    /// a Rust-made text segment (ee_won_gui compmade.rs)
    Segment = 13,
    /// Rust-made component classes (compmade.rs `EeWonMadeClass`, R6 WON GUI round 49)
    Viewport = 14,
    Scroller = 15,
    Tip = 16,
    /// a Rust-made tree item (ee_won_gui compmade.rs)
    TreeItem = 17,
    /// a cursor handle (ee_won_gui cursorobj.rs)
    Cursor = 18,
    /// a native image's display context (ee_won_gui imgobj.rs)
    Context = 19,
    /// more Rust-made component classes (compmade.rs `EeWonMadeClass`)
    Rectangle = 20,
    Rectangle3D = 21,
    Image = 22,
    Label = 23,
    Splitter = 24,
    MultiListHeader = 25,
    /// `TextArea` (R6 WON GUI round 50)
    TextArea = 26,
    /// `ScrollArea`: a query class of compmade.rs (`WONCompCast<ScrollArea>`), never a made object's kind
    ScrollArea = 27,
    /// `ListArea`, `MultiListArea`, `TreeArea`, `PopupMenu` (R6 WON GUI round 51)
    ListArea = 28,
    MultiListArea = 29,
    TreeArea = 30,
    PopupMenu = 31,
    /// `InputBox` (R6 WON GUI round 51; clear of the network's kinds)
    InputBox = 48,
    /// `Scrollbar` (R6 WON GUI round 51)
    Scrollbar = 49,
    /// `ComboBox`, `TabCtrl` (R6 WON GUI round 51)
    ComboBox = 50,
    TabCtrl = 51,
    /// `MSButtonBase`, `WONButton`, `Dialog` (R6 WON round 52)
    MsButton = 52,
    WonButton = 53,
    Dialog = 54,
    /// `ImageButton` (ee_won_gui compmade.rs; with the lobby's caption and cross-promotion buttons, R6 WON round 52)
    ImageButton = 55,
    /// the lobby's network adapter row (`NetworkAdapterListItem`: ee_won_gui compmade.rs, R6 WON round 52)
    AdapterRow = 56,
    /// an image handle (`Image`, `StretchImage`, `StretchCenterImage`: ee_won_gui imgobj.rs, R6 WON round 52)
    ImageHandle = 60,
    /// a font (`Font`: ee_won_gui platfont.rs, R6 WON round 52)
    Font = 61,
    /// a colour scheme (`ColorScheme`: ee_won_gui gfxrun.rs, R6 WON round 52)
    ColorScheme = 62,
    /// `RootContainer` (ee_won_gui compmade.rs, R6 WON round 52)
    Root = 63,
    /// `Window` (ee_won_gui gamewin.rs, R6 WON round 52)
    Window = 64,
    /// `MenuItem` (ee_won_gui compmade.rs, R6 WON round 52)
    MenuItem = 65,
    /// `ComponentListItem` (ee_won_gui compmade.rs, R6 WON round 52)
    CompItem = 66,
    /// `RustRow`, `RustTextRow`: a list row over a Rust row (ee_won_gui compmade.rs, R6 WON round 52)
    RustRow = 67,
    RustTextRow = 72,
    /// `BrowserComponent` (ee_won_gui compmade.rs, R6 WON round 52)
    Browser = 73,
    /// the game's `WindowManager` (ee_won_gui gamewin.rs `new_manager`, R6 WON round 54)
    WindowManager = 74,
    /// `ScreenContainer` (ee_won_gui compmade.rs, R6 WON round 56)
    ScreenContainer = 75,
    /// a network completion (opobj.rs)
    Completion = 32,
    /// an HTTP connection's or session's reference (rustref.rs, R6 WON lobby and network round 46)
    RustRef = 33,
    /// a server list's context (servctx.rs, R6 WON lobby and network round 46)
    ServerContext = 34,
    /// the op, socket and routing classes the game makes (netmade.rs, R6 WON round 53): `AsyncOp`, `SocketOp`,
    /// `UDPManagerRecvOp`, `UDPManagerSendRecvOp`, `RoutingOp`, `RustServerOp` (the ops, in this order: netmade.rs
    /// frees by it), `AsyncSocket`, `QueueSocket`, `BlockingSocket`, `LobbyLanSocket`, `RoutingConnection` and
    /// `UDPManager`
    NetOp = 35,
    NetSocketOp = 36,
    NetUdpRecvOp = 37,
    NetUdpSendRecvOp = 38,
    NetRouteOp = 39,
    NetHostOp = 40,
    NetSocket = 41,
    NetQueueSocket = 42,
    NetBlockingSocket = 43,
    NetLanSocket = 44,
    NetRouteConn = 45,
    NetUdpManager = 46,
    /// a Rust object of a higher crate held by a RefCount ([`boxed_new`]; the lobby's saved-game transfer,
    /// `EELobbyFileTransfer`: R6 WON round 54)
    Boxed = 47,
    /// the chat's link (ee_won_gui compmade.rs `EeWonMadeLink`, R6 WON round 55)
    ChatLink = 90,
    /// a plain `ConfigObject` of the game (cfgobject.rs `made_new`: R6 WON round 55)
    CfgObject = 100,
    /// a game `ConfigObject` subclass over one Rust object (cfgobject.rs `made_new_ext`: ResourceConfig, LobbyConfig)
    CfgObjectExt = 101,
    /// a game `ComponentConfig` (ee_won_gui compcfg.rs `made_new`)
    CompCfg = 102,
    /// a Rust-made RefCount with two pointer slots (`data` at +16, `extra` at +24; [`boxed_new_extra`]: model
    /// shells, `LobbyGame` with `mEE`, `LobbyLanClient` with `mSocket`, R6 WON round 56)
    BoxedExtra = 103,
}

impl EeWonRcKind {
    /// Whether a Rust-made RefCount of the kind `raw` is the network's (freed by [`crate::rckind::free_net`]).
    pub const fn is_net(raw: u32) -> bool {
        raw == Self::Completion as u32
            || raw == Self::RustRef as u32
            || raw == Self::ServerContext as u32
            || raw == Self::Boxed as u32
            || raw == Self::CfgObject as u32
            || raw == Self::CfgObjectExt as u32
            || raw == Self::BoxedExtra as u32
            || crate::netmade::is_made(raw)
    }
}

/// Frees a Rust-made RefCount of a network kind at its last reference (ee_won_gui guistrobj.rs `ee_won_gstr_free`
/// gives it here by its kind).
///
/// # Safety
/// `p` is a Rust-made RefCount of a network kind ([`EeWonRcKind::is_net`]) whose last reference went.
pub unsafe fn free_net(p: *mut std::ffi::c_void, kind: u32) {
    if kind == EeWonRcKind::Boxed as u32 {
        // SAFETY: the contract: one boxed_new made
        let b = unsafe { Box::from_raw(p as *mut RcBoxed) };
        // SAFETY: its object, freed once by the free it was made with
        unsafe { (b.free)(b.data) };
    } else if kind == EeWonRcKind::BoxedExtra as u32 {
        // SAFETY: the contract: one boxed_new_extra made
        let b = unsafe { Box::from_raw(p as *mut RcBoxedExtra) };
        // SAFETY: its objects, freed once by the free it was made with
        unsafe { (b.free)(b.data, b.extra) };
    } else if kind == EeWonRcKind::CfgObjectExt as u32 {
        // SAFETY: the contract: one cfgobject.rs made
        unsafe { crate::cfgobject::free_made_ext(p) }
    } else if kind == EeWonRcKind::CfgObject as u32 {
        // SAFETY: the contract: one cfgobject.rs made
        unsafe { crate::cfgobject::free_made(p) }
    } else if crate::netmade::is_made(kind) {
        // SAFETY: the contract: one netmade.rs made
        unsafe { crate::netmade::free_rc(p) }
    } else if kind == EeWonRcKind::ServerContext as u32 {
        // SAFETY: the contract: one servctx.rs made
        unsafe { crate::servctx::free_rc(p) }
    } else if kind == EeWonRcKind::RustRef as u32 {
        // SAFETY: the contract: one rustref.rs made
        unsafe { crate::rustref::free_rc(p) }
    } else {
        // SAFETY: the contract: one opobj.rs made
        unsafe { crate::opobj::ee_won_completion_free_rc(p) }
    }
}

impl EeWonRcKind {
    /// The kind's number (the RefCount's 32 bits).
    pub const fn raw(self) -> u32 {
        self as u32
    }
}

/// A RefCount without a vtable over a Rust object of another crate ([`EeWonRcKind::Boxed`]): freed with its
/// object at its last reference.
#[repr(C)]
struct RcBoxed {
    vtable: *const std::ffi::c_void,
    refs: i32,
    kind: u32,
    data: *mut std::ffi::c_void,
    free: unsafe fn(*mut std::ffi::c_void),
}

/// A new RefCount (no reference yet) whose object `make` makes from the RefCount itself, freed by `free`.
pub fn boxed_new(
    make: impl FnOnce(*mut std::ffi::c_void) -> *mut std::ffi::c_void,
    free: unsafe fn(*mut std::ffi::c_void),
) -> *mut std::ffi::c_void {
    let r = Box::into_raw(Box::new(RcBoxed {
        vtable: std::ptr::null(),
        refs: 0,
        kind: EeWonRcKind::Boxed.raw(),
        data: std::ptr::null_mut(),
        free,
    }));
    // SAFETY: the new RefCount, its object set once
    unsafe { (*r).data = make(r.cast()) };
    r.cast()
}

/// The object of a RefCount [`boxed_new`] made.
///
/// # Safety
/// `r` is a live RefCount [`boxed_new`] made.
pub unsafe fn boxed_data(r: *const std::ffi::c_void) -> *mut std::ffi::c_void {
    // SAFETY: the contract
    unsafe { (*(r as *const RcBoxed)).data }
}

/// A RefCount without a vtable over a Rust object (`data` at +16) and a second pointer (`extra` at +24)
/// ([`EeWonRcKind::BoxedExtra`]): freed with its objects at its last reference.
#[repr(C)]
struct RcBoxedExtra {
    vtable: *const std::ffi::c_void,
    refs: i32,
    kind: u32,
    data: *mut std::ffi::c_void,
    extra: *mut std::ffi::c_void,
    free: unsafe fn(*mut std::ffi::c_void, *mut std::ffi::c_void),
}

/// A new RefCount (no reference yet) whose `(data, extra)` `make` makes from the RefCount itself, freed by `free`.
pub fn boxed_new_extra(
    make: impl FnOnce(*mut std::ffi::c_void) -> (*mut std::ffi::c_void, *mut std::ffi::c_void),
    free: unsafe fn(*mut std::ffi::c_void, *mut std::ffi::c_void),
) -> *mut std::ffi::c_void {
    let r = Box::into_raw(Box::new(RcBoxedExtra {
        vtable: std::ptr::null(),
        refs: 0,
        kind: EeWonRcKind::BoxedExtra.raw(),
        data: std::ptr::null_mut(),
        extra: std::ptr::null_mut(),
        free,
    }));
    let (data, extra) = make(r.cast());
    // SAFETY: the new RefCount, its slots set once
    unsafe {
        (*r).data = data;
        (*r).extra = extra;
    }
    r.cast()
}

/// The second pointer (`extra`, at +24) of a RefCount [`boxed_new_extra`] made.
///
/// # Safety
/// `r` is a live RefCount [`boxed_new_extra`] made.
pub unsafe fn boxed_extra(r: *const std::ffi::c_void) -> *mut std::ffi::c_void {
    // SAFETY: the contract
    unsafe { (*(r as *const RcBoxedExtra)).extra }
}

/// Sets the second pointer (`extra`, at +24) of a RefCount [`boxed_new_extra`] made.
///
/// # Safety
/// `r` is a live RefCount [`boxed_new_extra`] made.
pub unsafe fn boxed_set_extra(r: *mut std::ffi::c_void, extra: *mut std::ffi::c_void) {
    // SAFETY: the contract
    unsafe { (*(r as *mut RcBoxedExtra)).extra = extra };
}
