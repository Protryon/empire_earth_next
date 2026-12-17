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
    use ee_sim::tech::area_records::AreaRecords;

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
        let records = std::sync::Arc::new(AreaRecords::default());
        let source = fixture::template(&records, template(EE_AREA_EFFECT_MORALE_FROM_BUILDINGS));
        let fields_before =
            EeAreaEffectFields { mKind: EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, mCount: 3, ..Default::default() };
        let morale = fixture::effect(&records, source.clone(), fields_before);
        let healing = fixture::effect(
            &records,
            source,
            EeAreaEffectFields { mKind: EE_AREA_EFFECT_HEALING, ..Default::default() },
        );
        records.mark_dirty(morale.id);
        records.mark_dirty(healing.id);
        assert_eq!(records.template_fields(morale.id).mKind, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS);
        assert_eq!(records.fields(morale.id), EeAreaEffectFields { mDirty: true, ..fields_before });
        assert!(!records.fields(healing.id).mDirty);
    }

    #[test]
    fn the_strength_of_a_kind_reads_the_records() {
        let t = template(EE_AREA_EFFECT_MORALE);
        let e = ae::init(EE_AREA_EFFECT_MORALE, 4, 0);
        let mut fake = Fake::default();
        let records = std::sync::Arc::new(AreaRecords::default());
        let template = fixture::template(&records, t);
        let effect = fixture::effect(&records, template, e);
        let want = ae::strength(&mut Host { c: &mut Fake::default(), owner: 0, target: 0 }, &e, &t);
        let snapshot = records.snapshot(effect.id);
        assert_eq!(
            ae::strength(&mut Host::for_snapshot(&mut fake, &snapshot), &snapshot.fields, &snapshot.template),
            want
        );
    }
}
