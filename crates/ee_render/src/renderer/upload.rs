//! Buffers the frame's draws read, written anew each frame. A write is appended behind the ones that commands not yet
//! submitted read (a queue write happens before the whole submit: [`super::commands`]'s first rule); after a submit
//! the buffer is filled from its beginning again, which the queue orders after the submitted draws.

use super::targets::FrameTargets;

/// A buffer of one use, filled in pieces.
pub struct UploadBuffer {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: Option<wgpu::Buffer>,
    /// the bytes written since submit `submits`
    used: u64,
    submits: u64,
    /// what the device wants a binding's offset to be a multiple of (0: not asked yet)
    alignment: u64,
}

/// Bytes written: a range of a buffer.
#[derive(Clone, Debug)]
pub struct Upload {
    pub buffer: wgpu::Buffer,
    pub offset: u64,
    pub size: u64,
}

impl Upload {
    pub fn binding(&self) -> wgpu::BindingResource<'_> {
        self.binding_of(self.size)
    }

    /// The first `size` bytes (a dynamic offset moves the binding on).
    pub fn binding_of(&self, size: u64) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.buffer,
            offset: self.offset,
            size: wgpu::BufferSize::new(size),
        })
    }

    pub fn slice(&self) -> wgpu::BufferSlice<'_> {
        self.buffer.slice(self.offset..self.offset + self.size)
    }
}

impl UploadBuffer {
    pub const fn new(label: &'static str, usage: wgpu::BufferUsages) -> UploadBuffer {
        UploadBuffer { label, usage, buffer: None, used: 0, submits: 0, alignment: 0 }
    }

    /// What a binding's offset in the buffer is a multiple of.
    pub fn alignment(&mut self, device: &wgpu::Device) -> u64 {
        if self.alignment == 0 {
            let limits = device.limits();
            let align = limits.min_uniform_buffer_offset_alignment.max(limits.min_storage_buffer_offset_alignment);
            self.alignment = u64::from(align);
        }
        self.alignment
    }

    /// Writes `bytes` (a multiple of 4, not empty) where nothing recorded reads; the range, and whether a new buffer
    /// was made for it (at least twice the last one's size, which lives on while recorded draws read it).
    pub fn write(&mut self, targets: &FrameTargets<'_>, bytes: &[u8]) -> (Upload, bool) {
        let submits = targets.commands.submits();
        if self.submits != submits {
            (self.used, self.submits) = (0, submits);
        }
        let size = bytes.len() as u64;
        let mut offset = self.used.next_multiple_of(self.alignment(targets.device));
        let capacity = self.buffer.as_ref().map_or(0, wgpu::Buffer::size);
        let grows = offset + size > capacity;
        if grows {
            offset = 0;
            self.buffer = None;
        }
        let buffer = self.buffer.get_or_insert_with(|| {
            targets.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: size.max(capacity * 2),
                usage: self.usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        targets.commands.write(buffer, offset, bytes);
        self.used = offset + size;
        (Upload { buffer: buffer.clone(), offset, size }, grows)
    }

    /// The buffer given back.
    pub fn release(&mut self) {
        (self.buffer, self.used) = (None, 0);
    }
}
