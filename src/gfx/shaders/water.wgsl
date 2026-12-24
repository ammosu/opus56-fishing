@group(1) @binding(0) var scene_c: texture_2d<f32>;
@group(1) @binding(1) var scene_d: texture_depth_2d;
@group(1) @binding(2) var refl: texture_2d<f32>;
struct V { @builtin(position) pos: vec4f, @location(0) w: vec3f, @location(1) cur: vec4f, @location(2) prev: vec4f };
@vertex fn vs(@location(0) q: vec2f) -> V {
  // 以相機為中心的放射狀格網，近密遠疏
  let p = G.cam.xz + q; let d = length(q);
  var h = 0.0; if (d < 60.0) { h = (wave_h(p) + ripple_s(p).x) * smoothstep(60.0, 25.0, d); }
  let w = vec3f(p.x, h, p.y); let c = G.vp * vec4f(w, 1.0);
  return V(c, w, c, G.pvp * vec4f(w, 1.0));
}
fn lin(d: f32) -> f32 { return G.lens.w / max(d, 1e-7); }
fn wpos(uv: vec2f, d: f32) -> vec3f { let h = G.ivp * vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0); return h.xyz / h.w; }
struct Sf { g: vec2f, va: vec2f }; // 坡度、被濾掉的坡度變異數（沿視線方向與橫向相同處理）
// 順風拉長的平靜帶：遠處的水面因此一條映樹影、一條映天光。只改光影，波高仍照物理
fn lanes(p: vec2f, dist: f32) -> f32 {
  let k = smoothstep(9.0, 32.0, dist); if (k <= 0.0) { return 1.0; } let t = G.cam.w; let w = vec2f(0.864, 0.503); let q = vec2f(dot(p, w) - t * 0.35, dot(p, vec2f(-w.y, w.x)));
  let n = noise2(q * vec2f(0.022, 0.120) + 4.7) * 0.46 + noise2(q * vec2f(0.060, 0.330) + 1.9) * 0.33 + noise2(q * vec2f(0.170, 0.900) + 8.3) * 0.21;
  return mix(1.0, mix(0.18, 0.74, smoothstep(0.36, 0.62, n)), k);
}
fn surf(p: vec2f, dist: f32, v: vec3f) -> Sf {
  var g = vec2f(0.0); var lost = vec2f(0.0); let ln = lanes(p, dist); let gu = gust(p) * ln; let px = dist * 0.00062 * (1080.0 * G.screen.w); let e = normalize(v.xz + vec2f(1e-5, 0.0)); let fa = px / max(abs(v.y), 0.02);
  for (var i = 0; i < 24; i++) {
    let w = G.waves[i]; let ka = dot(w.xy, e) * fa; let kb = (w.x * e.y - w.y * e.x) * px; let f = exp(-0.5 * (ka * ka + kb * kb)); let s = w.xy * w.w;
    g += s * cos(w.x * p.x + w.y * p.y + w.z) * f; lost += 0.5 * s * s * (1.0 - f * f);
  }
  let c = 0.799; let s = 0.602; let a = textureSample(wave0, smp, p / 6.3); let b = textureSample(wave1, smp, vec2f(c * p.x + s * p.y, c * p.y - s * p.x) / 1.7); let ru = ruffle(p) * ln;
  // 水花攪亂的水面：短促雜亂的小波，跟著泡沫一起慢慢平息
  let rp0 = ripple_s(p); let tb = sqrt(sat(rp0.y)) * 1.5; let ch = textureSample(wave1, smp, vec2f(p.y, -p.x) / 0.62) + vec4f(textureSample(wave1, smp, p / 0.31).xy * 0.7, 0.0, 0.0);
  let g0 = g * gu + a.xy * ru; let cr = clamp(1.0 + 7.0 * dot(g0, vec2f(0.864, 0.503)), 0.30, 1.9); g = g0 + vec2f(c * b.x - s * b.y, s * b.x + c * b.y) * ru * cr + rp0.zw + ch.xy * tb;
  let vb = dot(max(b.zw - b.xy * b.xy, vec2f(0.0)), vec2f(0.5)); lost = lost * gu * gu + (max(a.zw - a.xy * a.xy, vec2f(0.0)) + vb) * ru * ru + 0.000006 + 0.00005 * ru * ru + max(ch.zw - ch.xy * ch.xy, vec2f(0.0)) * tb * tb * 0.5;
  return Sf(g, lost);
}
@fragment fn fs(i: V, @builtin(front_facing) ff: bool) -> Out {
  let uv = i.pos.xy * G.screen.zw; let toc = G.cam.xyz - i.w; let dist = length(toc); let v = toc / dist;
  let under = G.flags.x > 0.5;
  let sf = surf(i.w.xz, dist, v); let n = normalize(vec3f(-sf.g.x, 1.0, -sf.g.y)); let rp = ripple_s(i.w.xz);
  let l = G.sun.xyz;
  if (!under) {
    // 折射：以法線偏移取場景色，量水中路徑
    let d0 = textureLoad(scene_d, vec2i(i.pos.xy), 0); let floor0 = wpos(uv, d0); let thick0 = distance(floor0, i.w);
    let off = n.xz * vec2f(1.0, 1.0) * 0.09 * sat(thick0 * 1.5) / max(dist * 0.35, 0.5);
    let vd = (G.view * vec4f(n.x, 0.0, n.z, 0.0)).xy; var ruv = uv + vec2f(vd.x, -vd.y) * 0.10 * sat(thick0 * 2.0) / max(dist * 0.5, 0.6);
    var d1 = textureLoad(scene_d, vec2i(clamp(ruv, vec2f(0.001), vec2f(0.999)) * G.screen.xy), 0);
    var fl = wpos(ruv, d1); if (fl.y > 0.02 || d1 > i.pos.z) { ruv = uv; d1 = d0; fl = floor0; }
    let thick = distance(fl, i.w); let j2 = 6.2831853 * bayer(i.pos.xy + 5.588238 * G.flags.w); // 混濁水的模糊：半徑隨水中路徑變大。取樣點自己的模糊半徑要夠大才採用，近水面的餌不會被抹開，較深物體的邊緣會自然化開
    let bu = sqrt(bayer(i.pos.yx + 7.0 + 3.7123 * G.flags.w)); let bk = 0.030 / max(dist, 0.3); let bm = clamp(4.0 * bk * thick * thick, 0.0, 0.05); var blur = vec2f(cos(j2) * G.screen.y * G.screen.z, sin(j2)) * bm * bu;
    var through = thick; let db = textureLoad(scene_d, vec2i(clamp(ruv + blur, vec2f(0.001), vec2f(0.999)) * G.screen.xy), 0); let fb = wpos(ruv + blur, db); let tb = distance(fb, i.w); if (db > i.pos.z || fb.y > -0.005 || min(bk * tb * tb, 0.05) < bm * bu) { blur = vec2f(0.0); } else { through = tb; }
    var c = textureSampleLevel(scene_c, smp_clamp, ruv + blur, 0.0).rgb;
    let rd = refract(-v, n, 0.75); let _o = off;
    let ext = vec3f(1.05, 0.72, 0.78); let t = exp(-ext * through); // 吸收量也用取樣點自己的水中路徑，不然模糊了顏色、邊界還是銳利
        let sh = shadow_at(i.w, vec3f(0.0, 1.0, 0.0));
    let ins = W_SCA * (G.sun_col.rgb * G.sun.w * 0.055 * mix(0.75, 1.0, sh) * sat(l.y * 4.0 + 0.2) + ambient(vec3f(0.0, 1.0, 0.0)) * 0.9) / ext * vec3f(0.30, 0.17, 0.20);
    c = c * t + ins * (1.0 - t) * (1.0 - rp.y * 0.0);
    // 反射：把沒解析到的坡度當成機率分布抽幾個微面，各自沿反射方向取鏡面通道；掠射時自然上下拉長
    let q0 = G.refl_vp * vec4f(i.w.x, 0.0, i.w.z, 1.0); let dj = (vec2f(bayer(i.pos.yx + 13.0 + 5.588238 * G.flags.w), bayer(i.pos.xy + 29.0 + 3.7123 * G.flags.w)) - 0.5) * vec2f(0.030, 0.050); // 反射距離在物體輪廓會跳一大階，取樣點抖一抖才不會切出直邊
    let D = clamp(textureSampleLevel(refl, smp_clamp, clamp(q0.xy / q0.w * vec2f(0.5, -0.5) + 0.5 + dj, vec2f(0.002), vec2f(0.998)), 0.0).a, 0.15, 400.0);
    let sd = sqrt(sf.va); let j0 = bayer(i.pos.xy + 5.588238 * G.flags.w); let j1 = bayer(i.pos.yx + 47.0 + 3.7123 * G.flags.w); var rc = vec3f(0.0); var F = 0.0; var ra = vec3f(0.0); var miss = 0.0;
    for (var k = 0; k < 4; k++) {
      let u = (f32(k) + j0) * 0.25; let an = 6.2831853 * fract(j1 + f32(k) * 0.61803); let xi = sqrt(-2.0 * log(max(1.0 - u, 0.02))) * vec2f(cos(an), sin(an)); let g = sf.g + xi * sd;
      var m = normalize(vec3f(-g.x, 1.0, -g.y)); let s0 = dot(m, v) / max(v.y, 0.004);
      // 背向鏡頭的波面其實被浪頂擋住：把法線轉回看得見的範圍，不然會當成掠射面，冒出一排排白線
      m = normalize(m + v * ((0.5 * (s0 + 0.60 + sqrt((s0 - 0.60) * (s0 - 0.60) + 0.05)) - s0) * max(v.y, 0.004))); let cv = dot(m, v); let f = 0.02 + 0.98 * pow(1.0 - sat(abs(cv)), 5.0);
      var r = reflect(-v, m); r.y = abs(r.y) + 0.001; r = normalize(r); let q = G.refl_vp * vec4f(vec3f(i.w.x, 0.0, i.w.z) + r * D, 1.0); let puv = q.xy / max(q.w, 1e-3) * vec2f(0.5, -0.5) + 0.5;
      let e = smoothstep(0.0, 0.03, min(min(puv.x, puv.y), min(1.0 - puv.x, 1.0 - puv.y))) * step(0.0, q.w); rc += textureSampleLevel(refl, smp_clamp, clamp(puv, vec2f(0.002), vec2f(0.998)), 0.0).rgb * f * e; ra += r * f * (1.0 - e); miss += f * (1.0 - e); F += f;
    }
    if (miss > 0.001) { rc += sky_env(normalize(ra), 1.0) * miss; }
    rc *= 0.25; F *= 0.25;
    // 太陽：剛好把陽光反射到眼睛的坡度，在這個像素裡出現的機率
    let h = normalize(l + v); let need = -h.xz / max(h.y, 0.02) - sf.g; let s2 = sf.va + 0.00002; let pr = exp(-0.5 * dot(need * need, 1.0 / s2)) / (6.2831853 * sqrt(s2.x * s2.y));
    let Fs = 0.02 + 0.98 * pow(1.0 - sat(dot(h, v)), 5.0); let hy2 = h.y * h.y; let spec = Fs * pr / (4.0 * max(v.y, 0.04) * hy2 * hy2) * G.sun_col.rgb * G.sun.w * sh * 0.30; let rough = 0.1;
    // 鏡面通道已經含「眼睛到水面再到景物」整段路的霧，所以霧只加在折射與陽光上，不然遠處水面會被洗白
    let fg = fog_of(i.w); c = mix(c, fg.rgb, fg.a) * (1.0 - F) + rc + min(spec, vec3f(40.0)) * (1.0 - fg.a);
    // 水邊與石頭、草莖四周的細泡和浮屑：只在水深不到兩公分的地方，斷斷續續
    let vd0 = i.w.y - floor0.y;
    let ed = smoothstep(0.024, 0.003, vd0) * smoothstep(9.0, 4.0, dist) * step(0.0, vd0); if (ed > 0.0) { let eq = i.w.xz; let em = smoothstep(0.50, 0.68, noise2(eq * 5.0 + 3.0) * 0.55 + noise2(eq * 34.0) * 0.45); let ec = noise2(eq * 150.0); let bub = 0.25 + 0.75 * (1.0 - smoothstep(0.0, 0.15, abs(noise2(eq * 118.0) - 0.5))) * smoothstep(0.25, 0.60, noise2(eq * 250.0 + 9.0)); c = mix(c, mix(vec3f(0.050, 0.038, 0.024), (ambient(vec3f(0.0, 1.0, 0.0)) * 0.8 + G.sun_col.rgb * G.sun.w * sh * 0.05) * vec3f(0.50, 0.47, 0.41), smoothstep(0.35, 0.6, ec)), ed * em * bub * 0.55); }
    // 泡沫：剛打起來時是一團密的細泡，散掉時從邊緣裂成絲網與小團，最後只剩幾串泡；不是一整塊一起淡出
    let foam = sat(rp.y); if (foam > 0.02) {
      let f0 = i.w.xz + sf.g * 0.03; let fq = f0 + (vec2f(noise2(f0 * 7.0 + 1.7), noise2(f0 * 7.0 + 9.1)) - 0.5) * 0.10 + (vec2f(noise2(f0 * 23.0 + 4.0), noise2(f0 * 23.0 + 15.0)) - 0.5) * 0.034; // 被水流攪過的座標
      let web = 1.0 - smoothstep(0.0, 0.17, abs(noise2(fq * 30.0) - 0.5)); let web2 = 1.0 - smoothstep(0.0, 0.20, abs(noise2(fq * 74.0 + 5.0) - 0.5));
      let cl = noise2(fq * 11.0 + 3.0) * 0.50 + noise2(fq * 27.0) * 0.18 + web * 0.20 + web2 * 0.12; let th = 0.80 - 0.58 * sqrt(foam);
      let cov = smoothstep(th, th + 0.34, cl) * smoothstep(0.02, 0.12, foam);
      let px = dist * 1.3 / (G.screen.y * max(v.y, 0.25)); let bub = mix(0.55, (1.0 - smoothstep(0.0, 0.16, abs(noise2(f0 * 150.0) - 0.5))) * 0.65 + 0.55 * smoothstep(0.55, 0.85, noise2(f0 * 260.0 + 9.0)), smoothstep(0.006, 0.002, px)); // 近看是一圈圈的泡壁，遠看平均掉
      c = mix(c, vec3f(0.75, 0.72, 0.68) * (0.4 + 0.6 * sh), cov * (0.16 + 0.84 * bub) * (0.17 + 0.22 * foam)); }
    return Out(vec4f(c, 0.0), motion(i.cur, i.prev), vec4f(enc_n(n), rough, 1.0));
  }
  // 從水下看：司乃耳窗與全反射
  let nd = -n; let cosi = sat(dot(v, nd)); let k = 1.0 - 1.333 * 1.333 * (1.0 - cosi * cosi);
  // 全反射：離水面越近的東西，倒影越不歪。鏡面通道的 alpha 是「鏡中相機到物體」的距離，減掉到水面這一段才是反射後走的路
  let q0 = G.refl_vp * vec4f(i.w.x, 0.0, i.w.z, 1.0); let u0 = q0.xy / q0.w * vec2f(0.5, -0.5) + 0.5; let j0 = bayer(i.pos.xy + 5.588238 * G.flags.w); let j1 = bayer(i.pos.yx + 47.0 + 3.7123 * G.flags.w); let sd = sqrt(sf.va) * 0.45;
  let da = textureSampleLevel(refl, smp_clamp, clamp(u0 + (vec2f(j0, j1) - 0.5) * 0.003, vec2f(0.002), vec2f(0.998)), 0.0).a; var D = select(clamp(da - dist, 0.02, 6.0), 6.0, da < 0.01);
  var rc = vec3f(0.0);
  for (var k = 0; k < 4; k++) {
    let u = (f32(k) + j0) * 0.25; let an = 6.2831853 * fract(j1 + f32(k) * 0.61803); let g = sf.g + sqrt(-2.0 * log(max(1.0 - u, 0.02))) * vec2f(cos(an), sin(an)) * sd;
    var r = reflect(-v, normalize(vec3f(g.x, -1.0, g.y))); r.y = min(r.y, -0.01); r = normalize(r);
    var puv = u0; for (var it = 0; it < 2; it++) { let q = G.refl_vp * vec4f(vec3f(i.w.x, 0.0, i.w.z) + r * D, 1.0); puv = clamp(q.xy / max(q.w, 1e-3) * vec2f(0.5, -0.5) + 0.5, vec2f(0.002), vec2f(0.998)); let a1 = textureSampleLevel(refl, smp_clamp, puv, 0.0).a; if (it == 0 && a1 > 0.01) { D = min(D, clamp(a1 - dist, 0.02, 6.0)); } }
    rc += textureSampleLevel(refl, smp_clamp, puv, 0.0).rgb * 0.25;
  }
  var c = rc;
  if (k > 0.0) {
    let T = refract(-v, nd, 1.333); let ct = sqrt(k); let rs = (1.333 * cosi - ct) / (1.333 * cosi + ct); let rp2 = (cosi - 1.333 * ct) / (cosi + 1.333 * ct); let F = sat(0.5 * (rs * rs + rp2 * rp2));
    // 窗緣把整圈湖岸壓成一條：樹影高低不齊，水把天空染成灰綠
    let az = atan2(T.x, -T.z); let tl = 0.045 + 0.10 * fbm2(vec2f(az * 7.0, 2.0), 4) + 0.022 * noise2(vec2f(az * 34.0, 5.0)); let gd = smoothstep(tl + 0.034, tl - 0.034, T.y);
    var sc = sky(T, 1.0); sc = mix(sc, mix(vec3f(0.030, 0.036, 0.022), vec3f(0.20, 0.15, 0.10), 0.35 + 0.4 * sat(dot(T, l))), gd); let sl = dot(sc, vec3f(0.25, 0.60, 0.15)); sc = mix(sc, vec3f(sl), 0.36) * clamp(pow(sl / 0.62, 0.95), 0.40, 1.9); // 襯著四周的暗水，窗裡雲亮天暗
    c = mix(sc * vec3f(0.84, 1.62, 1.30), rc, F);
  }
  let foam = sat(rp.y); let fb = smoothstep(0.25, 0.85, noise2(i.w.xz * 70.0) * 0.6 + noise2(i.w.xz * 23.0) * 0.3 + foam * 0.4); c = mix(c, vec3f(0.32, 0.47, 0.40) * (0.55 + 0.75 * noise2(i.w.xz * 130.0)), foam * fb * 0.80); // 泡沫從底下看是一團團散光的細泡
  return Out(vec4f(water_fog(c, dist, fog_depth(-v.y, dist), -v), 0.0), motion(i.cur, i.prev), vec4f(enc_n(nd), 0.1, 1.0));
}
