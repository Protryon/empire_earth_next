use super::*;
use ee_sim::geom::graphic_store::{GraphicAllocation, GraphicTable};
use ee_sim::world::graphic_effects::{EffectRow, KINDS};
use std::sync::{Arc, Mutex};

#[test]
fn media_are_filed_by_kind_in_table_order() {
    let world = test_shared();
    let table = &world.graphic_effects;
    table.file_media(&[(10, Some(3)), (0, None), (11, Some(0x48)), (12, Some(3)), (13, Some(0)), (14, Some(u32::MAX))]);
    assert_eq!(table.kind_list(GraphicKind(3)), vec![10, 12]);
    assert_eq!(table.kind_list(GraphicKind(0)), vec![13]);
    assert_eq!((0..KINDS).map(|k| table.kind_list(GraphicKind(k as i32)).len()).sum::<usize>(), 3);
    assert!(table.kind_list(GraphicKind(-3)).is_empty());
    assert!(table.kind_list(GraphicKind(0x48)).is_empty());
}

type Calls = Arc<Mutex<Vec<(bool, usize)>>>;
fn effect(kind: i32, id: u32, object: usize, linked: [u32; 3]) -> Option<EffectRow> {
    Some(EffectRow { fields: EeDataGraphicEffectFields { mKind: kind, mID: id, ..Default::default() }, object, linked })
}

#[test]
fn linked_graphics_and_detached_rows_share_their_last_reference() {
    let calls = Calls::default();
    let world = test_shared();
    let mut graphics = GraphicTable::default();
    let [a, b, c, d] = [21, 22, 51, 52].map(|id| {
        let mut owner = GraphicAllocation {
            record: Default::default(),
            parts: Default::default(),
            names: Box::new(std::array::from_fn(|_| Box::default())),
        };
        owner.record.fields.mMediaIndex = id;
        let handle = graphics.push(owner, &world.collision);
        if id == 22 {
            graphics.lookup(handle).unwrap().usage.set_count(1);
        }
        handle
    });
    let table = &world.graphic_effects;
    drop(world.graphics.replace(graphics, |_| {}));
    table.file_media(&[(c, Some(5)), (0, None), (d, Some(5))]);
    let none = [u32::MAX; 3];
    table.replace(vec![effect(1, 20, a, [3, 1, 200]), None, effect(1, 21, b, none), effect(5, 30, 0, none)]);
    let first = table.get(0);
    let second = table.get(2);
    let follow = table.get(3);
    assert_ne!(first, 0);
    assert_eq!(table.count(), 4);
    assert_eq!(table.get(1), 0);
    assert_eq!(table.get(4), 0);
    assert_eq!(table.index_of(second), 2);
    assert_eq!(table.index_of(1), 4);
    assert_eq!(table.read(first, |r| r.linked), Some([follow, 0, 0]));
    assert_eq!(table.active_fields(second as u64).map(|f| f.mKind), Some(1));
    assert_eq!(table.active_fields(1), None);
    assert_eq!(table.active_fields(0), None);
    let load = |handle, loading, on_demand| {
        for row in table.media_rows(&world.graphics, handle, loading, on_demand) {
            // Re-enter the registry during each synchronous load and unload.
            let _ = table.count();
            let id = row.storage.lock().unwrap().record.fields.mMediaIndex;
            calls.lock().unwrap().push((loading, id as usize));
        }
    };
    load(first, true, true);
    load(second, true, true);
    load(first, false, false);
    assert_eq!(
        *calls.lock().unwrap(),
        vec![(true, 21), (true, 51), (true, 52), (true, 22), (false, 21), (false, 51), (false, 52)]
    );
    assert_eq!(table.ids(), vec![20]);
    // A replacement while processing the first row retires its link.
    // Never prefetch and use that link after its registry entry is gone.
    let mut pending = table.media_rows(&world.graphics, first, true, false);
    assert!(pending.next().is_some());
    table.retain(second);
    table.replace(vec![None, None]);
    assert!(pending.next().is_none());
    assert_eq!(table.active_fields(second as u64), None);
    assert_eq!(table.fields(1), None);
    assert_eq!(table.read(first, |_| ()), None);
    assert_eq!(table.read(second, |r| r.fields.mID), Some(21));
    calls.lock().unwrap().clear();
    load(second, false, false);
    table.release(second);
    assert_eq!(table.read(second, |_| ()), None);
    load(second, true, false);
    load(0, true, false);
    assert_eq!(*calls.lock().unwrap(), vec![(false, 22)]);
    table.replace(vec![effect(1, 20, a, [0, 1, 1]), effect(1, 21, b, [0, u32::MAX, u32::MAX])]);
    let rows: Vec<_> = table
        .media_rows(&world.graphics, table.get(0), true, false)
        .take(4)
        .map(|row| row.storage.lock().unwrap().record.fields.mMediaIndex)
        .collect();
    assert_eq!(rows, [21, 22, 22]);
    table.replace(vec![]);
    assert_eq!(table.count(), 0);
}

#[test]
fn scenario_choices_skip_hidden_and_missing_entries_in_database_order() {
    let table = ee_sim::world::graphic_effects::GraphicEffects::default();
    let row = |id, name, listed| {
        Some(EffectRow {
            fields: EeDataGraphicEffectFields {
                mID: id,
                mNameStringId: name,
                mIsScenarioListed: listed,
                ..Default::default()
            },
            object: 0,
            linked: [u32::MAX; 3],
        })
    };
    table.replace(vec![row(8, 13, true), None, row(7, 12, false), row(5, 10, true)]);
    assert_eq!(table.scenario_choices(), [(8, 13), (5, 10)]);
}
