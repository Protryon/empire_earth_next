//! `effect_multi.rs`'s tests: the multi-effect's virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_draw::EffectQueue;
use crate::gfx::effect_record::of;
use crate::gfx::effect_state::{EeGfxEffectRecord, EffectBase, Stop};
use crate::gfx::raster::LogRaster;
use ee_base::fs::{Error, Result};
use ee_base::math::types::Ge3DPoint;
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
}

impl EffectHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.calls.push("base".into());
        Ok(())
    }
    fn queue(&mut self, queue: EffectQueue) {
        self.calls.push(format!("queue {queue:?}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Err(Error::NotFound)
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
}

impl MultiHost for Host {
    fn create_linked(&mut self, index: u32) {
        self.calls.push(format!("linked {index}"));
    }
}

fn run(op: EffectOp, r: &mut EeGfxEffectRecord, g: &EeGfxGraphicFacts, h: &mut Host) -> (OpResult, Vec<String>) {
    let x = LogRaster::default();
    let res = multi(op, of!(r, Multi), g, h);
    (res, x.calls)
}

#[test]
fn the_multi_effect_starts_its_linked_effects_through_every_entry_point() {
    for op in [
        EffectOp::Start(EffectStart::OnUnit(None)),
        EffectOp::Start(EffectStart::At(Ge3DPoint::default())),
        EffectOp::Start(EffectStart::Along(Default::default())),
    ] {
        for third in [false, true] {
            let mut h = Host::default();
            let mut r = EeGfxEffectRecord::new(GraphicKind::MULTI_EFFECT);
            let g = EeGfxGraphicFacts { has_linked3: third, has_linked1: false, ..Default::default() };
            let (res, draws) = run(op, &mut r, &g, &mut h);
            assert_eq!(res, Ok(()));
            assert!(draws.is_empty());
            let want: Vec<String> =
                if third { vec!["linked 1", "linked 2", "linked 3"] } else { vec!["linked 1", "linked 2"] }
                    .into_iter()
                    .map(String::from)
                    .collect();
            assert_eq!(h.calls, want);
            assert_eq!(r, EeGfxEffectRecord::new(GraphicKind::MULTI_EFFECT));
        }
    }
}

#[test]
fn the_multi_effect_is_never_queued_and_ends_at_its_first_step() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(GraphicKind::MULTI_EFFECT);
    let g = EeGfxGraphicFacts { has_linked3: true, ..Default::default() };
    assert_eq!(run(EffectOp::SetUp, &mut r, &g, &mut h).0, Ok(()));
    assert_eq!(run(EffectOp::Queue, &mut r, &g, &mut h).0, Err(Stop::Unseen));
    assert_eq!(run(EffectOp::Repair, &mut r, &g, &mut h), (Ok(()), vec![]));
    assert_eq!(run(EffectOp::Step, &mut r, &g, &mut h).0, Err(Stop::Ended));
    assert!(h.calls.is_empty());
    assert_eq!(r, EeGfxEffectRecord::new(GraphicKind::MULTI_EFFECT));
}
