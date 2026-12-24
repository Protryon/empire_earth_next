//! The frame's commands on the fallback adapter: many flushes in one pass give the picture of a pass and a submit
//! each, and the counts, the uploads and the clears are what the module says.

use crate::gestate::{CompareFunction, CullMode};
use crate::renderer::capture;
use crate::renderer::commands::{BoundBuffer, FrameCommands, GpuCounts, Recording};
use crate::renderer::effect_pass::EffectPass;
use crate::renderer::effects::{EffectBatchKind, EffectDraws, EffectVertex};
use crate::renderer::model_pass::ModelPass;
use crate::renderer::models::{
    AddressMode, Blend, Depth, Lighting, MeshData, MeshKey, MeshTable, ModelDraws, ModelPiece, ModelState, ModelVertex,
    StageOp,
};
use crate::renderer::sky_tests::{clear_depth, pixel};
use crate::renderer::targets::FrameTargets;
use crate::renderer::terrain::TerrainSampler;
use crate::renderer::test_gpu::{self, TestGpu};
use crate::renderer::textures::TextureLibrary;
use crate::renderer::upload::UploadBuffer;

const IDENTITY: [[f32; 4]; 4] =
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
const SIZE: u32 = 16;
const BLUE: [u8; 4] = [255, 0, 0, 255]; // BGRA
const RED: wgpu::Color = wgpu::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };

/// A blue frame with the depth far away, given to `draw`; the pixels after it.
fn frame(gpu: &TestGpu, commands: &FrameCommands, draw: impl FnOnce(&FrameTargets<'_>)) -> Vec<u8> {
    let (color, depth) = test_gpu::target(gpu, (SIZE, SIZE));
    let (color_view, depth_view) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));
    test_gpu::fill(gpu, &color, BLUE);
    clear_depth(gpu, &depth_view, 1.0);
    let targets = FrameTargets {
        device: &gpu.device,
        queue: &gpu.queue,
        color: &color_view,
        color_format: color.format(),
        depth: Some(&depth_view),
        physical: (SIZE, SIZE),
        logical: (SIZE, SIZE),
        commands,
    };
    draw(&targets);
    targets.submit();
    capture::read_texture(&gpu.device, &gpu.queue, &color).expect("a read-back")
}

fn unit_square() -> MeshData {
    let corner =
        |x: f32, y: f32| ModelVertex { position: [x, y, 0.0], normal: [0.0, 0.0, 1.0], color: 0xffff_ffff, uv: [x, y] };
    MeshData {
        vertex_count: 4,
        frame_count: 1,
        vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0)],
        indices: vec![0, 1, 2, 1, 3, 2],
        lods: std::iter::once(0..6).collect(),
    }
}

/// One flush of the models: a square of `size` at `at` (0..1 over the target), at a depth, in a colour.
fn square(meshes: &mut MeshTable, at: [f32; 2], size: f32, depth: f32, color: [f32; 4]) -> ModelDraws {
    let mesh = meshes.id(MeshKey::default(), unit_square);
    let mut draws = ModelDraws {
        camera_inverse: IDENTITY,
        camera_to_clip: [[2.0, 0.0, 0.0, -1.0], [0.0, 2.0, 0.0, -1.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
        viewport: [0, 0, SIZE, SIZE],
        ..ModelDraws::default()
    };
    let state = draws.state(ModelState {
        lighting: Some(Lighting { ambient: [1.0; 3], lights: Vec::new() }),
        ..ModelState::default()
    });
    draws.pieces = vec![ModelPiece {
        mesh,
        indices: 0..6,
        vertex_start: 0,
        frame: 0,
        next_frame: 0,
        fraction: 0.0,
        world: [[size, 0.0, 0.0, at[0]], [0.0, size, 0.0, at[1]], [0.0, 0.0, 1.0, depth], IDENTITY[3]],
        texture: None,
        diffuse: color,
        ambient: [color[0], color[1], color[2]],
        specular: [0.0; 3],
        specular_power: 0.0,
        state,
        mip_map_bias: 0.0,
        address_mode: AddressMode::Wrap,
        color_mode: StageOp::Modulate,
        alpha_mode: StageOp::Modulate,
    }];
    draws
}

/// One batch of the effects: a quad over a part of the target, blended half and half.
fn smoke(x0: f32, x1: f32, depth: f32, argb: u32) -> EffectDraws {
    let mut draws = EffectDraws::default();
    draws.models.camera_inverse = IDENTITY;
    draws.models.camera_to_clip = IDENTITY;
    draws.models.viewport = [0, 0, SIZE, SIZE];
    let corner = |x, y| EffectVertex { position: [x, y, depth], color: argb, uv: [0.0, 0.0] };
    draws.push_quad_batch(
        EffectBatchKind::GroundBlended,
        &[corner(x0, -1.0), corner(x1, -1.0), corner(x1, 1.0), corner(x0, 1.0)],
        None,
        ModelState {
            lighting: Some(Lighting { ambient: [1.0; 3], lights: Vec::new() }),
            vertex_color: true,
            fog: None,
            blend: Blend::Alpha,
            depth: Depth { test: Some(CompareFunction::LessEqual), write: false, range: (0.0, 1.0) },
            alpha_test: None,
            culling: CullMode::None,
            color_key: false,
            specular: false,
        },
        0.0,
        AddressMode::Wrap,
        StageOp::Modulate,
        StageOp::Modulate,
    );
    draws
}

/// Models, effects and models again, each flush with other contents (more of them than the first buffers hold), and
/// a half transparent quad behind and one before the last square.
fn world(targets: &FrameTargets<'_>) {
    let (mut models, mut effects) = (ModelPass::default(), EffectPass::default());
    let (mut meshes, textures) = (MeshTable::default(), TextureLibrary::default());
    let sampler = TerrainSampler::default();
    for i in 0..6 {
        let at = i as f32 / 8.0;
        let color = [at, 1.0 - at, 0.5, 1.0];
        let draws = square(&mut meshes, [at, at], 0.4, 0.8 - at / 2.0, color);
        assert_eq!(models.draw(&draws, sampler, &mut meshes, &textures, targets), 1);
        let quad = smoke(at - 0.5, at + 0.5, 0.7 - at / 3.0, 0x80ff_0000 | i << 5);
        assert_eq!(effects.draw_batches(&quad, &[0], &textures, targets), 1);
    }
    // two pieces in one flush, behind and before what is there: the depth is one for all
    let mut last = square(&mut meshes, [0.0, 0.0], 1.0, 0.75, [1.0, 1.0, 0.0, 1.0]);
    last.pieces.extend(square(&mut meshes, [0.6, 0.1], 0.3, 0.05, [0.0, 1.0, 1.0, 1.0]).pieces);
    models.draw(&last, sampler, &mut meshes, &textures, targets);
}

#[test]
fn many_flushes_in_one_pass_give_the_picture_of_a_pass_each() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let apart = FrameCommands::immediate();
    let expected = frame(&gpu, &apart, world);
    let counts = apart.take_counts();
    assert!(counts.passes >= 13 && counts.submits >= 13, "a pass and a submit for each flush: {counts:?}");

    for keep_depth in [true, false] {
        let shared = FrameCommands::default();
        shared.keep_depth(keep_depth);
        // (twice: the second frame fills buffers from their beginnings again)
        for _ in 0..2 {
            let pixels = frame(&gpu, &shared, world);
            assert_eq!(shared.take_counts(), GpuCounts { passes: 1, submits: 1 });
            assert_eq!(pixels, expected, "the same picture (the depth kept: {keep_depth})");
        }
    }
    assert_ne!(pixel(&expected, SIZE, 11, 11), pixel(&expected, SIZE, 1, 1), "something was drawn");
}

#[test]
fn an_upload_is_appended_until_a_submit() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let commands = FrameCommands::default();
    frame(&gpu, &commands, |targets| {
        let mut buffer = UploadBuffer::new("test", wgpu::BufferUsages::UNIFORM);
        let (first, grew) = buffer.write(targets, &[1; 1024]);
        assert!(grew && first.offset == 0);
        let (second, grew) = buffer.write(targets, &[2; 16]);
        assert!(grew && second.offset == 0 && second.buffer != first.buffer, "no room behind: a new buffer");
        assert_eq!(second.buffer.size(), 2048, "twice the size");
        let (third, grew) = buffer.write(targets, &[3; 16]);
        assert!(!grew && third.buffer == second.buffer);
        assert_eq!(third.offset, 256, "behind, aligned for a binding");

        targets.submit();
        assert_eq!(buffer.write(targets, &[4; 16]).0.offset, 512, "nothing was recorded: no submit");
        targets.draw(|_| {});
        targets.submit();
        let (after, grew) = buffer.write(targets, &[5; 16]);
        assert!(!grew && after.offset == 0 && after.buffer == second.buffer, "from the beginning after a submit");
    });
}

#[test]
fn a_clear_of_the_whole_frame_begins_the_next_pass_or_is_settled() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let red = [0, 0, 255, 255];
    let commands = FrameCommands::default();
    let pixels = frame(&gpu, &commands, |targets| {
        assert!(targets.clear_frame(RED));
        targets.draw(|_| {});
        assert!(!targets.clear_frame(wgpu::Color::GREEN), "a pass is open: the clear is the caller's to draw");
    });
    assert_eq!(pixel(&pixels, SIZE, 8, 8), red);
    assert_eq!(commands.take_counts(), GpuCounts { passes: 1, submits: 1 }, "the pass's own beginning");

    let pixels = frame(&gpu, &commands, |targets| assert!(targets.clear_frame(RED)));
    assert_eq!(pixel(&pixels, SIZE, 8, 8), red, "nothing drawn over it");
    assert_eq!(commands.take_counts(), GpuCounts { passes: 1, submits: 1 });

    let pixels = frame(&gpu, &commands, |targets| targets.draw(|_| {}));
    assert_eq!(pixel(&pixels, SIZE, 8, 8), BLUE, "without one the last picture stays");
    commands.take_counts();
    frame(&gpu, &commands, |_| {});
    assert_eq!(commands.take_counts(), GpuCounts::default(), "nothing recorded: nothing submitted");
}

#[test]
fn the_depth_is_far_only_at_a_pass_s_beginning_and_not_when_it_is_kept() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let commands = FrameCommands::default();
    commands.keep_depth(false);
    frame(&gpu, &commands, |targets| {
        assert!(targets.depth_is_far(), "the next pass clears it");
        targets.draw(|_| {});
        assert!(!targets.depth_is_far(), "drawn into");
        targets.draw_over(|_| {});
        assert!(targets.depth_is_far(), "dropped with the world's pass");
    });
    assert_eq!(commands.take_counts(), GpuCounts { passes: 2, submits: 1 });
    commands.keep_depth(true);
    frame(&gpu, &commands, |targets| assert!(!targets.depth_is_far(), "an earlier frame's"));
}

#[test]
fn uploads_that_follow_one_another_in_a_buffer_are_one_write() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let buffer = |size| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        })
    };
    let (a, b) = (buffer(64), buffer(64));
    let mut recording = Recording::default();
    recording.stage(&a, 0, &[1; 4]);
    recording.stage(&b, 8, &[2; 4]);
    recording.stage(&a, 8, &[3; 4]);
    recording.stage(&b, 0, &[4; 4]);
    let writes: Vec<_> = recording.writes.iter().map(|w| (w.buffer == a, w.offset, w.bytes.clone())).collect();
    let joined = vec![1, 1, 1, 1, 0, 0, 0, 0, 3, 3, 3, 3];
    assert_eq!(writes, [(true, 0, joined), (false, 8, vec![2; 4]), (false, 0, vec![4; 4])], "never over one before it");
    recording.write_staged(&gpu.queue);
    assert!(recording.writes.is_empty());
    recording.stage(&a, 4, &[5; 4]);
    assert_eq!(recording.writes[0].bytes, [5; 4], "reused memory begins empty");
}

#[test]
fn a_buffer_is_bound_again_when_it_or_its_range_changes() {
    let Some(gpu) = test_gpu::fallback() else { return };
    let buffer = || {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 64,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        })
    };
    let (a, b) = (buffer(), buffer());
    let mut bound = None;
    let mut change = |slice| BoundBuffer::change(&mut bound, &slice);
    assert!(change(a.slice(..)), "nothing was bound");
    assert!(!change(a.slice(..)));
    assert!(change(a.slice(4..)), "another offset");
    assert!(change(a.slice(4..8)), "another size");
    assert!(change(b.slice(4..8)), "another buffer");
    assert!(!change(b.slice(4..8)));
}
