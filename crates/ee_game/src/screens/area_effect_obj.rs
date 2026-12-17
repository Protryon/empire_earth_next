//! The game handles template initialization and
//! capture. Effect lifetimes and unit lists belong to the simulation.
#![allow(clippy::unnecessary_cast)]
// c_long and c_ulong are 32 bits on Windows, 64 on LP64

// the forwards are the FFI module's (absent from a test binary)
#![cfg_attr(test, allow(dead_code))]

use ee_sim::tech::area_effect::{
    self as ae, AreaEffectHost, EeAreaEffectCall, EeAreaEffectData, EeAreaEffectFields, EeAreaEffectReply,
    EeAreaEffectTemplateFields,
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

pub(crate) fn tfields(records: &AreaRecords, t: usize) -> EeAreaEffectTemplateFields {
    records.templates.read(t, |t| t.fields)
}

/// The effect's template's numbers.
fn template_of<C: AreaCpp + ?Sized>(c: &mut C, effect: usize) -> EeAreaEffectTemplateFields {
    let t = c.ae_template(effect);
    tfields(c.records(), t)
}

/// `GetStrength`.
pub(crate) fn strength<C: AreaCpp + ?Sized>(c: &mut C, effect: usize) -> i32 {
    let e = fields(c.records(), effect);
    let t = template_of(c, effect);
    ae::strength(&mut Host { c, effect, target: 0 }, &e, &t)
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
    let e = fields(c.records(), effect);
    let t = template_of(c, effect);
    ae::modify(&mut Host { c, effect, target: 0 }, &e, &t, kind, value)
}

/// `EEAreaEffectTemplate()`: the numbers reset, no graphic effects or media.
pub(crate) fn template_construct<C: AreaCpp + ?Sized>(c: &mut C, t: usize) {
    c.records().templates.update(t, |record| record.fields = ae::template_reset());
    c.aet_set_effect(t, 0);
    c.aet_set_effect18(t, 0);
    c.aet_set_media(t, 0);
}

/// `Init(data)` 0x27c489: the numbers from the record, the graphic effects (referenced) and the media by index.
pub(crate) fn template_init<C: AreaCpp + ?Sized>(c: &mut C, t: usize, d: &EeAreaEffectData) -> bool {
    c.records().init_template_effects(ee_sim::ids::AreaTemplateHandle::from_raw(t).expect("live area template"), d);
    let media = if d.mMedia > 0 { c.ae_media_get(d.mMedia) } else { 0 };
    c.aet_set_media(t, media);
    true
}

/// `ClearEffects` 0x27b064: the active list released and emptied.
pub(crate) fn clear_effects<C: AreaCpp + ?Sized>(c: &mut C, manager: usize) {
    c.aem_effects_release(manager);
    c.aem_effects_erase(manager);
}

/// `Clear` 0x27b5d1: every template dereferenced, the templates and the active list emptied.
pub(crate) fn manager_clear<C: AreaCpp + ?Sized>(c: &mut C, manager: usize) {
    let mut i = 0;
    while i < c.aem_templates_count(manager) {
        let t = c.aem_template_at(manager, i);
        if t != 0 {
            c.ae_template_dereference(t);
        }
        i += 1;
    }
    c.aem_templates_clear(manager);
    clear_effects(c, manager);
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
        let fields_before = EeAreaEffectFields {
            mKind: EE_AREA_EFFECT_MORALE_FROM_BUILDINGS,
            mTemplate: ee_sim::ids::AreaTemplateHandle::from_raw(source.id),
            mCount: 3,
            ..Default::default()
        };
        let morale = fixture::effect(&fake.areas, fields_before);
        let healing =
            fixture::effect(&fake.areas, EeAreaEffectFields { mKind: EE_AREA_EFFECT_HEALING, ..Default::default() });
        fake.areas.mark_dirty(morale.id);
        fake.areas.mark_dirty(healing.id);
        assert_eq!(fields(&fake.areas, morale.id), EeAreaEffectFields { mDirty: true, ..fields_before });
        assert!(!fields(&fake.areas, healing.id).mDirty);
    }

    #[test]
    fn the_strength_of_a_kind_reads_the_records() {
        let t = template(EE_AREA_EFFECT_MORALE);
        let e = ae::init(EE_AREA_EFFECT_MORALE, 4, 0);
        let mut fake = Fake::default();
        let effect = fixture::effect(&fake.areas, e);
        let template = fixture::template(&fake.areas, t);
        fake.answer("ae_template", &[template.id as i64]);
        let want = ae::strength(&mut Host { c: &mut Fake::default(), effect: 10, target: 0 }, &e, &t);
        assert_eq!(strength(&mut fake, effect.id), want);
    }

    #[test]
    fn init_takes_the_records_effects_and_media() {
        let mut fake = Fake::default();
        let template = fixture::template(&fake.areas, Default::default());
        let t = template.id;
        let mut d = EeAreaEffectData {
            mKind: EE_AREA_EFFECT_HEALING as i32,
            mGraphicEffect18: 5,
            mMedia: 7,
            ..Default::default()
        };
        d.mRadius = 3.0;

        fake.answer("ae_media_get", &[70]);
        assert!(template_init(&mut fake, t, &d));
        assert_eq!(tfields(&fake.areas, t).mRadius, 3.0);
        assert!(fake.areas.templates.read(t, |row| row.links.mGraphicEffect18.is_none()));
        assert!(fake.calls().ends_with(&format!("ae_media_get(7)\naet_set_media({t}, 70)")));
    }

    #[test]
    fn clear_releases_live_templates_before_effects() {
        let mut fake = Fake::default();
        fake.answer("aem_templates_count", &[2, 2, 2]).answer("aem_template_at", &[0, 21]);
        manager_clear(&mut fake, 9);
        assert!(fake.calls().ends_with(
            "aem_template_at(9, 1)\nae_template_dereference(21)\naem_templates_count(9)\naem_templates_clear(9)\naem_effects_release(9)\naem_effects_erase(9)"
        ));
    }
}
