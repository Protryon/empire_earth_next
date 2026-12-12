//! Lobby text arguments are counted handles to immutable model values. A slot holds a single handle.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};

use crate::text_handle::{self as gs, data_units, ee_won_gstr_empty, gstr_ref, gstr_release, TextHandle};
#[cfg(not(test))]
use ee_won_core::game::is_game;
#[cfg(test)]
use ee_won_gui::compobj::{event_rec, is_game, EeWonCompEventRec};

#[cfg(test)]
use crate::lobbyctl::EeWonLobbyCtlOp as Op;
use crate::resource::EeWonLobbyRes as R;
use ee_won_core::sound::SoundCall as SC;
use ee_won_core::text::WonText;

// `offsetof(TextListItem, mText)` (LobbyNetCtrlHost.cpp asserts it): the item's text pointer (its colour is its
// record): ee_won_gui records.rs's, one per platform.
#[cfg(test)]
use ee_won_gui::records::EE_WON_TEXT_ITEM_TEXT_AT;
/// `offsetof(ChatCommandParser, mParser)` (LobbyNetCtrlHost.cpp asserts it): the parser's Rust object.
pub const EE_WON_CHAT_PARSER_AT: usize = 16;

// ---- the texts

/// A text argument: NULL is the empty text.
fn t(p: isize) -> *mut TextHandle {
    if p == 0 {
        ee_won_gstr_empty()
    } else {
        p as *mut TextHandle
    }
}

/// A text's units (NULL: none).
pub(crate) fn units(p: isize) -> Vec<u32> {
    // SAFETY: a live text or NULL (the hosts' arguments)
    unsafe { data_units(p as *const c_void) }
}

/// A text's length (`mLength`; NULL: 0).
pub(crate) fn len(p: isize) -> isize {
    if p == 0 {
        return 0;
    }
    // SAFETY: a live text
    unsafe { (*(p as *const TextHandle)).value.len() as isize }
}

/// Compare two live host values using the same platform case mapping as chat.
fn compare(a: isize, b: isize) -> isize {
    ee_won_core::guistring::compare(&units(a), &units(b)) as isize
}

/// `a.findNoCase(b, 0)` of two texts.
pub(crate) fn find_no_case(a: isize, b: isize) -> isize {
    ee_won_core::guistring::find_no_case(&units(a), &units(b), 0, &ee_won_net::chat::CrtChat) as isize
}

/// `a.CompareNoCase(b)` of two texts.
pub(crate) fn compare_no_case(a: isize, b: isize) -> isize {
    ee_won_core::guistring::compare_no_case(&units(a), &units(b), &ee_won_net::chat::CrtChat) as isize
}

/// Resource string `row`'s text (`gLobbyResources[row].mString`, read in place).
pub(crate) fn res(row: isize) -> isize {
    crate::resource::string_data(row as usize)
}

/// `p` with one reference more.
pub(crate) fn held(p: *mut TextHandle) -> isize {
    // SAFETY: a live text
    unsafe { gstr_ref(p) };
    p as isize
}

/// One reference fewer (the text freed at none).
pub(crate) fn release(p: isize) {
    if p != 0 {
        // SAFETY: a held text
        unsafe { gstr_release(p as *const TextHandle) };
    }
}

/// A new text of `n` bytes of UTF-8 at `bytes` (`GUIString(const char*, n)`), no reference.
pub(crate) fn narrow_new(bytes: isize, n: usize) -> *mut TextHandle {
    let n = usize::from(n as u16);
    if bytes == 0 || n == 0 {
        return gs::gstr_from_units(&[]);
    }
    // SAFETY: the caller provides n readable bytes.
    let bytes = unsafe { std::slice::from_raw_parts(bytes as *const u8, n) };
    gs::gstr_from_units(&ee_won_core::guistring::widen(bytes, gs::EE_WON_GSTR_WCHAR as u32))
}

/// A new text of the units, one reference.
pub(crate) fn held_units(u: &[u32]) -> isize {
    held(gs::gstr_from_units(u))
}

/// A new text of the units with no reference (`NewGUIStringData`: its taker's first release frees it).
pub(crate) fn new_units(u: &[u32]) -> isize {
    gs::gstr_from_units(u) as isize
}

/// The empty text with one reference more.
pub(crate) fn held_empty() -> isize {
    held(ee_won_gstr_empty())
}

/// A held text of a `GUIString*` (`HeldText(GUIString&)`): its data with a reference more.
pub(crate) fn held_gstring(gstring: isize) -> isize {
    held(t(of(gstring)))
}

/// A logic text (the model's, a transfer's: a [`WonText`] value since P3-6b) made a `GUIString` where the GUI takes
/// one: a new text with one reference, given back when this drops (a taker adds its own).
pub(crate) struct GuiText(isize);

impl GuiText {
    pub(crate) fn new(text: &WonText) -> Self {
        GuiText(held_units(text.units()))
    }
    /// The text's `GUIStringData*`, live while this is.
    pub(crate) fn data(&self) -> isize {
        self.0
    }
}

impl Drop for GuiText {
    fn drop(&mut self) {
        release(self.0);
    }
}

/// A model text member as a control's text argument: in the game the model's value made a text (given back on
/// drop); in a driver's world the host's own text (its `MGet`, borrowed).
#[cfg(test)]
pub(crate) enum TextArg {
    Borrowed(isize),
    Made(GuiText),
}

#[cfg(test)]
#[cfg(test)]
impl TextArg {
    /// The model's text member `t` of `obj` made a text.
    pub(crate) fn model(obj: isize, t: crate::modelobj::ModelText) -> Self {
        TextArg::Made(GuiText::new(&crate::modelobj::text(obj, t)))
    }
    /// The text's `GUIStringData*`, live while this is.
    pub(crate) fn data(&self) -> isize {
        match self {
            TextArg::Borrowed(p) => *p,
            TextArg::Made(t) => t.data(),
        }
    }
}

/// The logic text of a GUI text (NULL: the empty text).
pub(crate) fn won_text(p: isize) -> WonText {
    WonText::from_units(&units(p))
}

/// `slot->append(text, 0, text.length())` (copied first when shared).
///
/// # Safety
/// `slot` holds a live text with its reference.
unsafe fn append(slot: *mut *mut TextHandle, text: isize) {
    // SAFETY: the caller holds the slot and its reference, including for a self-append.
    let old = unsafe { *slot } as isize;
    let mut value = units(old);
    value.extend(units(text));
    // SAFETY: replace before relinquishing the old handle.
    unsafe { *slot = held_units(&value) as *mut TextHandle };
    release(old);
}

/// [`append`] for the lobby's other modules (errscreen.rs).
///
/// # Safety
/// As [`append`].
pub(crate) unsafe fn append_text(slot: *mut *mut TextHandle, text: isize) {
    // SAFETY: the contract
    unsafe { append(slot, text) }
}

/// `slot->append(ch)`.
///
/// # Safety
/// As [`append`].
#[cfg(test)]
unsafe fn append_unit(slot: *mut *mut TextHandle, ch: i32) {
    // SAFETY: the contract
    let unit = held_units(&[ch as u32]);
    // SAFETY: the slot is live and unit has a reference.
    unsafe { append(slot, unit) };
    release(unit);
}

/// `slot->append(GUIString(s))` of a narrow literal.
///
/// # Safety
/// As [`append`].
unsafe fn append_str(slot: *mut *mut TextHandle, s: &str) {
    let n = held(narrow_new(s.as_ptr() as isize, s.len()));
    // SAFETY: the contract
    unsafe { append(slot, n) };
    release(n);
}

/// A `GUIString` read in place: one text pointer with its reference (a C++ static's stand-in).
pub(crate) struct Slot(AtomicPtr<TextHandle>);

impl Slot {
    pub(crate) const fn new() -> Self {
        Slot(AtomicPtr::new(std::ptr::null_mut()))
    }
    /// The current `TextHandle*`.
    pub(crate) fn get(&self) -> *mut TextHandle {
        self.0.load(Ordering::Acquire)
    }
    /// The `GUIString*`.
    pub(crate) fn ptr(&self) -> *mut *mut TextHandle {
        self.0.as_ptr()
    }
    /// `slot = GUIString(p)` (NULL: the empty text).
    pub(crate) fn set(&self, p: isize) {
        let new = t(p);
        let old = self.0.load(Ordering::Acquire);
        if old != new {
            // SAFETY: a live text
            unsafe { gstr_ref(new) };
            self.0.store(new, Ordering::Release);
            release(old as isize);
        }
    }
}

/// `*slot = GUIString(p)`: the new text referenced, the old one released (nothing for the same text; NULL: empty).
///
/// # Safety
/// `slot` is a `GUIString` (NULL or a held text).
#[cfg(test)]
pub(crate) unsafe fn assign(slot: *mut *mut TextHandle, p: isize) {
    let new = t(p);
    // SAFETY: the contract
    let old = unsafe { *slot };
    if old != new {
        // SAFETY: a live text
        unsafe { gstr_ref(new) };
        // SAFETY: the contract
        unsafe { *slot = new };
        release(old as isize);
    }
}

/// `new GUIString(p)` (NULL: the empty text): a heap `GUIString`, one pointer holding its reference.
pub(crate) fn gstring_new(p: isize) -> isize {
    let text = t(p);
    // SAFETY: a live text
    unsafe { gstr_ref(text) };
    Box::into_raw(Box::new(text)) as isize
}

/// A new `GUIString` of the units (the routing logic's text of a dialog's answer), freed by [`gstring_free`].
pub(crate) fn gstring_of_units(u: &[u32]) -> isize {
    gstring_new(new_units(u))
}

/// `delete (GUIString*)g` of one [`gstring_new`] made.
pub(crate) fn gstring_free(g: isize) {
    if g != 0 {
        // SAFETY: the contract: a Box this module made
        let b = unsafe { Box::from_raw(g as *mut *mut TextHandle) };
        release(*b as isize);
    }
}

/// A `GUIString*`'s text (NULL `GUIString*`: none).
pub(crate) fn of(g: isize) -> isize {
    if g == 0 {
        return 0;
    }
    // SAFETY: a live GUIString (one text pointer)
    unsafe { *(g as *const isize) }
}

/// `LobbyFormatString(format, a)`: a new text with one reference (both arguments texts).
pub(crate) fn format(format: isize, a: isize) -> isize {
    held_units(&ee_won_core::localize::get_str(&units(format), &[Some(units(a))]))
}

/// `((ChatCommandParser*)p)->SetInput(((LobbyClient*)client)->GetName())` (in the game).
fn set_parser_input(p: isize, client: isize) {
    let name = crate::modelobj::text(client, crate::modelobj::ModelText::ClientName).units().to_vec();
    crate::chatobj::with_parser_mut(p, |cp| cp.set_text(crate::chatobj::EeWonChatParserText::Input, name));
}

// ---- the events

/// A game event's record (`None` outside the game: the host's world answers).
#[cfg(test)]
fn ev(e: isize) -> Option<EeWonCompEventRec> {
    // SAFETY: a live ComponentEvent (the hosts' argument)
    event_rec(e).map(|r| unsafe { *r })
}

/// A game event's kind (0 outside the game).
#[cfg(test)]
pub(crate) fn event_kind(e: isize) -> i32 {
    ev(e).map_or(0, |r| r.kind)
}

/// `((ComponentEvent*)e)->GetControlId()`: the event's component's control id (compmem.rs, read in place).
#[cfg(test)]
pub(crate) fn event_control_id(e: isize) -> Option<isize> {
    Some(ee_won_gui::compmem::control_id(ev(e)?.comp) as isize)
}

/// The logic manager's reads of a click and its item (WONLobbyPrv.cpp's LogicMgrHost until R6 WON round 54; `None`:
/// the host's): the clicked item and button, whether the item is a menu item (its kind: a Rust-made item has no
/// vtable) and its menu id, the event's control id.
#[cfg(test)]
pub(crate) fn logicmgr_op(op: crate::logicmgr::EeWonLogicMgrOp, a: isize) -> Option<isize> {
    use crate::logicmgr::EeWonLogicMgrOp as M;
    if !is_game() {
        return None;
    }
    Some(match op {
        M::ClickItem => ev(a)?.item,
        M::ClickButton => ev(a)?.button as isize,
        M::IsMenuItem => (a != 0 && item_rec(a).mKind == ee_won_gui::records::EeWonListItemKind::Menu) as isize,
        // SAFETY: a live menu item (the op's contract)
        M::MenuId => (unsafe { (*ee_won_gui::records::menu_item(a)).mMenuId }) as isize,
        M::ControlId => event_control_id(a)?,
        _ => return None,
    })
}

// ---- the list items (TextListItem's text and colour, ListItem's members: read in place)

#[cfg(test)]
fn item_text(item: isize) -> *mut *mut TextHandle {
    (item as usize + EE_WON_TEXT_ITEM_TEXT_AT) as *mut *mut TextHandle
}

#[cfg(test)]
fn item_rec(item: isize) -> &'static mut ee_won_gui::records::EeWonListItemRec {
    // SAFETY: a live game list item (the hosts' argument)
    unsafe { &mut *ee_won_gui::records::list_item(item) }
}

// ---- the C++ statics of the compound cases

/// ChatAddFormatted's strings and the array of their `GUIString*`s (`sEELobbyFmtStrings`, `sEELobbyFmtText`).
#[cfg(test)]
static FMT: [Slot; 2] = [Slot::new(), Slot::new()];
#[cfg(test)]
struct FmtTexts([*const *mut TextHandle; 2]);
// SAFETY: two pointers to the statics above, never written
#[cfg(test)]
#[cfg(test)]
unsafe impl Sync for FmtTexts {}
#[cfg(test)]
static FMT_TEXTS: FmtTexts = FmtTexts([FMT[0].0.as_ptr().cast_const(), FMT[1].0.as_ptr().cast_const()]);
/// EeColumn's text (`sEELobbyColumnText`).
#[cfg(test)]
static COLUMN: Slot = Slot::new();
/// `LOBBY_SOUND(row)->call(a)` (R6 WON GUI round 41: the sounds are soundobj.rs's).
fn snd(row: crate::resource::EeWonLobbyRes, call: ee_won_core::sound::SoundCall, a: isize) -> isize {
    crate::eesound::res_sound(row, call, a)
}

/// The controls' text and event ops (lobbyctl.rs and rows.rs, in the game; `None`: the host's).
#[cfg(test)]
pub(crate) fn ctl_op(op: Op, a: isize, b: isize, c: isize) -> Option<isize> {
    if !is_game() {
        return None;
    }
    let r = match op {
        Op::ResText => res(a),
        // the lobby music and the click and logon sounds
        Op::MusicResume => snd(R::LobbyGlobal_LobbyMusic_Sound, SC::Resume, 0),
        Op::MusicStop => snd(R::LobbyGlobal_LobbyMusic_Sound, SC::Stop, 0),
        Op::ClickSoundMute => snd(R::LobbyGlobal_ButtonClick_Sound, SC::SetMuted, a),
        Op::LogonSoundStop => snd(R::LobbyGlobal_SierraLogon_Sound, SC::Stop, 0),
        Op::TextFind => ee_won_core::guistring::find(&units(a), &units(b), 0) as isize,
        Op::TextToInt => ee_won_core::guistring::to_int(&units(a), 0, &ee_won_net::chat::CrtChat) as isize,
        Op::TextCompareNoCase => compare_no_case(a, b),
        Op::TextFindNoCase => find_no_case(a, b),
        Op::TextFindRes => find_no_case(a, res(b)),
        Op::TextLen => len(a),
        Op::TextAt => units(a).get(b as usize).map_or(0, |&u| u as i32 as isize),
        Op::TextEquals => isize::from(compare(a, b) == 0),
        Op::TextAlloc => narrow_new(a, b as usize) as isize,
        // an input box's `GetText()`, a combo box's `mEdit->GetText()` (no reference added)
        Op::InputText => input_text(a),
        Op::ComboEditText => input_text(combo_edit(a)),
        // `LobbyAddFilterValue(Txt(a), Txt(b))`, `LobbyRemoveFilterValue(Txt(a), Txt(b))`
        Op::AddFilterValue => {
            crate::persistobj::game_call_texts(crate::persistobj::EeWonPersistCall::AddFilterValue, a, b, 0)?
        }
        Op::RemoveFilterValue => {
            crate::persistobj::game_call_texts(crate::persistobj::EeWonPersistCall::RemoveFilterValue, a, b, 0)?
        }
        // the text's narrow bytes (UTF-8) into the buffer `b` of `c` bytes (as many as fit); their count
        Op::TextBytes => {
            let bytes = ee_won_core::guistring::narrow(&units(a), gs::EE_WON_GSTR_WCHAR as u32);
            let n = bytes.len().min(c as usize);
            if n > 0 {
                // SAFETY: the caller's buffer of `c` bytes
                unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), b as *mut u8, n) };
            }
            bytes.len() as isize
        }
        // the held text `a` (its reference now the result's) with the text `b`, or the bytes `b` of `c`, after it
        Op::TextAppend | Op::TextAppendBytes => {
            let mut s = a as *mut TextHandle;
            if op == Op::TextAppend {
                // SAFETY: `s` holds `a`'s reference
                unsafe { append(&mut s, b) };
            } else {
                let n = held(narrow_new(b, c as usize));
                // SAFETY: as above
                unsafe { append(&mut s, n) };
                release(n);
            }
            s as isize
        }
        // the chat parser's members
        Op::ParserNumber => {
            use crate::chatobj::EeWonChatParserNumber as N;
            let n = match b {
                0 => N::Prefix,
                1 => N::Error,
                _ => N::Command,
            };
            crate::chatobj::with_parser(a, |cp| cp.number(n) as i32 as isize)
        }
        Op::ParserText => {
            use crate::chatobj::EeWonChatParserText as T;
            let which = if b == 0 { T::TargetName } else { T::Text };
            crate::chatobj::with_parser(a, |cp| held_units(cp.text(which)))
        }
        Op::ParserHelp => crate::chatobj::with_parser_mut(a, |cp| held_units(cp.help(b as u16))),
        Op::ParserClients => crate::chatobj::with_parser(a, |cp| cp.object(0)),
        Op::ParserHandleInput => {
            let input_units = units(b);
            isize::from(crate::chatobj::with_parser_mut(a, |cp| cp.handle_input_list(&input_units)))
        }
        // `Held(LobbyFormatString(LOBBY_STRING(a), ((ChatCommandParser*)b)->GetTargetName()))`
        Op::FormatTarget => {
            let target = crate::chatobj::with_parser(b, |cp| {
                held_units(cp.text(crate::chatobj::EeWonChatParserText::TargetName))
            });
            let r = format(res(a), target);
            release(target);
            r
        }
        // the parser's prefix and command `b`, then the quoted name (`c`, else the target's), one reference
        Op::ParserCommandText => {
            let (prefix, cmd_units, target_units) = crate::chatobj::with_parser(a, |cp| {
                (
                    cp.number(crate::chatobj::EeWonChatParserNumber::Prefix) as i32,
                    cp.command_string(b as i32).to_vec(),
                    if c == 0 { cp.text(crate::chatobj::EeWonChatParserText::TargetName).to_vec() } else { Vec::new() },
                )
            });
            let mut s = held(ee_won_gstr_empty()) as *mut TextHandle;
            // SAFETY: `s` is the built text's reference
            unsafe {
                append_unit(&mut s, prefix);
                let command = held_units(&cmd_units);
                append(&mut s, command);
                release(command);
                append_str(&mut s, " \"");
                if c != 0 {
                    append(&mut s, c);
                } else {
                    let target = held_units(&target_units);
                    append(&mut s, target);
                    release(target);
                }
                append_str(&mut s, "\" ");
            }
            s as isize
        }
        Op::FmtSetString => {
            FMT.get(a as usize)?.set(b);
            0
        }
        Op::FmtTexts => FMT_TEXTS.0.as_ptr() as isize,
        Op::ColumnTextSet => {
            COLUMN.set(a);
            0
        }
        Op::ColumnText => COLUMN.ptr() as isize,
        // the events' members
        Op::EvType => ev(a)?.kind as isize,
        Op::EvComboItem | Op::EvTreeItem | Op::EvListItem => ev(a)?.item,
        Op::EventX => ev(a)?.x as isize,
        Op::EventY => ev(a)?.y as isize,
        Op::EventActiveSel | Op::EventDoubleClick => ev(a)?.flag as isize,
        Op::EventButton => ev(a)?.button as isize,
        Op::EventControlId => event_control_id(a)?,
        // a text row's text and colour
        Op::ItemSetText => {
            // SAFETY: a live text row's text
            unsafe { assign(item_text(a), b) };
            0
        }
        Op::ItemSetTextRes => {
            // SAFETY: as above
            unsafe { assign(item_text(a), res(b)) };
            0
        }
        Op::ItemTextErase => {
            // SAFETY: as above
            unsafe { assign(item_text(a), 0) };
            0
        }
        Op::ItemTextAppend => {
            // SAFETY: as above
            unsafe { append(item_text(a), b) };
            0
        }
        // SAFETY: two live text rows' texts
        Op::ItemTextCompare => compare_no_case(unsafe { *item_text(a) } as isize, unsafe { *item_text(b) } as isize),
        // SAFETY: a live text row's text
        Op::TextItemIs => isize::from(compare(unsafe { *item_text(a) } as isize, b) == 0),
        // SAFETY: a live text row's colour
        // SAFETY: a live text row's colour
        Op::ItemGetColor => (unsafe { (*ee_won_gui::records::text_list_item(a)).mColor }) as isize,
        Op::ItemSetColor => {
            // SAFETY: as above
            unsafe { (*ee_won_gui::records::text_list_item(a)).mColor = b as i32 };
            0
        }
        Op::ItemGetHeight => item_rec(a).mHeight as isize,
        Op::ItemGetTop => item_rec(a).mTop as isize,
        Op::ItemGetWidth => item_rec(a).mWidth as isize,
        Op::ItemGetSelected => isize::from(item_rec(a).mSelected),
        Op::ItemGetSelectable => isize::from(item_rec(a).mSelectable),
        Op::ItemSetHeight => {
            item_rec(a).mHeight = b as i32;
            0
        }
        Op::ItemSetTop => {
            item_rec(a).mTop = b as i32;
            0
        }
        Op::ItemSetWidth => {
            item_rec(a).mWidth = b as i32;
            0
        }
        Op::ItemSetSelected => {
            item_rec(a).mSelected = b != 0;
            0
        }
        Op::ItemSetSelectable => {
            item_rec(a).mSelectable = b != 0;
            0
        }
        _ => return None,
    };
    Some(r)
}

/// A wide text of `count` UTF-16 units at `p` (`WonWideSink`: as they are with a 2-byte `wchar_t`, else UTF-32).
pub(crate) fn wide_units(p: isize, count: usize) -> Vec<u32> {
    if count == 0 {
        return Vec::new();
    }
    // SAFETY: `count` units at `p` (the callers' contract)
    let u = unsafe { std::slice::from_raw_parts(p as *const u16, count) };
    if gs::EE_WON_GSTR_WCHAR == 2 {
        u.iter().map(|&x| x as u32).collect()
    } else {
        ee_won_net::text::utf32_from_utf16(u)
    }
}

/// `GetWONStatusString(status)` (WONStatusString.cpp until R6 WON GUI round 40): the status's resource text, or the
/// general one with the status's description, with one reference.
pub(crate) fn status_string(status: i32) -> isize {
    let (row, general) = crate::statusstr::status_text(status);
    let text = res(row as isize);
    if !general {
        return held(t(text));
    }
    // SAFETY: a static string or this thread's latest unnamed one, NUL-terminated
    let d = unsafe { std::ffi::CStr::from_ptr(ee_won_net::ffi_net::ee_won_status_text(status)) };
    let desc = held(narrow_new(d.as_ptr() as isize, d.to_bytes().len()));
    let r = format(text, desc);
    release(desc);
    r
}

/// The logics' text ops (InitLogic's: logics.rs, in the game). Its texts are heap `GUIString`s.
pub(crate) fn logic_op(op: crate::logics::EeWonLogicOp, a: isize, b: isize) -> Option<isize> {
    use crate::logics::EeWonLogicOp as L;
    if !is_game() {
        return None;
    }
    let slot = a as *mut *mut TextHandle;
    let r = match op {
        L::TextNew => gstring_new(if a >= 0 { res(a) } else { 0 }),
        L::MusicSetLooping => snd(R::LobbyGlobal_LobbyMusic_Sound, SC::SetLooping, 1),
        L::MusicPlay => snd(R::LobbyGlobal_LobbyMusic_Sound, SC::Play, 0),
        L::MusicStop => snd(R::LobbyGlobal_LobbyMusic_Sound, SC::Stop, 0),
        L::TextAppendRes => {
            // SAFETY: a GUIString TextNew made
            unsafe { append(slot, res(b)) };
            0
        }
        L::TextAppendComma => {
            // SAFETY: as above
            unsafe { append_str(slot, ", ") };
            0
        }
        L::TextAppendText => {
            // SAFETY: as above
            unsafe { append(slot, of(b)) };
            0
        }
        L::TextLength => len(of(a)),
        L::TextFree => {
            gstring_free(a);
            0
        }
        // AccountLogic's saved users of a lobby event's name (and password): `LobbyAddUser(name, password, false)`,
        // `LobbyFindUser(name)`
        L::AddUserNamed | L::AddUserNoPassword | L::AddUserWithPassword | L::FindUserOfEvent => {
            use crate::lobbyevt::EeWonLobbyEvtField as F;
            use crate::persistobj::EeWonPersistCall as P;
            let (name, password) = crate::lobbyevt::with_shell(a, |e| {
                let pw = if op == L::AddUserWithPassword { e.bytes(F::Password).to_vec() } else { Vec::new() };
                (e.bytes(F::UserName).to_vec(), pw)
            })?;
            let call = if op == L::FindUserOfEvent { P::FindUser } else { P::AddUser };
            crate::persistobj::game_text_call(call, &name, &password, 0)?
        }
        // `new GUIString(LobbyFormatString(LOBBY_STRING(a), GetWONStatusString(b)))`
        L::TextStatus => {
            let s = status_string(b as i32);
            let f = format(res(a), s);
            release(s);
            let g = gstring_new(f);
            release(f);
            g
        }
        _ => return None,
    };
    Some(r)
}

/// RoutingLogic's texts and event members (routelogic.rs, in the game, for the shell `logic`): its heap texts
/// (`new GUIString(..)` of a game's name or password, or the parser's text) are
/// [`gstring_new`]'s, which TextFree gives back.
pub(crate) fn route_op(op: crate::routelogic::EeWonRouteLogicOp, a: isize, b: isize) -> Option<isize> {
    use crate::routelogic::EeWonRouteLogicOp as R;
    if !is_game() {
        return None;
    }
    // a held text as a new heap GUIString
    let boxed = |t: isize| {
        let g = gstring_new(t);
        release(t);
        g
    };
    let r = match op {
        R::TextFree => {
            gstring_free(a);
            0
        }
        R::GameText => {
            use crate::modelobj::ModelText as MT;
            let text = crate::modelobj::text(a, if b == 0 { MT::GameName } else { MT::GamePassword });
            gstring_new(GuiText::new(&text).data())
        }
        R::ParserText => {
            let text =
                crate::chatobj::with_parser(a, |cp| held_units(cp.text(crate::chatobj::EeWonChatParserText::Text)));
            boxed(text)
        }
        // the parser's (`a`) `GetRoomFlags()`, `GetCommand()`, `GetDuration()`, `GetTarget()`, `GetClients()`
        R::ParserNum => {
            use crate::chatobj::EeWonChatParserNumber as N;
            crate::chatobj::with_parser(a, |cp| match b {
                0 => cp.number(N::RoomFlags) as u32 as isize,
                1 => cp.number(N::Command) as i32 as isize,
                2 => cp.number(N::Duration) as u32 as isize,
                3 => cp.object(1),
                4 => cp.object(0),
                _ => 0,
            })
        }
        // `((ChatCommandParser*)a)->SetInput(((LobbyClient*)b)->GetName())`
        R::ParserSetInput => {
            set_parser_input(a, b);
            0
        }
        #[cfg(test)]
        R::TextLength => len(of(a)),
        // the text's units (to `b` when not 0); 0 is the empty text
        R::TextUnits => {
            let u = units(of(a));
            if b != 0 {
                // SAFETY: the caller's buffer of the text's length
                unsafe { std::ptr::copy_nonoverlapping(u.as_ptr(), b as *mut u32, u.len()) };
            }
            u.len() as isize
        }
        #[cfg(test)]
        R::EventComponent => ev(a)?.comp,
        #[cfg(test)]
        R::EventType => ev(a)?.kind as isize,
        _ => return None,
    };
    Some(r)
}

/// A combo box's `mEdit.get()` (0 outside the game).
#[cfg(test)]
pub(crate) fn combo_edit(combo: isize) -> isize {
    let at = ee_won_gui::records::EE_WON_COMBO_PARTS_AT;
    if !is_game() || combo == 0 {
        return 0;
    }
    // SAFETY: a live ComboBox: its input box pointer at its recorded offset
    of(combo + at as isize)
}

/// An input box's `GetText()` (its Rust box's real text; the empty text for NULL or outside the game).
#[cfg(test)]
fn input_text(input: isize) -> isize {
    if input == 0 {
        return ee_won_gstr_empty() as isize;
    }
    ee_won_gui::inputobj::game_real_text(input).unwrap_or_else(|| ee_won_gstr_empty() as isize)
}

/// The EE game's text comparison (eegame.rs, in the game).
pub(crate) fn eegame_op(op: crate::eegame::EeWonEeGameOp, a: isize, b: isize) -> Option<isize> {
    use crate::eegame::EeWonEeGameOp as G;
    if !is_game() {
        return None;
    }
    match op {
        G::StringsEqual => Some(isize::from(compare(a, b) == 0)),
        _ => None,
    }
}

/// The LAN logic's event member and the parser's texts (lanobj.rs, in the game).
pub(crate) fn lobby_op(op: crate::lobbyhost::EeWonLobbyOp, a: isize, b: isize) -> Option<isize> {
    use crate::lobbyhost::EeWonLobbyOp as L;
    // an object argument, read only in the game (a driver's world passes made-up values)
    let game = |p: isize| is_game().then_some(p);
    // `Take(b, bytes)`: the bytes given to the sink `b`
    let take = |bytes: Vec<u8>| {
        // SAFETY: the op's sink (a live Vec<u8>, or NULL)
        unsafe { crate::lobbyhost::ee_won_lobby_sink(b as *mut c_void, bytes.as_ptr(), bytes.len()) };
        0
    };
    let r = match op {
        #[cfg(test)]
        L::EventComponent => ev(a)?.comp,
        L::LogonSoundStop => is_game().then(|| snd(R::LobbyGlobal_SierraLogon_Sound, SC::Stop, 0))?,
        // `Take(b, LanUtf16(((LobbyClient*)a)->GetName()))`
        L::ClientNameTake => take(crate::routelogic::utf16le(
            crate::modelobj::text(game(a)?, crate::modelobj::ModelText::ClientName).units(),
        )),
        // `Take(b, LanUtf16(((ChatCommandParser*)a)->GetText()))`
        L::ParserTextTake => {
            let bytes = crate::chatobj::with_parser(game(a)?, |cp| {
                crate::routelogic::utf16le(cp.text(crate::chatobj::EeWonChatParserText::Text))
            });
            take(bytes)
        }
        // the parser's (`a`) `GetRoomFlags()`, `GetTarget()`, `GetCommand()`
        L::ParserRoomFlags | L::ParserTarget | L::ParserCommand => {
            use crate::chatobj::EeWonChatParserNumber as N;
            crate::chatobj::with_parser(game(a)?, |cp| match op {
                L::ParserRoomFlags => cp.number(N::RoomFlags) as u32 as isize,
                L::ParserTarget => cp.object(1),
                _ => cp.number(N::Command) as i32 as isize,
            })
        }
        // `((ChatCommandParser*)a)->SetInput(((LobbyClient*)b)->GetName())`
        L::ParserSetInputName => {
            set_parser_input(a, game(b)?);
            0
        }
        _ => return None,
    };
    Some(r)
}

/// A record's name: a new text of `count` UTF-16 units at `units16`, held (modelobj.rs's and modelbuf.rs's
/// TextOfUnits, in the game).
pub(crate) fn model_text(units16: isize, count: isize) -> Option<isize> {
    is_game().then(|| held_units(&wide_units(units16, count as usize)))
}

/// The game buffers' text ops (modelbuf.rs, in the game).
pub(crate) fn buf_op(op: crate::modelbuf::EeWonModelBufOp, a: isize, b: isize) -> Option<isize> {
    use crate::modelbuf::EeWonModelBufOp as B;
    use crate::resource::EeWonLobbyRes as Res;
    if !is_game() {
        return None;
    }
    let status = |r: Res| Some(held(t(res(r as isize))));
    match op {
        B::TextOfUnits => model_text(a, b),
        // `NewGUIStringData((const char*)a)` held
        B::TextOfBytes => {
            // SAFETY: a NUL-terminated string
            let n = unsafe { std::ffi::CStr::from_ptr(a as *const std::ffi::c_char) }.to_bytes().len();
            Some(held(narrow_new(a, n)))
        }
        // the empty text, no reference added
        B::TextEmpty => Some(ee_won_gstr_empty() as isize),
        B::TextLength => Some(len(a)),
        B::StatusSuccess => status(Res::LobbyGameStatus_Success_String),
        B::StatusGameFull => status(Res::LobbyGameStatus_GameFull_String),
        B::StatusGameInProgress => status(Res::LobbyGameStatus_GameInProgress_String),
        B::StatusUnpackFailure => status(Res::LobbyGameStatus_UnpackFailure_String),
        B::StatusNotInvited => status(Res::LobbyGameStatus_NotInvited_String),
        B::StatusCaptainRejectedYou => status(Res::LobbyGameStatus_CaptainRejectedYou_String),
        B::StatusInvalidPassword => status(Res::LobbyGameStatus_InvalidPassword_String),
        B::StatusDuplicateName => status(Res::LobbyGameStatus_DuplicateName_String),
        _ => None,
    }
}
