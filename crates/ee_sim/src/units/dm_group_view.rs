//! Visibility and image snapshots from a single borrowed world.
use super::{
    dm_body::{Image, Records, Source, Viewer},
    dm_dop::{SaveRecord, SaveView},
    rec,
};
use crate::ids::{DoppelgangerId, PlayerHandle, TileHandle, UnitHandle};
use crate::tech_tree_ids::EETechKind;
use crate::world::{view::WorldView, UnitView};

fn tile(w: &crate::World, handle: TileHandle) -> Option<&crate::world::Tile> {
    let map = w.map()?;
    map.tile_by_array_index(map.array_index_of_handle(handle)? as usize)
}

impl SaveView for crate::World {
    type Tail = (super::obj_fields::EeUnitsComplexDopFields, std::sync::Arc<crate::geom::graphic_store::GraphicTable>);
    fn save_record(&self, id: DoppelgangerId) -> SaveRecord<Self::Tail> {
        let Some(image) = self.doppelganger(id) else {
            return SaveRecord::default();
        };
        let ids = rec::unit_in(self, image.base.unit.live())
            .filter(|unit| unit.rts.is_valid)
            .map(|unit| (unit.rts.unit_id, self.viewer(image.base.player.live()).id as u32));
        SaveRecord { ids, tail: image.base.is_complex.then(|| (image.complex.clone(), self.graphics().clone())) }
    }
}

impl Records for crate::World {
    fn seen_by(&self, unit: UnitHandle, player: Option<PlayerHandle>) -> bool {
        #[cfg(not(test))]
        {
            crate::combat::leaves::seen_by_in(self, Some(unit), Some(player), true)
        }
        #[cfg(test)]
        {
            let source = self.source(unit);
            source.tile.is_some_and(|tile| self.visibility(tile, self.viewer(player).id) > 1)
        }
    }
    fn tile_at(&self, x: i32, y: i32) -> Option<TileHandle> {
        self.map()?.tile(i64::from(x as u32), i64::from(y as u32))?.key()
    }
    fn snapshot_units(&self, t: TileHandle) -> Vec<UnitHandle> {
        tile(self, t).map(|t| t.units().to_vec()).unwrap_or_default()
    }
    fn image(&self, id: DoppelgangerId) -> Image {
        let Some(d) = self.doppelganger(id) else { return Image::default() };
        // An image can outlive the unit. Keep its own fields when the unit or class is gone.
        let unit = d.base.unit.live();
        let u = rec::unit_in(self, unit);
        let class = u.and_then(|u| self.class(u.unit.unit_class?));
        Image {
            unit,
            player: d.base.player.live(),
            complex: d.base.is_complex,
            tile: d.base.tile.and_then(|i| self.map()?.tile_by_array_index(i as usize)?.key()),
            at: (d.complex.tile_x as i64, d.complex.tile_y as i64),
            size: class.map_or(0, |c| c.fields.tile_size as i64),
            kind: class.map_or(0, |c| c.fields.unit_type as i64),
            owner: u.and_then(|u| self.player_key(u.rts.player?)),
            facing: u.and_then(|u| self.units().get(u.unit.complex_unit?)).map_or(0, |c| c.complex.facing as i64),
        }
    }
    fn source(&self, handle: UnitHandle) -> Source {
        let Some(u) = UnitView::from_world_handle(self, handle) else { return Source::default() };
        if !u.is_unit() {
            return Source::default();
        }
        let mut info = Source {
            tile: u.tile_in(self).and_then(|t| t.as_tile().key()),
            player: u.player_in(self).map(|p| p.key()),
            complex: u.complex_key_in(self),
            at: u.tile_or_far(),
            alive: u.hit_points() > 0,
            cloakable: u.complex_unit_in(self).is_some_and(|c| c.is_complex() && c.cloakable()),
            ..Source::default()
        };
        // Ordinary units have no part chain or cloak state of their own.
        if u.is_complex() {
            info.previous = u.previous_part_id().and_then(|id| self.units().key_of(id));
            info.next = u.next_part_id().and_then(|id| self.units().key_of(id));
            info.cloaked = u.cloakable() && u.cloaked();
        }
        if let Some(c) = u.class_in(self) {
            let k = &c.unit_class().fields;
            info.size = c.tile_size();
            info.kind = c.unit_type() as i64;
            info.category = c.category();
            info.family = c.family();
            info.transient = k.is_flare || k.is_booby_trap;
            info.scaled = k.scale != 0.;
        }
        info
    }
    fn land_building(&self, unit: UnitHandle) -> bool {
        rec::unit_in(self, unit)
            .and_then(|u| self.class(u.unit.unit_class?))
            .is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.category))
    }
    fn foundation(&self, complex: UnitHandle) -> bool {
        rec::unit_in(self, complex).is_some_and(|u| {
            u.rts.object_kind.value == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.is_foundation
        })
    }
    fn wonder(&self, unit: UnitHandle) -> bool {
        let Some(u) = UnitView::from_world_handle(self, unit) else { return false };
        let Some(class) = u.class_in(self) else { return false };
        u.player_in(self)
            .and_then(|p| p.tech_tree_in(self))
            .and_then(|t| t.node(class.technology()?))
            .and_then(|n| n.data())
            .is_some_and(|d| d.kind() == Some(EETechKind::kTechKindWonder))
    }
    fn viewer(&self, player: Option<PlayerHandle>) -> Viewer {
        let p = player.and_then(|p| self.player(self.player_id_of_addr(p)?));
        Viewer {
            id: p.map_or(0, |p| i64::from(p.raw_id())),
            saves: p.is_some_and(|p| p.rts.save_vis_map),
            current: WorldView::from_world(self)
                .is_some_and(|w| w.player(w.current_player_index() as usize).map(|p| p.key()) == player),
        }
    }
    fn player_at(&self, index: i64) -> Option<PlayerHandle> {
        rec::order_player(self, index as usize).map(|p| p.key())
    }
    fn map_size(&self) -> i64 {
        rec::order_map(self).map_or(0, |m| m.size())
    }
    fn slot(&self, t: TileHandle, index: usize) -> Option<DoppelgangerId> {
        tile(self, t)?.doppelgangers().get(index).copied()
    }
    fn visibility(&self, t: TileHandle, player: i64) -> i64 {
        tile(self, t).map_or(0, |t| i64::from(t.visibility(player as u32 as usize)))
    }
}

#[test]
fn ordinary_source_and_orphaned_image_use_only_their_own_records() {
    use crate::units::{kinds::EE_OBJECT_UNIT, obj_fields::DoppelgangerObj, obj_fields::ImageLink};
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::unit::Unit::new(false));
    unit.rts.object_kind.value = EE_OBJECT_UNIT;
    unit.rts.unit_id = 47;
    unit.rts.is_valid = true;
    unit.rts.tile_xy.get_or_insert_default()[0] = 3;
    let (id, handle) = world.units_mut().insert(unit, false);
    let info = world.source(handle);
    assert_eq!((info.at.0, info.complex, info.previous, info.next), (3, None, None, None));
    assert!(!info.cloaked);
    let mut image = DoppelgangerObj::default();
    image.base.unit = ImageLink::Live(handle);
    image.base.is_complex = true;
    image.complex.frame = 73;
    let key = world.register_doppelganger(image);
    let live = world.save_record(key);
    assert_eq!(live.ids, Some((47, 0)));
    let (tail, graphics) = live.tail.unwrap();
    assert_eq!(tail.frame, 73);
    assert!(std::sync::Arc::ptr_eq(&graphics, world.graphics()));
    world.units_mut().remove(id);
    let orphan = world.image(key);
    let record = world.save_record(key);
    assert_eq!(record.ids, None);
    let (tail, saved_graphics) = record.tail.unwrap();
    assert_eq!(tail.frame, 73);
    assert!(std::sync::Arc::ptr_eq(&graphics, &saved_graphics));
    assert_eq!(orphan.unit, Some(handle));
    world.remove_doppelganger(key);
    assert_eq!(world.image(key).unit, None);
    assert!(world.save_record(key).tail.is_none());
}
