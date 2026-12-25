//! The meshes that are built for the scene, as values: what a builder says of a vertex or a triangle. Storing a mesh in
//! a model (`BuiltModels::store_mesh`) changes only that; the rest stays as the model has it.
//!
//! A builder's write past the mesh is dropped and counted.

use ee_base::math::types::{Ge3DPoint, GeVector};

use crate::gfx::effects::{EeGfxColor, EeGfxTexCoord};

/// What a builder says of one vertex.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeshVertex {
    pub point: Option<Ge3DPoint>,
    pub normal: Option<GeVector>,
    pub coord: Option<EeGfxTexCoord>,
    pub color: Option<EeGfxColor>,
    pub opacity: Option<f32>,
}

/// The three vertices of one triangle, if a builder says them.
pub type MeshTriangle = Option<[u32; 3]>;

/// The mesh that a builder writes into.
pub struct Mesh<'a> {
    pub vertices: &'a mut [MeshVertex],
    pub triangles: &'a mut [MeshTriangle],
    /// Writes dropped because their index was past the arrays.
    pub dropped: u32,
}

impl<'a> Mesh<'a> {
    pub fn new(vertices: &'a mut [MeshVertex], triangles: &'a mut [MeshTriangle]) -> Mesh<'a> {
        Mesh { vertices, triangles, dropped: 0 }
    }

    fn vertex(&mut self, i: i64) -> Option<&mut MeshVertex> {
        match usize::try_from(i).ok().and_then(|i| self.vertices.get_mut(i)) {
            Some(v) => Some(v),
            None => {
                self.dropped += 1;
                None
            }
        }
    }

    pub fn point(&mut self, i: i64, p: Ge3DPoint) {
        if let Some(v) = self.vertex(i) {
            v.point = Some(p);
        }
    }

    pub fn normal(&mut self, i: i64, n: GeVector) {
        if let Some(v) = self.vertex(i) {
            v.normal = Some(n);
        }
    }

    pub fn coord(&mut self, i: i64, u: f32, w: f32) {
        if let Some(v) = self.vertex(i) {
            v.coord = Some(EeGfxTexCoord { u, v: w });
        }
    }

    pub fn color(&mut self, i: i64, c: EeGfxColor) {
        if let Some(v) = self.vertex(i) {
            v.color = Some(c);
        }
    }

    pub fn opacity(&mut self, i: i64, o: f32) {
        if let Some(v) = self.vertex(i) {
            v.opacity = Some(o);
        }
    }

    /// Triangle `p`'s three vertices.
    pub fn triangle(&mut self, p: i64, vertices: [i64; 3]) {
        match usize::try_from(p).ok().and_then(|p| self.triangles.get_mut(p)) {
            Some(t) => *t = Some(vertices.map(|i| i as u32)),
            None => self.dropped += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_past_the_arrays_are_dropped() {
        let mut v = [MeshVertex::default(); 2];
        let mut t = [None; 1];
        let mut m = Mesh::new(&mut v, &mut t);
        m.point(1, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
        m.opacity(1, 0.5);
        m.point(2, Ge3DPoint::default());
        m.opacity(-1, 0.5);
        m.triangle(0, [0, 1, 1]);
        m.triangle(1, [0, 1, 1]);
        assert_eq!(m.dropped, 3);
        let point = Some(Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
        assert_eq!(v, [MeshVertex::default(), MeshVertex { point, opacity: Some(0.5), ..MeshVertex::default() }]);
        assert_eq!(t, [Some([0, 1, 1])]);
    }
}
