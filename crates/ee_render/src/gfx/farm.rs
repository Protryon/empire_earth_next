//! Project the simulation's farm geometry onto the effect draw meshes.

use crate::gfx::mesh::Mesh;
use ee_base::math::types::{Ge3DPoint, GeVector};
pub use ee_sim::geom::farm::{self, crops, ground, EeGfxFarmField, EeGfxFarmPlace, FarmTerrain};

impl farm::FarmMesh for Mesh<'_> {
    fn point(&mut self, index: i64, point: Ge3DPoint) {
        self.point(index, point);
    }
    fn normal(&mut self, index: i64, normal: GeVector) {
        self.normal(index, normal);
    }
    fn coord(&mut self, index: i64, u: f32, v: f32) {
        self.coord(index, u, v);
    }
    fn opacity(&mut self, index: i64, opacity: f32) {
        self.opacity(index, opacity);
    }
    fn triangle(&mut self, index: i64, a: i64, b: i64, c: i64) {
        self.triangle(index, a, b, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex, EE_GFX_MESH_POINT};

    struct Flat;
    impl FarmTerrain for Flat {
        fn z(&mut self, x: u32, y: u32) -> f32 {
            (x + y) as f32 * 0.5
        }
        fn normal(&mut self, _: u32, _: u32) -> GeVector {
            GeVector { x: 0.0, y: 0.0, z: 1.0 }
        }
        fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
            (x + y) * 0.5
        }
    }

    fn field(size: i32) -> EeGfxFarmField {
        EeGfxFarmField {
            left: 10.0,
            top: 20.0,
            right: 10.0 + size as f32 - 1.0,
            bottom: 20.0 + size as f32 - 1.0,
            row_length: size + 1,
            tile_size: size as f32,
        }
    }

    #[test]
    fn the_ground_covers_every_vertex_once_per_tile_corner() {
        let f = field(3);
        let mut v = vec![EeGfxMeshVertex::default(); 16];
        let mut t = vec![EeGfxMeshTriangle::default(); 18];
        let mut m = Mesh::new(&mut v, &mut t);
        let at = ground(&f, &mut Flat, &mut m);
        assert_eq!(m.dropped, 0);
        assert!(v.iter().all(|x| x.set & EE_GFX_MESH_POINT != 0));
        assert!(t.iter().all(|x| x.set != 0));
        assert_eq!(at, Ge3DPoint { x: 11.5, y: 21.5, z: 16.0 });
        // the first tile is the bottom row's left one: its top-left vertex is 0, one unit of x per tile over 3
        assert_eq!(v[0].point.x, -0.5);
        assert_eq!(v[1].point.x, -0.5 / 3.0);
        assert_eq!(t[0].v, [4, 1, 5]);
    }

    #[test]
    fn the_crops_stand_on_the_terrain() {
        let f = field(2);
        let mut v = vec![EeGfxMeshVertex::default(); 2 * 3 * 2 * 2];
        let mut t = vec![EeGfxMeshTriangle::default(); 2 * 2 * 2 * 2];
        let mut m = Mesh::new(&mut v, &mut t);
        crops(&f, 2, 0.5, &mut Flat, &mut m);
        assert_eq!(m.dropped, 0);
        assert!(t.iter().all(|x| x.set != 0));
        // a quad's top is `height` over its foot
        assert_eq!((v[0].point.z - v[3].point.z) * 2.0, 0.5);
    }
}
