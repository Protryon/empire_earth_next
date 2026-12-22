use std::ffi::{CStr, CString};
/// Called only by the UI's startup locale operation. A failed category change
/// leaves that category untouched and must not prevent the later overrides.
pub fn set_startup_locale(language: &[u8]) {
    static STARTUP: std::sync::Once = std::sync::Once::new();
    STARTUP.call_once(|| {
        apply_locale(language, |category, name| {
            // SAFETY: startup supplies a platform category and a live C string.
            // Locale changes must not race other locale operations. Discard the
            // result immediately because the next setlocale may invalidate it.
            unsafe {
                libc::setlocale(category, name.as_ptr());
            }
        })
    });
}

fn apply_locale(language: &[u8], mut set: impl FnMut(libc::c_int, &CStr)) {
    // Preserve the original narrow bytes up to the first NUL. An empty name
    // asks the runtime to use the environment, unlike a null query pointer.
    let prefix = language.split(|&b| b == 0).next().unwrap_or_default();
    let name = CString::new(prefix).expect("locale prefix contains no NUL");
    set(libc::LC_ALL, &name);
    set(libc::LC_NUMERIC, c"English");
    set(libc::LC_CTYPE, c"C");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_preserves_narrow_names_and_applies_overrides_last() {
        for (input, expected) in
            [(b"French\0unused".as_slice(), b"French".as_slice()), (b"\xff", b"\xff"), (b"", b""), (b"\0French", b"")]
        {
            let mut calls = Vec::new();
            apply_locale(input, |category, name| calls.push((category, name.to_bytes().to_vec())));
            assert_eq!(
                calls,
                [
                    (libc::LC_ALL, expected.to_vec()),
                    (libc::LC_NUMERIC, b"English".to_vec()),
                    (libc::LC_CTYPE, b"C".to_vec()),
                ]
            );
        }
    }
}
