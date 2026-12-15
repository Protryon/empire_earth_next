use super::*;
use ee_sim::geom::graphic_store::{GraphicAllocation, GraphicMedia, GraphicTable};
use ee_sim::world::graphic_effects::{EffectRow, KINDS};
use std::sync::{Arc, Mutex};

#[test]
fn media_are_filed_by_kind_in_table_order() {
    let world = shared();
    let table = &world.graphic_effects;
    ee_gfx_geffect_sort_media(&[
        (10, Some(3)),
        (0, None),
        (11, Some(0x48)),
        (12, Some(3)),
        (13, Some(0)),
        (14, Some(u32::MAX)),
    ]);
    assert_eq!(table.kind_list(GraphicKind(3)), vec![10, 12]);
    assert_eq!(table.kind_list(GraphicKind(0)), vec![13]);
    assert_eq!((0..KINDS).map(|k| table.kind_list(GraphicKind(k as i32)).len()).sum::<usize>(), 3);
    assert_eq!(ee_gfx_geffect_kind_count(3), 2);
    assert_eq!(ee_gfx_geffect_kind_at(3, 1) as usize, 12);
    assert_eq!(ee_gfx_geffect_kind_at(3, 2), std::ptr::null_mut());
    assert_eq!(ee_gfx_geffect_kind_at(3, -1), std::ptr::null_mut());
    assert_eq!(ee_gfx_geffect_kind_count(-3), 0);
    assert_eq!(ee_gfx_geffect_kind_count(0x48), 0);
}

type Calls = Arc<Mutex<Vec<(bool, usize)>>>;
struct Media(usize, Calls);
impl GraphicMedia for Media {
    fn load_media(&self, load: bool) -> i32 {
        // Re-enter the registry during each synchronous load and unload.
        let _ = ee_gfx_geffect_count();
        self.1.lock().unwrap().push((load, self.0));
        0
    }
}

fn effect(kind: i32, id: u32, object: usize, linked: [u32; 3]) -> Option<EffectRow> {
    Some(EffectRow { fields: EeDataGraphicEffectFields { mKind: kind, mID: id, ..Default::default() }, object, linked })
}

#[test]
fn linked_graphics_and_detached_rows_share_their_last_reference() {
    let calls = Calls::default();
    let mut graphics = GraphicTable::default();
    let [a, b, c, d] = [21, 22, 51, 52].map(|id| {
        let mut owner = GraphicAllocation {
            record: Default::default(),
            parts: Default::default(),
            names: Box::new(std::array::from_fn(|_| Box::default())),
        };
        owner.record.fields.mMediaIndex = 1;
        let mut address = 0;
        graphics.push(owner, |row| {
            address = std::ptr::from_ref(&row.storage.lock().unwrap().record) as usize;
            if id == 22 {
                row.usage.set_count(1);
            }
            Media(id, Arc::clone(&calls))
        });
        address
    });
    let world = shared();
    let table = &world.graphic_effects;
    drop(world.graphics.replace(graphics, |_| {}));
    ee_gfx_geffect_sort_media(&[(c, Some(5)), (0, None), (d, Some(5))]);
    let none = [u32::MAX; 3];
    table.replace(vec![effect(1, 20, a, [3, 1, 200]), None, effect(1, 21, b, none), effect(5, 30, 0, none)]);
    let first = ee_gfx_geffect_get(0) as usize;
    let second = ee_gfx_geffect_get(2) as usize;
    let follow = ee_gfx_geffect_get(3) as usize;
    assert_ne!(first, 0);
    assert_eq!(ee_gfx_geffect_count(), 4);
    assert_eq!(ee_gfx_geffect_get(1), std::ptr::null_mut());
    assert_eq!(ee_gfx_geffect_get(4), std::ptr::null_mut());
    assert_eq!(ee_gfx_geffect_index_of(second as *const c_void), 2);
    assert_eq!(ee_gfx_geffect_index_of(std::ptr::dangling()), 4);
    assert_eq!(read_effect(first, |r| r.linked), Some([follow, 0, 0]));
    assert_eq!(table.active_fields(second as u64).map(|f| f.mKind), Some(1));
    assert_eq!(table.active_fields(1), None);
    assert_eq!(table.active_fields(0), None);
    table.load(&world.graphics, first, true, true);
    table.load(&world.graphics, second, true, true);
    ee_sim::world::effects::load_media(first, false);
    assert_eq!(
        *calls.lock().unwrap(),
        vec![(true, 21), (true, 51), (true, 52), (true, 22), (false, 21), (false, 51), (false, 52)]
    );
    assert_eq!(table.ids(), vec![20]);
    ee_sim::world::effects::retain_media(second);
    table.replace(vec![None, None]);
    assert_eq!(table.active_fields(second as u64), None);
    assert_eq!(table.fields(1), None);
    assert_eq!(read_effect(first, |_| ()), None);
    assert_eq!(read_effect(second, |r| r.fields.mID), Some(21));
    calls.lock().unwrap().clear();
    ee_sim::world::effects::load_media(second, false);
    ee_sim::world::effects::release_media(second);
    assert_eq!(read_effect(second, |_| ()), None);
    ee_sim::world::effects::load_media(second, true);
    ee_sim::world::effects::load_media(0, true);
    assert_eq!(*calls.lock().unwrap(), vec![(false, 22)]);
    table.replace(vec![]);
    assert_eq!(ee_gfx_geffect_count(), 0);
}
