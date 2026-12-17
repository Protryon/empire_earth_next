//! Unit tests for `EeGeRasterizer` (`rastobj.rs`).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Mutex;

use super::*;

/// A screen handle the test hosts only compare and log, never follow.
fn fake_screen(address: usize) -> ScreenShell {
    // SAFETY: nothing in these tests dereferences the screen: the hosts are fakes
    unsafe { ScreenShell::from_handle(address) }.expect("a nonzero address")
}

/// A surface handle the test hosts only log, never follow.
fn fake_surface(address: usize) -> SurfaceShell {
    // SAFETY: as `fake_screen`
    unsafe { SurfaceShell::from_handle(address) }.expect("a nonzero address")
}

/// The statics are process-wide: the tests that touch them take this lock.
static STATICS: Mutex<()> = Mutex::new(());

/// A call the rasterizer made on its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    NameNew,
    NameDelete,
    LockCreate,
    LockDestroy,
    Activate,
    SurfaceRelease,
    TextureDereference,
}

thread_local! {
    static LOG: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
    /// The plug-in's activation status.
    static ACTIVATION: Cell<isize> = const { Cell::new(0) };
}

/// A host that records each call.
struct Log;

static LOG_HOST: Log = Log;

fn log(call: Call) {
    LOG.with(|l| l.borrow_mut().push(call));
}

impl RasterizerHost for Log {
    fn name_new(&self, _name: usize) -> usize {
        log(Call::NameNew);
        0x300
    }
    fn name_delete(&self, _name: usize) {
        log(Call::NameDelete);
    }
    fn lock_create(&self) -> usize {
        log(Call::LockCreate);
        0x400
    }
    fn lock_destroy(&self, _lock: usize) {
        log(Call::LockDestroy);
    }
    fn activate(&self, _owner: usize) -> (isize, Vec<EeGeRastScreen>) {
        log(Call::Activate);
        (ACTIVATION.with(Cell::get), vec![EeGeRastScreen::new(fake_screen(0x50))])
    }
    fn surface_release(&self, _surface: usize) {
        log(Call::SurfaceRelease);
    }
    fn texture_dereference(&self, _texture: usize) {
        log(Call::TextureDereference);
    }
}

fn calls() -> Vec<Call> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

fn rasterizer(owner: usize) -> Box<EeGeRasterizer> {
    EeGeRasterizer::new(&LOG_HOST, owner, 0x20)
}

#[test]
fn rasterizer_releases_drawing_lock_before_its_name() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    calls();
    let r = rasterizer(0x10);
    assert_eq!(calls(), [Call::NameNew, Call::LockCreate]);
    assert_eq!((r.culling(), r.screen_id(), r.is_activated()), (2, 1, false));
    assert_eq!((r.name(), r.drawing_access()), (0x300, 0x400));
    drop(r);
    assert_eq!(calls(), [Call::LockDestroy, Call::NameDelete]);
}

#[test]
fn a_screen_record_starts_as_the_original_and_deactivate_releases_its_surfaces() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = rasterizer(0x10);
    r.screens.push(Box::new(EeGeRastScreen::new(fake_screen(0x40))));
    let first = std::ptr::from_ref(r.screen(0));
    assert_eq!(r.screen_count(), 1);
    for _ in 0..16 {
        r.screens.push(Box::new(EeGeRastScreen::new(fake_screen(0x41))));
    }
    assert_eq!(std::ptr::from_ref(r.screen(0)), first);
    r.screen_mut(1).set_state(EeGeRastState::WaitForVSync, 0);
    assert!(!r.screen(1).wait_for_vsync);
    let s = r.screen_mut(0);
    assert_eq!(s.screen.handle(), 0x40);
    assert!(s.wait_for_vsync && !s.is_screen_activated && !s.has_texture);
    assert_eq!((s.fog.density, s.fog.start, s.fog.end, s.fog.scale), (1.0, 0.0, 1.0, 1.0));
    assert_eq!(s.viewport, GeViewport::default());
    s.primary_surface = Some(fake_surface(0x51));
    s.texture = 0x52 as *mut c_void;
    calls();
    r.deactivate();
    assert_eq!(calls(), [Call::SurfaceRelease, Call::TextureDereference]);
    assert_eq!(r.screen_count(), 0);
}

#[test]
fn the_setters_record_each_state_and_the_fog_range_its_scale() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = rasterizer(0x10);
    r.screens.push(Box::new(EeGeRastScreen::new(fake_screen(0x40))));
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
    set_active(0x99 as *mut c_void);
    ACTIVATION.with(|a| a.set(9));
    assert_eq!(p.activate(), 9);
    assert!(active().is_null());
    assert!(!p.is_activated());
    ACTIVATION.with(|a| a.set(0));
    assert_eq!(q.activate(), 0);
    assert_eq!(active() as usize, 0x11);
    // the screens the plug-in found valid are the rasterizer's
    assert_eq!((q.screen_count(), q.screen(0).screen.handle()), (1, 0x50));
    q.deactivate();
    assert!(active().is_null());
    drop((p, q));
    calls();
}

#[test]
fn the_rasterizer_list_appends_answers_and_clears() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    list::clear();
    list::add(0x10);
    list::add(0x20);
    assert_eq!(list::count(), 2);
    assert_eq!(list::get(1), Some(0x20));
    assert_eq!(list::get(2), None);
    list::clear();
    assert_eq!(list::count(), 0);
}

#[test]
fn the_pixel_size_of_a_sphere_scales_by_the_half_width_and_a_negative_width_is_the_whole_view() {
    let _lock = STATICS.lock().unwrap_or_else(|e| e.into_inner());
    let v = GeViewport { perspective_scale: 2.0, orthographic_scale: 0.5, half_width: 100.0, ..GeViewport::default() };
    let camera = Ge3DPoint { x: 0.0, y: 10.0, z: 0.0 };
    // perspective: (x+r)*2/10 - (x-r)*2/10 = 0.4 r
    assert_eq!(pixel_width(&v, camera, 5.0, false), 0.4 * 5.0 * 100.0);
    // a camera point at y 0 has no width
    assert_eq!(pixel_width(&v, Ge3DPoint { y: 0.0, ..camera }, 5.0, false), 0.0);
    // orthographic: 2r * 0.5
    assert_eq!(pixel_width(&v, camera, 5.0, true), 5.0 * 100.0);
    // a negative radius gives a negative width: the whole view
    assert_eq!(pixel_width(&v, camera, -5.0, true), 200.0);
}
