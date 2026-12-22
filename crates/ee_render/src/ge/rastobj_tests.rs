//! Unit tests for `EeGeRasterizer` (`rastobj.rs`).

use std::cell::{Cell, RefCell};
use std::sync::Mutex;

use super::*;

/// The statics are process-wide: the tests that touch them take this lock.
static STATICS: Mutex<()> = Mutex::new(());

/// A call the rasterizer made on its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Activate,
    SurfaceRelease,
}

thread_local! {
    static LOG: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
    /// The plug-in's activation status.
    static ACTIVATION: Cell<isize> = const { Cell::new(0) };
    /// The screen the fake plug-in's activation finds valid.
    static ACTIVATED_SCREEN: ScreenShell = crate::ge::cppobj::testing::screen();
}

/// A host that records each call.
struct Log;

static LOG_HOST: Log = Log;

fn log(call: Call) {
    LOG.with(|l| l.borrow_mut().push(call));
}

impl RasterizerHost for Log {
    fn activate(&self, _gx: &mut dyn crate::dx7::api::Gx, _owner: usize) -> (isize, Vec<EeGeRastScreen>) {
        log(Call::Activate);
        (ACTIVATION.with(Cell::get), vec![EeGeRastScreen::new(ACTIVATED_SCREEN.with(|s| *s))])
    }
    fn surface_release(&self, _gx: &mut dyn crate::dx7::api::Gx, _surface: SurfaceShell) {
        log(Call::SurfaceRelease);
    }
}

fn calls() -> Vec<Call> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

fn rasterizer(owner: usize) -> Box<EeGeRasterizer> {
    EeGeRasterizer::new(&LOG_HOST, owner, "name")
}

#[test]
fn a_rasterizer_starts_inactive_with_its_name() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    calls();
    let r = rasterizer(0x10);
    assert_eq!((r.culling(), r.screen_id(), r.is_activated()), (2, 1, false));
    assert_eq!(r.name().text_bytes(), b"name");
    drop(r);
    assert_eq!(calls(), []);
}

#[test]
fn a_screen_record_starts_as_the_original_and_deactivate_releases_its_surfaces() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = rasterizer(0x10);
    let screen = crate::ge::cppobj::testing::screen();
    r.screens.push(Box::new(EeGeRastScreen::new(screen)));
    let first = std::ptr::from_ref(r.screen(0));
    assert_eq!(r.screen_count(), 1);
    for _ in 0..16 {
        r.screens.push(Box::new(EeGeRastScreen::new(crate::ge::cppobj::testing::screen())));
    }
    assert_eq!(std::ptr::from_ref(r.screen(0)), first);
    r.screen_mut(1).set_state(EeGeRastState::WaitForVSync, 0);
    assert!(!r.screen(1).wait_for_vsync);
    let s = r.screen_mut(0);
    assert_eq!(s.screen, screen);
    assert!(s.wait_for_vsync && !s.is_screen_activated && !s.has_texture);
    assert_eq!((s.fog.density, s.fog.start, s.fog.end, s.fog.scale), (1.0, 0.0, 1.0, 1.0));
    assert_eq!(s.viewport, GeViewport::default());
    s.primary_surface = Some(crate::ge::cppobj::testing::surface());
    calls();
    r.deactivate(&mut crate::ge::cppobj::outer_gx());
    assert_eq!(calls(), [Call::SurfaceRelease]);
    assert_eq!(r.screen_count(), 0);
}

#[test]
fn the_setters_record_each_state_and_the_fog_range_its_scale() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = rasterizer(0x10);
    r.screens.push(Box::new(EeGeRastScreen::new(crate::ge::cppobj::testing::screen())));
    r.screen_mut(0).set_state(EeGeRastState::ZCompare, 7);
    r.screen_mut(0).set_state(EeGeRastState::FogDensity, 0.25f32.to_bits() as isize);
    r.screen_mut(0).set_state(EeGeRastState::WaitForVSync, 0);
    r.screen_mut(0).set_blending(5, 6);
    r.screen_mut(0).set_fog_range(2.0, 6.0);
    let s = r.screen(0);
    assert_eq!((s.z_compare, s.blend_source, s.blend_destination), (7, 5, 6));
    assert_eq!((s.fog.density, s.fog.start, s.fog.end, s.fog.scale), (0.25, 2.0, 6.0, 0.25));
    assert!(!s.wait_for_vsync);
}

#[test]
fn a_failed_activation_clears_the_active_rasterizer() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    let mut p = rasterizer(0x10);
    let mut q = rasterizer(0x11);
    set_active(RasterizerId::from_address(0x99));
    ACTIVATION.with(|a| a.set(9));
    assert_eq!(p.activate(&mut crate::ge::cppobj::outer_gx()), 9);
    assert_eq!(active(), None);
    assert!(!p.is_activated());
    ACTIVATION.with(|a| a.set(0));
    assert_eq!(q.activate(&mut crate::ge::cppobj::outer_gx()), 0);
    assert_eq!(active().map(RasterizerId::address), Some(0x11));
    // the screens the plug-in found valid are the rasterizer's
    assert_eq!((q.screen_count(), q.screen(0).screen), (1, ACTIVATED_SCREEN.with(|s| *s)));
    q.deactivate(&mut crate::ge::cppobj::outer_gx());
    assert_eq!(active(), None);
    drop((p, q));
    calls();
}

#[test]
fn the_rasterizer_list_appends_answers_and_clears() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    list::clear();
    let id = |address| RasterizerId::from_address(address).unwrap();
    list::add(id(0x10));
    list::add(id(0x20));
    assert_eq!(list::count(), 2);
    assert_eq!(list::get(1), Some(id(0x20)));
    assert_eq!(list::get(2), None);
    list::clear();
    assert_eq!(list::count(), 0);
}

#[test]
fn publish_once_and_borrow_the_plugin_during_base_activation() {
    static RECORD: RasterizerRecord = RasterizerRecord::empty();
    assert!(!RECORD.initialized());
    RECORD.initialize(|| (rasterizer(1), Box::new(2)));
    RECORD.initialize(|| panic!("must not replace a published rasterizer"));
    assert!(RECORD.initialized());
    RECORD.with_base(|base| {
        base.set_screen_id(3);
        RECORD.with_dx7(|dx7| *dx7 += base.screen_id());
    });
    RECORD.with_pair(|base, dx7| assert_eq!((base.screen_id(), *dx7), (3, 5)));
}

#[test]
fn conflicting_reentry_panics_without_waiting_and_unwinds_both_borrows() {
    static RECORD: RasterizerRecord = RasterizerRecord::empty();
    RECORD.initialize(|| (rasterizer(1), Box::new(2)));
    let result = std::panic::catch_unwind(|| {
        RECORD.with_dx7(|_| RECORD.with_pair(|_, _| ()));
    });
    assert!(result.is_err());
    RECORD.with_pair(|base, dx7| assert_eq!((base.screen_id(), *dx7), (1, 2)));
}

#[test]
fn the_record_serializes_base_and_plugin_access_across_threads() {
    static RECORD: RasterizerRecord = RasterizerRecord::empty();
    RECORD.initialize(|| (rasterizer(1), Box::new(2)));
    std::thread::scope(|scope| {
        RECORD.with_base(|base| {
            scope
                .spawn(|| {
                    assert!(RECORD.parts.get().unwrap().try_lock().is_none());
                })
                .join()
                .unwrap();
            base.set_screen_id(6);
        });
        scope.spawn(|| RECORD.with_pair(|base, dx7| *dx7 = base.screen_id()));
    });
    assert_eq!(RECORD.with_dx7(|dx7| *dx7), 6);
}
