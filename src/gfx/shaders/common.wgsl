struct Globals {
  vp: mat4x4f, ivp: mat4x4f, pvp: mat4x4f, view: mat4x4f, refl_vp: mat4x4f,
  shadow: array<mat4x4f, 3>,
  cam: vec4f,        // xyz, 時間
  sun: vec4f,        // 方向, 強度
  sun_col: vec4f,
  screen: vec4f,     // 寬 高 1/寬 1/高
  jitter: vec4f,     // 本格 xy、上格 zw
  ripple: vec4f,     // 原點 x z、格寬、格數
  lens: vec4f,       // 對焦距離、光圈、曝光、近裁面
  flags: vec4f,      // 相機在水下、鏡面通道、畫質、水面高度（相機處）
  shadow_sz: vec4f,
  wind: vec4f,
  waves: array<vec4f, 24>,   // kx kz w*t+ph amp
  occ: array<vec4f, 18>,     // 接觸遮蔽的膠囊：端點＋半徑、端點＋對象（1 魚、2 手）
};
@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var smp_clamp: sampler;
@group(0) @binding(3) var smp_cmp: sampler_comparison;
@group(0) @binding(4) var shadow_tex: texture_depth_2d_array;
@group(0) @binding(5) var ripple_tex: texture_2d<f32>;
@group(0) @binding(6) var leaf_tex: texture_2d<f32>; // 枝葉：葉面傾斜 xy、明暗、不透明度
@group(0) @binding(7) var wave0: texture_2d<f32>;
@group(0) @binding(8) var wave1: texture_2d<f32>;
@group(0) @binding(9) var sky_tex: texture_2d<f32>;
@group(0) @binding(10) var caustic_tex: texture_2d<f32>;

const PI = 3.14159265;
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn hash21(p: vec2f) -> f32 { var q = fract(p * vec2f(123.34, 456.21)); q += dot(q, q + 45.32); return fract(q.x * q.y); }
fn hash31(p: vec3f) -> f32 { var q = fract(p * 0.1031); q += dot(q, q.zyx + 31.32); return fract((q.x + q.y) * q.z); }
// 格點雜湊一律用整數：浮點版在相鄰兩格算出的值會差一點點，跨過 0/1 就整塊跳色
fn mixh(h0: u32) -> f32 { var h = h0; h = (h ^ (h >> 15u)) * 0x85ebca6bu; h = (h ^ (h >> 13u)) * 0xc2b2ae35u; h = h ^ (h >> 16u); return f32(h >> 8u) / 16777216.0; }
fn lat2(p: vec2f) -> f32 { let q = bitcast<vec2u>(vec2i(p)); return mixh((q.x * 0x8da6b343u) ^ (q.y * 0xd8163841u)); }
fn lat3(p: vec3f) -> f32 { let q = bitcast<vec3u>(vec3i(p)); return mixh((q.x * 0x8da6b343u) ^ (q.y * 0xd8163841u) ^ (q.z * 0xcb1ab31fu)); }
fn noise2(p: vec2f) -> f32 { // 0~1
  let i = floor(p); let f = p - i; let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(lat2(i), lat2(i + vec2f(1.0, 0.0)), u.x), mix(lat2(i + vec2f(0.0, 1.0)), lat2(i + vec2f(1.0, 1.0)), u.x), u.y);
}
fn noise3(p: vec3f) -> f32 {
  let i = floor(p); let f = p - i; let u = f * f * (3.0 - 2.0 * f);
  let a = mix(mix(lat3(i), lat3(i + vec3f(1.0, 0.0, 0.0)), u.x), mix(lat3(i + vec3f(0.0, 1.0, 0.0)), lat3(i + vec3f(1.0, 1.0, 0.0)), u.x), u.y);
  let b = mix(mix(lat3(i + vec3f(0.0, 0.0, 1.0)), lat3(i + vec3f(1.0, 0.0, 1.0)), u.x), mix(lat3(i + vec3f(0.0, 1.0, 1.0)), lat3(i + vec3f(1.0, 1.0, 1.0)), u.x), u.y);
  return mix(a, b, u.z);
}
fn fbm2(p0: vec2f, n: i32) -> f32 { var p = p0; var s = 0.0; var a = 0.5; for (var i = 0; i < n; i++) { s += a * noise2(p); p = mat2x2f(1.6, 1.2, -1.2, 1.6) * p + 3.1; a *= 0.5; } return s; }
fn fbm3(p0: vec3f, n: i32) -> f32 { var p = p0; var s = 0.0; var a = 0.5; for (var i = 0; i < n; i++) { s += a * noise3(p); p = p * 2.03 + vec3f(3.1, 1.7, 9.2); a *= 0.5; } return s; }
fn bayer(p: vec2f) -> f32 { return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715)))); }

// 枝葉片：uv.x = 10 + 2×格 + u。導數要在分支外先算好
fn leaf_at(uv: vec2f, gx: vec2f, gy: vec2f) -> vec4f { let q = uv.x - 10.0; let t = floor(q * 0.5); let k = vec2f(0.5, -0.5); return textureSampleGrad(leaf_tex, smp_clamp, (vec2f(t - 2.0 * floor(t * 0.5), floor(t * 0.5)) + vec2f(q - t * 2.0, 1.0 - uv.y)) * 0.5, gx * k, gy * k); }
// ---- 天空 ----
// 梯度雜訊：整數雜湊，沒有格子折痕（天空專用），約 0~1
fn grad2(i: vec2i) -> vec2f { var h = (bitcast<u32>(i.x) * 1597334677u) ^ (bitcast<u32>(i.y) * 3812015801u); h = (h ^ (h >> 15u)) * 2246822519u; h = h ^ (h >> 13u); let a = f32(h & 0xffffu) * 9.58738e-5; return vec2f(cos(a), sin(a)); }
fn gnoise(p: vec2f) -> f32 { let f0 = floor(p); let i = vec2i(f0); let f = p - f0; let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  let a = dot(grad2(i), f); let b = dot(grad2(i + vec2i(1, 0)), f - vec2f(1.0, 0.0)); let c = dot(grad2(i + vec2i(0, 1)), f - vec2f(0.0, 1.0)); let d = dot(grad2(i + vec2i(1, 1)), f - vec2f(1.0, 1.0));
  return 0.5 + 0.72 * mix(mix(a, b, u.x), mix(c, d, u.x), u.y); }
// 積雲：低頻決定雲塊，折疊雜訊給出花椰菜般的邊緣
fn cloud_d(p0: vec2f, n: i32) -> f32 {
  var p = p0 + (vec2f(gnoise(p0 * 0.7 + 7.3), gnoise(p0 * 0.7 + 31.7)) - 0.5) * 0.45; var s = 0.0; var a = 0.5; var b = 0.0; var q = p * 2.3 + 11.0;
  for (var k = 0; k < n; k++) { s += a * gnoise(p); p = mat2x2f(1.6, 1.2, -1.2, 1.6) * p + 3.1; b += a * abs(gnoise(q) * 2.0 - 1.0); q = mat2x2f(1.6, 1.2, -1.2, 1.6) * q + 5.7; a *= 0.5; }
  return s + (0.24 - b) * 0.46;
}
// 雲的外形（平面低頻＋高度）與表面的咬痕（三維）
fn cloud_w(q: vec2f, s: f32) -> f32 { let u = q + (vec2f(gnoise(q * 0.7 + 7.3), gnoise(q * 0.7 + 31.7)) - 0.5) * 0.45; let n = 0.56 * gnoise(u * 1.05) + 0.30 * gnoise(u * 2.3 + 3.1) + 0.14 * gnoise(u * 5.1 + 9.7); return n - 0.520 - 0.17 * s * s - 0.05 * smoothstep(0.10, 0.0, s); }
fn cloud_e(p: vec3f) -> f32 { return (0.47 - abs(noise3(p * 9.0 + 3.0) * 2.0 - 1.0)) * 0.085 + (0.47 - abs(noise3(p * 21.0 + 7.0) * 2.0 - 1.0)) * 0.045 + (noise3(p * 47.0) - 0.5) * 0.030; }
var<private> sky_j: f32 = 0.5; // 雲層取樣的起點，畫面上逐像素錯開，由 TAA 抹平
fn sky(d0: vec3f, sun_disk: f32) -> vec3f {
  let d = normalize(vec3f(d0.x, max(d0.y, 0.002), d0.z));
  let mu = dot(d, G.sun.xyz); let m = sat(mu); let h = d.y;
  // 晨光：天頂灰藍、地平線粉橘，越靠近太陽越金
  var c = mix(vec3f(0.98, 0.66, 0.52), vec3f(0.235, 0.340, 0.500), pow(sat(h * 2.6), 0.50));
  c = mix(c, vec3f(1.45, 0.72, 0.34), (0.78 * pow(m, 7.0) + 0.13 * pow(m, 2.0)) * exp(-h * 2.6));
  c *= 0.80;
  let hz = smoothstep(0.015, 0.14, h);
  if (hz > 0.0) {
    let p = d.xz / (h + 0.50) * 1.30 + vec2f(G.cam.w * 0.0022, 3.7); let sd = normalize(G.sun.xz);
    // 有厚度的雲層：低頻平面雜訊決定雲塊在哪、有多高，三維雜訊把表面咬成花椰菜；由雲底往上走，碰到雲就幾乎停住
    let ns = select(select(6, 12, G.wind.y > 1.5), 5, G.flags.y > 0.5); var tr = 1.0; var acc = vec3f(0.0); let back = 0.9 * pow(m, 5.0) + 1.6 * pow(m, 60.0); let sl = sd * 0.075;
    for (var k = 0; k < ns; k++) {
      let s = (f32(k) + sky_j) / f32(ns); let q = p * (1.0 + 0.045 * s); let w = cloud_w(q, s); if (w < -0.10) { continue; }
      let e3 = vec3f(q, s * 0.16); let den = smoothstep(0.0, 0.10, w + cloud_e(e3)); if (den <= 0.0) { continue; }
      // 明暗用密度的坡度：大尺度分出向光面與背光面，小尺度刻出一團團的花椰菜；厚的地方與雲底偏暗
      let g1 = w - cloud_w(q + sl, s + 0.12); let g2 = cloud_e(e3) - cloud_e(e3 + vec3f(sl * 0.42, 0.022)); let lit = sat(0.47 + g1 * 5.0 + g2 * 6.5 + 0.30 * s - 0.50 * smoothstep(0.0, 0.15, w));
      let e = mix(vec3f(0.350, 0.330, 0.385), vec3f(1.50, 1.10, 0.90), lit * lit * (3.0 - 2.0 * lit)) + vec3f(1.1, 0.55, 0.26) * back * (0.20 + 0.80 * lit);
      let al = 1.0 - exp(-den * 30.0 / f32(ns)); acc += e * al * tr; tr *= 1.0 - al; if (tr < 0.03) { break; }
    }
    let thin = 0.22 * smoothstep(0.34, 0.47, cloud_d(p * vec2f(0.8, 1.1) + 17.0, 5)); // 高處一層淡淡的薄雲
    c = mix(c, vec3f(0.98, 0.78, 0.70) + vec3f(1.1, 0.55, 0.26) * back * 0.6, thin * hz); let cov = (1.0 - tr) * hz; let cc = acc / max(1.0 - tr, 1e-3);
    c = mix(c, cc, cov * 0.94);
    c += vec3f(1.0, 0.52, 0.22) * (pow(m, 1100.0) * 5.0 + pow(m, 160.0) * 0.9 + pow(m, 30.0) * 0.55) * (1.0 - cov * 0.6); c += vec3f(1.0, 0.72, 0.46) * sun_disk * smoothstep(0.999945, 0.999975, mu) * 1300.0 * (1.0 - cov * 0.9);
  } else { c += vec3f(1.0, 0.52, 0.22) * (pow(m, 1100.0) * 5.0 + pow(m, 160.0) * 0.9 + pow(m, 30.0) * 0.55); }
  return c;
}
fn sky_uv(d: vec3f) -> vec2f { return vec2f(atan2(d.x, -d.z) / 6.2831853 + 0.5, clamp(sqrt(max(d.y, 0.0)), 0.004, 0.996)); }
fn sky_env(d: vec3f, lod: f32) -> vec3f { return textureSampleLevel(sky_tex, smp, sky_uv(d), lod).rgb; } // 烘好的天空，含模糊階層
fn ambient(n: vec3f) -> vec3f {
  let up = vec3f(0.50, 0.55, 0.68); let hor = vec3f(0.62, 0.50, 0.42); let dn = vec3f(0.13, 0.12, 0.09);
  let s = pow(sat(dot(n, normalize(vec3f(G.sun.x, 0.25, G.sun.z))) * 0.5 + 0.5), 2.0);
  return (select(mix(hor, dn, -n.y), mix(hor, up, n.y), n.y > 0.0) + vec3f(0.55, 0.32, 0.17) * s) * 0.55;
}

// ---- 水下的陽光 ----
// 折射後的方向：低角度的太陽進水後仍有約 42 度高
fn sun_w() -> vec3f { let h = G.sun.xz / 1.333; return vec3f(h.x, sqrt(max(1.0 - dot(h, h), 0.01)), h.y); }
// 陰影圖只認直線光：把水下的點沿折射光退回水面，再沿空氣中的光線前進同樣距離
fn sun_space(p: vec3f) -> vec3f { if (p.y >= 0.0) { return p; } let w = sun_w(); return p + (w - G.sun.xyz) * (-p.y / w.y); }

// ---- 陰影 ----
fn shadow_at(p: vec3f, n: vec3f) -> f32 {
  for (var c = 0; c < 3; c++) {
    let q = G.shadow[c] * vec4f(sun_space(p + n * G.shadow_sz[c] * 2.0), 1.0);
    let uv = q.xy * vec2f(0.5, -0.5) + 0.5;
    if (all(uv > vec2f(0.01)) && all(uv < vec2f(0.99)) && q.z > 0.0 && q.z < 1.0) {
      var s = 0.0; let t = 1.0 / G.shadow_sz.w; let a = bayer(vec2f(p.x * 971.0 + p.z * 313.0, p.y * 717.0) + 5.588238 * G.flags.w) * 6.28;
      let r = mat2x2f(cos(a), sin(a), -sin(a), cos(a)) * t * 1.4;
      s += textureSampleCompareLevel(shadow_tex, smp_cmp, uv + r * vec2f(-0.94, -0.4), c, q.z);
      s += textureSampleCompareLevel(shadow_tex, smp_cmp, uv + r * vec2f(0.94, -0.77), c, q.z);
      s += textureSampleCompareLevel(shadow_tex, smp_cmp, uv + r * vec2f(-0.09, 0.93), c, q.z);
      s += textureSampleCompareLevel(shadow_tex, smp_cmp, uv + r * vec2f(0.35, 0.29), c, q.z);
      return s * 0.25;
    }
  }
  return 1.0;
}

// ---- 水面高度：與 sim/water.rs 相同的式子 ----
fn gust(p: vec2f) -> f32 {
  let t = G.cam.w;
  let a = sin(p.x * 0.061 + p.y * 0.113 + t * 0.05) + sin(p.x * 0.127 - p.y * 0.049 + 1.7 - t * 0.037) + 0.7 * sin(p.x * 0.031 + p.y * 0.29 + 0.6 + t * 0.03);
  return 0.30 + 0.70 * smoothstep(-1.3, 1.6, a);
}
fn ripple_s(p: vec2f) -> vec4f { // h, foam, dhdx, dhdz
  let uv = (p / G.ripple.z - G.ripple.xy + 0.5) / G.ripple.w;
  let e = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y)) * G.ripple.w;
  if (e < 1.0) { return vec4f(0.0); }
  return textureSampleLevel(ripple_tex, smp_clamp, uv, 0.0) * sat(e / 10.0);
}
fn wave_h(p: vec2f) -> f32 {
  var h = 0.0;
  for (var i = 0; i < 24; i++) { let w = G.waves[i]; h += w.w * sin(w.x * p.x + w.y * p.y + w.z); }
  return h * gust(p);
}
// ---- 霧 ----
// 太陽從對岸樹梢後面照過來：把點沿陽光退回林線那個平面，看它從樹梢上方還是枝葉縫隙穿過。1＝照得到
fn canopy(p: vec3f) -> f32 {
  let s = G.sun.xyz; let t = (p.z + 122.0) / -s.z; if (t < 0.0) { return 1.0; } let q = p + s * t;
  let gap = smoothstep(4.0, 30.0, abs(q.x - s.x / -s.z * 122.0)); let top = mix(1.5, 8.5, gap) + mix(3.0, 5.0, gap) * noise2(vec2f(q.x * 0.10, 3.0)) + 5.5 * noise2(vec2f(q.x * 0.42, 7.0)) + 2.5 * noise2(vec2f(q.x * 1.3, 11.0));
  return smoothstep(-1.2, 1.6, q.y - top) + 0.25 * smoothstep(0.62, 0.80, noise2(q.xy * vec2f(0.55, 0.35))) * smoothstep(3.0, 8.0, q.y);
}
// 沿視線取樣：x＝一縷縷薄霧的平均濃度，y＝其中照得到陽光的部分。樹前後的霧因此連續，光束也落在霧裡
fn mist(p: vec3f, d: f32, dir: vec3f) -> vec2f {
  let cp = G.vp * vec4f(p, 1.0); let j = bayer(floor((cp.xy / cp.w * 0.5 + 0.5) * G.screen.xy) + 5.588238 * G.flags.w); let m = min(d, 135.0); var s = vec2f(0.0);
  let n = select(5, 2, G.flags.y > 0.5); for (var i = 0; i < n; i++) { let f = 0.16 + 0.84 * (f32(i) + j) / f32(n); let q = G.cam.xyz + dir * m * f; let y = max(q.y, 0.0);
    let u = q * vec3f(0.050, 0.13, 0.050) + vec3f(G.cam.w * 0.018, -G.cam.w * 0.010, G.cam.w * 0.008); let w = smoothstep(0.34, 0.70, noise3(u) * 0.62 + noise3(u * 2.7 + 5.0) * 0.38) * (0.30 * exp(-0.10 * y) + 0.95 * exp(-0.42 * y)) * smoothstep(12.0, 55.0, m * f);
    s += vec2f(w, (w + 0.04) * sat(canopy(q))); }
  s /= f32(n); return vec2f(s.x, s.y / (s.x + 0.04));
}
// 從水面往上飄的霧舌：視線穿過三道固定距離的薄霧牆，每道有自己的起伏與破口。沿視線平均會把形狀抹掉，所以分開加
fn wisps(d: f32, dir: vec3f) -> f32 {
  let hd = max(length(dir.xz), 0.05); let t = G.cam.w; let n = select(3, 1, G.flags.y > 0.5); var s = 0.0;
  for (var i = 0; i < n; i++) {
    let dc = array<f32, 3>(58.0, 38.0, 84.0)[i]; let l = dc / hd; if (l > d) { continue; } let q = G.cam.xyz + dir * l; if (q.y > 11.0) { continue; } let y = max(q.y, 0.0);
    let g = vec3f(q.x + y * 0.55 - t * 0.22, y, q.z - t * 0.12); let big = noise3(vec3f(g.x * 0.055, 3.0 + t * 0.012, g.z * 0.055)); let mid = noise3(vec3f(g.x * 0.19 + 11.0, y * 0.07 - t * 0.02, g.z * 0.19));
    let h = 0.6 + 16.0 * smoothstep(0.22, 0.85, big) * (0.30 + 0.85 * mid * mid); let e = noise3(vec3f(g.x * 0.42, y * 0.30 - t * 0.07, g.z * 0.42)) * 0.65 + noise3(vec3f(g.x * 1.05, y * 0.62 - t * 0.12, g.z * 1.05 + 5.0)) * 0.35;
    let v = sat(1.0 - y / h); s += 0.92 * v * sqrt(v) * mix(1.0, smoothstep(0.10, 0.74, e), 0.30 + 0.45 * smoothstep(0.6, 4.0, y)) * exp(-0.13 * y) * smoothstep(0.0, 9.0, d - l); // 本體連續、只有上緣被咬碎；中間破洞會露出後面的暗樹，像鏡頭上的污漬
  }
  return s * select(0.33, 0.9, n == 1);
}
fn fog_above(c: vec3f, p: vec3f) -> vec3f { let g = fog_of(p); return mix(c, g.rgb, g.a); }
fn fog_of(p: vec3f) -> vec4f { // 霧色與濃度
  let v = p - G.cam.xyz; let d = length(v); let dir = v / max(d, 1e-4);
  let mu = sat(dot(dir, G.sun.xyz));
  // 指數高度霧（低處較濃）的解析積分
  let b = 0.80; let y0 = max(G.cam.y, 0.0); let y1 = max(p.y, 0.0);
  let k = select((exp(-b * y0) - exp(-b * y1)) / (b * (y1 - y0)), exp(-b * y0), abs(y1 - y0) < 0.01);
  var ms = vec2f(0.3, 1.0); if (d > 12.0) { ms = mix(ms, mist(p, d, dir), smoothstep(12.0, 30.0, d)); }
  let hy = max(y1 * 0.0125, 1e-3); let od = d * 0.0012 * (1.0 - exp(-hy)) / hy + min(d, 135.0) * (0.0060 * ms.x * smoothstep(25.0, 85.0, d) + 0.0085 * k * smoothstep(35.0, 115.0, d) * (0.20 + 1.9 * ms.x)) + 1.08 * wisps(d, dir);
  let f = 1.0 - exp(-od); let lit = ms.y;
  let col = vec3f(0.36, 0.32, 0.345) + (vec3f(0.12, 0.075, 0.035) + vec3f(1.42, 0.66, 0.22) * (0.13 * pow(mu, 3.0) + 0.80 * pow(mu, 10.0))) * (0.06 + 1.35 * lit);
  return vec4f(mix(col, sky_env(normalize(vec3f(dir.x, max(dir.y, 0.0) + 0.10, dir.z)), 4.5) * vec3f(0.74, 0.78, 0.88), smoothstep(140.0, 480.0, d) * 0.9), f); // 很遠的山融進天色
}
const W_ABS = vec3f(0.50, 0.32, 0.38);
const W_SCA = vec3f(0.036, 0.070, 0.054);
const W_DOWN = vec3f(0.76, 0.60, 0.65);
// 陽光在濁水裡的散射：往太陽那側（折射後的方向）黃而亮
fn sun_lobe(mu: f32, dy: f32) -> vec3f { let m = sat(mu); return vec3f(0.195, 0.272, 0.166) * (0.06 + pow(m, 3.0) * 0.30 + pow(m, 9.0) * 0.50) * (0.20 + 0.80 * smoothstep(-0.35, 0.5, dy)); }
// 遠處濁水的亮度：往上看亮、往下看暗，越深越暗
fn water_ins(dir: vec3f, depth: f32) -> vec3f { return (vec3f(0.076, 0.135, 0.105) * (0.10 + 0.90 * smoothstep(-0.70, 0.75, dir.y)) + sun_lobe(dot(dir, sun_w()), dir.y)) * exp(-W_DOWN * max(depth, 0.0)); }
fn water_fog(c: vec3f, d: f32, depth: f32, dir: vec3f) -> vec3f { let t = exp(-(W_ABS + 0.10) * (d + 0.30 * (1.0 - exp(-d * 3.5)))); return c * t + water_ins(dir, depth) * (1.0 - t); }
// 看進濁水時，亮度主要來自最近幾公尺：用那一段的平均深度，各種表面才會接得起來
fn fog_depth(dy: f32, d: f32) -> f32 { return max(-G.cam.y - dy * min(d, 2.0) * 0.50, 0.05); }
// 細波的強弱：貓爪風，一片皺、一片平
// 岸邊水一進一退：小浪沿岸斜斜走，快快湧上、慢慢退下。回傳此刻水舌到達的高度（公尺，0 是平均水面）
fn swash(p: vec2f, t: f32) -> f32 {
  let c = t * 0.34 + noise2(p * 0.26) * 3.4 + noise2(p * 1.1 + 5.0) * 0.55; let id = floor(c); let s = c - id; let a = 0.30 + 0.90 * noise2(vec2f(id * 7.31, 3.0) + p * 0.31);
  let up = smoothstep(0.0, 0.26, s); let dn = 1.0 - smoothstep(0.24, 1.0, s); return -0.003 + a * up * dn * (0.034 + 0.010 * noise2(p * 4.7 + 1.0) + 0.004 * noise2(p * 17.0));
}
fn ruffle(p: vec2f) -> f32 {
  let t = G.cam.w; let w = vec2f(0.864, 0.503); let q = vec2f(dot(p, w), dot(p, vec2f(-w.y, w.x)));
  let a = noise2(q * vec2f(0.050, 0.110) + vec2f(-t * 0.05, 3.0)); let b = noise2(q * vec2f(0.17, 0.42) + vec2f(-t * 0.11, 9.0)); let c = noise2(q * vec2f(0.6, 1.3) + vec2f(-t * 0.3, 1.0));
  return mix(0.10, 1.10, smoothstep(0.33, 0.68, a * 0.50 + b * 0.33 + c * 0.17));
}
// 焦散貼圖四個通道是四個深度；q＝光進水的位置，平均值 1
fn caustic_at(q: vec2f, d: f32) -> f32 {
  let c = textureSampleLevel(caustic_tex, smp, q / 6.3, 0.0);
  if (d < 0.25) { return mix(1.0, c.x, d * 4.0); } if (d < 0.7) { return mix(c.x, c.y, (d - 0.25) / 0.45); } if (d < 1.6) { return mix(c.y, c.z, (d - 0.7) / 0.9); } return mix(c.z, c.w, sat((d - 1.6) / 1.9));
}
fn caustic(p: vec3f) -> f32 { let w = sun_w(); let d = -p.y; let t = d / w.y; let q = p.xz + w.xz * t; return mix(1.0, caustic_at(q, d), (0.25 + 0.75 * sat(ruffle(q))) * exp(-0.09 * t)); }

// ---- 材質 ----
fn ggx(n: vec3f, v: vec3f, l: vec3f, rough: f32, f0: vec3f) -> vec3f {
  let h = normalize(v + l); let nh = sat(dot(n, h)); let nl = sat(dot(n, l)); let nv = max(dot(n, v), 1e-3); let vh = sat(dot(v, h));
  let a = max(rough * rough, 0.0015); let a2 = a * a; let dd = nh * nh * (a2 - 1.0) + 1.0;
  let D = a2 / (PI * dd * dd); let k = a * 0.5; let V = 0.25 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
  return D * V * (f0 + (1.0 - f0) * pow(1.0 - vh, 5.0)) * nl;
}
struct Surf { alb: vec3f, n: vec3f, rough: f32, metal: f32, ao: f32, trans: vec3f, emis: vec3f, coat: f32 };
struct Lit { c: vec3f, amb: f32 };
fn env_spec(r: vec3f, rough: f32) -> vec3f {
  let up = sky_env(normalize(vec3f(r.x, abs(r.y) + rough * 0.3, r.z)), rough * 6.0 + max(rough - 0.55, 0.0) * 8.0); // 粗糙面看到的天空要糊到沒有雲的形狀
  let g = mix(vec3f(0.07, 0.075, 0.06), vec3f(0.12, 0.13, 0.10), sat(r.y + 0.3));
  return mix(g, up, smoothstep(-0.05 - rough * 0.4, 0.12 + rough * 0.4, r.y));
}
// 水下的環境：頭頂約 97 度的圓錐裡是折射進來的天空，之外是濁水
fn env_water(r: vec3f, rough: f32, depth: f32) -> vec3f {
  let h = r.xz * 1.333; let a = normalize(vec3f(h.x, sqrt(max(1.0 - dot(h, h), 0.004)), h.y)); let e = 0.02 + rough * 0.45;
  return mix(water_ins(r, depth) * 1.4, sky_env(a, 1.0 + rough * 5.0) * vec3f(0.56, 1.10, 0.86) * exp(-W_DOWN * depth), smoothstep(0.661 - e, 0.661 + e, r.y));
}
// 膠囊遮蔽：越靠近、越正對它，天光越進不來
fn occl(p: vec3f, n: vec3f, who: f32) -> f32 { var o = 1.0; if (G.occ[0].w <= 0.0) { return o; }
  for (var i = 0; i < 9; i++) { let a = G.occ[2 * i]; let b = G.occ[2 * i + 1]; if (abs(b.w - who) > 0.5) { continue; } let ab = b.xyz - a.xyz; let v = a.xyz + ab * sat(dot(p - a.xyz, ab) / dot(ab, ab)) - p; let d = max(length(v), 1e-4); let q = min(a.w / d, 1.0); o *= 1.0 - 0.92 * sat(dot(n, v / d) * 0.85 + 0.15) * q * sqrt(q); }
  return o; }
fn shade(s: Surf, p: vec3f, v: vec3f, sh: f32) -> Lit {
  var l = G.sun.xyz; var sunc = G.sun_col.rgb * G.sun.w * sh; var ambc = ambient(s.n); let depth = -p.y;
  if (depth > 0.0) { l = sun_w(); let k = vec3f(0.34, 0.18, 0.21); let uw = G.flags.x > 0.5; // 從水面上看淺處的東西：整片天空（含暖色的天邊）都折進水裡，光接近中性，水的綠色要夠深才顯出來
    sunc *= mix(vec3f(0.84, 1.0, 0.92), vec3f(1.0, 0.97, 0.90), select(exp(-2.5 * depth), 0.0, uw)) * exp(-k * depth / l.y) * caustic(p) * select(0.30, 0.70, G.flags.x > 0.5); ambc *= exp(-k * depth) * mix(vec3f(0.86, 1.0, 0.92), vec3f(1.06, 0.95, 0.80), select(exp(-1.5 * depth), 0.0, uw)); }
  let nl = dot(s.n, l);
  let f0 = mix(vec3f(0.04), s.alb, s.metal); let dif = s.alb * (1.0 - s.metal);
  let nap = 1.0 + min(s.coat, 0.0); // 負的清漆＝絨面，鏡面反射打折
  var c = dif / PI * max(nl, 0.0) * sunc * PI * 0.32 + ggx(s.n, v, l, s.rough, f0) * sunc * nap;
  c += s.trans * sat(-nl * 0.6 + 0.4) * sunc * 0.32;
  let r = reflect(-v, s.n); let nv = sat(dot(s.n, v));
  let F = f0 + (max(vec3f(1.0 - s.rough), f0) - f0) * pow(1.0 - nv, 5.0);
  var amb = (dif * ambc + s.trans * ambc * 0.35) * s.ao;
  let wet = select(1.0, mix(0.12, 1.0, sat(s.metal * 2.5)), depth > 0.0); // 水裡非金屬表面的反光很弱，鱗片的銀光才留著
  if (depth > 0.0) { amb += env_water(r, s.rough, depth) * F * s.ao * wet; } else { amb += env_spec(r, s.rough) * F * s.ao * nap; }
  if (s.coat > 0.0) {
    let cw = s.coat * select(1.0, 0.10, p.y < 0.0); // 水下的黏液層折射率和水差不多，幾乎沒有反光
    let Fc = (0.04 + 0.96 * pow(1.0 - nv, 5.0)) * cw;
    amb = amb * (1.0 - Fc) + env_spec(r, mix(0.08, 0.66, smoothstep(0.15, 0.32, s.rough))) * Fc * wet * s.ao * s.ao; c = c * (1.0 - Fc) + ggx(s.n, v, l, 0.13, vec3f(0.04)) * sunc * cw;
  }
  let tot = c + amb; return Lit(tot + s.emis, sat(dot(amb, vec3f(0.33)) / max(dot(tot, vec3f(0.33)), 1e-4)));
}
fn finish(c: vec3f, p: vec3f) -> vec3f {
  let v = p - G.cam.xyz; let d = length(v);
  if (G.flags.x > 0.5) { let dir = v / max(d, 1e-4); if (G.flags.y > 0.5) { return water_fog(c, d * sat(p.y / min(p.y - G.cam.y, -1e-4)), max(-dir.y * 0.9, 0.05), dir); } // 鏡面通道：只算水面以下那一段
    return water_fog(c, d, fog_depth(dir.y, d), dir); }
  if (p.y < 0.0) { return c; } // 水下物體的霧由水面著色器處理
  if (G.flags.y < 0.5) { return c; } // 水面以上的霧由 fs_fog 對整個畫面算一次，重疊的枝葉不必各算一遍
  return fog_above(c, p);
}
fn enc_n(n: vec3f) -> vec2f { let q = n.xy / (abs(n.x) + abs(n.y) + abs(n.z)); let w = select(q, (1.0 - abs(q.yx)) * select(vec2f(-1.0), vec2f(1.0), q >= vec2f(0.0)), n.z < 0.0); return w * 0.5 + 0.5; }
struct Out { @location(0) c: vec4f, @location(1) vel: vec2f, @location(2) n: vec4f };
fn motion(cur: vec4f, prev: vec4f) -> vec2f { let a = cur.xy / cur.w - G.jitter.xy; let b = prev.xy / prev.w - G.jitter.zw; return (a - b) * vec2f(0.5, -0.5); }
fn clip_mirror(p: vec3f) { if (G.flags.y > 0.5 && ((G.flags.x < 0.5 && p.y < -0.01) || (G.flags.x > 0.5 && p.y > 0.01))) { discard; } }
