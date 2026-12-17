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
