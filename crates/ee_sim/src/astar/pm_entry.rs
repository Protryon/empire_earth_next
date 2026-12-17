//! The path manager's two bounded searches as their callers make them (the paths lane's round 1; were
//! `EEPathManager::FindPath` and `FindBoundedPath` in EEPathManager.cpp): each one its PMRQ record (kinds 3 and 4:
//! the inputs, then the outputs, in the C++'s word order) around the manager's call (27, 28). The results are Rust
//! lists; the C++ callers left (the storm, the classic_lua wall planner) take them through `ee_path_find_path`.

use crate::astar::continent_grid::TilePoint;
use crate::astar::path_splice::EePathPoint;

/// A bounded tile search's window (`EEAIAStarBounds`: top, left, bottom, right).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EePathWindow {
    pub top: i32,
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
}

/// The PMRQ words of a search's inputs and outputs (pm_capture.rs's open scope).
pub(crate) struct Words(pub Vec<u32>);

impl Words {
    pub fn i(&mut self, v: i32) -> &mut Self {
        self.0.push(v as u32);
        self
    }
    pub fn tile(&mut self, x: i32, y: i32) -> &mut Self {
        self.i(x).i(y)
    }
    pub fn tiles(&mut self, t: &[TilePoint]) -> &mut Self {
        self.i(t.len() as i32);
        for p in t {
            self.tile(p.x, p.y);
        }
        self
    }
    pub fn points(&mut self, p: &[EePathPoint]) -> &mut Self {
        self.i(p.len() as i32);
        for q in p {
            self.0.extend([q.x.to_bits(), q.y.to_bits(), q.z.to_bits()]);
        }
        self
    }
}

/// `FindPath`'s input words: the unit's id, the ends, the window (top, left, bottom, right), the kind, the step
/// limit, whether there is a modifier and whether the visited tiles are asked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn find_path_inputs(
    unit_id: u32,
    from: (i32, i32),
    to: (i32, i32),
    b: EePathWindow,
    kind: i32,
    revs: i32,
    modifier: bool,
    visited: bool,
) -> Vec<u32> {
    let mut w = Words(Vec::new());
    w.i(unit_id as i32).tile(from.0, from.1).tile(to.0, to.1).i(b.top).i(b.left).i(b.bottom).i(b.right);
    w.i(kind).i(revs).i(modifier as i32).i(visited as i32);
    w.0
}

/// `FindBoundedPath`'s input words: the unit's id, the kind, the ends, the margin and the (empty) path.
pub(crate) fn bounded_inputs(unit_id: u32, kind: i32, from: (i32, i32), to: (i32, i32), margin: i32) -> Vec<u32> {
    let mut w = Words(Vec::new());
    w.i(unit_id as i32).i(kind).tile(from.0, from.1).tile(to.0, to.1).i(margin).points(&[]);
    w.0
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::astar::pm_capture::bounded;
    fn put(record: &mut crate::app::capture_record::Record, words: &[u32]) {
        for &word in words {
            record.u32(word);
        }
    }

    /// `FindPath(unit, map, from, to, window, path, kind, revs, modifier, visited)` of the game's manager: the
    /// path, and the visited tiles when `visited`.
    ///
    /// # Safety
    /// `unit` 0 or a live complex unit, `map` the live map.
    #[allow(clippy::too_many_arguments)]
    pub fn find_path_visited(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        map: u64,
        from: (i32, i32),
        to: (i32, i32),
        b: EePathWindow,
        kind: i32,
        revs: i32,
        modifier: Option<crate::astar::modifier_obj::TilePlan>,
        visited: bool,
    ) -> (Vec<TilePoint>, Vec<TilePoint>) {
        let search = WindowSearch { unit, from, to, window: b, kind, revs, modifier, visited };
        find_path_with_map(owner, search, |_| (map, ())).1
    }

    pub(crate) struct WindowSearch {
        pub unit: u64,
        pub from: (i32, i32),
        pub to: (i32, i32),
        pub window: EePathWindow,
        pub kind: i32,
        pub revs: i32,
        pub modifier: Option<crate::astar::modifier_obj::TilePlan>,
        pub visited: bool,
    }

    pub(crate) fn find_path_with_map<I>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        search: WindowSearch,
        select_map: impl FnOnce(&crate::World) -> (u64, I),
    ) -> (I, (Vec<TilePoint>, Vec<TilePoint>)) {
        let WindowSearch { unit, from, to, window: b, kind, revs, modifier, visited } = search;
        let (input, result) = bounded(
            owner,
            3,
            unit,
            select_map,
            |id, record| {
                put(record, &find_path_inputs(id, from, to, b, kind, revs, modifier.is_some(), visited));
            },
            |host, map, capture| {
                let mut path: Vec<TilePoint> = Vec::new();
                let mut seen: Vec<TilePoint> = Vec::new();
                let window = [b.bottom, b.left, b.right, b.top];
                crate::astar::pm_bounded::find_path(
                    host,
                    unit,
                    map,
                    from,
                    to,
                    window,
                    &mut path,
                    i64::from(kind),
                    i64::from(revs),
                    modifier,
                    visited.then_some(&mut seen),
                );
                if let Some(record) = capture {
                    let mut w = Words(Vec::new());
                    w.tiles(&path);
                    if visited {
                        w.tiles(&seen);
                    }
                    put(record, &w.0);
                }
                (path, seen)
            },
        );
        (input, result.unwrap_or_default())
    }

    /// [`find_path_visited`] without the visited tiles.
    ///
    /// # Safety
    /// As [`find_path_visited`].
    #[allow(clippy::too_many_arguments)]
    pub fn find_path(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        map: u64,
        from: (i32, i32),
        to: (i32, i32),
        b: EePathWindow,
        kind: i32,
        revs: i32,
        modifier: Option<crate::astar::modifier_obj::TilePlan>,
    ) -> Vec<TilePoint> {
        // SAFETY: the caller's contract
        find_path_visited(owner, unit, map, from, to, b, kind, revs, modifier, false).0
    }

    /// `FindBoundedPath(unit, map, kind, from, to, path, margin)`: whether it reached `to`, and the path (start first).
    ///
    /// # Safety
    /// `unit` 0 or a live complex unit, `map` the live map.
    pub fn find_bounded_path(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        map: u64,
        kind: i32,
        from: (i32, i32),
        to: (i32, i32),
        margin: i32,
    ) -> (bool, Vec<EePathPoint>) {
        bounded(
            owner,
            4,
            unit,
            |_| (map, ()),
            |id, record| {
                put(record, &bounded_inputs(id, kind, from, to, margin));
            },
            |host, map, capture| {
                let (reached, path) =
                    crate::astar::pm_bounded::find_bounded_path(host, unit, map, i64::from(kind), from, to, margin);
                if let Some(record) = capture {
                    let mut w = Words(Vec::new());
                    w.i(reached as i32).points(&path);
                    put(record, &w.0);
                }
                (reached, path)
            },
        )
        .1
        .unwrap_or_default()
    }
}

#[cfg(not(test))]
pub use game::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_paths_inputs_in_the_cpp_order() {
        let b = EePathWindow { top: 1, left: 2, bottom: 3, right: 4 };
        let w = find_path_inputs(0xffff_ffff, (5, 6), (7, 8), b, 0xb, 200, true, false);
        assert_eq!(w, vec![0xffff_ffff, 5, 6, 7, 8, 1, 2, 3, 4, 0xb, 200, 1, 0]);
        let w = find_path_inputs(9, (-1, 0), (0, 0), b, 4, 0x6e, false, true);
        assert_eq!(&w[..3], &[9, (-1i32) as u32, 0]);
        assert_eq!(&w[11..], &[0, 1]);
    }

    #[test]
    fn bounded_inputs_end_with_the_empty_path() {
        assert_eq!(bounded_inputs(3, 2, (1, 1), (4, 5), 50), vec![3, 2, 1, 1, 4, 5, 50, 0]);
    }

    #[test]
    fn the_outputs_words() {
        let mut w = Words(Vec::new());
        w.tiles(&[TilePoint { x: 1, y: -2 }]).points(&[EePathPoint { x: 1.5, y: 0.0, z: -0.25 }]);
        assert_eq!(w.0, vec![1, 1, (-2i32) as u32, 1, 1.5f32.to_bits(), 0, (-0.25f32).to_bits()]);
    }
}
