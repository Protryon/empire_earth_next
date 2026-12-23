//! Main form persistence.

// called by the world's chunk, which has no main form in a test binary
#![cfg_attr(test, allow(dead_code))]

use ee_base::fs::{FsFile, FsWrite, GameFile, ResultCode as _};

/// `EEUIFMainGame::Load(major, minor, file)`: the information and civilization builder blinking flags, from saved
/// games of version 1.210 on (`major > 1 || (major == 0 && minor >= 0xd2)`, the original's test), each read only
/// after the last succeeded.
pub(crate) fn main_load(info: &mut bool, button: &mut bool, major: u32, minor: u32, file: &mut GameFile) -> i32 {
    let mut result = 0;
    if major > 1 || (major == 0 && minor >= 0xd2) {
        result = file.read_bool().store_in(info);
        if result == 0 {
            result = file.read_bool().store_in(button);
        }
    }
    result
}

/// `EEUIFMainGame::Save(file)`: the two flags, the second only after the first was written.
pub(crate) fn main_save(info: bool, button: bool, file: &mut dyn FsWrite) -> i32 {
    file.write_bool(info).and_then(|()| file.write_bool(button)).code()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamecpp::persistent::{FullFile, MemFile};
    use ee_base::fs::Error;

    #[test]
    fn the_main_form_flags_load_and_save() {
        let mut file = MemFile::new(4, 1);
        assert_eq!(main_save(true, false, file.file()), 0);
        assert_eq!(file.contents(), [1, 0]);
        let mut load = |at: i64, major, minor| {
            file.with_state(|s| s.set_position(at, 0)).unwrap();
            let (mut info, mut button) = (false, true);
            let result = main_load(&mut info, &mut button, major, minor, file.file());
            (result, info, button, file.with_state(|s| s.position()))
        };
        assert_eq!(load(0, 0, 0xd1), (0, false, true, 0), "an older save has no flags");
        assert_eq!(load(0, 0, 0xd2), (0, true, false, 2));
        assert_eq!(load(0, 2, 0), (0, true, false, 2));
        assert_eq!(load(1, 2, 0), (Error::EndOfFile.code(), false, true, 2), "the second flag is missing");
        // A file with room for one flag: the second one's error.
        let mut full = FullFile { room: 1, written: Vec::new() };
        assert_eq!(main_save(true, false, &mut full), Error::Failed.code());
        assert_eq!(full.written, [1]);
    }
}
