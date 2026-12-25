//! Stretch the tracer model to its queued length and width in DrawPass6.

use ee_base::math::types::Ge3DPoint;

use crate::scene::quads::EeGfxTexCoord;

/// The beam model's stretch along its length (`DrawPass6`: 1.15 times the beam).
const LENGTH_STRETCH: f32 = 1.15;

/// One vertex of the beam model as `DrawPass6` stretches it: its point and texture coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxBeamVertex {
    pub point: Ge3DPoint,
    pub coord: EeGfxTexCoord,
}

/// A y stretched to a beam of `length` (the model's vertices and its sub-models' internal transforms).
pub fn stretch_y(y: f32, length: f32) -> f32 {
    y * length * LENGTH_STRETCH
}

/// `DrawPass6`'s stretch of the model's vertices: y to the length, x to the width, u scrolled.
pub fn stretch(vertices: &mut [EeGfxBeamVertex], length: f32, width: f32, scroll: f32) {
    for v in vertices {
        v.point.y = stretch_y(v.point.y, length);
        v.point.x *= width;
        v.coord.u += scroll;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretch_scales_vertices_and_scrolls_texture() {
        let mut v =
            [EeGfxBeamVertex { point: Ge3DPoint { x: 2.0, y: 1.0, z: 3.0 }, coord: EeGfxTexCoord { u: 0.25, v: 1.0 } }];
        stretch(&mut v, 2.0, 0.5, 0.5);
        assert_eq!(v[0].point, Ge3DPoint { x: 1.0, y: 2.3, z: 3.0 });
        assert_eq!(v[0].coord, EeGfxTexCoord { u: 0.75, v: 1.0 });
    }
}
