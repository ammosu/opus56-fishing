@group(0) @binding(0) var font: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) c: vec4f };
@vertex fn vs(@location(0) p: vec2f, @location(1) uv: vec2f, @location(2) c: vec4f) -> V { return V(vec4f(p, 0.0, 1.0), uv, c); }
@fragment fn fs(i: V) -> @location(0) vec4f { let a = textureSample(font, smp, i.uv).r; return vec4f(i.c.rgb, i.c.a * a); }
