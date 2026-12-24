// 時間性反鋸齒：每格抖動不到一個像素，沿動態向量取上一格，裁進鄰域的變異範圍再混合
@group(1) @binding(0) var cur: texture_2d<f32>;
@group(1) @binding(1) var dep: texture_depth_2d;
@group(1) @binding(2) var vel: texture_2d<f32>;
@group(1) @binding(3) var hist: texture_2d<f32>;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y)); }
fn enc(c: vec3f) -> vec3f { let x = clamp(c, vec3f(0.0), vec3f(500.0)); let t = x / (1.0 + max(x.r, max(x.g, x.b))); return vec3f(dot(t, vec3f(0.25, 0.5, 0.25)), dot(t, vec3f(0.5, 0.0, -0.5)), dot(t, vec3f(-0.25, 0.5, -0.25))); }
fn dec(y: vec3f) -> vec3f { let t = max(vec3f(y.x + y.y - y.z, y.x + y.z, y.x - y.y - y.z), vec3f(0.0)); return t / max(1.0 - max(t.r, max(t.g, t.b)), 0.002); }
// Catmull-Rom 取歷史，才不會越抹越糊。逐點壓縮後再加權：在線性值上內插，強光水面旁的竿緣會整格變白，抗鋸齒等於沒做
fn cr(f: f32) -> vec4f { let f2 = f * f; let f3 = f2 * f; let a = f2 - 0.5 * (f3 + f); let b = 1.5 * f3 - 2.5 * f2 + 1.0; let d = 0.5 * (f3 - f2); return vec4f(a, b, 1.0 - a - b - d, d); }
fn past(uv: vec2f) -> vec3f {
  let p = uv * G.screen.xy - 0.5; let c = vec2i(floor(p)); let f = p - floor(p); let mx = vec2i(G.screen.xy) - 1; let wx = cr(f.x); let wy = cr(f.y);
  if (f.x + f.y < 0.002) { return enc(textureLoad(hist, clamp(c, vec2i(0), mx), 0).rgb); }
  var s = vec4f(0.0);
  for (var y = 0; y < 4; y++) { for (var x = 0; x < 4; x++) { if ((x == 0 || x == 3) && (y == 0 || y == 3)) { continue; } let w = wx[x] * wy[y]; s += vec4f(enc(textureLoad(hist, clamp(c + vec2i(x - 1, y - 1), vec2i(0), mx), 0).rgb), 1.0) * w; } }
  return s.xyz / s.w;
}
// 測光：中央偏重的對數平均亮度，存在左上角那個像素的 alpha，隨時間慢慢適應
fn meter() -> f32 {
  var s = 0.0; var w = 0.0;
  for (var y = 0; y < 12; y++) { for (var x = 0; x < 20; x++) { let u = (vec2f(f32(x), f32(y)) + 0.5) / vec2f(20.0, 12.0); let d = (u - 0.5) * vec2f(1.5, 1.6); let k = exp(-dot(d, d) * 3.0); let c = textureLoad(cur, vec2i(u * G.screen.xy), 0).rgb; s += k * log2(clamp(dot(c, vec3f(0.2126, 0.7152, 0.0722)), 0.004, 4.0)); w += k; } }
  return s / w;
}
@fragment fn fs(i: V) -> @location(0) vec4f {
  let c = resolve(i); if (i.pos.x > 1.0 || i.pos.y > 1.0) { return c; }
  let m = meter(); if (G.flags.z >= 1.0 || G.flags.z < 0.0) { return vec4f(c.rgb, m); } return vec4f(c.rgb, mix(textureLoad(hist, vec2i(0), 0).a, m, 0.035));
}
// 存進歷史 alpha 的「最近深度」：鄰域裡最近的東西；被前景模糊光暈蓋到的也當成近物（反向深度，越近越大）
fn nearest(p: vec2i, bd: f32) -> f32 { return max(bd, select(0.0, G.lens.w / 1.5, G.wind.w > 0.25 && textureLoad(cur, p, 0).a > 0.06)); }
fn resolve(i: V) -> vec4f {
  let px = vec2i(i.pos.xy); let mx = vec2i(G.screen.xy) - 1; let off = G.jitter.xy * G.screen.xy * vec2f(0.5, -0.5);
  var m1 = vec3f(0.0); var m2 = vec3f(0.0); var s = vec3f(0.0); var ws = 0.0; var bd = -1.0; var bp = px;
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
    let o = vec2i(x, y); let q = clamp(px + o, vec2i(0), mx); let c = enc(textureLoad(cur, q, 0).rgb); let r = vec2f(o) - off; let w = exp(-2.29 * dot(r, r));
    m1 += c; m2 += c * c; s += c * w; ws += w; let d = textureLoad(dep, q, 0); if (d > bd) { bd = d; bp = q; }
  } }
  let now = s / ws; if (G.flags.z >= 1.0) { return vec4f(dec(now), nearest(px, bd)); }
  if (G.flags.z < 0.0) { return vec4f(dec(mix(enc(textureLoad(hist, px, 0).rgb), now, -G.flags.z)), 1.0); } // 靜止畫面：純平均
  if (textureLoad(vel, bp, 0).x > 4.0) { return vec4f(dec(mix(enc(textureLoad(hist, px, 0).rgb), now, 0.85)), nearest(px, bd)); } // 水花：不靠歷史
  let mv = textureLoad(vel, bp, 0).xy; let uv = i.uv - mv; if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return vec4f(dec(now), nearest(px, bd)); }
  let mu = m1 / 9.0; let sd = sqrt(max(m2 / 9.0 - mu * mu, vec3f(0.0))) * 1.15 + 0.0008;
  let h = past(uv); let e = (h - mu) / sd; let k = max(abs(e.x), max(abs(e.y), abs(e.z))); let hc = select(h, mu + (h - mu) / k, k > 1.0);
  let sp = length(mv * G.screen.xy); // 歷史離鄰域越遠，越可能是剛被竿子讓出來的背景，就越不信它，否則每格留一條細線
  let a = max(mix(G.flags.z, 0.22, smoothstep(2.0, 40.0, sp)), 0.45 * smoothstep(1.6, 5.0, k));
  // 輪廓旁的背景借用前景的動態向量，兩者差幾個像素時抓到的是別處的樹，也不能信
  // 上一格是八公尺內的近物、這一格卻遠得多：剛讓出來的背景，歷史裡是竿子的顏色，整個不要
  let ca = nearest(px, bd); let ha = textureLoad(hist, clamp(vec2i(uv * G.screen.xy), vec2i(0), mx), 0).a; let gone = ha > G.lens.w / 8.0 && ha > ca * 2.0;
  let own = textureLoad(vel, px, 0).xy; let dv = select(length((own - mv) * G.screen.xy), 0.0, own.x > 4.0);
  return vec4f(dec(mix(hc, now, max(a, max(0.75 * smoothstep(1.0, 5.0, dv), select(0.0, 0.9, gone))))), ca);
}
