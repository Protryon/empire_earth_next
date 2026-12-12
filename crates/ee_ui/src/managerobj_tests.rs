//! The manager object's tests: its golden (the round's base UIManager over random call sequences, `build/ui17`), the
//! first 25 sequences replayed, and changed answers that must fail.

use super::*;
use crate::obj::replay::{fnv, Replay};

const GOLDEN: &str = include_str!("golden_managerobj.txt");

/// The driver's music file names (`StartMusic`'s), NUL-terminated.
const MUSIC: [&[u8]; 5] =
    [b"music/menu.mp3\0", b"MUSIC/Menu.MP3\0", b"sounds\\eeintro.mp3\0", b"none\0", b"musique/th\xc3\xa9me.mp3\0"];

/// The driver's translated keys (`UpdateTranslatedKey`'s one character), NUL-terminated.
const KEYS: [&[u8]; 4] = [b"a\0", b"Z\0", b"\xc3\0", b"1\0"];

/// The original golden registers callback handles and calls the first factory that returns an
/// event. Only the replay needs these handles. The game now uses typed event hooks.
struct RecordedManager {
    manager: EeUiManager,
    string_table: isize,
    // Font handles exist only in the recorded sequences. Game fonts are owned by graphics startup.
    fonts: std::cell::RefCell<Vec<isize>>,
    callbacks: [std::cell::RefCell<Vec<isize>>; 2],
}

fn recorded_call(id: u32) -> EeUiManagerCall {
    use EeUiManagerCall::*;
    const CALLS: &[EeUiManagerCall] = &[
        AddDirtyRectangle,
        AddEventToTrigger,
        AppendForm,
        AddImeResult,
        ChangeCandidateWindow,
        ChangeComposition,
        CloseCandidateWindow,
        CloseComposition,
        CopyData,
        ScaledBitmap,
        CreateCandidateWindow,
        DrawPolygons,
        DrawText,
        Bitmap,
        CandidateWindow,
        CurrentForm,
        DrawCandidateWindow,
        FormById,
        FormCount,
        StackedForm,
        NumberOfSurfaces,
        Rasterizer,
        Screen,
        SoundManager,
        TextureBitDepth,
        VisibleFormCount,
        IsFormOnStack,
        IsFormVisible,
        LockForCopy,
        OpenCandidateWindow,
        OpenComposition,
        Pop,
        PopTo,
        ProcessAllEventsForForm,
        Push,
        RedrawAll,
        RelayoutAllForms,
        SwapForm,
        SetMusicVolume,
        StartMusic,
        StopMusic,
        UpdateUi,
        UpdateTranslatedKey,
        UpdateKeyboard,
        UpdateMouse,
        RemoveAndStopSoundInstance,
        RemoveSoundInstance,
        SetSoundInstance,
        ResetClippedForms,
        ChangeRasterizer,
        ForceUiUpdate,
        UiLock,
    ];
    CALLS.iter().copied().find(|call| *call as u32 == id).unwrap_or_else(|| panic!("unknown manager call {id}"))
}

unsafe fn dispatch(target: *const c_void, call: u32, a: isize, b: isize, f: *mut f32) -> isize {
    // SAFETY: run keeps the boxed replay target alive for the whole sequence.
    let target = unsafe { &*target.cast::<RecordedManager>() };
    match call {
        28 => return target.string_table,
        60 => {
            target.manager.init();
            return 0;
        }
        20 => return at(&target.fonts.borrow(), a as usize),
        44 => {
            if let Some(font) = target.fonts.borrow_mut().get_mut(a as usize) {
                *font = b;
            }
            return 0;
        }
        47 => {
            target.fonts.borrow_mut().resize(a as usize, 0);
            return 0;
        }
        41 | 42 => {
            target.callbacks[usize::from(call == 41)].borrow_mut().push(a);
            return 0;
        }
        11 | 12 => {
            let control = usize::from(call == 11);
            let (id, form) = if control == 1 { (b, a) } else { (a, 0) };
            for &factory in target.callbacks[control].borrow().iter() {
                let event = target.manager.op(Op::MgrCallback, factory, control as isize, id, form);
                if event != 0 {
                    return event;
                }
            }
            return 0;
        }
        _ => {}
    }
    let call = recorded_call(call);
    // the string arguments travel as their hash (StartMusic) or their byte (UpdateTranslatedKey)
    let a = match call {
        EeUiManagerCall::StartMusic => {
            // SAFETY: the names are NUL-terminated
            MUSIC.iter().find(|m| unsafe { fnv(m.as_ptr() as isize) } == a).expect("a driver music name").as_ptr()
                as isize
        }
        EeUiManagerCall::UpdateTranslatedKey => {
            KEYS.iter().find(|k| k[0] as isize == a).expect("a driver key").as_ptr() as isize
        }
        _ => a,
    };
    // AddEventToTrigger's entity and ChangeCandidateWindow's count travel in f[0] (the driver's calls have two
    // integers)
    // SAFETY: four live floats
    let c = match call {
        EeUiManagerCall::AddEventToTrigger | EeUiManagerCall::ChangeCandidateWindow => (unsafe { *f }) as isize,
        _ => 0,
    };
    // SAFETY: the target is the live manager the test made; `f` is four live floats
    unsafe { target.manager.call(call, a, b, c, f) }
}

/// Replays a golden -> the lines checked.
fn run(golden: &str) -> usize {
    let replay = Replay::new(golden, dispatch);
    let mut manager: Option<Box<RecordedManager>> = None;
    replay.run(|r, w| match w[0] {
        "new" => {
            let n = |i: usize| w[i].parse::<i64>().expect("an integer");
            let (obj, f) = r.host();
            let c = Config {
                rasterizer: n(1) as isize,
                sound: n(2) as isize,
                surfaces: n(3) as u32,
                depth: n(4) as u32,
                screen: n(6) as u32,
            };
            let b = Box::new(RecordedManager {
                manager: EeUiManager::new(Host::new(obj, f), c),
                string_table: n(5) as isize,
                fonts: Default::default(),
                callbacks: Default::default(),
            });
            r.target.set(&*b as *const RecordedManager as *const c_void);
            manager = Some(b);
            true
        }
        "free" => {
            manager.take().expect("a manager").manager.release();
            true
        }
        _ => false,
    });
    replay.checked.get()
}

#[test]
fn replays_the_managers_golden() {
    let checked = run(GOLDEN);
    assert!(checked > 3_000, "{checked} lines checked");
}

#[test]
#[should_panic]
fn a_changed_texture_size_fails() {
    // the UI texture answers another width: every bitmap's coordinates differ
    let i = GOLDEN.find("\nset 410 36864 0 ").expect("the texture's size");
    let changed = format!("{}\nset 410 36864 0 42800000 {}", &GOLDEN[..i], &GOLDEN[i + 26..]);
    run(&changed);
}

#[test]
#[should_panic]
fn a_changed_lock_fails() {
    // the UI lock is made as another handle: every Enter and Leave of it names that handle
    let i = GOLDEN.find("\n= 45057 ").expect("the UI lock made");
    let changed = format!("{}\n= 45059 {}", &GOLDEN[..i], &GOLDEN[i + 9..]);
    run(&changed);
}

#[test]
fn a_manager_without_a_host_answers_its_getters() {
    let c = Config { rasterizer: 5, sound: 0, surfaces: 2, depth: 16, screen: 1 };
    let m = EeUiManager::new(Host::new(core::ptr::null_mut(), None), c);
    // SAFETY: no float buffer and no pointer argument
    unsafe {
        let call = |c: EeUiManagerCall, a: isize, b: isize| m.call(c, a, b, 0, core::ptr::null_mut());
        assert_eq!(call(EeUiManagerCall::Rasterizer, 0, 0), 5);
        assert_eq!(call(EeUiManagerCall::NumberOfSurfaces, 0, 0), 2);
        assert_eq!(call(EeUiManagerCall::CurrentForm, 0, 0), 0);
        assert_eq!(call(EeUiManagerCall::Push, 0x40, 0), 0);
        assert_eq!(call(EeUiManagerCall::CurrentForm, 0, 0), 0x40);
        assert_eq!(call(EeUiManagerCall::IsFormOnStack, 0x40, 0), 1);
        assert_eq!(call(EeUiManagerCall::IsFormVisible, 0x40, 0), 1);
        assert_eq!(call(EeUiManagerCall::FormCount, 0, 0), 1);
        let snapshot =
            || m.stack_snapshot().into_iter().map(|(ptr, visible)| (ptr as usize, visible)).collect::<Vec<_>>();
        assert_eq!(snapshot(), [(0x40, true)]);
        call(EeUiManagerCall::Push, 0x50, 0);
        assert_eq!(snapshot(), [(0x40, false), (0x50, true)]);
        call(EeUiManagerCall::Pop, 0, 0);
        assert_eq!(snapshot(), [(0x40, true)]);
        call(EeUiManagerCall::Pop, 0, 0);
        assert_eq!(call(EeUiManagerCall::FormCount, 0, 0), 0);
        assert!(snapshot().is_empty());
        // a pop of an empty stack does nothing
        call(EeUiManagerCall::Pop, 0, 0);
        assert_eq!(call(EeUiManagerCall::VisibleFormCount, 0, 0), 0);
    }
}

#[test]
fn the_bitmap_table_cuts_every_bitmap_once() {
    let mut seen = [false; BITMAPS];
    for (b, _) in CUTS {
        assert!(!seen[b as usize]);
        seen[b as usize] = true;
    }
    let mut released = [false; BITMAPS];
    for b in RELEASES {
        assert!(!released[b as usize]);
        released[b as usize] = true;
    }
    assert!(seen.iter().all(|&s| s) && released.iter().all(|&s| s));
}

/// The top form's mouse pass, counted by a host that asks for it on every update.
unsafe fn mouse_pass_host(
    obj: *mut c_void,
    op: crate::obj::EeUiOp,
    _a: isize,
    b: isize,
    _c: isize,
    _d: isize,
    _f: *mut f32,
) -> isize {
    use crate::obj::EeUiOp as Op;
    match op {
        Op::MgrMouseShouldUpdate => 1,
        Op::MgrFormCall if b == F_UPDATE_MOUSE => {
            // SAFETY: the test's counter
            unsafe { *(obj as *mut u32) += 1 };
            0
        }
        _ => 0,
    }
}

#[test]
fn a_covered_top_form_loses_the_mouse_pass() {
    let mut passes: u32 = 0;
    let c = Config { rasterizer: 0, sound: 0, surfaces: 1, depth: 16, screen: 0 };
    let m = EeUiManager::new(Host::new(&mut passes as *mut u32 as *mut c_void, Some(mouse_pass_host)), c);
    let mut f = [10.0f32, 20.0, 0.0, 0.0];
    // SAFETY: four live floats; no pointer argument
    let update = |f: &mut [f32; 4]| unsafe { m.call(EeUiManagerCall::UpdateMouse, 0, 0, 0, f.as_mut_ptr()) };
    // SAFETY: no float buffer and no pointer argument
    unsafe { m.call(EeUiManagerCall::Push, 0x40, 0, 0, core::ptr::null_mut()) };
    update(&mut f);
    m.set_top_covered(true);
    update(&mut f);
    update(&mut f);
    m.set_top_covered(false);
    update(&mut f);
    m.release();
    assert_eq!(passes, 2);
}

#[test]
fn redraw_dirties_all_visible_forms_before_copying_any() {
    thread_local! {
        static CALLS: std::cell::RefCell<Vec<(isize, isize)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn record(_: *mut c_void, op: Op, form: isize, action: isize, _: isize, _: isize, _: *mut f32) -> isize {
        if matches!(op, Op::MgrFormCall | Op::MgrFormRectCall) {
            CALLS.with_borrow_mut(|calls| calls.push((form, action)));
        }
        0
    }
    let c = Config { rasterizer: 0, sound: 0, surfaces: 1, depth: 16, screen: 0 };
    let m = EeUiManager::new(Host::new(core::ptr::null_mut(), Some(record)), c);
    m.copy_frame(|| panic!("a frame without forms must not access the rasterizer"));
    m.with(|s| {
        s.stack.extend([1, 2, 3]);
        s.visible.extend([2, 3]);
    });
    m.copy_frame(|| true);
    m.copy_frame(|| false);
    CALLS.with_borrow(|calls| {
        assert_eq!(
            calls.as_slice(),
            [
                (2, R_ADD_DIRTY),
                (2, F_ALL_DIRTY),
                (3, R_ADD_DIRTY),
                (3, F_ALL_DIRTY),
                (2, F_COPY),
                (3, F_COPY),
                (2, F_COPY),
                (3, F_COPY),
            ]
        )
    });
}

#[test]
fn shortcuts_only_consume_uncaptured_keyboard_input() {
    thread_local! {
        static CAPTURED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static PASSES: std::cell::RefCell<Vec<isize>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn record(_: *mut c_void, op: Op, _: isize, action: isize, _: isize, _: isize, _: *mut f32) -> isize {
        match op {
            Op::MgrFormKeyboard => CAPTURED.get() as isize,
            Op::MgrKeyboardShouldUpdate | Op::MgrMouseShouldUpdate => 1,
            Op::MgrFormCall if matches!(action, F_UPDATE_KEYBOARD | F_UPDATE_MOUSE) => {
                PASSES.with_borrow_mut(|calls| calls.push(action));
                0
            }
            Op::MgrVirtUpdateKeyboard | Op::MgrVirtUpdateMouse => panic!("unexpected virtual input dispatch"),
            _ => 0,
        }
    }
    let c = Config { rasterizer: 0, sound: 0, surfaces: 1, depth: 16, screen: 0 };
    let m = EeUiManager::new(Host::new(core::ptr::null_mut(), Some(record)), c);
    m.update_input(0.0, 0.0, || panic!("no active form"));
    m.with(|s| {
        s.stack.push(1);
        s.force_update = true;
    });
    m.update_input(3.0, 4.0, || true);
    assert!(!m.with(|s| s.force_update));
    CAPTURED.set(true);
    m.update_input(3.0, 4.0, || panic!("text entry owns the keyboard"));
    CAPTURED.set(false);
    m.update_input(3.0, 4.0, || false);
    PASSES.with_borrow(|calls| {
        assert_eq!(
            calls.as_slice(),
            [F_UPDATE_MOUSE, F_UPDATE_KEYBOARD, F_UPDATE_MOUSE, F_UPDATE_KEYBOARD, F_UPDATE_MOUSE]
        );
    });
}
