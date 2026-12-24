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
            count: EeAreaEffectCount { reference_count: 1 },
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
                EeAreaEffectTemplateFields { kind, ..Default::default() },
                EeAreaEffectTemplateLinks { graphic_effect: graphic, ..Default::default() },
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
            kind: Some(kind),
            max_level: 4,
            level: 3,
            radius: 2.0,
            mode: 4,
            ..Default::default()
        }
    }

    #[test]
    fn marking_morale_dirty_preserves_links_and_leaves_other_effects_alone() {
        let mut world = ee_sim::World::new();
        let source = fixture::template(&world, template(EEAreaEffectKind::kAreaEffectMoraleFromBuildings));
        let fields_before = EeAreaEffectFields {
            kind: Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings),
            count: 3,
            ..Default::default()
        };
        let morale = fixture::effect(&mut world, source.clone(), fields_before);
        let healing = fixture::effect(
            &mut world,
            source,
            EeAreaEffectFields { kind: Some(EEAreaEffectKind::kAreaEffectHealing), ..Default::default() },
        );
        world.area_effects.mark_dirty(morale);
        world.area_effects.mark_dirty(healing);
        assert_eq!(
            world.area_effects.template_fields(morale).kind,
            Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings)
        );
        assert_eq!(world.area_effects.fields(morale), EeAreaEffectFields { dirty: true, ..fields_before });
        assert!(!world.area_effects.fields(healing).dirty);
    }
}
