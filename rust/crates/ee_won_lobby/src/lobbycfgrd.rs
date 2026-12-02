//! The lobby controls' config readers (R6 WON round 33): ChatCtrlConfig's, RoomLabelCtrlConfig's, UserListCtrlConfig's
//! and ServerListCtrlConfig's Virtual24 (with HandleAddColumn and GetNamedValue; LobbyNetCtrlHost.cpp),
//! GameBrowserCtrlConfig's and GameUserListCtrlConfig's (LobbyCtrlHost.cpp), CrossPromotionButtonConfig's and
//! ImageTextButtonConfig's (CrossPromotionButton.cpp) and CreditsDialogConfig's (CreditsDialog.cpp), in Rust over
//! one-statement C++ ops (each unit's `CfgRdHost`, the reads LobbyNetCtrlHost.cpp's `LobbyCfgReadHost`), in the
//! original's order. The instruction keys and names are ee_won_gui's guiconf tables.
//!
//! Since R6 WON lobby/net round 40 the nine classes are config kinds (ee_won_gui cfgkind.rs `LOBBY_KINDS`): the
//! config's `Virtual24` asks this reader for its kind ([`EeWonLobbyCfgRdCall::OfKind`]) and the reader's base call is
//! the walk of the base kind ([`EeWonLobbyCfgRdOp::Base`]); the game list's header and column count are the config's
//! two slots (compcfg.rs). One host answers every op (LobbyNetCtrlHost.cpp).
//!
//! A C++ exception never unwinds through this code: every read (and the base classes' readers) runs under
//! WONLobbyGuard.h's `WonGuard`, and the original's `throw ConfigObjectException(...)` is an op that makes the
//! exception and keeps it; the reader then answers `EE_WON_LOBBY_THROWN` (its texts released, as the unwinding
//! did) and the C++ entry rethrows it.
//!
//! Reach: the LAN game reads the shipped configs (the keys they hold); the error branches, the keys no shipped
//! config holds and the other readers' branches run only in won_lobby33_test's golden cases.

use crate::lobbyprv::EE_WON_LOBBY_THROWN as THROWN;
use ee_won_gui::guiconf as gc;
use std::ffi::c_void;

/// The host: `(config, op, a, b, c) -> result`.
pub type EeWonLobbyCfgRdHostFn =
    Option<unsafe extern "C" fn(config: *mut c_void, op: EeWonLobbyCfgRdOp, a: isize, b: isize, c: isize) -> isize>;

/// The host's ops: each one C++ statement (the reads under `WonGuard`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyCfgRdOp {
    // ---- the reads (LobbyCfgReadHost: on the `ComponentConfig*`)
    /// `Held(c->ReadString(false))`.
    ReadString = 1,
    /// `c->ReadColor()`.
    ReadColor,
    /// `c->ReadInt()`.
    ReadInt,
    /// `c->EnsureComma()`.
    EnsureComma,
    /// `c->EndOfString()`.
    EndOfString,
    /// `c->Fn386860(std::string((const char*)a))`.
    FindNamed,
    /// `c->Fn386860((std::string)Txt(a))`.
    FindNamedText,
    /// `((GUIStringData*)a)->Release()`.
    TextRelease,
    /// `ee_won_gui_cfg_name((int)b, ((GUIStringData*)a)->mText, ((GUIStringData*)a)->mLength, sizeof(wchar_t))`.
    TextNameIndex,
    /// `Txt(a).CompareNoCase((const char*)b, 0) == 0`.
    TextIsNoCase,
    /// `throw ConfigObjectException(std::string((const char*)a))`.
    Throw,
    /// `throw ConfigObjectException(std::string((const char*)a) + (std::string)Txt(b))`.
    ThrowWithText,
    /// The base kind's walk: `CfgKindV24(c, (EeWonCfgKind)b, *(const std::string*)a)` (the classes'
    /// `ContainerConfig::Virtual24` / `ComponentConfig::Virtual24` calls).
    Base,
    // ---- ChatCtrlConfig
    /// `cc->mChatCtrl->SetField((int)a, b)`.
    ChatSetField,
    // ---- RoomLabelCtrlConfig
    /// `rl->mRoomLabel->SetField(0, Dat(c->ReadString(false)))`.
    RoomSetPrefixRead,
    /// `rl->mRoomLabel->SetField((int)a, b)`.
    RoomSetField,
    /// `rl->mRoomLabel->SetField((int)a, c->ReadBool())`.
    RoomSetFieldBoolRead,
    // ---- UserListCtrlConfig
    // ---- ServerListCtrlConfig
    /// `CfgOwnNamed(c, *(const std::string*)a, *(int*)b)` (the base's `ComponentConfig::GetNamedValue`).
    ServerNamedBase,
    /// `sl->mServerList->Cfg((EeWonLobbyCtlCfg)a, b)`.
    ServerCfg,
    /// `sl->mServerList->Cfg(EeWonLobbyCtlCfg::PushColumn, a, b)`.
    ServerPushColumn,
    /// `CfgAddColumn(sl->mServerList, (std::string)Txt(a))` (`Cfg(AddColumn, name.data(), name.size())`).
    ServerAddColumnText,
    /// `LobbyAddGameOption(Txt(a), Txt(b), false)`.
    ServerAddGameOption,
    /// `dynamic_cast<MultiListArea*>((Component*)a)`.
    AsMultiList,
    /// `sl->mHeader = dynamic_cast<MultiListHeader*>((Component*)a)`.
    ServerHeaderFrom,
    /// `sl->mHeader == NULL`.
    ServerHeaderIsNull,
    /// `SafeConfigGetComponent<ComboBox*>(c->ReadComponent(), "ComboBox")`.
    ReadCombo,
    /// `((MultiListArea*)a)->SetNumColumns(++sl->mNumColumns)`.
    ServerColumnsInc,
    /// `sl->mNumColumns`.
    ServerNumColumns,
    /// `((MultiListArea*)a)->SetDynamicSizeColumn((int)b)`.
    ListDynamicColumn,
    /// `((MultiListArea*)a)->SetColumnWidth((int)b, (int)cc, false)`.
    ListColumnWidth,
    /// `sl->mHeader->SetColumnItem(sl->mNumColumns - 1, (Component*)a)`.
    ServerHeaderSetColumnItem,
    // ---- GameBrowserCtrlConfig
    /// `sCfgRdPath = (std::string)c->ReadString(false)`.
    BrowserPathRead,
    /// `URL(sCfgRdPath).GetType() == URLType_File`.
    BrowserPathIsFile,
    /// `sCfgRdPath = ComponentConfig::GetResourceFile(sCfgRdPath)`.
    BrowserPathResolve,
    /// `gb->mBrowser->SetHomeLocation(sCfgRdPath)`.
    BrowserSetHome,
    // ---- GameUserListCtrlConfig
    // ---- CrossPromotionButtonConfig
    /// `cp->mCrossPromotionButton->SetDefaultImage(c->ReadImage(false))`.
    CrossDefaultImageRead,
    /// `cp->mCrossPromotionButton->SetDefaultBrowse(c->ReadString(false))`.
    CrossDefaultBrowseRead,
    // ---- ImageTextButtonConfig
    /// `it->mImageTextButton->mFont = c->ReadFont()`.
    ImageTextFontRead,
    /// `it->mImageTextButton->mText = c->ReadString(false)`.
    ImageTextTextRead,
    /// `it->mImageTextButton->mBrowse = c->ReadString(false)`.
    ImageTextBrowseRead,
    // ---- CreditsDialogConfig
    /// `CreditsAddLine(cr->mCredits, GUIString((GUIStringData*)a), c->Fn386860(std::string("DialogComponent")), b)` (`LCall(AddLine, &line, ...)`).
    CreditsAddLine,
}

/// The calls in: `(key's bytes, its length, the key as a `const std::string*`, d)`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyCfgRdCall {
    ChatCtrl = 1,
    RoomLabel,
    UserList,
    ServerList,
    /// `ServerListCtrlConfig::GetNamedValue(key, *(int*)d)`.
    ServerListNamed,
    /// `ServerListCtrlConfig::HandleAddColumn()` (no key).
    ServerListAddColumn,
    GameBrowser,
    GameUserList,
    CrossPromotion,
    ImageText,
    Credits,
    /// `Virtual24(key)` of a config of the lobby kind `d` (an `EeWonCfgKind` of `LOBBY_KINDS`).
    OfKind,
}

use ee_won_gui::cfgkind::EeWonCfgKind as Kind;

/// The reader of a lobby kind's `Virtual24` (None for another kind).
fn call_of(kind: isize) -> Option<EeWonLobbyCfgRdCall> {
    type C = EeWonLobbyCfgRdCall;
    let k = ee_won_gui::cfgkind::LOBBY_KINDS.into_iter().find(|&k| k as isize == kind)?;
    Some(match k {
        Kind::LobbyChat => C::ChatCtrl,
        Kind::LobbyRoomLabel => C::RoomLabel,
        Kind::LobbyUserList => C::UserList,
        Kind::LobbyServerList => C::ServerList,
        Kind::LobbyGameBrowser => C::GameBrowser,
        Kind::LobbyGameUserList => C::GameUserList,
        Kind::LobbyCrossPromotion => C::CrossPromotion,
        Kind::LobbyImageText => C::ImageText,
        _ => C::Credits,
    })
}

/// The kind whose walk a reader's base call is (the class the original's reader derived from).
fn base_of(which: EeWonLobbyCfgRdCall) -> Kind {
    type C = EeWonLobbyCfgRdCall;
    match which {
        C::CrossPromotion | C::ImageText => Kind::ImageButton,
        C::Credits => Kind::Dialog,
        _ => Kind::Container,
    }
}

/// The base kind's walk of the key `k` (a `const std::string*`) for the reader `which`.
fn base_v24(o: Out, which: EeWonLobbyCfgRdCall, k: isize) -> R<isize> {
    ok(o(Op::Base, k, base_of(which) as isize, 0))
}

use EeWonLobbyCfgRdOp as Op;

/// A statement threw: its exception is kept for the C++ entry.
struct Thrown;
type R<T> = Result<T, Thrown>;

/// The ops, `(op, a, b, c) -> result`.
type Out<'a> = &'a dyn Fn(Op, isize, isize, isize) -> isize;

fn ok(r: isize) -> R<isize> {
    if r == THROWN {
        Err(Thrown)
    } else {
        Ok(r)
    }
}

/// A held text the reader releases at its scope's end (or as the unwinding did).
struct Text<'a> {
    o: Out<'a>,
    data: isize,
}

impl Drop for Text<'_> {
    fn drop(&mut self) {
        (self.o)(Op::TextRelease, self.data, 0, 0);
    }
}

fn read_string(o: Out) -> R<Text> {
    Ok(Text { o, data: ok(o(Op::ReadString, 0, 0, 0))? })
}

fn op0(o: Out, op: Op) -> R<isize> {
    ok(o(op, 0, 0, 0))
}

fn throw<T>(o: Out, message: &std::ffi::CStr) -> R<T> {
    o(Op::Throw, message.as_ptr() as isize, 0, 0);
    Err(Thrown)
}

fn throw_with<T>(o: Out, message: &std::ffi::CStr, text: &Text) -> R<T> {
    o(Op::ThrowWithText, message.as_ptr() as isize, text.data, 0);
    Err(Thrown)
}

fn key_index(table: i32, key: isize, len: isize) -> i32 {
    // SAFETY: the key's bytes (the call's contract)
    unsafe { gc::ee_won_gui_cfg_key(table, key as *const std::ffi::c_char, len as usize) }
}

const CHAT_COLORS: [isize; 11] = [0, 5, 6, 1, 3, 2, 4, 7, 8, 9, 10];

fn chat(o: Out, key: i32, k: isize) -> R<bool> {
    if base_v24(o, EeWonLobbyCfgRdCall::ChatCtrl, k)? != 0 {
        return Ok(true);
    }
    match key {
        0 => {
            let group = read_string(o)?;
            let name =
                o(Op::TextNameIndex, group.data, gc::EE_WON_CFG_NAMES_CHATCTRLCONFIG_VIRTUAL24_GROUP as isize, 0);
            if !(0..=2).contains(&name) {
                return throw_with(o, c"Invalid Group Type: ", &group);
            }
            o(Op::ChatSetField, 20, [1, 2, 0x12][name as usize], 0);
        }
        1 => {}
        2..=12 => {
            let color = op0(o, Op::ReadColor)?;
            o(Op::ChatSetField, CHAT_COLORS[key as usize - 2], color, 0);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn room_label(o: Out, key: i32, k: isize) -> R<bool> {
    match key {
        0 => {
            op0(o, Op::RoomSetPrefixRead)?;
        }
        1 => {
            let group = read_string(o)?;
            if o(Op::TextIsNoCase, group.data, c"CHAT".as_ptr() as isize, 0) != 0 {
                o(Op::RoomSetField, 1, 1, 0);
            } else if o(Op::TextIsNoCase, group.data, c"GAME".as_ptr() as isize, 0) != 0 {
                o(Op::RoomSetField, 1, 2, 0);
            } else {
                return throw_with(o, c"Invalid Group Type: ", &group);
            }
        }
        2 | 3 => {
            ok(o(Op::RoomSetFieldBoolRead, key as isize, 0, 0))?;
        }
        _ => return Ok(base_v24(o, EeWonLobbyCfgRdCall::RoomLabel, k)? != 0),
    }
    Ok(true)
}

/// EeWonLobbyCtlCfg's values the readers use (lobbyctl.rs).
use crate::srvlistctl::EeWonLobbyCtlCfg as Cfg;

fn server_list(o: Out, key: i32, k: isize) -> R<bool> {
    if base_v24(o, EeWonLobbyCfgRdCall::ServerList, k)? != 0 {
        return Ok(true);
    }
    let type_name =
        |t: &Text| o(Op::TextNameIndex, t.data, gc::EE_WON_CFG_NAMES_SERVERLISTCTRLCONFIG_VIRTUAL24_ATYPE as isize, 0);
    match key {
        0 => {
            let t = read_string(o)?;
            let name = type_name(&t);
            if !(0..=2).contains(&name) {
                return throw_with(o, c"Invalid server list id: ", &t);
            }
            o(Op::ServerCfg, Cfg::SetGameType as isize, [2, 1, 3][name as usize], 0);
        }
        1 => add_column(o)?,
        2 => {
            let column = read_string(o)?;
            op0(o, Op::EnsureComma)?;
            let filters = read_string(o)?;
            o(Op::ServerAddGameOption, column.data, filters.data, 0);
        }
        3 => {
            let n = op0(o, Op::ReadInt)?;
            o(Op::ServerCfg, Cfg::SetNumColumns as isize, n, 0);
        }
        4 => {
            op0(o, Op::ReadInt)?;
            op0(o, Op::EnsureComma)?;
            let t = read_string(o)?;
            let name = type_name(&t);
            if !(3..=5).contains(&name) {
                return throw_with(o, c"Unknown filter type: ", &t);
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn find(o: Out, name: &std::ffi::CStr) -> R<isize> {
    ok(o(Op::FindNamed, name.as_ptr() as isize, 0, 0))
}

fn add_column(o: Out) -> R<()> {
    let mut list = o(Op::ServerCfg, Cfg::List as isize, 0, 0);
    if list == 0 {
        let c = find(o, c"ServerList")?;
        if c == 0 {
            return throw(o, c"Need ServerList before calling AddColumn");
        }
        list = o(Op::AsMultiList, c, 0, 0);
        if list == 0 {
            return throw(o, c"ServerList needs to be a MultiListArea");
        }
        o(Op::ServerCfg, Cfg::SetList as isize, list, 0);
        let c = find(o, c"ServerListHeader")?;
        if c == 0 {
            return throw(o, c"Need ServerList header before calling AddColumn");
        }
        o(Op::ServerHeaderFrom, c, 0, 0);
        if o(Op::ServerHeaderIsNull, 0, 0, 0) != 0 {
            return throw(o, c"ServerListHeader needs to be a MultiListHeader");
        }
    }
    let column = read_string(o)?;
    op0(o, Op::EnsureComma)?;
    let component = ok(o(Op::FindNamedText, column.data, 0, 0))?;
    if component == 0 {
        return throw_with(o, c"Component not found: ", &column);
    }
    let width = op0(o, Op::ReadInt)? as i32;
    let mut combo = 0;
    if op0(o, Op::EndOfString)? == 0 {
        op0(o, Op::EnsureComma)?;
        combo = op0(o, Op::ReadCombo)?;
    }
    let def = o(Op::ServerAddColumnText, column.data, 0, 0);
    if def < 0 {
        return throw_with(o, c"Column not defined: ", &column);
    }
    if def == 0 {
        return Ok(());
    }
    o(Op::ServerColumnsInc, list, 0, 0);
    let col = o(Op::ServerNumColumns, 0, 0, 0) - 1;
    if width == 0 {
        o(Op::ListDynamicColumn, list, col, 0);
    } else {
        o(Op::ListColumnWidth, list, col, width as isize);
    }
    o(Op::ServerHeaderSetColumnItem, component, 0, 0);
    o(Op::ServerPushColumn, def - 1, combo, 0);
    Ok(())
}

fn read(which: EeWonLobbyCfgRdCall, key_bytes: isize, len: isize, k: isize, d: isize, o: Out) -> R<isize> {
    type C = EeWonLobbyCfgRdCall;
    let base = || -> R<isize> { Ok((base_v24(o, which, k)? != 0) as isize) };
    Ok(match which {
        C::ChatCtrl => {
            chat(o, key_index(gc::EE_WON_CFG_KEYS_CHATCTRLCONFIG_VIRTUAL24_INKEY, key_bytes, len), k)? as isize
        }
        C::RoomLabel => {
            room_label(o, key_index(gc::EE_WON_CFG_KEYS_ROOMLABELCTRLCONFIG_VIRTUAL24_INKEY, key_bytes, len), k)?
                as isize
        }
        C::UserList => match key_index(gc::EE_WON_CFG_KEYS_USERLISTCTRLCONFIG_VIRTUAL24_INSTRUCTION, key_bytes, len) {
            0 | 1 => 1,
            _ => base()?,
        },
        C::ServerList => server_list(
            o,
            key_index(gc::EE_WON_CFG_KEYS_SERVERLISTCTRLCONFIG_VIRTUAL24_ININSTRUCTION, key_bytes, len),
            k,
        )? as isize,
        C::ServerListNamed => {
            if key_index(gc::EE_WON_CFG_KEYS_SERVERLISTCTRLCONFIG_GETNAMEDVALUE_INNAME, key_bytes, len) == 0 {
                let n = o(Op::ServerCfg, Cfg::ColumnCount as isize, 0, 0) as i32;
                // SAFETY: the caller's int (the call's contract)
                unsafe { *(d as *mut i32) = n };
                1
            } else {
                (ok(o(Op::ServerNamedBase, k, d, 0))? != 0) as isize
            }
        }
        C::ServerListAddColumn => {
            add_column(o)?;
            0
        }
        C::GameBrowser => {
            if base_v24(o, which, k)? != 0 {
                return Ok(1);
            }
            if key_index(gc::EE_WON_CFG_KEYS_GAMEBROWSERCTRLCONFIG_VIRTUAL24_INSTRUCTION, key_bytes, len) != 0 {
                return Ok(0);
            }
            op0(o, Op::BrowserPathRead)?;
            if o(Op::BrowserPathIsFile, 0, 0, 0) != 0 {
                op0(o, Op::BrowserPathResolve)?;
            }
            op0(o, Op::BrowserSetHome)?;
            1
        }
        C::GameUserList => {
            match key_index(gc::EE_WON_CFG_KEYS_GAMEUSERLISTCTRLCONFIG_VIRTUAL24_INSTRUCTION, key_bytes, len) {
                0 => 1,
                _ => base()?,
            }
        }
        C::CrossPromotion => {
            match key_index(gc::EE_WON_CFG_KEYS_CROSSPROMOTIONBUTTONCONFIG_VIRTUAL24_KEY, key_bytes, len) {
                0 => op0(o, Op::CrossDefaultImageRead).map(|_| 1)?,
                1 => op0(o, Op::CrossDefaultBrowseRead).map(|_| 1)?,
                _ => base()?,
            }
        }
        C::ImageText => match key_index(gc::EE_WON_CFG_KEYS_IMAGETEXTBUTTONCONFIG_VIRTUAL24_KEY, key_bytes, len) {
            0 => op0(o, Op::ImageTextFontRead).map(|_| 1)?,
            1 => op0(o, Op::ImageTextTextRead).map(|_| 1)?,
            2 => op0(o, Op::ImageTextBrowseRead).map(|_| 1)?,
            _ => base()?,
        },
        C::OfKind => match call_of(d) {
            Some(c) => return read(c, key_bytes, len, k, 0, o),
            None => 0,
        },
        C::Credits => {
            if key_index(gc::EE_WON_CFG_KEYS_CREDITSDIALOGCONFIG_VIRTUAL24_ININSTRUCTION, key_bytes, len) != 0 {
                return base();
            }
            let line = read_string(o)?;
            let mut color: u32 = u32::MAX;
            if op0(o, Op::EndOfString)? == 0 {
                op0(o, Op::EnsureComma)?;
                color = op0(o, Op::ReadColor)? as u32;
            }
            ok(o(Op::CreditsAddLine, line.data, color as isize, 0))?;
            1
        }
    })
}

/// One of the config readers on `config` (a `ComponentConfig*`) over the host `host`: 1 or 0 (handled or not), or
/// `EE_WON_LOBBY_THROWN` (the C++ entry rethrows the kept exception).
///
/// # Safety
/// `key` holds `len` bytes and `key_string` is the same key as a `const std::string*`; `d` as the call says; `host`
/// answers the ops for `config`.
#[no_mangle]
pub unsafe extern "C" fn ee_won_lobbycfgrd_call(
    config: *mut c_void,
    host: EeWonLobbyCfgRdHostFn,
    which: EeWonLobbyCfgRdCall,
    key: isize,
    len: isize,
    key_string: isize,
    d: isize,
) -> isize {
    let o = |op: Op, a: isize, b: isize, c: isize| {
        // the reads and throws on the config's Rust object (R6 WON round 54)
        if let Some(r) = game_op(config, op, a, b) {
            return r;
        }
        match host {
            // a text's release in the game (ee_won_net rc.rs, R6 WON lobby and network round 44)
            _ if ee_won_gui::compobj::is_game() && crate::hostops::cfgrd_ref(op, a).is_some() => 0,
            // SAFETY: the contract
            Some(f) => unsafe { f(config, op, a, b, c) },
            None => 0,
        }
    };
    read(which, key, len, key_string, d, &o).unwrap_or(THROWN)
}

/// The game's answers of the reads on the config's own Rust object and of the throws, made into the exception
/// channel (exc.rs; their C++ host cases until R6 WON round 54). None outside the game or for another op.
fn game_op(config: *mut c_void, op: Op, a: isize, b: isize) -> Option<isize> {
    use ee_won_gui::compcfg::EeWonCcCall as C;
    if !ee_won_gui::compobj::is_real_game() {
        return None;
    }
    let cstr = |p: isize| {
        // SAFETY: the reader's NUL-terminated message or name
        unsafe { std::ffi::CStr::from_ptr(p as *const std::ffi::c_char) }.to_bytes().to_vec()
    };
    let narrow = |data: isize| {
        // SAFETY: a live text's data (`Txt(b)`), narrowed as `(std::string)` did
        let units = unsafe { ee_won_gui::guistrobj::data_units(data as *const c_void) };
        ee_won_gui::guistring::narrow(&units, ee_won_gui::guistrobj::EE_WON_GSTR_WCHAR as u32)
    };
    let throw = |m: Vec<u8>| {
        ee_won_net::exc::raise_config(&m, true);
        Some(THROWN)
    };
    match op {
        Op::Throw => return throw(cstr(a)),
        Op::ThrowWithText => return throw([cstr(a), narrow(b)].concat()),
        _ => {}
    }
    let cfg = ee_won_gui::compcfg::obj_of(config as isize).cast::<c_void>();
    if cfg.is_null() {
        return None;
    }
    let mut out: isize = 0;
    let at = &mut out as *mut isize as isize;
    let name = match op {
        Op::FindNamed => cstr(a),
        Op::FindNamedText => narrow(a),
        _ => Vec::new(),
    };
    let (call, x, y) = match op {
        Op::ReadInt => (C::ReadInt, 0, 0),
        Op::ReadColor => (C::ReadColor, 0, 0),
        Op::EnsureComma => (C::EnsureComma, 0, 0),
        Op::EndOfString => (C::EndOfString, 0, 0),
        Op::FindNamed | Op::FindNamedText => (C::ChildComponent, name.as_ptr() as isize, name.len() as isize),
        Op::ReadCombo => (C::ReadComponent, 0, 0),
        _ => return None,
    };
    // SAFETY: a config call on the config's live Rust object; its answer at `out` (an int, a bool or a pointer:
    // the word zeroed first, read as the C++ type)
    let r = unsafe { ee_won_gui::compcfg::game_call(cfg, call, at, x, y, 0) }?;
    if r == ee_won_net::exc::EE_WON_THROWN {
        return Some(THROWN);
    }
    Some(match op {
        Op::ReadInt | Op::ReadColor => out as i32 as isize,
        Op::EndOfString => isize::from(out as u8 != 0),
        Op::EnsureComma => 0,
        // `SafeConfigGetMade(c->ReadComponent(), ComboBox, "ComboBox")`
        Op::ReadCombo => {
            if !ee_won_gui::compmade::ee_won_comp_made_is(
                out as *const c_void,
                ee_won_gui::compmade::EeWonMadeClass::ComboBox,
            ) {
                return throw(b"Invalid ComboBox".to_vec());
            }
            out
        }
        _ => out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn run(which: EeWonLobbyCfgRdCall, key: &str, answer: &dyn Fn(Op) -> isize) -> (isize, Vec<String>) {
        let log = RefCell::new(Vec::new());
        let o = |op: Op, a: isize, _: isize, _: isize| {
            log.borrow_mut().push(format!("{op:?}"));
            let _ = a;
            answer(op)
        };
        let r = read(which, key.as_ptr() as isize, key.len() as isize, 0, 0, &o).unwrap_or(THROWN);
        (r, log.into_inner())
    }

    #[test]
    fn a_bad_group_throws_and_releases_its_text() {
        let (r, log) = run(EeWonLobbyCfgRdCall::ChatCtrl, "GROUPTYPE", &|op| match op {
            Op::ReadString => 0x40,
            Op::TextNameIndex => -1,
            _ => 0,
        });
        assert_eq!(
            (r, log.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
            (THROWN, vec!["Base", "ReadString", "TextNameIndex", "ThrowWithText", "TextRelease"])
        );
        let (r, log) = run(EeWonLobbyCfgRdCall::ChatCtrl, "COLOR_USER", &|_| 0);
        assert_eq!(
            (r, log.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
            (1, vec!["Base", "ReadColor", "ChatSetField"])
        );
        let (r, _) = run(EeWonLobbyCfgRdCall::ChatCtrl, "NOPE", &|_| 0);
        assert_eq!(r, 0);
    }

    #[test]
    fn a_column_needs_its_list_and_header() {
        let (r, log) = run(EeWonLobbyCfgRdCall::ServerList, "ADDCOLUMN", &|_| 0);
        assert_eq!((r, log.last().unwrap().as_str()), (THROWN, "Throw"));
        let (r, log) = run(EeWonLobbyCfgRdCall::ServerList, "ADDCOLUMN", &|op| match op {
            Op::ServerCfg => 0x50,
            Op::ReadString | Op::FindNamedText | Op::ServerAddColumnText => 0x60,
            Op::ReadInt => 120,
            Op::EndOfString => 1,
            Op::ServerNumColumns => 3,
            _ => 0,
        });
        assert_eq!(r, 1);
        // the column's text released last, at the reader's end
        assert_eq!(
            log[log.len() - 6..],
            [
                "ServerColumnsInc",
                "ServerNumColumns",
                "ListColumnWidth",
                "ServerHeaderSetColumnItem",
                "ServerPushColumn",
                "TextRelease"
            ]
        );
    }
}
