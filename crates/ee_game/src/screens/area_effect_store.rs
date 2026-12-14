use ee_sim::world::game_hooks::area_records;
use ee_sim::world::heads::{AreaEffectHead, AreaEffectTemplateHead};
#[cfg(test)]
pub(super) mod fixture {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields};

    pub(crate) struct Record {
        pub(crate) id: usize,
        template: bool,
    }

    impl Drop for Record {
        fn drop(&mut self) {
            if self.template {
                area_records().templates.release(self.id, || {});
            } else {
                area_records().effects.release(self.id, || {});
            }
        }
    }

    pub(crate) fn effect(fields: EeAreaEffectFields) -> Record {
        let id =
            area_records().effects.insert(AreaEffectHead { count: EeAreaEffectCount { mReferenceCount: 1 }, fields });
        Record { id, template: false }
    }

    pub(crate) fn template(fields: EeAreaEffectTemplateFields) -> Record {
        let id = area_records().templates.insert(AreaEffectTemplateHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields,
            links: Default::default(),
        });
        Record { id, template: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectFields, EeAreaEffectTemplateFields};

    #[test]
    fn affecting_template_resolves_the_live_graphic_and_kind() {
        let template = fixture::template(EeAreaEffectTemplateFields { mKind: 17, ..Default::default() });
        let effect = fixture::effect(EeAreaEffectFields {
            mTemplate: ee_sim::ids::AreaTemplateHandle::from_raw(template.id),
            ..Default::default()
        });
        let handle = ee_sim::ids::AreaEffectHandle::from_raw(effect.id).unwrap();
        assert_eq!(area_records().affecting_template(handle), (17, None));
        area_records()
            .templates
            .update(template.id, |t| t.links.mGraphicEffect = ee_sim::ids::AreaGraphicHandle::from_raw(0x402));
        assert_eq!(area_records().affecting_template(handle), (17, ee_sim::ids::AreaGraphicHandle::from_raw(0x402)));
    }
}
