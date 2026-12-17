use ee_sim::tech::area_records::AreaRecords;
use ee_sim::world::heads::{AreaEffectHead, AreaTemplate};
#[cfg(test)]
pub(super) mod fixture {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields};

    pub(crate) struct Record {
        records: std::sync::Arc<AreaRecords>,
        pub(crate) id: usize,
    }

    impl Drop for Record {
        fn drop(&mut self) {
            self.records.effects.release(self.id, || {});
        }
    }

    pub(crate) fn effect(
        records: &std::sync::Arc<AreaRecords>,
        template: AreaTemplate,
        fields: EeAreaEffectFields,
    ) -> Record {
        let id = records.effects.insert(AreaEffectHead {
            template: Some(template.into()),
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields,
        });
        Record { records: records.clone(), id }
    }

    pub(crate) fn template(records: &std::sync::Arc<AreaRecords>, fields: EeAreaEffectTemplateFields) -> AreaTemplate {
        records.template_from_parts(fields, Default::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::tech::area_effect::{EeAreaEffectTemplateFields, EeAreaEffectTemplateLinks};

    #[test]
    fn affecting_template_resolves_the_live_graphic_and_kind() {
        let records = std::sync::Arc::new(AreaRecords::default());
        for graphic in [None, ee_sim::ids::AreaGraphicHandle::from_raw(0x402)] {
            let template = records.template_from_parts(
                EeAreaEffectTemplateFields { mKind: 17, ..Default::default() },
                EeAreaEffectTemplateLinks { mGraphicEffect: graphic, ..Default::default() },
            );
            let effect = fixture::effect(&records, template, Default::default());
            let handle = ee_sim::ids::AreaEffectHandle::from_raw(effect.id).unwrap();
            assert_eq!(records.affecting_template(handle), (17, graphic));
        }
    }
}
