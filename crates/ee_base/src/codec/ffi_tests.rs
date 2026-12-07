use super::*;

unsafe extern "C" fn collect(context: *mut c_void, data: *const u8, length: usize) {
    let out = &mut *context.cast::<Vec<u8>>();
    if length != 0 {
        out.extend_from_slice(slice::from_raw_parts(data, length));
    }
}

#[test]
fn encryption_entry_points_round_trip() {
    let out = encryption::encrypt_ustring(b"hello", 256);
    let mut text: Vec<u8> = Vec::new();
    assert!(unsafe { ee_ue_decrypt_ustring(out.as_ptr(), out.len(), collect, std::ptr::from_mut(&mut text).cast()) });
    assert_eq!(text, b"hello");
}
