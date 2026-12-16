//! Startup database loading for unit classes.

#[cfg(test)]
use ee_sim::world::UnitClass;

use ee_data::tables::EE_DATA_OBJECT_RECORD;
use ee_sim::units::uc_class::ClassRows;

/// Validate the count before staging rows. Trailing bytes after the
/// declared records do not form additional classes.
fn object_records(bytes: &[u8]) -> Option<&[[u8; EE_DATA_OBJECT_RECORD]]> {
    let (count, records) = bytes.split_first_chunk::<4>()?;
    let (rows, _) = records.as_chunks::<EE_DATA_OBJECT_RECORD>();
    rows.get(..u32::from_le_bytes(*count) as usize)
}

pub(super) fn load_objects() -> Result<ClassRows, u32> {
    let bytes = super::db_text::compile_table(br"db\dbobjects.dat").map_err(|_| 5710_u32)?;
    let records = object_records(&bytes).ok_or(5713_u32)?;
    Ok(ClassRows::decode(records))
}

#[cfg(test)]
use ee_sim::units::improvement::change_level_with_classes;
#[cfg(test)]
mod upgrade_level_tests {
    use super::*;

    #[test]
    fn object_records_check_count_and_incomplete_rows_before_allocation() {
        assert!(object_records(&[0; 3]).is_none());
        assert!(object_records(&u32::MAX.to_le_bytes()).is_none());
        assert_eq!(object_records(&0u32.to_le_bytes()).unwrap().len(), 0);
        let size = EE_DATA_OBJECT_RECORD;
        let mut bytes = 2u32.to_le_bytes().to_vec();
        bytes.resize(4 + 2 * size, 42);
        let rows = object_records(&bytes).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], [42; EE_DATA_OBJECT_RECORD]);
        assert_eq!(rows[1], [42; EE_DATA_OBJECT_RECORD]);
        bytes[0] = 1;
        assert_eq!(object_records(&bytes).unwrap().len(), 1);
        bytes[0] = 2;
        bytes.pop();
        assert!(object_records(&bytes).is_none());
    }

    #[test]
    fn media_reads_only_registered_upgrades_and_delete_is_idempotent() {
        use ee_sim::units::upgrade_media::{game::destroy_upgrade, MediaSlot};
        let mut upgrade = ee_sim::world::UnitClassUpgrade::new(None);
        upgrade.links.set_media_slot(MediaSlot::SelectionFirst, 123);
        let handle = crate::sim_world::with_world_mut(|w| w.register_upgrade(upgrade));
        let read = || crate::sim_world::with_world_mut(|w| w.upgrade_sound(handle, true, 0));
        assert_eq!(read(), 123);
        destroy_upgrade(crate::sim_world::cell(), handle);
        assert!(!crate::sim_world::with_world(|w| w.is_live_upgrade(handle)));
        assert_eq!(read(), 0);
        destroy_upgrade(crate::sim_world::cell(), handle);
        assert_eq!(crate::sim_world::with_world_mut(|w| w.upgrade_sound(0, true, 0)), 0);
    }

    #[test]
    fn staged_classes_resume_at_the_missing_script_and_reuse_it() {
        use core::mem::offset_of;
        use ee_data::tables::DbUnitClass;
        use ee_sim::ids::ClassId;
        let mut world = ee_sim::World::new();
        let rows = {
            let mut source = [[0; EE_DATA_OBJECT_RECORD]; 2];
            for (i, row) in source.iter_mut().enumerate() {
                row[offset_of!(DbUnitClass, mIsEnabled)] = 1;
                let kind = offset_of!(DbUnitClass, mUnitType);
                row[kind..kind + 4].copy_from_slice(&(i as i32).to_le_bytes());
                let name = offset_of!(DbUnitClass, mAIScriptName);
                row[name..name + 5].copy_from_slice(b"scout");
            }
            ClassRows::decode(&source)
        };
        let mut batch = rows.begin();
        let pending = batch.apply_in(&mut world).expect("missing script");
        assert_eq!(pending.script_name(), b"scout");
        assert!(world.class(ClassId::new(0)).is_none());
        batch.resume(pending, Box::default());
        assert!(batch.apply_in(&mut world).is_none());
        let script = |i| world.class(ClassId::new(i)).unwrap().links.mAIScript.raw();
        assert_ne!(script(0), 0);
        assert_eq!(script(0), script(1));
    }

    /// No second World borrow or database access is possible after staging.
    #[test]
    fn a_level_change_runs_inside_the_upgrade_borrow() {
        use ee_data::tables::{
            ee_data_list_clear, ee_data_list_get, ee_data_list_load, ee_data_list_record_size, EeDataList,
            SimulationData,
        };
        use ee_sim::ids::ClassId;
        let list = EeDataList::Upgrades;
        ee_data_list_load(list, 0, &vec![0; ee_data_list_record_size(list)]);
        let address = ee_data_list_get(list, 0) as usize;
        assert_ne!(address, 0);
        let mut world = ee_sim::World::new();
        world.install_data(std::sync::Arc::new(SimulationData::capture()));
        ee_data_list_clear(list);
        let table = world.data().upgrade_handle(0);
        assert_eq!(table, address);
        let mut shooter = UnitClass::new();
        shooter.links.mProjectileClass = Some(ClassId::new(1));
        shooter.links.mImprovements = ee_sim::world::unit_class_fields::UpgradeDataHandle::from_raw(table);
        let id = ClassId::new(0);
        let cls = world.unit_classes_mut().insert(id, shooter);
        let proj = world.unit_classes_mut().insert(ClassId::new(1), UnitClass::new());
        let upgrade = world.register_upgrade(ee_sim::world::UnitClassUpgrade::new(Some(id)));
        let (u, classes, data) = world.upgrade_with_data_mut(upgrade).unwrap();
        let before = u.levels[9];
        let (c, p) = u.linked_classes(classes);
        change_level_with_classes(data, u, c, p, 9, 1);
        assert_eq!(u.levels[9], before + 1);
        assert_eq!((c.unwrap().as_handle(), p.unwrap().as_handle()), (cls, proj));
    }
}
