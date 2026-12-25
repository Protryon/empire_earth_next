//! The game run owns the renderer, the display and the presenter.
use std::sync::Arc;
use std::time::Instant;

use ee_base::math::types::GeRectangle;
use ee_base::plat_winit::GameWindow;
use parking_lot::Mutex;

use crate::holder::Holder;
use crate::renderer::display::Display;
use crate::renderer::present::{Present, PresentStats, Presenter, Profile};
use crate::renderer::settings::{DisplaySettings, FrameImage, PresentedFrame};
use crate::renderer::{FrameTargets, Renderer};

pub use crate::renderer::log::log_line;

/// The renderer, the display and the presenter: a call borrows the ones it needs (a pass gets the first two). The
/// game's frame hands it down (`&mut System`) to what draws.
pub struct System {
    renderer: Renderer,
    display: Display,
    presenter: Presenter,
    rate: FrameRate,
    /// the sizes last logged
    shown_size: Option<(u32, u32)>,
}

/// The graphics worker retains its run's owner. Startup and shutdown borrow the same owner.
pub struct Graphics {
    system: Mutex<Option<System>>,
    holder: Holder,
    media: crate::media::GameMedia,
    settings: Arc<DisplaySettings>,
}

impl Graphics {
    pub fn new(media: crate::media::GameMedia) -> Self {
        Self { system: Mutex::new(None), holder: Holder::default(), media, settings: Arc::default() }
    }

    pub fn settings(&self) -> &DisplaySettings {
        &self.settings
    }

    pub fn media(&self) -> &crate::media::GameMedia {
        &self.media
    }

    pub fn access<R>(&self, f: impl FnOnce(&mut System) -> R) -> R {
        self.holder.check("the graphics system is locked again on this thread");
        crate::media::not_in_a_tick("the graphics system");
        let mut slot = self.system.lock();
        let _held = self.holder.mark();
        f(slot.get_or_insert_with(|| System {
            renderer: Renderer::with_media(self.media.clone()),
            display: Display::new(self.settings.clone()),
            presenter: Presenter::new(log_line),
            rate: FrameRate::default(),
            shown_size: None,
        }))
    }
}

/// What the UI overlay draws into (docs/progress/iced-migration-plan.md): the device, and the frame's view, format
/// and size in texels (`physical`) and in the game's pixels (`logical`; they differ under a render scale).
pub struct OverlayTarget<'a> {
    pub adapter: &'a wgpu::Adapter,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub view: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    pub physical: (u32, u32),
    pub logical: (u32, u32),
}

/// The frames shown, counted twelve at a time.
#[derive(Clone, Copy, Debug, Default)]
struct FrameRate {
    frames: u32,
    /// the game's clock at the last count, in milliseconds
    counted: u32,
}

impl FrameRate {
    /// A frame shown: every twelfth, the frames a second since the last count (0 when no time passed).
    fn frame(&mut self, now: impl FnOnce() -> u32) -> Option<f32> {
        const COUNT: u32 = 12;
        self.frames += 1;
        if self.frames < COUNT {
            return None;
        }
        let now = now();
        let elapsed = now.wrapping_sub(self.counted);
        *self = FrameRate { frames: 0, counted: now };
        Some(if elapsed > 0 { COUNT as f32 * 1000.0 / elapsed as f32 } else { 0.0 })
    }
}

impl System {
    /// Opt in for one shown frame. The normal path takes no timestamps.
    pub fn begin_present_profile(&mut self) {
        self.presenter.profile = Some(Profile::start());
    }

    pub fn end_present_profile(&mut self) -> PresentStats {
        self.presenter.profile.take().map(|p| p.stats).unwrap_or_default()
    }

    pub fn settings(&self) -> &DisplaySettings {
        &self.display.settings
    }

    /// The renderer.
    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    // ---- the display's life: opened (the GPU started, the screen described), given a window, given a frame, closed

    /// The GPU started (once) and the screen described at the desktop's mode; false when no GPU answers.
    pub fn open_display(&mut self) -> bool {
        self.rate = FrameRate::default();
        self.display.open()
    }

    /// The window the frames go to.
    pub fn attach_window(&mut self, window: GameWindow, full_screen: bool) {
        self.display.window = Some(window);
        self.display.settings.edit_screen(|s| s.full_screen = full_screen);
    }

    /// A black frame for a window of `window_size` (full screen: of the mode's size), with or without the depth buffer
    /// the 3D world needs; false when the display is closed. The first one with it also makes the 3D world's pipelines,
    /// while the match loads.
    pub fn make_frame(&mut self, window_size: (u32, u32), depth: bool) -> bool {
        let made = self.display.make_frame(window_size, depth);
        if let Some((gpu, targets)) = self.display.targets().filter(|(_, targets)| targets.depth.is_some()) {
            let started = Instant::now();
            let pipelines = self.renderer.prepare_pipelines(&gpu.device, &gpu.queue, targets.color_format);
            if pipelines > 0 {
                let ms = started.elapsed().as_secs_f64() * 1000.0;
                log_line(&format!("GX: {pipelines} pipelines for the 3D world made in {ms:.0} ms"));
            }
        }
        made
    }

    /// The frame and the window's swap chain released (before the window goes).
    pub fn close_display(&mut self) {
        if let Some(window) = self.display.window {
            self.presenter.forget(window);
        }
        self.display.close();
        self.renderer.effect_batches_mut().release_vertices();
    }

    // ---- the frame

    /// A scene begins; the renderer told whether it draws the 3D world. False when there is no frame to draw into.
    pub fn begin_scene(&mut self) -> bool {
        let ready = self.display.begin_scene();
        self.renderer.set_world_drawn(self.display.draws_world);
        ready
    }

    /// The 3D scene from here to [`System::finish_world`]: at the render resolution, when that is under the frame's.
    pub fn begin_world(&mut self) {
        self.display.begin_world();
    }

    /// The 3D scene is drawn: what comes next goes over it, at the frame's own resolution.
    pub fn finish_world(&mut self) {
        self.display.finish_world();
    }

    /// The scene's view rectangle, which limits the clears.
    pub fn set_view(&mut self, view: GeRectangle) {
        self.display.set_view(view);
    }

    pub fn clear_color(&mut self, rectangle: &GeRectangle, color: [f32; 3]) {
        self.display.clear_color(rectangle, color);
    }

    pub fn clear_depth(&mut self, rectangle: &GeRectangle, z: f32) {
        self.display.clear_depth(rectangle, z);
    }

    /// One of the renderer's passes at its place in the frame: `draw` gets the renderer and the frame's targets. False
    /// when there is no frame.
    pub fn draw_into_frame(&mut self, draw: &mut dyn FnMut(&mut Renderer, &FrameTargets<'_>)) -> bool {
        self.display.drawing();
        let Some((_, targets)) = self.display.targets() else { return false };
        draw(&mut self.renderer, &targets);
        true
    }

    /// The UI overlay (iced): `draw` gets the frame being built; false when there is none.
    pub fn draw_overlay(&mut self, draw: &mut dyn FnMut(&OverlayTarget<'_>)) -> bool {
        let Some((gpu, targets)) = self.display.targets() else { return false };
        targets.submit(); // iced submits its own commands, which go over the frame's
        draw(&OverlayTarget {
            adapter: &gpu.adapter,
            device: &gpu.device,
            queue: &gpu.queue,
            view: targets.color,
            format: targets.color_format,
            physical: targets.physical,
            logical: targets.logical,
        });
        true
    }

    /// The frame read back at the game's size.
    pub fn read_frame(&mut self) -> Option<FrameImage> {
        self.display.read()
    }

    /// The frame shown in the window: the capture hook sees it first (it may read the frame back).
    pub fn show(&mut self) {
        let System { display, presenter, rate, shown_size, .. } = self;
        if let Some(rate) = rate.frame(ee_base::time::current_time) {
            display.settings.edit_screen(|s| s.frames_per_second = rate);
        }
        let Some(window) = display.window else { return };
        if let Some(p) = &mut presenter.profile {
            p.lap();
        }
        if let Some(hook) = display.settings.capture_hook() {
            hook(PresentedFrame::new(&mut || {
                if let Some(p) = &mut presenter.profile {
                    p.stats.readbacks += 1;
                }
                display.read()
            }));
        }
        if let Some(p) = &mut presenter.profile {
            p.stats.hook += p.lap();
        }
        let Some((gpu, targets)) = display.targets() else { return };
        let (width, height) = window.client_size();
        let (Ok(width @ 1..), Ok(height @ 1..)) = (u32::try_from(width), u32::try_from(height)) else {
            targets.submit();
            return presenter.skipped(gpu); // minimized
        };
        if shown_size.replace(targets.logical) != Some(targets.logical) {
            log_line(&format!(
                "GX: presenting {}x{} frames into a {width}x{height} window",
                targets.logical.0, targets.logical.1
            ));
        }
        if let Some(p) = &mut presenter.profile {
            p.stats.prepare += p.lap();
        }
        targets.settle();
        let settings = &display.settings;
        let shown = presenter.present(
            gpu,
            &Present {
                window,
                client: (width, height),
                frame: targets.color,
                frame_size: targets.physical,
                commands: targets.commands,
                wait: settings.with_screen(|s| s.full_screen) != Some(true) || settings.wait_for_vsync(),
                gamma: settings.brightness(),
                frame_limit: settings.frame_limit(),
            },
        );
        if !shown {
            targets.submit();
            presenter.skipped(gpu);
        }
    }

    /// The frame ends: the renderer's stats line when one is due.
    pub fn end_frame(&mut self) -> Option<String> {
        self.display.submit(); // (a frame drawn but not shown)
        self.renderer.count_gpu(self.display.take_counts());
        self.renderer.end_frame()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_rate_is_counted_every_twelve_frames() {
        let mut rate = FrameRate::default();
        let mut run = |now: u32| (0..12).map(|_| rate.frame(|| now)).collect::<Vec<_>>();
        let first = run(500);
        assert!(first[..11].iter().all(Option::is_none));
        assert_eq!(first[11], Some(24.0));
        assert_eq!(run(700)[11], Some(60.0));
        assert_eq!(run(700)[11], Some(0.0), "no time passed");
        assert_eq!(run(699)[11], Some(12_000.0 / u32::MAX as f32), "the clock wrapped");
    }

    #[test]
    fn a_closed_display_draws_nothing() {
        let graphics = Graphics::new(crate::media::GameMedia::default());
        graphics.access(|g| {
            let all = GeRectangle { bottom: 8.0, left: 0.0, right: 8.0, top: 0.0 };
            assert!(!g.make_frame((8, 8), true));
            assert!(!g.begin_scene());
            g.set_view(all);
            g.clear_color(&all, [0.0; 3]);
            g.clear_depth(&all, 1.0);
            assert!(!g.draw_into_frame(&mut |_, _| panic!("no frame")));
            assert!(!g.draw_overlay(&mut |_| panic!("no frame")));
            assert!(g.read_frame().is_none());
            g.show();
            g.close_display();
        });
        assert!(graphics.settings().with_screen(|_| ()).is_none());
    }
}
