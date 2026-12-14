//! `EEAreaEffectTemplate.cpp`'s logic in Rust over one-statement shims (UI lane round 11): the template's media
//! load and unload, and a unit's area-effect list members (`EEUnitAreaEffectList`: the strongest of a group kept,
//! the modifiers, the removal by kind, the recount marks, the move, the tick), in the original's order; the lists
//! are walked by index with the count asked afresh each step (the original's `!= end()`).

use crate::screens::game_cpp::Cpp;
use ee_sim::tech::area_effect::UnitEffectList;

/// The unit and list kind are resolved on each access. No address into a
/// unit survives a callback, even when a pass changes the unit arena.
#[derive(Clone, Copy)]
pub(crate) struct EffectList(pub usize, pub UnitEffectList);

impl std::fmt::Debug for EffectList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}({})", self.1, self.0)
    }
}

/// The template's graphic effects' and sound media's load.
pub(crate) fn template_load<C: Cpp + ?Sized>(c: &mut C, t: usize, on_demand: bool) {
    let effect = c.ael_t_effect(t);
    if effect != 0 {
        c.ael_effect_load(effect, on_demand);
    }
    let effect = c.ael_t_effect18(t);
    if effect != 0 {
        c.ael_effect_load(effect, on_demand);
    }
    let media = c.ael_t_media(t);
    if media != 0 {
        c.ael_media_load(media);
    }
}

/// The template's graphic effects' and sound media's unload.
pub(crate) fn template_unload<C: Cpp + ?Sized>(c: &mut C, t: usize) {
    let media = template_media_of(c, t);
    media_unload(c, media);
}

/// The template's two graphic effects and its sound media (0 for none).
pub(crate) fn template_media_of<C: Cpp + ?Sized>(c: &mut C, t: usize) -> [usize; 3] {
    [c.ael_t_effect(t), c.ael_t_effect18(t), c.ael_t_media(t)]
}

/// Those media unloaded (the graphic effects, then the sound).
pub(crate) fn media_unload<C: Cpp + ?Sized>(c: &mut C, [effect, effect18, media]: [usize; 3]) {
    if effect != 0 {
        c.ael_effect_unload(effect);
    }
    if effect18 != 0 {
        c.ael_effect_unload(effect18);
    }
    if media != 0 {
        c.ael_media_unload(media);
    }
}

/// `Remove(kind)`: the first effect of the kind removed; whether there was one.
pub(crate) fn remove<C: Cpp + ?Sized>(c: &mut C, list: EffectList, kind: i64) -> bool {
    let mut i = 0;
    while i < c.ael_count(list) {
        let effect = c.ael_at(list, i);
        if c.aem_effect_kind(effect) == kind {
            c.ael_remove(list, effect);
            return true;
        }
        i += 1;
    }
    false
}

/// Move and update each effect in list order.
pub(crate) fn move_and_update<C: Cpp + ?Sized>(c: &mut C, list: EffectList, x: f32, y: f32, value: f32) {
    let mut i = 0;
    while i < c.ael_count(list) {
        let effect = c.ael_at(list, i);
        c.ael_set_location(effect, x, y);
        c.ael_recount(effect, value);
        i += 1;
    }
}

pub(crate) fn tick<C: Cpp + ?Sized>(c: &mut C, list: EffectList, unit: usize, elapsed: f32) {
    let mut i = 0;
    while i < c.ael_count(list) {
        let effect = c.ael_at(list, i);
        c.ael_tick(effect, unit, elapsed);
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::game_cpp::Fake;
    const LIST: EffectList = EffectList(1, UnitEffectList::Affecting);
    #[test]
    fn remove_finds_the_kind() {
        let mut fake = Fake::default();
        fake.answer("ael_count", &[1]).answer("ael_at", &[40]).answer("aem_effect_kind", &[3]);
        assert!(remove(&mut fake, LIST, 3));
        assert!(!remove(&mut fake, LIST, 3));
    }

    #[test]
    fn the_template_media_skip_the_missing() {
        let mut fake = Fake::default();
        fake.answer("ael_t_effect18", &[7]);
        template_load(&mut fake, 1, true);
        assert_eq!(fake.calls(), "ael_t_effect(1)\nael_t_effect18(1)\nael_effect_load(7, true)\nael_t_media(1)");
    }

    #[test]
    fn the_walks_over_every_effect() {
        let mut fake = Fake::default();
        fake.answer("ael_count", &[1, 1, 1, 1, 1, 1]).answer("ael_at", &[40, 40, 40]);
        move_and_update(&mut fake, LIST, 2.0, 3.0, 4.5);
        tick(&mut fake, LIST, 9, 0.5);
        template_unload(&mut fake, 2);
        assert_eq!(fake.calls(), "ael_count(Affecting(1))\nael_at(Affecting(1), 0)\nael_set_location(40, 2.0, 3.0)\nael_recount(40, 4.5)\nael_count(Affecting(1))\nael_count(Affecting(1))\nael_at(Affecting(1), 0)\nael_tick(40, 9, 0.5)\nael_count(Affecting(1))\nael_t_effect(2)\nael_t_effect18(2)\nael_t_media(2)");
    }
}
