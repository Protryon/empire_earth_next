//! `effect_confirm.rs`'s tests: the command confirmation's virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_draw::{drawn_effect, EffectQueue, TestPictures};
use crate::gfx::effect_record::{of, own, own_mut};
use crate::gfx::effect_state::{identity, EeGfxEffectRecord, EffectBase, Stop};
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::LogRaster;
use ee_base::fs::{Error, Result};
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    queue_stop: Option<Stop>,
    enemy: bool,
    goal: EeGfxConfirmGoal,
    unit: EeGfxConfirmUnit,
    frames: EeGfxFrames,
}

impl EffectHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.calls.push("base".into());
        self.queue_stop.map_or(Ok(()), Err)
    }
    fn queue(&mut self, queue: EffectQueue) {
        self.calls.push(format!("queue {queue:?}"));
    }
    fn load_media(&mut self) -> Result<()> {
        Ok(())
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
}

impl PlaceHost for Host {
    fn unit_location(&mut self) -> GeTransformation {
        self.calls.push("location".into());
        let mut t = identity();
        t.m[0][3] = 100.0;
        t
    }
}

impl FramesHost for Host {
    fn frames(&mut self, index: u32) -> EeGfxFrames {
        self.calls.push(format!("frames {index}"));
        self.frames
    }
}

impl ConfirmHost for Host {
    fn own_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Err(Error::AlreadyOpen)
    }
    fn selection_size(&mut self) -> f32 {
        self.calls.push("selection".into());
        2.0
    }
    fn confirm_enemy(&mut self) -> bool {
        self.calls.push("enemy".into());
        self.enemy
    }
    fn confirm_goal(&mut self, goal_index: u32, [x, y]: [i32; 2]) -> EeGfxConfirmGoal {
        self.calls.push(format!("goal {goal_index} {x} {y}"));
        self.goal
    }
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit {
        self.calls.push("unit".into());
        self.unit
    }
    fn terrain_z(&mut self, x: f32, y: f32) -> f32 {
        self.calls.push(format!("terrain {x} {y}"));
        7.0
    }
    fn effect_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.calls.push("base".into());
        self.queue_stop.map_or(Ok(()), Err)
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 3.0,
        start_size: 0.5,
        duration: 1000,
        speed: 0.1,
        tick_time: 100.0,
        has_unit: true,
        alpha_ref: 0.25,
        ..Default::default()
    }
}

fn host() -> Host {
    Host { frames: EeGfxFrames { start: 2, time: 40, count: 4, last: 5 }, ..Default::default() }
}

fn run(op: EffectOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> OpResult {
    confirm(op, of!(r, Confirm), g, h)
}

fn draw(r: &EeGfxEffectRecord, g: &EeGfxGraphicFacts, pictures: &TestPictures) -> Vec<String> {
    let mut x = LogRaster::default();
    drawn_effect(&mut x, r, g, pictures);
    x.calls
}

fn made(op: EffectOp, h: &mut Host) -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(GraphicKind::CONFIRMATION);
    assert_eq!(run(op, &mut r, &facts(), h), Ok(()));
    r
}

#[test]
fn a_confirmation_starts_without_size() {
    let mut h = host();
    let r = made(EffectOp::Start(EffectStart::OnUnit(None)), &mut h);
    assert!(h.calls.is_empty());
    let c = own!(r, Confirm);
    assert_eq!((c.age, c.start_size, c.end_size, c.color), (0.0, 0.0, 0.0, WHITE));
    assert_eq!(c.confirms, Some(Confirms::GatherOrOther));
    let at = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    assert_eq!(made(EffectOp::Start(EffectStart::At(at)), &mut h).base.position, at);
    assert_eq!(h.calls, ["move"]);
}

#[test]
fn the_colour_and_size_follow_the_command() {
    for (number, confirms, color, sized) in [
        (1, Some(Confirms::Attack), RED, true),
        (2, Some(Confirms::GatherOrOther), YELLOW, true),
        (3, Some(Confirms::Click), GREEN, true),
        (4, Some(Confirms::ClickUnit), YELLOW, true),
        (7, None, WHITE, false),
    ] {
        let mut h = host();
        let mut r = made(EffectOp::Start(EffectStart::OnUnit(None)), &mut h);
        let g = EeGfxGraphicFacts { int_param1: number, ..facts() };
        assert_eq!(run(EffectOp::SetUp, &mut r, &g, &mut h), Ok(()));
        let c = own!(r, Confirm);
        assert_eq!((c.confirms, c.color, r.base.bounding_radius), (confirms, color, 3.0));
        if sized {
            assert_eq!((c.start_size, c.end_size), (2.0 * 1.25 * 0.5, 2.5));
        } else {
            assert_eq!((c.start_size, c.end_size), (0.5, 3.0));
        }
        assert_eq!((c.time, c.frame, c.draw_frame), (0.0, 2, 0));
        assert_eq!(h.calls[0], "media");
        // without a unit: the start sizes
        let mut h = host();
        let mut r = made(EffectOp::Start(EffectStart::OnUnit(None)), &mut h);
        let _ = run(EffectOp::SetUp, &mut r, &EeGfxGraphicFacts { has_unit: false, ..g }, &mut h);
        assert_eq!((own!(r, Confirm).start_size, own!(r, Confirm).end_size, own!(r, Confirm).color), (0.5, 3.0, color));
        assert!(!h.calls.contains(&"selection".to_string()));
    }
    // an attack on an enemy's unit
    let mut h = Host { enemy: true, ..host() };
    let mut r = made(EffectOp::Start(EffectStart::OnUnit(None)), &mut h);
    let _ = run(EffectOp::SetUp, &mut r, &EeGfxGraphicFacts { int_param1: 4, ..facts() }, &mut h);
    assert_eq!(own!(r, Confirm).color, RED);
    assert_eq!(h.calls, ["media", "selection", "enemy", "frames 0"]);
}

#[test]
fn a_move_shows_the_units_goal() {
    for (goal, color) in [
        (EeGfxConfirmGoal::NoUnit, PINK),
        (EeGfxConfirmGoal::Blocked, RED),
        (EeGfxConfirmGoal::Forced, GREEN),
        (EeGfxConfirmGoal::Move, ORANGE),
        (EeGfxConfirmGoal::Unloading, YELLOW),
        (EeGfxConfirmGoal::Other, PINK),
    ] {
        for index in [0, 1] {
            let mut h = Host { goal, ..host() };
            let mut r = made(EffectOp::Start(EffectStart::OnUnit(None)), &mut h);
            own_mut!(r, Confirm).goal_index = index;
            r.base.position = Ge3DPoint { x: 12.75, y: -3.5, z: 0.0 };
            let _ = run(EffectOp::SetUp, &mut r, &facts(), &mut h);
            assert_eq!(own!(r, Confirm).color, color);
            assert_eq!(h.calls[1], format!("goal {index} 12 -4"));
            let sized = index == 0 && goal != EeGfxConfirmGoal::NoUnit;
            assert_eq!(own!(r, Confirm).end_size, if sized { 2.5 } else { 3.0 });
        }
    }
}

#[test]
fn the_ring_ages_follows_its_unit_and_animates() {
    let mut h = Host {
        unit: EeGfxConfirmUnit { position: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, ..Default::default() },
        ..host()
    };
    let mut r = made(EffectOp::Start(EffectStart::OnUnit(None)), &mut h);
    let g = EeGfxGraphicFacts { int_param1: 2, ..facts() };
    let _ = run(EffectOp::SetUp, &mut r, &g, &mut h);
    h.calls.clear();
    // 100 ms: 2.5 frames of 40 ms rounded to even, 2 frames, 20 ms left
    assert_eq!(run(EffectOp::Step, &mut r, &g, &mut h), Ok(()));
    assert_eq!(h.calls, ["frames 0", "unit", "move"]);
    assert_eq!((own!(r, Confirm).age, own!(r, Confirm).frame, own!(r, Confirm).time), (100.0, 4, 20.0));
    assert_eq!(r.base.position, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
    // past the last frame: ends without flag 1, back to the start with it
    assert_eq!(run(EffectOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
    assert_eq!(own!(r, Confirm).frame, 4);
    assert_eq!(run(EffectOp::Step, &mut r, &EeGfxGraphicFacts { flag1: true, ..g }, &mut h), Ok(()));
    assert_eq!(own!(r, Confirm).frame, 2);
    // a tree: an id-based spot on its tile, on the ground
    h.unit = EeGfxConfirmUnit { tree: true, id: 7, tile_size: 2, tile_x: 10, tile_y: 20, ..h.unit };
    h.calls.clear();
    let _ = run(EffectOp::Step, &mut r, &EeGfxGraphicFacts { flag1: true, ..g }, &mut h);
    // id 7: (7 % 3 - 1) x 2 x 0.125 + 1 + 10, (7 / 3 % 3 - 1) x 2 x 0.125 + 1 + 20
    assert_eq!(r.base.position, Ge3DPoint { x: 11.0, y: 21.25, z: 7.0 });
    assert_eq!(h.calls[2], "terrain 11 21.25");
    // a unit without hit points: its top point
    h.unit = EeGfxConfirmUnit {
        tree: false,
        dead_top: true,
        top: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
        scale: 2.0,
        ..h.unit
    };
    let _ = run(EffectOp::Step, &mut r, &EeGfxGraphicFacts { flag1: true, ..g }, &mut h);
    assert_eq!(r.base.position, Ge3DPoint { x: 102.0, y: 4.0, z: 3.0 });
    // a move or no unit: it stays
    h.calls.clear();
    own_mut!(r, Confirm).confirms = Some(Confirms::Move);
    let _ = run(EffectOp::Step, &mut r, &EeGfxGraphicFacts { flag1: true, ..g }, &mut h);
    assert_eq!(h.calls, ["frames 0"]);
    // past the duration
    own_mut!(r, Confirm).age = 1000.0;
    assert_eq!(run(EffectOp::Step, &mut r, &g, &mut h), Err(Stop::Ended));
}

#[test]
fn the_ring_queues_in_2_and_draws_in_pass_4() {
    let mut h = host();
    let mut r = made(EffectOp::Start(EffectStart::OnUnit(None)), &mut h);
    let g = EeGfxGraphicFacts { int_param1: 3, ..facts() };
    let _ = run(EffectOp::SetUp, &mut r, &g, &mut h);
    own_mut!(r, Confirm).age = 500.0;
    own_mut!(r, Confirm).frame = 4;
    h.calls.clear();
    h.queue_stop = Some(Stop::Unseen);
    assert_eq!(run(EffectOp::Queue, &mut r, &g, &mut h), Err(Stop::Unseen));
    assert_eq!(own!(r, Confirm).draw_age, 0.0);
    h.queue_stop = None;
    assert_eq!(run(EffectOp::Queue, &mut r, &g, &mut h), Ok(()));
    assert_eq!(h.calls, ["base", "base", "queue Terrain"]);
    let c = own!(r, Confirm);
    assert_eq!((c.draw_age, c.draw_frame, c.draw_confirms), (500.0, 4, Some(Confirms::Click)));
    let pictures = TestPictures::default();
    let calls = draw(&r, &g, &pictures);
    assert_eq!(pictures.take_asked(), ["command texture Click"]);
    assert_eq!(
        calls[..7],
        [
            "fog 0",
            "alpharef 0.25",
            "zbuffer 2",
            "blend SrcAlpha InvSrcAlpha",
            "shading 0",
            "lighting White",
            "zcompare 1"
        ]
    );
    assert!(calls.iter().any(|c| c.starts_with("frame")));
    assert_eq!(calls.last().unwrap(), "draw 1");
    // the other commands' textures; no draw at the start of its life (size 0)
    for (confirms, texture) in [(Confirms::Move, "Path"), (Confirms::Attack, "Unit")] {
        own_mut!(r, Confirm).draw_confirms = Some(confirms);
        draw(&r, &g, &pictures);
        assert_eq!(pictures.take_asked(), [format!("command texture {texture}")]);
    }
    own_mut!(r, Confirm).draw_age = 0.0;
    own_mut!(r, Confirm).start_size = 0.0;
    assert!(draw(&r, &g, &pictures).is_empty());
    assert_eq!(run(EffectOp::Rebuild, &mut r, &g, &mut h), Ok(()));
}
