//! The game's mouse (`RTSMouse` and `EEMouse`, `src/RTS Engine/Graphics/RTSMouse.cpp`): its record, the pointer
//! pictures' file names and `Update`'s axes.
//!
//! The pointer is drawn by the renderer as the frame's last sprite (`renderer::pointer`, R3.9: `rts/frame.rs`
//! `draw_pointer`), which loads the pictures by name; the original's save-under surfaces, their blits and the
//! pointer thread are gone (docs/progress/renderer-simplification-plan.md R4). The position, bounds, pointer and
//! overlay numbers, the shift mode and the freeze are [`MouseSignals`], shared with the renderer.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use ee_base::math::types::{Ge2DPoint, GeRectangle};
use ee_render::view::cursor::MouseSignals;
use ee_render::view::mouse::SmallestMove;

/// The game's mouse: the desktop's size (for `Update`'s scaling) and the shared cursor state.
#[derive(Default)]
pub struct EeRtsMouseFields {
    /// the desktop's height (unsigned: Update divides by it)
    pub desktop_height: u32,
    pub desktop_width: u32,
    pub signals: Arc<MouseSignals>,
    /// The smallest raw moves seen. Held from the read of the device to the pointer's move: the UI and the graphics
    /// thread both move the pointer, and each motion counts once.
    smallest: Mutex<SmallestMove>,
}

/// The game's mouse as the [`WorldCell`](crate::sim_world::WorldCell) has it: made once, with the game's objects.
/// Without one (before that, in EE-SIM and in the tests) nothing is moved or shown, and the pointer is at the origin.
#[derive(Default)]
pub(crate) struct GameMouse(OnceLock<EeRtsMouseFields>);

impl GameMouse {
    #[cfg(not(test))]
    pub(crate) fn create(&self) {
        self.0.get_or_init(|| initial_fields(ee_base::plat_winit::primary_display_size().unwrap_or_default()));
    }

    pub(crate) fn present(&self) -> bool {
        self.0.get().is_some()
    }

    /// `f` on the cursor state (None: no mouse).
    pub(crate) fn with<T>(&self, f: impl FnOnce(&MouseSignals) -> T) -> Option<T> {
        self.0.get().map(|mouse| f(&mouse.signals))
    }

    pub(crate) fn position(&self) -> Ge2DPoint {
        self.with(MouseSignals::position).unwrap_or_default()
    }

    /// The pointer at `position`, or at the edge of its bounds.
    pub(crate) fn set_position(&self, position: Ge2DPoint) {
        self.with(|m| m.set_position(position));
    }

    /// The pointer kept in `bounds`.
    pub(crate) fn set_bounds(&self, [left, top, right, bottom]: [f32; 4]) {
        self.with(|m| m.set_bounds(GeRectangle { left, top, right, bottom }, true));
    }

    /// The bounds of the whole game window. The pointer stays where it is until it is moved.
    pub(crate) fn set_window_bounds(&self, window: &ee_render::window::GameWindow) {
        self.with(|m| {
            let (width, height) = window.client_size().expect("the game window");
            let bounds = GeRectangle { left: 0.0, top: 0.0, right: width as f32, bottom: height as f32 };
            m.set_bounds(bounds, false);
        });
    }

    pub(crate) fn set_pointer(&self, shape: PointerShape) {
        self.with(|m| m.set_pointer(shape as i32));
    }

    /// The pointer shown, the normal one without a mouse.
    pub(crate) fn pointer(&self) -> PointerShape {
        let slot = self.with(MouseSignals::pointer).unwrap_or_default();
        u32::try_from(slot).ok().and_then(PointerShape::from_slot).unwrap_or_default()
    }

    /// `gISMouse->Refresh()` and `gMouse->Update()`: the device's motion, buttons and wheel read, and the pointer moved.
    #[cfg(not(test))]
    pub(crate) fn refresh_and_update(&self) {
        self.update(|device| device.refresh());
    }

    /// `gISMouse->RefreshXY()` and `gMouse->Update()`: only the device's motion read, for the frame drawn next.
    #[cfg(not(test))]
    pub(crate) fn follow(&self) {
        self.update(|device| device.refresh_xy());
    }

    #[cfg(not(test))]
    fn update(&self, read: impl FnOnce(ee_base::input::system::SystemMouse)) {
        let read = || {
            if let Some(device) = ee_base::input::system::mouse() {
                read(device);
            }
        };
        match self.0.get() {
            Some(mouse) => update_live(mouse, read),
            None => read(),
        }
    }
}

/// The pointer to the system's place `at` in a window of `client` pixels that shows a frame of `frame` pixels. A place
/// outside the window moves nothing: false.
pub(crate) fn place(mouse: &MouseSignals, at: [i32; 2], client: [i32; 2], frame: [i32; 2]) -> bool {
    let inside = at.iter().zip(client).all(|(at, size)| (0..size).contains(at));
    let Some(position) = crate::lobby::shell::lobby_pointer(at, client, frame).filter(|_| inside) else { return false };
    mouse.set_position(position);
    true
}

/// The game pointer's picture. The order is the renderer's slots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum PointerShape {
    #[default]
    Normal,
    Attack,
    /// An armed unit that cannot attack the target.
    InvalidTarget,
    /// The target is nearer than the minimum range.
    TooClose,
    Gather,
    Build,
    /// Nothing shown: the lobby and the scenario intro have their own pointer.
    Hidden,
    /// The target is out of sight.
    NoSight,
    /// The overlay of a Shift order.
    Plus,
    /// The renderer's empty slot.
    Blank,
    Convert,
    Board,
    LeaveTransport,
    Calamity,
    InvalidCalamity,
    Rally,
    ProtectedConversion,
    ProtectedCalamity,
    Heal,
    InvalidHeal,
    Patrol,
    Garrison,
    Flare,
    AttackGround,
}

impl PointerShape {
    /// Every shape with its picture, by slot.
    const PICTURES: [(Self, &'static str); 24] = [
        (Self::Normal, "Textures\\Normal Pointer.png"),
        (Self::Attack, "Textures\\Attack Pointer.png"),
        (Self::InvalidTarget, "Textures\\Invalid Target Pointer.png"),
        (Self::TooClose, "Textures\\Target Too Close Pointer.png"),
        (Self::Gather, "Textures\\Gather Pointer.png"),
        (Self::Build, "Textures\\Build Pointer.png"),
        (Self::Hidden, "Textures\\Blank Pointer.png"),
        (Self::NoSight, "Textures\\No LOS.png"),
        (Self::Plus, "Textures\\Plus Pointer.png"),
        (Self::Blank, "Textures\\Blank Pointer.png"),
        (Self::Convert, "Textures\\Convert Pointer.png"),
        (Self::Board, "Textures\\Board Transport Pointer.png"),
        (Self::LeaveTransport, "Textures\\Leave Transport Pointer.png"),
        (Self::Calamity, "Textures\\Calamity Pointer.png"),
        (Self::InvalidCalamity, "Textures\\Invalid Calamity Pointer.png"),
        (Self::Rally, "Textures\\Rally Point Pointer.png"),
        (Self::ProtectedConversion, "Textures\\Protected Conversion Pointer.png"),
        (Self::ProtectedCalamity, "Textures\\Protected Calamity Pointer.png"),
        (Self::Heal, "Textures\\Heal.png"),
        (Self::InvalidHeal, "Textures\\Invalid Heal.png"),
        (Self::Patrol, "Textures\\Patrol Pointer.png"),
        (Self::Garrison, "Textures\\Garrison Pointer.png"),
        (Self::Flare, "Textures\\Flare Pointer.png"),
        (Self::AttackGround, "Textures\\Attack Ground Pointer.png"),
    ];

    pub(crate) fn from_slot(slot: u32) -> Option<Self> {
        Self::PICTURES.get(slot as usize).map(|&(shape, _)| shape)
    }
}

/// The pointer picture of slot `index` (0..24), drawn by the renderer's pointer pass.
pub fn pointer_file(index: u32) -> Option<&'static str> {
    PointerShape::PICTURES.get(index as usize).map(|&(_, file)| file)
}

/// Initialize the cursor before sharing it with the renderer.
pub(crate) fn initial_fields((width, height): (i32, i32)) -> EeRtsMouseFields {
    EeRtsMouseFields {
        signals: Arc::new(MouseSignals::new(8, 1.0)),
        desktop_height: height as u32,
        desktop_width: width as u32,
        smallest: Mutex::default(),
    }
}

/// The mouse device's entities (the Input System is Rust: ee_base input).
pub trait MouseInput {
    /// `gISMouse->GetEntity(index, entity)`'s entity (0 for none).
    fn entity(&mut self, index: u32) -> usize;
    fn normalized(&mut self, entity: usize) -> i32;
    fn value(&mut self, entity: usize) -> i32;
}

/// The mouse axes (`kMouseXAxis`, `kMouseYAxis`, `kMouseZAxis`).
const AXIS_X: u32 = 0;
const AXIS_Y: u32 = 1;
const AXIS_Z: u32 = 2;

/// `RTSMouse::Update`: the pointer moved by the raw axes (scaled by bounds over desktop, sensitivity and the
/// smallest move seen: gfx mouse.rs) unless frozen; the wheel read (0 without one). A new smallest move is reported
/// through `debug_out` (`!MinXValue now %ld`). `read` brings the device's motion up to date first.
pub fn update<I: MouseInput>(
    mouse: &EeRtsMouseFields,
    read: impl FnOnce(),
    input: &mut I,
    debug_out: &mut dyn FnMut(&str),
) {
    let mut smallest = mouse.smallest.lock().unwrap_or_else(PoisonError::into_inner);
    read();
    let signals = &mouse.signals;
    let desktop = [mouse.desktop_width, mouse.desktop_height];
    let x = input.entity(AXIS_X);
    let y = input.entity(AXIS_Y);
    let wheel = input.entity(AXIS_Z);
    if !signals.frozen() {
        let axes = [input.normalized(x), input.normalized(y)];
        let m = signals.move_by(desktop, axes, *smallest);
        let (min_x, min_y) = (m.smallest.x, m.smallest.y);
        *smallest = m.smallest;
        if m.min_x_changed {
            debug_out(&format!("!MinXValue now {min_x}\n"));
        }
        if m.min_y_changed {
            debug_out(&format!("!MinYValue now {min_y}\n"));
        }
    }
    signals.set_wheel(if wheel != 0 { input.value(wheel) } else { 0 });
}

/// `gMouse->Update()` on the live mouse.
#[cfg(not(test))]
fn update_live(mouse: &EeRtsMouseFields, read: impl FnOnce()) {
    update(mouse, read, &mut Input, &mut |text| ee_base::error::debug_out_str(text))
}

#[cfg(not(test))]
use ee_base::input::entity::Entity;

/// The Rust mouse device.
#[cfg(not(test))]
struct Input;

#[cfg(not(test))]
impl MouseInput for Input {
    fn entity(&mut self, index: u32) -> usize {
        Entity::mouse(index).map_or(0, Entity::to_raw)
    }
    fn normalized(&mut self, entity: usize) -> i32 {
        Entity::from_raw(entity).map_or(0, Entity::normalized_value)
    }
    fn value(&mut self, entity: usize) -> i32 {
        Entity::from_raw(entity).map_or(0, Entity::value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> EeRtsMouseFields {
        let signals = MouseSignals::default();
        signals.set_wheel(5);
        signals.set_pointer(3);
        signals.set_frozen(true);
        signals.set_shift_mode(true);
        EeRtsMouseFields { desktop_height: 0, desktop_width: 0, signals: Arc::new(signals), smallest: Mutex::default() }
    }

    #[test]
    fn without_a_mouse_nothing_moves() {
        let mouse = GameMouse::default();
        mouse.set_position(Ge2DPoint { x: 3.0, y: 4.0 });
        mouse.set_window_bounds(&Default::default());
        mouse.set_pointer(PointerShape::Attack);
        assert!(!mouse.present() && mouse.pointer() == PointerShape::Normal);
        assert_eq!((mouse.position().x, mouse.position().y), (0.0, 0.0));
    }

    #[test]
    fn construction_sets_the_defaults_and_the_desktop() {
        let f = initial_fields((1920, 1080));
        assert_eq!((f.desktop_width, f.desktop_height, f.signals.overlay(), f.signals.pointer()), (1920, 1080, 8, 0));
        assert!(!f.signals.frozen() && !f.signals.shift_mode());
        assert_eq!(f.signals.sensitivity(), 1.0);
    }

    #[test]
    fn the_pointer_files_by_slot() {
        assert_eq!(pointer_file(0), Some("Textures\\Normal Pointer.png"));
        assert_eq!(pointer_file(9), Some("Textures\\Blank Pointer.png"));
        assert_eq!(pointer_file(10), Some("Textures\\Convert Pointer.png"));
        assert_eq!(pointer_file(23), Some("Textures\\Attack Ground Pointer.png"));
        assert_eq!(pointer_file(24), None);
    }

    struct FakeInput(Vec<usize>, Vec<String>);
    impl MouseInput for FakeInput {
        fn entity(&mut self, index: u32) -> usize {
            self.1.push(format!("entity({index})"));
            self.0.get(index as usize).copied().unwrap_or(0)
        }
        fn normalized(&mut self, e: usize) -> i32 {
            self.1.push(format!("normalized({e})"));
            0
        }
        fn value(&mut self, e: usize) -> i32 {
            self.1.push(format!("value({e})"));
            -120
        }
    }

    #[test]
    fn the_pointer_goes_to_the_systems_place_only_inside_the_window() {
        let mouse = MouseSignals::default();
        mouse.set_bounds(GeRectangle { bottom: 768.0, left: 0.0, right: 1024.0, top: 0.0 }, true);
        mouse.set_position(Ge2DPoint { x: 1000.0, y: 7.0 });
        let at = || (mouse.position().x, mouse.position().y);
        for outside in [[-1, 5], [5, -1], [2048, 5], [5, 1536]] {
            assert!(!place(&mouse, outside, [2048, 1536], [1024, 768]));
            assert_eq!(at(), (1000.0, 7.0), "{outside:?}");
        }
        assert!(!place(&mouse, [0, 0], [0, 0], [1024, 768]), "a minimised window");
        // a window with twice the frame's pixels
        assert!(place(&mouse, [600, 200], [2048, 1536], [1024, 768]));
        assert_eq!(at(), (300.0, 100.0));
        assert!(place(&mouse, [2047, 1535], [2048, 1536], [1024, 768]));
        assert_eq!(at(), (1023.5, 767.5));
    }

    #[test]
    fn a_frozen_mouse_reads_only_the_wheel() {
        let f = record();
        let mut i = FakeInput(vec![1, 2, 3], vec![]);
        update(&f, || (), &mut i, &mut |_| {});
        assert_eq!(f.signals.wheel(), -120);
        assert_eq!(i.1, ["entity(0)", "entity(1)", "entity(2)", "value(3)"]);
        // no wheel device: 0
        let mut i = FakeInput(vec![1, 2], vec![]);
        update(&f, || (), &mut i, &mut |_| {});
        assert_eq!(f.signals.wheel(), 0);
    }

    #[test]
    fn a_free_mouse_reads_its_axes() {
        let mut f = record();
        f.signals.set_frozen(false);
        f.desktop_width = 100;
        f.desktop_height = 100;
        f.signals.set_sensitivity(1.0);
        f.signals.set_bounds(GeRectangle { bottom: 100.0, left: 0.0, right: 100.0, top: 0.0 }, true);
        f.signals.set_position(Ge2DPoint { x: 10.0, y: 10.0 });
        let mut i = FakeInput(vec![1, 2, 0], vec![]);
        update(&f, || (), &mut i, &mut |_| {});
        assert_eq!(i.1, ["entity(0)", "entity(1)", "entity(2)", "normalized(1)", "normalized(2)"]);
        assert_eq!(f.signals.wheel(), 0);
        assert_eq!((f.signals.position().x, f.signals.position().y), (10.0, 10.0), "no motion, no move");
    }

    #[test]
    fn one_thread_s_motion_is_applied_before_another_reads_the_device() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        use std::time::Duration;
        let mouse = &record();
        let (read, was_read) = channel();
        std::thread::scope(|threads| {
            let second = move || {
                let ask = move || read.send(()).unwrap();
                threads.spawn(move || update(mouse, ask, &mut FakeInput(vec![], vec![]), &mut |_| {}));
            };
            let first = || {
                second();
                assert_eq!(was_read.recv_timeout(Duration::from_millis(50)), Err(RecvTimeoutError::Timeout));
            };
            update(mouse, first, &mut FakeInput(vec![], vec![]), &mut |_| {});
            was_read.recv_timeout(Duration::from_secs(20)).expect("the second read after the first motion");
        });
    }
}
