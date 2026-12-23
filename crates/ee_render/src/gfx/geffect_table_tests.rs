use super::*;
use crate::gfx::gobj_media::GraphicMedia;
use ee_sim::geom::graphic_store::GraphicDefinition;
use ee_sim::ids::GraphicObjectHandle;
use ee_sim::world::graphic_effects::{EffectRow, KINDS};
use std::sync::{Arc, Mutex};

#[test]
fn media_are_filed_by_kind_in_table_order() {
    let world = test_shared();
    let table = &world.graphic_effects;
    let graphic = |tag| GraphicObjectHandle::from_raw(tag).unwrap();
    let kinds = [(10, Some(3)), (9, None), (11, Some(0x48)), (12, Some(3)), (13, Some(0)), (14, Some(u32::MAX))];
    table.file_media(&kinds.map(|(tag, kind)| (graphic(tag), kind)));
    assert_eq!(table.kind_list(GraphicKind(3)), [10, 12].map(graphic));
    assert_eq!(table.kind_list(GraphicKind(0)), [graphic(13)]);
    assert_eq!((0..KINDS).map(|k| table.kind_list(GraphicKind(k as i32)).len()).sum::<usize>(), 3);
    assert!(table.kind_list(GraphicKind(-3)).is_empty());
    assert!(table.kind_list(GraphicKind(0x48)).is_empty());
}

type Calls = Arc<Mutex<Vec<usize>>>;
fn effect(kind: i32, id: u32, object: Option<GraphicObjectHandle>, linked: [u32; 3]) -> Option<EffectRow> {
    Some(EffectRow { fields: EeDataGraphicEffectFields { mKind: kind, mID: id, ..Default::default() }, object, linked })
}

#[test]
fn linked_graphics_and_detached_rows_share_their_last_reference() {
    let calls = Calls::default();
    let mut sim_world = ee_sim::World::new();
    let world = sim_world.shared.clone();
    let mut graphics = world.graphics.next_table();
    let [a, b, c, d] = [21, 22, 51, 52].map(|id| {
        let mut row = GraphicDefinition::default();
        row.fields.mMediaIndex = id;
        let media = GraphicMedia::with_loaded(Default::default());
        graphics.push_with_media(row, Default::default(), Some(media)).unwrap()
    });
    let table = &world.graphic_effects;
    sim_world.install_graphics(graphics);
    let graphics = sim_world.graphics();
    table.file_media(&[(c, Some(5)), (GraphicObjectHandle::from_raw(1).unwrap(), None), (d, Some(5))]);
    let none = [u32::MAX; 3];
    table.replace(vec![
        effect(1, 20, Some(a), [3, 1, 200]),
        None,
        effect(1, 21, Some(b), none),
        effect(5, 30, None, none),
    ]);
    let [first, second, follow] = [0, 2, 3].map(|index| table.id(index).unwrap());
    let unknown = GraphicEffectId::from_handle(1).unwrap();
    assert_eq!(table.count(), 4);
    assert_eq!([table.id(1), table.id(4)], [None; 2]);
    assert_eq!(table.index_of(second), 2);
    assert_eq!(table.index_of(unknown), 4);
    assert_eq!(table.read(first, |r| r.linked), Some([Some(follow), None, None]));
    assert_eq!(table.active_fields(second).map(|f| f.mKind), Some(1));
    assert_eq!(table.active_fields(unknown), None);
    assert_eq!(table.active_fields(None), None);
    let ask = |handle| {
        for row in table.media_rows(graphics, handle) {
            // Re-enter the registry during each request.
            let _ = table.count();
            let id = row.definition.fields.mMediaIndex;
            calls.lock().unwrap().push(id as usize);
        }
    };
    ask(first);
    ask(second);
    assert_eq!(*calls.lock().unwrap(), vec![21, 51, 52, 22]);
    // A replacement while processing the first row keeps its link.
    let mut pending = table.media_rows(graphics, first);
    assert!(pending.next().is_some());
    table.replace(vec![None, None]);
    assert!(pending.next().is_some());
    assert_eq!(table.active_fields(second), None);
    assert_eq!(table.fields(1), None);
    assert_eq!(table.read(second, |r| r.fields.mID), Some(21));
    calls.lock().unwrap().clear();
    ask(second);
    assert_eq!(*calls.lock().unwrap(), vec![22]);
    table.replace(vec![effect(1, 20, Some(a), [0, 1, 1]), effect(1, 21, Some(b), [0, u32::MAX, u32::MAX])]);
    let rows: Vec<_> =
        table.media_rows(graphics, table.id(0).unwrap()).take(4).map(|row| row.definition.fields.mMediaIndex).collect();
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
            object: None,
            linked: [u32::MAX; 3],
        })
    };
    table.replace(vec![row(8, 13, true), None, row(7, 12, false), row(5, 10, true)]);
    assert_eq!(table.scenario_choices(), [(8, 13), (5, 10)]);
}
