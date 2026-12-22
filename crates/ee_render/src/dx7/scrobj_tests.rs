//! `DX7Screen`/`DX7Surface` objects over the recorder and a test host (the C++ shells' operations: surfaces as
//! numbered test records with a reference count, windows as numbers).

use core::cell::RefCell;
use std::collections::BTreeMap;

use crate::dx7::api::test_recorder::*;
use crate::dx7::api::*;
use crate::dx7::screen::VideoMode;
use crate::dx7::scrobj;
use crate::dx7::surface::LogicalMetrics;
use crate::dx7::surfobj::DxObjects;

/// The objects over this file's shells.
type EeDx7Surface = crate::dx7::surfobj::EeDx7Surface<TestObjects>;
type EeDx7Screen = scrobj::EeDx7Screen<TestObjects>;

/// A test `GESurface`: its object (out of the map while a call runs on it), the reference count, the base's logical
/// members.
struct TestSurface {
    object: Option<EeDx7Surface>,
    refs: u32,
    logical: (u32, u32, u32),
}

thread_local! {
    static EVENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static PROBE_FAILS: RefCell<bool> = const { RefCell::new(false) };
    static SURFACES: RefCell<BTreeMap<usize, TestSurface>> = const { RefCell::new(BTreeMap::new()) };
    static NEXT: RefCell<usize> = const { RefCell::new(0) };
    /// `sScreens`: the test screens' owners in creation order.
    static SCREENS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn listed_screens() -> Vec<usize> {
    SCREENS.with(|s| s.borrow().clone())
}

fn event(s: String) {
    EVENTS.with(|e| e.borrow_mut().push(s));
}

fn events() -> Vec<String> {
    EVENTS.with(|e| core::mem::take(&mut *e.borrow_mut()))
}

/// The test record of surface `h`, borrowed for `f`.
fn record<R>(h: usize, f: impl FnOnce(&mut TestSurface) -> R) -> R {
    SURFACES.with(|s| f(s.borrow_mut().get_mut(&h).expect("a live test surface")))
}

/// Runs `f` on surface `h`'s object, taken out of the map for the call.
fn with<R>(h: usize, f: impl FnOnce(&mut EeDx7Surface) -> R) -> R {
    let mut object = record(h, |s| s.object.take()).expect("a surface not in use");
    let result = f(&mut object);
    record(h, |s| s.object = Some(object));
    result
}

/// Runs `f` on surfaces `a` and `b` (two distinct ones).
fn with_pair<R>(a: usize, b: usize, f: impl FnOnce(&mut EeDx7Surface, &mut EeDx7Surface) -> R) -> R {
    with(a, |a| with(b, |b| f(a, b)))
}

fn refs(h: usize) -> u32 {
    record(h, |s| s.refs)
}

/// The surfaces as the C++ shells were: `Reference`/`Dereference` on the test record, the last one deleting it as
/// `~DX7Surface` does (the object's destructor over a recorder that logs nothing).
struct TestObjects;

impl DxObjects for TestObjects {
    type Surface = usize;
    type Screen = usize;
    type Window = usize;
    type Probe = usize;
    fn surface_new(&self, gx: Option<GxSurface>, desc: &SurfaceDescription, parent: usize) -> usize {
        let id = NEXT.with(|n| {
            *n.borrow_mut() += 1;
            *n.borrow()
        });
        let h = id;
        let object = EeDx7Surface::create(&TestObjects, h, gx, *desc, parent);
        SURFACES.with(|s| s.borrow_mut().insert(id, TestSurface { object: Some(object), refs: 1, logical: (0, 0, 0) }));
        event(format!("new surface gx {}", gx.map_or(0, GxSurface::get)));
        h
    }
    fn surface_reference(&self, surface: usize) {
        record(surface, |s| s.refs += 1);
    }
    fn surface_dereference(&self, gx: &mut dyn Gx, surface: usize) {
        let last = record(surface, |s| {
            s.refs -= 1;
            s.refs == 0
        });
        if last {
            let s = SURFACES.with(|s| s.borrow_mut().remove(&surface)).expect("a live test surface");
            s.object.expect("a surface not in use").delete(gx);
            event(format!("delete {}", surface));
        }
    }
    fn surface_gx(&self, surface: usize) -> Option<GxSurface> {
        with(surface, |o| o.gx)
    }
    fn surface_allocated_size(&self, surface: usize) -> u32 {
        with(surface, |o| o.size_in_bytes())
    }
    fn surface_logical(&self, surface: usize) -> LogicalMetrics {
        let l = record(surface, |s| s.logical);
        LogicalMetrics { logical_width: l.0, logical_height: l.1, pixel_width: 0, pixel_height: 0, logical_shift: l.2 }
    }
    fn push_attached(&self, parent: usize, child: usize) {
        with(parent, |o| o.attached.push(child));
    }
    fn probe_window(&self) -> Option<usize> {
        if PROBE_FAILS.with(|f| *f.borrow()) {
            return None;
        }
        event("probe window".into());
        Some(77)
    }
    fn window_os(&self, window: usize) -> Option<GameWindow> {
        GameWindow::from_raw(window + 1000)
    }
    fn probe_os(&self, &probe: &usize) -> Option<GameWindow> {
        self.window_os(probe)
    }
    fn probe_delete(&self, window: usize) {
        event(format!("delete window {}", window));
    }
    fn dispatch_events(&self) {
        event("dispatch".into());
    }
    fn list_screen(&self, screen: usize, listed: bool) {
        SCREENS.with(|s| {
            let mut screens = s.borrow_mut();
            if listed {
                screens.push(screen);
            } else if let Some(i) = screens.iter().position(|s| *s == screen) {
                screens.remove(i);
            }
        });
    }
}

/// Drops the test's reference to `h`.
fn dereference(h: usize) {
    TestObjects.surface_dereference(&mut Recorder::pair().0, h);
}

fn desc(kind: u32, format: u32, depth: u32, w: u32, h: u32) -> SurfaceDescription {
    SurfaceDescription {
        mType: SurfaceType::from_u32(kind).unwrap(),
        mPixelFormat: PixelFormatId::from_u32(format).unwrap(),
        mSurfaceVolatility: 0,
        mWidth: w as _,
        mHeight: h as _,
        m14: 0,
        mMipLevelCount: 1,
        mPixelDepth: depth as _,
        mIs3DRenderable: false,
        mIsTransparencyEnabled: false,
        mNoAlpha: false,
    }
}

/// A test surface over GX surface `gx` with a 16-bit 8 x 4 description (`kind` its type).
fn new_surface(gx: usize, kind: u32) -> usize {
    let d = desc(kind, 7, 16, 8, 4);
    TestObjects.surface_new(GxSurface::new(gx), &d, 0)
}

#[test]
fn a_new_surface_is_unlocked_white_and_alone() {
    let s = new_surface(5, 1);
    with(s, |o| {
        assert_eq!(o.transparency, [1.0, 1.0, 1.0]);
        assert!(!o.locked && !o.text_locked && o.attached.is_empty() && o.memory == 0);
        assert_eq!((o.gx.map_or(0, GxSurface::get), o.bytes_per_row), (5, 0));
    });
    dereference(s);
    events();
}

#[test]
fn attach_references_and_detach_releases() {
    let (mut gx, mut h) = Recorder::pair();
    let (a, b) = (new_surface(10, 1), new_surface(11, 1));
    assert_eq!(with_pair(a, b, |a, b| a.attach_surface(&mut gx, &mut h, b)), K_OK);
    assert_eq!(refs(b), 2);
    assert_eq!(with(a, |a| a.attached.clone()), vec![b]);
    // the size: 2 bytes x 8 x 4, plus the attached one's
    assert_eq!(with(a, |a| a.size_in_bytes()), 128);
    gx.queue("delete_attached", &[GXERR_SURFACELOST]);
    assert_eq!(with(a, |a| a.detach_surface(&mut gx, &mut h, 0)), K_NATIVE);
    assert_eq!(refs(b), 2);
    assert_eq!(with(a, |a| a.detach_surface(&mut gx, &mut h, 0)), K_OK);
    assert_eq!(refs(b), 1);
    gx.queue("add_attached", &[GXERR_SURFACELOST]);
    assert_eq!(with_pair(a, b, |a, b| a.attach_surface(&mut gx, &mut h, b)), K_NATIVE);
    assert_eq!(refs(b), 1);
    assert_eq!(
        gx.log.borrow().clone(),
        [
            "surface_add_attached 10 11",
            "surface_delete_attached 10 11",
            "native_error 887601c2",
            "surface_delete_attached 10 11",
            "surface_add_attached 10 11",
            "native_error 887601c2",
        ]
    );
    for s in [a, b] {
        dereference(s);
    }
    events();
}

#[test]
fn destroy_dereferences_the_attached_and_keeps_back_buffers() {
    let (mut gx, mut h) = Recorder::pair();
    let (a, b) = (new_surface(20, 2), new_surface(21, 7));
    with_pair(a, b, |a, b| a.attach_surface(&mut gx, &mut h, b));
    dereference(b); // the driver's own reference
    events();
    let (mut gx2, _) = Recorder::pair();
    // the back buffer's GX surface is never released; the primary's is
    with(a, |a| a.text_locked = true);
    let held = SURFACES.with(|s| s.borrow_mut().remove(&a)).unwrap();
    held.object.unwrap().delete(&mut gx2);
    assert_eq!(events(), [format!("delete {}", b)]);
    assert_eq!(gx2.log.borrow().clone(), ["surface_release 20"]);
}

#[test]
fn lock_records_the_memory_and_pitch_and_unlock_clears() {
    let (mut gx, mut h) = Recorder::pair();
    let s = new_surface(30, 1);
    with(s, |o| {
        assert_eq!(o.lock(&mut gx, &mut h), K_OK);
        assert!(o.locked);
        assert_eq!((o.memory, o.bytes_per_row), (0x1000, 1280));
        gx.queue("unlock", &[GXERR_SURFACELOST]);
        assert_eq!(o.unlock(&mut gx, &mut h), K_NATIVE);
        assert!(o.locked);
        gx.queue("unlock", &[GXERR_NOTLOCKED]);
        assert_eq!(o.unlock(&mut gx, &mut h), K_OK);
        assert!(!o.locked);
        // a lost lock keeps the old address
        gx.queue("lock", &[GXERR_SURFACELOST]);
        assert_eq!(o.lock(&mut gx, &mut h), K_NOT_SUPPORTED);
        assert_eq!(o.memory, 0x1000);
    });
    dereference(s);
    events();
}

#[test]
fn text_lock_twice_is_already() {
    let s = new_surface(40, 1);
    with(s, |sf| {
        assert_eq!(sf.text_lock(), K_OK);
        assert_eq!(sf.text_lock(), K_ALREADY);
        assert_eq!(sf.text_unlock(), K_OK);
        assert_eq!(sf.text_unlock(), K_ALREADY);
    });
    dereference(s);
    events();
}

#[test]
fn logical_size_prefers_the_explicit_size_then_the_shift() {
    let s = new_surface(50, 1);
    with(s, |sf| {
        assert_eq!(sf.logical_size(0, 0, false), 8);
        assert_eq!(sf.logical_size(0, 1, true), 2);
        assert_eq!(sf.logical_size(0, 3, true), 4); // 4 >> 3 is 0: the pixels
        assert_eq!(sf.logical_size(99, 1, false), 99);
    });
    dereference(s);
    events();
}

#[test]
fn clear_and_copy_scale_the_logical_rectangles() {
    let (mut gx, mut h) = Recorder::pair();
    let (a, b) = (new_surface(60, 1), new_surface(61, 1));
    record(a, |s| s.logical = (0, 0, 1)); // 2x pixels
    record(b, |s| s.logical = (4, 2, 0)); // an explicit 4 x 2 logical size over 8 x 4 pixels
    let r = ee_base::math::types::GeRectangle { bottom: 3.0, left: 1.0, right: 2.0, top: 0.5 };
    with_pair(a, b, |a, b| {
        a.fill(&mut gx, &mut h, Some(r), [1.0, 0.0, 0.0], 1.0);
        a.fill(&mut gx, &mut h, None, [0.0, 0.0, 1.0], 1.0);
        a.blit_to(&mut gx, &mut h, b, r, r, true);
        a.set_transparency_color(&mut gx, [0.0, 1.0, 0.0]);
        assert_eq!(a.transparency, [0.0, 1.0, 0.0]);
    });
    assert_eq!(
        gx.log.borrow().clone(),
        [
            "surface_blt 60 dst=2,1,4,6 src=0 srcr=- flags=400 fill=f800",
            "surface_blt 60 dst=- src=0 srcr=- flags=400 fill=1f",
            "surface_blt 61 dst=2,1,4,6 src=60 srcr=2,1,4,6 flags=8008000 fill=-",
            "surface_set_color_key 60 7e0",
        ]
    );
    for s in [a, b] {
        dereference(s);
    }
    events();
}

fn mode_desc(w: u32, h: u32, bits: u32) -> SurfaceDesc {
    SurfaceDesc {
        dwWidth: w,
        dwHeight: h,
        format: PixelFormat {
            dwFlags: 0x40,
            dwRGBBitCount: bits,
            dwRBitMask: if bits == 32 { 0xff0000 } else { 0xf800 },
            dwGBitMask: if bits == 32 { 0xff00 } else { 0x7e0 },
            dwBBitMask: if bits == 32 { 0xff } else { 0x1f },
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn a_screen_lists_its_modes_finds_the_current_one_and_registers() {
    let (mut gx, mut h) = Recorder::pair();
    gx.modes = vec![mode_desc(640, 480, 16), mode_desc(800, 600, 16), mode_desc(1024, 768, 32)];
    gx.display_mode = mode_desc(1024, 768, 32);
    PROBE_FAILS.with(|f| *f.borrow_mut() = true);
    let owner = 0x5150;
    let mut state = EeDx7Screen::create(&TestObjects, owner, GxDisplay::new(3).unwrap(), "primary", true, false);
    let before = listed_screens().len();
    state.start_probing(&mut gx, &mut h, true);
    let s = &state;
    assert_eq!(s.mode_count(), 3);
    assert_eq!(s.current_mode, 2);
    assert_eq!(s.current_video_mode(), s.video_mode(2));
    assert_eq!(s.video_mode(1).mWidth, 800);
    assert_eq!(s.video_mode(u32::MAX), VideoMode::default());
    assert_eq!(s.name, "primary");
    // the probe window failed: no 32-bit support, nothing else asked
    assert!(!s.device32 && !s.texture32 && s.attached_to_desktop && !s.shares_primary);
    assert!(listed_screens().len() > before);
    let screen = &mut state;
    assert_eq!(screen.desktop_rectangle()[0], 768.0);
    assert_eq!(screen.desktop_rectangle()[2], 1024.0);
    // A stale index cannot mutate the selected mode or index beyond the device list.
    assert_eq!(screen.set_mode(&mut gx, &mut h, 3), K_FAILED);
    assert_eq!(screen.current_mode, 2);
    // SetMode does nothing windowed; full screen it records the index even when the mode change fails
    assert_eq!(screen.set_mode(&mut gx, &mut h, 0), K_OK);
    assert_eq!(screen.current_mode, 2);
    screen.full_screen = true;
    gx.queue("set_mode", &[GXERR_SURFACELOST]);
    assert_eq!(screen.set_mode(&mut gx, &mut h, 1), K_NATIVE);
    assert_eq!(screen.current_mode, 1);
    state.destroy(&mut gx);
    assert!(!listed_screens().contains(&owner));
    assert_eq!(gx.log.borrow().last().map(String::as_str), Some("dd_release 3"));
    PROBE_FAILS.with(|f| *f.borrow_mut() = false);
    events();
}

#[test]
fn capture_and_release_count_and_track_full_screen() {
    let (mut gx, mut h) = Recorder::pair();
    gx.modes = vec![mode_desc(800, 600, 16)];
    PROBE_FAILS.with(|f| *f.borrow_mut() = true);
    let mut state = EeDx7Screen::create(&TestObjects, 0x6160, GxDisplay::new(4).unwrap(), "s", true, true);
    state.start_probing(&mut gx, &mut h, true);
    let before = gx.capture.captured;
    // SAFETY: the test host's windows are numbers
    assert_eq!(state.capture(&mut gx, &mut h, 5, true), K_OK);
    let after = gx.capture;
    assert_eq!(after.captured, before.wrapping_add(1));
    assert!(state.full_screen);
    // SAFETY: as above
    assert_eq!(state.release(&mut gx, &mut h, 5), K_OK);
    assert!(!state.full_screen);
    assert_eq!(gx.capture.captured, before);
    // the window's platform window (the test host's WindowOs: + 1000) goes to the cooperative level
    assert!(gx.log.borrow().iter().any(|l| l.contains("1005")));
    state.destroy(&mut gx);
    PROBE_FAILS.with(|f| *f.borrow_mut() = false);
    events();
}

#[test]
fn create_surface_builds_the_flip_chain_on_the_screen() {
    let (mut gx, mut h) = Recorder::pair();
    gx.modes = vec![mode_desc(800, 600, 16)];
    PROBE_FAILS.with(|f| *f.borrow_mut() = true);
    let mut state = EeDx7Screen::create(&TestObjects, 0x7170, GxDisplay::new(4).unwrap(), "s", true, true);
    state.start_probing(&mut gx, &mut h, true);
    events();
    let before = (state.mode_count(), state.current_mode, state.full_screen);
    let mut d = desc(2, 7, 16, 0, 0);
    d.m14 = 2;
    let mut out = None;
    assert_eq!(state.create_surface(&mut gx, &mut h, &mut d, &mut out), K_OK);
    let out = out.expect("a surface");
    assert_eq!((state.mode_count(), state.current_mode, state.full_screen), before);
    // the primary, then two back buffers, each attached to the one before
    assert_eq!(events().len(), 3);
    assert_eq!(d.mType, SurfaceType::BackBuffer);
    let (parent, attached) = with(out, |primary| (primary.parent, primary.attached.clone()));
    assert_eq!(parent, 0x7170);
    assert_eq!(attached.len(), 1);
    assert_eq!(with(attached[0], |back| (back.attached.len(), back.desc.mType)), (1, SurfaceType::BackBuffer));
    dereference(out);
    assert_eq!(events().len(), 3); // the chain is deleted from the primary down
    state.destroy(&mut gx);
    PROBE_FAILS.with(|f| *f.borrow_mut() = false);
}

#[test]
fn the_probe_window_is_captured_released_and_deleted() {
    let (mut gx, mut h) = Recorder::pair();
    gx.modes = vec![mode_desc(800, 600, 16)];
    let mut state = EeDx7Screen::create(&TestObjects, 0x8180, GxDisplay::new(4).unwrap(), "s", true, true);
    state.start_probing(&mut gx, &mut h, true);
    let e = events();
    assert_eq!(e.first().map(String::as_str), Some("probe window"));
    assert!(e.contains(&"delete window 77".to_string()));
    assert_eq!(e.last().map(String::as_str), Some("dispatch"));
    // the probe's 2 x 2 surface was made and dereferenced
    assert!(e.iter().any(|l| l.starts_with("new surface")) && e.iter().any(|l| l.starts_with("delete ")));
    let _ = VideoMode::default();
    state.destroy(&mut gx);
}

/// `start` probes 32-bit support everywhere but macOS, where it takes 32-bit support without a probe window.
#[test]
fn start_probes_except_on_macos() {
    let (mut gx, mut h) = Recorder::pair();
    gx.modes = vec![mode_desc(800, 600, 16)];
    let mut state = EeDx7Screen::create(&TestObjects, 0x9190, GxDisplay::new(4).unwrap(), "s", true, true);
    state.start(&mut gx, &mut h);
    let probed = events().iter().any(|l| l == "probe window");
    assert_eq!(probed, !cfg!(target_os = "macos"));
    if cfg!(target_os = "macos") {
        assert!(state.device32 && state.texture32);
    }
    state.destroy(&mut gx);
}

#[test]
fn the_golden_driver_replays_bit_for_bit() {
    let golden: Vec<&str> = include_str!("golden_scrobj.txt").lines().collect();
    let got = super::replay::digests(golden.len() as u64);
    for (i, (g, r)) in golden.iter().zip(&got).enumerate() {
        assert_eq!(*g, r, "sequence {}", i + 1);
    }
}

/// `CreateAWindow`'s calls, logged.
#[derive(Default)]
struct WindowLog {
    log: Vec<String>,
    refuse: bool,
}

impl scrobj::WindowCalls for WindowLog {
    fn display_size(&mut self) -> (i32, i32) {
        self.log.push("display".into());
        (800, 600)
    }
    fn create(&mut self, p: &crate::dx7::screen::WindowParams) -> Option<GameWindow> {
        self.log.push(format!("create at={} {}x{} {:?}", p.create_at, p.width, p.height, p.options));
        if self.refuse {
            None
        } else {
            GameWindow::from_raw(7)
        }
    }
    fn failed(&mut self) {
        self.log.push("failed".into());
    }
    fn shown(&mut self) {
        self.log.push("shown".into());
    }
    type Window = u32;
    fn new_window(&mut self, window: GameWindow, width: u32, height: u32, style: u32) -> u32 {
        self.log.push(format!("new {} {width}x{height} {style}", window.to_raw()));
        9
    }
}

#[test]
fn a_window_is_created_then_shown_and_wrapped() {
    let mut calls = WindowLog::default();
    assert_eq!(scrobj::create_window(&mut calls, false, 10.0, 20.0, 640, 480, 0), Some(9));
    assert_eq!(calls.log, ["display", "create at=true 640x480 WindowOptions { resizable: false, fullscreen: false, hidden: false, borderless: true, topmost: true }", "shown", "new 7 640x480 0"]);
    // the probe window (style 2) and a refused one
    let mut calls = WindowLog { refuse: true, ..Default::default() };
    assert_eq!(scrobj::create_window(&mut calls, false, 0.0, 0.0, 16, 16, 2), None);
    assert_eq!(calls.log, ["display", "create at=false 16x16 WindowOptions { resizable: false, fullscreen: false, hidden: true, borderless: true, topmost: false }", "failed"]);
}
