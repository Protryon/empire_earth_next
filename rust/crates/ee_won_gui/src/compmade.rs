//! Components Rust makes (R6 WON GUI round 46: the C++ hosts' `new Component`, `new LayoutPoint`, `new Container`,
//! `new Button` and `new TabBar`): a C++ RefCount without a vtable laid out as the class (compmem.rs's block after
//! RefCount's head, then the class's members), its class the kind in RefCount's padding, as round 44's events. C++
//! reads and calls it as the class (none of them has a virtual but the destructor, round 45's component handle);
//! `RefCount::Release` gives its last reference to `ee_won_gstr_free`, which frees it here by its kind (the class's
//! destructors' statements, most derived first). A C++ `dynamic_cast` of a component that may be one of these is
//! `WONCompCast` (WONLobbyGUI.h), which asks `ee_won_comp_made_is`.

use std::ffi::c_void;

use crate::compmem::EeWonCompMembers;
use crate::compobj::{ee_won_comp_extra_free, EeWonCompCall as K, EeWonCompExtraData};

/// The class of a Rust-made component (its kind as a Rust RefCount: guistrobj.rs's texts are 0, ..., compobj.rs's
/// component events 5).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonMadeClass {
    /// not a Rust-made component's class (a C++ class's `WONCompCast` asks with it: never one)
    None = 0,
    Component = 6,
    LayoutPoint = 7,
    Container = 8,
    Button = 9,
    TabBar = 10,
    /// `ScrollAreaViewport` (R6 WON GUI round 49): a container, its scroll area in its Rust container
    Viewport = 14,
    /// `ScrollbarScroller` (round 49): a container, its Rust scroller in `mRust` (the tail's first word)
    Scroller = 15,
    /// `ListAreaToolTip` (round 49): `mListArea` and `mItem` (held) in the tail
    Tip = 16,
    /// `RectangleComponent` (round 49): `mSolidColor`, `mOutlineColor` in the tail, its paint layer
    Rectangle = 20,
    /// `RectangleComponent3D` (round 49): the solid, light and dark colours, `mThickness` and `mUp` in the tail, its
    /// paint layer
    Rectangle3D = 21,
    /// `ImageComponent` (round 49): `mImage` (held), `mTile`, `mStretch` in the tail, its paint layer
    Image = 22,
    /// `Label` (round 49): `mWrappedText` (held), `mBackground` (its record, image and component held) and `mRust`
    /// in the tail
    Label = 23,
    /// `Splitter` (round 49): a container, its Rust splitter in `mRust` (the tail's first word)
    Splitter = 24,
    /// `MultiListHeader` (round 49): a container, its Rust header in `mHead` (the tail's first word)
    MultiListHeader = 25,
}

/// A Rust-made component: the vtable pointer (NULL), the count, the class, Component's members, and its class's
/// pointer member (Button's `mBtn`, TabBar's `mBar`; unused for the others) and a spare.
#[repr(C)]
struct Made {
    vtable: *const c_void,
    refs: i32,
    class: u32,
    m: EeWonCompMembers,
    tail: [isize; 6],
}
const _: () = assert!(std::mem::offset_of!(Made, m) == crate::compmem::EE_WON_COMP_MEMBERS_AT);
const _: () = assert!(std::mem::offset_of!(Made, tail) == crate::records::EE_WON_COMPONENT_SIZE);

fn class_of(c: isize) -> EeWonMadeClass {
    if c == 0 {
        return EeWonMadeClass::None;
    }
    // SAFETY: a live component (the callers' contract): its first word is its vtable pointer
    if unsafe { *(c as *const usize) } != 0 {
        return EeWonMadeClass::None;
    }
    // SAFETY: a Rust RefCount: the kind after the count
    let k = unsafe { (*(c as *const Made)).class };
    use EeWonMadeClass as M;
    [
        M::Component,
        M::LayoutPoint,
        M::Container,
        M::Button,
        M::TabBar,
        M::Viewport,
        M::Scroller,
        M::Tip,
        M::Rectangle,
        M::Rectangle3D,
        M::Image,
        M::Label,
        M::Splitter,
        M::MultiListHeader,
    ]
    .into_iter()
    .find(|m| *m as u32 == k)
    .unwrap_or(M::None)
}

/// Whether the Rust RefCount `p` (one with no vtable) is a Rust-made component (guistrobj.rs's free asks).
pub(crate) fn is_made(kind: u32) -> bool {
    (EeWonMadeClass::Component as u32..=EeWonMadeClass::TabBar as u32).contains(&kind)
        || (EeWonMadeClass::Viewport as u32..=EeWonMadeClass::Tip as u32).contains(&kind)
        || (EeWonMadeClass::Rectangle as u32..=EeWonMadeClass::MultiListHeader as u32).contains(&kind)
}

/// Whether the component `c` is a Rust-made one of class `class` or of a class derived from it (`dynamic_cast` on
/// it: a Button and a TabBar are Components, a TabBar a Container, a LayoutPoint a Component).
#[no_mangle]
pub extern "C" fn ee_won_comp_made_is(c: *const c_void, class: EeWonMadeClass) -> bool {
    use EeWonMadeClass as M;
    let k = class_of(c as isize);
    match class {
        M::None => false,
        M::Component => k != M::None,
        M::Container => {
            matches!(k, M::Container | M::TabBar | M::Viewport | M::Scroller | M::Splitter | M::MultiListHeader)
        }
        _ => k == class,
    }
}

/// A new component of `class` (no reference yet), Component's constructor's statements, then its class's.
fn make(class: EeWonMadeClass) -> isize {
    let m = Box::into_raw(Box::new(Made {
        vtable: std::ptr::null(),
        refs: 0,
        class: class as u32,
        m: EeWonCompMembers::default(),
        tail: [0; 6],
    }));
    m as isize
}

/// A new component of the plain class `k` (a config's allocator; no reference yet): a Component for any other.
pub(crate) fn new_of(k: EeWonMadeClass) -> isize {
    match k {
        EeWonMadeClass::LayoutPoint => new_layout_point(),
        EeWonMadeClass::Container => new_container(),
        EeWonMadeClass::Rectangle => new_rectangle(),
        EeWonMadeClass::Rectangle3D => new_rectangle_3d(true, 2),
        EeWonMadeClass::Image => new_image_component(0, false),
        EeWonMadeClass::Label => new_label(),
        EeWonMadeClass::Splitter => new_splitter(),
        EeWonMadeClass::MultiListHeader => new_multi_header(),
        _ => new_component(),
    }
}

/// `new Component`.
pub(crate) fn new_component() -> isize {
    make(EeWonMadeClass::Component)
}

/// `new LayoutPoint` (left, top, width and height 0: `SetPosSize(0, 0, 0, 0)`).
pub(crate) fn new_layout_point() -> isize {
    let c = make(EeWonMadeClass::LayoutPoint);
    let s = [0i32, 0];
    // SAFETY: the new component; the call re-enters through Component's entry
    unsafe {
        crate::compobj::ee_won_comp_call(
            c as *mut c_void,
            crate::compobj::host(),
            K::SetPosSize,
            0,
            0,
            s.as_ptr() as isize,
        )
    };
    c
}

/// Container's constructor on the new component `c` (the Rust container: no host in the game, every op its own).
fn container(c: isize) {
    // SAFETY: the new component
    let ct = unsafe { crate::ctobj::ee_won_ct_make(c as *mut c_void, None, None, false) };
    // SAFETY: the new component
    unsafe { (*(c as *mut Made)).m.ct = ct as isize };
}

/// `new Container`.
pub(crate) fn new_container() -> isize {
    let c = make(EeWonMadeClass::Container);
    container(c);
    c
}

/// `new Button` (the Rust button: its click sound its own, no host in the game).
pub(crate) fn new_button() -> isize {
    let c = make(EeWonMadeClass::Button);
    // SAFETY: the new component
    let b = unsafe { crate::btnobj::ee_won_btn_make(c as *mut c_void, None) };
    // SAFETY: the new component's tail
    unsafe { (*(c as *mut Made)).tail[0] = b as isize };
    c
}

/// `new TabBar(ctrl)`.
pub(crate) fn new_tab_bar(ctrl: isize) -> isize {
    let c = make(EeWonMadeClass::TabBar);
    container(c);
    let ct = crate::compmem::get(c).ct as *const crate::ctobj::EeWonContainer;
    // SAFETY: the new component and its container
    let bar = unsafe {
        crate::tabobj::ee_won_tabbar_new(c as *mut c_void, None, ct, ctrl as *const crate::tabobj::EeWonTabCtrl)
    };
    // SAFETY: the new component's tail
    unsafe { (*(c as *mut Made)).tail[0] = bar as isize };
    c
}

/// `new ScrollAreaViewport(area)`: a container whose scroll area is `area`, with its paint layer (gamehost.rs
/// viewport_layer).
pub(crate) fn new_viewport(area: isize) -> isize {
    let c = make(EeWonMadeClass::Viewport);
    container(c);
    let ct = crate::compmem::get(c).ct as *const crate::ctobj::EeWonContainer;
    // SAFETY: the new component's container
    unsafe { crate::ctobj::ee_won_ct_call(ct, crate::ctobj::EeWonCtCall::SetViewportArea, area, 0, 0) };
    crate::compkind::ee_won_paint_layer_push(c as *mut c_void, crate::compkind::EeWonPaintLayer::Viewport);
    c
}

/// `new ScrollbarScroller`: a container with its Rust scroller (no scroll area, both conditions Enable; no host).
pub(crate) fn new_scrollbar_scroller() -> isize {
    let c = make(EeWonMadeClass::Scroller);
    container(c);
    let s = crate::scrollerobj::ee_won_scroller_new(c as *mut c_void, None);
    // SAFETY: the new component's tail
    unsafe { (*(c as *mut Made)).tail[0] = s as isize };
    c
}

/// `new ListAreaToolTip(area)`: the list area (borrowed), no item, its paint layer (gamehost.rs tip_layer).
pub(crate) fn new_tip(area: isize) -> isize {
    let c = make(EeWonMadeClass::Tip);
    // SAFETY: the new component's tail
    unsafe { (*(c as *mut Made)).tail[0] = area };
    crate::compkind::ee_won_paint_layer_push(c as *mut c_void, crate::compkind::EeWonPaintLayer::Tip);
    c
}

/// `new RectangleComponent`: no fill, no outline (-1 both), its paint layer (gamehost.rs rect_layer).
pub(crate) fn new_rectangle() -> isize {
    let c = make(EeWonMadeClass::Rectangle);
    // SAFETY: the new component's tail: the two colours
    unsafe { *((c as usize + crate::records::EE_WON_COMPONENT_SIZE) as *mut [i32; 2]) = [-1, -1] };
    crate::compkind::ee_won_paint_layer_push(c as *mut c_void, crate::compkind::EeWonPaintLayer::Rectangle);
    c
}

/// The members of a `RectangleComponent3D` after Component's (WONLobbyRoomServer.h).
#[repr(C)]
pub(crate) struct Rect3D {
    pub solid: i32,
    pub light: i32,
    pub dark: i32,
    pub thickness: i32,
    pub up: bool,
}
const _: () = assert!(std::mem::size_of::<Rect3D>() <= 3 * std::mem::size_of::<isize>());

/// `new RectangleComponent3D(up, thickness)`: unfilled, the scheme's highlight and shadow (`GetColorRef` of
/// StandardColor_3DHilight and _3DShadow), its paint layer (gamehost.rs rect3d_layer).
pub(crate) fn new_rectangle_3d(up: bool, thickness: i32) -> isize {
    let c = make(EeWonMadeClass::Rectangle3D);
    let r = Rect3D { solid: -1, light: 0x80000002u32 as i32, dark: 0x80000003u32 as i32, thickness, up };
    // SAFETY: the new component's tail
    unsafe { std::ptr::write((c as usize + crate::records::EE_WON_COMPONENT_SIZE) as *mut Rect3D, r) };
    crate::compkind::ee_won_paint_layer_push(c as *mut c_void, crate::compkind::EeWonPaintLayer::Rectangle3D);
    c
}

/// `new ImageComponent(image, tile)`: the image held, the tile flag, not stretched, sized to a non-null image; its
/// paint layer (gamehost.rs image_layer). No reference to it yet.
pub(crate) fn new_image_component(image: isize, tile: bool) -> isize {
    let c = make(EeWonMadeClass::Image);
    crate::compkind::ee_won_paint_layer_push(c as *mut c_void, crate::compkind::EeWonPaintLayer::Image);
    image_set(c, image, Some(tile));
    c
}

/// ImageComponent's `SetImage(image)` and, with `tile`, `SetImageAndTile(image, tile)`: the image held, the
/// component sized to it when it is not NULL.
pub(crate) fn image_set(c: isize, image: isize, tile: Option<bool>) {
    let at = c as usize + crate::records::EE_WON_COMPONENT_SIZE;
    // SAFETY: a live image component's SmartPtr member
    unsafe { crate::gamefwd::set_font(at as *mut isize, image) };
    if let Some(t) = tile {
        // SAFETY: its tile flag
        unsafe { *((at + 8) as *mut bool) = t };
    }
    if image != 0 {
        let (w, h) = crate::gamehost::image_size(image);
        // SAFETY: the live component; the call re-enters through Component's entry
        unsafe {
            crate::compobj::ee_won_comp_call(
                c as *mut c_void,
                crate::compobj::host(),
                K::SetSize,
                w as isize,
                h as isize,
                0,
            )
        };
    }
}

/// `new ImageComponent(image)` for the C++ (the grabber's debug window, a config's cursor): no reference yet.
#[no_mangle]
pub extern "C" fn ee_won_image_comp_new(image: *mut c_void, tile: bool) -> *mut c_void {
    new_image_component(image as isize, tile) as *mut c_void
}

/// `new Label`: Background's defaults (the standard colour 13, no border, tiled), the Rust label made into `mRust`,
/// then the constructor's statements through the label's game host (guictor.rs: the wrapped text, the Label font, no
/// wrapping, clipped, no background colour). No reference to it yet.
pub(crate) fn new_label() -> isize {
    let c = make(EeWonMadeClass::Label);
    let at = c as usize + crate::records::EE_WON_LABEL_TEXT_AT;
    let bg = crate::records::EeWonBackgroundRec {
        mColor: 0x8000000du32 as i32,
        mBorderColor: -1,
        mUseOffsets: true,
        ..Default::default()
    };
    // SAFETY: the new component's tail: the background's record after the wrapped text
    unsafe { *((at + 8) as *mut crate::records::EeWonBackgroundRec) = bg };
    let host: crate::guihost::EeWonGuiHostFn = Some(crate::guisplit::ee_won_gui_label_game);
    let l = crate::labelobj::ee_won_label_new(c as *mut c_void, host);
    // SAFETY: the new label's `mRust` slot, its Rust label and its game host
    unsafe {
        crate::guictor::ee_won_gui_construct(
            (at + 40) as *mut *mut c_void,
            l as *mut c_void,
            c as *mut c_void,
            host,
            crate::guictor::EeWonGuiCtor::Label,
            0,
        )
    };
    c
}

/// `new Splitter`: a container with its Rust splitter, then its constructor's statement through its game host
/// (clipped).
pub(crate) fn new_splitter() -> isize {
    let c = make(EeWonMadeClass::Splitter);
    container(c);
    let host: crate::guihost::EeWonGuiHostFn = Some(crate::guisplit::ee_won_gui_split_game);
    let s = crate::splitobj::ee_won_split_new(c as *mut c_void, host);
    // SAFETY: the new component's `mRust` slot, its Rust splitter and its game host
    unsafe { made_construct(c, s as *mut c_void, host, crate::guictor::EeWonGuiCtor::Splitter) };
    c
}

/// `new MultiListHeader(NULL)`: a container with its Rust header (no host), clipped, with sort arrows, no list area.
pub(crate) fn new_multi_header() -> isize {
    let c = make(EeWonMadeClass::MultiListHeader);
    container(c);
    let h = crate::multiobj::ee_won_mhead_new(c as *mut c_void, None);
    // SAFETY: the new component's `mHead` slot and its Rust header
    unsafe { made_construct(c, h as *mut c_void, None, crate::guictor::EeWonGuiCtor::MultiListHeader) };
    c
}

/// The made component `c`'s Rust object `made` into its tail's first word, then the class's statements.
///
/// # Safety
/// `c` a new Rust-made component of the class `kind` constructs.
unsafe fn made_construct(
    c: isize,
    made: *mut c_void,
    host: crate::guihost::EeWonGuiHostFn,
    kind: crate::guictor::EeWonGuiCtor,
) {
    // SAFETY: the contract: the tail's first word is the class's Rust object
    unsafe {
        let slot = std::ptr::addr_of_mut!((*(c as *mut Made)).tail[0]) as *mut *mut c_void;
        crate::guictor::ee_won_gui_construct(slot, made, c as *mut c_void, host, kind, 0)
    };
}

/// `new Label` for the C++ (a shell's base label, the lobby's error label): no reference yet.
#[no_mangle]
pub extern "C" fn ee_won_label_made_new() -> *mut c_void {
    new_label() as *mut c_void
}

/// A Rust-made label's wrapped text (`mWrappedText`, the tail's first word) and Rust label (`mRust`, its sixth).
fn label_parts(c: isize) -> Option<(isize, *const crate::labelobj::EeWonLabel)> {
    if class_of(c) != EeWonMadeClass::Label {
        return None;
    }
    // SAFETY: a live Rust-made label
    let m = unsafe { &*(c as *const Made) };
    Some((m.tail[0], m.tail[5] as *const crate::labelobj::EeWonLabel))
}

/// `Label::SetText(*text, invalidate)` for the C++ (R6 WON GUI round 50: Label has no view): the wrapped text set,
/// then the Rust label refits (and repaints with `invalidate`). Nothing for a component that is not a label.
///
/// # Safety
/// `c` is NULL or a live component; `text` a live `GUIString`.
#[no_mangle]
pub unsafe extern "C" fn ee_won_label_made_set_text(c: *mut c_void, text: *const c_void, invalidate: bool) {
    let Some((wrap, label)) = label_parts(c as isize) else { return };
    // SAFETY: the label's own wrapped text and Rust label (the contract)
    unsafe {
        crate::wrapobj::ee_won_wrapt_call(wrap as *mut c_void, crate::guihost::EeWonWbText::SetText, text as isize);
        crate::labelobj::ee_won_label_call(
            label,
            crate::labelobj::EeWonLabelCall::TextSet,
            isize::from(invalidate),
            0,
            0,
        );
    }
}

/// A Rust-made label's call `call` (its Rust label's), 0 for a component that is not a label.
///
/// # Safety
/// `c` is NULL or a live component; the call's arguments as `ee_won_label_call` takes them.
#[no_mangle]
pub unsafe extern "C" fn ee_won_label_made_call(
    c: *mut c_void,
    call: crate::labelobj::EeWonLabelCall,
    a: isize,
    b: isize,
) -> isize {
    let Some((_, label)) = label_parts(c as isize) else { return 0 };
    // SAFETY: the label's own Rust label (the contract)
    unsafe { crate::labelobj::ee_won_label_call(label, call, a, b, 0) }
}

/// A Rust-made label's wrapped text (`mWrappedText`: borrowed), NULL for a component that is not a label.
#[no_mangle]
pub extern "C" fn ee_won_label_made_text(c: *mut c_void) -> *mut c_void {
    label_parts(c as isize).map_or(std::ptr::null_mut(), |(w, _)| w as *mut c_void)
}

/// `ImageComponent::SetImage(image)` for the C++ (R6 WON GUI round 50: no view): nothing for a component that is not
/// a Rust-made image component.
#[no_mangle]
pub extern "C" fn ee_won_image_comp_set(c: *mut c_void, image: *mut c_void) {
    if class_of(c as isize) == EeWonMadeClass::Image {
        image_set(c as isize, image as isize, None);
    }
}

/// A Rust-made tab bar's Rust bar (`TabBar::mBar`), NULL for any other component.
pub(crate) fn tab_bar_of(c: isize) -> isize {
    if class_of(c) != EeWonMadeClass::TabBar {
        return 0;
    }
    // SAFETY: a live Rust-made tab bar
    unsafe { (*(c as *const Made)).tail[0] }
}

/// A Rust-made component freed at its last reference: its class's destructors, most derived first (the Rust
/// button, the Rust bar, the Rust container), then Component's (the extra data, the layers left).
///
/// # Safety
/// `p` was made here and is not used again.
pub(crate) unsafe fn free(p: *mut c_void) {
    use EeWonMadeClass as M;
    let class = class_of(p as isize);
    // SAFETY: the contract: made by Box
    let m = unsafe { &mut *(p as *mut Made) };
    match class {
        // SAFETY: its Rust button
        M::Button => unsafe { crate::btnobj::ee_won_btn_free(m.tail[0] as *mut crate::btnobj::EeWonButton) },
        // SAFETY: its Rust bar
        M::TabBar => unsafe { crate::tabobj::ee_won_tabbar_free(m.tail[0] as *mut crate::tabobj::EeWonTabBar) },
        // SAFETY: its Rust scroller
        M::Scroller => unsafe {
            crate::scrollerobj::ee_won_scroller_free(m.tail[0] as *mut crate::scrollerobj::EeWonScroller)
        },
        // its item given back
        M::Tip if m.tail[1] != 0 => {
            crate::gamewin::rf(std::mem::take(&mut m.tail[1]), false);
        }
        // its image given back
        M::Image if m.tail[0] != 0 => {
            crate::gamewin::rf(std::mem::take(&mut m.tail[0]), false);
        }
        // ~Label: its Rust label, then the background's component and image, then the wrapped text
        // SAFETY: its Rust splitter (its buttons and drag handles given back)
        M::Splitter => unsafe { crate::splitobj::ee_won_split_free(m.tail[0] as *mut crate::splitobj::EeWonSplitter) },
        // SAFETY: its Rust header
        M::MultiListHeader => unsafe {
            crate::multiobj::ee_won_mhead_free(m.tail[0] as *mut crate::multiobj::EeWonMHead)
        },
        M::Label => {
            // SAFETY: its own Rust label
            unsafe { crate::labelobj::ee_won_label_free(m.tail[5] as *mut crate::labelobj::EeWonLabel) };
            for i in [4, 3, 0] {
                if m.tail[i] != 0 {
                    crate::gamewin::rf(std::mem::take(&mut m.tail[i]), false);
                }
            }
        }
        _ => {}
    }
    if matches!(class, M::Container | M::TabBar | M::Viewport | M::Scroller | M::Splitter | M::MultiListHeader) {
        // SAFETY: its Rust container
        unsafe { crate::ctobj::ee_won_ct_free(m.m.ct as *mut crate::ctobj::EeWonContainer) };
        m.m.ct = 0;
    }
    // SAFETY: its extra data (made on demand, owned)
    unsafe { ee_won_comp_extra_free(m.m.extra as *mut EeWonCompExtraData) };
    crate::compkind::ee_won_comp_layers_drop(p);
    // SAFETY: the contract
    drop(unsafe { Box::from_raw(p as *mut Made) });
}

/// The kind of a Rust-made text list item (`new TextListItem(text)`; after the component classes).
pub const EE_WON_RC_TEXT_ITEM: u32 = 11;

/// A Rust-made `TextListItem` (R6 WON GUI round 46: the combo box's `InsertString`): RefCount's head, ListItem's and
/// TextListItem's records, then `mText`, `mFont` and `mImage` (one held pointer each), as the C++ class lays them out
/// (records.rs's offsets, asserted by WONLobbyGUI.h). An item's virtuals are its kind's (itemobj.rs), so C++ and Rust
/// read it as the class; a `dynamic_cast` of a list item is its kind's test.
#[repr(C)]
struct MadeTextItem {
    vtable: *const c_void,
    refs: i32,
    kind: u32,
    item: crate::records::EeWonListItemRec,
    text_rec: crate::records::EeWonTextListItemRec,
    text: isize,
    font: isize,
    image: isize,
}
const _: () = assert!(std::mem::offset_of!(MadeTextItem, item) == crate::records::EE_WON_LIST_ITEM_AT);
const _: () = assert!(std::mem::offset_of!(MadeTextItem, text_rec) == crate::records::EE_WON_TEXT_LIST_ITEM_AT);
const _: () = assert!(std::mem::offset_of!(MadeTextItem, text) == crate::records::EE_WON_TEXT_ITEM_TEXT_AT);

/// `new TextListItem(*text)` (`text` a `const GUIString*`): unselected, selectable, the list's colour (-1), the
/// text's data held, no font, no image; no reference to the item yet.
pub(crate) fn new_text_item(text: isize) -> isize {
    // SAFETY: a live GUIString: its one member, the held data
    let data = unsafe { *(text as *const isize) };
    if data != 0 {
        crate::gamewin::rf(data, true);
    }
    let item = crate::records::EeWonListItemRec {
        mSelectable: true,
        mKind: crate::records::EeWonListItemKind::Text,
        ..Default::default()
    };
    let t = MadeTextItem {
        vtable: std::ptr::null(),
        refs: 0,
        kind: EE_WON_RC_TEXT_ITEM,
        item,
        text_rec: crate::records::EeWonTextListItemRec { mColor: -1 },
        text: data,
        font: 0,
        image: 0,
    };
    Box::into_raw(Box::new(t)) as isize
}

/// A Rust-made text item freed at its last reference: its text, font and image given back.
///
/// # Safety
/// `p` came from `new_text_item` and is not used again.
pub(crate) unsafe fn free_text_item(p: *mut c_void) {
    // SAFETY: the contract: made by Box
    let t = unsafe { Box::from_raw(p as *mut MadeTextItem) };
    for o in [t.text, t.font, t.image] {
        if o != 0 {
            crate::gamewin::rf(o, false);
        }
    }
}

/// The kind of a Rust-made `TextSegment` (R6 WON GUI round 49: a text area's `new TextSegment`).
pub const EE_WON_RC_SEGMENT: u32 = 13;

/// A Rust-made `TextSegment`: RefCount's head, then `mText` (the held text), `mColor`, `mFont` (held) and
/// `mLineBreak` at the offsets the text area reads (gamewin.rs `EeWonSegAt`). With no vtable it is no link: the only
/// C++-made segments are the chat's links (gamewin.rs `SegIsLink`).
#[repr(C)]
struct MadeSegment {
    vtable: *const c_void,
    refs: i32,
    kind: u32,
    text: isize,
    color: i32,
    font: isize,
    line_break: bool,
}
const _: () = assert!(std::mem::offset_of!(MadeSegment, text) == crate::records::EE_WON_SEGMENT_TEXT_AT);
const _: () = assert!(std::mem::offset_of!(MadeSegment, color) == crate::records::EE_WON_SEGMENT_TEXT_AT + 8);
const _: () = assert!(std::mem::offset_of!(MadeSegment, font) == crate::records::EE_WON_SEGMENT_TEXT_AT + 16);
const _: () = assert!(std::mem::offset_of!(MadeSegment, line_break) == crate::records::EE_WON_SEGMENT_TEXT_AT + 24);

/// `new TextSegment`: the empty text (held), colour 0, no font, no line break; no reference to it yet.
pub(crate) fn new_segment() -> isize {
    let text = crate::guistrobj::ee_won_gstr_empty() as isize;
    if text != 0 {
        crate::gamewin::rf(text, true);
    }
    let s = MadeSegment {
        vtable: std::ptr::null(),
        refs: 0,
        kind: EE_WON_RC_SEGMENT,
        text,
        color: 0,
        font: 0,
        line_break: false,
    };
    Box::into_raw(Box::new(s)) as isize
}

/// A Rust-made segment freed at its last reference: its text and font given back.
///
/// # Safety
/// `p` came from `new_segment` and is not used again.
pub(crate) unsafe fn free_segment(p: *mut c_void) {
    // SAFETY: the contract: made by Box
    let s = unsafe { Box::from_raw(p as *mut MadeSegment) };
    for o in [s.text, s.font] {
        if o != 0 {
            crate::gamewin::rf(o, false);
        }
    }
}

/// The kind of a Rust-made `TreeItem` (R6 WON GUI round 49: a tree's `new TreeItem`).
pub const EE_WON_RC_TREE_ITEM: u32 = 17;

/// A Rust-made `TreeItem`: RefCount's head, ListItem's record, then `mNode` (its Rust row), as the class.
#[repr(C)]
struct MadeTreeItem {
    vtable: *const c_void,
    refs: i32,
    kind: u32,
    item: crate::records::EeWonListItemRec,
    node: *mut crate::treeobj::EeWonTNode,
}
const _: () = assert!(std::mem::offset_of!(MadeTreeItem, item) == crate::records::EE_WON_LIST_ITEM_AT);
const _: () = assert!(std::mem::offset_of!(MadeTreeItem, node) == crate::records::EE_WON_LIST_ITEM_SIZE);

/// `new TreeItem`: a closed row at indent 0 (its Rust row; unselected, selectable); no reference to it yet.
pub(crate) fn new_tree_item() -> isize {
    let item = crate::records::EeWonListItemRec {
        mSelectable: true,
        mKind: crate::records::EeWonListItemKind::Tree,
        ..Default::default()
    };
    let t = Box::into_raw(Box::new(MadeTreeItem {
        vtable: std::ptr::null(),
        refs: 0,
        kind: EE_WON_RC_TREE_ITEM,
        item,
        node: std::ptr::null_mut(),
    }));
    // SAFETY: the new item
    unsafe { (*t).node = crate::treeobj::ee_won_tnode_new(t as *mut c_void, None) };
    t as isize
}

/// A Rust-made tree row freed at its last reference: its Rust row gives its children and wrapped item back.
///
/// # Safety
/// `p` came from `new_tree_item` and is not used again.
pub(crate) unsafe fn free_tree_item(p: *mut c_void) {
    // SAFETY: the contract: made by Box
    let t = unsafe { Box::from_raw(p as *mut MadeTreeItem) };
    // SAFETY: its own Rust row
    unsafe { crate::treeobj::ee_won_tnode_free(t.node) };
}
