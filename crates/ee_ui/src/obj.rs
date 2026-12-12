//! The toolkit's whole objects (R6 ui round 10): a control class whose state and every method live in a Rust object,
//! the C++ class a shim of one-line forwarders, its constructor and destructor and one host function (the op
//! switch). The pattern of ee_won's widgets (`ctobj.rs`, `guihost.rs`).
//!
//! Every call out of a Rust object is one [`EeUiOp`] on its C++ object: `UIControl`'s members (the base class stays
//! C++: the form, the trigger events, the background rhombus, the capture), the virtuals a subclass may override
//! (they go through the C++ object so the override runs), and the C++ objects the class owns (bitmaps, texts,
//! rhombi) named by their address. Integers travel in `a`..`d`; floats (points, rectangles,
//! colours) in a four-float buffer `f`, read by the host for inputs and written for outputs. A rectangle is
//! `GERectangle`'s member order (bottom, left, right, top), a point (x, y), a colour (red, green, blue).
//!
//! The ops marked *pure* only read; the goldens answer them from the world's state, the rest are traced call by call.

use core::ffi::c_void;
use std::sync::{Mutex, MutexGuard};

use crate::rect::{UiPoint, UiRect};

/// A `Send + Sync` cell backed by a `Mutex`, drop-in replacement for `Cell`/`RefCell` inside
/// shared `Arc`-referenced UI objects.
pub(crate) struct SyncCell<T>(Mutex<T>);

#[allow(dead_code)]
impl<T> SyncCell<T> {
    pub(crate) const fn new(v: T) -> Self {
        Self(Mutex::new(v))
    }

    pub(crate) fn get(&self) -> T
    where
        T: Copy,
    {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn set(&self, v: T) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = v;
    }

    pub(crate) fn replace(&self, v: T) -> T {
        core::mem::replace(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()), v)
    }

    pub(crate) fn borrow(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn borrow_mut(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn get_mut(&mut self) -> &mut T {
        self.0.get_mut().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn take(&self) -> T
    where
        T: Default,
    {
        core::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub(crate) fn as_ptr(&self) -> *const T {
        &*self.0.lock().unwrap_or_else(|e| e.into_inner()) as *const T
    }
}

/// The calls out of a whole object (numbered in ranges per class; the numbers appear in the goldens).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiOp {
    // ---- UIControl (the base class, on the object itself)
    /// The virtual `SetDirty(a != 0)`.
    SetDirty = 5,
    /// The virtual `ReleaseCapturedMouse()`.
    ReleaseMouse = 9,
    /// *Pure*: the form's `GetTabStop()`.
    TabStop = 16,
    /// *Pure*: the form's `GetTabbingOn()`.
    TabbingOn = 17,

    /// Bitmap `a`'s `Dereference()`.
    BitmapRelease = 24,
    /// Scale the bitmap used by a replayed manager.
    #[cfg(test)]
    BitmapSetScale = 28,

    // ---- Control parts used by the form replay.
    /// `delete` part `a`.
    #[cfg(test)]
    DeletePart = 43,
    /// Part `a`'s virtual `CopyData()` -> its result.
    #[cfg(test)]
    PartCopyData = 44,
    /// Part `a`'s virtual `DrawPolygons()` -> its result.
    #[cfg(test)]
    PartDrawPolygons = 45,
    /// Part `a`'s virtual `DrawTextA()` -> its result.
    #[cfg(test)]
    PartDrawText = 46,
    /// *Pure*: part `a`'s `GetRectangle()` -> `f`.
    #[cfg(test)]
    PartRect = 47,
    /// Part `a`'s virtual `SetLocation(f[0], f[1])`.
    #[cfg(test)]
    PartSetLocation = 52,
    /// Part `a`'s virtual `SetBgColor(f[0..3])`.
    PartSetBgColor = 61,

    // ---- Background rhombus operations.
    /// Rhombus `a`'s `SetRectangle(f)`.
    RhombusSetRect = 71,
    /// Copy a background rhombus.
    RhombusCopy = 72,
    /// Rhombus `a`'s `SetOpacity(f[0])`.
    RhombusSetOpacity = 73,
    /// Rhombus `a`'s `SetColor(f[0..3])`.
    RhombusSetColor = 74,

    /// *Pure*: bitmap `a`'s `GetXScale()`, `GetYScale()` -> `f[0]`, `f[1]`.
    #[cfg(test)]
    BitmapScale = 113,

    // ---- Help polling.
    /// `new TMPoll(a, 0, false)` -> the poll.
    PollCreate = 130,
    /// `delete` poll `a`.
    PollDelete = 131,
    /// *Pure*: poll `a`'s `GetIsRunning()`.
    PollRunning = 132,
    /// Poll `a`'s `Poll()` -> its result (nonzero: the time ran out).
    PollPoll = 133,
    /// Poll `a`'s `Start()`.
    PollStart = 134,
    /// Poll `a`'s `Stop()`.
    PollStop = 135,
    /// Poll `a`'s `SetTimeDelay(b)`.
    #[cfg(test)]
    PollSetDelay = 137,

    // ---- Display and background settings.
    /// The virtual `SetDisplayMode(a)`.
    SetDisplayMode = 142,
    /// *Pure*: `GetBgOpacity()` -> `f[0]`.
    BgOpacity = 143,
    /// The virtual `SetBgOpacity(f[0])`.
    SetBgOpacity = 145,

    /// *Pure*: part `a`'s `GetCopiedDrawRectangle()` -> `f`.
    #[cfg(test)]
    PartCopiedDrawRect = 164,
    /// The virtual `SetLocation(f[0], f[1])`.
    VirtSetLocation = 169,

    /// `new GERhombus` -> the rhombus.
    RhombusCreate = 186,
    /// `delete` rhombus `a`.
    RhombusDelete = 187,

    // ---- UIForm (R6 ui round 16): its controls, groups, backgrounds, hot keys, events and the manager by address
    /// *Pure*: control `a`'s virtual `GetType()`.
    #[cfg(test)]
    FormCtlType = 200,
    /// *Pure*: control `a`'s `UIEntity::GetType()`.
    #[cfg(test)]
    FormCtlEntityType = 201,
    /// *Pure*: control `a`'s `GetDisplayMode()`.
    #[cfg(test)]
    FormCtlDisplayMode = 202,
    /// *Pure*: control `a`'s `GetIsDirty()`.
    #[cfg(test)]
    FormCtlDirty = 203,
    /// *Pure*: control `a`'s `GetDrawCount()`.
    #[cfg(test)]
    FormCtlDrawCount = 204,
    /// *Pure*: control `a`'s `GetIndex()`.
    #[cfg(test)]
    FormCtlIndex = 205,
    /// *Pure*: control `a`'s `GetId()`.
    #[cfg(test)]
    FormCtlId = 206,
    /// *Pure*: control `a`'s virtual `GetTabable()`.
    #[cfg(test)]
    FormCtlTabable = 207,
    /// *Pure*: radio button `a`'s `GetIsChecked()`.
    #[cfg(test)]
    FormCtlChecked = 208,
    /// *Pure*: control `a`'s virtual `GetIMEEnabled()`.
    #[cfg(test)]
    FormCtlImeEnabled = 209,
    /// *Pure*: group `a`'s `GetIsEnabled()`.
    #[cfg(test)]
    FormGroupEnabled = 210,
    /// *Pure*: group `a`'s `GetEntityCount()`.
    #[cfg(test)]
    FormGroupCount = 211,
    /// *Pure*: hot key `a`'s `GetAlwaysFire()`.
    #[cfg(test)]
    FormHotKeyAlways = 216,
    /// *Pure*: hot key `a`'s `GetKeyCount()`.
    #[cfg(test)]
    FormHotKeyKeys = 217,
    /// *Pure*: the manager's `GetNumberOfSurfaces()`.
    FormSurfaces = 218,
    /// *Pure*: the manager's screen window's `GetWidth()`.
    FormWindowWidth = 219,
    /// *Pure*: the manager's screen window's `GetHeight()`.
    FormWindowHeight = 220,
    /// *Pure*: `UIControlsTable::GetUIControlsTable(a)`.
    #[cfg(test)]
    FormTable = 221,
    /// *Pure*: table `a`'s `GetFormIndex()`.
    #[cfg(test)]
    FormTableFormIndex = 222,
    /// *Pure*: table `a`'s `GetGroup()`.
    #[cfg(test)]
    FormTableGroup = 223,
    /// *Pure*: table `a`'s `GetIsVisible() == true`.
    #[cfg(test)]
    FormTableVisible = 224,
    /// *Pure*: table `a`'s `GetControlType()`.
    #[cfg(test)]
    FormTableType = 225,
    /// *Pure*: table `a`'s `GetStringTableID()`.
    #[cfg(test)]
    FormTableStringId = 226,
    /// *Pure*: the manager's `GetDrawCandidateWindow()`.
    #[cfg(test)]
    FormCandidateShown = 227,
    /// *Pure*: the candidate window's `GetIMECopyCandidateRectangle()` -> `f`.
    #[cfg(test)]
    FormCandidateRect = 228,
    /// *Pure*: label `a`'s `GetFitRectToText()`.
    #[cfg(test)]
    FormLabelFit = 229,
    /// *Pure*: `UIManager::GetMouseWheel() != NULL`.
    #[cfg(test)]
    FormMouseWheel = 230,
    /// *Pure*: `UIForm::sTabKey != NULL`.
    #[cfg(test)]
    FormKeysReady = 231,
    /// *Pure*: `gISKeyboard->GetEntity(a)`.
    #[cfg(test)]
    FormKeyEntity = 233,
    /// *Pure*: hot key `a`'s `mKey`.
    #[cfg(test)]
    FormHotKeyKey = 234,
    /// *Pure*: hot key `a`'s `mModifiers[0]`.
    #[cfg(test)]
    FormHotKeyMod0 = 235,
    /// *Pure*: hot key `a`'s `mModifiers[1]`.
    #[cfg(test)]
    FormHotKeyMod1 = 236,
    /// *Pure*: hot key `a`'s `mModifiers[2]`.
    #[cfg(test)]
    FormHotKeyMod2 = 237,
    /// Group `a`'s `GetEntity(b)` as a control.
    #[cfg(test)]
    FormGroupEntity = 240,
    /// `new UIEntityGroup` -> the group.
    #[cfg(test)]
    FormGroupNew = 241,
    /// `delete` group `a`.
    #[cfg(test)]
    FormGroupDelete = 242,
    /// Group `a`'s `AddEntity(control b)`.
    #[cfg(test)]
    FormGroupAdd = 243,
    /// Group `a`'s `RemoveEntity(control b)`.
    #[cfg(test)]
    FormGroupRemove = 244,
    /// Control `a`'s virtual `SetDirty(b != 0)`.
    #[cfg(test)]
    FormCtlSetDirty = 245,
    /// Control `a`'s virtual `SetDisplayMode(b)`.
    #[cfg(test)]
    FormCtlSetDisplayMode = 246,
    /// Control `a`'s virtual `HideControl()`.
    #[cfg(test)]
    FormCtlHide = 247,
    /// Control `a`'s `SetStringTableID(b)`.
    #[cfg(test)]
    FormCtlSetStringId = 248,
    /// Control `a`'s virtual `TabbedFrom()`.
    #[cfg(test)]
    FormCtlTabbedFrom = 249,
    /// Control `a`'s virtual `TabbedTo()`.
    #[cfg(test)]
    FormCtlTabbedTo = 250,
    /// Control `a`'s virtual `UpdateKeyboard()` -> its result.
    #[cfg(test)]
    FormCtlUpdateKeyboard = 251,
    /// Control `a`'s `UpdateMouse((f[0], f[1]))` -> its result.
    #[cfg(test)]
    FormCtlUpdateMouse = 252,
    /// Control `a`'s virtual `MouseWheelTurned(b)` -> its result.
    #[cfg(test)]
    FormCtlWheelTurned = 253,
    /// Control `a`'s `FireTriggerEvent(b)`.
    #[cfg(test)]
    FormCtlFireTrigger = 254,
    /// Control `a`'s virtual `ReleaseCapturedMouse()`.
    #[cfg(test)]
    FormCtlReleaseMouse = 255,
    /// Control `a`'s virtual `ReleaseCapturedKeyboard()`.
    #[cfg(test)]
    FormCtlReleaseKeyboard = 256,
    /// Control `a`'s virtual `GetHelpString` into the host's help string (emptied first) -> its result.
    #[cfg(test)]
    FormHelpGet = 257,
    /// Label `a`'s `SetText(the host's help string, true)`.
    #[cfg(test)]
    FormHelpSetText = 258,
    /// `new UIHotKey(this, *hot key a)` -> the copy.
    #[cfg(test)]
    FormHotKeyCopy = 266,
    /// `delete` hot key `a`.
    #[cfg(test)]
    FormHotKeyDelete = 267,
    /// Hot key `a`'s `mEnabled = b != 0`.
    #[cfg(test)]
    FormHotKeySetEnabled = 268,
    /// Hot key `a`'s virtual `FireEvents()` -> whether one fired.
    #[cfg(test)]
    FormHotKeyFire = 269,
    /// `new UIHotKey` for `AddHotKey`: `mForm = this`, `GetEntity(a, mKey)`, `CalculateKeyCount()` -> it.
    #[cfg(test)]
    FormHotKeyTemp = 270,
    /// Hot key `a`'s `SetModifier(b, slot c)`.
    #[cfg(test)]
    FormHotKeySetModifier = 271,
    /// Hot key `a`'s event `b` (0 just pressed, 1 pressed, 2 just unpressed, 3 double pressed) set to `c`.
    #[cfg(test)]
    FormHotKeySetEvent = 272,
    /// Hot key `a`'s `mAlwaysFire = b != 0`.
    #[cfg(test)]
    FormHotKeySetAlways = 273,
    /// Event `a`'s `b`: 0 `Uninitialize()`, 1 `Dereference()`, 2 `Reference()`, 3 `Initialize()`.
    FormEventCall = 274,
    /// Event `a`'s `ProcessEvent(this, NULL)` -> its result.
    FormEventProcess = 275,
    /// The historical form replay includes an implicit wheel callback.
    #[cfg(test)]
    FormWheelEventNew = 276,
    /// The manager's `ProcessAllEventsForForm(this)`.
    FormManagerProcessEvents = 277,
    /// The manager's `AddDirtyRectangle(f, this)`.
    FormManagerAddDirty = 278,
    /// The manager's `StopMusic()`.
    #[cfg(test)]
    FormMusicStop = 279,
    /// The manager's `StartMusic(UWideString((const char*)a))` (the goldens trace the bytes' hash).
    #[cfg(test)]
    FormMusicStart = 280,
    /// The manager's `CreateFormEvent(a)` -> the event.
    #[cfg(test)]
    FormCreateFormEvent = 281,
    /// Table `a`'s `CreateControl(the manager)` -> the control.
    #[cfg(test)]
    FormTableCreateControl = 282,
    /// Table `a`'s `CreateControlEvent(this)`.
    #[cfg(test)]
    FormTableCreateEvent = 283,
    /// Table `a`'s `RelayoutControl(control b, the manager)`.
    #[cfg(test)]
    FormTableRelayout = 284,
    /// `delete` form manager `a`.
    #[cfg(test)]
    FormManagerDelete = 285,
    /// `TSScheduler::CreateCriticalSection` -> the lock.
    #[cfg(test)]
    FormLockNew = 286,
    /// `TSScheduler::DestroyCriticalSection(a)`.
    #[cfg(test)]
    FormLockDelete = 287,
    /// Lock `a`'s `Enter()`.
    #[cfg(test)]
    FormLockEnter = 288,
    /// Lock `a`'s `Leave()`.
    #[cfg(test)]
    FormLockLeave = 289,
    /// `gISKeyboard->GetEntity(kKeyTab, sTabKey)`, then `kKeyShift`'s into `sShiftKey`.
    #[cfg(test)]
    FormKeysFetch = 290,
    /// `sTabKey->JustPressed()`.
    #[cfg(test)]
    FormTabJustPressed = 291,
    /// `sShiftKey->GetValue()`.
    #[cfg(test)]
    FormShiftValue = 292,
    /// `UIManager::GetMouseWheelScrollAmount()`.
    #[cfg(test)]
    FormWheelAmount = 293,
    /// `gISMouse->GetEntity(a)` -> the entity.
    #[cfg(test)]
    FormMouseEntity = 294,
    /// Mouse entity `a`'s query `b` (`mouse::EntityQuery`).
    #[cfg(test)]
    FormMouseAsk = 295,
    /// The once-virtual `SetHelpTextPopupLocation()` (the goldens' test host only since LLE/UI round 10: the game
    /// dispatches by kind, formobj.rs EeUiForm::virt).
    #[cfg(test)]
    FormVirtHelpLocation = 296,
    /// The once-virtual `DrawBackground(f)` -> its result (likewise).
    #[cfg(test)]
    FormVirtDrawBackground = 297,
    /// The rasterizer's `Draw(text a, f, the manager's drawing surface)` -> its result.
    #[cfg(test)]
    FormTextDraw = 300,
    /// The rasterizer's `Draw(rhombus a, the manager's screen)` -> its result.
    #[cfg(test)]
    FormRhombusDraw = 301,
    /// Rhombus `a`'s `SetColor(label b's GetGEText()->GetFgColor())`.
    #[cfg(test)]
    FormRhombusLabelColor = 302,
    /// `TMGetTime()`.
    FormNow = 303,

    // ---- UIManager (R6 ui round 17, managerobj.rs); on the manager's C++ object
    /// *Pure*: form `a`'s `GetRectangle()` -> `f`.
    MgrFormRect = 400,
    /// *Pure*: form `a`'s `GetFormID()`.
    MgrFormId = 401,
    /// *Pure*: form `a`'s `GetUseGDIForText()`.
    #[cfg(test)]
    MgrFormUseGdi = 402,
    /// *Pure*: form `a`'s `GetKeyboardCaptured()` -> the control.
    #[cfg(test)]
    MgrFormKeyboard = 403,
    /// *Pure*: form `a`'s `GetMouseCaptured()` -> the control.
    #[cfg(test)]
    MgrFormMouse = 404,
    /// *Pure*: control `a`'s virtual `GetIMEEnabled()`.
    #[cfg(test)]
    MgrCtlIme = 405,
    /// *Pure*: `gISKeyboard->GetShouldUpdate()`.
    MgrKeyboardShouldUpdate = 406,
    /// *Pure*: `gISMouse->GetShouldUpdate()`.
    MgrMouseShouldUpdate = 407,
    /// *Pure*: the window of the manager's screen: 0 none, else 1 and its client origin in `f[0]`, `f[1]`.
    #[cfg(test)]
    MgrWindow = 408,
    /// *Pure*: that window's width | height << 32.
    MgrWindowSize = 409,
    /// *Pure*: texture `a`'s `(float)GetWidth()`, `(float)GetHeight()` -> `f[0]`, `f[1]`.
    #[cfg(test)]
    MgrTextureSize = 410,
    /// *Pure*: the rasterizer's `GetBlending(source, destination, screen)` -> source | destination << 32.
    #[cfg(test)]
    MgrBlending = 411,
    /// `TSScheduler::CreateCriticalSection` (assert line `a`) -> the lock.
    #[cfg(test)]
    MgrLockNew = 420,
    /// `TSScheduler::DestroyCriticalSection(a)`.
    #[cfg(test)]
    MgrLockDelete = 421,
    /// `LoadTexture("textures\UIControls")` (after the rasterizer's `GetScreen(screen)`) -> the referenced texture.
    #[cfg(test)]
    MgrTextureLoad = 422,
    /// Texture `a`'s `Dereference()`.
    #[cfg(test)]
    MgrTextureRelease = 423,
    /// `new GEBitmap` with `SetTexture(texture a, screen)` -> the bitmap.
    #[cfg(test)]
    MgrBitmapNew = 424,
    /// `CreateBitmap`'s first steps on bitmap `a`: `SetOpacity(1)`, `SetTextureCoordinates` from `(f[0], f[1])` to
    /// `(f[2], f[3])` (top-left, top-right, bottom-left, bottom-right).
    #[cfg(test)]
    MgrBitmapCoords = 425,
    /// `CreateBitmapForScaledControl`'s copy of bitmap `a`: a new bitmap on its texture with its four coordinates.
    #[cfg(test)]
    MgrScaledBitmapNew = 426,
    /// Form `a`'s call `b`: 0 `Open`, 1 `Close`, 2 `Activate`, 3 `Deactivate`, 4 `ClearAllClipRectangles`,
    /// 5 `SetAllControlsDirty`, 6 `CopyData`, 7 `DrawPolygons`, 8 `DrawTextA`, 9 `UpdateKeyboard`, 10 `UpdateMouse`,
    /// 11 `delete` -> its result.
    MgrFormCall = 427,
    /// Form `a`'s call `b` with `f`: 0 `AddDirtyRectangle`, 1 `RedrawIntersectControls`, 2 `AddClipRectangle`,
    /// 3 `RelayoutForm`, 4 `UpdateMouseLocation(f[0], f[1])`.
    MgrFormRectCall = 428,
    /// Form `a`'s IME call `b` (`manager_media::ImeCall`) with the C++ call's arguments `c` -> its result.
    #[cfg(test)]
    MgrFormIme = 429,
    /// Form `a`'s `UpdateTranslatedKey(the one character at b, repeat c)` -> its result.
    #[cfg(test)]
    MgrTranslatedKey = 430,
    /// Event `a`'s `ProcessEvent(form b, entity c)`.
    MgrEventProcess = 431,
    /// Recorded event factories in the original manager golden.
    #[cfg(test)]
    MgrCallback = 432,
    /// `new UIIMECandidate(manager, 0.2, 0.35, font a)` -> the candidate window.
    #[cfg(test)]
    MgrCandidateNew = 433,
    /// Candidate window `a`'s call `b`: 0 `DrawPolygons`, 1 `DrawTextA`, 2 `CloseCandidateWindow`, 3 `CopyData`,
    /// 4 `delete` -> its result.
    #[cfg(test)]
    MgrCandidateCall = 434,
    /// Candidate window `a`'s `SetCandidateList(*(UIIMECandidateList*)b, f[0])`.
    #[cfg(test)]
    MgrCandidateSetList = 435,
    /// Candidate window `a`'s `OpenCandidateWindow(f, control)`: the control rectangle's bottom and left as float bits
    /// in `b` (low, high), its right and top in `c`.
    #[cfg(test)]
    MgrCandidateOpen = 436,
    /// The rasterizer's `SetBlending(a, b, screen)`.
    #[cfg(test)]
    MgrSetBlending = 437,
    /// `UIHotKey::UpdatePressedPollAmount()`.
    MgrHotKeyPoll = 438,
    /// `UIHotKey::DeleteHotKeys()`.
    MgrHotKeysDelete = 439,
    /// The manager's virtual `UpdateKeyboard()` -> its result.
    #[cfg(test)]
    MgrVirtUpdateKeyboard = 440,
    /// The manager's virtual `UpdateMouse(f[0], f[1])` -> its result.
    #[cfg(test)]
    MgrVirtUpdateMouse = 441,
    /// The sound manager's `Stop(instance a, false)`.
    #[cfg(test)]
    MgrSoundStop = 442,
    /// The sound manager's `Unload(a)`.
    #[cfg(test)]
    MgrSoundUnload = 443,
    /// The sound manager's `Load(name a, 0, 1)` -> the id (-1: failed).
    #[cfg(test)]
    MgrSoundLoad = 444,
    /// The sound manager's `PlayAndReturnReferencedNode(a, f[0], 0, 1, true, NULL)` -> the instance.
    #[cfg(test)]
    MgrSoundPlay = 445,
    /// The sound manager's `SetSoundParameters(instance a, f[0], 0, 1)`.
    #[cfg(test)]
    MgrSoundParameters = 446,
    /// Sound instance `a`'s `Reference()` (`b` 0) or `Dereference()` (1).
    #[cfg(test)]
    MgrInstanceRef = 447,

    // ---- UIControl's record (R6 ui round 19, controlobj.rs): on the control's C++ object; the rhombus ops take 0 the
    // background, 1 its copy; the record also uses SetDirty, RhombusSetRect, RhombusCopy, RhombusSetOpacity,
    // RhombusSetColor, VirtSetLocation, TabStop, TabbingOn, FormSurfaces, FormCtlSetDirty and FormEventCall
    /// *Pure*: the form's `GetControl(a)`.
    CtlFormControl = 520,
    /// *Pure*: the form's `GetControl(a)`'s left button flag.
    CtlSlotLeftDown = 521,
    /// *Pure*: the form's `GetControl(a)`'s right button flag.
    CtlSlotRightDown = 522,
    /// *Pure*: the form's `GetEntityGroupById(a)->GetIsEnabled()`.
    CtlGroupEnabled = 523,
    /// *Pure*: the manager's `GetCurrentForm()`.
    CtlCurrentForm = 524,
    /// *Pure*: the form's `GetKeyboardCaptured()`.
    CtlKeyboardCaptured = 525,
    /// *Pure*: the form's `GetMouseCaptured()`.
    CtlMouseCaptured = 526,
    /// The form's `SetKeyboardCaptured(control a)`.
    CtlSetKeyboardCaptured = 527,
    /// The form's `SetMouseCaptured(control a)`.
    CtlSetMouseCaptured = 528,
    /// The virtual `HideControl()`.
    CtlHide = 529,
    /// The manager's `AddDirtyRectangle(f, the form)`.
    CtlAddDirty = 530,
    /// The form's `Tab()`.
    CtlTab = 531,
    /// The manager's `AddEventToTrigger(event a, the form, this)`.
    CtlAddEvent = 532,
    /// The string table's `GetString(b, *(UWideString*)a)`.
    #[cfg(test)]
    CtlHelpString = 533,
    /// The virtual `TabbedTo()` (the direct path's, `direct.rs`; `ReleaseMouse`, `SetDisplayMode` and `SetBgOpacity`
    /// are its other virtuals on the record's host).
    CtlTabbedTo = 534,
    /// The rasterizer's `Draw(the copied background rhombus, the screen)` (`UIControl::DrawPolygons`, UI round 16).
    #[cfg(test)]
    CtlDrawCopiedBg = 535,
    /// The virtual `DrawBorder(f, a)` -> its result.
    #[cfg(test)]
    CtlVirtDrawBorder = 536,
    /// The virtual `MouseLButtonDown()` -> its result.
    CtlVirtMouseDown = 537,
    /// *Pure*: the background rhombus's opacity (`GetOpacityPerVertex`'s last vertex) -> `f[0]`.
    CtlBgRhombusOpacity = 538,

    /// The file's `Open(kFileAccessRead)`.
    BgtFileOpen = 597,
    /// The file's count read -> its result, the count's bits in f[0].
    BgtFileCount = 598,
    /// The file's read of `c` bytes into `b` -> its result.
    BgtFileRead = 599,
    /// The file's `Close()`.
    BgtFileClose = 600,

    // 610..614: the movie control's calls on its movie (R6 ui round 21; gone with the movies)

    // ---- the events (R6 ui round 21, eventobj.rs): on the event's record, or on the events file (with the
    // background table's file ops, 597..600)
    /// The event's virtual `InitializeEvent()` -> its result.
    #[cfg(test)]
    EvInitialize = 630,
    /// The event's virtual `UninitializeEvent()` -> its result.
    #[cfg(test)]
    EvUninitialize = 631,
    /// The owner `b` of kind `a` (0 `UIControlsTable::GetUIControlsTable(b)`, 1 manager `c`'s `GetFormByID(b)`).
    #[cfg(test)]
    EvOwner = 632,
    /// Owner `b` (of kind `a`)'s `AddEvent` of the event id `c` and type `d`.
    #[cfg(test)]
    EvAdd = 633,

    // ---- the entity groups (R6 ui round 21, groupobj.rs): on entity a
    /// *Pure*: entity `a` is a button (`GetType() == kControlTypeButton`).
    #[cfg(test)]
    GrpIsButton = 640,
    /// *Pure*: control `a`'s display mode is `kDisplayModeShown`.
    #[cfg(test)]
    GrpShown = 641,
    /// *Pure*: control `a`'s form is its manager's current form.
    #[cfg(test)]
    GrpOnCurrentForm = 642,
    /// The manager's `AddDirtyRectangle` of control `a`'s rectangle on its form.
    #[cfg(test)]
    GrpAddDirty = 643,
    /// Control `a`'s `HideControl()`.
    #[cfg(test)]
    GrpHide = 644,
    /// Control `a`'s `SetDirty(true)`.
    #[cfg(test)]
    GrpSetDirty = 645,
    /// *Pure*: control `a`'s form's `GetTabbingOn()`.
    #[cfg(test)]
    GrpTabbing = 646,
    /// *Pure*: control `a`'s form's tab stop is its index.
    #[cfg(test)]
    GrpIsTabStop = 647,
    /// Control `a`'s form's `Tab()`.
    #[cfg(test)]
    GrpTab = 648,
    /// Hot key `a`'s `SetEnabled(b != 0)`.
    #[cfg(test)]
    GrpSetEnabled = 649,
}

impl EeUiOp {
    /// Whether the op only reads (the goldens answer those from the world's state).
    #[cfg(test)]
    pub fn is_pure(self) -> bool {
        use EeUiOp::*;
        matches!(
            self,
            TabStop
                | TabbingOn
                | BitmapScale
                | PollRunning
                | BgOpacity
                | PartRect
                | PartCopiedDrawRect
                | FormCtlType
                | FormCtlEntityType
                | FormCtlDisplayMode
                | FormCtlDirty
                | FormCtlDrawCount
                | FormCtlIndex
                | FormCtlId
                | FormCtlTabable
                | FormCtlChecked
                | FormCtlImeEnabled
                | FormGroupEnabled
                | FormGroupCount
                | FormHotKeyAlways
                | FormHotKeyKeys
                | FormSurfaces
                | FormWindowWidth
                | FormWindowHeight
                | FormTable
                | FormTableFormIndex
                | FormTableGroup
                | FormTableVisible
                | FormTableType
                | FormTableStringId
                | FormCandidateShown
                | FormCandidateRect
                | FormLabelFit
                | FormMouseWheel
                | FormKeysReady
                | FormKeyEntity
                | FormHotKeyKey
                | FormHotKeyMod0
                | FormHotKeyMod1
                | FormHotKeyMod2
                | MgrFormUseGdi
                | MgrBlending
                | MgrFormRect
                | MgrFormId
                | MgrFormKeyboard
                | MgrFormMouse
                | MgrCtlIme
                | MgrKeyboardShouldUpdate
                | MgrMouseShouldUpdate
                | MgrWindow
                | MgrWindowSize
                | MgrTextureSize
                | CtlFormControl
                | CtlSlotLeftDown
                | CtlSlotRightDown
                | CtlGroupEnabled
                | CtlCurrentForm
                | CtlKeyboardCaptured
                | CtlMouseCaptured
                | CtlBgRhombusOpacity
                | GrpIsButton
                | GrpShown
                | GrpOnCurrentForm
                | GrpTabbing
                | GrpIsTabStop
        )
    }
}

/// A whole object's host: `(the C++ object, op, a, b, c, d, f)` -> the op's result.
pub type EeUiHostFn =
    Option<unsafe fn(obj: *mut c_void, op: EeUiOp, a: isize, b: isize, c: isize, d: isize, f: *mut f32) -> isize>;

/// A Rust object's way back into its C++ object.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    pub obj: usize,
    pub f: EeUiHostFn,
}

impl Host {
    /// Constructs a host for a raw object pointer and callback.
    pub fn new(obj: *mut c_void, f: EeUiHostFn) -> Self {
        Self { obj: obj as usize, f }
    }

    /// Returns the raw object pointer.
    pub fn obj_ptr(&self) -> *mut c_void {
        self.obj as *mut c_void
    }

    /// An op with integers only.
    pub fn op(&self, op: EeUiOp, a: isize, b: isize, c: isize, d: isize) -> isize {
        let mut f = [0.0f32; 4];
        self.op_f(op, a, b, c, d, &mut f)
    }

    /// An op with the float buffer.
    pub fn op_f(&self, op: EeUiOp, a: isize, b: isize, c: isize, d: isize, f: &mut [f32; 4]) -> isize {
        match self.f {
            // SAFETY: the host was given with its object; the buffer is four live floats; no borrow of a Rust
            // object's state is live across the call (callers copy their state out first)
            Some(h) => unsafe { h(self.obj as *mut c_void, op, a, b, c, d, f.as_mut_ptr()) },
            None => 0,
        }
    }

    /// A wide op (`EeUiOp::is_wide`): twelve floats.
    pub fn op_wide(&self, op: EeUiOp, a: isize, b: isize, c: isize, d: isize, f: &mut [f32; 12]) -> isize {
        match self.f {
            // SAFETY: as op_f, with twelve live floats
            Some(h) => unsafe { h(self.obj as *mut c_void, op, a, b, c, d, f.as_mut_ptr()) },
            None => 0,
        }
    }

    /// An op taking a point.
    pub fn op_point(&self, op: EeUiOp, a: isize, p: UiPoint) -> isize {
        let mut f = [p.x, p.y, 0.0, 0.0];
        self.op_f(op, a, 0, 0, 0, &mut f)
    }

    /// An op taking a rectangle.
    pub fn op_rect(&self, op: EeUiOp, a: isize, b: isize, r: UiRect) -> isize {
        let mut f = rect_buf(r);
        self.op_f(op, a, b, 0, 0, &mut f)
    }

    /// An op answering a rectangle.
    pub fn get_rect(&self, op: EeUiOp, a: isize) -> UiRect {
        let mut f = [0.0f32; 4];
        self.op_f(op, a, 0, 0, 0, &mut f);
        buf_rect(&f)
    }

    /// An op answering a point.
    pub fn get_point(&self, op: EeUiOp, a: isize) -> UiPoint {
        let mut f = [0.0f32; 4];
        self.op_f(op, a, 0, 0, 0, &mut f);
        UiPoint { x: f[0], y: f[1] }
    }
}

/// A rectangle in the float buffer.
pub(crate) fn rect_buf(r: UiRect) -> [f32; 4] {
    [r.bottom, r.left, r.right, r.top]
}

/// The float buffer as a rectangle.
pub(crate) fn buf_rect(f: &[f32; 4]) -> UiRect {
    UiRect { bottom: f[0], left: f[1], right: f[2], top: f[3] }
}

/// Reads the four floats a call's `f` points at (zeros for NULL).
///
/// # Safety
/// `f` is NULL or points at four live floats.
pub(crate) unsafe fn read_buf(f: *const f32) -> [f32; 4] {
    if f.is_null() {
        return [0.0; 4];
    }
    // SAFETY: the contract
    unsafe { [*f, *f.add(1), *f.add(2), *f.add(3)] }
}

/// Writes the four floats back to a call's `f` (nothing for NULL).
///
/// # Safety
/// `f` is NULL or points at four live floats.
pub(crate) unsafe fn write_buf(f: *mut f32, v: [f32; 4]) {
    if f.is_null() {
        return;
    }
    for (i, x) in v.iter().enumerate() {
        // SAFETY: the contract
        unsafe { *f.add(i) = *x };
    }
}

#[cfg(test)]
pub mod replay;
