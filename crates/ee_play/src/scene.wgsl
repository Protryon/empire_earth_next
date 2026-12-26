struct Output {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(0) var sampling: sampler;
@group(1) @binding(1) var<uniform> levels: vec4<f32>;

@vertex fn vs(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) tint: vec4<f32>) -> Output {
    var o: Output;
    o.pos = vec4(pos, 1.);
    o.uv = uv;
    o.tint = tint;
    return o;
}

// An opaque terrain surface can have a completely transparent PNG (rocky
// sand). Its RGB is valid. Only the corner masks and fog set coverage.
@fragment fn terrain(i: Output) -> @location(0) vec4<f32> {
    let texel = textureSampleBias(picture, sampling, i.uv, levels.x);
    return vec4(texel.rgb * i.tint.rgb, i.tint.a);
}

// Original soft shadows have alpha below the opaque model cutout.
@fragment fn shadow(i: Output) -> @location(0) vec4<f32> {
    return textureSample(picture, sampling, i.uv) * i.tint;
}

@fragment fn fs(i: Output) -> @location(0) vec4<f32> {
    let texel = textureSampleBias(picture, sampling, i.uv, levels.x);
    if (texel.a < 0.35) { discard; }
    return vec4(texel.rgb * i.tint.rgb, texel.a * i.tint.a);
}
