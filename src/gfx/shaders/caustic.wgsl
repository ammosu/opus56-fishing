// 焦散：把細波水面切成格網，每個格點照折射定律把陽光投到四個深度，面積縮小多少就亮多少
struct V { @builtin(position) pos: vec4f, @location(0) o: vec2f, @location(1) @interpolate(flat) k: u32 };
@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) k: u32) -> V {
  let uv = vec2f(f32(vi % 257u), f32(vi / 257u)) / 256.0 * 1.12 - 0.06;
  let s = textureSampleLevel(wave0, smp, uv, 1.0).xy + textureSampleLevel(wave1, smp, uv * 4.0, 3.0).xy;
  let T = refract(-G.sun.xyz, normalize(vec3f(-s.x, 1.0, -s.y)), 0.75); let w = sun_w();
  let d = array<f32, 4>(0.25, 0.7, 1.6, 3.5)[k]; let q = uv + (T.xz / max(-T.y, 0.2) + w.xz / w.y) * d / 6.3;
  return V(vec4f(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0), uv, k);
}
@fragment fn fs(i: V) -> @location(0) vec4f {
  let a = dpdx(i.o); let b = dpdy(i.o); let v = min(abs(a.x * b.y - a.y * b.x) * 262144.0, 9.0);
  return select(vec4f(0.0), vec4f(v), vec4<bool>(i.k == 0u, i.k == 1u, i.k == 2u, i.k == 3u));
}
