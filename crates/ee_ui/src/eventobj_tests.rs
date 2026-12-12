//! UIEvent's golden (`golden_eventobj.txt`): the first sequences the round-21 driver (`build/ui21`) printed over
//! UIEvent.cpp/.h at the round's base (a world of the virtuals' results, events files with failed counts and reads,
//! the owners by id), replayed op for op against the Rust record and loader. Calls 1, 2 are `EeUiEventCall`'s; the
//! driver's own: 3 `CreateControlEvents`, 4 `CreateFormEvents(manager a)`, 9 the count.

use super::*;
use crate::obj::replay::{host_current, Replay};

const GOLDEN: &str = include_str!("golden_eventobj.txt");

unsafe fn dispatch(target: *const c_void, call: u32, a: isize, _b: isize, _f: *mut f32) -> isize {
    let rec = target as *mut EeUiEventFields;
    let file = 0x1f11e as *mut c_void;
    // SAFETY: the test's live record; the host answers from the replay (the file is never read)
    unsafe {
        (match call {
            1 => ee_ui_event_call(rec, Some(host_current), EeUiEventCall::Initialize),
            2 => ee_ui_event_call(rec, Some(host_current), EeUiEventCall::Uninitialize),
            3 => ee_ui_event_create(file, Some(host_current), 0, core::ptr::null_mut()),
            4 => ee_ui_event_create(file, Some(host_current), 1, a as *mut c_void),
            _ => return (*rec).mInitializeCount as isize,
        }) as isize
    }
}

fn replay(golden: &str) -> usize {
    let r = Replay::new(golden, dispatch);
    let rec = Box::into_raw(Box::new(EeUiEventFields {
        mInitializeCount: 0,
        kind: 0,
        code: 0,
        handler: Arc::new(Probe::default()),
    }));
    r.target.set(rec as *const c_void);
    r.run(|_, _| false);
    // SAFETY: made above
    drop(unsafe { Box::from_raw(rec) });
    r.checked.get()
}

#[test]
fn golden_replays() {
    assert!(replay(GOLDEN) > 500);
}

#[test]
#[should_panic(expected = "golden line")]
fn an_owner_found_for_every_record_fails() {
    // every owner lookup answered with an owner: the records the original skipped are added
    let mut out = Vec::new();
    let mut after_owner = false;
    for l in GOLDEN.lines() {
        if after_owner && l.starts_with("= 0 ") {
            out.push(l.replacen("= 0 ", "= 1536 ", 1));
        } else {
            out.push(l.to_string());
        }
        after_owner = l.starts_with("op 632 ");
    }
    replay(&out.join("\n"));
}

#[derive(Default, Debug)]
struct Probe(Arc<std::sync::atomic::AtomicBool>);

impl Drop for Probe {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Event for Probe {
    unsafe fn process(&self, form: *mut c_void, _: *mut c_void) -> i32 {
        // SAFETY: this test passes the event's sole reference in the form argument.
        unsafe { ee_base::util::refcount::release(form) };
        assert!(!self.0.load(std::sync::atomic::Ordering::SeqCst));
        73
    }
}

#[test]
fn callback_survives_release_of_the_last_control_reference() {
    let probe = Probe::default();
    let dropped = Arc::clone(&probe.0);
    let event = event_new(3, 42, probe);
    let fields = fields_of(event);
    // SAFETY: the reference stays live until process releases it.
    unsafe {
        assert_eq!(((*fields).kind, (*fields).code), (3, 42));
        assert!((*fields).handler::<Probe>().is_some());
        assert_eq!(ee_ui_event_process(fields, event, core::ptr::null_mut()), 73);
    }
    assert!(dropped.load(std::sync::atomic::Ordering::SeqCst));
}
