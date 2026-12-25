//! A tile search's storage as bytes, for the saved game (port, save version 0.276: the path manager's searches in
//! progress, `EEPathManager::SaveSearches`). The original saved no search: a loaded game asked each unit's path
//! again from its first tick, so the path came later (or another one) than in the game that was saved.
//!
//! The format is the storage's fields in their declaration order, little-endian: `i32`/`u32` as four bytes, `bool`
//! and `u8` as one, a `Vec` as its length (`u32`) and its elements, an `Option<Vec>` as a presence byte and then the
//! vector. `from_bytes` takes only what `to_bytes` wrote: a short or long buffer, a wrong version or kind, a link
//! out of the arena, lists that do not end, or tables of the wrong size give `None`.

use super::search_save::{lists_end, write_flags, write_ints, NodeLinks, SearchFields};
use crate::astar::continent_grid::TilePoint;
use crate::astar::storage::{AStarRect, Node, Storage, StorageKind, BUCKETS, NIL};
use crate::units::save_prim::NativeFields;

const VERSION: u32 = 1;
const NODE_BYTES: usize = 8 * 4; // eight words per tile node

fn write_rect(out: &mut Vec<u8>, r: AStarRect) {
    for value in [r.bottom, r.left, r.right, r.top] {
        out.extend(value.to_le_bytes());
    }
}

fn read_rect(r: &mut NativeFields<'_>) -> Option<AStarRect> {
    Some(AStarRect { bottom: r.i32()?, left: r.i32()?, right: r.i32()?, top: r.i32()? })
}

impl Storage {
    /// The storage as bytes (the module's format).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Vec::new();
        w.extend(VERSION.to_le_bytes());
        w.extend((self.kind as u32).to_le_bytes());
        w.extend((self.nodes.len() as u32).to_le_bytes());
        for n in &self.nodes {
            w.extend(n.parent.to_le_bytes());
            w.extend(n.next.to_le_bytes());
            w.extend(n.prev.to_le_bytes());
            w.extend(n.cost.to_le_bytes());
            w.extend(n.path_cost.to_le_bytes());
            w.extend(n.estimate.to_le_bytes());
            w.extend(n.tile.x.to_le_bytes());
            w.extend(n.tile.y.to_le_bytes());
        }
        w.extend(self.free.to_le_bytes());
        write_rect(&mut w, self.bounds);
        write_ints(&mut w, self.closed_table.as_deref());
        write_ints(&mut w, self.open_table.as_deref());
        for v in [
            self.fast_closed,
            self.fast_open,
            self.sorted_open,
            self.sorted_tail,
            self.path,
            self.path_cursor,
            self.current,
        ] {
            w.extend(v.to_le_bytes());
        }
        write_flags(&mut w, self.flags.as_deref());
        w.extend(self.width.to_le_bytes());
        w.extend(self.height.to_le_bytes());
        w.extend(self.bucket_count.to_le_bytes());
        w.push(u8::from(self.has_bounds));
        write_ints(&mut w, self.node_map.as_deref());
        write_rect(&mut w, self.dirty);
        w
    }

    /// A storage of `kind` from `to_bytes`' bytes; `None` for any other bytes (see the module's comment).
    pub fn from_bytes(kind: StorageKind, data: &[u8]) -> Option<Storage> {
        let mut r = NativeFields(data);
        if r.u32()? != VERSION || r.u32()? != kind as u32 {
            return None;
        }
        let count = r.count(NODE_BYTES)?;
        let mut nodes = Vec::with_capacity(count);
        for _ in 0..count {
            nodes.push(Node {
                parent: r.i32()?,
                next: r.i32()?,
                prev: r.i32()?,
                cost: r.u32()?,
                path_cost: r.i32()?,
                estimate: r.i32()?,
                tile: TilePoint { x: r.i32()?, y: r.i32()? },
            });
        }
        let mut s = Storage::new(kind);
        s.nodes = nodes;
        s.free = r.i32()?;
        s.bounds = read_rect(&mut r)?;
        s.closed_table = r.ints()?;
        s.open_table = r.ints()?;
        s.fast_closed = r.i32()?;
        s.fast_open = r.i32()?;
        s.sorted_open = r.i32()?;
        s.sorted_tail = r.i32()?;
        s.path = r.i32()?;
        s.path_cursor = r.i32()?;
        s.current = r.i32()?;
        s.flags = r.flags()?;
        s.width = r.i32()?;
        s.height = r.i32()?;
        s.bucket_count = r.i32()?;
        s.has_bounds = r.flag().ok()?;
        s.node_map = r.ints()?;
        s.dirty = read_rect(&mut r)?;
        if !r.0.is_empty() || !s.links_valid() {
            return None;
        }
        Some(s)
    }

    /// Every link (the nodes', the lists', the tables') is `NIL` or inside the arena, and the per-tile tables hold
    /// width x height entries.
    fn links_valid(&self) -> bool {
        let n = self.nodes.len() as i64;
        let ok = |i: i32| i == NIL || (i >= 0 && (i as i64) < n);
        let tiles = (self.width.max(0) as i64) * (self.height.max(0) as i64);
        let table_ok = |t: &Option<Vec<i32>>, len: Option<i64>| match t {
            None => true,
            Some(v) => v.iter().all(|&i| ok(i)) && len.is_none_or(|l| v.len() as i64 == l),
        };
        self.nodes.iter().all(|x| ok(x.parent) && ok(x.next) && ok(x.prev))
            && [
                self.free,
                self.fast_closed,
                self.fast_open,
                self.sorted_open,
                self.sorted_tail,
                self.path,
                self.path_cursor,
                self.current,
            ]
            .iter()
            .all(|&i| ok(i))
            && table_ok(&self.closed_table, None)
            && table_ok(&self.open_table, None)
            && table_ok(&self.node_map, Some(tiles))
            && self.flags.as_ref().is_none_or(|f| f.len() as i64 == tiles)
            && self.lists_end()
    }

    /// Whether every list ends and every hashed node is in its tile's bucket (the links are in the arena).
    fn lists_end(&self) -> bool {
        let link = |i: i32| {
            let n = self.node(i);
            NodeLinks { parent: n.parent, next: n.next, prev: n.prev }
        };
        let tables = [&self.closed_table, &self.open_table];
        let heads = tables.into_iter().flatten().flatten().copied();
        let lists = heads.chain([self.fast_closed, self.fast_open, self.sorted_open, self.current]);
        lists_end(self.nodes.len(), link, lists, self.free)
            && tables.into_iter().flatten().all(|table| {
                table.len() as i64 == i64::from(self.bucket_count)
                    && table.iter().zip(0..).all(|(&head, bucket)| {
                        std::iter::successors((head != NIL).then_some(head), |&i| {
                            Some(self.node(i).next).filter(|&next| next != NIL)
                        })
                        .all(|i| self.bucket(self.node(i).tile) == bucket)
                    })
            })
    }

    /// Whether a search on a map of `size` tiles a side can go on from here: the tables are there, and every node and the
    /// marked area lie on the map.
    pub(super) fn fits_map(&self, size: i32) -> bool {
        let on_map = |v: i32| (0..size).contains(&v);
        let b = self.bounds;
        [self.width, self.height] == [size; 2]
            && self.flags.is_some()
            && self.bucket_count == BUCKETS
            && self.closed_table.is_some()
            && self.open_table.is_some()
            && self.nodes.iter().all(|n| on_map(n.tile.x) && on_map(n.tile.y))
            && (!self.has_bounds || [b.bottom, b.left, b.right, b.top].into_iter().all(on_map))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astar::storage::GridKind;

    fn filled(kind: StorageKind, grid: GridKind) -> Storage {
        let mut s = Storage::new(kind);
        s.init(12, 9, grid);
        s.nodes = vec![
            Node {
                parent: NIL,
                next: 1,
                prev: NIL,
                cost: 7,
                path_cost: 3,
                estimate: 4,
                tile: TilePoint { x: 2, y: 5 },
            },
            Node { parent: 0, next: NIL, prev: 0, cost: 9, path_cost: 5, estimate: 4, tile: TilePoint { x: 3, y: 5 } },
            Node {
                parent: 1,
                next: NIL,
                prev: NIL,
                cost: 9,
                path_cost: 6,
                estimate: 3,
                tile: TilePoint { x: 4, y: 5 },
            },
        ];
        s.sorted_open = 0;
        s.sorted_tail = 1;
        s.current = 2;
        s.bounds = AStarRect { bottom: 8, left: 1, right: 10, top: 2 };
        s.has_bounds = true;
        if let Some(f) = s.flags.as_mut() {
            f[5] = 4;
            f[17] = 8;
        }
        s
    }

    fn same(a: &Storage, b: &Storage) -> bool {
        a.to_bytes() == b.to_bytes()
            && a.nodes == b.nodes
            && a.flags == b.flags
            && a.node_map == b.node_map
            && a.closed_table == b.closed_table
            && a.open_table == b.open_table
            && a.bounds == b.bounds
            && a.dirty == b.dirty
    }

    #[test]
    fn tile_node_coordinates_keep_their_signed_words_after_the_costs() {
        let tile = TilePoint { x: -3, y: 0x1234_5678 };
        for kind in [StorageKind::Hashed, StorageKind::Bounded, StorageKind::Terrain] {
            let mut storage = Storage::new(kind);
            storage.new_node(tile);
            let bytes = storage.to_bytes();
            // Version, kind and count are followed by one eight-word node.
            let end = 3 * 4 + NODE_BYTES;
            assert_eq!(&bytes[end - 8..end], &[0xfd, 0xff, 0xff, 0xff, 0x78, 0x56, 0x34, 0x12]);
            let loaded = Storage::from_bytes(kind, &bytes).unwrap();
            assert_eq!(loaded.node_tile(0), Some(tile));
            assert_eq!(loaded.to_bytes(), bytes);
        }
    }

    #[test]
    fn every_kind_round_trips() {
        for (kind, grid) in [
            (StorageKind::Hashed, GridKind::Hashed),
            (StorageKind::Bounded, GridKind::Hashed),
            (StorageKind::Terrain, GridKind::Hashed),
        ] {
            let s = filled(kind, grid);
            let b = s.to_bytes();
            let t = Storage::from_bytes(kind, &b).expect("its own bytes");
            assert!(same(&s, &t), "{kind:?}");
        }
        let empty = Storage::new(StorageKind::Hashed);
        let t = Storage::from_bytes(StorageKind::Hashed, &empty.to_bytes()).unwrap();
        assert!(same(&empty, &t));
    }

    #[test]
    fn the_restored_storage_goes_on_as_the_saved_one() {
        // the open list's next node and the path walk read the same after the round trip
        let s = filled(StorageKind::Hashed, GridKind::Hashed);
        let mut a = s.clone();
        let mut b = Storage::from_bytes(StorageKind::Hashed, &s.to_bytes()).unwrap();
        a.reset_nodes();
        b.reset_nodes();
        assert!(same(&a, &b));
    }

    #[test]
    fn a_storage_goes_on_only_on_its_own_map() {
        let mut good = Storage::new(StorageKind::Hashed);
        good.init(9, 9, GridKind::Hashed);
        let node = good.new_node(TilePoint { x: 8, y: 0 });
        good.add_open(node);
        good.extend_bounds(TilePoint { x: 8, y: 0 });
        assert!(good.fits_map(9));
        assert!(!good.fits_map(8) && !good.fits_map(10));
        let edits: [fn(&mut Storage); 6] = [
            |s| s.nodes[0].tile.x = 9,
            |s| s.nodes[0].tile.y = -1,
            |s| s.bounds.right = 9,
            |s| s.flags = None,
            |s| s.open_table = None,
            |s| s.width = 8,
        ];
        for (n, edit) in edits.into_iter().enumerate() {
            let mut bad = good.clone();
            edit(&mut bad);
            assert!(!bad.fits_map(9), "edit {n}");
        }
        // A node in another tile's bucket.
        good.nodes[0].tile.x = 7;
        assert!(Storage::from_bytes(StorageKind::Hashed, &good.to_bytes()).is_none());
    }

    #[test]
    fn other_bytes_are_refused() {
        let s = filled(StorageKind::Hashed, GridKind::Hashed);
        let b = s.to_bytes();
        assert!(Storage::from_bytes(StorageKind::Bounded, &b).is_none(), "another kind");
        for end in 0..b.len() {
            assert!(Storage::from_bytes(StorageKind::Hashed, &b[..end]).is_none(), "truncated after {end} bytes");
        }
        let mut long = b.clone();
        long.push(0);
        assert!(Storage::from_bytes(StorageKind::Hashed, &long).is_none(), "long");
        let mut version = b.clone();
        version[0] = 2;
        assert!(Storage::from_bytes(StorageKind::Hashed, &version).is_none(), "version");
        let mut link = b.clone();
        link[12..16].copy_from_slice(&5i32.to_le_bytes()); // the first node's parent, past the arena
        assert!(Storage::from_bytes(StorageKind::Hashed, &link).is_none(), "link");
        for (at, what) in [(16, "a list that does not end"), (12, "a node that comes from itself")] {
            let mut circle = b.clone();
            circle[at..at + 4].copy_from_slice(&0i32.to_le_bytes()); // the first node's next, its parent
            assert!(Storage::from_bytes(StorageKind::Hashed, &circle).is_none(), "{what}");
        }
        let mut count = b.clone();
        count[8..12].copy_from_slice(&u32::MAX.to_le_bytes()); // a node count past the buffer
        assert!(Storage::from_bytes(StorageKind::Hashed, &count).is_none(), "count");
    }
}
