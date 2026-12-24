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
        world.area_effects.effects.insert(AreaEffectHead {
            template: Some(template.into()),
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields,
        })
    }

    pub(crate) fn template(world: &ee_sim::World, fields: EeAreaEffectTemplateFields) -> AreaTemplate {
        world.shared.areas.template_from_parts(fields, Default::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks};
    use ee_sim::tech_consts::EEAreaEffectKind;

    #[test]
    fn affecting_template_resolves_the_live_graphic_and_kind() {
        let mut world = ee_sim::World::new();
        let kind = Some(EEAreaEffectKind::kAreaEffectCloaking);
        for graphic in [None, ee_sim::world::graphic_effects::GraphicEffectId::from_handle(0x402)] {
            let template = world.shared.areas.template_from_parts(
                EeAreaEffectTemplateFields { mKind: kind, ..Default::default() },
                EeAreaEffectTemplateLinks { mGraphicEffect: graphic, ..Default::default() },
            );
            let handle = fixture::effect(&mut world, template, Default::default());
            assert_eq!(world.area_effects.affecting_template(handle), (kind, graphic));
        }
    }
}

#[cfg(test)]
mod morale_tests {
    use crate::commands::area_effect_store::fixture;
    use ee_sim::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields};
    use ee_sim::tech_consts::EEAreaEffectKind;

    fn template(kind: EEAreaEffectKind) -> EeAreaEffectTemplateFields {
        EeAreaEffectTemplateFields {
            mKind: Some(kind),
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
        let source = fixture::template(&world, template(EEAreaEffectKind::kAreaEffectMoraleFromBuildings));
        let fields_before = EeAreaEffectFields {
            mKind: Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings),
            mCount: 3,
            ..Default::default()
        };
        let morale = fixture::effect(&mut world, source.clone(), fields_before);
        let healing = fixture::effect(
            &mut world,
            source,
            EeAreaEffectFields { mKind: Some(EEAreaEffectKind::kAreaEffectHealing), ..Default::default() },
        );
        world.area_effects.mark_dirty(morale);
        world.area_effects.mark_dirty(healing);
        assert_eq!(
            world.area_effects.template_fields(morale).mKind,
            Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings)
        );
        assert_eq!(world.area_effects.fields(morale), EeAreaEffectFields { mDirty: true, ..fields_before });
        assert!(!world.area_effects.fields(healing).mDirty);
    }
}
