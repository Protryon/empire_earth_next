//! Chat lines shared by the posting thread, the HUD and the saved-game log.
#![cfg_attr(test, allow(dead_code))]

use ee_sim::world::ui_posts::ChatMessage;
use std::sync::Mutex;

use crate::screens::chat_log::{ChatLog, ChatLogEntry};
#[cfg(not(test))]
use crate::screens::game_cpp::{
    Cpp, EeScreensShimOut as Out, EeScreensShimText as Text, EeScreensShimULongOut as ULongOut, Ffi,
};

static CHAT_LOG: Mutex<ChatLog> = Mutex::new(ChatLog::new());

/// `EEUIECLEFormManager::Clear`.
pub fn ee_screens_chat_log_clear() {
    CHAT_LOG.lock().unwrap().entries.clear();
}

/// `EEUIECLEFormManager::GetEntryCount`.
pub fn ee_screens_chat_log_count() -> u32 {
    CHAT_LOG.lock().unwrap().entries.len() as u32
}

/// Entry `index`'s sender (`which` 0) or text (1); empty past the last.
pub(crate) fn text(index: u32, which: u32) -> Vec<u8> {
    let log = CHAT_LOG.lock().unwrap();
    let Some(e) = log.entries.get(index as usize) else { return Vec::new() };
    if which == 0 {
        e.name.clone()
    } else {
        e.text.clone()
    }
}

#[cfg(not(test))]
struct HostFile(usize);

// the saved game's file through the screens' shims (EEScreens.cpp: the string and colour are its statics)
#[cfg(not(test))]
impl crate::screens::chat_log::ChatLogFile for HostFile {
    fn read_u32(&mut self) -> (i32, u32) {
        let mut value: u32 = 0;
        let result = Ffi.cl_read_ulong(self.0, ULongOut::of(&mut value));
        (result, value)
    }
    fn read_string(&mut self) -> (i32, Vec<u8>) {
        let result = Ffi.cl_read_string(self.0);
        let mut text = Vec::new();
        Ffi.cl_string(Out::of(&mut text));
        (result, text)
    }
    fn read_colour(&mut self) -> (i32, [f32; 3]) {
        let result = Ffi.cl_read_colour(self.0);
        (result, [Ffi.cl_red(), Ffi.cl_green(), Ffi.cl_blue()])
    }
    fn write_u32(&mut self, value: u32) -> i32 {
        Ffi.cl_write_ulong(self.0, value)
    }
    fn write_string(&mut self, text: &[u8]) -> i32 {
        Ffi.cl_write_string(self.0, Text::of(text))
    }
    fn write_colour(&mut self, colour: [f32; 3]) -> i32 {
        Ffi.cl_set_red(colour[0]);
        Ffi.cl_set_green(colour[1]);
        Ffi.cl_set_blue(colour[2]);
        Ffi.cl_write_colour(self.0)
    }
}

#[cfg(not(test))]
pub(crate) fn chat_log_io(file: crate::gamecpp::persistent::Pf, save: bool) -> i32 {
    let mut file = HostFile(file.0);
    if save {
        super::chat_log::save(&CHAT_LOG, &mut file)
    } else {
        super::chat_log::load(&CHAT_LOG, &mut file)
    }
}

pub(crate) fn post(colour: [f32; 3], name: &[u8], text: &[u8], time: u32, kind: u32) {
    crate::sim_world::shared().ui.post_chat(ChatMessage { colour, name, text, time, kind });
}

pub(crate) fn ee_screens_chat_entry_blank() -> usize {
    crate::sim_world::shared().ui.pending_chat().insert(ChatLogEntry { colour: [1.0; 3], ..Default::default() })
}

pub(crate) fn ee_screens_chat_entry_set_text(id: usize, text: Vec<u8>) {
    if let Some(line) = crate::sim_world::shared().ui.pending_chat().get_mut(id) {
        line.text = text;
    }
}

pub(crate) fn ee_screens_chat_entry_set_kind(id: usize, kind: u32) {
    if let Some(line) = crate::sim_world::shared().ui.pending_chat().get_mut(id) {
        line.kind = kind;
    }
}

pub(crate) fn ee_screens_chat_entry_kind(id: usize) -> i64 {
    crate::sim_world::shared().ui.pending_chat().get(id).map_or(0, |line| i64::from(line.kind))
}

pub(crate) fn entry(id: usize) -> Option<ChatLogEntry> {
    crate::sim_world::shared().ui.pending_chat().get(id).cloned()
}

pub(crate) fn ee_screens_chat_entry_log(id: usize) {
    if let Some(line) = entry(id) {
        CHAT_LOG.lock().unwrap().add(line);
    }
}

pub(crate) fn ee_screens_chat_entry_free(id: usize) {
    crate::sim_world::shared().ui.pending_chat().remove(id);
}

pub(crate) use ee_screens_chat_entry_free as ee_screens_chat_entry_delete;
pub(crate) use ee_screens_chat_entry_log as ee_screens_chat_entry_add;

#[cfg(test)]
mod entry_tests {
    use super::*;

    #[test]
    fn a_posted_entry_logs_its_fields_and_frees() {
        let shared = crate::sim_world::shared();
        let id = std::thread::spawn(move || {
            shared.ui.pending_chat().insert(
                ChatMessage { colour: [0.5, 0.25, 1.0], name: b"Ann\0ignored", text: b"hello", time: 7, kind: 3 }
                    .into(),
            )
        })
        .join()
        .unwrap();
        assert_eq!(ee_screens_chat_entry_kind(id), 3);
        ee_screens_chat_entry_set_kind(id, 1);
        ee_screens_chat_entry_set_text(id, b"bye".to_vec());
        ee_screens_chat_entry_add(id);
        ee_screens_chat_entry_delete(id);
        assert!(entry(id).is_none());
        let mut log = CHAT_LOG.lock().unwrap();
        let last = log.entries.pop_back().unwrap();
        assert_eq!(last.colour, [0.5, 0.25, 1.0]);
        assert_eq!(
            (last.name.as_slice(), last.text.as_slice(), last.kind, last.time),
            (&b"Ann"[..], &b"bye"[..], 1, 7)
        );
    }

    #[test]
    fn a_chat_message_arriving_after_the_hud_closed_releases_its_entry() {
        use crate::screens::ui_thread::{handle_message, UiHost, EE_SCREENS_UI_OP_HAS_MANAGER};
        struct NoHud;
        impl UiHost for NoHud {
            fn op(&mut self, op: u32, _: i64, _: i64, _: i64) -> i64 {
                assert_eq!(op, EE_SCREENS_UI_OP_HAS_MANAGER);
                0
            }
            fn discard_chat(&mut self, id: usize) {
                ee_screens_chat_entry_free(id);
            }
        }
        let id = ee_screens_chat_entry_blank();
        handle_message(&mut NoHud, 0x418, id as i64, 0);
        assert!(entry(id).is_none());
    }

    #[test]
    fn a_blank_entry_is_white_and_empty() {
        let id = ee_screens_chat_entry_blank();
        assert_eq!(entry(id), Some(ChatLogEntry { colour: [1.0; 3], ..Default::default() }));
        ee_screens_chat_entry_free(id);
    }
}
