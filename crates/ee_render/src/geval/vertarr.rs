//! The vertex layouts, the colour packing and the arrays: the C++ `GEVertexArray` (type 0 [`StandardVertexArray`],
//! type 1 [`StdColorVertexArray`]), whose objects these are. The layouts are
//! the GPU's: `Dx7Vertex` is `GXVERTEX` (stride 0x20), `Dx7StdColorVertex` is `GXVERTEX_STD_COLOR` (stride 0x24).
//! Moved from ee_dx7 in R4.3 part 17, when the renderer's DX7StandardVertexArray, DX7StdColorVertexArray and
//! DX7PolygonArray trampolines were merged into the two GE classes (ee_dx7 re-exports this module as `vertex`). The
//! two vertex records keep `repr(C)` and the GPU strides; the arrays hand out their vertices as slices only.

/// `GXVERTEX`: position, normal, one texture coordinate.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dx7Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub nx: f32,
    pub ny: f32,
    pub nz: f32,
    pub tu: f32,
    pub tv: f32,
}

/// `GXVERTEX_STD_COLOR`: position, normal, a packed ARGB colour, one texture coordinate.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dx7StdColorVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub nx: f32,
    pub ny: f32,
    pub nz: f32,
    pub color: u32,
    pub tu: f32,
    pub tv: f32,
}

const _: () = assert!(core::mem::size_of::<Dx7Vertex>() == 0x20);
const _: () = assert!(core::mem::size_of::<Dx7StdColorVertex>() == 0x24);

/// One vertex as `SetVertex` takes it: the colour and opacity as 0..1 (unclamped).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub opacity: f32,
}

impl From<Vertex> for Dx7StdColorVertex {
    /// `SetVertex`'s packing: the opacity as alpha.
    fn from(v: Vertex) -> Self {
        let [x, y, z] = v.point;
        let [nx, ny, nz] = v.normal;
        let [tu, tv] = v.uv;
        let [r, g, b] = v.color.map(unit_to_byte);
        Dx7StdColorVertex { x, y, z, nx, ny, nz, color: pack_argb(r, g, b, unit_to_byte(v.opacity)), tu, tv }
    }
}

/// `UMFloatToLong`: round to nearest, ties to even (x87 `fistp` / `lrintf` in the default mode). An unrepresentable
/// value gives the x87 "integer indefinite", `i32::MIN` (x86-64 `lrintf` too; only garbage colours reach this).
#[inline]
pub fn round_to_int(value: f32) -> i32 {
    let rounded = value.round_ties_even();
    if (-2_147_483_648.0..2_147_483_648.0).contains(&rounded) {
        rounded as i32
    } else {
        i32::MIN
    }
}

/// A 0..1 colour component as its byte value, times 255 [`round_to_int`] (unclamped).
#[inline]
pub fn unit_to_byte(value: f32) -> i32 {
    round_to_int(value * 255.0)
}

/// `GXRGBA(r, g, b, a)` on [`round_to_int`] values: unclamped, each component shifted into place and wrapped to 32
/// bits exactly as the C++ macro's `unsigned long` arithmetic did (components above 255 bleed into the next byte).
#[inline]
pub const fn pack_argb(r: i32, g: i32, b: i32, a: i32) -> u32 {
    ((a as u32) << 24) | pack_rgb(r, g, b)
}

/// `GXRGB_MAKE(r, g, b)`: as [`pack_argb`], with no alpha.
#[inline]
pub const fn pack_rgb(r: i32, g: i32, b: i32) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// A packed colour with its red, green and blue replaced (unclamped: [`pack_rgb`]'s overflow reaches the alpha byte).
#[inline]
pub const fn with_rgb(color: u32, r: i32, g: i32, b: i32) -> u32 {
    (color & 0xff00_0000) | pack_rgb(r, g, b)
}

/// A packed colour with its alpha byte replaced, keeping the 24 bits below it.
#[inline]
pub const fn with_alpha(color: u32, a: i32) -> u32 {
    ((a as u32) << 24) | (color & 0x00ff_ffff)
}

/// The 1/255 of `DX7StdColorVertexArray`'s colour reads.
const K_SCALE: f32 = 1.0 / 255.0;

/// A `GEVertexArray` of [`Dx7Vertex`]: no colour (reads give white, opacity 1; writes of colour and opacity are
/// ignored).
pub struct StandardVertexArray {
    vertices: Vec<Dx7Vertex>,
}

impl StandardVertexArray {
    pub fn new(size: usize) -> Self {
        StandardVertexArray { vertices: vec![Dx7Vertex::default(); size] }
    }

    pub fn len(&self) -> usize {
        self.vertices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    pub fn vertices(&self) -> &[Dx7Vertex] {
        &self.vertices
    }

    /// `CopyFrom`: as many vertices as both arrays hold.
    pub fn copy_from(&mut self, other: &StandardVertexArray) {
        let n = self.vertices.len().min(other.vertices.len());
        self.vertices[..n].copy_from_slice(&other.vertices[..n]);
    }

    /// Reads give white whatever the vertex.
    pub fn color(&self, _index: usize) -> [f32; 3] {
        [1.0, 1.0, 1.0]
    }

    pub fn normal(&self, index: usize) -> [f32; 3] {
        let v = &self.vertices[index];
        [v.nx, v.ny, v.nz]
    }

    pub fn opacity(&self, _index: usize) -> f32 {
        1.0
    }

    pub fn point(&self, index: usize) -> [f32; 3] {
        let v = &self.vertices[index];
        [v.x, v.y, v.z]
    }

    pub fn texture_coordinate(&self, index: usize) -> [f32; 2] {
        let v = &self.vertices[index];
        [v.tu, v.tv]
    }

    pub fn set_normal(&mut self, index: usize, [nx, ny, nz]: [f32; 3]) {
        let v = &mut self.vertices[index];
        (v.nx, v.ny, v.nz) = (nx, ny, nz);
    }

    pub fn set_point(&mut self, index: usize, [x, y, z]: [f32; 3]) {
        let v = &mut self.vertices[index];
        (v.x, v.y, v.z) = (x, y, z);
    }

    pub fn set_texture_coordinate(&mut self, index: usize, [tu, tv]: [f32; 2]) {
        let v = &mut self.vertices[index];
        (v.tu, v.tv) = (tu, tv);
    }
}

/// A `GEVertexArray` of [`Dx7StdColorVertex`].
pub struct StdColorVertexArray {
    vertices: Vec<Dx7StdColorVertex>,
}

impl StdColorVertexArray {
    pub fn new(size: usize) -> Self {
        StdColorVertexArray { vertices: vec![Dx7StdColorVertex::default(); size] }
    }

    pub fn len(&self) -> usize {
        self.vertices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    pub fn vertices(&self) -> &[Dx7StdColorVertex] {
        &self.vertices
    }

    pub fn copy_from(&mut self, other: &StdColorVertexArray) {
        let n = self.vertices.len().min(other.vertices.len());
        self.vertices[..n].copy_from_slice(&other.vertices[..n]);
    }

    /// `GetColor`: the red, green and blue bytes as 0..1.
    pub fn color(&self, index: usize) -> [f32; 3] {
        let c = self.vertices[index].color;
        [((c >> 16) & 0xff) as f32 * K_SCALE, ((c >> 8) & 0xff) as f32 * K_SCALE, (c & 0xff) as f32 * K_SCALE]
    }

    pub fn normal(&self, index: usize) -> [f32; 3] {
        let v = &self.vertices[index];
        [v.nx, v.ny, v.nz]
    }

    /// `GetOpacity`: the alpha byte as 0..1.
    pub fn opacity(&self, index: usize) -> f32 {
        (self.vertices[index].color >> 24) as f32 * K_SCALE
    }

    pub fn point(&self, index: usize) -> [f32; 3] {
        let v = &self.vertices[index];
        [v.x, v.y, v.z]
    }

    pub fn texture_coordinate(&self, index: usize) -> [f32; 2] {
        let v = &self.vertices[index];
        [v.tu, v.tv]
    }

    /// `SetColor`: unclamped, keeping the alpha byte.
    pub fn set_color(&mut self, index: usize, color: [f32; 3]) {
        let v = &mut self.vertices[index];
        let [r, g, b] = color.map(unit_to_byte);
        v.color = with_rgb(v.color, r, g, b);
    }

    pub fn set_normal(&mut self, index: usize, [nx, ny, nz]: [f32; 3]) {
        let v = &mut self.vertices[index];
        (v.nx, v.ny, v.nz) = (nx, ny, nz);
    }

    /// `SetOpacity`: the alpha byte (unclamped), keeping the colour bits below it.
    pub fn set_opacity(&mut self, index: usize, opacity: f32) {
        let v = &mut self.vertices[index];
        v.color = with_alpha(v.color, unit_to_byte(opacity));
    }

    pub fn set_point(&mut self, index: usize, [x, y, z]: [f32; 3]) {
        let v = &mut self.vertices[index];
        (v.x, v.y, v.z) = (x, y, z);
    }

    pub fn set_texture_coordinate(&mut self, index: usize, [tu, tv]: [f32; 2]) {
        let v = &mut self.vertices[index];
        (v.tu, v.tv) = (tu, tv);
    }

    /// `SetVertex`: every field, with the opacity as alpha.
    pub fn set_vertex(&mut self, index: usize, vertex: Vertex) {
        self.vertices[index] = vertex.into();
    }
}

// ---- the C++ GEVertexArray's object (R4.3 part 17: the renderer's DX7StandardVertexArray and
// DX7StdColorVertexArray trampolines merged into the GE class; the polygon arrays went with the GE models, R4.5b step 6)

/// A `GEVertexArray`'s vertex layout (`GetType()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexKind {
    /// Type 0: `GXVERTEX`, no colour.
    Standard,
    /// Type 1: `GXVERTEX_STD_COLOR`.
    Color,
}

/// A `GEVertexArray` type number other than 0 and 1 (the rasterizer makes only these).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownVertexKind(pub u32);

impl TryFrom<u32> for VertexKind {
    type Error = UnknownVertexKind;

    /// The C++ type number: 0 standard, 1 coloured.
    fn try_from(number: u32) -> Result<Self, Self::Error> {
        match number {
            0 => Ok(VertexKind::Standard),
            1 => Ok(VertexKind::Color),
            _ => Err(UnknownVertexKind(number)),
        }
    }
}

/// A `GEVertexArray`: its vertices in the GPU layout of its kind. A standard array reads white, opacity 1, and
/// ignores colour and opacity writes.
pub enum VertexArray {
    Standard(StandardVertexArray),
    Color(StdColorVertexArray),
}

impl VertexArray {
    /// `new GEVertexArray(type, count)`.
    pub fn new(kind: VertexKind, size: usize) -> VertexArray {
        match kind {
            VertexKind::Standard => VertexArray::Standard(StandardVertexArray::new(size)),
            VertexKind::Color => VertexArray::Color(StdColorVertexArray::new(size)),
        }
    }

    /// `GetType()`.
    pub fn kind(&self) -> VertexKind {
        match self {
            VertexArray::Standard(_) => VertexKind::Standard,
            VertexArray::Color(_) => VertexKind::Color,
        }
    }

    /// `GetSize()`.
    pub fn len(&self) -> usize {
        match self {
            VertexArray::Standard(v) => v.len(),
            VertexArray::Color(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn color(&self, index: usize) -> [f32; 3] {
        match self {
            VertexArray::Standard(v) => v.color(index),
            VertexArray::Color(v) => v.color(index),
        }
    }

    pub fn normal(&self, index: usize) -> [f32; 3] {
        match self {
            VertexArray::Standard(v) => v.normal(index),
            VertexArray::Color(v) => v.normal(index),
        }
    }

    pub fn opacity(&self, index: usize) -> f32 {
        match self {
            VertexArray::Standard(v) => v.opacity(index),
            VertexArray::Color(v) => v.opacity(index),
        }
    }

    pub fn point(&self, index: usize) -> [f32; 3] {
        match self {
            VertexArray::Standard(v) => v.point(index),
            VertexArray::Color(v) => v.point(index),
        }
    }

    pub fn texture_coordinate(&self, index: usize) -> [f32; 2] {
        match self {
            VertexArray::Standard(v) => v.texture_coordinate(index),
            VertexArray::Color(v) => v.texture_coordinate(index),
        }
    }

    /// `SetColor`: ignored by a standard array.
    pub fn set_color(&mut self, index: usize, color: [f32; 3]) {
        if let VertexArray::Color(v) = self {
            v.set_color(index, color);
        }
    }

    pub fn set_normal(&mut self, index: usize, normal: [f32; 3]) {
        match self {
            VertexArray::Standard(v) => v.set_normal(index, normal),
            VertexArray::Color(v) => v.set_normal(index, normal),
        }
    }

    /// `SetOpacity`: ignored by a standard array.
    pub fn set_opacity(&mut self, index: usize, opacity: f32) {
        if let VertexArray::Color(v) = self {
            v.set_opacity(index, opacity);
        }
    }

    pub fn set_point(&mut self, index: usize, point: [f32; 3]) {
        match self {
            VertexArray::Standard(v) => v.set_point(index, point),
            VertexArray::Color(v) => v.set_point(index, point),
        }
    }

    pub fn set_texture_coordinate(&mut self, index: usize, uv: [f32; 2]) {
        match self {
            VertexArray::Standard(v) => v.set_texture_coordinate(index, uv),
            VertexArray::Color(v) => v.set_texture_coordinate(index, uv),
        }
    }

    /// `CopyFrom(other)`: as many vertices as both hold (the original cast `other` to its own class: arrays of two
    /// kinds copy nothing here, where the original misread the other's vertices).
    pub fn copy_from(&mut self, other: &VertexArray) {
        match (self, other) {
            (VertexArray::Standard(x), VertexArray::Standard(y)) => x.copy_from(y),
            (VertexArray::Color(x), VertexArray::Color(y)) => x.copy_from(y),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Golden values: printed by a scratch C++ generator (not checked in): `lrintf` and the GX.h macros on these inputs,
    // compiled with clang-cl -O1, the same evaluation as the shipped C++.
    #[test]
    fn round_to_int_rounds_ties_to_even_like_lrintf() {
        for (input, expected) in [
            (0.0f32, 0),
            (0.5, 0),
            (1.5, 2),
            (2.5, 2),
            (-0.5, 0),
            (-1.5, -2),
            (-2.5, -2),
            (254.5, 254),
            (255.0, 255),
            (127.49999, 127),
            (1_048_576.5, 1_048_576),
            (2_147_483_500.0, 2_147_483_520),
        ] {
            assert_eq!(round_to_int(input), expected, "{input}");
        }
    }

    #[test]
    fn round_to_int_out_of_range_is_x87_indefinite() {
        assert_eq!(round_to_int(3e20), i32::MIN);
        assert_eq!(round_to_int(-3e20), i32::MIN);
        assert_eq!(round_to_int(f32::NAN), i32::MIN);
    }

    #[test]
    fn color_packing_goldens() {
        assert_eq!(pack_argb(255, 0, 128, 64), 0x40ff_0080);
        assert_eq!(pack_argb(300, 256, 0, 255), 0xff00_0000 | (300 << 16) | (256 << 8));
        assert_eq!(pack_argb(-1, 0, 0, 255), 0xffff_0000);
        assert_eq!(pack_rgb(12, 34, 56), 0x000c_2238);
        assert_eq!(pack_rgb(256, 0, 0), 0x0100_0000);
    }

    #[test]
    fn standard_array_reads_and_ignores_colour() {
        let mut a = StandardVertexArray::new(3);
        assert_eq!(a.len(), 3);
        assert_eq!(a.color(1), [1.0, 1.0, 1.0]);
        assert_eq!(a.opacity(1), 1.0);
        a.set_point(1, [1.0, 2.0, 3.0]);
        a.set_normal(1, [4.0, 5.0, 6.0]);
        a.set_texture_coordinate(1, [7.0, 8.0]);
        assert_eq!(a.point(1), [1.0, 2.0, 3.0]);
        assert_eq!(a.normal(1), [4.0, 5.0, 6.0]);
        assert_eq!(a.texture_coordinate(1), [7.0, 8.0]);
    }

    #[test]
    fn standard_copy_takes_the_shorter() {
        let mut a = StandardVertexArray::new(2);
        let mut b = StandardVertexArray::new(4);
        b.set_point(0, [1.0, 1.0, 1.0]);
        b.set_point(1, [2.0, 2.0, 2.0]);
        b.set_point(3, [3.0, 3.0, 3.0]);
        a.copy_from(&b);
        assert_eq!(a.point(1), [2.0, 2.0, 2.0]);
        let mut c = StandardVertexArray::new(4);
        c.set_point(3, [9.0, 9.0, 9.0]);
        c.copy_from(&a);
        assert_eq!(c.point(1), [2.0, 2.0, 2.0]);
        assert_eq!(c.point(3), [9.0, 9.0, 9.0], "beyond the shorter array untouched");
    }

    #[test]
    fn color_array_packing_goldens() {
        let mut a = StdColorVertexArray::new(4);
        a.set_vertex(
            0,
            Vertex {
                point: [1.0, 2.0, 3.0],
                normal: [0.0, 1.0, 0.0],
                uv: [0.25, 0.75],
                color: [1.0, 0.5, 0.25],
                opacity: 0.5,
            },
        );
        // RGBA(lrintf(255), lrintf(127.5)=128, lrintf(63.75)=64, lrintf(127.5)=128)
        assert_eq!(a.vertices()[0].color, 0x80ff_8040);
        assert_eq!(a.point(0), [1.0, 2.0, 3.0]);
        assert_eq!(a.normal(0), [0.0, 1.0, 0.0]);
        assert_eq!(a.texture_coordinate(0), [0.25, 0.75]);
        let k: f32 = 1.0 / 255.0;
        assert_eq!(a.color(0), [255.0 * k, 128.0 * k, 64.0 * k]);
        assert_eq!(a.opacity(0), 128.0 * k);
        // SetColor keeps alpha; SetOpacity keeps colour; both unclamped in the same wrap
        a.set_color(0, [2.0, 0.0, 0.0]);
        assert_eq!(a.vertices()[0].color, 0x8000_0000 | (510u32 << 16));
        a.set_opacity(0, 0.0);
        assert_eq!(a.vertices()[0].color, 0x00fe_0000, "the opacity write keeps only the low 24 bits");
    }

    #[test]
    fn a_vertex_array_dispatches_by_kind() {
        let mut color = VertexArray::new(VertexKind::Color, 4);
        let mut standard = VertexArray::new(VertexKind::Standard, 4);
        assert_eq!((color.kind(), standard.kind(), color.len()), (VertexKind::Color, VertexKind::Standard, 4));
        assert_eq!(VertexKind::try_from(2), Err(UnknownVertexKind(2)));
        assert_eq!(VertexKind::try_from(1), Ok(VertexKind::Color));
        color.set_color(2, [1.0, 0.0, 1.0]);
        color.set_opacity(2, 1.0);
        standard.set_color(2, [0.0, 0.0, 0.0]);
        standard.set_opacity(2, 0.0);
        assert_eq!((color.color(2), color.opacity(2)), ([1.0, 0.0, 1.0], 1.0));
        assert_eq!((standard.color(2), standard.opacity(2)), ([1.0, 1.0, 1.0], 1.0));
        color.set_point(1, [4.0, 5.0, 6.0]);
        let mut copy = VertexArray::new(VertexKind::Color, 2);
        copy.copy_from(&color);
        assert_eq!(copy.point(1), [4.0, 5.0, 6.0]);
        standard.copy_from(&color);
        assert_eq!(standard.point(1), [0.0, 0.0, 0.0], "arrays of two kinds copy nothing");
    }
}
