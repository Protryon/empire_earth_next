use super::*;
use crate::ids::ClassId;

fn row(kind: i32, category: EEUnitCategory) -> ClassRow {
    row_of_number(kind, category as i32)
}
/// a row as the table may hold it, with a category of any number
fn row_of_number(kind: i32, category: i32) -> ClassRow {
    let mut row = ClassRow([0; ee_data::tables::EE_DATA_OBJECT_RECORD]);
    row.0[offset_of!(D, is_enabled)] = 1;
    set(&mut row, offset_of!(D, unit_type), kind);
    set(&mut row, offset_of!(D, category), category);
    row
}
fn set(row: &mut ClassRow, off: usize, value: i32) {
    row.0[off..off + 4].copy_from_slice(&value.to_le_bytes())
}

#[test]
fn fill_uses_animal_epoch_and_stops_at_first_calamity() {
    let mut r = row(0, EEUnitCategory::kUnitCategoryBuilding);
    set(&mut r, offset_of!(D, num_attributes), 3);
    for i in 0..3 {
        set(&mut r, offset_of!(D, attributes) + i * 4, i as i32 + 1);
    }
    let input = r.fill_input(true, Some(77), Some(9), |tech| {
        assert!(tech <= TechnologyId::new(2));
        tech == TechnologyId::new(2)
    });
    assert!(input.has_tech_node && input.has_animal && input.has_calamity_powers);
    assert_eq!((input.animal_id, input.tech_epoch), (77, 9));
    assert!(!input.has_patrol_action);
}

#[test]
fn class_rows_own_enabled_data_and_preserve_empty_slots() {
    let mut source = [
        row(1, EEUnitCategory::kUnitCategoryBuilding).0,
        row(-1, EEUnitCategory::kUnitCategoryBuilding).0,
        row(0, EEUnitCategory::kUnitCategoryResource).0,
    ];
    let rows = ClassRows::decode(&source);
    source[0].fill(0);
    assert_eq!(rows.slots, Some(3));
    assert_eq!(rows.specs.len(), 2);
    assert_eq!(rows.specs[0].row.integer(offset_of!(D, unit_type)), 1);
    assert_eq!(rows.specs[1].kind, 0);
    assert_eq!(ClassRows::decode(&[]).slots, Some(0));
    assert_eq!(ClassRows::default().slots, None);
}

#[test]
fn publish_sparse_slots_before_linking_forward_references() {
    let mut first = row(5, EEUnitCategory::kUnitCategoryBuilding);
    set(&mut first, offset_of!(D, scaffolding_type), 900);
    let specs = [first.enabled().unwrap(), row(900, EEUnitCategory::kUnitCategoryLand).enabled().unwrap()];
    assert_eq!(slot_count(2, &specs), 901);
    assert_eq!(specs[0].model(), Some(8));
    assert_eq!(row_of_number(1, 64).enabled().unwrap().model(), None);
    assert!(row(-1, EEUnitCategory::kUnitCategoryLand).enabled().is_none());
    assert!(ClassRow([0; ee_data::tables::EE_DATA_OBJECT_RECORD]).enabled().is_none());
    let mut table = UnitClassTable::default();
    table.assign_slots(901);
    for spec in &specs {
        let handle = table.alloc_pending();
        let class = table.by_handle_mut(handle).unwrap();
        class.fields = crate::units::unit_class_fields::fill_from_bytes(&spec.row.0, &Default::default());
        table.register_pending(handle);
    }
    let handle = specs[0].link(&mut table).unwrap();
    let class = table.by_handle(handle).unwrap();
    assert_eq!(class.related_ids, [None, Some(ClassId::new(900)), None, None, None, None]);
    assert!(class.fields.is_land_building_class);
}

#[test]
fn media_preserves_signed_buttons_sound_order_and_effect_slots() {
    use core::mem::offset_of;
    use ee_data::tables::DbUnitClass as D;

    let mut data = [0; ee_data::tables::EE_DATA_OBJECT_RECORD];
    for (offset, value) in [
        (offset_of!(D, button), -1i32),
        (offset_of!(D, graphic), 8),
        (offset_of!(D, creation_sound), 10),
        (offset_of!(D, acknowledge_sound1), 11),
        (offset_of!(D, acknowledge_sound2), 12),
        (offset_of!(D, selection_sound1), 13),
        (offset_of!(D, selection_sound2), 14),
        (offset_of!(D, death_sound), 15),
        (offset_of!(D, death_effect), 16),
        (offset_of!(D, blood_stain_effect), 17),
    ] {
        data[offset..offset + 4].copy_from_slice(&value.to_ne_bytes());
    }
    let media = ClassMedia::decode(&data);
    assert_eq!((media.button, media.graphic), (-1, 8));
    assert_eq!((media.creation, media.acknowledge, media.selection, media.death), (10, [11, 12], [13, 14], 15));
    assert_eq!((media.effects[0], media.effects[EFFECTS - 1]), (16, 17));
}

#[test]
fn each_class_flag_comes_from_its_own_unit_set_and_clears_on_refresh() {
    use crate::app::unit_sets::{load_record_in, DbUnitSet};
    use crate::ids::ClassId;

    let mut world = crate::World::new();
    let id = ClassId::new(1);
    let handle = world.unit_classes_mut().insert(id, crate::world::UnitClass::new());
    let sets = [9, 0x38, 0x6e, 0x71, 0x81, 0x8a, 0x97, 0x96, 0x86];
    for index in 0..=0x97 {
        let mut bytes = [0; core::mem::size_of::<DbUnitSet>()];
        if let Some(i) = sets.iter().position(|&set| set == index) {
            let unit_type = i as i32 + 1;
            bytes[core::mem::offset_of!(DbUnitSet, id)..][..4].copy_from_slice(&1_i32.to_le_bytes());
            bytes[core::mem::offset_of!(DbUnitSet, unit_types)..][..4].copy_from_slice(&unit_type.to_le_bytes());
        }
        load_record_in(&mut world, &bytes);
    }
    for active in 0..=sets.len() {
        world.unit_classes_mut().get_mut(id).unwrap().fields.unit_type = ClassId::new(active as u16 + 1);
        apply_unit_sets(world.unit_classes_mut(), handle).unwrap();
        let k = &world.class(id).unwrap().fields;
        let actual = [
            k.is_wall,
            k.is_cyber,
            k.is_horse,
            k.is_human,
            k.is_medic,
            k.is_flare,
            k.is_booby_trap,
            k.is_paratrooper_bomber,
            k.skips_line_of_fire_check,
        ];
        assert_eq!(actual, std::array::from_fn(|i| i == active));
    }
    world.unit_classes_mut().set_slot(id, None);
    assert_eq!(apply_unit_sets(world.unit_classes_mut(), handle), None);
}

#[test]
fn class_construction_keeps_research_and_names_through_registration() {
    let mut row = ClassRow([0; ee_data::tables::EE_DATA_OBJECT_RECORD]);
    row.0[..6].copy_from_slice(b"Gold\0?");
    let script = core::mem::offset_of!(ee_data::tables::DbUnitClass, ai_script_name);
    row.0[script..script + 3].copy_from_slice(b"abc");
    let last = core::mem::offset_of!(ee_data::tables::DbUnitClass, attributes) + 199 * 4;
    row.0[last..last + 4].copy_from_slice(&1337_i32.to_le_bytes());
    let tech = core::mem::offset_of!(ee_data::tables::DbUnitClass, technology);
    row.0[tech..tech + 4].copy_from_slice(&42_i32.to_le_bytes());
    assert_eq!(row.technology(), Some(TechnologyId::new(42)));
    assert_eq!(row.research(200), None);
    assert_eq!(row.research(usize::MAX), None);
    let mut table = crate::world::UnitClassTable::default();
    table.assign_slots(1);
    let handle = table.alloc_pending();
    set(&mut row, offset_of!(D, num_attributes), 1);
    set(&mut row, offset_of!(D, attributes), 1337);
    row.initialize(table.by_handle_mut(handle).unwrap());
    table.set_slot(ClassId::new(0), Some(handle));
    let class = table.by_handle(handle).unwrap();
    assert_eq!(class.ai_script_name_len(), 3);
    assert_eq!(class.name_str(), "Gold");
    assert_eq!(class.research_technologies(), &[1337].map(TechnologyId::new));
    table.clear();
    assert!(table.by_handle(handle).is_none());
}

#[test]
fn script_name_uses_the_class_copy_encoding_and_ignores_padding() {
    let mut row = ClassRow([0; ee_data::tables::EE_DATA_OBJECT_RECORD]);
    let start = core::mem::offset_of!(ee_data::tables::DbUnitClass, ai_script_name);
    row.0[start..start + 6].copy_from_slice(b"A\xffB\0CD");
    assert_eq!(row.script_name(), "A\u{fffd}B");
    row.0[start..start + 52].fill(b'z');
    assert_eq!(row.script_name(), "z".repeat(52));
}

#[test]
fn missing_script_defers_publication_and_reuses_a_recursive_load() {
    let mut world = crate::World::new();
    world.unit_classes_mut().assign_slots(4);
    let tree = world.tech_mut().global_tree();
    let first = row(1, EEUnitCategory::kUnitCategoryAmbient);
    let second = row(3, EEUnitCategory::kUnitCategoryAmbient);
    let pending = |row| Pending {
        row,
        name: "same".into(),
        links: Default::default(),
        tree,
        animal: None,
        epoch: None,
        complex: true,
    };
    let waiting = pending(&first).publish(&mut world, None).expect("file load required");
    assert!(world.class(ClassId::new(1)).is_none());
    let handle = world.scripts.get_or_publish(b"same", Some(Box::default())).unwrap().0;
    assert!(waiting.publish(&mut world, Some(Box::default())).is_none());
    assert!(pending(&second).publish(&mut world, None).is_none());
    for id in [1, 3] {
        assert_eq!(world.class(ClassId::new(id)).unwrap().links.ai_script, Some(handle));
    }
    assert!(world.class(ClassId::new(2)).is_none());
}
