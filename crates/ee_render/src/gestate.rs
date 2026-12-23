//! The render states' values: blend factors, compare functions, culling and the z-buffer's modes. Each comment gives
//! the evidence in the original's code for its name, "(provisional name)" marks an inferred one. The variants are the
//! original's names without their `k` prefix.

/// GERasterizer::SetBlending source / destination factors: DX7Rasterizer::SetBlending 0x1000b4ea maps each to the
/// Direct3D 7 D3DBLEND_* value (the SDK names).
/// The variants are the original's `kBlend...` names without the prefix.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CullMode {
    /// DX7Rasterizer::SetCulling 0x1000b7e7: default -> D3DCULL_NONE
    #[default]
    None = 0,
    /// DX7Rasterizer::SetCulling 0x1000b7e7: 1 -> D3DCULL_CW
    Cw = 1,
    /// DX7Rasterizer::SetCulling 0x1000b7e7: 2 -> D3DCULL_CCW
    Ccw = 2,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_values_are_the_originals() {
        for (value, original) in [
            (BlendFactor::BothInvSrcAlpha as u32, 12),
            (CompareFunction::Always as u32, 7),
            (ZBufferMode::TestAndWrite as u32, 3),
        ] {
            assert_eq!(value, original);
        }
        assert_eq!(std::mem::size_of::<BlendFactor>(), 4);
    }
}
