use std::ffi::CStr;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows_sys::Win32::{
    Foundation::GetLastError,
    System::{
        Com::{CoInitialize, CoUninitialize},
        LibraryLoader::GetModuleHandleW,
        Threading::{CreateMutexA, Sleep},
    },
};

/// A successful COM initialization must be balanced on the same thread.
pub struct Apartment {
    status: i32,
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl Apartment {
    pub fn initialize() -> Self {
        // SAFETY: COM reserves the null allocator. The guard is thread-bound.
        let status = unsafe { CoInitialize(std::ptr::null()) };
        Self { status, _thread: std::marker::PhantomData }
    }
    /// Whether COM is ready on this thread, by this call or an earlier one.
    pub fn is_initialized(&self) -> bool {
        self.status >= 0
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.status >= 0 {
            // SAFETY: only successful initializations create this obligation.
            unsafe { CoUninitialize() }
        }
    }
}

static INSTANCE: std::sync::Mutex<Option<OwnedHandle>> = std::sync::Mutex::new(None);

#[inline(always)]
pub fn claim_instance(name: &CStr) -> bool {
    // SAFETY: the name lives through the call. Take ownership of the returned
    // handle once, and sample the error before any further OS calls.
    unsafe {
        let handle = CreateMutexA(std::ptr::null(), 0, name.as_ptr().cast());
        if handle.is_null() {
            return false;
        }
        let created = GetLastError() == 0;
        let handle = OwnedHandle::from_raw_handle(handle);
        if created {
            *INSTANCE.lock().unwrap() = Some(handle);
        }
        created
    }
}

pub fn release_instance() {
    INSTANCE.lock().unwrap().take();
}

pub fn executable_module() -> usize {
    // SAFETY: null selects the process executable, which remains loaded.
    unsafe { GetModuleHandleW(std::ptr::null()) as usize }
}

#[cfg(feature = "test_profile")]
pub fn load_test_presentation() {
    let Ok(exe) = std::env::current_exe() else { return };
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = exe.with_file_name("TestPresentation.dll").as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a NUL-ended path that lives through the call. The library's start code is trusted: the test harness
    // stages its bridge beside the executable, and only the test profile loads it.
    unsafe {
        windows_sys::Win32::System::LibraryLoader::LoadLibraryW(path.as_ptr());
    }
}

/// The Windows timing harness identifies this call by its return address.
#[inline(always)]
pub fn frame_sleep() {
    // SAFETY: Sleep accepts any millisecond count.
    unsafe { Sleep(1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claimed_name_is_refused_until_it_is_released() {
        let name = std::ffi::CString::new(format!("ee_game_platform_test_{}", std::process::id())).unwrap();
        assert!(claim_instance(&name));
        assert!(!claim_instance(&name));
        release_instance();
        assert!(claim_instance(&name));
        release_instance();
    }
}
