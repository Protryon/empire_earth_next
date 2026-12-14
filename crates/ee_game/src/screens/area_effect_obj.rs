//! The game drives the area-effect manager passes, template initialization and
//! capture. Effect lifetimes and unit lists belong to the simulation.
#![allow(clippy::unnecessary_cast)]
// c_long and c_ulong are 32 bits on Windows, 64 on LP64

// the forwards are the FFI module's (absent from a test binary)
#![cfg_attr(test, allow(dead_code))]

use ee_base::math::types::Ge2DPoint;
use ee_sim::tech::area_effect::{
    self as ae, AreaEffectHost, EeAreaEffectCall, EeAreaEffectData, EeAreaEffectFields, EeAreaEffectReply,
    EeAreaEffectTemplateFields,
};

use crate::screens::area_effect_lists;
use crate::screens::game_cpp::Cpp;
use ee_sim::world::game_hooks::area_records;

/// The world calls of one slot: `effect` the `EEAreaEffect*` (0 for a template's test), `target` the
/// `EEComplexUnit*` it was given (0 for none).
pub(crate) struct Host<'a, C: Cpp + ?Sized> {
    pub c: &'a mut C,
    pub effect: usize,
    pub target: usize,
}

impl<C: Cpp + ?Sized> AreaEffectHost for Host<'_, C> {
    fn call(&mut self, call: &EeAreaEffectCall) -> EeAreaEffectReply {
        let mut reply = EeAreaEffectReply::default();
        crate::screens::area_effect_host::host(self.c, self.effect, self.target, call, &mut reply);
        reply
    }
}

/// The effect's numbers (a copy).
pub(crate) fn fields(effect: usize) -> EeAreaEffectFields {
    area_records().effects.read(effect, |e| e.fields)
}

pub(crate) fn affecting_template(effect: usize) -> (i32, usize) {
    let id = fields(effect).mTemplate.expect("affecting effect has a template").raw();
    area_records()
        .templates
        .read(id, |t| (t.fields.mKind, ee_sim::ids::AreaGraphicHandle::opt_raw(t.links.mGraphicEffect)))
}

pub(crate) fn tfields(t: usize) -> EeAreaEffectTemplateFields {
    area_records().templates.read(t, |t| t.fields)
}

/// The effect's template's numbers.
fn template_of<C: Cpp + ?Sized>(c: &mut C, effect: usize) -> EeAreaEffectTemplateFields {
    let t = c.ae_template(effect);
    tfields(t)
}

/// The effect's location.
fn location<C: Cpp + ?Sized>(c: &mut C, effect: usize) -> Ge2DPoint {
    Ge2DPoint { x: c.aes_effect_x(effect), y: c.aes_effect_y(effect) }
}

/// `AppliedTo(unit)` (`removed`: `RemovedFrom(unit)`).
pub(crate) fn applied<C: Cpp + ?Sized>(c: &mut C, effect: usize, unit: usize, removed: bool) {
    let e = fields(effect);
    let mut h = Host { c, effect, target: unit };
    if removed {
        ae::removed_from(&mut h, &e);
    } else {
        ae::applied_to(&mut h, &e);
    }
}

/// `Covers(player, unit, point)`: the player as the original's `(int32_t)` of an unsigned long.
pub(crate) fn covers<C: Cpp + ?Sized>(c: &mut C, effect: usize, player: u64, unit: usize, x: f32, y: f32) -> bool {
    let e = fields(effect);
    let t = template_of(c, effect);
    let owner = c.ae_unit_player_id(unit);
    let mut h = Host { c, effect, target: unit };
    ae::covers(&mut h, &e, &t, player as i32, owner, Ge2DPoint { x, y })
}

/// `GetStrength`.
pub(crate) fn strength<C: Cpp + ?Sized>(c: &mut C, effect: usize) -> i32 {
    let e = fields(effect);
    let t = template_of(c, effect);
    ae::strength(&mut Host { c, effect, target: 0 }, &e, &t)
}

/// `GetRadius`.
pub(crate) fn radius<C: Cpp + ?Sized>(c: &mut C, effect: usize) -> f32 {
    let t = template_of(c, effect);
    ae::radius(&mut Host { c, effect, target: 0 }, &t)
}

/// `GetScale`.
pub(crate) fn scale<C: Cpp + ?Sized>(c: &mut C, effect: usize) -> f32 {
    ae::scale(&mut Host { c, effect, target: 0 })
}

/// `Modify(kind, value, out)`: the modified value, None when the kind leaves it.
pub(crate) fn modify<C: Cpp + ?Sized>(c: &mut C, effect: usize, kind: i32, value: i32) -> Option<i32> {
    let e = fields(effect);
    let t = template_of(c, effect);
    ae::modify(&mut Host { c, effect, target: 0 }, &e, &t, kind, value)
}

/// `Recount(arg)` (the argument unread): the record recounted on a copy, then written back.
pub(crate) fn recount<C: Cpp + ?Sized>(c: &mut C, effect: usize) {
    let mut e = fields(effect);
    let t = template_of(c, effect);
    let at = location(c, effect);
    ae::recount(&mut Host { c: &mut *c, effect, target: 0 }, &mut e, &t, at);
    area_records().effects.update(effect, |record| record.fields = e);
}

/// `Tick(unit, elapsed)`.
pub(crate) fn tick<C: Cpp + ?Sized>(c: &mut C, effect: usize, unit: usize, elapsed: f32) {
    let e = fields(effect);
    let t = template_of(c, effect);
    ae::tick(&mut Host { c, effect, target: unit }, &e, &t, elapsed);
}

/// `ShowOn(unit)` 0x27bff1: the template's graphic effect on the unit, when it has one.
pub(crate) fn show_on<C: Cpp + ?Sized>(c: &mut C, effect: usize, unit: usize) {
    let template = c.ae_template(effect);
    let graphic = c.ael_t_effect(template);
    if graphic != 0 {
        c.ae_create_unit_effect(unit, graphic);
    }
}

/// `IsInRange(point)` 0x27b480: the template's test of the point around the location, at the effect's scale.
pub(crate) fn in_range<C: Cpp + ?Sized>(c: &mut C, effect: usize, x: f32, y: f32) -> bool {
    let template = c.ae_template(effect);
    let at = location(c, effect);
    let s = scale(c, effect);
    template_is_within(c, template, Ge2DPoint { x, y }, at, s, 0)
}

/// `EEAreaEffectTemplate()`: the numbers reset, no graphic effects or media.
pub(crate) fn template_construct<C: Cpp + ?Sized>(c: &mut C, t: usize) {
    area_records().templates.update(t, |record| record.fields = ae::template_reset());
    c.aet_set_effect(t, 0);
    c.aet_set_effect18(t, 0);
    c.aet_set_media(t, 0);
}

/// `AffectsPlayer(player, other)` (`reversed`: `AffectsPlayerReversed`).
pub(crate) fn template_affects<C: Cpp + ?Sized>(c: &mut C, t: usize, player: i32, other: i32, reversed: bool) -> bool {
    let tf = tfields(t);
    let mut h = Host { c, effect: 0, target: 0 };
    if reversed {
        ae::affects_player_reversed(&mut h, &tf, player, other)
    } else {
        ae::affects_player(&mut h, &tf, player, other)
    }
}

/// `IsWithin(center, point, scale, unit)`.
pub(crate) fn template_is_within<C: Cpp + ?Sized>(
    c: &mut C,
    t: usize,
    center: Ge2DPoint,
    point: Ge2DPoint,
    scale: f32,
    unit: usize,
) -> bool {
    let tf = tfields(t);
    ae::is_within(&mut Host { c, effect: 0, target: unit }, &tf, center, point, scale, unit != 0)
}

/// `Init(data)` 0x27c489: the numbers from the record, the graphic effects (referenced) and the media by index.
pub(crate) fn template_init<C: Cpp + ?Sized>(c: &mut C, t: usize, d: &EeAreaEffectData) -> bool {
    area_records().templates.update(t, |record| ae::template_init(&mut record.fields, d));
    if d.mGraphicEffect > 0 {
        let effect = c.ae_graphic_effect_get(d.mGraphicEffect);
        c.aet_set_effect(t, effect);
        if effect != 0 {
            c.ae_graphic_effect_reference(effect);
        }
    }
    if d.mGraphicEffect18 > 0 {
        let effect = c.ae_graphic_effect_get(d.mGraphicEffect18);
        c.aet_set_effect18(t, effect);
        if effect != 0 {
            c.ae_graphic_effect_reference(effect);
        }
    }
    let media = if d.mMedia > 0 { c.ae_media_get(d.mMedia) } else { 0 };
    c.aet_set_media(t, media);
    true
}

/// The manager's unit passes (`EEAEPassFunctor`'s pass): the original's functors, by their RTTI names.
pub const EE_SCREENS_AEM_PASS_APPLY_GENERATED: u32 = 0; // ApplyGeneratedEffectsToOthersFunctor
pub const EE_SCREENS_AEM_PASS_SET_AFFECTED: u32 = 1; // SetAffectedByAreaEffectFunctor
pub const EE_SCREENS_AEM_PASS_CLEAR: u32 = 2; // ClearAreaEffectsFunctor
pub const EE_SCREENS_AEM_PASS_REBUILD: u32 = 3; // RebuildAreaEffectRegionListFunctor
pub const EE_SCREENS_AEM_PASS_REMOVE_REDUNDANT: u32 = 4; // RemoveRedundantAreaEffectsFunctor
pub const EE_SCREENS_AEM_PASS_UPDATE_GENERATED: u32 = 5; // UpdateGeneratedAreaEffectsFunctor
pub const EE_SCREENS_AEM_PASS_UPDATE_AFFECTED: u32 = 6; // UpdateAffectedByAreaEffectsFunctor

/// One unit of a pass (`EEAEPassFunctor::Apply`): `arg` the effect (set affected) or the manager (rebuild),
/// `player`, `x`, `y` the set-affected pass's, `elapsed` the updates'.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass<C: Cpp + ?Sized>(
    c: &mut C,
    which: u32,
    arg: usize,
    player: u64,
    elapsed: f32,
    x: f32,
    y: f32,
    unit: usize,
) {
    match which {
        EE_SCREENS_AEM_PASS_APPLY_GENERATED => c.aem_apply_area_effects(unit),
        EE_SCREENS_AEM_PASS_SET_AFFECTED => {
            if c.aem_covers(arg, player, unit, x, y) {
                c.aem_affecting_add(unit, arg);
                c.aem_applied_to(arg, unit);
            }
        }
        EE_SCREENS_AEM_PASS_CLEAR => c.aem_remove_affecting(unit),
        EE_SCREENS_AEM_PASS_REBUILD => {
            if !c.aeh_built(unit) {
                return;
            }
            let mut i = 0;
            while i < c.aes_own_count(unit) {
                let effect = c.aes_own_at(unit, i);
                c.aem_effects_add(arg, effect);
                i += 1;
            }
        }
        EE_SCREENS_AEM_PASS_REMOVE_REDUNDANT => {
            let list = area_effect_lists::EffectList(unit, ae::UnitEffectList::Affecting);
            c.ael_replace(list, area_records().strongest(unit as u64));
        }
        EE_SCREENS_AEM_PASS_UPDATE_GENERATED => c.aem_update_area_effects(unit, elapsed),
        EE_SCREENS_AEM_PASS_UPDATE_AFFECTED => {
            let list = area_effect_lists::EffectList(unit, ae::UnitEffectList::Affecting);
            area_effect_lists::tick(c, list, unit, elapsed);
        }
        _ => {}
    }
}

/// `ClearEffects` 0x27b064: the active list released and emptied.
pub(crate) fn clear_effects<C: Cpp + ?Sized>(c: &mut C, manager: usize) {
    c.aem_effects_release(manager);
    c.aem_effects_erase(manager);
}

/// `Tick(elapsed)` 0x27b634: the passes in the original's order (clear, apply, keep the strongest, update the
/// generators, rebuild the active list, tick the effects), then the capture's record.
pub(crate) fn manager_tick<C: Cpp + ?Sized>(c: &mut C, manager: usize, elapsed: f32) {
    c.aem_for_each(EE_SCREENS_AEM_PASS_CLEAR, 0, 0, 0.0, 0.0, 0.0);
    c.aem_for_each(EE_SCREENS_AEM_PASS_APPLY_GENERATED, 0, 0, 0.0, 0.0, 0.0);
    c.aem_for_each(EE_SCREENS_AEM_PASS_REMOVE_REDUNDANT, 0, 0, 0.0, 0.0, 0.0);
    c.aem_for_each(EE_SCREENS_AEM_PASS_UPDATE_GENERATED, 0, 0, elapsed, 0.0, 0.0);
    clear_effects(c, manager);
    c.aem_for_each(EE_SCREENS_AEM_PASS_REBUILD, manager, 0, 0.0, 0.0, 0.0);
    c.aem_for_each(EE_SCREENS_AEM_PASS_UPDATE_AFFECTED, 0, 0, elapsed, 0.0, 0.0);
    #[cfg(not(test))]
    crate::screens::area_effect_ffi::ee_screens_ae_capture_tick(elapsed);
}

/// `Clear` 0x27b5d1: every template dereferenced, the templates and the active list emptied.
pub(crate) fn manager_clear<C: Cpp + ?Sized>(c: &mut C, manager: usize) {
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
        let source = fixture::template(template(EE_AREA_EFFECT_MORALE_FROM_BUILDINGS));
        let fields_before = EeAreaEffectFields {
            mKind: EE_AREA_EFFECT_MORALE_FROM_BUILDINGS,
            mTemplate: ee_sim::ids::AreaTemplateHandle::from_raw(source.id),
            mCount: 3,
            ..Default::default()
        };
        let morale = fixture::effect(fields_before);
        let healing = fixture::effect(EeAreaEffectFields { mKind: EE_AREA_EFFECT_HEALING, ..Default::default() });
        area_records().mark_dirty(morale.id);
        area_records().mark_dirty(healing.id);
        assert_eq!(fields(morale.id), EeAreaEffectFields { mDirty: true, ..fields_before });
        assert!(!fields(healing.id).mDirty);
    }

    #[test]
    fn the_strength_of_a_kind_reads_the_records() {
        let t = template(EE_AREA_EFFECT_MORALE);
        let e = ae::init(EE_AREA_EFFECT_MORALE, 4, 0);
        let mut fake = Fake::default();
        let effect = fixture::effect(e);
        let template = fixture::template(t);
        fake.answer("ae_template", &[template.id as i64]);
        let want = ae::strength(&mut Host { c: &mut Fake::default(), effect: 10, target: 0 }, &e, &t);
        assert_eq!(strength(&mut fake, effect.id), want);
    }

    #[test]
    fn the_unit_and_the_graphic_effect() {
        let mut fake = Fake::default();
        fake.answer("ae_template", &[20, 20]).answer("ael_t_effect", &[0, 40]);
        show_on(&mut fake, 10, 30);
        show_on(&mut fake, 10, 30);
        assert_eq!(
            fake.calls(),
            "ae_template(10)\nael_t_effect(20)\n\
             ae_template(10)\nael_t_effect(20)\nae_create_unit_effect(30, 40)"
        );
    }

    #[test]
    fn init_takes_the_records_effects_and_media() {
        let template = fixture::template(Default::default());
        let t = template.id;
        let mut d = EeAreaEffectData {
            mKind: EE_AREA_EFFECT_HEALING as i32,
            mGraphicEffect18: 5,
            mMedia: 7,
            ..Default::default()
        };
        d.mRadius = 3.0;
        let mut fake = Fake::default();
        fake.answer("ae_graphic_effect_get", &[0]);
        fake.answer("ae_media_get", &[70]);
        assert!(template_init(&mut fake, t, &d));
        assert_eq!(tfields(t).mRadius, 3.0);
        assert!(fake.calls().ends_with(&format!(
            "ae_graphic_effect_get(5)\naet_set_effect18({t}, 0)\nae_media_get(7)\naet_set_media({t}, 70)"
        )));
    }

    #[test]
    fn the_tick_runs_the_passes_in_order() {
        let mut fake = Fake::default();
        manager_tick(&mut fake, 9, 2000.0);
        assert_eq!(
            fake.calls(),
            "aem_for_each(2, 0, 0, 0.0, 0.0, 0.0)\naem_for_each(0, 0, 0, 0.0, 0.0, 0.0)\n\
             aem_for_each(4, 0, 0, 0.0, 0.0, 0.0)\naem_for_each(5, 0, 0, 2000.0, 0.0, 0.0)\n\
             aem_effects_release(9)\naem_effects_erase(9)\naem_for_each(3, 9, 0, 0.0, 0.0, 0.0)\n\
             aem_for_each(6, 0, 0, 2000.0, 0.0, 0.0)"
        );
    }

    #[test]
    fn the_passes_units() {
        let mut fake = Fake::default();
        fake.answer("aem_covers", &[0, 1]);
        pass(&mut fake, EE_SCREENS_AEM_PASS_SET_AFFECTED, 40, 2, 0.0, 1.0, 2.0, 30);
        pass(&mut fake, EE_SCREENS_AEM_PASS_SET_AFFECTED, 40, 2, 0.0, 1.0, 2.0, 31);
        assert_eq!(
            fake.calls(),
            "aem_covers(40, 2, 30, 1.0, 2.0)\naem_covers(40, 2, 31, 1.0, 2.0)\naem_affecting_add(31, 40)\naem_applied_to(40, 31)"
        );
        let mut fake = Fake::default();
        fake.answer("aeh_built", &[0, 1]).answer("aes_own_count", &[1, 1]).answer("aes_own_at", &[40]);
        pass(&mut fake, EE_SCREENS_AEM_PASS_REBUILD, 9, 0, 0.0, 0.0, 0.0, 30);
        pass(&mut fake, EE_SCREENS_AEM_PASS_REBUILD, 9, 0, 0.0, 0.0, 0.0, 31);
        assert_eq!(
            fake.calls(),
            "aeh_built(30)\naeh_built(31)\naes_own_count(31)\naes_own_at(31, 0)\naem_effects_add(9, 40)\naes_own_count(31)"
        );
        let mut fake = Fake::default();
        pass(&mut fake, EE_SCREENS_AEM_PASS_UPDATE_GENERATED, 0, 0, 1500.0, 0.0, 0.0, 30);
        pass(&mut fake, EE_SCREENS_AEM_PASS_CLEAR, 0, 0, 0.0, 0.0, 0.0, 30);
        pass(&mut fake, EE_SCREENS_AEM_PASS_APPLY_GENERATED, 0, 0, 0.0, 0.0, 0.0, 30);
        assert_eq!(
            fake.calls(),
            "aem_update_area_effects(30, 1500.0)\naem_remove_affecting(30)\naem_apply_area_effects(30)"
        );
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
