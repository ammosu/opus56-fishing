// 每格重算兩張可平鋪的細波坡度貼圖。rg＝坡度，ba＝坡度平方；縮小取平均後，兩者之差就是被濾掉的粗糙度
struct W { w: array<vec4f, 64> }; // 週期數 m n、相位、坡度振幅
@group(0) @binding(0) var<uniform> U: W;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y)); }
@fragment fn fs(i: V) -> @location(0) vec4f {
  var g = vec2f(0.0);
  for (var k = 0; k < 64; k++) { let w = U.w[k]; let c = cos(6.2831853 * fract(dot(w.xy, i.uv)) + w.z); g += normalize(w.xy) * (w.w * c); }
  return vec4f(g, g * g);
}
@fragment fn fs_mip(i: V) -> @location(0) vec4f { return textureSampleLevel(src, smp, i.uv, 0.0); }
