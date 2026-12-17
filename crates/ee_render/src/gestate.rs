//! The Graphics Engine's named integer constants (render states, pixel formats, surface types, text alignment) that
//! the old GE/DX7 paths and the game still pass as numbers; each comment gives the evidence for its name,
//! "(provisional name)" marks an inferred one. The enums nothing read (texture addressing and filters, draw styles,
//! font qualities and styles, clip planes, image file types, terrain water and clip flags) went on 2026-12-16. Each
//! enum's variants are the original's names without their `k` prefix.

/// GERasterizer::SetBlending source / destination factors: DX7Rasterizer::SetBlending 0x1000b4ea maps each to the
/// Direct3D 7 D3DBLEND_* value (the SDK names).
/// The variants are the original's `kBlend...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendFactor {
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 0 -> D3DBLEND_ZERO
    Zero = 0,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 1 -> D3DBLEND_ONE
    One = 1,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 2 -> D3DBLEND_SRCCOLOR
    SrcColor = 2,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 3 -> D3DBLEND_INVSRCCOLOR
    InvSrcColor = 3,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 4 -> D3DBLEND_SRCALPHA
    SrcAlpha = 4,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 5 -> D3DBLEND_INVSRCALPHA
    InvSrcAlpha = 5,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 6 -> D3DBLEND_DESTALPHA
    DestAlpha = 6,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 7 -> D3DBLEND_INVDESTALPHA
    InvDestAlpha = 7,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 8 -> D3DBLEND_DESTCOLOR
    DestColor = 8,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 9 -> D3DBLEND_INVDESTCOLOR
    InvDestColor = 9,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 10 -> D3DBLEND_SRCALPHASAT
    SrcAlphaSat = 10,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 11 -> D3DBLEND_BOTHSRCALPHA
    BothSrcAlpha = 11,
    /// DX7Rasterizer::SetBlending 0x1000b4ea: 12 -> D3DBLEND_BOTHINVSRCALPHA
    BothInvSrcAlpha = 12,
}

/// GERasterizer::SetZCompare / SetAlphaTestingCompareState functions: DX7Rasterizer::SetZCompare 0x1000c910 and
/// SetAlphaTestingCompareState 0x1000b26c map each to D3DCMP_* (the SDK names).
/// The variants are the original's `kCompare...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareFunction {
    /// DX7Rasterizer::SetZCompare 0x1000c910: 0 -> D3DCMP_NEVER
    Never = 0,
    /// DX7Rasterizer::SetZCompare 0x1000c910: 1 -> D3DCMP_LESS
    Less = 1,
    /// DX7Rasterizer::SetZCompare 0x1000c910: 2 -> D3DCMP_LESSEQUAL
    LessEqual = 2,
    /// DX7Rasterizer::SetZCompare 0x1000c910: 3 -> D3DCMP_EQUAL
    Equal = 3,
    /// DX7Rasterizer::SetZCompare 0x1000c910: 4 -> D3DCMP_NOTEQUAL
    NotEqual = 4,
    /// DX7Rasterizer::SetZCompare 0x1000c910: 5 -> D3DCMP_GREATEREQUAL
    GreaterEqual = 5,
    /// DX7Rasterizer::SetZCompare 0x1000c910: 6 -> D3DCMP_GREATER
    Greater = 6,
    /// DX7Rasterizer::SetZCompare 0x1000c910: 7 -> D3DCMP_ALWAYS
    Always = 7,
}

/// GERasterizer::SetCulling / mCulling: DX7Rasterizer::SetCulling 0x1000b7e7 maps 1 -> D3DCULL_CW, 2 -> D3DCULL_CCW, anything else -> D3DCULL_NONE.
/// The variants are the original's `kCull...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CullMode {
    /// DX7Rasterizer::SetCulling 0x1000b7e7: default -> D3DCULL_NONE
    None = 0,
    /// DX7Rasterizer::SetCulling 0x1000b7e7: 1 -> D3DCULL_CW
    Cw = 1,
    /// DX7Rasterizer::SetCulling 0x1000b7e7: 2 -> D3DCULL_CCW
    Ccw = 2,
}

/// The variants are the original's `kPixelFormat...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PixelFormatId {
    /// DX7Screen gPixelFormats[0] RGB|ALPHAPIXELS 32: 00ff0000/0000ff00/000000ff/ff000000 (provisional name)
    #[default]
    A8R8G8B8 = 0,
    /// DX7Screen gPixelFormats[1] RGB 32: 00ff0000/0000ff00/000000ff (provisional name)
    X8R8G8B8 = 1,
    /// DX7Screen gPixelFormats[2] RGB|ALPHAPIXELS 16: 0f00/00f0/000f/f000 (provisional name)
    A4R4G4B4 = 2,
    /// DX7Screen gPixelFormats[3] RGB|ALPHAPIXELS 16: 7c00/03e0/001f/8000 (provisional name)
    A1R5G5B5 = 3,
    /// DX7Screen gPixelFormats[4] RGB|ALPHAPIXELS 16: f800/07c0/003e/0001 (provisional name)
    R5G5B5A1 = 4,
    /// DX7Screen gPixelFormats[5] RGB 16: 7c00/03e0/001f (provisional name)
    X1R5G5B5 = 5,
    /// DX7Screen gPixelFormats[6] RGB 16: f800/07c0/003e (provisional name)
    R5G5B5X1 = 6,
    /// DX7Screen gPixelFormats[7] RGB 16: f800/07e0/001f (provisional name)
    R5G6B5 = 7,
    /// DX7Screen gPixelFormats[8] FOURCC DXT1 (provisional name)
    Dxt1 = 8,
    /// DX7Screen gPixelFormats[9] ZBUFFER 32 (provisional name)
    Z32 = 9,
    /// DX7Screen gPixelFormats[10] ZBUFFER 24 (provisional name)
    Z24 = 10,
    /// DX7Screen gPixelFormats[11] ZBUFFER 16 (provisional name)
    Z16 = 11,
    /// CreateSurface type 3: tries 0xb (16), then 0xa (24), then 9 (32) (provisional name)
    ZPrefer16 = 12,
    /// CreateSurface type 3: tries 9 (32), then 0xa (24), then 0xb (16) (provisional name)
    ZPrefer32 = 13,
    /// EnumVideoModeCallback: default when no gPixelFormats entry matches the mode (provisional name)
    Unknown = 14,
}

impl PixelFormatId {
    /// Every format, by value (`ALL[n] as u32 == n`).
    pub const ALL: [Self; 15] = [
        Self::A8R8G8B8,
        Self::X8R8G8B8,
        Self::A4R4G4B4,
        Self::A1R5G5B5,
        Self::R5G5B5A1,
        Self::X1R5G5B5,
        Self::R5G5B5X1,
        Self::R5G6B5,
        Self::Dxt1,
        Self::Z32,
        Self::Z24,
        Self::Z16,
        Self::ZPrefer16,
        Self::ZPrefer32,
        Self::Unknown,
    ];

    /// The format numbered `value`, if there is one.
    pub fn from_u32(value: u32) -> Option<Self> {
        Self::ALL.get(value as usize).copied()
    }
}

/// GETStage::mColorMode / mAlphaMode (GETexture::SetStageColorMode / SetStageAlphaMode): DX7Rasterizer::SetTexture
/// 0x1000bec0 sets the stage-0 D3DTSS_COLOROP/ALPHAOP and arguments per mode. Names are provisional from the D3D setup.
/// The variants are the original's `kStageOp...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StageOperation {
    /// DX7Rasterizer::SetTexture: 0 -> D3DTOP_SELECTARG2, arg2 D3DTA_DIFFUSE (provisional name)
    #[default]
    Diffuse = 0,
    /// DX7Rasterizer::SetTexture: 1 -> D3DTOP_SELECTARG1, arg1 D3DTA_TEXTURE (provisional name)
    Texture = 1,
    /// DX7Rasterizer::SetTexture: 2 -> D3DTOP_MODULATE texture x D3DTA_DIFFUSE (provisional name)
    Modulate = 2,
    /// DX7Rasterizer::SetTexture: 3 -> D3DTOP_MODULATE texture x D3DTA_CURRENT (provisional name)
    ModulateCurrent = 3,
}

/// The variants are the original's `kSurface...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceType {
    /// DX7Screen::CreateSurface 0x1000d7e4: 0 -> DDSCAPS_PRIMARYSURFACE (provisional name)
    #[default]
    Primary = 0,
    /// DX7Screen::CreateSurface 0x1000d7e4: 1 -> DDSCAPS_OFFSCREENPLAIN | DDSCAPS_VIDEOMEMORY (provisional name)
    Offscreen = 1,
    /// DX7Screen::CreateSurface 0x1000d7e4: 2 -> DDSCAPS_PRIMARYSURFACE | DDSCAPS_FLIP | DDSCAPS_COMPLEX, back buffer count (provisional name)
    FlippingPrimary = 2,
    /// DX7Screen::CreateSurface 0x1000d7e4: 3 -> DDSCAPS_ZBUFFER (provisional name)
    ZBuffer = 3,
    /// DX7Screen::CreateSurface 0x1000d7e4: 4 -> DDSCAPS_OFFSCREENPLAIN | DDSCAPS_SYSTEMMEMORY (provisional name)
    SystemMemory = 4,
    /// DX7Screen::CreateSurface 0x1000d7e4: 5 -> DDSCAPS_TEXTURE (provisional name)
    Texture = 5,
    /// DX7Screen::CreateSurface 0x1000d7e4: 6 -> DDSCAPS_TEXTURE | DDSCAPS_COMPLEX | DDSCAPS_MIPMAP (provisional name)
    MipMappedTexture = 6,
    /// DX7Screen::CreateSurface 0x1000d7e4: 7 -> the attached flip surfaces of a type-2 surface get type 7 (provisional name)
    BackBuffer = 7,
}

impl SurfaceType {
    /// Every type, by value (`ALL[n] as u32 == n`).
    pub const ALL: [Self; 8] = [
        Self::Primary,
        Self::Offscreen,
        Self::FlippingPrimary,
        Self::ZBuffer,
        Self::SystemMemory,
        Self::Texture,
        Self::MipMappedTexture,
        Self::BackBuffer,
    ];

    /// The type numbered `value`, if there is one.
    pub fn from_u32(value: u32) -> Option<Self> {
        Self::ALL.get(value as usize).copied()
    }
}

/// GERasterizer::SetZBuffer state bits: DX7Rasterizer::SetZBuffer 0x1000c84a writes D3DRENDERSTATE_ZWRITEENABLE = bit 0,
/// D3DRENDERSTATE_ZENABLE = bit 1 or bit 0. Names are provisional.
/// The variants are the original's `kZBuffer...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZBufferMode {
    /// DX7Rasterizer::SetZBuffer 0: ZENABLE 0, ZWRITEENABLE 0 (provisional name)
    Disabled = 0,
    /// DX7Rasterizer::SetZBuffer bit 0: ZWRITEENABLE (and ZENABLE) (provisional name)
    WriteOnly = 1,
    /// DX7Rasterizer::SetZBuffer bit 1: ZENABLE without ZWRITEENABLE (provisional name)
    TestOnly = 2,
    /// DX7Rasterizer::SetZBuffer bits 0+1 (provisional name)
    TestAndWrite = 3,
}

/// GEText / UITextLabel horizontal text alignment
/// The variants are the original's `kTextAlign...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlignment {
    /// UITextLabel::DrawTextA: x = left edge (provisional name)
    Left = 0,
    /// UITextLabel: centred in the rectangle; DX7Rasterizer::Draw: x -= width / 2 (provisional name)
    Center = 1,
    /// UITextLabel: x = right - width; DX7Rasterizer::Draw: x -= width (provisional name)
    Right = 2,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_values_are_the_originals() {
        for (value, original) in [
            (BlendFactor::BothInvSrcAlpha as u32, 12),
            (CompareFunction::Always as u32, 7),
            (PixelFormatId::Unknown as u32, 14),
            (SurfaceType::BackBuffer as u32, 7),
            (ZBufferMode::TestAndWrite as u32, 3),
            (TextAlignment::Right as u32, 2),
        ] {
            assert_eq!(value, original);
        }
        assert_eq!(std::mem::size_of::<BlendFactor>(), 4);
    }

    #[test]
    fn from_u32_is_the_value() {
        for (i, f) in PixelFormatId::ALL.iter().enumerate() {
            assert_eq!(PixelFormatId::from_u32(i as u32), Some(*f));
            assert_eq!(*f as u32, i as u32);
        }
        assert_eq!(PixelFormatId::from_u32(15), None);
        for (i, t) in SurfaceType::ALL.iter().enumerate() {
            assert_eq!(SurfaceType::from_u32(i as u32), Some(*t));
            assert_eq!(*t as u32, i as u32);
        }
        assert_eq!(SurfaceType::from_u32(8), None);
    }
}
