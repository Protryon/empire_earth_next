//! `GEMaterial` as a whole Rust object (R4.3, sixteenth part; split from `smallobj.rs`'s 2D objects in R4.5b step 5):
//! every member of GEMaterial.cpp and of its header's inline members. A 3D model's material (`modobj.rs`): its name,
//! texture index and per-level polygon and vertex ranges; its texture slots, colour and opacity keep the loader's
//! values in the game (none, white, opaque: the renderer's loaded materials have them). Its calls on other objects are
//! the objects' host's (`smallobj::EeGeObjOp`).

use std::ffi::c_void;

use crate::ge::cppobj;
use crate::ge::smallobj::{EeGeObjHostFn, EeGeObjOp, Host};

/// A material's unsigned fields (`ee_ge_mat_get` / `ee_ge_mat_set`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGeMatField {
    /// `GetLODCount` (read only).
    LodCount = 1,
    /// `Get/SetPolygonStartingIndex(lod)`.
    PolygonStart,
    /// `Get/SetPolygonRangeLength(lod)`.
    PolygonLength,
    /// `Get/SetTextureIndex`.
    TextureIndex,
    /// `Get/SetVertexStartingIndex`.
    VertexStart,
    /// `Get/SetVertexRangeLength`.
    VertexLength,
    /// The screens (`mScreenCount`, read only: the store gate's digest).
    ScreenCount,
}

/// The material.
pub struct EeGeMat {
    host: Host,
    /// `mName` (a C++ `UString`).
    name: usize,
    /// `mColor` (red, green, blue: `GEColor`'s layout).
    color: [f32; 3],
    /// `mTextures`, one per screen (referenced).
    textures: Vec<usize>,
    /// `mPolygonStartingIndices`, one per level of detail.
    polygon_starts: Vec<u32>,
    /// `mPolygonRangeLengths`.
    polygon_lengths: Vec<u32>,
    vertex_start: u32,
    vertex_length: u32,
    texture_index: u32,
    /// `mOpacity`.
    opacity: f32,
}

/// `GEMaterial(screens, lods)`: the name, a white colour, empty texture slots, opacity 1, texture index 0. The
/// original left the polygon ranges and the vertex range uninitialized (`new unsigned long[]`): here they are 0.
///
/// # Safety
/// `host` serves `owner` until `ee_ge_mat_destroy`.
pub unsafe fn ee_ge_mat_new(host: EeGeObjHostFn, owner: *mut c_void, screens: u32, lods: u32) -> *mut EeGeMat {
    let host = Host { host, owner: owner as usize };
    let name = host.op(EeGeObjOp::StrNew, 0, 0, 0) as usize;
    Box::into_raw(Box::new(EeGeMat {
        host,
        name,
        color: [1.0; 3],
        textures: vec![0; screens as usize],
        polygon_starts: vec![0; lods as usize],
        polygon_lengths: vec![0; lods as usize],
        vertex_start: 0,
        vertex_length: 0,
        texture_index: 0,
        opacity: 1.0,
    }))
}

/// `~GEMaterial`: every screen's texture released, then the name.
///
/// # Safety
/// `p` is from `ee_ge_mat_new`; it is not used again.
pub unsafe fn ee_ge_mat_destroy(p: *mut EeGeMat) {
    let m = Box::from_raw(p);
    for &texture in &m.textures {
        if texture != 0 {
            m.host.op(EeGeObjOp::TexDereference, texture, 0, 0);
        }
    }
    m.host.op(EeGeObjOp::StrDelete, m.name, 0, 0);
}

/// `SetTexture(texture, screen)`: the old texture released, the new one referenced.
///
/// # Safety
/// `p` is live; `texture` is a texture or NULL; `screen` is one of its screens.
pub unsafe fn ee_ge_mat_set_texture(p: *mut EeGeMat, texture: *mut c_void, screen: u32) {
    let host = (*p).host;
    let textures: &Vec<usize> = &(*p).textures;
    let Some(&old) = textures.get(screen as usize) else { return };
    if old != 0 {
        host.op(EeGeObjOp::TexDereference, old, 0, 0);
    }
    let textures: &mut Vec<usize> = &mut (*p).textures;
    textures[screen as usize] = texture as usize;
    if !texture.is_null() {
        cppobj::reference(texture as usize);
    }
}

/// `GetTexture(screen)` (NULL past the screens: the original read past its array).
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_mat_texture(p: *const EeGeMat, screen: u32) -> *mut c_void {
    (&*p).textures.get(screen as usize).copied().unwrap_or(0) as *mut c_void
}

/// `GetName()`: the C++ `UString`.
pub fn ee_ge_mat_name(m: &EeGeMat) -> *mut c_void {
    m.name as *mut c_void
}

/// `SetName(name)`.
///
/// # Safety
/// `p` is live; `name` is a `UString`.
pub unsafe fn ee_ge_mat_set_name(p: *mut EeGeMat, name: *const c_void) {
    cppobj::str_assign((*p).name, name as usize)
}

/// `GetColor()`: the colour inside the object (`GEColor`'s layout).
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_mat_color(p: *mut EeGeMat) -> *mut f32 {
    (*p).color.as_mut_ptr()
}

/// `GetOpacity()`.
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_mat_opacity(p: *const EeGeMat) -> f32 {
    (*p).opacity
}

/// `SetOpacity(opacity)`.
pub fn ee_ge_mat_set_opacity(m: &mut EeGeMat, opacity: f32) {
    m.opacity = opacity
}

/// One unsigned field (`lod` for the polygon ranges; 0 past the levels: the original read past its arrays).
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_mat_get(p: *const EeGeMat, field: EeGeMatField, lod: u32) -> u32 {
    let m = &*p;
    match field {
        EeGeMatField::LodCount => m.polygon_starts.len() as u32,
        EeGeMatField::PolygonStart => m.polygon_starts.get(lod as usize).copied().unwrap_or(0),
        EeGeMatField::PolygonLength => m.polygon_lengths.get(lod as usize).copied().unwrap_or(0),
        EeGeMatField::TextureIndex => m.texture_index,
        EeGeMatField::VertexStart => m.vertex_start,
        EeGeMatField::VertexLength => m.vertex_length,
        EeGeMatField::ScreenCount => m.textures.len() as u32,
    }
}

/// Sets one unsigned field (a level past the arrays is ignored: the original wrote past them).
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_mat_set(p: *mut EeGeMat, field: EeGeMatField, lod: u32, value: u32) {
    let m = &mut *p;
    let slot = match field {
        EeGeMatField::LodCount | EeGeMatField::ScreenCount => return,
        EeGeMatField::PolygonStart => m.polygon_starts.get_mut(lod as usize),
        EeGeMatField::PolygonLength => m.polygon_lengths.get_mut(lod as usize),
        EeGeMatField::TextureIndex => Some(&mut m.texture_index),
        EeGeMatField::VertexStart => Some(&mut m.vertex_start),
        EeGeMatField::VertexLength => Some(&mut m.vertex_length),
    };
    if let Some(slot) = slot {
        *slot = value;
    }
}

/// `SizeOf()`: the original object (`object`, the C++'s size of its old layout), its name, texture slots and
/// per-level polygon ranges (`texture.rs`'s `material_size_of`).
///
/// # Safety
/// `p` is live.
pub unsafe fn ee_ge_mat_size_of(p: *const EeGeMat, object: usize, string: usize, pointer: usize, ulong: usize) -> u32 {
    let m = &*p;
    let name_size = cppobj::str_size_of(m.name);
    crate::ge::texture::material_size_of(
        object,
        string,
        name_size,
        m.textures.len() as u32,
        pointer,
        m.polygon_starts.len() as u32,
        ulong,
    )
}
