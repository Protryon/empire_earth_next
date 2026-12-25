//! The frame's commands: one command encoder and, in it, as few render passes as the order of the draws allows. This
//! is the only place that begins a render pass on the frame's targets.
//!
//! A tile-based GPU (Apple's, most integrated ones) loads a pass's targets into tile memory and stores them again at
//! its end. So the world's draws, whoever makes them, all go into one open pass ([`FrameTargets::draw`]), and what is
//! drawn over the finished world goes into one without the depth buffer ([`FrameTargets::draw_over`]). The commands
//! are submitted when something outside needs the frame: the interface (iced submits its own), a read-back, the present,
//! the frame's end.
//!
//! The rules that make one pass out of many:
//! - A queue write (`write_buffer`, `write_texture`) happens before the whole submit it precedes, not at its place
//!   between the draws. No region that a draw of this submit reads may be written again before the submit:
//!   [`super::upload::UploadBuffer`] appends, and starts over only after a submit ([`FrameCommands::submits`]).
//! - The colour stays from frame to frame: the interface's bars and the letterbox are only drawn again when they change.
//!   A pass loads it, but for a frame that begins with a clear of all of it.
//! - A pass ends when the next draw has other targets: a 3D scene at its own resolution ([`super::display`]) is a pass
//!   on its own textures, before the frame's.
//! - The depth lives inside a pass: it begins far away (1) everywhere and is dropped at the end. The null 3D device
//!   (`EE_GX_NULL3D`) keeps it instead ([`FrameCommands::keep_depth`]): it draws in-world 2D in frames that clear
//!   nothing, over an earlier frame's depth.

use std::cell::{Cell, RefCell};
use std::ops::Range;

use super::targets::FrameTargets;

/// Render passes begun and queue submits made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuCounts {
    pub passes: u64,
    pub submits: u64,
}

/// What a render pass draws into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attachments {
    /// the colour, and the depth of a frame that has one
    World,
    /// the colour alone
    Color,
}

/// A buffer's bound range.
#[derive(PartialEq)]
struct BoundBuffer {
    buffer: wgpu::Buffer,
    offset: u64,
    size: wgpu::BufferSize,
}

impl BoundBuffer {
    /// Binds `slice` in `slot`; whether it was not bound already.
    fn change(slot: &mut Option<BoundBuffer>, slice: &wgpu::BufferSlice<'_>) -> bool {
        let (buffer, offset, size) = (slice.buffer(), slice.offset(), slice.size());
        let bound = slot.as_ref().is_some_and(|b| (b.offset, b.size) == (offset, size) && b.buffer == *buffer);
        if !bound {
            *slot = Some(BoundBuffer { buffer: buffer.clone(), offset, size });
        }
        !bound
    }
}

/// The vertex buffers a pipeline here reads at most.
const VERTEX_SLOTS: usize = 2;

/// A render pass that leaves out the calls setting what is already set: each one costs when it is recorded, when the
/// pass is encoded and in the driver. (wgpu itself leaves out a pipeline or bind group set again, not the others.)
pub struct FramePass {
    pass: wgpu::RenderPass<'static>,
    /// x, y, width, height, near, far
    viewport: Option<[f32; 6]>,
    scissor: Option<[u32; 4]>,
    vertices: [Option<BoundBuffer>; VERTEX_SLOTS],
    indices: (Option<BoundBuffer>, wgpu::IndexFormat),
}

impl FramePass {
    fn new(pass: wgpu::RenderPass<'static>) -> FramePass {
        FramePass {
            pass,
            viewport: None,
            scissor: None,
            vertices: [const { None }; VERTEX_SLOTS],
            indices: (None, wgpu::IndexFormat::Uint16),
        }
    }

    pub fn set_viewport(&mut self, x: f32, y: f32, w: f32, h: f32, near: f32, far: f32) {
        if self.viewport.replace([x, y, w, h, near, far]) != Some([x, y, w, h, near, far]) {
            self.pass.set_viewport(x, y, w, h, near, far);
        }
    }

    /// `rect`: left, top, width and height.
    pub fn set_scissor_rect(&mut self, rect: [u32; 4]) {
        if self.scissor.replace(rect) != Some(rect) {
            let [x, y, w, h] = rect;
            self.pass.set_scissor_rect(x, y, w, h);
        }
    }

    pub fn set_vertex_buffer(&mut self, slot: usize, slice: wgpu::BufferSlice<'_>) {
        if BoundBuffer::change(&mut self.vertices[slot], &slice) {
            self.pass.set_vertex_buffer(slot as u32, slice);
        }
    }

    pub fn set_index_buffer(&mut self, slice: wgpu::BufferSlice<'_>, format: wgpu::IndexFormat) {
        let (bound, last) = &mut self.indices;
        let changed = BoundBuffer::change(bound, &slice);
        if std::mem::replace(last, format) != format || changed {
            self.pass.set_index_buffer(slice, format);
        }
    }

    pub fn set_pipeline(&mut self, pipeline: &wgpu::RenderPipeline) {
        self.pass.set_pipeline(pipeline);
    }

    pub fn set_bind_group(&mut self, index: u32, group: &wgpu::BindGroup, offsets: &[u32]) {
        self.pass.set_bind_group(index, group, offsets);
    }

    pub fn set_blend_constant(&mut self, color: wgpu::Color) {
        self.pass.set_blend_constant(color);
    }

    pub fn draw(&mut self, vertices: Range<u32>, instances: Range<u32>) {
        self.pass.draw(vertices, instances);
    }

    pub fn draw_indexed(&mut self, indices: Range<u32>, base_vertex: i32, instances: Range<u32>) {
        self.pass.draw_indexed(indices, base_vertex, instances);
    }
}

/// The pass being recorded.
struct OpenPass {
    attachments: Attachments,
    /// the colour it draws into
    color: wgpu::TextureView,
    pass: FramePass,
    /// the depth is 1 everywhere: the pass began so, and nothing was drawn since
    depth_is_far: bool,
}

impl OpenPass {
    fn is_on(&self, targets: &FrameTargets<'_>, attachments: Attachments) -> bool {
        self.attachments == attachments && self.color == *targets.color
    }
}

/// Bytes for a buffer, written at the submit.
struct StagedWrite {
    buffer: wgpu::Buffer,
    offset: u64,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Recording {
    /// (dropped before the encoder: a pass ends when it is dropped)
    open: Option<OpenPass>,
    encoder: Option<wgpu::CommandEncoder>,
    /// commands recorded elsewhere, submitted before the encoder's
    before: Vec<wgpu::CommandBuffer>,
    /// whole targets cleared to a colour, with no pass begun on them since
    clears: Vec<(wgpu::TextureView, wgpu::Color)>,
    /// the uploads since the last submit
    writes: Vec<StagedWrite>,
    /// the memory of written ones
    spare: Vec<Vec<u8>>,
}

impl Recording {
    fn stage(&mut self, buffer: &wgpu::Buffer, offset: u64, bytes: &[u8]) {
        let behind = |w: &StagedWrite| w.buffer == *buffer && w.offset + w.bytes.len() as u64 <= offset;
        match self.writes.iter_mut().rev().find(|w| behind(w)) {
            Some(write) => {
                write.bytes.resize((offset - write.offset) as usize, 0);
                write.bytes.extend_from_slice(bytes);
            }
            None => {
                let mut memory = self.spare.pop().unwrap_or_default();
                memory.extend_from_slice(bytes);
                self.writes.push(StagedWrite { buffer: buffer.clone(), offset, bytes: memory });
            }
        }
    }

    fn write_staged(&mut self, queue: &wgpu::Queue) {
        for StagedWrite { buffer, offset, mut bytes } in self.writes.drain(..) {
            queue.write_buffer(&buffer, offset, &bytes);
            bytes.clear();
            self.spare.push(bytes);
        }
    }
}

/// The frame's commands.
pub struct FrameCommands {
    recording: RefCell<Recording>,
    keep_depth: Cell<bool>,
    submits: Cell<u64>,
    counts: Cell<GpuCounts>,
    /// every draw a pass and a submit of its own, the depth kept: a test reads the targets after each
    immediate: bool,
}

impl Default for FrameCommands {
    /// The depth is kept until someone says otherwise.
    fn default() -> FrameCommands {
        FrameCommands {
            recording: RefCell::default(),
            keep_depth: Cell::new(true),
            submits: Cell::default(),
            counts: Cell::default(),
            immediate: false,
        }
    }
}

impl FrameCommands {
    #[cfg(test)]
    pub(crate) fn immediate() -> FrameCommands {
        FrameCommands { immediate: true, ..FrameCommands::default() }
    }

    /// Whether the passes begun from here on keep the depth for the next (the module's rules).
    pub(crate) fn keep_depth(&self, keep: bool) {
        self.keep_depth.set(keep);
    }

    /// The submits so far: what was written before the last one may be written again.
    pub(crate) fn submits(&self) -> u64 {
        self.submits.get()
    }

    fn count(&self, passes: u64, submits: u64) {
        let counts = self.counts.get();
        self.counts.set(GpuCounts { passes: counts.passes + passes, submits: counts.submits + submits });
    }

    /// The render passes and submits since the last call.
    pub fn take_counts(&self) -> GpuCounts {
        self.counts.take()
    }

    /// Commands with one render pass on a target of their own, submitted before the frame's.
    pub(crate) fn before(&self, queue: &wgpu::Queue, encoder: wgpu::CommandEncoder) {
        self.count(1, 0);
        self.recording.borrow_mut().before.push(encoder.finish());
        if self.immediate {
            self.submit(queue);
        }
    }

    /// One render pass that `record` begins on a target of its own (the window's image), after all the frame's.
    pub(crate) fn encode(&self, device: &wgpu::Device, record: impl FnOnce(&mut wgpu::CommandEncoder)) {
        let mut recording = self.recording.borrow_mut();
        recording.open = None;
        record(recording.encoder.get_or_insert_with(|| encoder(device)));
        self.count(1, 0);
    }

    /// Writes `bytes` at `offset` of `buffer` before the next submit. A queue write takes a buffer of its own for its
    /// bytes, so the writes of a submit that follow one another in a buffer ([`super::upload::UploadBuffer`]'s) are
    /// made as one; the gaps between them are zeroed.
    pub(crate) fn write(&self, buffer: &wgpu::Buffer, offset: u64, bytes: &[u8]) {
        self.recording.borrow_mut().stage(buffer, offset, bytes);
    }

    /// Ends the open pass and submits what was recorded; None when nothing was.
    pub(crate) fn submit(&self, queue: &wgpu::Queue) -> Option<wgpu::SubmissionIndex> {
        let mut recording = self.recording.borrow_mut();
        recording.open = None;
        recording.clears.clear(); // (one of a target nothing was drawn into)
        let own = recording.encoder.take().map(wgpu::CommandEncoder::finish);
        if own.is_none() && recording.before.is_empty() {
            return None;
        }
        recording.write_staged(queue);
        let submission = queue.submit(recording.before.drain(..).chain(own));
        self.submits.set(self.submits.get() + 1);
        self.count(0, 1);
        Some(submission)
    }
}

fn encoder(device: &wgpu::Device) -> wgpu::CommandEncoder {
    device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") })
}

impl FrameTargets<'_> {
    /// Records `draw` into the world's pass: the frame's colour and its depth (when it has one: a pipeline's
    /// depth state must say the same). The viewport and the scissor are the whole target; `draw` sets everything else.
    pub fn draw(&self, draw: impl FnOnce(&mut FramePass)) {
        self.record(Attachments::World, |open| {
            open.depth_is_far = false;
            draw(&mut open.pass);
        });
    }

    /// Records `draw` into a pass over the frame's colour alone: what goes over the finished frame.
    pub fn draw_over(&self, draw: impl FnOnce(&mut FramePass)) {
        self.record(Attachments::Color, |open| draw(&mut open.pass));
    }

    fn record(&self, attachments: Attachments, draw: impl FnOnce(&mut OpenPass)) {
        let commands = self.commands;
        {
            let mut recording = commands.recording.borrow_mut();
            if !recording.open.as_ref().is_some_and(|open| open.is_on(self, attachments)) {
                recording.open = None; // (ends the last pass: the encoder is locked while one is open)
                self.begin(&mut recording, attachments);
            }
            let open = recording.open.as_mut().expect("begun");
            let (width, height) = self.physical;
            open.pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
            open.pass.set_scissor_rect([0, 0, width, height]);
            draw(open);
        }
        if commands.immediate {
            commands.submit(self.queue);
        }
    }

    fn begin(&self, recording: &mut Recording, attachments: Attachments) {
        let keep_depth = self.commands.keep_depth.get();
        let clear = recording.clears.iter().position(|(view, _)| view == self.color);
        let load = clear.map_or(wgpu::LoadOp::Load, |i| wgpu::LoadOp::Clear(recording.clears.remove(i).1));
        let depth = self.depth.filter(|_| attachments == Attachments::World);
        let depth_ops = if keep_depth {
            wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }
        } else {
            wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }
        };
        let pass = recording
            .encoder
            .get_or_insert_with(|| encoder(self.device))
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if attachments == Attachments::World { "world" } else { "over the frame" }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(depth_ops),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            })
            .forget_lifetime();
        recording.open = Some(OpenPass {
            attachments,
            color: self.color.clone(),
            pass: FramePass::new(pass),
            depth_is_far: !keep_depth,
        });
        self.commands.count(1, 0);
    }

    /// The whole frame cleared to `color` by the next pass's beginning; false when a pass is open (the clear is then
    /// the caller's to draw).
    pub(crate) fn clear_frame(&self, color: wgpu::Color) -> bool {
        let mut recording = self.commands.recording.borrow_mut();
        let free = recording.open.is_none();
        if free {
            recording.clears.retain(|(view, _)| view != self.color);
            recording.clears.push((self.color.clone(), color));
        }
        free
    }

    /// Whether the next world draw finds the depth 1 everywhere, with no clear.
    pub(crate) fn depth_is_far(&self) -> bool {
        match &self.commands.recording.borrow().open {
            Some(open) if open.is_on(self, Attachments::World) => open.depth_is_far,
            _ => !self.commands.keep_depth.get(),
        }
    }

    /// A clear of the frame that nothing was drawn over made now, by a pass of its own.
    pub(crate) fn settle(&self) {
        let cleared = self.commands.recording.borrow().clears.iter().any(|(view, _)| view == self.color);
        if cleared {
            self.draw_over(|_| {});
        }
    }

    /// Submits the frame so far: the targets are ready for what reads or draws into them next.
    pub fn submit(&self) {
        self.settle();
        self.commands.submit(self.queue);
    }
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
