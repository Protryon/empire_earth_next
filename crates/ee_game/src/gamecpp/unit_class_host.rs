//! Game resources and presentation services used by unit classes.

#[cfg(test)]
use ee_sim::world::UnitClass;

/// Validate the length prefix before reserving the DB table. A malformed
/// record count must not cause a huge allocation or publish partial rows.
fn object_records(bytes: &[u8]) -> Option<std::slice::ChunksExact<'_, u8>> {
    let (count, records) = bytes.split_first_chunk::<4>()?;
    let size = ee_data::tables::ee_data_object_record_size();
    let len = (u32::from_le_bytes(*count) as usize).checked_mul(size)?;
    Some(records.get(..len)?.chunks_exact(size))
}

#[cfg(not(test))]
fn load_objects() -> i64 {
    let Ok(bytes) = super::db_text::compile_table(br"db\dbobjects.dat") else {
        return 5710;
    };
    let Some(records) = object_records(&bytes) else {
        return 5713;
    };
    ee_data::tables::ee_data_objects_clear();
    ee_data::tables::ee_data_objects_begin(records.len());
    for (i, record) in records.enumerate() {
        ee_data::tables::ee_data_objects_load(i, record);
    }
    0
}

#[cfg(test)]
use ee_sim::units::improvement::change_level_with_classes;
#[cfg(not(test))]
pub(crate) fn uc_host(request: ee_sim::units::uc_class::UnitClassRequest<'_>) -> i64 {
    use ee_sim::units::uc_class::UnitClassRequest::*;
    match request {
        LoadObjects => load_objects(),
        Script(name) => ee_sim::units::script::get_script(name, &mut super::unit_ai_host::UnitScript::default()) as i64,
        EffectCovers { effect, player, unit, point: [x, y] } => {
            i64::from(crate::screens::area_effect_ffi::ee_screens_ae_covers(effect, u64::from(player), unit, x, y))
        }
        InView(unit) => {
            // Release the world borrow before accessing the renderer's model cache.
            let (placed, built) = crate::gamecpp::records::with_unit(unit, |u| {
                let pm = &u.physical_model;
                let placed = ee_render::model_cache::PlacedModel {
                    location: pm.location,
                    model: pm.model,
                    scale: pm.scale,
                    frame: pm.frame,
                };
                (placed, pm.built_volumes)
            });
            let ortho = crate::gamecpp::render_object::orthographic();
            let viewport = crate::gamecpp::rast::game_viewport_ref();
            i64::from(match built {
                Some(volumes) => {
                    ee_render::ge::physical::volumes_visible(&placed.location, placed.scale, &volumes, viewport, ortho)
                }
                None => placed.visible(viewport, ortho).unwrap_or(false),
            })
        }
        ResetGroupPanel => {
            let form = crate::screens::ui_objects::main_game_form();
            if !form.is_null() {
                let main_group = crate::screens::main_form_fields::main_group_key(form as usize);
                crate::gamecpp::msg_direct::main_group_reset(main_group);
            }
            0
        }
    }
}

#[cfg(test)]
mod upgrade_level_tests {
    use super::*;

    #[test]
    fn object_records_check_count_and_incomplete_rows_before_allocation() {
        assert!(object_records(&[0; 3]).is_none());
        assert!(object_records(&u32::MAX.to_le_bytes()).is_none());
        assert_eq!(object_records(&0u32.to_le_bytes()).unwrap().len(), 0);
        let size = ee_data::tables::ee_data_object_record_size();
        let mut bytes = 2u32.to_le_bytes().to_vec();
        bytes.resize(4 + 2 * size, 42);
        assert_eq!(object_records(&bytes).unwrap().collect::<Vec<_>>(), [&bytes[4..4 + size], &bytes[4 + size..]]);
        bytes.pop();
        assert!(object_records(&bytes).is_none());
    }

    #[test]
    fn media_reads_only_registered_upgrades_and_delete_is_idempotent() {
        use ee_sim::units::upgrade_media::{
            game::{destroy_upgrade, sound},
            EE_UNITS_MEDIA_SELECTION,
        };
        use ee_sim::world::unit_class_upgrade::{new_upgrade, with_upgrade, with_upgrade_mut};
        let handle = new_upgrade(None);
        with_upgrade_mut(handle, |u| u.links.set_media_slot(EE_UNITS_MEDIA_SELECTION, 123)).unwrap();
        let read = || sound(handle, true, 0);
        assert_eq!(read(), 123);
        destroy_upgrade(handle);
        assert!(with_upgrade(handle, |_| ()).is_none());
        assert_eq!(read(), 0);
        destroy_upgrade(handle);
        assert_eq!(sound(0, true, 0), 0);
    }

    /// A level change on an upgrade borrowed from the World (UPGRADE_REAPPLY, COPY_LEVELS, CHANGE_LEVEL): its class
    /// and projectile class are read before the borrow, so the change takes the World no second time (it panicked
    /// as a nested World access).
    #[test]
    fn a_level_change_runs_inside_the_upgrade_borrow() {
        use ee_data::tables::{ee_data_list_get, ee_data_list_load, ee_data_list_record_size, EeDataList};
        use ee_sim::ids::ClassId;
        let list = EeDataList::Upgrades;
        ee_data_list_load(list, 0, &vec![0; ee_data_list_record_size(list)]);
        let table = ee_data_list_get(list, 0);
        assert!(!table.is_null());
        let (cls, proj) = crate::sim_world::with_world_mut(|w| {
            let t = w.unit_classes_mut();
            let mut shooter = UnitClass::new();
            shooter.links.mProjectileClass = Some(ClassId::new(1));
            shooter.links.mImprovements = ee_sim::world::unit_class_fields::UpgradeDataHandle::from_ptr(table.cast());
            (t.insert(ClassId::new(0), shooter), t.insert(ClassId::new(1), UnitClass::new()))
        });
        let upgrade = ee_sim::world::unit_class_upgrade::new_upgrade(Some(ClassId::new(0)));
        let before = ee_sim::world::unit_class_upgrade::with_upgrade(upgrade, |u| u.levels).unwrap();
        let seen = ee_sim::world::unit_class_upgrade::with_upgrade_and_classes_mut(upgrade, |u, (c, p)| {
            change_level_with_classes(u, c, p, 9, 1);
            (c.unwrap().as_handle(), p.unwrap().as_handle())
        });
        assert_eq!(seen, Some((cls, proj)));
        let after = ee_sim::world::unit_class_upgrade::with_upgrade(upgrade, |u| u.levels).unwrap();
        assert_eq!(after[9], before[9] + 1);
        drop(ee_sim::world::unit_class_upgrade::remove_upgrade(upgrade));
        crate::sim_world::with_world_mut(|w| w.unit_classes_mut().clear());
        ee_data::tables::ee_data_list_begin(list, 0);
    }
}
