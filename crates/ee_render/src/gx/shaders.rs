//! The WGSL of the blits (the C++'s `kBlitShader` verbatim).

pub const BLIT_SHADER: &str = r#"
struct B { dst: vec4f, src: vec4f, key: vec4f, color: vec4f, mode: vec4u, misc: vec4f };
@group(0) @binding(0) var<uniform> b: B;
@group(0) @binding(1) var t: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
struct V { @builtin(position) p: vec4f, @location(0) uv: vec2f };
@vertex fn vertex_main(@builtin(vertex_index) i: u32) -> V {
    var c = array<vec2f, 6>(vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0),
                            vec2f(1.0, 1.0));
    let k = c[i];
    var o: V;
    o.p = vec4f(mix(b.dst.x, b.dst.z, k.x), mix(b.dst.y, b.dst.w, k.y), b.misc.x, 1.0);
    o.uv = mix(b.src.xy, b.src.zw, k);
    return o;
}
@fragment fn fragment_main(v: V) -> @location(0) vec4f {
    let c = textureSampleLevel(t, s, v.uv, 0.0);
    if (b.mode.x == 2u) { return b.color; }
    if (b.mode.x == 1u && all(abs(c.rgb - b.key.rgb) < vec3f(0.002))) { discard; }
    if (b.mode.y == 1u) {   // presentation: opaque, with the brightness gamma (misc.y; 0 or 1: none)
        if (b.misc.y > 0.0 && b.misc.y != 1.0) { return vec4f(pow(c.rgb, vec3f(1.0 / b.misc.y)), 1.0); }
        return vec4f(c.rgb, 1.0);
    }
    return c;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn validate(source: &str) {
        let module = naga::front::wgsl::parse_str(source).expect("the WGSL parses");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("the WGSL validates");
    }

    #[test]
    fn the_blit_shader_compiles() {
        validate(BLIT_SHADER);
    }
}
