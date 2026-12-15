//! Live unit-list traversal for the computer player.
use crate::world::{PlayerView, UnitView, WorldRead};

/// Resolve the head together with the first scan. Once a callback can run,
/// resume with the prefetched successor, never from a re-read list head.
pub(super) enum Scan<'t> {
    Head(&'t WorldRead, u64),
    Next(Option<UnitView<'t>>),
    Tile(&'t WorldRead, &'t [u64]),
}

impl<'t> Scan<'t> {
    pub(super) fn new(token: &'t WorldRead, player: &PlayerView<'_>) -> Self {
        Self::Head(token, player.player().objects.mFirstUnit.raw() as u64)
    }

    /// Visit tile occupants in prepend order, skipping missing handles.
    pub(super) fn on_tile(token: &'t WorldRead, tile: crate::world::TileView<'t>) -> Self {
        Self::Tile(token, tile.as_tile().units())
    }

    /// Advance along player links: read the successor before processing
    /// the current unit. Skip nonmatches under the same borrow and release
    /// the World before the caller can invoke a host callback.
    pub(super) fn next_matching<R>(
        &mut self,
        mut select: impl FnMut(&crate::World, UnitView<'t>) -> Option<R>,
    ) -> Option<R> {
        if matches!(self, Self::Head(_, 0) | Self::Next(None)) {
            return None;
        }
        crate::world::game_hooks::with_world(|world| {
            let mut cursor = match *self {
                Self::Head(token, handle) => UnitView::of_handle_in(token, world, handle),
                Self::Next(next) => next,
                Self::Tile(token, ref mut handles) => {
                    while let Some((&handle, rest)) = handles.split_first() {
                        *handles = rest;
                        let Some(unit) = UnitView::of_handle_in(token, world, handle) else { continue };
                        if let Some(found) = select(world, unit) {
                            return Some(found);
                        }
                    }
                    return None;
                }
            };
            while let Some(unit) = cursor {
                cursor = unit.next_in(world);
                if let Some(found) = select(world, unit) {
                    *self = Self::Next(cursor);
                    return Some(found);
                }
            }
            *self = Self::Next(None);
            None
        })
    }
}

#[test]
fn scan_prefetches_one_successor_and_reads_later_links_after_the_host() {
    let f = crate::world::view_tests::fixture();
    crate::ai::ai_world_read(|token| {
        let player = PlayerView::of(token, f.player_addr as u64).unwrap();
        let mut cursor = Scan::new(token, &player);
        assert_eq!(cursor.next_matching(|_, u| Some(u.handle())), Some(f.tree_addr as u64));
        crate::world::game_hooks::with_world_mut(|world| {
            let units = world.units_mut();
            units.get_mut(f.tree_id).unwrap().rts.mNext = None;
            units.get_mut(f.soldier_id).unwrap().rts.mNext = Some(f.cargo_id);
        });
        let cargo = UnitView::of_id(token, f.cargo_id).unwrap().handle();
        let mut visited = Vec::new();
        let found = cursor.next_matching(|_, u| {
            visited.push(u.handle());
            (u.handle() == cargo).then_some(u.handle())
        });
        assert_eq!(found, Some(cargo));
        assert_eq!(visited, [f.soldier_addr as u64, cargo]);
        assert!(matches!(cursor, Scan::Next(None)));
    });
}

#[test]
fn tile_scan_skips_stale_entries_without_entering_the_player_chain() {
    let f = crate::world::view_tests::fixture();
    let mut tile = crate::world::map::Tile::default();
    tile.add_unit_raw(f.tree_addr as u64);
    tile.add_unit_raw(0);
    tile.add_unit_raw(f.soldier_addr as u64);
    crate::ai::ai_world_read(|token| {
        let mut scan = Scan::on_tile(token, crate::world::TileView::from_tile(&tile));
        assert_eq!(scan.next_matching(|_, u| Some(u.handle())), Some(f.soldier_addr as u64));
        assert_eq!(scan.next_matching(|_, u| Some(u.handle())), Some(f.tree_addr as u64));
        assert!(scan.next_matching(|_, u| Some(u.handle())).is_none());
    });
}
