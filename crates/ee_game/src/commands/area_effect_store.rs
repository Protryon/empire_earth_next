use ee_sim::ids::AreaEffectHandle;
use ee_sim::world::heads::{AreaEffectHead, AreaTemplate};
#[cfg(test)]
pub(super) mod fixture {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields};

    pub(crate) fn effect(
        world: &mut ee_sim::World,
        template: AreaTemplate,
        fields: EeAreaEffectFields,
    ) -> AreaEffectHandle {
        let id = world.area_effects.effects.insert(AreaEffectHead {
            template: Some(template.into()),
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields,
        });
        AreaEffectHandle::from_raw(id).unwrap()
    }

    pub(crate) fn template(world: &ee_sim::World, fields: EeAreaEffectTemplateFields) -> AreaTemplate {
        world.shared.areas.template_from_parts(fields, Default::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks};

    #[test]
    fn affecting_template_resolves_the_live_graphic_and_kind() {
        let mut world = ee_sim::World::new();
        for graphic in [None, ee_sim::ids::AreaGraphicHandle::from_raw(0x402)] {
            let template = world.shared.areas.template_from_parts(
                EeAreaEffectTemplateFields { mKind: 17, ..Default::default() },
                EeAreaEffectTemplateLinks { mGraphicEffect: graphic, ..Default::default() },
            );
            let handle = fixture::effect(&mut world, template, Default::default());
            assert_eq!(world.area_effects.affecting_template(handle), (17, graphic));
        }
    }
}

#[cfg(test)]
mod morale_tests {
    use crate::commands::area_effect_store::fixture;
    use ee_sim::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields};
    use ee_sim::tech::area_effect::{EE_AREA_EFFECT_HEALING, EE_AREA_EFFECT_MORALE_FROM_BUILDINGS};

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
}
