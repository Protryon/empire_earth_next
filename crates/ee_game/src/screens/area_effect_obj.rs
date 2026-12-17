//! Area-effect queries and capture. Simulation owns the periodic passes and templates.
#![allow(clippy::unnecessary_cast)]
// c_long and c_ulong are 32 bits on Windows, 64 on LP64

// the forwards are the FFI module's (absent from a test binary)
#![cfg_attr(test, allow(dead_code))]

use ee_sim::tech::area_effect::{AreaEffectHost, EeAreaEffectCall, EeAreaEffectReply};

use crate::screens::game_cpp::AreaCpp;
use ee_sim::tech::area_records::AreaSnapshot;

pub(crate) struct Host<'a, C: AreaCpp + ?Sized> {
    pub c: &'a mut C,
    pub owner: usize,
    pub target: usize,
}

impl<C: AreaCpp + ?Sized> AreaEffectHost for Host<'_, C> {
    fn call(&mut self, call: &EeAreaEffectCall) -> EeAreaEffectReply {
        let mut reply = EeAreaEffectReply::default();
        crate::screens::area_effect_host::host(self.c, self.owner, self.target, call, &mut reply);
        reply
    }
}

impl<'a, C: AreaCpp + ?Sized> Host<'a, C> {
    pub fn for_snapshot(c: &'a mut C, snapshot: &AreaSnapshot) -> Self {
        Self { c, owner: ee_sim::ids::AreaOwnerHandle::opt_raw(snapshot.fields.mUnit), target: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::area_effect_store::fixture;
    use crate::screens::game_cpp::Fake;
    use ee_sim::tech::area_effect::{self as ae, EeAreaEffectFields, EeAreaEffectTemplateFields};
    use ee_sim::tech::area_effect::{
        EE_AREA_EFFECT_HEALING, EE_AREA_EFFECT_MORALE, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS,
    };

    fn template(kind: i32) -> EeAreaEffectTemplateFields {
        EeAreaEffectTemplateFields {
            mKind: kind,
            mMaxLevel: 4,
            mLevel: 3,
            mRadius: 2.0,
            mMode: 4,
            ..Default::default()
        }
    }

    #[test]
    fn marking_morale_dirty_preserves_links_and_leaves_other_effects_alone() {
        let mut world = ee_sim::World::new();
        let source = fixture::template(&world, template(EE_AREA_EFFECT_MORALE_FROM_BUILDINGS));
        let fields_before =
            EeAreaEffectFields { mKind: EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, mCount: 3, ..Default::default() };
        let morale = fixture::effect(&mut world, source.clone(), fields_before);
        let healing = fixture::effect(
            &mut world,
            source,
            EeAreaEffectFields { mKind: EE_AREA_EFFECT_HEALING, ..Default::default() },
        );
        world.area_effects.mark_dirty(morale.raw());
        world.area_effects.mark_dirty(healing.raw());
        assert_eq!(world.area_effects.template_fields(morale.raw()).mKind, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS);
        assert_eq!(world.area_effects.fields(morale.raw()), EeAreaEffectFields { mDirty: true, ..fields_before });
        assert!(!world.area_effects.fields(healing.raw()).mDirty);
    }

    #[test]
    fn the_strength_of_a_kind_reads_the_records() {
        let t = template(EE_AREA_EFFECT_MORALE);
        let e = ae::init(EE_AREA_EFFECT_MORALE, 4, 0);
        let mut fake = Fake::default();
        let mut world = ee_sim::World::new();
        let template = fixture::template(&world, t);
        let effect = fixture::effect(&mut world, template, e);
        let want = ae::strength(&mut Host { c: &mut Fake::default(), owner: 0, target: 0 }, &e, &t);
        let snapshot = world.area_effects.snapshot(effect.raw());
        assert_eq!(
            ae::strength(&mut Host::for_snapshot(&mut fake, &snapshot), &snapshot.fields, &snapshot.template),
            want
        );
    }
}
