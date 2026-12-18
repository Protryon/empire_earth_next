//! Build a private world from compiled class inputs using the same database,
//! script and link passes as startup. An error drops the entire candidate.
use super::{NativeCatalog, NativeTechnologies};
use crate::{
    app::unit_sets::{DbUnitSet, ReplaceSets},
    combat::damage_table::DamageTables,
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

#[test]
fn native_area_templates_preserve_disabled_slots_and_reject_truncated_rows() {
    use crate::tech::area_effect::EeAreaEffectData;
    let mut world = World::new();
    let mut row = [0; std::mem::size_of::<EeAreaEffectData>()];
    let mut bytes = 2u32.to_le_bytes().to_vec();
    bytes.extend(row);
    let id = std::mem::offset_of!(EeAreaEffectData, mID);
    row[id..id + 4].copy_from_slice(&7i32.to_le_bytes());
    bytes.extend(row);
    assert!(world.install_native_area_templates(&bytes[..bytes.len() - 1]).is_err());
    world.install_native_area_templates(&bytes).unwrap();
    assert!(world.area_template(0).is_none());
    assert_eq!(world.area_template(1).unwrap().fields.mID, 7);
    assert!(world.install_native_area_templates(&bytes).is_err());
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
        let scale = data
            .world_entry(EEWorldConstant::kWorldDifficultyDamageScale as u32)
            .ok_or("missing difficulty damage scales")?;
        let damage: Vec<_> =
            rows(families, DbDamageTable::SIZE)?.map(|row| DbDamageTable::from_bytes(row).mDamage).collect();
        let sets: Vec<_> = rows(unit_sets, std::mem::size_of::<DbUnitSet>())?.map(DbUnitSet::from_le_bytes).collect();
        crate::app::unit_sets::check_native_sets(&sets)?;
        let mut world = World::new();
        world.install_data(data);
        technology.install(&mut world)?;
        DamageTables::build(&damage, 0.01, scale.mFloatValue, scale.mFloatValue2).apply_in(&mut world);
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
