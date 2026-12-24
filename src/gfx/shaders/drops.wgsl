// 水花：水滴、水絲、水膜、氣泡。畫在水面之後，自己寫深度（景深才會跟著水花對焦），
// 並把動態向量標成 8：TAA 看到就幾乎只用當格的顏色，不然快速移動的水珠會被歷史洗掉。
@group(1) @binding(0) var scene_c: texture_2d<f32>;
@group(1) @binding(1) var scene_d: texture_depth_2d;
@group(1) @binding(2) var refl: texture_2d<f32>;
const TAG = vec2f(8.0, 0.0);
struct VIn { @location(0) p: vec4f, @location(1) v: vec4f, @location(2) e: vec4f };
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) w: vec3f, @location(2) @interpolate(flat) k: vec4f, @location(3) ax: vec3f, @location(4) ay: vec3f };
// 失焦的水珠與水絲自己撐成圓盤、不寫深度：景深那一步是散點取樣，碰到比取樣間隔小的亮點會變成一朵花
fn coc_px(w: f32) -> f32 { let m = 0.020 * G.screen.y; return min(abs(G.wind.w * (1.0 / max(w, 0.05) - 1.0 / max(G.lens.x, 0.05))), m); }
fn is_soft(i: VIn, w: f32) -> bool { return (i.v.w < 0.5 || i.v.w > 2.5) && G.flags.x < 0.5 && coc_px(w) > 1.6; }
@vertex fn vs_soft(i: VIn, @builtin(vertex_index) vi: u32) -> V {
  let c = G.vp * vec4f(i.p.xyz, 1.0); let q = vec2f(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0; let tc = G.cam.xyz - i.p.xyz; let dist = length(tc); let to = tc / max(dist, 1e-4);
  if (!is_soft(i, c.w)) { return V(vec4f(2.0, 2.0, 2.0, 1.0), q, i.p.xyz, vec4f(0.0), to, to); }
  let ph = length(vec3f(G.vp[0].y, G.vp[1].y, G.vp[2].y)); let R = coc_px(c.w) * dist * 2.0 / (ph * G.screen.y); let r = i.p.w; let sp = length(i.v.xyz);
  var ay = vec3f(0.0, 1.0, 0.0); var h = r; if (sp > 0.05) { ay = i.v.xyz / sp; let vis = length(cross(ay, to)); h = select(r + sp * 0.0004 * vis, max(sp * vis, r), i.v.w > 2.5); }
  let ax = normalize(cross(ay, to) + vec3f(1e-6, 0.0, 0.0)); let ay2 = cross(to, ax); let w = i.p.xyz + ax * q.x * (r + R) + ay2 * q.y * (h + R);
  return V(G.vp * vec4f(w, 1.0), vec2f(q.x, q.y * (h + R) / (r + R)), w, vec4f(i.v.w, r / (r + R), r * h / ((r + R) * (h + R)), (h - r) / (r + R)), ax, ay2);
}
@fragment fn fs_soft(i: V) -> Out {
  let y = max(abs(i.uv.y) - i.k.w, 0.0); let d = length(vec2f(i.uv.x, y)); if (d > 1.0) { discard; }
  // 糊掉以後看到的是整顆水珠的平均顏色；逆光時裡面的太陽會讓圓盤發亮
  let to = normalize(G.cam.xyz - i.w); let x = normalize(i.ax) * 0.62; let u = normalize(i.ay) * 0.62; let z = to * 0.78; let sun = G.sun_col.rgb * G.sun.w;
  let c = min((ball(to, to, 0.0) + ball(normalize(z + x), to, 0.0) + ball(normalize(z - x), to, 0.0) + ball(normalize(z + u), to, 0.0) + ball(normalize(z - u), to, 0.0)) * 0.2, vec3f(20.0)) + sun * (0.45 * pow(sat(dot(-to, G.sun.xyz)), 5.0) + 0.02); // 透鏡把陽光集中往前送，約 40° 內的平均亮度是照度的一半
  let a = i.k.z * smoothstep(1.0, 1.0 - clamp(2.0 * i.k.y, 0.14, 1.0), d) * (0.92 + 0.20 * smoothstep(0.55, 0.92, d)); if (a < 0.003) { discard; }
  return Out(vec4f(finish(c, i.w), min(a, 1.0)), TAG, vec4f(0.0));
}
@vertex fn vs(i: VIn, @builtin(vertex_index) vi: u32) -> V {
  let q = vec2f(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0; let tc = G.cam.xyz - i.p.xyz; let dist = length(tc); let to = tc / max(dist, 1e-4);
  let r0 = i.p.w; let sp = length(i.v.xyz); var ay = vec3f(0.0, 1.0, 0.0); var st = 1.0;
  // 比一個像素還細的就畫成一個像素寬、按比例變淡
  let ph = length(vec3f(G.vp[0].y, G.vp[1].y, G.vp[2].y)); let px = dist * 2.0 / (ph * G.screen.y); let r = max(r0, px * 0.85); var a = r0 / r;
  if (i.v.w < 0.5) { a *= a; }
  if (i.v.w < 0.5 && sp > 0.05) { ay = i.v.xyz / sp; let vis = length(cross(ay, to)); st = 1.0 + sp * 0.0004 / r * vis; } // 快門約 1/1200 秒
  if (i.v.w > 2.5) { ay = i.v.xyz / max(sp, 1e-5); let vis = length(cross(ay, to)); st = max(sp * vis / r, 1.0); }
  let ax = normalize(cross(ay, to) + vec3f(1e-6, 0.0, 0.0)); let ay2 = cross(to, ax);
  // 大水珠會抖：表面張力讓它在扁與長之間來回
  var sq = 0.0; if (i.v.w < 0.5) { let s = fract(r0 * 7.31e5); sq = 0.26 * clamp(r0 / 0.0018 - 0.25, 0.0, 1.0) * sin(G.cam.w * (90.0 + 80.0 * s) + s * 41.0); }
  let w = i.p.xyz + ax * q.x * r * (1.0 - 0.6 * sq) + ay2 * q.y * r * st * (1.0 + sq);
  if (is_soft(i, (G.vp * vec4f(i.p.xyz, 1.0)).w)) { return V(vec4f(2.0, 2.0, 2.0, 1.0), q, w, vec4f(0.0), ax, ay2); }
  return V(G.vp * vec4f(w, 1.0), q, w, vec4f(i.v.w, 1.0 / st, a, i.e.x + i.e.y * 64.0), ax, ay2);
}
// 沿方向 r 看出去的環境：往上是天空，水平是霧裡的樹影，往下是暗水
fn around(r: vec3f) -> vec3f {
  let sk = sky_env(normalize(vec3f(r.x, max(r.y, 0.02), r.z)), 1.0); let bank = sk * vec3f(0.42, 0.42, 0.36) + vec3f(0.02, 0.022, 0.016);
  return mix(mix(vec3f(0.020, 0.026, 0.020), bank, smoothstep(-0.40, -0.05, r.y)), sk * 1.15, smoothstep(0.04, 0.26, r.y));
}
// 一顆水的透鏡：進、出各折射一次，看到的是上下顛倒的四周；逆光時中央會透出太陽
fn ball(n: vec3f, to: vec3f, sh: f32) -> vec3f {
  let d1 = refract(-to, n, 0.75); let n2 = normalize(n - 2.0 * dot(n, d1) * d1); var d2 = refract(d1, -n2, 1.333); if (dot(d2, d2) < 0.5) { d2 = reflect(d1, -n2); }
  let F = 0.02 + 0.98 * pow(1.0 - sat(dot(n, to)), 5.0); let sun = G.sun_col.rgb * G.sun.w * sh;
  return around(d2) * (1.0 - F) * 0.94 + around(reflect(-to, n)) * F + ggx(n, to, G.sun.xyz, 0.13, vec3f(0.03)) * sun * 0.7 + sun * pow(sat(dot(d2, G.sun.xyz)), 60.0) * 2.2;
}
fn behind(uv: vec2f) -> vec3f { return textureSampleLevel(scene_c, smp_clamp, clamp(uv, vec2f(0.001), vec2f(0.999)), 0.0).rgb; }
@fragment fn fs(i: V) -> Out {
  let to = normalize(G.cam.xyz - i.w); let uv = i.pos.xy * G.screen.zw; let as_ = vec2f(G.screen.y * G.screen.z, 1.0);
  if (i.k.x > 2.5) { // 水絲：圓柱，越老越有腰，快斷成珠子
    let seed = floor(i.k.w / 64.0); let age = i.k.w - seed * 64.0; let y = i.uv.y / i.k.y;
    let neck = 1.0 - (0.15 + 0.70 * age) * (0.5 + 0.5 * sin(y * 0.70 + seed * 2.4 + 1.6 * sin(y * 0.23 + seed))); let wd = neck * sqrt(max(1.0 - pow(abs(i.uv.y), 6.0), 0.0)); let x = i.uv.x / max(wd, 0.05);
    if (abs(x) > 1.0) { discard; }
    let n = normalize(normalize(i.ax) * x + to * sqrt(1.0 - x * x)); let c = mix(behind(uv - vec2f(x, 0.0) * 0.012 * as_), ball(n, to, 1.0), 0.35 + 0.5 * abs(x));
    return Out(vec4f(finish(c, i.w), i.k.z * smoothstep(1.0, 0.75, abs(x))), TAG, vec4f(0.0));
  }
  let d2 = dot(i.uv, i.uv); if (d2 > 1.0) { discard; }
  let nz = sqrt(1.0 - d2); let n = normalize(normalize(i.ax) * i.uv.x + normalize(i.ay) * i.uv.y + to * nz);
  var c: vec3f; var a = 1.0;
  if (i.k.x < 0.5) {
    c = ball(n, to, 1.0); c = mix(c, behind(uv), (1.0 - i.k.y) * 0.25); a = i.k.z * smoothstep(1.0, 0.72, d2) * mix(0.30, 1.0, i.k.y);
  } else {
    let F = 0.02 + 0.98 * pow(1.0 - nz, 5.0);
    c = env_spec(reflect(-to, n), 0.03) * (F + 0.05) + ggx(n, to, G.sun.xyz, 0.10, vec3f(0.04)) * G.sun_col.rgb * G.sun.w; a = sat(F * 1.5 + 0.10);
    if (G.flags.x > 0.5) { a = sat(pow(1.0 - nz, 1.3) * 0.70 + 0.22) * smoothstep(0.10, 0.45, distance(i.w, G.cam.xyz)); c = vec3f(0.42, 0.62, 0.52) * (0.35 + 0.65 * sat(n.y * 0.6 + 0.4)) + c * 0.25; }
  }
  if (i.k.x > 0.5) { a *= sqrt(i.k.z); }
  if (a < 0.02) { discard; }
  return Out(vec4f(finish(c, i.w), a), TAG, vec4f(0.0));
}
// ---- 水膜 ----
struct F { @builtin(position) pos: vec4f, @location(0) w: vec3f, @location(1) n: vec3f, @location(2) k: vec4f, @location(3) th: f32 };
@vertex fn vs_film(@location(0) p: vec4f, @location(1) n: vec4f, @location(2) k: vec4f) -> F { return F(G.vp * vec4f(p.xyz, 1.0), p.xyz, n.xyz, vec4f(k.xyz, n.w), p.w); }
fn wob(p: vec2f) -> f32 { return noise2(p) * 0.6 + noise2(p * 2.3 + 7.1) * 0.3 + noise2(p * 5.1 + 3.7) * 0.1; }
@fragment fn fs_film(i: F) -> Out {
  // 沿流向拉長的雜訊決定哪裡先破：老了以後剩下一條條水絲
  let q = vec2f(i.k.x * 62.0 + i.k.z, i.k.y * 17.0 + i.k.z * 1.7); // 另加細碎的一層：邊緣是參差的指狀，不是一刀切齊
  let h = wob(q); let fine = noise2(q * vec2f(3.7, 1.9) + 11.0) * 0.6 + noise2(q * vec2f(8.3, 4.1) + 5.0) * 0.4; let old = i.k.w; let m = i.th * 1.05 - old * 1.25 - h * (0.45 + 0.75 * old) - (fine - 0.5) * (0.22 + 0.60 * old) + 0.10;
  let gm = vec2f(dpdx(m), -dpdy(m)); let lg = length(gm); let e = 0.012;
  let hx = wob(q * 1.7 + vec2f(e * 8.0, 0.0)) - wob(q * 1.7 - vec2f(e * 8.0, 0.0)); let hy = wob(q * 1.7 + vec2f(0.0, e * 8.0)) - wob(q * 1.7 - vec2f(0.0, e * 8.0));
  if (m < 0.0) { discard; }
  let to = normalize(G.cam.xyz - i.w); var n = normalize(i.n); if (dot(n, to) < 0.0) { n = -n; }
  let rt = normalize(cross(vec3f(0.0, 1.0, 0.0), to)); let up = cross(to, rt);
  // 膜邊收成一圈粗邊：法線往外翻，像半根玻璃棒
  let rim = 1.0 - smoothstep(0.0, 0.10, m); let o = gm / max(lg, 1e-6); let tilt = rim * (1.6 * smoothstep(0.0, 0.10, m) - 0.75);
  // 表面張力波：薄膜上細密的皺紋，反光才會碎
  let cq = q * vec2f(5.5, 7.5); let cap = vec2f(noise2(cq + vec2f(0.35, 0.0)) - noise2(cq - vec2f(0.35, 0.0)), noise2(cq + vec2f(0.0, 0.35)) - noise2(cq - vec2f(0.0, 0.35)));
  n = normalize(n + (rt * (hx * 1.5 + cap.x * 0.55) + up * (hy * 1.5 + cap.y * 0.55)) + (rt * o.x + up * o.y) * tilt * 1.4); if (dot(n, to) < 0.0) { n = normalize(n - 1.9 * dot(n, to) * to); }
  let uv = i.pos.xy * G.screen.zw; let vn = vec2f(dot(n, rt), -dot(n, up)); let F = 0.03 + 0.97 * pow(1.0 - sat(dot(n, to)), 5.0);
  var c = behind(uv - vn * 0.011 * vec2f(G.screen.y * G.screen.z, 1.0)) * (0.92 - 0.22 * rim) * (1.0 - F) + around(reflect(-to, n)) * F;
  // 膜裡夾著細泡與看不見的皺紋，會散出一層天光，不會只是把後面的顏色抹開
  c = mix(c, sky_env(vec3f(n.x * 0.4, 0.9, n.z * 0.4), 1.0) * 0.85, 0.05 + 0.15 * smoothstep(0.52, 0.95, cap.x * cap.x * 9.0 + noise2(cq * 0.55)));
  c = mix(c, ball(n, to, 1.0), rim * 0.55); let sun = G.sun_col.rgb * G.sun.w; c += ggx(n, to, G.sun.xyz, 0.16, vec3f(0.03)) * sun * 0.8 + sun * vec3f(0.9, 1.0, 0.95) * 0.010 * (0.3 + pow(sat(dot(-to, G.sun.xyz)), 3.0));
  return Out(vec4f(finish(c, i.w), smoothstep(0.0, max(1.4 * lg, 0.004), m)), TAG, vec4f(0.0));
}
