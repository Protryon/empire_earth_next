//! The fixed models of the units' marks: the area-effect ring's 26 vertices and 10 triangles (a hexagon's six spokes
//! turned by -2 pi / 14 from the centre, the texture over the unit square) and the three selection rings (a strip of
//! `segments` quads, the segment count and the colour pattern by the model detail). `units.rs` makes the models from
//! these values.
//!
//! This is the renderer's, not the simulation's: nothing here is simulation state.

use ee_base::math::types::{Ge3DPoint, GeTransformation};

use crate::scene::quads::TexCoord;

/// The ring's step (-2 pi / 14).
pub(crate) const RING_STEP: f32 = -0.44879895;
/// The area-effect ring: its points and texture coordinates by vertex and its triangles' vertex indices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingModel {
    pub points: [Ge3DPoint; 26],
    pub coords: [TexCoord; 26],
    pub indices: [u32; 30],
}

pub use ee_hud::unit_marks::{selection_model, ModelDetail, RingShade, SelectionModel};

/// The ring's triangles (LoadMedia's 30 `SetVertexIndex` calls).
const RING_INDICES: [u32; 30] =
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 25, 25, 22, 23, 25, 23, 24];
/// The ring's vertices at the centre, at +x and at -x.
const RING_ZERO: [usize; 10] = [0, 3, 6, 9, 12, 15, 18, 25, 22, 23];
/// The vertex pairs at each turn of the spoke, in the original's order.
const RING_TURNS: [(usize, usize); 6] = [(13, 20), (7, 14), (1, 8), (2, 4), (5, 10), (11, 16)];

/// `LoadMedia`'s area-effect ring.
pub fn area_effect_ring() -> RingModel {
    let mut points = [Ge3DPoint::default(); 26];
    for i in RING_ZERO {
        points[i] = Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 };
    }
    points[19] = Ge3DPoint { x: 0.5, y: 0.0, z: 0.0 };
    points[24] = Ge3DPoint { x: 0.5, y: 0.0, z: 0.0 };
    points[17] = Ge3DPoint { x: -0.5, y: 0.0, z: 0.0 };
    points[21] = Ge3DPoint { x: -0.5, y: 0.0, z: 0.0 };
    let start = Ge3DPoint { x: 0.5, y: 0.0, z: 0.0 };
    let mut t = GeTransformation::IDENTITY;
    for (a, b) in RING_TURNS {
        t.revolve(RING_STEP, 0.0, 0.0);
        let p = t.apply_point(start);
        points[a] = p;
        points[b] = p;
    }
    let mut coords = [TexCoord::default(); 26];
    for (c, p) in coords.iter_mut().zip(points.iter()) {
        *c = TexCoord { u: p.x + 0.5, v: -(p.y - 0.5) };
    }
    RingModel { points, coords, indices: RING_INDICES }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_covers_every_vertex_in_the_unit_square() {
        let r = area_effect_ring();
        for (p, c) in r.points.iter().zip(r.coords.iter()) {
            assert!(p.x.abs() <= 0.5 + 1e-6 && p.y.abs() <= 0.5 + 1e-6 && p.z == 0.0, "{p:?}");
            assert!((0.0..=1.0).contains(&c.u) && (0.0..=1.0).contains(&c.v), "{c:?}");
        }
        assert!(r.indices.iter().all(|&i| i < 26));
        // the last spoke is six steps (-6 pi / 7) round: below the x axis
        assert!(r.points[11].y < 0.0 && r.points[11] == r.points[16]);
    }

    #[test]
    fn the_selection_rings_close_their_strip() {
        for (detail, segments) in [(0, 6), (1, 8), (2, 10), (5, 10), (-1, 10)] {
            let detail = ModelDetail::from_setting(detail);
            for size in 0..3 {
                let m = selection_model(detail, size);
                let n = m.points.len();
                assert_eq!(n, 2 * segments);
                assert_eq!((m.coords.len(), m.shades.len(), m.triangles.len()), (n, n, n));
                assert!(m.triangles.iter().flatten().all(|&i| (i as usize) < n));
                assert_eq!(m.triangles[n - 2..], [[n as u32 - 2, 0, n as u32 - 1], [n as u32 - 1, 0, 1]]);
                for i in 0..n / 2 {
                    let r = (m.points[2 * i].x.powi(2) + m.points[2 * i].y.powi(2)).sqrt();
                    assert!((r - 0.5).abs() < 1e-5, "{r}");
                }
            }
        }
    }
}
