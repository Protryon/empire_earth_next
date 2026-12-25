//! Win32 bitmap splash, pumped on the thread that owns the window.
static PAINTED: AtomicBool = AtomicBool::new(false);
pub fn reset() {
    PAINTED.store(false, Ordering::SeqCst)
}
pub fn painted() -> bool {
    PAINTED.load(Ordering::SeqCst)
}
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicPtr, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, DeleteObject, GetDC, GetObjectA, GetStockObject, LoadBitmapA, ReleaseDC, SelectObject,
    BITMAP, HBRUSH, NULL_BRUSH, SRCCOPY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExA, DefWindowProcA, DispatchMessageA, GetDesktopWindow, GetWindowRect, LoadCursorA, PeekMessageA,
    PostQuitMessage, RegisterClassExA, ShowCursor, TranslateMessage, CS_HREDRAW, CS_VREDRAW, MSG, PM_REMOVE,
    WM_ERASEBKGND, WM_PAINT, WM_SETCURSOR, WNDCLASSEXA, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

const CLASS_NAME: &std::ffi::CStr = c"Loading Game Window";

// the window procedure's view of the thread's bitmap and memory DC (one splash at a time)
static BITMAP_HANDLE: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
static MEMORY_DC: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
static SIZE: AtomicIsize = AtomicIsize::new(0);

/// Hides the cursor, skips background erases and paints the splash bitmap (flagging it painted).
///
/// # Safety
/// Only Windows calls it, for a window of [`CLASS_NAME`]; it follows no pointer (a bad handle makes a call fail).
unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_SETCURSOR => {
            ShowCursor(0);
            0
        }
        WM_ERASEBKGND => 0,
        WM_PAINT => {
            let dc = GetDC(window);
            let memory = MEMORY_DC.load(Ordering::SeqCst);
            let old = SelectObject(memory, BITMAP_HANDLE.load(Ordering::SeqCst));
            let size = SIZE.load(Ordering::SeqCst);
            BitBlt(dc, 0, 0, (size & 0xffff_ffff) as i32, (size >> 32) as i32, memory, 0, 0, SRCCOPY);
            ReleaseDC(window, dc);
            SelectObject(memory, old);
            PAINTED.store(true, Ordering::SeqCst);
            0
        }
        _ => DefWindowProcA(window, message, wparam, lparam),
    }
}

/// Loads the bitmap, shows it in a centred popup window and pumps messages until told to quit, then frees it.
pub fn thread_main(quit: &AtomicBool, origin: impl FnOnce([i32; 2], [i32; 2]) -> (i32, i32), configure_thread: fn()) {
    let instance = super::executable_module() as *mut core::ffi::c_void;
    // SAFETY: the bitmap, the window and both DCs are made, used and freed on this thread; resource ids stand for
    // names as `MAKEINTRESOURCE` does; the zeroed structures are plain data, passed with their own sizes. The window
    // procedure runs only inside this thread's `PeekMessageA`/`DispatchMessageA`, after the statics it reads are set
    // and before the bitmap and the memory DC go
    unsafe {
        let bitmap = LoadBitmapA(instance, 0x70 as *const u8);
        if bitmap.is_null() {
            return;
        }
        let mut info: BITMAP = std::mem::zeroed();
        GetObjectA(bitmap, std::mem::size_of::<BITMAP>() as i32, &mut info as *mut BITMAP as *mut _);
        BITMAP_HANDLE.store(bitmap, Ordering::SeqCst);
        SIZE.store((info.bmWidth as u32 as isize) | ((info.bmHeight as isize) << 32), Ordering::SeqCst);
        let class = WNDCLASSEXA {
            cbSize: std::mem::size_of::<WNDCLASSEXA>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorA(instance, 0x68 as *const u8),
            hbrBackground: GetStockObject(NULL_BRUSH) as HBRUSH,
            lpszMenuName: std::ptr::null(),
            lpszClassName: CLASS_NAME.as_ptr().cast::<u8>(),
            hIconSm: std::ptr::null_mut(),
        };
        RegisterClassExA(&class);
        let mut desktop: RECT = std::mem::zeroed();
        GetWindowRect(GetDesktopWindow(), &mut desktop);
        let (x, y) =
            origin([desktop.right - desktop.left, desktop.bottom - desktop.top], [info.bmWidth, info.bmHeight]);
        // the title: the original's never-written 4-byte buffer
        let window = CreateWindowExA(
            WS_EX_TOOLWINDOW,
            CLASS_NAME.as_ptr().cast::<u8>(),
            c"".as_ptr().cast::<u8>(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            info.bmWidth,
            info.bmHeight,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if !window.is_null() {
            let dc = GetDC(window);
            let memory = CreateCompatibleDC(dc);
            MEMORY_DC.store(memory, Ordering::SeqCst);
            ReleaseDC(window, dc);
            loop {
                let mut message: MSG = std::mem::zeroed();
                let mut kind = 0;
                if PeekMessageA(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    kind = message.message;
                    TranslateMessage(&message);
                    DispatchMessageA(&message);
                }
                configure_thread();
                if quit.load(Ordering::SeqCst) {
                    PostQuitMessage(0);
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
                if kind == 0x12 {
                    break; // WM_QUIT
                }
            }
            windows_sys::Win32::Graphics::Gdi::DeleteDC(memory);
        }
        DeleteObject(bitmap);
    }
}
