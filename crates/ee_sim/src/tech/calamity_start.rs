//! The calamity classes' `Start` and `Stop` (`src/Empire Earth/Calamities/EECC*.cpp`): what each class sets up when
//! its calamity starts (the contagion helper, its effects and sound, the calamity's height and timers, the units it
//! disables or marks) and what it tears down when it stops. The decisions (which steps run, in which order, under
//! which tests) and the calamity's numbers are here; every world step is a host call ([`CalamityHost`]) the C++
//! answers: the shared ones in `EECalamityUpdate.cpp`, a class's own ([`EeCalamityOp::ClassStep`]) in its unit.
//!
//! The calamity's members travel as [`EeCalamityState`], copied in and out around every host call as for the
//! updates (`calamity_update.rs`).

// the C++'s own tests (`!(a > b)`), kept as written
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::tech::calamity_update::{
    kind, CalamityHost, EeCalamityCall, EeCalamityOp, EeCalamityParams, EeCalamityReply, EeCalamityState,
    EE_CALAMITY_EFFECT1,
};

/// [`EeCalamityParams::flags`]: the morale class counts positive morale (`EECCMorale::mPositive`).
pub const EE_CALAMITY_POSITIVE: u32 = 32;

fn call<H: CalamityHost>(h: &mut H, s: &mut EeCalamityState, op: EeCalamityOp) -> EeCalamityReply {
    h.call(s, &EeCalamityCall::new(op))
}

fn step<H: CalamityHost>(h: &mut H, s: &mut EeCalamityState, index: i32) -> EeCalamityReply {
    h.call(s, &EeCalamityCall { index, ..EeCalamityCall::new(EeCalamityOp::ClassStep) })
}

fn step_at<H: CalamityHost>(h: &mut H, s: &mut EeCalamityState, index: i32, at: [f32; 3]) -> EeCalamityReply {
    h.call(s, &EeCalamityCall { index, x: at[0], y: at[1], z: at[2], ..EeCalamityCall::new(EeCalamityOp::ClassStep) })
}

fn stop_sounds<H: CalamityHost>(h: &mut H, s: &mut EeCalamityState, secondary: bool) {
    h.call(s, &EeCalamityCall { index: 0, ..EeCalamityCall::new(EeCalamityOp::StopSound) });
    if secondary {
        h.call(s, &EeCalamityCall { index: 1, ..EeCalamityCall::new(EeCalamityOp::StopSound) });
    }
}

/// The calamity's effect destroyed if it has one (`mEffectHandle != kNoEffectHandle`), the handle cleared.
pub fn start<H: CalamityHost>(h: &mut H, s: &mut EeCalamityState, p: &EeCalamityParams) -> bool {
    let has = |f: u32| p.flags & f != 0;
    match p.class_enum {
        kind::EARTHQUAKE => {
            // CreateSourceEffect (always true): the quake's area and the source effect from the caster; its travel
            // time delays the quake (0 without a caster)
            if call(h, s, EeCalamityOp::CasterExists).ok {
                let source = step(h, s, 1);
                if source.ok && source.value == 0 {
                    s.float2 = source.x / p.quake_source_speed;
                }
            } else {
                s.float2 = 0.0;
            }
            call(h, s, EeCalamityOp::PlayClassSound);
            s.bool1 = false;
            true
        }
        kind::HURRICANE => {
            let height = p.start_size;
            h.call(s, &EeCalamityCall { x: height, ..EeCalamityCall::new(EeCalamityOp::SetHeight) });
            if has(EE_CALAMITY_EFFECT1) && call(h, s, EeCalamityOp::CasterExists).ok {
                let at = [s.target[0], s.target[1], s.target[2] + height];
                step_at(h, s, 1, at);
            }
            true
        }
        kind::VOLCANO => {
            let at = [s.target[0] - 0.5, s.target[1] - 1.5, s.target[2]];
            // the placed effect, then the highest ground under the volcano
            let maximum = step_at(h, s, 1, at).x;
            let height = maximum + p.start_size;
            h.call(s, &EeCalamityCall { x: height, ..EeCalamityCall::new(EeCalamityOp::SetHeight) });
            call(h, s, EeCalamityOp::PlayClassSound);
            true
        }
        kind::METEOR_STORM => {
            s.float1 = 100.0;
            s.float2 = 0.0;
            true
        }
        kind::SPECIAL_ATTACK | kind::SPECIAL_LOCATION => true,
        _ => false,
    }
}

/// One calamity's stop: the class's `Stop(calamity)` (before the calamity is deleted).
pub fn stop<H: CalamityHost>(h: &mut H, s: &mut EeCalamityState, p: &EeCalamityParams) {
    match p.class_enum {
        kind::EARTHQUAKE => stop_sounds(h, s, true),
        kind::HURRICANE => {
            stop_sounds(h, s, true);
            if call(h, s, EeCalamityOp::TargetExists).ok {
                call(h, s, EeCalamityOp::KillTarget);
            }
        }
        kind::VOLCANO => {
            stop_sounds(h, s, false);
            if call(h, s, EeCalamityOp::TargetExists).ok {
                call(h, s, EeCalamityOp::KillTarget);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A host that logs every call (op, index, value, x, y, z) and answers from a table (op, index).
    #[derive(Default)]
    struct Host {
        log: Vec<(EeCalamityOp, i32, i32, f32, f32, f32)>,
        answers: HashMap<(i32, i32), EeCalamityReply>,
    }

    impl Host {
        fn answer(&mut self, op: EeCalamityOp, index: i32, reply: EeCalamityReply) {
            self.answers.insert((op as i32, index), reply);
        }
        fn ops(&self) -> Vec<(EeCalamityOp, i32)> {
            self.log.iter().map(|l| (l.0, l.1)).collect()
        }
    }

    impl CalamityHost for Host {
        fn call(&mut self, _state: &mut EeCalamityState, c: &EeCalamityCall) -> EeCalamityReply {
            self.log.push((c.op, c.index, c.value, c.x, c.y, c.z));
            self.answers.get(&(c.op as i32, c.index)).copied().unwrap_or_default()
        }
    }

    fn ok() -> EeCalamityReply {
        EeCalamityReply { ok: true, ..Default::default() }
    }

    fn params(class_enum: i32, flags: u32) -> EeCalamityParams {
        EeCalamityParams { class_enum, flags, ..Default::default() }
    }

    use EeCalamityOp as Op;

    #[test]
    fn the_earthquake_waits_for_its_source_effect() {
        let p = EeCalamityParams { quake_source_speed: 4.0, ..params(kind::EARTHQUAKE, 0) };
        let mut h = Host::default();
        h.answer(Op::CasterExists, 0, ok());
        h.answer(Op::ClassStep, 1, EeCalamityReply { ok: true, x: 10.0, ..Default::default() });
        let mut s = EeCalamityState { bool1: true, ..Default::default() };
        assert!(start(&mut h, &mut s, &p));
        assert_eq!((s.float2, s.bool1), (2.5, false));
        assert_eq!(h.ops(), vec![(Op::CasterExists, 0), (Op::ClassStep, 1), (Op::PlayClassSound, 0)]);
        // a failed effect leaves the delay; no caster: no delay
        h.answer(Op::ClassStep, 1, EeCalamityReply { ok: true, value: 3, x: 10.0, ..Default::default() });
        let mut s = EeCalamityState { float2: 7.0, ..Default::default() };
        start(&mut h, &mut s, &p);
        assert_eq!(s.float2, 7.0);
        let mut s = EeCalamityState { float2: 7.0, ..Default::default() };
        assert!(start(&mut Host::default(), &mut s, &p));
        assert_eq!(s.float2, 0.0);
    }

    #[test]
    fn the_hurricane_and_the_volcano_set_their_height() {
        let p = EeCalamityParams { start_size: 2.0, ..params(kind::HURRICANE, EE_CALAMITY_EFFECT1) };
        let mut h = Host::default();
        h.answer(Op::CasterExists, 0, ok());
        let mut s = EeCalamityState { target: [1.0, 2.0, 3.0], ..Default::default() };
        assert!(start(&mut h, &mut s, &p));
        assert_eq!(h.log[0].3, 2.0);
        let effect = h.log.iter().find(|l| l.0 == Op::ClassStep).unwrap();
        assert_eq!((effect.3, effect.4, effect.5), (1.0, 2.0, 5.0));
        // no effect: only the height
        let mut h = Host::default();
        start(&mut h, &mut s, &params(kind::HURRICANE, 0));
        assert_eq!(h.ops(), vec![(Op::SetHeight, 0)]);

        let p = EeCalamityParams { start_size: 1.5, ..params(kind::VOLCANO, 0) };
        let mut h = Host::default();
        h.answer(Op::ClassStep, 1, EeCalamityReply { x: 4.0, ..Default::default() });
        let mut s = EeCalamityState { target: [10.0, 20.0, 0.5], ..Default::default() };
        assert!(start(&mut h, &mut s, &p));
        assert_eq!((h.log[0].3, h.log[0].4, h.log[0].5), (9.5, 18.5, 0.5));
        assert_eq!(h.log[1].0, Op::SetHeight);
        assert_eq!(h.log[1].3, 5.5);
        assert_eq!(h.log[2].0, Op::PlayClassSound);
    }

    #[test]
    fn the_volcano_kills_its_unit_after_stopping_sound() {
        let mut h = Host::default();
        h.answer(Op::TargetExists, 0, ok());
        stop(&mut h, &mut EeCalamityState::default(), &params(kind::VOLCANO, 0));
        assert_eq!(h.ops(), vec![(Op::StopSound, 0), (Op::TargetExists, 0), (Op::KillTarget, 0)]);
    }
}
