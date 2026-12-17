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

// Unit-set membership recurses through both referenced sets. Reject cycles
// before the class loader can begin following malformed links.
fn check_sets(sets: &[DbUnitSet]) -> Result<(), &'static str> {
    fn visit(
        sets: &[DbUnitSet],
        index: usize,
        work: &mut [Option<usize>],
        active: usize,
    ) -> Result<usize, &'static str> {
        if active >= 64 {
            return Err("native unit sets nested too deeply");
        }
        if let Some(n) = work[index] {
            return if n == 0 { Err("cyclic native unit set") } else { Ok(n) };
        }
        work[index] = Some(0);
        let row = &sets[index];
        let mut n = 1;
        for link in [row.mIncludedSet, row.mExcludedSet] {
            if link > 0 {
                let slot = link as usize;
                if sets.get(slot).is_none_or(|set| set.mID <= 0) {
                    return Err("unresolved native unit set");
                }
                n += visit(sets, slot, work, active + 1)?;
                if n > 4096 {
                    return Err("native unit set expansion exceeds limit");
                }
            }
        }
        work[index] = Some(n);
        Ok(n)
    }
    let mut work = vec![None; sets.len()];
    for (index, set) in sets.iter().enumerate() {
        if set.mID > 0 {
            visit(sets, index, &mut work, 0)?;
        }
    }
    Ok(())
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
        check_sets(&sets)?;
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
