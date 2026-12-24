// 鏡頭後製：接觸陰影（半解析度）、景深、動態模糊、泛光。都是全螢幕三角形，各段只讀綁定組 1 的四張圖。
// 借用的 Globals 欄位：wind.w＝景深係數（像素×公尺）、sun_col.w＝快門倍率、wind.y＝畫質 0～2
@group(1) @binding(0) var t0: texture_2d<f32>;
@group(1) @binding(1) var td: texture_depth_2d;
@group(1) @binding(2) var t2: texture_2d<f32>;
@group(1) @binding(3) var t3: texture_2d<f32>;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y)); }
fn ign(p: vec2f) -> f32 { return fract(52.9829189 * fract(dot(p + 5.588238 * (G.flags.w % 32.0), vec2f(0.06711056, 0.00583715)))); }
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn dmax() -> vec2i { return vec2i(textureDimensions(td)) - 1; }

// ---- 接觸陰影 ----
fn dec_n(e: vec2f) -> vec3f { let q = e * 2.0 - 1.0; let z = 1.0 - abs(q.x) - abs(q.y); let w = select(q, (1.0 - abs(q.yx)) * select(vec2f(-1.0), vec2f(1.0), q >= vec2f(0.0)), z < 0.0); return normalize(vec3f(w, z)); }
fn tany() -> f32 { return 1.0 / length(vec3f(G.vp[0].y, G.vp[1].y, G.vp[2].y)); }
fn vpos(uv: vec2f, z: f32, ty: f32) -> vec3f { return vec3f((uv.x * 2.0 - 1.0) * ty * G.screen.x * G.screen.w, (1.0 - uv.y * 2.0) * ty, -1.0) * (G.lens.w / max(z, 1e-7)); }
@fragment fn fs_ao(i: V) -> @location(0) vec4f {
  let mx = dmax(); let px = clamp(vec2i(i.uv * G.screen.xy), vec2i(0), mx); let z = textureLoad(td, px, 0); let ty = tany(); let far = G.lens.w / max(z, 1e-7);
  if (z <= 0.0 || far > 90.0) { return vec4f(1.0, 1e4, 0.0, 0.0); }
  let p = vpos((vec2f(px) + 0.5) * G.screen.zw, z, ty); let nw = dec_n(textureLoad(t2, px, 0).xy); let n = normalize((G.view * vec4f(nw, 0.0)).xyz);
  let R = clamp(0.10 * far + 0.015, 0.03, 1.1); let rp = R / (far * ty) * 0.5 * G.screen.y; let a0 = ign(i.pos.xy) * PI; let j = fract(ign(i.pos.yx + 17.0) + 0.5);
  let ns = select(2, 3, G.wind.y > 1.5); var occ = 0.0;
  for (var s = 0; s < ns; s++) { let a = a0 + f32(s) * PI / f32(ns); let d = vec2f(cos(a), sin(a));
    for (var k = 0; k < 8; k++) { let side = select(-1.0, 1.0, k >= 4); let t = (f32(k % 4) + j) / 4.0; let q = px + vec2i(d * side * max(t * t * rp, 1.5 + f32(k % 4))); if (any(q < vec2i(0)) || any(q > mx)) { continue; }
      let e = vpos((vec2f(q) + 0.5) * G.screen.zw, textureLoad(td, q, 0), ty) - p; let l2 = dot(e, e); let l = sqrt(l2) + 1e-5; occ += sat(dot(n, e) / l - 0.10) * sat(1.0 - l2 / (R * R)); } }
  let ao = pow(sat(1.0 - occ / f32(ns * 8) * 2.3), 1.25);
  return vec4f(mix(ao, 1.0, smoothstep(45.0, 90.0, far)), far, 0.0, 0.0);
}
@fragment fn fs_ao_mix(i: V) -> @location(0) vec4f {
  let px = vec2i(i.pos.xy); let c = textureLoad(t0, px, 0); let z = textureLoad(td, px, 0); if (z <= 0.0) { return c; } let far = G.lens.w / z;
  let hs = vec2f(textureDimensions(t2)); let h = i.uv * hs - 0.5; let b = floor(h); let f = h - b; var s = 0.0; var w = 0.0;
  for (var k = 0; k < 4; k++) { let o = vec2f(f32(k & 1), f32(k >> 1u)); let q = clamp(vec2i(b + o), vec2i(0), vec2i(hs) - 1); let a = textureLoad(t2, q, 0).xy; let bw = mix(1.0 - f.x, f.x, o.x) * mix(1.0 - f.y, f.y, o.y); let ww = (bw + 0.02) * exp(-abs(a.y - far) / (far * 0.03 + 0.01)) + 1e-5; s += a.x * ww; w += ww; }
  var ao = s / w; if (G.flags.x > 0.5) { ao = mix(1.0, ao, exp(-far * 0.35)); }
  return vec4f(c.rgb * (1.0 - (1.0 - ao) * mix(0.18, 1.0, sat(c.a))), c.a);
}

// ---- 景深 ----
// 模糊圈半徑（像素）：正值比對焦面近、負值比對焦面遠。反向深度剛好是 近裁面／距離，式子是線性的
fn coc(z: f32) -> f32 { let m = 0.020 * G.screen.y; return clamp(G.wind.w * (z / G.lens.w - 1.0 / max(G.lens.x, 0.05)), -m, m); }
@fragment fn fs_pre(i: V) -> @location(0) vec4f {
  let mx = dmax(); let p = vec2i(i.pos.xy) * 2; var c: array<vec4f, 4>; var best = 0.0;
  for (var k = 0; k < 4; k++) { let q = min(p + vec2i(k & 1, k >> 1u), mx); let r = coc(textureLoad(td, q, 0)); c[k] = vec4f(min(textureLoad(t0, q, 0).rgb, vec3f(40.0)), r); if (abs(r) > abs(best)) { best = r; } }
  var s = vec3f(0.0); var w = 0.0; for (var k = 0; k < 4; k++) { let ww = (sat(1.0 - abs(c[k].a - best) * 0.5) + 0.001) / (1.0 + luma(c[k].rgb) * 0.25); s += c[k].rgb * ww; w += ww; }
  return vec4f(s / w, best);
}
@fragment fn fs_gather(i: V) -> @location(0) vec4f {
  let hs = vec2f(textureDimensions(t0)); let e = 1.0 / hs; let c = textureLoad(t0, vec2i(i.pos.xy), 0); let m = 0.010 * G.screen.y; var near = max(c.a * 0.5, 0.0);
  for (var k = 0; k < 8; k++) { let a = f32(k) * 0.785398 + 0.3; let r = m * select(0.45, 0.9, (k & 1) == 0); let s = textureSampleLevel(t0, smp_clamp, i.uv + vec2f(cos(a), sin(a)) * r * e, 0.0).a * 0.5; if (s > r * 0.8) { near = max(near, s); } }
  let R = max(abs(c.a) * 0.5, near); if (R < 0.4) { return vec4f(c.rgb, 0.0); }
  let n = select(22, 44, G.wind.y > 1.5); let r0 = ign(i.pos.xy) * 6.2831853; var s = sq(c.rgb); var w = 1.0; var fg = 0.0;
  for (var k = 0; k < n; k++) { let r = sqrt((f32(k) + 0.5) / f32(n)) * R; let a = f32(k) * 2.3999632 + r0; let q = textureSampleLevel(t0, smp_clamp, i.uv + vec2f(cos(a), sin(a)) * r * e, 0.0);
    var sr = abs(q.a) * 0.5; if (q.a < c.a) { sr = min(sr, abs(c.a) * 0.5 + max(c.a, 0.0)); } let ww = smoothstep(r - 0.75, r + 0.75, sr); s += sq(q.rgb) * ww; w += ww; if (q.a > 1.0 && q.a > c.a + 1.0) { fg += ww; } }
  return vec4f(unsq(s / w), sat(fg / f32(n) * 2.2));
}
fn sq(c: vec3f) -> vec3f { return c / (1.0 + max(c.r, max(c.g, c.b))); }
fn unsq(c: vec3f) -> vec3f { return c / max(1.0 - max(c.r, max(c.g, c.b)), 0.002); }
// 合成在壓縮過的亮度上做：線性值上強光只要漏進一點就全白，近處竿緣會變成一排雜點
@fragment fn fs_dof(i: V) -> @location(0) vec4f {
  let px = vec2i(i.pos.xy); let c = textureLoad(t0, px, 0); let r = abs(coc(textureLoad(td, px, 0))); let e = 0.5 / vec2f(textureDimensions(t2));
  var b = vec4f(0.0); for (var k = 0; k < 4; k++) { let q = textureSampleLevel(t2, smp_clamp, i.uv + (vec2f(f32(k & 1), f32(k >> 1u)) - 0.5) * e * 1.6, 0.0); b += vec4f(sq(q.rgb), q.a) * 0.25; }
  let k = max(smoothstep(0.55, 1.9, r), b.a); if (k <= 0.0) { return vec4f(c.rgb, 0.0); } return vec4f(unsq(mix(sq(c.rgb), b.rgb, k)), b.a); // alpha 交給 TAA：這格有多少是前景的模糊光暈
}

// ---- 動態模糊 ----
fn vel_px(v: vec2f) -> vec2f { return select(v * G.screen.xy * G.sun_col.w, vec2f(0.0), v.x > 4.0); }
@fragment fn fs_tile(i: V) -> @location(0) vec4f {
  let mx = vec2i(textureDimensions(t0)) - 1; let p = vec2i(i.pos.xy) * 16; var b = vec2f(0.0); var bl = 0.0;
  for (var y = 0; y < 16; y += 3) { for (var x = 0; x < 16; x += 3) { let v = vel_px(textureLoad(t0, min(p + vec2i(x, y), mx), 0).xy); let l = dot(v, v); if (l > bl) { bl = l; b = v; } } }
  let m = 0.030 * G.screen.y; let l = sqrt(bl); return vec4f(b * min(1.0, m / max(l, 1e-3)), 0.0, 0.0);
}
@fragment fn fs_blur(i: V) -> @location(0) vec4f {
  let px = vec2i(i.pos.xy); let c = textureLoad(t0, px, 0); let ts = vec2i(textureDimensions(t3)) - 1; let tp = vec2i(i.pos.xy + (ign(i.pos.xy) - 0.5) * 12.0) / 16; var vm = vec2f(0.0); var bl = 0.0;
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let v = textureLoad(t3, clamp(tp + vec2i(x, y), vec2i(0), ts), 0).xy; let l = dot(v, v); if (l > bl) { bl = l; vm = v; } } }
  let L = sqrt(bl); if (L < 1.0) { return c; }
  let mx = dmax(); let zc = textureLoad(td, px, 0); let lc = min(length(vel_px(textureLoad(t2, px, 0).xy)), L); let n = clamp(i32(L * 0.6) + 3, 5, 15); let j = ign(i.pos.xy + 31.0);
  var w = 1.0 / max(lc, 1.0); var s = c.rgb * w;
  for (var k = 0; k < n; k++) { let t = (f32(k) + j) / f32(n) - 0.5; let q = px + vec2i(round(vm * t)); if (any(q < vec2i(0)) || any(q > mx)) { continue; } let d = abs(t) * L; let zs = textureLoad(td, q, 0); let ls = min(length(vel_px(textureLoad(t2, q, 0).xy)), L);
    let fg = sat(0.5 + (zs - zc) / (max(zs, zc) * 0.06 + 1e-7)); let a = fg * sat(1.0 - d / max(ls * 0.55, 0.5)) + (1.0 - fg) * sat(1.0 - d / max(lc * 0.55, 0.5)) + 2.0 * sat(1.2 - d / max(ls * 0.5, 0.5)) * sat(1.2 - d / max(lc * 0.5, 0.5));
    let ww = a / f32(n) * 1.6; s += textureLoad(t0, q, 0).rgb * ww; w += ww; }
  return vec4f(s / w, c.a);
}

// ---- 泛光 ----
@fragment fn fs_down(i: V) -> @location(0) vec4f {
  let e = 1.0 / vec2f(textureDimensions(t0)); var s = vec3f(0.0); var w = 0.0;
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let k = f32((2 - abs(x)) * (2 - abs(y))); let c = min(textureSampleLevel(t0, smp_clamp, i.uv + vec2f(f32(x), f32(y)) * e * 1.35, 0.0).rgb, vec3f(120.0)); let ww = k / (1.0 + luma(c) * 0.012); s += c * ww; w += ww; } }
  return vec4f(s / w, 1.0);
}
@fragment fn fs_up(i: V) -> @location(0) vec4f {
  let e = 1.0 / vec2f(textureDimensions(t0)); var s = vec3f(0.0);
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { s += textureSampleLevel(t0, smp_clamp, i.uv + vec2f(f32(x), f32(y)) * e, 0.0).rgb * f32((2 - abs(x)) * (2 - abs(y))) / 16.0; } }
  return vec4f(s, 1.0);
}
