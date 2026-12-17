//! Area-effect queries and capture. Simulation owns the periodic passes and templates.
#![allow(clippy::unnecessary_cast)]
// c_long and c_ulong are 32 bits on Windows, 64 on LP64

// the forwards are the FFI module's (absent from a test binary)
#![cfg_attr(test, allow(dead_code))]

use ee_sim::tech::area_effect::{
    self as ae, AreaEffectHost, EeAreaEffectCall, EeAreaEffectFields, EeAreaEffectReply, EeAreaEffectTemplateFields,
};

use crate::screens::game_cpp::AreaCpp;
use ee_sim::tech::area_records::AreaRecords;

/// The world calls of one slot: `effect` the `EEAreaEffect*` (0 for a template's test), `target` the
/// `EEComplexUnit*` it was given (0 for none).
pub(crate) struct Host<'a, C: AreaCpp + ?Sized> {
    pub c: &'a mut C,
    pub effect: usize,
    pub target: usize,
}

impl<C: AreaCpp + ?Sized> AreaEffectHost for Host<'_, C> {
    fn call(&mut self, call: &EeAreaEffectCall) -> EeAreaEffectReply {
        let mut reply = EeAreaEffectReply::default();
        crate::screens::area_effect_host::host(self.c, self.effect, self.target, call, &mut reply);
        reply
    }
}

/// The effect's numbers (a copy).
pub(crate) fn fields(records: &AreaRecords, effect: usize) -> EeAreaEffectFields {
    records.effects.read(effect, |e| e.fields)
}

/// The effect's template's numbers.
fn template_of<C: AreaCpp + ?Sized>(c: &mut C, effect: usize) -> EeAreaEffectTemplateFields {
    c.records().template_fields(effect)
}

/// `GetStrength`.
pub(crate) fn strength<C: AreaCpp + ?Sized>(c: &mut C, effect: usize) -> i32 {
    let snapshot = c.records().snapshot(effect);
    ae::strength(&mut Host { c, effect, target: 0 }, &snapshot.fields, &snapshot.template)
}

/// `GetRadius`.
pub(crate) fn radius<C: AreaCpp + ?Sized>(c: &mut C, effect: usize) -> f32 {
    let t = template_of(c, effect);
    ae::radius(&mut Host { c, effect, target: 0 }, &t)
}

/// `GetScale`.
pub(crate) fn scale<C: AreaCpp + ?Sized>(c: &mut C, effect: usize) -> f32 {
    ae::scale(&mut Host { c, effect, target: 0 })
}

/// `Modify(kind, value, out)`: the modified value, None when the kind leaves it.
pub(crate) fn modify<C: AreaCpp + ?Sized>(c: &mut C, effect: usize, kind: i32, value: i32) -> Option<i32> {
    let snapshot = c.records().snapshot(effect);
    ae::modify(&mut Host { c, effect, target: 0 }, &snapshot.fields, &snapshot.template, kind, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::area_effect_store::fixture;
    use crate::screens::game_cpp::Fake;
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
        let fake = Fake::default();
        let source = fixture::template(&fake.areas, template(EE_AREA_EFFECT_MORALE_FROM_BUILDINGS));
        let fields_before =
            EeAreaEffectFields { mKind: EE_AREA_EFFECT_MORALE_FROM_BUILDINGS, mCount: 3, ..Default::default() };
        let morale = fixture::effect(&fake.areas, source.clone(), fields_before);
        let healing = fixture::effect(
            &fake.areas,
            source,
            EeAreaEffectFields { mKind: EE_AREA_EFFECT_HEALING, ..Default::default() },
        );
        fake.areas.mark_dirty(morale.id);
        fake.areas.mark_dirty(healing.id);
        assert_eq!(fake.areas.template_fields(morale.id).mKind, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS);
        assert_eq!(fields(&fake.areas, morale.id), EeAreaEffectFields { mDirty: true, ..fields_before });
        assert!(!fields(&fake.areas, healing.id).mDirty);
    }

    #[test]
    fn the_strength_of_a_kind_reads_the_records() {
        let t = template(EE_AREA_EFFECT_MORALE);
        let e = ae::init(EE_AREA_EFFECT_MORALE, 4, 0);
        let mut fake = Fake::default();
        let template = fixture::template(&fake.areas, t);
        let effect = fixture::effect(&fake.areas, template, e);
        let want = ae::strength(&mut Host { c: &mut Fake::default(), effect: 10, target: 0 }, &e, &t);
        assert_eq!(strength(&mut fake, effect.id), want);
    }
}
