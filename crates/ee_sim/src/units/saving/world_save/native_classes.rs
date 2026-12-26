//! Build a private world from compiled class inputs using the same database,
//! script and link passes as startup. An error drops the entire candidate.
use super::{NativeCatalog, NativeTechnologies};
use crate::ids::GraphicObjectHandle;
use crate::{
    app::unit_sets::{DbUnitSet, ReplaceSets},
    combat::damage_table::DamageTables,
    ids::CalamityClassHandle,
    units::{save_prim::NativeFields, script::UnitScripts},
    World,
};
use ee_data::{
    tables::{DbDamageTable, SimulationData},
    world_constants::EEWorldConstant,
};
use std::sync::Arc;

fn rows(bytes: &[u8], size: usize) -> Result<std::slice::ChunksExact<'_, u8>, &'static str> {
    let mut file = NativeFields(bytes);
    let count = file.number()? as usize;
    let rows = file.0.chunks_exact(size);
    if count == 0 || count != rows.len() || !rows.remainder().is_empty() {
        return Err("invalid native class table length");
    }
    Ok(rows)
}

impl World {
    /// Read combat timing from the graphic effect records, without loading
    /// textures or sounds. Resolve installed graphics and keep empty slots.
    pub fn install_native_calamity_templates(&mut self, classes: &[u8], effects: &[u8]) -> Result<(), &'static str> {
        use crate::{tech::calamity_class as cc, world::graphic_effects::EffectRow};
        use ee_data::tables::{graphic_effect_fields, DbGraphicEffect};
        let table = &self.shared.graphic_effects;
        if self.calamity_classes.loaded() || table.count() != 0 {
            return Err("occupied native calamity tables");
        }
        let classes = rows(classes, std::mem::size_of::<cc::EeCalamityData>())?;
        let effects = rows(effects, DbGraphicEffect::SIZE)?;
        let graphics = effects
            .map(|record| {
                graphic_effect_fields(&DbGraphicEffect::from_bytes(record)).map(|(fields, links)| EffectRow {
                    fields,
                    linked: links.linked,
                    object: GraphicObjectHandle::from_media_index(self.data(), links.media as u32),
                })
            })
            .collect();
        table.replace(graphics);
        let classes = classes
            .enumerate()
            .map(|(index, row)| {
                let data = cc::EeCalamityData::from_db_bytes(row.try_into().expect("fixed calamity record size"));
                if data.id < 0 {
                    return None;
                }
                let kind = data.kind()?;
                let mut fields = cc::EeCalamityClassFields::default();
                cc::initialize_base(&mut fields, &data);
                let mut media = cc::EeCalamityClassMedia::default();
                let mut effects = [None; 4];
                let ids = [
                    data.graphic_effect_id1,
                    data.graphic_effect_id2,
                    data.graphic_effect_id3,
                    data.graphic_effect_id4,
                ];
                for (slot, id) in ids.into_iter().enumerate() {
                    if !cc::get_mode(kind, slot).accepts(id) {
                        continue;
                    }
                    let Some(effect) = table.fields(id as u32) else {
                        continue;
                    };
                    media.present[slot] = true;
                    media.duration[slot] = effect.duration;
                    media.size[slot] = effect.size;
                    media.time1[slot] = effect.time1;
                    effects[slot] = table.id(id as u32);
                }
                cc::fill(&mut fields, &data, &media);
                // Headless classes use nonzero database keys, never native addresses.
                let handle = CalamityClassHandle::from_raw(index as u64 + 1);
                let mut class = cc::ClassSnapshot::read(handle, &fields);
                class.effects = effects;
                class.functor_handle = handle.filter(|_| class.functor.is_some());
                Some(class)
            })
            .collect();
        self.calamity_classes.replace_classes(classes);
        Ok(())
    }

    /// Preserve database slot numbers, including disabled records. Native
    /// gameplay has no media handles to attach to these templates.
    pub fn install_native_area_templates(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        use crate::tech::area_effect::EeAreaEffectData;
        if !self.area_templates.is_empty() {
            return Err("occupied native area template table");
        }
        let records = rows(bytes, std::mem::size_of::<EeAreaEffectData>())?;
        self.area_templates = records
            .map(|row| {
                let data = EeAreaEffectData::from_db_bytes(row.try_into().expect("fixed area record size"));
                self.shared.areas.make_template(&data, None)
            })
            .collect();
        Ok(())
    }
}

impl NativeCatalog {
    /// Install definitions only. Players, map, effects, unit references and
    /// running state are separate stages. Presentation resources are optional.
    pub fn build_world(
        &self,
        technology: &NativeTechnologies,
        data: Arc<SimulationData>,
        families: &[u8],
        unit_sets: &[u8],
        scripts: &UnitScripts,
    ) -> Result<World, &'static str> {
        let mut world = World::new();
        world.install_data(data);
        self.build_world_from_templates(world, technology, families, unit_sets, scripts)
    }

    /// Link class models and effects against templates installed in the
    /// candidate world. Keep their owning tables through all subsequent stages.
    pub fn build_world_from_templates(
        &self,
        mut world: World,
        technology: &NativeTechnologies,
        families: &[u8],
        unit_sets: &[u8],
        scripts: &UnitScripts,
    ) -> Result<World, &'static str> {
        if !world.unit_classes().is_empty() {
            return Err("occupied native class table");
        }
        let scale = world
            .data()
            .world_entry(EEWorldConstant::kWorldDifficultyDamageScale as u32)
            .ok_or("missing difficulty damage scales")?;
        let damage: Vec<_> =
            rows(families, DbDamageTable::SIZE)?.map(|row| DbDamageTable::from_bytes(row).damage).collect();
        let sets: Vec<_> = rows(unit_sets, std::mem::size_of::<DbUnitSet>())?.map(DbUnitSet::from_le_bytes).collect();
        crate::app::unit_sets::check_native_sets(&sets)?;
        let damage = DamageTables::build(&damage, 0.01, scale.float_value, scale.float_value2);
        technology.install(&mut world)?;
        damage.apply_in(&mut world);
        ReplaceSets(&sets).apply_in(&mut world);
        let mut load = self.rows.begin();
        while let Some(pending) = load.apply_in(&mut world) {
            let script = scripts.prepare(pending.script_name())?;
            load.resume(pending, script);
        }
        self.rows.validate_installed(&world)?;
        Ok(world)
    }
}

#[test]
fn native_calamity_timing_uses_graphic_rows_without_a_renderer() {
    use crate::game_ids::EECalamityEnum as Calamity;
    use crate::tech::calamity_class::{ClassKey, EeCalamityData};
    use ee_data::tables::DbGraphicEffect;
    let mut world = World::new();
    let mut row = [0; std::mem::size_of::<EeCalamityData>()];
    let mut bytes = 2u32.to_le_bytes().to_vec();
    bytes.extend(row);
    for (at, value) in [
        (std::mem::offset_of!(EeCalamityData, class_enum), Calamity::kCalamityAreaEffect as i32),
        (std::mem::offset_of!(EeCalamityData, id), 1),
        (std::mem::offset_of!(EeCalamityData, graphic_effect_id1), 1),
    ] {
        row[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes.extend(row);
    let mut effect = DbGraphicEffect::zeroed();
    let mut graphics = 2u32.to_le_bytes().to_vec();
    graphics.extend(effect.to_bytes());
    effect.id = 1;
    effect.duration = 728;
    graphics.extend(effect.to_bytes());
    assert!(world.install_native_calamity_templates(&bytes, &graphics[1..]).is_err());
    world.install_native_calamity_templates(&bytes, &graphics).unwrap();
    let db = &world.calamity_classes;
    assert!(db.class(ClassKey::Index(crate::ids::CalamityId::new(0))).is_none());
    let class = db.class(ClassKey::Index(crate::ids::CalamityId::new(1))).unwrap();
    assert_eq!(class.area_delay, 728);
    assert!(class.functor.is_some());
    assert!(class.effects[0].is_some());
    assert_eq!(class.sounds, [None; 2]);
}
