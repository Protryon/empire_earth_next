//! EEWorld's ghost units (game core lane, round 15; was the C++'s `EEWorld::mGhostUnits`, a
//! `std::vector<EEGhostUnit*>` at +0x9c0 whose standard-library size moved every later member of the world): the
//! placement ghosts of the build gate and the scenario editor, in the order they were added. The ghosts are the
//! world's (`World::ghost`); the list holds their ids. The ghosts' own lock (`mGhostUnitsLock`) stays the callers'
//! to hold around a walk, as before; world borrows end before media callbacks.

use crate::ids::GhostId;
use crate::units::ghost_body::Placement;
use crate::units::obj_fields::{GhostKey, GhostSnapshot};
use crate::world::game_hooks::{GameWorld, SharedWorld};
#[cfg(test)]
use std::panic::Location;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// UI visibility is independent of placement membership. Retaining a queued
/// preview must not retain the world or affect the next session's draw flag.
#[derive(Default, Debug)]
pub struct GhostPreview {
    pub section: Arc<ee_base::ts::ReentrantMutex>,
    visible: AtomicBool,
}

impl GhostPreview {
    pub fn set_visible(&self, on: bool) {
        self.visible.store(on, Ordering::Release);
    }

    fn visible(&self) -> bool {
        self.visible.load(Ordering::Acquire)
    }
}

/// Number of placement slots, including pending removals.
pub fn count_in(w: &crate::World) -> usize {
    w.app_ghosts.len()
}

/// Freeze the slot count before the first media callback. A later callback
/// may replace or remove any remaining placement, so retain only indices.
pub struct DrawCursor(std::ops::Range<usize>);

impl GhostPreview {
    pub fn draw_cursor(&self, world: &crate::World) -> DrawCursor {
        DrawCursor(0..if self.visible() { count_in(world) } else { 0 })
    }
}

impl DrawCursor {
    pub fn next_in(&mut self, world: &crate::World) -> Option<GhostSnapshot> {
        self.0.find_map(|index| window_in(world, GhostKey::Index(index), |list| list.snapshot()))
    }
}

/// The ordered suffix for indexed placement, or a single handle for an
/// unpublished ghost. Reading a slot never assumes its generation is live.
pub(crate) struct Window<'w> {
    world: &'w crate::World,
    count: usize,
    slots: &'w [GhostId],
}

impl Window<'_> {
    pub(crate) fn snapshot(&self) -> Option<GhostSnapshot> {
        GhostKey::Handle(self.slots.first()?.to_raw()).snapshot_in(self.world)
    }
    pub(crate) fn placeable(&self) -> bool {
        self.slots.first().and_then(|id| self.world.ghost(*id)).is_some_and(|g| g.fields.mCanPlace)
    }
    #[cfg(not(test))]
    pub(crate) fn pose_source(
        &self,
        turn: impl FnOnce(&crate::World, &mut ee_base::math::types::GeTransformation) -> i32,
    ) -> Option<(Placement, i32, Arc<crate::geom::graphic_store::GraphicLibrary>)> {
        let mut placement = self.placement()?;
        let index = turn(self.world, &mut placement.transformation);
        Some((placement, index, self.world.shared.graphics.clone()))
    }
    pub(crate) fn mining_site(&self) -> (Placement, bool) {
        let Some(id) = self.slots.first() else { return Default::default() };
        let Some(p) = self.placement() else { return Default::default() };
        let [x, y] = p.tile.map(|coord| i64::from(coord.wrapping_sub(1)));
        let can = self.world.map().and_then(|m| m.tile(x, y)).is_some_and(|tile| {
            let set = self.world.ghost(*id).map_or(0, |o| o.fields.mUnitSet) as u32 as usize;
            tile.units().iter().any(|&unit| {
                crate::units::rec::unit_in(self.world, unit)
                    .and_then(|u| self.world.class(u.unit.mUnitClass?))
                    .is_some_and(|c| crate::app::unit_sets::contains_in(self.world, set, c.fields.mUnitType))
            })
        });
        (p, can)
    }
    pub(crate) fn blocking_inputs(&self, [x, y]: [i32; 2]) -> Option<(u64, u64, i32)> {
        let p = self.placement().filter(|p| p.class.handle != 0)?;
        let tile = self.world.map().and_then(|m| m.tile(x.into(), y.into())).map_or(0, |t| t.as_handle());
        Some((p.player, tile, p.class.kind as i32))
    }
    #[cfg(not(test))]
    pub(crate) fn volcano_blocked(&self, [x, y]: [i32; 2]) -> bool {
        let Some(player) = self.placement().and_then(|p| p.player_id) else {
            return false;
        };
        let search =
            crate::tech::area_records::Search::Immunity(crate::tech::area_effect::EE_AREA_EFFECT_CALAMITY_IMMUNITY);
        self.world
            .shared
            .areas
            .search_in(self.world, search, player, None)
            .find_in(self.world, ee_base::math::types::Ge2DPoint { x: x as f32, y: y as f32 })
            .is_some()
    }
    pub(crate) fn placement(&self) -> Option<Placement> {
        Placement::read(self.world, self.slots.first()?.to_raw())
    }
}

/// Project a placement under its owner's terrain borrow. No media callback
/// runs between sampling the class and writing the matching generation.
pub fn locate(world: &mut crate::World, id: GhostId, position: [f32; 3]) -> Option<[i32; 2]> {
    let tile = projected_tile(world, id, position)?;
    world.ghost_mut(id)?.tile(tile[0], tile[1]);
    Some(tile)
}

/// The active map can have a hole at a valid projected coordinate.
pub(crate) fn finish_location(world: &mut crate::World, id: GhostId, position: [f32; 3]) {
    let Some([x, y]) = locate(world, id, position) else { return };
    if world.map().and_then(|map| map.tile(x.into(), y.into())).is_none() {
        world.ghost_mut(id).expect("just located").fields.mCanPlace = false;
    }
}

fn projected_tile(world: &crate::World, id: GhostId, position: [f32; 3]) -> Option<[i32; 2]> {
    use crate::units::{kinds::class_kinds_of, ucg_sea::Projection};
    let fields = &world.ghost(id)?.fields;
    let unchanged = [fields.mTileX, fields.mTileY];
    let Some(class) = fields.mUnitClass.and_then(|id| world.class(id)) else {
        return Some(unchanged);
    };
    let class = &class.fields;
    let Some(projection) =
        Projection::for_class(class_kinds_of(class.mCategory), i64::from(class.mUnitType), class.mCruiseAltitude)
    else {
        return Some(unchanged);
    };
    let rts = crate::world::WorldView::from_world(world).expect("active world").rts();
    Some(projection.tile(rts.get().mLine, position, |point| {
        let map = world.map_by_handle(rts.get().mMap.addr() as u64).expect("terrain map");
        crate::terrain::ground::ground_point(&map.terrain, point).z
    }))
}

pub(crate) fn window_in<R>(world: &crate::World, key: GhostKey, read: impl FnOnce(Window<'_>) -> R) -> R {
    let handle;
    let slots = match key {
        GhostKey::Index(start) => world.app_ghosts.get(start..).unwrap_or_default(),
        GhostKey::Handle(raw) => {
            handle = GhostId::from_raw(raw);
            handle.as_slice()
        }
    };
    read(Window { world, count: count_in(world), slots })
}

/// A gate needs three parts, ordinary placements need one.
pub(crate) fn parts<const N: usize>(world: &crate::World, index: usize) -> (usize, [Option<GhostId>; N]) {
    window_in(world, GhostKey::Index(index), |list| {
        (list.count, std::array::from_fn(|offset| list.slots.get(offset).copied()))
    })
}

/// [`at`] operating directly on `w`.
pub fn at_in(w: &crate::World, i: usize) -> Option<GhostId> {
    w.app_ghosts.get(i).copied()
}

/// Append a placement after its final edit.
pub fn push_in(w: &mut crate::World, ghost: GhostId) {
    w.app_ghosts.push(ghost);
}

/// Take the last placement ghost, including a stale entry.
pub fn pop_in(w: &mut crate::World) -> Option<GhostId> {
    w.app_ghosts.pop()
}

/// A ghost is registered before its first media callback and removed after
/// its last one. Both boundaries need the current player, class and camera.
#[derive(Clone, Copy)]
pub(crate) enum MediaStep {
    Create { kind: usize, player: u64 },
    DestroyNext { finished: Option<GhostId> },
}

/// A callback may reenter the game. Keep the queue belonging to the same
/// world that supplied the player and class without retaining a world borrow.
pub(crate) struct GhostMedia {
    pub id: GhostId,
    pub placement: Placement,
    pub owner: Arc<SharedWorld>,
}

impl MediaStep {
    fn prepare(self, w: &mut crate::World) -> Option<GhostMedia> {
        let mut id = match self {
            Self::Create { kind, player } => {
                let mut obj = crate::units::obj_fields::GhostObj { preview_owned: true, ..Default::default() };
                obj.reset();
                obj.fields.mUnitClass = w.unit_classes().handle_at(kind).and_then(|h| w.unit_classes().id_of_handle(h));
                obj.fields.mPlayer = crate::units::player_objects::HumanPlayerHandle::from_raw(player as usize);
                w.register_ghost(obj)
            }
            Self::DestroyNext { finished } => {
                if let Some(id) = finished {
                    w.remove_ghost(id);
                }
                pop_in(w)?
            }
        };
        // A destructor can reenter, remove a ghost, or append another one.
        // A newly registered ghost is always live and is not yet on the list.
        loop {
            if !w.ghost(id).is_some_and(|ghost| ghost.preview_owned) {
                id = pop_in(w)?;
                continue;
            }
            if let Some(p) = Placement::read(w, id.to_raw()) {
                // The preload check only appends warnings to the player. Run it
                // during registration, before handing off to reentrant media.
                #[cfg(not(test))]
                if let Self::Create { kind, player } = self {
                    if p.free_camera {
                        crate::units::player_rest::media_check(w, player, kind as i32, false);
                    }
                }
                return Some(GhostMedia { id, placement: p, owner: Arc::clone(&w.shared) });
            }
            if matches!(self, Self::Create { .. }) {
                return None;
            }
            id = pop_in(w)?;
        }
    }

    pub(crate) fn begin(self, world: &dyn GameWorld) -> Option<GhostMedia> {
        world.update(|w| self.prepare(w))
    }
}

/// The caller holds the preview section for this walk. End each world
/// borrow before media callbacks, then resume from the live tail.
/// Borrowed fixture records leave the list without media callbacks or deletion.
pub fn clear_locked(world: &dyn GameWorld) {
    let mut destroyed = None;
    while let Some(GhostMedia { id, placement, owner }) =
        (MediaStep::DestroyNext { finished: destroyed.take() }).begin(world)
    {
        #[cfg(not(test))]
        crate::units::ghost_more::destroy(world, placement, &owner);
        #[cfg(test)]
        let _ = (placement, owner);
        destroyed = Some(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::game_hooks::{with_world, with_world_mut};

    fn clear(owner: &dyn GameWorld) {
        let preview = with_world(|w| w.shared.ghost_units.clone());
        let _guard = preview.section.lock();
        clear_locked(owner);
    }

    fn count() -> usize {
        with_world(count_in)
    }
    fn at(index: usize) -> Option<GhostId> {
        with_world(|w| at_in(w, index))
    }

    struct Fixture;
    impl GameWorld for Fixture {
        fn read(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            with_world(f);
        }
        fn write(&self, _: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            with_world_mut(f);
        }
    }
    use crate::units::obj_fields::{GhostEdit, GhostObj};

    fn with_ghost_mut<R>(target: impl Into<GhostEdit>, edit: impl FnOnce(&mut GhostObj) -> R) -> Option<R> {
        with_world_mut(|world| target.into().apply(world, edit))
    }

    #[test]
    fn draw_freezes_bounds_but_resolves_each_remaining_record_after_callbacks() {
        let preview = GhostPreview::default();
        let add = |x| {
            let id = with_world_mut(|w| w.register_ghost(Default::default()));
            with_ghost_mut(GhostEdit::Publish(id.to_raw()), |g| g.fields.mTileX = x).unwrap();
            id
        };
        add(1);
        let b = add(2);
        assert!(with_world(|w| preview.draw_cursor(w).next_in(w)).is_none());
        preview.set_visible(true);
        let mut records = with_world(|w| preview.draw_cursor(w));
        assert_eq!(with_world(|w| records.next_in(w)).unwrap().fields.mTileX, 1);
        with_ghost_mut(b.to_raw(), |g| {
            g.fields.mTileX = 7;
            g.fields.mCanPlace = true;
        });
        assert!(with_world(|w| window_in(w, GhostKey::Index(1), |list| list.placeable())));
        assert_eq!(
            with_world(|w| window_in(w, GhostKey::Handle(b.to_raw()), |list| list.placement())).unwrap().tile[0],
            7
        );
        add(3);
        assert_eq!(with_world(|w| records.next_in(w)).unwrap().fields.mTileX, 7);
        assert!(with_world(|w| records.next_in(w)).is_none());
        with_world_mut(|w| {
            let first = at_in(w, 0).unwrap();
            w.remove_ghost(first).unwrap();
        });
        let mut records = with_world(|w| preview.draw_cursor(w));
        let draws = std::iter::from_fn(|| with_world(|w| records.next_in(w)));
        assert_eq!(draws.map(|g| g.fields.mTileX).collect::<Vec<_>>(), [7, 3]);
        preview.set_visible(false);
        clear(&Fixture);
    }

    #[test]
    fn stale_and_null_placement_commands_leave_the_replacement_untouched() {
        let mut world = crate::World::new();
        let stale = world.register_ghost(Default::default());
        world.remove_ghost(stale).unwrap();
        let current = world.register_ghost(Default::default());
        world.ghost_mut(current).unwrap().tile(9, 14);
        assert!(GhostKey::Handle(0).snapshot_in(&world).is_none());
        for handle in [0, stale.to_raw()] {
            assert!(GhostEdit::Update(handle).apply(&mut world, |o| o.position([1.; 3])).is_none());
        }
        assert_eq!(locate(&mut world, stale, [2.; 3]), None);
        assert_eq!(locate(&mut world, current, [2.; 3]), Some([9, 14]));
    }

    #[test]
    fn placement_borrows_only_its_own_map_and_checks_the_ghost_generation() {
        use crate::ids::ClassId;
        let mut world = crate::World::new();
        let class = ClassId::new(1);
        let mut fields = crate::world::UnitClass::new();
        fields.fields.mUnitType = 1;
        world.unit_classes_mut().insert(class, fields);
        let mut unit = Box::new(crate::world::Unit::new(false));
        unit.unit.mUnitClass = Some(class);
        let (_, handle) = world.units_mut().insert(unit, false);
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.mSize = 2;
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (index, tile) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        map.tile_mut(0, 0).unwrap().add_unit_raw(handle);
        world.install_map(map);
        let mut set = [0u8; 184];
        set[0x68] = 1;
        crate::app::unit_sets::load_record_in(&mut world, &set);
        let id = world.register_ghost(Default::default());
        let ghost = world.ghost_mut(id).unwrap();
        ghost.tile(1, 1);
        ghost.fields.mUnitClass = Some(class);
        ghost.fields.mCanPlace = true;
        let slots = [id];
        let list = Window { world: &world, count: 1, slots: &slots };
        assert!(list.mining_site().1);
        assert_eq!(list.blocking_inputs([0, 0]), Some((0, tile, 1)));
        assert_eq!(list.blocking_inputs([0, 1]), Some((0, 0, 1)));
        assert!(world.map_mut().unwrap().tile_mut(0, 0).unwrap().remove_unit_raw(handle));
        world.ghost_mut(id).unwrap().fields.mUnitClass = None;
        finish_location(&mut world, id, [0.; 3]);
        assert!(!world.ghost(id).unwrap().fields.mCanPlace);
        world.remove_ghost(id).unwrap();
        let replacement = world.register_ghost(Default::default());
        world.ghost_mut(replacement).unwrap().fields.mCanPlace = true;
        finish_location(&mut world, id, [0.; 3]);
        assert!(world.ghost(replacement).unwrap().fields.mCanPlace);
        let list = Window { world: &world, count: 1, slots: &slots };
        assert!(!list.mining_site().1);
        assert_eq!(list.blocking_inputs([0, 0]), None);
    }

    #[test]
    fn placement_publishes_the_final_tile_and_never_edits_a_reused_slot() {
        let id = with_world_mut(|w| w.register_ghost(Default::default()));
        let publish = GhostEdit::Publish(id.to_raw());
        with_ghost_mut(publish, |g| g.fields.mTileX = 23).unwrap();
        let replacement = with_world_mut(|w| {
            assert_eq!(w.ghost(at_in(w, 0).unwrap()).unwrap().fields.mTileX, 23);
            w.remove_ghost(id).unwrap();
            w.register_ghost(Default::default())
        });
        assert_eq!(with_ghost_mut(publish, |_| panic!("stale handle")), None::<()>);
        assert_eq!(at(1), Some(id));
        clear(&Fixture);
        with_world_mut(|w| {
            assert!(w.remove_ghost(replacement).is_some());
        });
    }

    #[test]
    fn ghost_sections_belong_to_individual_worlds_and_allow_reentrant_clears() {
        use crate::world::game_hooks::WorldAccess;
        let first = with_world(|w| Arc::clone(&w.shared));
        let other = WorldAccess::new(crate::World::new());
        let _guard = first.ghost_units.section.lock();
        assert!(with_world(|w| Arc::ptr_eq(&first.ghost_units, &w.shared.ghost_units)));
        first.ghost_units.set_visible(true);
        assert!(!other.shared().ghost_units.visible());
        first.ghost_units.set_visible(false);
        assert!(!std::sync::Arc::ptr_eq(&first.ghost_units, &other.shared().ghost_units));
        with_ghost_mut(GhostEdit::Publish(GhostId::from_parts(1, 1).to_raw()), |_| ());
        clear(&Fixture);
        assert_eq!(count(), 0);
    }

    #[test]
    fn clearing_a_mixed_preview_does_not_delete_borrowed_ghosts() {
        let (owned, borrowed) = with_world_mut(|world| {
            let owned = MediaStep::Create { kind: 0, player: 0 }.prepare(world).unwrap().id;
            let borrowed = world.register_ghost(Default::default());
            push_in(world, owned);
            push_in(world, borrowed);
            (owned, borrowed)
        });
        clear(&Fixture);
        with_world_mut(|world| {
            assert_eq!(count_in(world), 0);
            assert!(world.ghost(owned).is_none());
            assert!(world.remove_ghost(borrowed).is_some());
        });
    }

    #[test]
    fn creation_captures_the_staged_owner_before_publication() {
        let mut w = crate::World::new();
        let mut owner = Box::new(crate::world::Player::new());
        owner.rts.mPlayerID = 9;
        let player = w.register_unplaced_player(owner);
        let GhostMedia { id, placement: snapshot, owner } =
            MediaStep::Create { kind: 1, player }.prepare(&mut w).unwrap();
        assert!(Arc::ptr_eq(&owner, &w.shared));
        assert_eq!(snapshot.player_id, Some(9));
        assert_eq!(snapshot.player, player);
        assert!(w.ghost(id).is_some());
        assert_eq!(count_in(&w), 0);
        push_in(&mut w, id);
        let GhostMedia { id: last, placement, owner: teardown } =
            MediaStep::DestroyNext { finished: None }.prepare(&mut w).unwrap();
        assert!(Arc::ptr_eq(&owner, &teardown));
        assert!(!Arc::ptr_eq(&teardown, &crate::World::new().shared));
        assert_eq!(last, id);
        assert_eq!(placement.player_id, Some(9));
        assert!(MediaStep::DestroyNext { finished: Some(last) }.prepare(&mut w).is_none());
        assert!(w.ghost(id).is_none());
    }

    #[test]
    fn destruction_skips_stale_ids_and_visits_a_reentrant_placement_first() {
        let mut w = crate::World::new();
        let first = MediaStep::Create { kind: 0, player: 0 }.prepare(&mut w).unwrap().id;
        let last = MediaStep::Create { kind: 0, player: 0 }.prepare(&mut w).unwrap().id;
        push_in(&mut w, first);
        push_in(&mut w, last);
        push_in(&mut w, last);
        w.ghost_mut(last).unwrap().fields.mNoMedia = true;
        let next_live = |w: &mut crate::World, finished| {
            MediaStep::DestroyNext { finished }.prepare(w).map(|m| (m.id, m.placement))
        };
        let (removed, snapshot) = next_live(&mut w, None).unwrap();
        assert_eq!(removed, last);
        assert!(w.remove_ghost(last).is_some());
        let extra = MediaStep::Create { kind: 0, player: 0 }.prepare(&mut w).unwrap().id;
        push_in(&mut w, extra);
        assert!(snapshot.no_media);
        assert!(!w.ghost(extra).unwrap().fields.mNoMedia);
        assert_eq!(next_live(&mut w, Some(last)).map(|(id, _)| id), Some(extra));
        assert!(w.ghost(extra).is_some());
        assert_eq!(next_live(&mut w, Some(extra)).map(|(id, _)| id), Some(first));
        assert!(w.ghost(extra).is_none());
        assert_eq!(next_live(&mut w, Some(first)).map(|(id, _)| id), None);
        assert!(w.ghost(first).is_none());
    }

    #[test]
    fn the_ghosts_keep_their_order_and_pop_from_the_back() {
        let preview = GhostPreview::default();
        let (a, b) = (GhostId::from_parts(0, 1), GhostId::from_parts(1, 1));
        assert_eq!(count(), 0);
        let mut w = crate::World::new();
        assert!(pop_in(&mut w).is_none());
        with_ghost_mut(GhostEdit::Publish(a.to_raw()), |_| ());
        with_ghost_mut(GhostEdit::Publish(b.to_raw()), |_| ());
        assert_eq!((count(), at(0), at(1), at(2)), (2, Some(a), Some(b), None));
        push_in(&mut w, a);
        push_in(&mut w, b);
        assert_eq!(pop_in(&mut w), Some(b));
        assert_eq!(pop_in(&mut w), Some(a));
        preview.set_visible(true);
        let (count_at_gate, gate) = with_world(|w| parts::<3>(w, 0));
        assert_eq!(count_at_gate, 2);
        assert_eq!(gate, [Some(a), Some(b), None]);
        assert_eq!(with_world(|w| parts::<3>(w, 1)).1, [Some(b), None, None]);
        assert_eq!(with_world(|w| parts::<3>(w, usize::MAX)).1, [None; 3]);
        assert_eq!((count(), preview.visible()), (2, true));
        clear(&Fixture);
        assert_eq!((count(), preview.visible()), (0, true));
        preview.set_visible(false);
        assert_eq!(count(), 0);
    }
}
