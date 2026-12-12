use super::*;
use std::sync::Arc;
use std::sync::Mutex;

struct Log(Arc<Mutex<Vec<&'static str>>>);
impl SoundHook for Log {
    fn play(&self) {
        self.0.lock().unwrap().push("play");
    }
    fn stop(&self) {
        self.0.lock().unwrap().push("stop");
    }
}
impl Drop for Log {
    fn drop(&mut self) {
        self.0.lock().unwrap().push("drop");
    }
}

#[test]
fn a_refcount_sound_calls_its_sound_and_frees_its_hook() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let s = new_sound(1, b"a.wav", Some(Box::new(Log(log.clone()))));
    unsafe {
        assert!(is_sound(s as *const c_void));
        ee_won_sound_call(s, SoundCall::Play, 0);
        ee_won_sound_call(s, SoundCall::SetMuted, 1);
        assert_eq!(ee_won_sound_call(s, SoundCall::Flags, 0), 5);
        assert_eq!((*s).path(), b"a.wav");
        free_sound(s as *mut c_void);
    }
    assert_eq!(*log.lock().unwrap(), ["play", "stop", "drop"]);
    assert_eq!(unsafe { ee_won_sound_call(std::ptr::null(), SoundCall::GetMuted, 0) }, 0);
}
