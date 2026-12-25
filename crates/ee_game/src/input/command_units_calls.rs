//! The facing arrow's mesh.
use ee_base::math::types::{Ge3DPoint, GeVector};
use ee_render::scene::mesh::{MeshTriangle, MeshVertex};
use ee_render::scene::quads::EeGfxTexCoord;

/// The arrow's corners and their texture coordinates.
const CU_POINTS: [[f32; 3]; 4] = [[-0.25, 0.5, 0.0], [0.25, 0.5, 0.0], [0.25, 0.0, 0.0], [-0.25, 0.0, 0.0]];
const CU_COORDINATES: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// The arrow's quad as the constructor wrote it into the model: each corner's point, normal (up) and texture
/// coordinate; the triangles (0, 1, 2) and (0, 2, 3).
pub(crate) fn arrow_mesh() -> (Vec<MeshVertex>, Vec<MeshTriangle>) {
    let vertices = CU_POINTS
        .iter()
        .zip(&CU_COORDINATES)
        .map(|(p, t)| MeshVertex {
            point: Some(Ge3DPoint { x: p[0], y: p[1], z: p[2] }),
            normal: Some(GeVector { x: 0.0, y: 0.0, z: 1.0 }),
            coord: Some(EeGfxTexCoord { u: t[0], v: t[1] }),
            ..MeshVertex::default()
        })
        .collect();
    let triangles = (0..2).map(|i| Some([0, i + 1, i + 2])).collect();
    (vertices, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_is_a_quad_that_shows_its_texture_once() {
        let (vertices, triangles) = arrow_mesh();
        assert_eq!(vertices[3].point, Some(Ge3DPoint { x: -0.25, y: 0.0, z: 0.0 }));
        assert_eq!(vertices[2].coord, Some(EeGfxTexCoord { u: 1.0, v: 1.0 }));
        assert_eq!(triangles, [Some([0, 1, 2]), Some([0, 2, 3])]);
    }
}
