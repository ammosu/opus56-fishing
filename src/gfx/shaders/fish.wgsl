struct Fish { fr: array<vec4f, 48>, prv: array<vec4f, 16>, fin: array<vec4f, 9>, a: vec4f /* 體長 嘴 鰓 濕 */, b: vec4f /* 個體種子 */ };
@group(1) @binding(0) var<uniform> F: Fish;
@group(1) @binding(1) var skin_c: texture_2d<f32>;
@group(1) @binding(2) var skin_n: texture_2d<f32>;
@group(1) @binding(3) var rill_t: texture_2d<f32>; // 捧著的魚身上的水，0~2 毫米
struct VIn { @location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f, @location(3) part: vec4f };
struct V { @builtin(position) pos: vec4f, @location(0) w: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f, @location(3) @interpolate(flat) kind: f32, @location(4) lp: vec3f, @location(5) t: vec3f, @location(6) cur: vec4f, @location(7) prev: vec4f, @location(8) part: vec3f, @location(9) un: vec3f };
struct Fr { p: vec3f, t: vec3f, u: vec3f };
// 鰓蓋後緣：給高度回傳 x（與 fishmesh.rs 的 opercle 同一條線）
fn opx(z: f32) -> f32 { var k = array<vec2f, 12>(vec2f(-0.115, 0.070), vec2f(-0.100, 0.118), vec2f(-0.085, 0.165), vec2f(-0.066, 0.203), vec2f(-0.045, 0.229), vec2f(-0.022, 0.246), vec2f(-0.006, 0.250), vec2f(0.010, 0.243), vec2f(0.030, 0.222), vec2f(0.055, 0.196), vec2f(0.078, 0.166), vec2f(0.10, 0.12));
  for (var i = 0; i < 11; i++) { if (z < k[i + 1].x) { return mix(k[i].y, k[i + 1].y, saturate((z - k[i].x) / (k[i + 1].x - k[i].x))); } } return 0.12; }
fn cr(a: vec3f, b: vec3f, c: vec3f, d: vec3f, f: f32) -> vec3f { return b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a))); }
fn frame(s: f32) -> Fr {
  let x = clamp(s, 0.0, 1.0) * 15.0; let i = min(i32(x), 14); let f = x - f32(i);
  let a = max(i - 1, 0); let d = min(i + 2, 15);
  var p = cr(F.fr[a].xyz, F.fr[i].xyz, F.fr[i + 1].xyz, F.fr[d].xyz, f);
  let t = normalize(mix(F.fr[16 + i].xyz, F.fr[17 + i].xyz, f)); var u = mix(F.fr[32 + i].xyz, F.fr[33 + i].xyz, f); u = normalize(u - t * dot(u, t));
  if (s < 0.0) { p -= t * s * F.a.x; } if (s > 1.0) { p -= t * (s - 1.0) * F.a.x; }
  return Fr(p, t, u);
}
fn jaw(p: vec3f, w: f32, a0: f32, c: vec2f) -> vec3f { let a = a0 * w; let q = p.xz - c; return vec3f(c.x + q.x * cos(a) - q.y * sin(a), p.y, c.y + q.y * cos(a) + q.x * sin(a)); }
fn rot2(n: vec3f, a: f32) -> vec3f { return vec3f(n.x * cos(a) - n.z * sin(a), n.y, n.z * cos(a) + n.x * sin(a)); }
// 鰭的姿勢：b 是鰭條基點、w 沿鰭條 0→1。擺角沿鰭條與前後緣變化，由模擬給
// 鰭膜的起伏：靠近外緣才軟，收攏時皺得多；相位跟著鰭尖的落後走，所以甩動時起伏會沿著鰭跑
fn wav(id: f32, u: f32, w: f32, lag: f32) -> f32 { let q = id * 2.3 + F.b.x * 6.0; return w * sqrt(w) * (sin(u * 7.0 + q * 5.0 + lag * 5.0 - w * 1.2) + 0.50 * sin(u * 17.0 - q * 3.0 - lag * 8.0 + w * 2.0)); }
fn fin_pose(p0: vec3f, b: vec3f, ux: f32, w: f32, id: i32) -> mat2x3f {
  // 每片鰭的（起伏幅度, 鰭條長, 鰭根到鰭根的寬）
  var soft = array<vec3f, 9>(vec3f(0.0016, 0.05, 0.22), vec3f(0.0050, 0.065, 0.16), vec3f(0.0046, 0.07, 0.14), vec3f(0.0040, 0.13, 0.12), vec3f(0.0040, 0.13, 0.12), vec3f(0.0036, 0.10, 0.07), vec3f(0.0036, 0.10, 0.07), vec3f(0.0, 1.0, 1.0), vec3f(0.0062, 0.19, 0.17));
  let sf = soft[id]; let idf = f32(id); let amp = sf.x * (0.55 + 1.5 * (1.0 - F.fin[id].w)); let uu = ux / array<f32, 9>(10.0, 13.0, 12.0, 14.0, 14.0, 9.0, 9.0, 1.0, 36.0)[id]; let lag = F.fin[id].z;
  let h0 = wav(idf, uu, w, lag) * amp; let hw = (wav(idf, uu, w + 0.03, lag) - wav(idf, uu, max(w - 0.03, 0.0), lag)) * amp / (0.06 * sf.y); let hu = (wav(idf, uu + 0.01, w, lag) - wav(idf, uu - 0.01, w, lag)) * amp / (0.02 * sf.z * (0.5 + w));
  // 鰭條的間距不會整齊：濕的膜讓幾條靠攏、幾條分開
  var p = p0; let jit = w * (sin(uu * 21.0 + idf * 3.0 + F.b.x * 9.0) + 0.6 * sin(uu * 43.0 + 1.0)) * sf.z * 0.011; let vert = id < 3 || id == 5 || id == 6; if (vert) { p.x += jit; } else { p.z += jit; }
  let m = fin_pose0(p, b, ux, w, id); let sy = select(1.0, select(-1.0, 1.0, (id & 1) == 1), id >= 3 && id <= 6);
  var g = vec3f(0.0); if (vert) { g = vec3f(hu, 0.0, hw * sign(p0.z - b.z)); } else { g = vec3f(hw, 0.0, -hu); }
  return mat2x3f(m[0] + vec3f(0.0, h0, 0.0) , normalize(m[1] - g * sy));
}
fn fin_pose0(p: vec3f, b: vec3f, ux: f32, w: f32, id: i32) -> mat2x3f {
  var rays = array<f32, 9>(10.0, 13.0, 12.0, 14.0, 14.0, 9.0, 9.0, 1.0, 36.0);
  let s = F.fin[id]; let u = ux / rays[id]; var d = p - b; let a = mix(s.x, s.y, u) + s.z * w * (0.75 + 0.25 * sin(u * 9.0 + f32(id))); let sa = sin(a); let ca = cos(a); let fold = 1.0 - s.w;
  if (id < 3) { // 背鰭、臀鰭：往後倒伏，左右擺
    let h = abs(d.z); let f = fold * 1.25; let dz = d.z * cos(f); d = vec3f(d.x + h * sin(f), d.y + sa * h * cos(f), dz * ca); return mat2x3f(b + d, vec3f(0.0, ca, -sa * sign(p.z)));
  }
  if (id == 8) { let r = d.x; d = vec3f(r * ca, d.y + sa * r, d.z * (1.0 - 0.6 * fold * w)); return mat2x3f(b + d, vec3f(-sa, ca, 0.0)); }
  let sg = select(-1.0, 1.0, (id & 1) == 1);
  if (id < 5) { // 胸鰭：繞基部外張，扇形可收攏
    let t = (u - 0.35) * fold * 1.1; let e = vec2f(d.x * cos(t) - d.z * sin(t), d.x * sin(t) + d.z * cos(t)); d = vec3f(e.x * ca, d.y + sg * sa * e.x, e.y); return mat2x3f(b + d, vec3f(-sa, sg * ca, 0.0));
  }
  let h = abs(d.z); let f = fold * 0.9; d = vec3f(d.x + h * sin(f), d.y + sg * sa * h, d.z * cos(f) * ca); return mat2x3f(b + d, normalize(vec3f(-0.3 * sa, sg * ca, -0.35 + sa)));
}
fn deform(i: VIn) -> VIn {
  var o = i; let k = i.part.x; let open = F.a.y * 0.60;
  if (k < 0.5 || k > 3.5) { // 皮膚與口腔：下顎繞顎關節轉
    if (i.part.y > 0.0) { o.p = jaw(i.p, i.part.y, open, vec2f(0.132, -0.056)); o.n = rot2(i.n, open * i.part.y); }
    if (k < 0.5 && i.part.z > 0.0) { // 鰓蓋：以前緣為軸往外掀，後緣也跟著往前收，露出後面的鰓腔
      let g = F.a.z * i.part.z * smoothstep(-0.088, -0.045, i.p.z); let q = smoothstep(0.13, 0.25, i.p.x); o.p.y += sign(i.part.w) * g * 0.032 * q; o.p.x -= g * 0.017 * q * q; o.n = normalize(o.n + vec3f(-0.30 * g * smoothstep(0.12, 0.18, i.p.x), 0.0, 0.0)); }
    // 吸氣時喉部往下沉，把口腔撐大
    if (k < 0.5) { o.p.z -= (0.010 * F.a.y + 0.006 * F.a.z) * smoothstep(0.035, 0.11, i.p.x) * smoothstep(0.235, 0.14, i.p.x) * smoothstep(-0.045, -0.085, i.p.z); }
    // 張嘴時臉頰與喉部略微撐開
    o.p.y *= 1.0 + 0.06 * F.a.y * smoothstep(0.0, 0.08, i.p.x) * smoothstep(0.20, 0.10, i.p.x) * smoothstep(0.02, -0.03, i.p.z);
  } else if (k > 2.5) { let w = smoothstep(0.0, 0.25, i.uv.x); o.p = jaw(i.p, w, -open * 0.36, vec2f(0.022, -0.006)); o.n = rot2(i.n, -open * 0.36 * w); o.p.y += sign(i.part.w) * 0.004 * F.a.y * i.uv.x; }
else if (k < 1.5) { let q = fin_pose(i.p, i.n, i.uv.x, i.part.y, i32(i.part.z + 0.5)); o.p = q[0]; o.n = q[1]; }
  return o;
}
@vertex fn vs(i0: VIn) -> V {
  let i = deform(i0); let f = frame(i.p.x); let s = cross(f.u, f.t); let L = F.a.x;
  let w = f.p + (s * i.p.y + f.u * i.p.z) * L;
  let n = normalize(s * i.n.y + f.u * i.n.z - f.t * i.n.x);
  let xi = clamp(i.p.x, 0.0, 1.0) * 15.0; let ii = min(i32(xi), 14); let dv = mix(F.prv[ii].xyz, F.prv[ii + 1].xyz, xi - f32(ii));
  let c = G.vp * vec4f(w, 1.0);
  return V(c, w, n, i.uv, i.part.x, i0.p, f.t, c, G.pvp * vec4f(w - dv, 1.0), i.part.yzw, f.u);
}
@vertex fn vs_shadow(i0: VIn) -> @builtin(position) vec4f { if (i0.part.x > 0.5 && i0.part.x < 1.5) { return vec4f(0.0, 0.0, -2.0, 1.0); } // 半透明的鰭不投實心影子
  let i = deform(i0); let f = frame(i.p.x); let s = cross(f.u, f.t); return G.vp * vec4f(sun_space(f.p + (s * i.p.y + f.u * i.p.z) * F.a.x), 1.0); }
// 由高度的螢幕微分擾動法線
fn bump(p: vec3f, n: vec3f, h: f32) -> vec3f { let sx = dpdx(p); let sy = dpdy(p); let r1 = cross(sy, n); let r2 = cross(n, sx); let d = dot(sx, r1); return normalize(abs(d) * n - sign(d) * (dpdx(h) * r1 + dpdy(h) * r2)); }
// 皮膚上水的厚度與坡度（公尺／公尺），三次 B 樣條，水珠邊緣才不會有格子
fn rill(uv: vec2f, sg: f32) -> vec3f {
  let x = uv.x * 512.0 - 0.5; let q = select(1.0 - uv.y * 0.5, uv.y * 0.5, sg > 0.0) * 256.0 - 0.5; let c = vec2f(x, q); let b = floor(c); let f = c - b; let g = 1.0 - f;
  var wx = array<vec2f, 4>(g * g * g / 6.0, 2.0 / 3.0 - f * f * (1.0 - 0.5 * f), 2.0 / 3.0 - g * g * (1.0 - 0.5 * g), f * f * f / 6.0);
  var dx = array<vec2f, 4>(-0.5 * g * g, f * (1.5 * f - 2.0), g * (2.0 - 1.5 * g), 0.5 * f * f);
  var o = vec3f(0.0); for (var j = 0; j < 4; j++) { for (var i = 0; i < 4; i++) { let t = textureLoad(rill_t, vec2i(clamp(i32(b.x) + i - 1, 0, 511), (i32(b.y) + j - 1 + 256) % 256), 0).x * 0.002; o += t * vec3f(wx[i].x * wx[j].y, dx[i].x * wx[j].y, wx[i].x * dx[j].y); } }
  let k = clamp(uv.x * 0.885 * 15.0, 0.0, 14.99); let l = mix(F.fr[i32(k)].w, F.fr[i32(k) + 1].w, fract(k)); return vec3f(o.x, o.y * 512.0 / (0.885 * F.a.x), o.z * 128.0 / max(l * F.a.x, 0.001) * sg);
}
@fragment fn fs(i: V, @builtin(front_facing) ff: bool) -> Out {
  // 需要螢幕微分與自動 mip 的取樣放在最前面
  let tuv = vec2f(i.uv.x, i.uv.y); let tc = textureSample(skin_c, smp_clamp, tuv); let tn = textureSample(skin_n, smp_clamp, tuv); let fu = fwidth(i.uv.x); let gw = fwidth(i.part.y) / max(fwidth(i.lp.x) + fwidth(i.lp.z), 1e-6);
  let rayf = abs(fract(i.uv.x) - 0.0); let rd = min(rayf, 1.0 - rayf); let k = i.uv.y; let split = smoothstep(0.35, 0.95, k) * (1.0 - step(0.5, i.part.z));
  let aw = max(fu * 1.2, 0.02); let tl = step(7.5, i.part.y); let rw = mix(mix(0.115, 0.052, k), mix(0.17, 0.105, k), tl); let vis = saturate(0.55 / max(fu * 2.5, 0.01) * 0.5); // 鰭條寬度隨距離濾波，遠看不閃
  let ray = mix(0.32, max(smoothstep(rw + aw, rw - aw, rd), 0.55 * split * (1.0 - tl) * smoothstep(0.045 + aw, 0.045 - aw, abs(rd - 0.17 * smoothstep(0.35, 1.0, k)))), min(vis, 1.0));
  // 鰭條的圓背：斜率直接算，不用高度的螢幕微分，近看才不會出現 2×2 的階梯
  let gu = dpdx(i.w) * dpdx(i.uv.x) + dpdy(i.w) * dpdy(i.uv.x); let rt = saturate(rd / 0.30); let bn = normalize(normalize(i.n) - gu / max(length(gu), 1e-9) * sign(0.5 - rayf) * 4.0 * rt * (1.0 - rt) * select(0.34, 0.20, i.part.y > 2.5 && i.part.y < 6.5) * (1.0 - 0.55 * k) * min(vis, 1.0) - gu / max(length(gu), 1e-9) * step(0.5, i.part.z) * (fract(i.uv.x) - 0.27) * 11.0 * exp(-pow((fract(i.uv.x) - 0.27) / 0.17, 2.0)) * 0.42 * smoothstep(0.0, 0.25, k) * min(vis, 1.0));
  clip_mirror(i.w);
  // 離當地水面的高度：浪谷裡露出來的皮膚是乾的，不能用 y=0 判斷
  var wy = i.w.y; if (G.flags.x < 0.5 && abs(wy) < 0.16) { wy -= wave_h(i.w.xz) + ripple_s(i.w.xz).x; }
  var n = normalize(i.n); let v = normalize(G.cam.xyz - i.w); let sg = select(-1.0, 1.0, i.part.z >= 0.0);
  var alb: vec3f; var rough = 0.35; var tr = vec3f(0.0); var coat = 0.8; var metal = 0.0; var ao = 1.0; var emis = vec3f(0.0);
  if (i.kind < 0.5) {
    // 尾柄末端：鱗片參差地蓋到尾鰭上，不是一刀切平
    let te0 = smoothstep(0.945, 0.998, i.uv.x + 0.030 * (noise2(vec2f(i.uv.y * 26.0, i.uv.x * 60.0)) - 0.5) + 0.010 * pow(abs(i.uv.y - 0.5) * 2.0, 3.0)); if (te0 > 0.02 + 0.96 * bayer(i.pos.xy + 5.588238 * G.flags.w)) { discard; }
    if (dot(n, v) < 0.0) { n = normalize(n - v * dot(n, v) * 1.02); }
    let T = -normalize(i.t - n * dot(i.t, n)); let B = cross(T, n) * sg; /* 貼圖的 u 朝尾、v 朝腹；i.t 朝頭，要反過來 */ let q = (tn.xy * 2.0 - 1.0002) * 1.0; let nz = sqrt(max(1.0 - dot(q, q), 0.05));
    n = normalize(n * nz + T * q.x + B * q.y); alb = tc.rgb; ao = tn.z * 1.3; let bk = smoothstep(0.34, 0.10, i.uv.y); rough = tn.w; if (gw > 90.0 && F.a.z > 0.02 && i.lp.x > 0.10) { let w = smoothstep(90.0, 220.0, gw) * smoothstep(0.05, 0.30, F.a.z) * (1.0 - smoothstep(0.88, 0.97, i.part.y)); alb = mix(alb, vec3f(0.115, 0.016, 0.014) * (0.5 + 0.9 * noise2(vec2f(i.lp.z * 900.0, 3.0))), w); ao *= 1.0 - 0.45 * w; rough = mix(rough, 0.25, w); }
    ao *= 1.0 - 0.62 * F.a.z * smoothstep(0.022, 0.0, i.lp.x - 0.238 - 0.0) * smoothstep(0.03, 0.0, i.part.y) * step(0.12, i.lp.x) * smoothstep(0.07, 0.03, abs(i.lp.z + 0.02)); ao *= mix(1.0, 0.45, smoothstep(0.38, 0.12, i.uv.y) * smoothstep(0.10, 0.25, i.uv.x)); coat = 0.70 * tn.z * mix(1.0, 0.45, bk);
    // 鰓蓋後緣的軟膜：薄、有放射狀細紋，只有最外一線是淡的
    if (i.lp.x > 0.15 && i.lp.x < 0.262 && i.part.y > 0.02) { let op = i.lp.x - opx(i.lp.z); let r = smoothstep(-0.020, -0.007, op) * smoothstep(0.05, 0.5, i.part.y); let m = noise2(vec2f(i.lp.z * 520.0, op * 420.0)) * 0.55 + noise2(vec2f(i.lp.z * 170.0 + 9.0, op * 190.0)) * 0.45;
      alb = mix(alb, alb * mix(vec3f(0.48, 0.51, 0.42), vec3f(0.88, 0.87, 0.74), smoothstep(0.2, 0.8, m)) , r); alb *= 1.0 - 0.45 * smoothstep(0.0022, 0.0, abs(op + 0.0052)) * (0.4 + 0.6 * m); ao *= mix(1.0, 0.75, r); }
    // 鱗片的銀光隨角度偏綠或偏紫
    let h = normalize(v + G.sun.xyz); let ph = dot(n, h) * 7.0 + i.uv.x * 9.0; let iri = 0.5 + 0.5 * cos(vec3f(0.0, 2.1, 4.2) + ph); alb = mix(alb, alb * (0.82 + 0.36 * iri), tc.a * 0.55); metal = tc.a * 0.42;
    if (wy < 0.0) { alb *= mix(vec3f(0.80, 0.84, 0.74), vec3f(0.79, 0.94, 0.90), G.flags.x) * mix(1.0, 0.70, bk); metal *= mix(1.0, 0.5, bk); } // 水先吃掉紅光：腹部偏灰綠，背更沉
  } else if (i.kind < 1.5) {
    if (i.part.y > 7.5) { if (k > 0.990 - 0.025 * noise2(vec2f(i.uv.x * 1.4, 3.0))) { discard; } }
    n = bn; if (dot(n, v) < 0.0) { n = -n; } let paired = step(2.5, i.part.y) * step(i.part.y, 6.5); let sp = step(0.5, i.part.z); let blo = noise2(vec2f(i.uv.x * 0.9, k * 5.0) + i.part.y * 7.0);
    let memb = mix(vec3f(0.290, 0.206, 0.170), vec3f(0.400, 0.330, 0.255), paired); alb = mix(memb, mix(vec3f(0.130, 0.088, 0.064), vec3f(0.205, 0.155, 0.110), paired), ray * 0.75 * mix(1.0, smoothstep(0.05, 0.75, k), sp)); alb *= 0.72 + 0.50 * blo; if (paired > 0.5) { let dot0 = smoothstep(0.66, 0.84, noise2(vec2f(i.uv.x * 4.1 + 5.0, k * 58.0))) * (1.0 - smoothstep(0.10, 0.34, rd)); alb = mix(vec3f(0.262, 0.200, 0.146), vec3f(0.470, 0.385, 0.300), smoothstep(0.32, 0.85, ray) * 0.85) * (0.78 + 0.40 * blo) * (1.0 - 0.42 * dot0 * min(vis, 1.0)) * mix(vec3f(0.34, 0.31, 0.29), vec3f(1.0), smoothstep(0.02, 0.62, k + 0.22 * (fract(i.uv.x * 0.0714) - 0.6) * -1.0)); } let bars = smoothstep(0.42, 0.75, noise2(vec2f(i.uv.x * 1.7, k * 9.0) + 3.3 * i.part.y)); alb *= 1.0 - 0.30 * bars * (1.0 - ray);
    let tailf = step(7.5, i.part.y); let basec = smoothstep(mix(select(mix(0.46, 0.30, paired), 0.30, wy < 0.0), 0.92, tailf), mix(0.0, 0.24, tailf), k + 0.12 * (blo - 0.5)); let tb = textureSampleLevel(skin_c, smp_clamp, vec2f(0.955 - 0.03 * k, saturate(0.5 - i.lp.z / (0.100 + 0.22 * k))), 2.0).rgb; alb = mix(alb, mix(vec3f(0.040, 0.046, 0.030), tb * mix(1.0, 0.72, ray), tailf), basec * mix(0.88, 1.0, tailf)); let ff = fract(i.uv.x); let strip = sp * smoothstep(0.40, 0.20, k + 0.17 * exp(-pow((ff - 0.42) / 0.24, 2.0)) + 0.10 * (blo - 0.5)) * smoothstep(0.015, 0.05, k); let edge = sp * smoothstep(0.90, 1.0, k); let crease = sp * exp(-pow((ff - 0.20) / 0.10, 2.0)) * (1.0 - 0.6 * k);
    alb = mix(alb, vec3f(0.012, 0.016, 0.026), strip * 0.92); alb = mix(alb, vec3f(0.27, 0.125, 0.070), edge * 0.55); alb *= 1.0 - 0.38 * crease;
    // 硬棘之間的膜一褶一褶：靠前一根棘亮、往下一根棘漸暗，褶面還有細皺
    let wr = 1.0 - abs(noise2(vec2f(i.uv.x * 2.6 + k * 3.0, k * 7.0 - i.uv.x * 1.1)) * 2.0 - 1.0); let ple = mix(1.0, mix(1.16, 0.66, smoothstep(0.30, 0.96, ff)) * (1.0 - 0.15 * pow(wr, 7.0) * smoothstep(0.2, 0.5, k)), sp); alb *= ple;
    let bl2 = paired * smoothstep(0.50, 0.78, noise2(vec2f(i.uv.x * 0.62 + 11.0, k * 6.5)) * 0.7 + 0.3 * noise2(vec2f(i.uv.x * 2.1, k * 19.0))); alb *= 1.0 - 0.38 * bl2;
    let thin = ple * (1.0 - 0.35 * bl2) * (1.0 - select(0.75, mix(0.75, 0.10, paired), wy < 0.0) * ray) * pow(1.0 - basec, 1.7) * mix(0.75, 1.0, k) * (1.0 - 0.92 * strip) * (1.0 - 0.45 * crease) * (1.0 - 0.30 * edge);
    tr = mix(vec3f(0.54, 0.385, 0.325), vec3f(0.46, 0.39, 0.31), paired) * mix(vec3f(1.0), vec3f(0.42, 0.50, 0.48), tailf) * thin * (0.55 + 0.75 * blo) * 1.05 * select(vec3f(0.335, 0.420, 0.590), vec3f(0.10, 0.18, 0.165), wy < 0.0); alb *= select(mix(vec3f(0.62, 0.68, 0.74), vec3f(0.92, 0.96, 1.0), paired), mix(vec3f(0.42, 0.58, 0.66), vec3f(0.62, 0.86, 0.92), paired), wy < 0.0); rough = 0.38; coat = 0.45; ao = 1.0 - 0.45 * basec;
    if (wy < 0.0) { alb = mix(alb, vec3f(0.330, 0.345, 0.270) * mix(0.55, 1.0, G.flags.x) * (0.75 + 0.5 * blo), smoothstep(0.15, 0.8, ray) * 0.85 * (1.0 - 0.70 * basec)); alb *= (1.0 - mix(0.50, 0.32, paired) * (1.0 - ray)) * mix(1.0, 1.45, paired); tr *= mix(vec3f(1.0), vec3f(1.25, 0.88, 0.80), paired) * mix(1.0, 0.62 + 0.75 * smoothstep(0.32, 0.85, ray), paired); } // 水裡正面受光：鰭條淺、膜深
  } else if (i.kind < 2.5) {
    // 眼：虹膜在角膜下面，瞳孔略呈水滴形
    let eu = i.uv - F.b.yz * smoothstep(1.0, 0.55, length(i.uv)); let r0 = length(i.uv); let q = eu * mix(1.0, 0.86, smoothstep(1.0, 0.0, r0)); let r = length(q * vec2f(1.0, 1.04)); let a = atan2(q.y, q.x); let pr = 0.500 + 0.040 * smoothstep(0.6, 1.0, -q.x / max(r, 1e-3)); let fib = noise2(vec2f(a * 14.0, r * 5.0)) * 0.6 + noise2(vec2f(a * 37.0, r * 9.0)) * 0.4;
    let iris = mix(vec3f(0.075, 0.034, 0.025), vec3f(0.026, 0.013, 0.010), smoothstep(0.55, 0.84, r)) * (0.55 + 0.9 * fib); let gold = vec3f(0.40, 0.30, 0.215) * (0.7 + 0.6 * fib);
    alb = mix(iris, gold, smoothstep(pr + 0.095, pr + 0.045, r)); alb = mix(vec3f(0.0025, 0.003, 0.004), alb, smoothstep(pr - 0.012, pr + 0.014, r)); alb = mix(alb, vec3f(0.006, 0.006, 0.005), smoothstep(0.76, 0.86, r)); rough = 0.31; coat = 0.70; ao = mix(1.0, 0.35, smoothstep(0.70, 0.88, r0));
    // 上眼眶投下的陰影
    ao *= mix(1.0, 0.55, smoothstep(0.25, 0.85, i.uv.y));
  } else if (i.kind < 3.5) {
    if (dot(n, v) < 0.0) { n = -n; } let l = i.uv.x; let w = i.uv.y; let m = noise2(vec2f(l * 26.0, w * 5.0)) * 0.5 + noise2(vec2f(l * 90.0, w * 16.0)) * 0.5; alb = mix(vec3f(0.232, 0.222, 0.165), vec3f(0.365, 0.246, 0.200), smoothstep(-0.95, 0.10, -w + 0.7 * (m - 0.5))); alb = mix(alb, vec3f(0.10, 0.11, 0.08), smoothstep(0.35, 0.0, l) * 0.5); alb *= 0.72 + 0.55 * m; let sp = smoothstep(0.66, 0.80, noise2(vec2f(l * 105.0, w * 19.0))) * smoothstep(0.42, 0.62, noise2(vec2f(l * 13.0 + 4.0, w * 2.4))); alb = mix(alb, vec3f(0.030, 0.022, 0.018), sp * 0.62); let gr = smoothstep(0.045, 0.0, abs(w - 0.22 - 0.25 * (l - 0.7))) * smoothstep(0.45, 0.62, l); alb *= 1.0 - 0.55 * gr; alb *= 1.0 - 0.30 * smoothstep(0.80, 1.0, w); ao = 1.0 - 0.55 * smoothstep(0.80, 1.0, w) - 0.20 * smoothstep(0.85, 1.0, -w); rough = 0.30; coat = 0.8;
  } else {
    // 口腔：唇粉、往裡變暗紅；唇緣一圈細齒
    if (dot(n, v) < 0.0) { n = -n; } let d = i.uv.y; let m = noise2(i.uv * vec2f(300.0, 30.0)); let deep = smoothstep(-0.01, 0.075, i.uv.x) * smoothstep(0.08, 0.42, d); alb = mix(vec3f(0.46, 0.285, 0.220), vec3f(0.235, 0.085, 0.062), smoothstep(0.12, 0.42, d)); alb *= 0.75 + 0.5 * m; let teeth = smoothstep(0.55, 0.80, noise2(i.uv * vec2f(900.0, 60.0))) * smoothstep(0.12, 0.22, d) * smoothstep(0.42, 0.30, d); alb = mix(alb, vec3f(0.55, 0.47, 0.38), teeth * 0.7); ao = mix(0.85, 0.10, max(deep, i.part.y)); rough = 0.22; coat = 0.9 * (1.0 - deep); tr = vec3f(0.30, 0.07, 0.04) * (1.0 - deep) * 0.35;
  }
  // 薄鰭兩面都會受光，而且自己不投影，所以陰影不必偏移；掠射光下沿法線散開取樣，影子邊緣才柔
  let fin_k = i.kind > 0.5 && i.kind < 1.5; let so = normalize(i.n) * select(select(1.0, sign(dot(i.n, v)), i.kind > 0.5), 0.0, fin_k); var sh = 0.0;
  if (fin_k) { let j = bayer(i.pos.xy + 5.588238 * G.flags.w); for (var q = 0; q < 3; q++) { sh += shadow_at(i.w + normalize(i.n) * ((f32(q) + j) / 3.0 - 0.5) * 0.045, so) / 3.0; } } else { sh = shadow_at(i.w, so); }
  ao *= occl(i.w, n, 1.0);
  // 從水面上看水裡的魚：水中的光幾乎都從頭頂下來，側面只分到兩三成、肚子更少，所以只有背脊一線亮，整條是暗橄欖色
  if (wy < 0.0 && G.flags.x < 0.5) { let q = smoothstep(0.0, 0.05, -wy); let dn = mix(1.0, mix(0.10, 0.62, smoothstep(-0.55, 0.95, n.y)), q); ao *= dn; sh *= mix(1.0, 0.42, q); alb = mix(alb, vec3f(dot(alb, vec3f(0.30, 0.55, 0.15))) * vec3f(1.02, 1.0, 0.80), 0.35 * q); metal *= 1.0 - 0.45 * q; }
  if (wy < 0.0 && i.kind < 0.5) { // 水裡的鱗片底下是一層銀色反光細胞：背上映著頭頂的天窗，扭身時整片鱗閃一下
    let dp = -wy; let sl = sun_w(); let h = normalize(v + sl); let up = smoothstep(0.10, 0.80, n.y); let att = exp(-vec3f(0.34, 0.18, 0.21) * dp / sl.y);
    let g = pow(sat(dot(n, h)), 40.0) * 0.42 + pow(sat(dot(n, h)), 260.0) * 3.0; let nv = sat(dot(n, v));
    let hd = 1.0 - smoothstep(0.20, 0.34, i.uv.x); let ew = env_water(reflect(-v, n), mix(0.30, 0.85, hd), dp); // 頭部沒有鱗，反光要糊一點；水把天空的藍吃掉，留下偏綠的白
    emis += (vec3f(dot(ew, vec3f(0.30, 0.55, 0.15))) * vec3f(0.84, 1.0, 0.80) * (0.09 + 0.36 * pow(1.0 - nv, 3.0)) * up + G.sun_col.rgb * G.sun.w * vec3f(0.84, 1.0, 0.92) * att * caustic(i.w) * sh * g * 0.15) * ao * ao;
  }
  // 離水的魚身是濕的：水膜讓皮膚變深、對比變強，直射陽光下不會曬成粉白。捧在手上的另外調過，不動
  if (wy >= 0.0 && F.b.w < 0.999 && i.kind < 1.5) { let lit = sat(dot(n, G.sun.xyz)) * sh; let y = dot(alb, vec3f(0.3, 0.6, 0.1)); let wet = smoothstep(0.0, 0.02, wy) * (1.0 - F.b.w);
    alb = mix(alb, alb * mix(vec3f(1.0), select(vec3f(0.98, 0.90, 0.82), vec3f(0.78, 0.92, 0.80), i.kind < 0.5), 0.4 + 0.6 * lit) * mix(0.86, select(0.42, mix(0.17, 0.36, smoothstep(0.08, 0.50, y)), i.kind < 0.5), lit), wet); coat *= mix(1.15, 0.45, lit * wet); metal *= 1.0 - 0.80 * lit * wet; rough = mix(rough, 0.55, 0.7 * lit * wet); if (i.kind > 0.5) { coat *= mix(1.0, 0.16 + 0.55 * smoothstep(0.55, 0.95, ray), wet); rough = mix(rough, 0.72, wet * 0.8); } // 濕鰭的反光只落在鰭條背上，整片不會像鏡子一樣同時發亮
    if (i.kind < 0.5) { let hd = (1.0 - smoothstep(0.20, 0.34, i.uv.x)) * wet; coat *= 1.0 - 0.62 * hd; metal *= 1.0 - 0.6 * hd; rough = mix(rough, 0.60, 0.6 * hd); } tr *= mix(1.0, 0.45, lit); }
  // 往下流的水：另一層光滑的面，鏡面反射跟著水珠與水路的坡度走，底下的皮膚變深
  if (i.kind < 0.5 && wy > 0.0 && F.fr[0].w > 0.0) { var q = rill(i.uv, sg); let cov = smoothstep(0.00005, 0.00013, q.x); let gn = 2.6 + 14.0 * cov * (1.0 - cov); q = vec3f(q.x, q.yz * gn / (1.0 + 0.55 * gn * length(q.yz))); // 貼圖把水的邊緣抹平了，補回接觸線的陡坡
    if (cov > 0.0) { let n0 = normalize(i.n) * select(-1.0, 1.0, dot(i.n, v) > 0.0); let T = -normalize(i.t - n0 * dot(i.t, n0)); let B = cross(T, n0) * sg; let nf = normalize(n0 - (T * q.y + B * q.z) * 1.1 + (n - n0) * 0.25); let nv = sat(dot(nf, v)); let Fr = 0.03 + 0.97 * pow(1.0 - nv, 5.0);
      // 水珠是小透鏡：光從上方偏太陽那側來，折進去後迎光的邊暗、背光的邊亮
      let lx = 1.5 * dot(T * q.y + B * q.z, normalize(vec3f(G.sun.x * 3.2, 1.0, G.sun.z * 0.4))); let lens = 1.0 + select(max(lx, -1.2) * 0.22, min(lx, 1.2) * 0.85, lx > 0.0); alb *= (1.0 - 0.20 * cov) * mix(1.0, lens, min(cov * 1.6, 1.0)); coat *= 1.0 - cov; rough = mix(rough, 0.5, cov * 0.5); n = normalize(mix(n, nf, 0.30 * cov));
      emis += cov * (env_spec(reflect(-v, nf), 0.30) * Fr * mix(1.0, ao, 0.6) + ggx(nf, v, G.sun.xyz, 0.10, vec3f(0.02)) * G.sun_col.rgb * G.sun.w * sh); } }
  let L = shade(Surf(alb, n, rough, metal, ao, tr, emis, coat), vec3f(i.w.x, wy, i.w.z), v, sh * mix(1.0, ao, 0.7));
  return Out(vec4f(finish(L.c, i.w), select(L.amb, distance(G.cam.xyz, i.w), G.flags.y > 0.5)), motion(i.cur, i.prev), vec4f(enc_n(n), rough, 0.0));
}
