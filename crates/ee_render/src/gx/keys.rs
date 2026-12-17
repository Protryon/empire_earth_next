//! The state-to-key functions and the mappings from Direct3D 7 state to WebGPU state: a blit's filter, the pipeline
//! key, blend factors and compare functions. wgpu's enums are plain data: none of this needs a device.

/// How a blit quad draws. The values are the C++'s `GXBlitMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlitMode {
    Copy,
    Keyed,
    Fill,
    Premultiplied,
    Depth,
}

/// How a blit samples its source: clamped to the edge, without MIP levels, by point or linearly. (The C++'s
/// `GXSamplerKey` packed the Direct3D sampler states; a blit only ever asked for these two.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlitFilter {
    Point,
    Linear,
}

impl BlitFilter {
    pub fn new(linear: bool) -> BlitFilter {
        if linear {
            BlitFilter::Linear
        } else {
            BlitFilter::Point
        }
    }

    /// The filter's sampler: both directions by the filter, one level.
    pub fn sampler(self) -> wgpu::SamplerDescriptor<'static> {
        let filter = match self {
            BlitFilter::Point => wgpu::FilterMode::Nearest,
            BlitFilter::Linear => wgpu::FilterMode::Linear,
        };
        wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: wgpu::FilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        }
    }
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
    fn a_blit_filter_samples_clamped_one_level() {
        let point = BlitFilter::new(false).sampler();
        assert_eq!((point.min_filter, point.mag_filter), (wgpu::FilterMode::Nearest, wgpu::FilterMode::Nearest));
        assert_eq!(point.address_mode_u, wgpu::AddressMode::ClampToEdge);
        assert_eq!((point.lod_max_clamp, point.anisotropy_clamp), (0.0, 1));
        let linear = BlitFilter::new(true).sampler();
        assert_eq!((linear.min_filter, linear.mag_filter), (wgpu::FilterMode::Linear, wgpu::FilterMode::Linear));
        assert_eq!(linear.mipmap_filter, wgpu::FilterMode::Nearest);
    }

    #[test]
    fn blit_blend_is_premultiplied_over() {
        assert!(blit_blend(BlitMode::Copy).is_none());
        let b = blit_blend(BlitMode::Premultiplied).unwrap();
        assert_eq!(b.color.src_factor, wgpu::BlendFactor::One);
        assert_eq!(b.alpha.dst_factor, wgpu::BlendFactor::OneMinusSrcAlpha);
    }
}
