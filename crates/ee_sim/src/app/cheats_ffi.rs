//! `EECheatCodes`' C ABI (include/rust/ee_app.h): teardown for the table handle owned by `ee_game`.

use crate::app::cheats::EeAppCheats;

/// # Safety
/// `p` came from `Box::into_raw` (or is null) and is not used again.
#[no_mangle]
pub unsafe extern "C" fn ee_app_cheats_free(p: *mut EeAppCheats) {
    if !p.is_null() {
        // SAFETY: the function's contract
        drop(unsafe { Box::from_raw(p) });
    }
}
