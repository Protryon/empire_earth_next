//! `UGraphSeries` and `UGraph` whole in Rust (LLE lane round 7): a set of named series of integer points that the
//! post-game statistics fill and `UIGraph`/`UILineGraph` draw.
//!
//! The C++ classes keep their names and are views: `UGraphSeries` holds one [`GraphSeries`] pointer, `UGraph` an
//! [`Graph`] pointer and its three `UWideString`s (the title and the axis labels, C++ string handles).
//! A graph's series are a `Vec` of series pointers, so `UGraph::GetSeries` hands out the address of one slot as a
//! `const UGraphSeries&` (a class whose only member is that pointer), and `GetDataPoint` the address of a point,
//! laid out as `U2DPoint<long>` (x, y as the build's `long`). Like the C++ vector's, such a reference lasts until
//! the next change of its container.
//!
//! The arithmetic is the original's: `long` comparisons, the empty range 0x7fffffff..INT32_MIN, the data points
//! sorted by x then y (a total order: the sort's result is unique), `RemoveDataPoint`/`RemoveSeries` leaving the
//! range as it was, and `CombineGraph`'s value lookup with the round 1 fix (the found point's value is kept).

#![deny(unsafe_op_in_unsafe_fn)]

/// `0x7fffffff`: the minimum of an empty range.
const EMPTY_MIN: i32 = 0x7fff_ffff;
/// `INT32_MIN` (0x80000000 in the 32-bit original): the maximum of an empty range.
const EMPTY_MAX: i32 = i32::MIN as i32;

/// A data point, laid out as the C++ `U2DPoint<long>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GraphPoint {
    pub x: i32,
    pub y: i32,
}

/// A colour, laid out as the C++ `GEColor` (red, green, blue).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphColor {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
}

/// A range of x and y values (`GetMinX`.. `GetMaxY`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphRange {
    pub min_x: i32,
    pub max_x: i32,
    pub min_y: i32,
    pub max_y: i32,
}

impl GraphRange {
    const EMPTY: GraphRange = GraphRange { min_x: EMPTY_MIN, max_x: EMPTY_MAX, min_y: EMPTY_MIN, max_y: EMPTY_MAX };

    /// Widens the range to include another (each bound on its own, as the C++'s four `if`s).
    fn widen(&mut self, other: &GraphRange) {
        if other.min_x < self.min_x {
            self.min_x = other.min_x;
        }
        if other.max_x > self.max_x {
            self.max_x = other.max_x;
        }
        if other.min_y < self.min_y {
            self.min_y = other.min_y;
        }
        if other.max_y > self.max_y {
            self.max_y = other.max_y;
        }
    }
}

/// A `UGraphSeries`: its points sorted by x then y, its colour, range and enabled flag.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphSeries {
    points: Vec<GraphPoint>,
    color: GraphColor,
    range: GraphRange,
    enabled: bool,
}

impl Default for GraphSeries {
    /// `UGraphSeries()`: empty, enabled, white.
    fn default() -> Self {
        GraphSeries {
            points: Vec::new(),
            color: GraphColor { red: 1.0, green: 1.0, blue: 1.0 },
            range: GraphRange::EMPTY,
            enabled: true,
        }
    }
}

impl GraphSeries {
    /// `ClearAllDataPoints`.
    pub fn clear(&mut self) {
        self.points.clear();
        self.range = GraphRange::EMPTY;
    }

    /// `AddDataPoint`: replaces the last point when it has the same x, keeps the points sorted, recomputes the range.
    pub fn add_point(&mut self, point: GraphPoint) {
        if self.points.last().is_some_and(|last| last.x == point.x) {
            self.points.pop();
        }
        self.points.push(point);
        self.points.sort_by(|a, b| a.x.cmp(&b.x).then(a.y.cmp(&b.y)));
        self.recompute();
    }

    /// `RecomputeMinMaxValues`.
    fn recompute(&mut self) {
        self.range = GraphRange::EMPTY;
        for p in &self.points {
            let r = &mut self.range;
            if p.x < r.min_x {
                r.min_x = p.x;
            }
            if p.x > r.max_x {
                r.max_x = p.x;
            }
            if p.y < r.min_y {
                r.min_y = p.y;
            }
            if p.y > r.max_y {
                r.max_y = p.y;
            }
        }
    }

    pub fn points(&self) -> &[GraphPoint] {
        &self.points
    }

    pub fn range(&self) -> GraphRange {
        self.range
    }

    /// `GetColor`.
    pub fn color(&self) -> GraphColor {
        self.color
    }

    /// `SetColor`.
    pub fn set_color(&mut self, color: GraphColor) {
        self.color = color;
    }

    /// `GetIsEnabled`.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// `SetIsEnabled`.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// `RemoveDataPoint` (the range stays).
    pub fn remove_point(&mut self, index: usize) {
        self.points.remove(index);
    }

    /// `UGGetValueAt`: the y of the last point at or before x; false when the series is empty or x is below its
    /// (stored) minimum. Past the last point, the last point's y.
    fn value_at(&self, x: i32) -> Option<i32> {
        if self.points.is_empty() || x < self.range.min_x {
            return None;
        }
        let mut next = GraphPoint::default();
        for (i, point) in self.points.iter().enumerate() {
            next = *self.points.get(i + 1).unwrap_or(point);
            if x >= point.x && x < next.x {
                return Some(point.y);
            }
        }
        Some(next.y)
    }
}

/// A `UGraph`'s series and range.
#[derive(Clone, Debug)]
pub struct Graph {
    series: Vec<GraphSeries>,
    range: GraphRange,
}

impl Default for Graph {
    fn default() -> Self {
        Graph { series: Vec::new(), range: GraphRange::EMPTY }
    }
}

impl Graph {
    pub fn len(&self) -> usize {
        self.series.len()
    }

    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    pub fn series(&self, index: usize) -> &GraphSeries {
        &self.series[index]
    }

    pub fn range(&self) -> GraphRange {
        self.range
    }

    /// `AddSeries`: a copy of the series; the range widens to include it.
    pub fn add_series(&mut self, series: &GraphSeries) {
        let range = series.range;
        self.series.push(series.clone());
        self.range.widen(&range);
    }

    /// `ClearAllSeries`.
    pub fn clear(&mut self) {
        self.series.clear();
        self.range = GraphRange::EMPTY;
    }

    /// `RemoveSeries` (the range stays).
    pub fn remove_series(&mut self, index: usize) {
        self.series.remove(index);
    }

    pub fn set_enabled(&mut self, index: usize, enabled: bool) {
        self.series[index].enabled = enabled;
    }

    /// `RecomputeMinMaxValues`.
    fn recompute(&mut self) {
        let mut range = GraphRange::EMPTY;
        for s in &self.series {
            range.widen(&s.range);
        }
        self.range = range;
    }

    /// Copies the series and the range of `other` (the original's `operator=`).
    pub fn assign(&mut self, other: &Graph) {
        *self = other.clone();
    }

    /// `CombineGraph(other, out)`: per series index of both, `out` gets the combined series; `out`'s range is then
    /// recomputed.
    pub fn combine(&self, other: &Graph, out: &mut Graph) {
        let count = self.len().min(other.len());
        for i in 0..count {
            let series = Graph::combined(self.series(i), other.series(i));
            out.add_series(&series);
        }
        out.recompute();
    }

    /// One series of `CombineGraph`: the sum of both series' values at every x either has (a missing value is 0).
    fn combined(first: &GraphSeries, second: &GraphSeries) -> GraphSeries {
        let mut xs = GraphSeries::default();
        for point in first.points.iter().chain(second.points.iter()) {
            if !xs.points.iter().any(|p| p.x == point.x) {
                xs.add_point(*point);
            }
        }
        let mut result = GraphSeries::default();
        for point in &xs.points {
            let y1 = first.value_at(point.x).unwrap_or(0);
            let y2 = second.value_at(point.x).unwrap_or(0);
            result.add_point(GraphPoint { x: point.x, y: y1.wrapping_add(y2) });
        }
        result
    }

    /// `PruneGraph`: every series reduced to one point per x, the highest y (the first such point in order).
    pub fn prune(&mut self) {
        let mut pruned = Vec::with_capacity(self.series.len());
        for source in &self.series {
            let mut series = source.clone();
            series.clear();
            let mut xs: Vec<i32> = Vec::new();
            for point in &source.points {
                if xs.contains(&point.x) {
                    continue;
                }
                let mut best = *point;
                for other in &source.points {
                    if best.x == other.x && best.y < other.y {
                        best = *other;
                    }
                }
                xs.push(best.x);
                series.add_point(best);
            }
            pruned.push(series);
        }
        self.clear();
        for series in &pruned {
            self.add_series(series);
        }
        self.recompute();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: i32, y: i32) -> GraphPoint {
        GraphPoint { x, y }
    }

    #[test]
    fn add_point_sorts_and_replaces_the_last_x() {
        let mut s = GraphSeries::default();
        assert_eq!(s.range, GraphRange::EMPTY);
        s.add_point(p(5, 1));
        s.add_point(p(2, 7));
        s.add_point(p(5, 3)); // the last point (5, 1) has x 5: replaced
        assert_eq!(s.points, vec![p(2, 7), p(5, 3)]);
        s.add_point(p(2, 0)); // the last is (5, 3): kept, (2, 0) sorts first
        assert_eq!(s.points, vec![p(2, 0), p(2, 7), p(5, 3)]);
        assert_eq!(s.range, GraphRange { min_x: 2, max_x: 5, min_y: 0, max_y: 7 });
        s.points.remove(0);
        assert_eq!(s.range.min_y, 0, "RemoveDataPoint leaves the range");
    }

    #[test]
    fn value_at_keeps_the_found_point() {
        let mut s = GraphSeries::default();
        assert_eq!(s.value_at(0), None);
        s.add_point(p(0, 10));
        s.add_point(p(10, 20));
        s.add_point(p(20, 30));
        assert_eq!(s.value_at(-1), None);
        assert_eq!(s.value_at(0), Some(10));
        assert_eq!(s.value_at(9), Some(10));
        assert_eq!(s.value_at(10), Some(20));
        assert_eq!(s.value_at(25), Some(30));
    }

    #[test]
    fn combine_and_prune() {
        let mut a = Graph::default();
        let mut b = Graph::default();
        let mut s = GraphSeries::default();
        s.add_point(p(0, 1));
        s.add_point(p(10, 2));
        a.add_series(&s);
        s.clear();
        s.add_point(p(5, 100));
        b.add_series(&s);
        b.add_series(&s); // a has one series: one combined
        let mut out = Graph::default();
        a.combine(&b, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out.series(0).points, vec![p(0, 1), p(5, 101), p(10, 102)]);
        assert_eq!(out.range, GraphRange { min_x: 0, max_x: 10, min_y: 1, max_y: 102 });
        // combining into an input
        let a_copy = a.clone();
        a_copy.combine(&b, &mut a);
        assert_eq!(a.len(), 2);

        let mut g = Graph::default();
        let s = GraphSeries {
            points: vec![p(1, 5), p(1, 9), p(2, 3), p(1, 7)],
            color: GraphColor { red: 0.5, green: 1.0, blue: 1.0 },
            ..GraphSeries::default()
        };
        g.add_series(&s);
        g.prune();
        assert_eq!(g.series(0).points, vec![p(1, 9), p(2, 3)]);
        assert_eq!(g.series(0).color.red, 0.5);
        assert_eq!(g.range, GraphRange { min_x: 1, max_x: 2, min_y: 3, max_y: 9 });
    }

    #[test]
    fn graph_copies_are_deep() {
        let mut g = Graph::default();
        g.add_series(&GraphSeries::default());
        let mut h = Graph::default();
        h.assign(&g);
        h.set_enabled(0, false);
        assert!(g.series(0).enabled);
        assert!(!h.series(0).enabled);
        h.remove_series(0);
        assert!(h.is_empty());
        assert_eq!(h.range, GraphRange::EMPTY);
    }
}
