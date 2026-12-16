//! The state-to-key functions and the mappings from Direct3D 7 state to WebGPU state: the texture filter setting, the
//! sampler key, the pipeline key, blend factors and compare functions. wgpu's enums are plain data: none of this needs a
//! device.

use crate::gx::abi::*;

/// How a blit quad draws. The values are the C++'s `GXBlitMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlitMode {
    Copy,
    Keyed,
    Fill,
    Premultiplied,
    Depth,
}

/// `GXSamplerKey`: address (2 bits) | min (2) | mag (2) | mip (2), bit 8 anisotropic; `filtering` is the setting
/// (`GXSetTextureFiltering`).
pub fn sampler_key(address: u32, min: u32, mag: u32, mip: u32, filtering: u32) -> u32 {
    let (mut mip, mut anisotropic) = (mip, 0);
    if mip != GXTFP_NONE && mip != 0 && min >= GXTFN_LINEAR {
        if filtering >= 1 {
            mip = GXTFP_LINEAR;
        }
        if filtering >= 2 {
            anisotropic = 1;
        }
    }
    (address & 3) | ((min & 3) << 2) | ((mag & 3) << 4) | ((mip & 3) << 6) | (anisotropic << 8)
}

/// What a sampler key asks of `wgpu::SamplerDescriptor`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SamplerDesc {
    pub address: wgpu::AddressMode,
    pub min_filter: wgpu::FilterMode,
    pub mag_filter: wgpu::FilterMode,
    pub mip_filter: wgpu::FilterMode,
    pub lod_min: f32,
    pub lod_max: f32,
    pub anisotropy: u16,
}

pub fn sampler_desc(key: u32) -> SamplerDesc {
    let address = match key & 3 {
        GXTADDRESS_WRAP => wgpu::AddressMode::Repeat,
        GXTADDRESS_MIRROR => wgpu::AddressMode::MirrorRepeat,
        _ => wgpu::AddressMode::ClampToEdge,
    };
    let filter = |linear: bool| if linear { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
    let mip = (key >> 6) & 3;
    let mut desc = SamplerDesc {
        address,
        min_filter: filter(((key >> 2) & 3) >= GXTFN_LINEAR),
        mag_filter: filter(((key >> 4) & 3) >= GXTFG_LINEAR),
        mip_filter: if mip == GXTFP_LINEAR { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
        lod_min: 0.0,
        lod_max: if mip == GXTFP_NONE || mip == 0 { 0.0 } else { 32.0 },
        anisotropy: 1,
    };
    if key & 0x100 != 0 {
        // anisotropic: every filter linear, as WebGPU requires
        desc.min_filter = wgpu::FilterMode::Linear;
        desc.mag_filter = wgpu::FilterMode::Linear;
        desc.mip_filter = wgpu::FilterMode::Linear;
        desc.anisotropy = 8;
    }
    desc
}

pub fn blit_blend(mode: BlitMode) -> Option<wgpu::BlendState> {
    if mode != BlitMode::Premultiplied {
        return None;
    }
    let component = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    Some(wgpu::BlendState { color: component, alpha: component })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_sampler_keys_from_the_cpp() {
        // golden_samplers.txt: GXSamplerKey over its inputs and the three filtering settings
        let mut count = 0;
        for line in include_str!("golden_samplers.txt").lines() {
            let v: Vec<u32> = line.split_whitespace().map(|f| f.parse().unwrap()).collect();
            if v.is_empty() {
                continue;
            }
            assert_eq!(sampler_key(v[0], v[1], v[2], v[3], v[4]), v[5], "{line}");
            count += 1;
        }
        assert!(count > 100);
    }

    #[test]
    fn sampler_key_upgrades_only_mipped_linear_sampling() {
        // point minification or no mips: the setting does nothing
        assert_eq!(sampler_key(1, 1, 2, 2, 2), sampler_key(1, 1, 2, 2, 0));
        assert_eq!(sampler_key(1, 2, 2, GXTFP_NONE, 2), sampler_key(1, 2, 2, GXTFP_NONE, 0));
        assert_ne!(sampler_key(1, 2, 2, 2, 2) & 0x100, 0);
        assert_eq!(sampler_key(1, 2, 2, 2, 1) & 0x100, 0);
    }

    #[test]
    fn sampler_desc_decodes_the_key() {
        let d = sampler_desc(sampler_key(GXTADDRESS_MIRROR, GXTFN_LINEAR, GXTFG_POINT, GXTFP_NONE, 0));
        assert_eq!(d.address, wgpu::AddressMode::MirrorRepeat);
        assert_eq!(d.min_filter, wgpu::FilterMode::Linear);
        assert_eq!(d.mag_filter, wgpu::FilterMode::Nearest);
        assert_eq!(d.lod_max, 0.0);
        let d = sampler_desc(sampler_key(GXTADDRESS_WRAP, GXTFN_LINEAR, GXTFG_LINEAR, 2, 2));
        assert_eq!(d.anisotropy, 8);
        assert_eq!(d.mip_filter, wgpu::FilterMode::Linear);
        assert_eq!(d.lod_max, 32.0);
        assert_eq!(
            sampler_desc(sampler_key(0, GXTFN_POINT, GXTFG_POINT, 0, 0)).address,
            wgpu::AddressMode::ClampToEdge
        );
        assert_eq!(sampler_desc(sampler_key(0, GXTFN_POINT, GXTFG_POINT, 0, 0)).lod_max, 0.0);
    }

    #[test]
    fn blit_blend_is_premultiplied_over() {
        assert!(blit_blend(BlitMode::Copy).is_none());
        let b = blit_blend(BlitMode::Premultiplied).unwrap();
        assert_eq!(b.color.src_factor, wgpu::BlendFactor::One);
        assert_eq!(b.alpha.dst_factor, wgpu::BlendFactor::OneMinusSrcAlpha);
    }
}
