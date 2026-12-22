//! The low-level engine's named integer constants, with the original's values; each comment gives the evidence for
//! its original name, "(provisional name)" marks an inferred one. Variants drop the original's `k<Group>` prefix
//! (`kKeyEscape` is `KeyCode::Escape`, `kErrorOK` is `ErrorCode::Ok`).

/// ISKeyboard entity index: the DirectInput DIK_* scan code; 0xe0..0xe2 the either-side ISExtendedKeys; 0x7fff no key
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCode {
    /// DirectInput 7 dinput.h DIK_ESCAPE = 0x01
    Escape = 0x01,
    /// DirectInput 7 dinput.h DIK_1 = 0x02
    Digit1 = 0x02,
    /// DirectInput 7 dinput.h DIK_2 = 0x03
    Digit2 = 0x03,
    /// DirectInput 7 dinput.h DIK_3 = 0x04
    Digit3 = 0x04,
    /// DirectInput 7 dinput.h DIK_4 = 0x05
    Digit4 = 0x05,
    /// DirectInput 7 dinput.h DIK_5 = 0x06
    Digit5 = 0x06,
    /// DirectInput 7 dinput.h DIK_6 = 0x07
    Digit6 = 0x07,
    /// DirectInput 7 dinput.h DIK_7 = 0x08
    Digit7 = 0x08,
    /// DirectInput 7 dinput.h DIK_8 = 0x09
    Digit8 = 0x09,
    /// DirectInput 7 dinput.h DIK_BACK = 0x0e
    Back = 0x0e,
    /// DirectInput 7 dinput.h DIK_TAB = 0x0f
    Tab = 0x0f,
    /// DirectInput 7 dinput.h DIK_Q = 0x10
    Q = 0x10,
    /// DirectInput 7 dinput.h DIK_W = 0x11
    W = 0x11,
    /// DirectInput 7 dinput.h DIK_R = 0x13
    R = 0x13,
    /// DirectInput 7 dinput.h DIK_T = 0x14
    T = 0x14,
    /// DirectInput 7 dinput.h DIK_Y = 0x15
    Y = 0x15,
    /// DirectInput 7 dinput.h DIK_U = 0x16
    U = 0x16,
    /// DirectInput 7 dinput.h DIK_I = 0x17
    I = 0x17,
    /// DirectInput 7 dinput.h DIK_LBRACKET = 0x1a
    LBracket = 0x1a,
    /// DirectInput 7 dinput.h DIK_RBRACKET = 0x1b
    RBracket = 0x1b,
    /// DirectInput 7 dinput.h DIK_RETURN = 0x1c
    Return = 0x1c,
    /// DirectInput 7 dinput.h DIK_A = 0x1e
    A = 0x1e,
    /// DirectInput 7 dinput.h DIK_S = 0x1f
    S = 0x1f,
    /// DirectInput 7 dinput.h DIK_D = 0x20
    D = 0x20,
    /// DirectInput 7 dinput.h DIK_F = 0x21
    F = 0x21,
    /// DirectInput 7 dinput.h DIK_G = 0x22
    G = 0x22,
    /// DirectInput 7 dinput.h DIK_H = 0x23
    H = 0x23,
    /// DirectInput 7 dinput.h DIK_L = 0x26
    L = 0x26,
    /// DirectInput 7 dinput.h DIK_SEMICOLON = 0x27
    Semicolon = 0x27,
    /// DirectInput 7 dinput.h DIK_GRAVE = 0x29
    Grave = 0x29,
    /// DirectInput 7 dinput.h DIK_BACKSLASH = 0x2b
    Backslash = 0x2b,
    /// DirectInput 7 dinput.h DIK_Z = 0x2c
    Z = 0x2c,
    /// DirectInput 7 dinput.h DIK_X = 0x2d
    X = 0x2d,
    /// DirectInput 7 dinput.h DIK_C = 0x2e
    C = 0x2e,
    /// DirectInput 7 dinput.h DIK_V = 0x2f
    V = 0x2f,
    /// DirectInput 7 dinput.h DIK_B = 0x30
    B = 0x30,
    /// DirectInput 7 dinput.h DIK_N = 0x31
    N = 0x31,
    /// DirectInput 7 dinput.h DIK_M = 0x32
    M = 0x32,
    /// DirectInput 7 dinput.h DIK_COMMA = 0x33
    Comma = 0x33,
    /// DirectInput 7 dinput.h DIK_PERIOD = 0x34
    Period = 0x34,
    /// DirectInput 7 dinput.h DIK_SLASH = 0x35
    Slash = 0x35,
    /// DirectInput 7 dinput.h DIK_SPACE = 0x39
    Space = 0x39,
    /// DirectInput 7 dinput.h DIK_F1 = 0x3b
    F1 = 0x3b,
    /// DirectInput 7 dinput.h DIK_F2 = 0x3c
    F2 = 0x3c,
    /// DirectInput 7 dinput.h DIK_F3 = 0x3d
    F3 = 0x3d,
    /// DirectInput 7 dinput.h DIK_F4 = 0x3e
    F4 = 0x3e,
    /// DirectInput 7 dinput.h DIK_F5 = 0x3f
    F5 = 0x3f,
    /// DirectInput 7 dinput.h DIK_F9 = 0x43
    F9 = 0x43,
    /// DirectInput 7 dinput.h DIK_F10 = 0x44
    F10 = 0x44,
    /// DirectInput 7 dinput.h DIK_NUMPAD7 = 0x47
    Numpad7 = 0x47,
    /// DirectInput 7 dinput.h DIK_NUMPAD8 = 0x48
    Numpad8 = 0x48,
    /// DirectInput 7 dinput.h DIK_SUBTRACT = 0x4a
    Subtract = 0x4a,
    /// DirectInput 7 dinput.h DIK_NUMPAD4 = 0x4b
    Numpad4 = 0x4b,
    /// DirectInput 7 dinput.h DIK_NUMPAD6 = 0x4d
    Numpad6 = 0x4d,
    /// DirectInput 7 dinput.h DIK_ADD = 0x4e
    Add = 0x4e,
    /// DirectInput 7 dinput.h DIK_NUMPAD1 = 0x4f
    Numpad1 = 0x4f,
    /// DirectInput 7 dinput.h DIK_NUMPAD2 = 0x50
    Numpad2 = 0x50,
    /// DirectInput 7 dinput.h DIK_DECIMAL = 0x53
    Decimal = 0x53,
    /// DirectInput 7 dinput.h DIK_F11 = 0x57
    F11 = 0x57,
    /// DirectInput 7 dinput.h DIK_NUMPADENTER = 0x9c
    NumpadEnter = 0x9c,
    /// DirectInput 7 dinput.h DIK_HOME = 0xc7
    Home = 0xc7,
    /// DirectInput 7 dinput.h DIK_UP = 0xc8
    Up = 0xc8,
    /// DirectInput 7 dinput.h DIK_PRIOR = 0xc9
    Prior = 0xc9,
    /// DirectInput 7 dinput.h DIK_LEFT = 0xcb
    Left = 0xcb,
    /// DirectInput 7 dinput.h DIK_RIGHT = 0xcd
    Right = 0xcd,
    /// DirectInput 7 dinput.h DIK_END = 0xcf
    End = 0xcf,
    /// DirectInput 7 dinput.h DIK_DOWN = 0xd0
    Down = 0xd0,
    /// DirectInput 7 dinput.h DIK_INSERT = 0xd2
    Insert = 0xd2,
    /// DirectInput 7 dinput.h DIK_DELETE = 0xd3
    Delete = 0xd3,
    /// ISKeyboard ctor: mKeys[0xe0] = ISExtendedKey(DIK_LCONTROL, DIK_RCONTROL); ComputeModifierState bit 2 (provisional name)
    Control = 0xe0,
    /// ISKeyboard ctor: mKeys[0xe1] = ISExtendedKey(DIK_LSHIFT, DIK_RSHIFT); ComputeModifierState bit 1; UIForm sShiftKey (provisional name)
    Shift = 0xe1,
    /// ISKeyboard ctor: mKeys[0xe2] = ISExtendedKey(DIK_LMENU, DIK_RMENU); ComputeModifierState bit 4 (provisional name)
    Alt = 0xe2,
    /// UIForm::AddHotKey sets a modifier only when < 0x7fff; UIHotKey::CreateHotKeys: 0x7fff = no modifier (provisional name)
    NoKey = 0x7fff,
}

/// ISKeyboard::mModifierState bits (ISKeyboard::ComputeModifierState)
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierState {
    /// ComputeModifierState: DIK_LSHIFT/DIK_RSHIFT/0xe1
    Shift = 1,
    /// ComputeModifierState: DIK_LCONTROL/DIK_RCONTROL/0xe0
    Control = 2,
    /// ComputeModifierState: DIK_LMENU/DIK_RMENU/0xe2
    Alt = 4,
}

/// ISMouse entity index (GetEntity): the names are Rust's
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseEntity {
    /// "X Axis" (DIMOFS_X)
    XAxis = 0,
    /// "Y Axis" (DIMOFS_Y)
    YAxis = 1,
    /// "Z Axis" (DIMOFS_Z, the wheel)
    ZAxis = 2,
    /// "Left button"
    LeftButton = 3,
    /// "Right button"
    RightButton = 4,
    /// "Middle button"
    MiddleButton = 5,
    /// "Other button"
    OtherButton = 6,
}

/// FSFile::SetPosition inOrigin: FSFileSpec::SetPosition maps it to the SetFilePointer move method
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileOrigin {
    /// FSFileSpec::SetPosition -> FILE_BEGIN
    Begin = 0,
    /// FSFileSpec::SetPosition -> FILE_END
    End = 1,
    /// FSFileSpec::SetPosition -> FILE_CURRENT
    Current = 2,
}

/// UMSetFloatingPointPrecision / UMGetFloatingPointPrecision: the float.h _PC_* precision-control value (_controlfp(x, _MCW_PC), UMath.cpp)
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatPrecision {
    /// float.h _PC_64
    Bits64 = 0,
    /// float.h _PC_53
    Bits53 = 0x10000,
    /// float.h _PC_24
    Bits24 = 0x20000,
}

/// UGetOSType (Utilities.cpp 0x100837eb) results from GetVersion. Names are provisional.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsType {
    /// UGetOSType 0x100837eb returns 1 for Win32 platform, version 4.0..4.9 (95) (provisional name)
    Windows95 = 1,
    /// UGetOSType 0x100837eb returns 2 for Win32 platform, 4.10+ (98/ME) (provisional name)
    Windows98 = 2,
    /// UGetOSType 0x100837eb returns 3 for NT platform, major >= 5 (2000/XP) (provisional name)
    WindowsNt5 = 3,
    /// UGetOSType 0x100837eb returns 4 for NT major < 5, or Win32s/major < 4 (provisional name)
    WindowsNt4 = 4,
}

/// SEConductor::TransitionTo inCommand: the transition pattern (DirectMusic embellishment) the conductor plays
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionCommand {
    /// DmEmbellishment_GROOVE (default)
    Groove = 0,
    /// DmEmbellishment_FILL
    Fill = 1,
    /// DmEmbellishment_BREAK
    Break = 2,
    /// DmEmbellishment_INTRO
    Intro = 3,
    /// DmEmbellishment_END
    End = 4,
    /// end only (the engine has no end-and-intro)
    EndAndIntro = 5,
}

/// SEConductor::TransitionTo inFlags: the boundary (DirectMusic's composer flags; the engine transitions on a measure)
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionFlags {
    Measure = 0,
    Modulate = 1,
    Long = 2,
}

/// The Error System's codes (proven: the "theResult == keseOK" assert text; the others are the codes the Thread, Time
/// and File System units return, names provisional). One name per value: the original's aliases (`keseOK`, and
/// `kErrorAlreadyExists`, `kErrorAlreadyOpen`, `kErrorIOFailed`) share a value with another name.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    Ok = 0,
    /// after ESRecordNativeError(GetLastError()) (TSEvent::Set 0x53d09)
    NativeError = 1,
    /// TSThread::Resume: ResumeThread returned 0
    NotSuspended = 2,
    /// TSScheduler::DestroyThread, TSThread::Receive (no message), TMTimer
    NotFound = 3,
    /// FSMemoryFile::Read with no buffer; FSFileSpec I/O on a closed file
    NotOpen = 4,
    /// TMTimer::Set* while running
    Busy = 5,
    /// FSFileSpec::GetNextFile: ERROR_NO_MORE_FILES
    NoMoreFiles = 7,
    /// operator new failed (TSScheduler::Create*)
    OutOfMemory = 8,
    /// TSInitialize: URegisterShutdown failed; FSMemoryFile's unsupported operations (DeleteDirectory, Lock,
    /// GetFirstFile, ...)
    Failed = 9,
    /// FSFileSpec::SetPosition past the end of the file
    BeyondEnd = 0xa,
    /// FSDebugFile::Copy
    NotSupported = 0xd,
    /// FSBasicFile::Delete / FSFileSpec::Open: path longer than MAX_PATH
    BadPath = 0xe,
    /// FSFileSpec::Write/SetLength without write access
    NotWritable = 0xf,
    /// FSFileSpec::Read without read access
    NotReadable = 0x10,
    /// TSEvent::Wait: WAIT_TIMEOUT
    Timeout = 0x11,
    /// FSMemoryFile::Read past the end
    EndOfFile = 0x12,
}

/// FSFileSpec::Open's access (the original's assert text also spells them `kfsaRead`, `kfsaWrite`).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccess {
    Read = 1,
    Write = 2,
    /// FSFileSpec::Open maps modes other than 1/2/4 to GENERIC_READ|GENERIC_WRITE; Read/Write test the 1/2 bits
    ReadWrite = 3,
    /// FSFileSpec::Open: 4 -> GENERIC_WRITE, then SetFilePointer(FILE_END)
    Append = 4,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_values_are_the_originals() {
        for (value, original) in [
            (KeyCode::A as u32, 0x1e),
            (KeyCode::NoKey as u32, 0x7fff),
            (ModifierState::Alt as u32, 4),
            (MouseEntity::OtherButton as u32, 6),
            (FileOrigin::Current as u32, 2),
            (FloatPrecision::Bits24 as u32, 0x20000),
            (OsType::WindowsNt4 as u32, 4),
            (TransitionCommand::EndAndIntro as u32, 5),
            (TransitionFlags::Long as u32, 2),
            (ErrorCode::EndOfFile as u32, 0x12),
            (ErrorCode::BadPath as u32, 0xe),
            (FileAccess::Append as u32, 4),
        ] {
            assert_eq!(value, original);
        }
        assert_eq!(std::mem::size_of::<KeyCode>(), 4);
    }
}
