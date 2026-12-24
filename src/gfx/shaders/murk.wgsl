// 水下的體積光束與懸浮微粒
@group(1) @binding(0) var scene_c: texture_2d<f32>;
@group(1) @binding(1) var scene_d: texture_depth_2d;
@group(1) @binding(2) var refl: texture_2d<f32>;
fn wpos(uv: vec2f, d: f32) -> vec3f { let h = G.ivp * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0); return h.xyz / h.w; }
fn sun_vis1(p: vec3f, j: f32) -> f32 { // 單點陰影，體積光用
  let e = sun_space(p);
  for (var c = 1; c < 3; c++) { let q = G.shadow[c] * vec4f(e, 1.0); let uv = q.xy * vec2f(0.5, -0.5) + 0.5; if (all(uv > vec2f(0.01)) && all(uv < vec2f(0.99))) { return textureSampleCompareLevel(shadow_tex, smp_cmp, uv, c, q.z + 0.0002); } }
  return 1.0;
}
@vertex fn vs_beam(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return vec4f(q * 2.0 - 1.0, 0.0, 1.0); }
// 平均的散射光已經算在霧裡，這裡只加「被水波聚光或被擋住」造成的差
@fragment fn fs_beam(@builtin(position) pos: vec4f) -> Out {
  let uv = pos.xy * G.screen.zw; let z = textureLoad(scene_d, vec2i(pos.xy), 0); let d = normalize(wpos(uv, 0.5) - G.cam.xyz);
  var far = 8.0; if (z > 0.0) { far = min(far, distance(wpos(uv, z), G.cam.xyz)); } if (d.y > 0.001) { far = min(far, -G.cam.y / d.y); }
  let ext = W_ABS + 0.10; let w = sun_w(); let j = bayer(pos.xy + 5.588238 * G.flags.w); var s = vec3f(0.0); let n = 20;
  for (var i = 0; i < n; i++) {
    let u = (f32(i) + j) / f32(n); let t = far * u * u; let dt = 2.0 * far * u / f32(n); let p = G.cam.xyz + d * t; let dep = max(-p.y, 0.0); let path = dep / w.y;
    let q = p.xz + w.xz * path; let c = mix(1.0, caustic_at(q, dep), 0.95 * exp(-0.10 * path)); // 晨光從樹縫斜照進來，入水時就一塊亮一塊暗：拖成寬而柔的光柱
    let br = 0.30 + 1.40 * smoothstep(0.30, 0.70, noise2(q * 1.15 + vec2f(G.cam.w * 0.05, 3.0)) * 0.62 + noise2(q * 2.9 + 9.0) * 0.38);
    s += exp(-ext * t) * ext * dt * (sun_vis1(p, j) * c * br - 1.0) * exp(-W_DOWN * dep);
  }
  return Out(vec4f(s * (sun_lobe(dot(d, w), d.y) * mix(0.62, 0.27, smoothstep(0.72, 0.97, dot(d, w))) + vec3f(0.195, 0.272, 0.166) * 0.06), 0.0), vec2f(0.0), vec4f(0.0));
}
struct M { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) w: vec3f, @location(2) @interpolate(flat) k: vec4f, @location(3) cur: vec4f, @location(4) prev: vec4f };
fn drift(h: vec4f, t: f32) -> vec3f { return vec3f(0.011 * t + 0.014 * sin(t * 0.31 + h.w * 40.0), -t * (0.001 + 0.006 * h.w) + 0.010 * sin(t * 0.43 + h.x * 40.0), 0.005 * t + 0.014 * cos(t * 0.27 + h.y * 40.0)); }
@vertex fn vs_mote(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> M {
  let q = vec2f(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0; let h = vec4f(mixh(ii * 5u + 1u), mixh(ii * 5u + 2u), mixh(ii * 5u + 3u), mixh(ii * 5u + 4u)); let g = mixh(ii * 5u + 5u);
  let B = 3.6; let t = G.cam.w; let o = drift(h, t); let p = G.cam.xyz + (fract((h.xyz * B + o - G.cam.xyz) / B) - 0.5) * B; let pp = p - o + drift(h, t - 0.0167);
  let to = G.cam.xyz - p; let d = length(to); let r = 0.00032 + 0.00075 * pow(g, 8.0); let foc = max(G.lens.x, 0.35); let ph = length(vec3f(G.vp[0].y, G.vp[1].y, G.vp[2].y));
  // 失焦的圓斑：越離開對焦面越大越淡；小於一個像素的也用淡代替小
  let re = max(r + 0.0036 * abs(d - foc) / foc, 1.05 * d * 2.0 / (ph * G.screen.y)); let a = min(r * r / (re * re) * 3.6, 1.0) * smoothstep(0.10, 0.30, d) * smoothstep(1.8, 1.3, d) * step(p.y, -0.01);
  let f = to / max(d, 1e-4); let rt = normalize(cross(vec3f(0.0, 1.0, 0.0), f)); let up = cross(f, rt); var s = re; if (a < 0.012) { s = 0.0; }
  let e = (rt * q.x + up * q.y) * s; let c = G.vp * vec4f(p + e, 1.0); return M(c, q, p, vec4f(a, h.w * 6.28, r / re, g), c, G.pvp * vec4f(pp + e, 1.0));
}
@fragment fn fs_mote(i: M) -> Out {
  let c = cos(i.k.y); let s = sin(i.k.y); let q = vec2f(c * i.uv.x - s * i.uv.y, s * i.uv.x + c * i.uv.y); let as_ = mix(1.0, 1.0 + 1.6 * fract(i.k.w * 37.0), sat(i.k.z * 1.5)); let r = length(q * vec2f(1.0, as_));
  let a = i.k.x * smoothstep(1.0, mix(0.75, 0.1, sat(i.k.z)), r); if (a < 0.004) { discard; }
  let w = sun_w(); let dep = max(-i.w.y, 0.0); let mu = dot(normalize(i.w - G.cam.xyz), w); let sun = G.sun_col.rgb * exp(-W_DOWN * dep) * sun_vis1(i.w, 0.0) * mix(1.0, caustic_at(i.w.xz + w.xz * dep / w.y, dep), 0.7);
  let col = vec3f(0.31, 0.33, 0.24) * (0.55 + 0.9 * noise2(q * 2.3 + i.k.w * 91.0)) * (sun * (0.42 + 0.75 * pow(sat(mu), 4.0)) + vec3f(0.40, 0.58, 0.46) * exp(-W_DOWN * dep));
  return Out(vec4f(finish(col, i.w), a), motion(i.cur, i.prev), vec4f(0.0));
}
