struct VIn { @location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f, @location(3) col: vec4f, @location(4) mat: vec4f,
  @location(5) m0: vec4f, @location(6) m1: vec4f, @location(7) m2: vec4f, @location(8) tint: vec4f,
  @location(9) q0: vec4f, @location(10) q1: vec4f, @location(11) q2: vec4f }; // q＝上一格的位置矩陣
struct V { @builtin(position) pos: vec4f, @location(0) w: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f, @location(3) col: vec4f, @location(4) @interpolate(flat) mat: vec4f, @location(5) cur: vec4f, @location(6) prev: vec4f, @location(7) lp: vec3f };
// 陣風：一團團往下風處跑的強弱，走到哪棵樹哪棵樹才動。0～1
fn gale(p: vec2f, t: f32) -> f32 { let q = vec2f(dot(p, vec2f(0.864, 0.503)), dot(p, vec2f(-0.503, 0.864))); return smoothstep(0.28, 0.74, noise2(vec2f(q.x * 0.050 - t * 0.21, q.y * 0.060 + 3.0)) * 0.72 + 0.28 * noise2(vec2f(q.x * 0.21 - t * 0.63, q.y * 0.19 + 8.0))); }
// 樹在風裡：整棵順風彎再彈回來（越高彎越多）、一根根枝各晃各的、葉子繞著葉柄快速抖
fn sway_tree(w0: vec3f, o: vec3f, leaf: bool, a: f32, t: f32) -> vec3f {
  var w = w0; let hy = max(w.y - o.y, 0.0); let g = gale(o.xz, t); let ph = o.x * 0.73 + o.z * 1.31; let b = hy * hy / (1.0 + 0.07 * hy) * 0.0030;
  let lean = 0.15 + 0.95 * g + (0.16 + 0.34 * g) * sin(t * 1.15 + ph); w += vec3f(0.864, 0.0, 0.503) * b * lean + vec3f(-0.503, 0.0, 0.864) * b * 0.30 * (0.3 + g) * sin(t * 0.83 + ph * 1.7);
  if (leaf && a > 0.0) { let q = dot(w0, vec3f(0.62, 0.95, 0.71)) + ph; let k = 0.25 + g; let s = 0.12 + 0.88 * smoothstep(0.0, 2.6, hy);
    w += vec3f(0.30, 0.80, 0.42) * (0.066 * s * k * (sin(t * 2.3 + q) + 0.5 * sin(t * 3.7 + q * 2.1)));
    w += vec3f(0.55, -0.60, 0.40) * (a * 0.080 * k * (sin(t * 6.1 + dot(w0, vec3f(5.3, 3.1, 4.7))) + 0.6 * sin(t * 9.7 + dot(w0, vec3f(-3.9, 6.1, 5.1))))); }
  return w;
}
fn place(i: VIn, m0: vec4f, m1: vec4f, m2: vec4f, t: f32) -> vec3f {
  var w = vec3f(dot(m0, vec4f(i.p, 1.0)), dot(m1, vec4f(i.p, 1.0)), dot(m2, vec4f(i.p, 1.0)));
  // col.a = 隨風擺動權重
  if (i.tint.a > 5.1 && i.tint.a < 5.4) { let o = vec2f(m0.w, m2.w); let s = sin(t * 0.8 + o.x * 1.3 + o.y * 0.9 - w.y * 1.6) + 0.45 * sin(t * 1.9 + o.x * 3.0 - w.y * 3.1); w += vec3f(0.8, -0.12, 0.6) * s * i.col.a * 0.040; } // 水草隨水流慢慢擺
  else if (i.tint.a > 5.42 && i.tint.a < 5.5) { w = sway_tree(w, vec3f(m0.w, m1.w, m2.w), i.uv.x > 9.5, i.col.a, t); }
  else if (i.col.a > 0.0) { let o = vec2f(i.m0.w, i.m2.w); let g = gale(o, t); let s = (sin(t * 1.3 + o.x * 0.9 + o.y * 1.7) + 0.5 * sin(t * 3.1 + w.x * 3.0 + w.z * 2.0)) * (0.55 + 0.9 * g) + 1.5 * (g - 0.35); w += vec3f(G.wind.x, -0.15, G.wind.z) * s * i.col.a * 0.05; }
  return w;
}
@vertex fn vs(i: VIn) -> V {
  let w = place(i, i.m0, i.m1, i.m2, G.cam.w); let pw = place(i, i.q0, i.q1, i.q2, G.cam.w - 0.0166);
  let n = normalize(vec3f(dot(i.m0.xyz, i.n), dot(i.m1.xyz, i.n), dot(i.m2.xyz, i.n)));
  let c = G.vp * vec4f(w, 1.0);
  let tn = select(i.tint.rgb, vec3f(dot(i.tint.rgb, vec3f(0.333))), i.tint.a > 5.42 && i.tint.a < 5.5 && i.uv.x < 9.5); // 樹皮不跟著葉色變
  let tn2 = select(tn, mix(vec3f(dot(tn, vec3f(0.333))), tn, 0.25), i.tint.a > 0.5 && i.tint.a < 1.5); // 石頭只留一點點色差
  return V(c, w, n, i.uv, vec4f(i.col.rgb * tn2, i.tint.a), i.mat, c, G.pvp * vec4f(pw, 1.0), i.p);
}
struct VS { @builtin(position) pos: vec4f, @location(0) uv: vec3f };
@vertex fn vs_shadow(i: VIn, @builtin(instance_index) k: u32) -> VS { return VS(G.vp * vec4f(sun_space(place(i, i.m0, i.m1, i.m2, G.cam.w)), 1.0), vec3f(i.uv, i.tint.a)); }
@fragment fn fs_shadow(i: VS) { let gx = dpdx(i.uv.xy); let gy = dpdy(i.uv.xy); if (i.uv.z > 5.42 && i.uv.z < 5.5 && i.uv.x > 9.5) { if (leaf_at(i.uv.xy, gx, gy).a < 0.5) { discard; } } }
// 岩石細節高度；y＝凹縫的明暗
fn rock_h(p: vec3f) -> vec2f {
  let w = noise3(p * 2.1) * 0.22 + noise3(p * 7.0) * 0.06 + noise3(p * 24.0) * 0.016 + noise3(p * 70.0) * 0.006; let st = (p.y + 0.30 * p.x - 0.18 * p.z + w) * 15.0; let f = fract(st); let id = hash21(vec2f(floor(st), 3.0));
  let brk = smoothstep(0.30, 0.62, noise3(p * vec3f(6.0, 2.0, 6.0) + id * 17.0)); let gap = exp(-f * mix(60.0, 20.0, id)) * (0.15 + 0.85 * brk); let g = vec3f(p.x * 2.2, st * 0.42, p.z * 2.2) + w * 3.0; let c = 1.0 - abs(noise3(g * 1.7 + 7.0) * 2.0 - 1.0); let crack = pow(c, 75.0) * smoothstep(0.50, 0.70, noise3(p * 2.6 + 31.0)); let gr = noise3(vec3f(p.x * 9.0, st * 3.1, p.z * 9.0)) - 0.5; let rg = 1.0 - abs(noise3(vec3f(p.x * 4.2, st * 0.75, p.z * 4.2) + w * 2.0) * 2.0 - 1.0); let q = rg * 0.55 + noise3(p * 8.0) * 0.42 + noise3(p * 19.0) * 0.24 + noise3(p * 47.0) * 0.130 + noise3(p * 110.0) * 0.070 + noise3(p * 260.0) * 0.032 + gr * 0.34;
  let gp = gap * smoothstep(0.42, 0.80, noise3(p * vec3f(2.3, 1.0, 2.3) + 60.0) * 0.65 + noise3(p * 9.0 + 12.0) * 0.35); return vec2f(q * 0.80 + (id - 0.5) * 0.24 - gp * 0.30 - crack * 0.12, sat(1.0 - gp * 0.70) * sat(1.0 - crack * 0.40) * (0.62 + 0.38 * smoothstep(0.25, 0.75, rg)));
}
// 土面的細粒與小土塊
fn dirt_h(p: vec3f) -> f32 { return noise3(p * 34.0) * 0.50 + noise3(p * 95.0) * 0.32 + noise3(p * 240.0) * 0.18; }
// 木紋高度：沿樹幹拉長的纖維、深裂縫。q＝繞圈座標（公尺）與壓扁的長度座標
fn wood_h(q: vec3f) -> f32 {
  let w = noise3(q * vec3f(9.0, 9.0, 30.0)) * 0.35; let f = noise3(q * vec3f(70.0, 70.0, 26.0) + w) * 0.45 + noise3(q * vec3f(190.0, 190.0, 60.0)) * 0.33 + noise3(q * vec3f(430.0, 430.0, 210.0)) * 0.22;
  let c = 1.0 - abs(noise3(q * vec3f(34.0, 34.0, 13.0) + 5.0 + w) * 2.0 - 1.0); let on = smoothstep(0.40, 0.68, noise3(q * vec3f(11.0, 11.0, 17.0) + 40.0)); return f * (1.0 - 0.80 * pow(c, 22.0) * on); }
fn bark_h(p: vec3f) -> f32 { let w = noise3(p * vec3f(4.0, 1.7, 4.0)) * 1.6; let a = abs(noise3(vec3f(p.x * 19.0 + w, p.y * 1.9, p.z * 19.0 - w)) * 2.0 - 1.0); let b = abs(noise3(vec3f(p.x * 41.0 - w, p.y * 5.2 + w, p.z * 41.0)) * 2.0 - 1.0); return smoothstep(0.02, 0.42, a) * (0.62 + 0.38 * smoothstep(0.03, 0.40, b)); }
// 餌身的鱗紋：一列列往後彎的弧，相鄰兩列錯開半片。回傳（離前一道弧的位置 0–1, 這片的亂數）
fn lure_scale(u: f32, v: f32) -> vec2f { let row = floor(v); let f = (v - row) * 2.0 - 1.0; let odd = row - 2.0 * floor(row * 0.5); let s = u + 0.5 * odd + (1.0 - f * f) * 0.42; return vec2f(fract(s), hash21(vec2f(floor(s), row + 40.0))); }
@fragment fn fs(i: V, @builtin(front_facing) ff: bool) -> Out {
  // 鏡面通道裁掉水面下的東西，但岸腳淺處的泥地要留一段：貼近水平的反射線會從岸底下穿過去，漏出後面的霧，水線就多一條白邊
  if (!(G.flags.y > 0.5 && G.flags.x < 0.5 && i.col.a > 1.5 && i.col.a < 2.5 && i.w.y > -0.20 * smoothstep(0.35, 0.08, abs(G.cam.y) / max(distance(G.cam.xz, i.w.xz), 0.1)))) { clip_mirror(i.w); }
  var n = normalize(i.n); let v = normalize(G.cam.xyz - i.w); if (dot(n, v) < 0.0 && i.mat.w > 0.0) { n = -n; }
  // mat: 粗糙度、金屬、清漆、透光
  var alb = i.col.rgb * i.col.rgb; var ao = 1.0;
  let k = i.col.a; // 0 平滑、1 岩石、2 泥地、3 樹皮、4 軟木、5 葉
  var rough = i.mat.x; var coat = i.mat.z; let far = distance(G.cam.xyz, i.w);
  if (G.flags.y < 0.5 && far < 0.80 && k > 2.5 && k < 5.6 && !(k > 3.5 && k < 4.5)) { if (smoothstep(0.45, 0.80, far) < 0.02 + 0.96 * bayer(i.pos.xy + 5.588238 * G.flags.w)) { discard; } } // 貼到鏡頭前的枝條與草葉淡掉，跟拍時才不會擋住餌
  let wx = dpdx(i.w); let wy = dpdy(i.w); let vx = dpdx(i.uv.y); let vy = dpdy(i.uv.y); let cx1 = cross(wy, n); let cx2 = cross(n, wx); let dv3 = cx1 * vx + cx2 * vy; let bita = dv3 * sign(dot(wx, cx1)) / max(length(dv3), 1e-9); let tang = cross(n, bita);
  if (k > 0.5 && k < 1.5) { // 岩石：層理、裂縫、地衣、水線濕痕
    let e = clamp(far * 0.0012, 0.0025, 0.05); let r0 = rock_h(i.w); if (far < 22.0 && G.flags.y < 0.5) { let g = vec3f(rock_h(i.w + vec3f(e, 0.0, 0.0)).x, rock_h(i.w + vec3f(0.0, e, 0.0)).x, rock_h(i.w + vec3f(0.0, 0.0, e)).x) - r0.x; n = normalize(n - (g - n * dot(g, n)) / e * 0.050 * smoothstep(22.0, 12.0, far)); }
    let big = noise3(i.w * 1.7 + 3.0); let sp = noise3(i.w * 55.0); alb *= mix(vec3f(0.40, 0.385, 0.38), vec3f(0.86, 0.77, 0.66), smoothstep(0.15, 0.85, big * 0.55 + r0.x * 0.35)) * (0.80 + 0.40 * sp) * (0.40 + 0.60 * r0.y);
    let lich = smoothstep(0.52, 0.66, noise3(i.w * 7.0 + 20.0) * 0.45 + noise3(i.w * 23.0) * 0.30 + noise3(i.w * 70.0) * 0.25) * smoothstep(0.15, 0.7, n.y) * smoothstep(0.10, 0.30, i.w.y); alb = mix(alb, vec3f(0.150, 0.155, 0.115) * (0.6 + 0.6 * sp), lich * 0.30);
    ao = 0.25 + 0.75 * r0.y; let wl = 0.075 + 0.09 * noise3(i.w * vec3f(3.0, 0.0, 3.0)); let wet = 1.0 - smoothstep(wl - 0.05, wl + 0.02, i.w.y); alb *= mix(1.0, 0.42, wet); let air = smoothstep(-0.03, 0.01, i.w.y); rough = mix(rough, 0.36 + 0.20 * sp, wet * air); coat = 0.10 * wet * air;
    let alg = wet * smoothstep(0.02, -0.10, i.w.y); alb = mix(alb, vec3f(0.050, 0.060, 0.026), alg * 0.6);
  } else if (k > 1.5 && k < 2.5) { // 泥地；水下是淤泥、落葉與碎枝
    let a = fbm3(i.w * 2.3, 5); let b = fbm3(i.w * 11.0, 4); alb *= 0.55 + 0.9 * a * (0.6 + 0.8 * b); let e = 0.02;
    let g = vec3f(fbm3((i.w + vec3f(e, 0.0, 0.0)) * 6.0, 4), fbm3((i.w + vec3f(0.0, e, 0.0)) * 6.0, 4), fbm3((i.w + vec3f(0.0, 0.0, e)) * 6.0, 4)) - fbm3(i.w * 6.0, 4);
    n = normalize(n - (g - n * dot(g, n)) * 3.2);
    if (far < 7.0) { let e2 = max(far * 0.0012, 0.0015); let p2 = i.w; let h0 = dirt_h(p2); let g2 = vec3f(dirt_h(p2 + vec3f(e2, 0.0, 0.0)), dirt_h(p2 + vec3f(0.0, e2, 0.0)), dirt_h(p2 + vec3f(0.0, 0.0, e2))) - h0; n = normalize(n - (g2 - n * dot(g2, n)) / e2 * 0.012 * smoothstep(7.0, 3.0, far)); alb *= 0.62 + 0.75 * h0; }
    ao = 0.55 + 0.45 * a * 2.0; let wl = 0.045 + 0.13 * noise3(i.w * vec3f(2.2, 0.0, 2.2)) + 0.035 * noise3(i.w * vec3f(11.0, 0.0, 11.0)); let dry = smoothstep(wl + 0.01, wl + 0.09, i.w.y); // 波浪拍濕的高度，沿岸忽高忽低
    let wet = 1.0 - smoothstep(wl - 0.020, wl + 0.012, i.w.y); alb *= mix(mix(0.55, 1.0, dry), 0.24, wet); let film = wet * smoothstep(-0.03, 0.005, i.w.y); let pud = smoothstep(0.44, 0.60, noise3(i.w * vec3f(7.0, 0.0, 7.0) + 5.0)); rough = mix(rough, 0.70 + 0.20 * b - 0.10 * pud, film); coat = 0.045 * pud * film; // 低角度看時反光太強，濕泥會比乾泥還白
    let wr = exp(-pow((i.w.y - wl - 0.004) / 0.013, 2.0)) * smoothstep(0.50, 0.66, noise3(i.w * 31.0) * 0.6 + noise3(i.w * 90.0) * 0.4); alb = mix(alb, vec3f(0.030, 0.022, 0.013), wr * 0.8); // 退水留下的碎屑
    // 岸上：一片片苔與矮草、散落的細石
    let moss = smoothstep(0.42, 0.62, fbm3(i.w * 1.3 + 17.0, 4) + 0.10 * b) * dry; alb = mix(alb, vec3f(0.036, 0.046, 0.016) * (0.45 + 1.1 * noise3(i.w * 70.0)) * (0.6 + 0.8 * b), moss * 0.85);
    if ((i.w.y < -0.05 || i.w.y > 0.06) && far < 9.0) { let q = i.w.xz * 13.0; let c0 = floor(q); var best = 0.0; var bc = vec3f(0.0); var gn = vec2f(0.0);
      for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let c = c0 + vec2f(f32(x), f32(y)); let r0 = lat2(c); if (r0 > 0.42) { continue; } let r1 = lat2(c + 71.0); let r2 = lat2(c + 139.0); let an = r1 * 6.283; let o = q - c - vec2f(r2, fract(r1 * 7.0)); let u = vec2f(o.x * cos(an) + o.y * sin(an), o.y * cos(an) - o.x * sin(an));
        let tw = step(r0, 0.07); let L = mix(0.42 + 0.4 * r2, 1.0, tw); let W = mix(0.20 + 0.12 * r1, 0.035, tw); let t = u.x / L; let d = 1.0 - abs(u.y) / (W * max(1.0 - t * t, 0.0) + 1e-3); let m = smoothstep(0.0, 0.25, d) * step(abs(t), 1.0) * step(best, r2 + 0.01); if (m > 0.0) { best = max(best, r2 + 0.01); let vein = 1.0 - 0.35 * smoothstep(0.05, 0.0, abs(u.y)); let cc = mix(vec3f(0.030, 0.021, 0.012), vec3f(0.115, 0.076, 0.036), fract(r2 * 13.0)) * vein; bc = mix(bc, cc, m); gn = vec2f(cos(an), sin(an)) * u.y * 0.8 / W; ao = mix(ao, 1.0, m); alb = mix(alb, cc * mix(1.0, 0.7, a), m * 0.88); n = normalize(n + vec3f(-gn.y, 0.0, gn.x) * 0.35 * m); }
        else if (abs(t) < 1.1 && d > -0.9) { alb *= mix(1.0, select(0.90, 0.66, i.w.y < -0.05), sat(1.0 + d)); } } } }
    if (i.w.y < -0.05 && far < 5.0) { let near = smoothstep(5.0, 2.2, far);
      // 湖底近看：一塊塊褐綠的藻膜、淤泥的細顆粒，還有半埋的小碎石與貝屑，每顆都有自己的圓面與背光側的影子
      let al = smoothstep(0.50, 0.66, fbm3(i.w * 3.1 + 41.0, 4)); alb = mix(alb, vec3f(0.042, 0.046, 0.022) * (0.5 + 1.0 * noise3(i.w * 85.0)), al * 0.62 * smoothstep(0.25, 0.7, n.y));
      alb *= mix(1.0, 0.62 + 0.76 * noise3(i.w * 210.0), near * 0.8); let sd = normalize(G.sun.xz);
      for (var lv = 0; lv < 2; lv++) { let sc = select(21.0, 47.0, lv == 1); let q = i.w.xz * sc; let c0 = floor(q); var top = 0.0; var sha = 0.0; var pc = vec3f(0.0); var pn = vec2f(0.0);
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let c = c0 + vec2f(f32(x), f32(y)); let r0 = lat2(c + 311.0 + f32(lv) * 57.0); if (r0 > select(0.15, 0.34, lv == 1) * (0.4 + 1.2 * noise2(c / sc * 2.7))) { continue; }
          let r1 = lat2(c + 401.0); let r2 = lat2(c + 457.0); let an = r1 * 6.283; let o = q - c - 0.25 - 0.5 * vec2f(r2, fract(r1 * 9.0)); let rot = vec2f(o.x * cos(an) + o.y * sin(an), o.y * cos(an) - o.x * sin(an)); let ra = vec2f(0.24 + 0.20 * r2, 0.16 + 0.16 * fract(r1 * 5.0));
          let e = length(rot / ra) * (1.0 + 0.16 * sin(atan2(rot.y, rot.x) * 3.0 + r2 * 20.0)); let os = o + sd * 0.16; let es = length(vec2f(os.x * cos(an) + os.y * sin(an), os.y * cos(an) - os.x * sin(an)) / ra); sha = max(sha, smoothstep(1.35, 0.7, es));
          let m = smoothstep(1.0, 0.86, e); if (m > top) { top = m; pn = o / max(ra.x, 0.1) * (0.35 + 0.9 * e * e); let g = fract(r2 * 17.0); pc = mix(vec3f(0.052, 0.045, 0.034), vec3f(0.155, 0.140, 0.105), g * g) * (0.7 + 0.6 * noise3(i.w * 260.0)); } } }
        alb *= 1.0 - 0.55 * sha * (1.0 - top) * near; alb = mix(alb, pc, top * near * 0.92); n = normalize(n + vec3f(pn.x, 0.0, pn.y) * top * near * 0.9); }
    }
  } else if (k > 2.5 && k < 3.5) { // 沉木：縱向木紋、裂縫，水下積淤泥長藻
    let th = i.uv.x * 6.2831853; let q = vec3f(cos(th) * 0.15, sin(th) * 0.15, i.uv.y * 0.12) ; let e = 0.0022; let nv = wood_h(q); let near = smoothstep(7.0, 2.0, far); let dq = 0.012; let hx = wood_h(vec3f(cos(th + dq) * 0.15, sin(th + dq) * 0.15, q.z)) - nv; let hz = wood_h(q + vec3f(0.0, 0.0, e)) - nv;
    n = normalize(n - (tang * hx * 2.6 + bita * hz * 0.7) * near);
    let gr = sat(nv * 1.2); alb *= mix(vec3f(0.42, 0.40, 0.38), vec3f(1.65, 1.55, 1.42), gr) * (0.70 + 0.6 * noise3(i.w * 5.0)); ao = 0.35 + 0.65 * smoothstep(0.05, 0.45, nv);
    let uw = smoothstep(0.02, -0.06, i.w.y); let silt = uw * smoothstep(0.10, 0.75, n.y + 0.5 * (noise3(i.w * 14.0) - 0.5) + 0.35 * (noise3(i.w * 4.0) - 0.5)); alb = mix(alb, vec3f(0.105, 0.098, 0.055) * (0.7 + 0.6 * noise3(i.w * 60.0)), silt * 0.85); let fz = noise3(i.w * 95.0) * 0.6 + noise3(i.w * 230.0) * 0.4; alb = mix(alb, vec3f(0.058, 0.060, 0.030) * (0.45 + 1.1 * fz), uw * (1.0 - silt) * smoothstep(0.38, 0.62, noise3(i.w * 6.0 + 9.0) * 0.7 + fz * 0.3) * 0.8);
    { let l0 = dot(alb, vec3f(0.2126, 0.7152, 0.0722)); let old = 0.45 + 0.55 * noise3(i.w * 3.1 + 2.0); alb = mix(alb, mix(alb, l0 * vec3f(1.06, 1.0, 0.92), 0.75) * 0.66, (1.0 - uw) * old); } // 露出水面的部分風化成灰褐色，不像剛鋸開的木料
    alb *= mix(1.0, 0.45, 1.0 - smoothstep(0.0, 0.10, i.w.y)) * mix(1.0, 1.7, uw);
  }
  if (k > 5.1 && k < 5.4) { alb = mix(alb, vec3f(0.092, 0.084, 0.058) * (0.6 + 0.8 * noise3(i.w * 160.0)), 0.18 + 0.45 * smoothstep(0.45, 0.70, noise3(i.w * 24.0)) * sat(n.y + 0.4)); } // 葉面積的淤泥與附著藻
  let gx = dpdx(i.uv); let gy = dpdy(i.uv); var sv = 1.0; let fol = k > 5.42 && k < 5.5; var trc = vec3f(1.0);
  if (fol && i.uv.x > 9.5) { // 枝葉片
    // lf：同一枝上每片葉子厚薄、老嫩、朝向都不同，近看才不會糊成一塊色
    let a = leaf_at(i.uv, gx, gy); let dz = bayer(i.pos.xy + 5.588238 * G.flags.w); let edge = abs(dot(normalize(cross(wx, wy)), v)); // 幾乎側對鏡頭的片會拉成尖刺，漸漸淡掉
    if (a.a < 0.5 + 0.45 * (dz - 0.5) || (i.uv.x < 12.0 && edge < 0.12 + 0.30 * dz)) { discard; }
    n = normalize(i.n); let near = smoothstep(60.0, 12.0, far) * step(i.uv.x, 11.5); let tl = (a.xy - 0.5) * (smoothstep(90.0, 15.0, far) * 1.5 + near * 1.3); let lf = clamp((a.x - 0.5) * 1.5 + (a.y - 0.5) * 1.1, -0.6, 0.6) + 0.5 * (noise3(i.w * 7.0) - 0.5); n = normalize(n + tang * tl.x + bita * tl.y); alb = mix(vec3f(0.050, 0.038, 0.027), alb * (0.10 + 1.90 * a.z * sqrt(a.z)), smoothstep(0.21, 0.34, a.z)); ao = i.mat.z; coat = 0.0; coat = -0.62 * near; rough = mix(0.95, 0.66, near); alb = mix(vec3f(dot(alb, vec3f(0.2126, 0.7152, 0.0722))), alb, mix(0.70, 0.80, near)); alb *= mix(vec3f(1.0), exp2(vec3f(1.45, 0.75, 0.50) * lf), near); ao *= mix(1.0, 0.35 + 0.65 * smoothstep(0.24, 0.62, a.z), near); trc = vec3f(1.22, 1.18, 0.74) * smoothstep(0.21, 0.34, a.z) * (0.25 + 0.75 * i.mat.z) * mix(1.0, clamp(0.80 + 1.5 * lf, 0.15, 1.7), near); sv = 0.35 + 0.65 * smoothstep(0.05, 0.55, i.mat.z);
    // 陰影圖蓋不到的遠處：面向太陽的樹冠頂才亮，背光面與林子下層是暗的
    sv *= mix(1.0, smoothstep(-0.25, 0.85, dot(normalize(i.n), G.sun.xyz)) * smoothstep(1.0, 9.0, i.w.y) * 0.9 + 0.03, smoothstep(55.0, 85.0, far)); ao *= mix(1.0, 0.25 + 0.50 * smoothstep(0.0, 9.0, i.w.y), smoothstep(20.0, 60.0, far));
  } else if (k > 4.5 && k < 5.1) { rough = max(rough, 0.85); alb = mix(vec3f(dot(alb, vec3f(0.2126, 0.7152, 0.0722))), alb, 0.74); trc = vec3f(1.16, 1.14, 0.80); ao = 0.35 + 0.65 * smoothstep(0.0, 0.5, i.uv.y); // 草與蘆葦
  } else if (fol) { // 樹皮：縱向的深溝把表面分成一條條厚片，片上再有細裂；近看用坡度做出凹凸，背光潮濕面長一點苔
    let th = i.uv.x * 6.2831853; let bq = vec3f(cos(th) * 0.20, i.uv.y, sin(th) * 0.20); let h0 = bark_h(bq);
    if (far < 30.0) { let e = max(far * 0.0012, 0.004); let t2 = th + e / 0.20; n = normalize(n - (tang * (bark_h(vec3f(cos(t2) * 0.20, i.uv.y, sin(t2) * 0.20)) - h0) + bita * (bark_h(bq + vec3f(0.0, e, 0.0)) - h0)) / e * 0.020 * smoothstep(30.0, 8.0, far)); }
    let c = noise3(i.w * vec3f(42.0, 14.0, 42.0)); let l0 = dot(alb, vec3f(0.2126, 0.7152, 0.0722)); alb = mix(vec3f(l0), alb, 0.62) * mix(0.26, 1.12, h0) * (0.70 + 0.55 * c); ao = 0.30 + 0.70 * h0;
    alb = mix(alb, vec3f(0.030, 0.038, 0.014) * (0.5 + 1.0 * c), 0.55 * smoothstep(0.50, 0.68, noise3(i.w * vec3f(2.6, 1.1, 2.6) + 7.0) + 0.16 * dot(normalize(i.n), -G.sun.xyz)) * smoothstep(7.0, 0.5, i.w.y)); rough = 0.95; coat = 0.0; sv = mix(1.0, 0.15, smoothstep(55.0, 85.0, far)); }
  let plp = length(fwidth(i.lp)); // 一個像素在物件上有多大
  // 導數一定要在分支外面算，瀏覽器的 WGSL 檢查比 naga 嚴
  let fuv = fwidth(i.uv.y) * 420.0; let flp = fwidth(i.lp.x + i.lp.y) * 1200.0; let sx = dpdx(i.w); let sy = dpdy(i.w); var h = 0.0; var amp = 0.0; var seamh = 0.0;
  if (k > 6.5) { // 釣具，種類見 gear.rs
    let c = i32(i.uv.x + 0.5); let q = i.lp * 1000.0; let an = atan2(i.lp.y, i.lp.x); let r = reflect(-v, n);
    if (c <= 3 || c == 6) { ao = mix(1.0, 0.42, smoothstep(0.02, 0.42, r.y)); if (c == 1 || c == 2) { ao *= mix(select(0.30, 0.75, c == 2), 1.0, smoothstep(0.0, 0.16, r.y + 0.05 * noise2(vec2f(an * 0.0 + r.x * 9.0, r.z * 9.0)))); } } // 上方有手和竿擋住天空
    if (c == 0) { let a = noise3(q * 0.22); rough = clamp(rough + 0.16 * (a - 0.5) + 0.10 * (noise3(q * 1.9) - 0.5), 0.2, 0.9); alb *= 0.8 + 0.5 * a; }
    else if (c == 1) { rough = clamp(rough + 0.14 * (noise3(q * 0.7) - 0.4), 0.10, 0.6); }
    else if (c == 2) { let aa = smoothstep(0.0005, 0.0001, plp); let s = noise3(vec3f(q.y * 9.0 + q.z * 3.0, (q.y - q.z * 3.0) * 0.10, 1.0)) * 0.6 + noise3(vec3f(q.y * 26.0 + q.z * 8.7, (q.y - q.z * 3.0) * 0.22, 5.0)) * 0.4; alb *= mix(1.0, 0.62 + 0.76 * s, aa); rough = 0.34 + 0.22 * s * aa; }
    else if (c == 3) { let z = q.z; let w1 = noise3(vec3f(z * 3.6 + an * 1.15, 1.0, floor(z * 0.9))); let w2 = noise3(vec3f(z * 3.6 - an * 1.15, 9.0, 2.0)); let w3 = noise3(vec3f(z * 1.1 + an * 0.35, 4.0, 7.0)); let fine = 0.5 + 0.5 * sin(z * 21.0 + an * 1.0 + w3 * 5.0); let aa = smoothstep(0.00028, 0.00010, plp); h = w1 * 0.5 + w2 * 0.35 + fine * 0.35 * aa; amp = 0.00007; alb *= (0.50 + 0.42 * w1 + 0.32 * w2) * (0.80 + 0.30 * w3) * mix(0.92, 0.74 + 0.36 * fine, aa); ao = min(ao, 1.0) * (0.55 + 0.45 * smoothstep(0.0, 1.6, min(z - 32.6, 47.8 - z))); }
    else if (c == 4) { // 軟木：一片片木環膠合，短而細的皮孔
      let zr = i.lp.z / 0.0127 + 50.0; let id = floor(zr); let f = fract(zr); let b = q + vec3f(id * 13.0, id * 7.0, id * 3.0); let wob = noise3(b * 0.7) * 2.0; let arc = an * 13.0 + id * 11.0; let g1 = noise3(vec3f(arc * 2.1 + wob, q.z * 0.85, id)); let g2 = noise3(vec3f(arc * 4.2, q.z * 1.7 + wob, id + 30.0)); let pit = max(smoothstep(0.785, 0.84, g1), smoothstep(0.80, 0.86, g2) * 0.85); let fn1 = noise3(b * 1.6) * 0.5 + noise3(b * 5.0) * 0.5;
      let glue = smoothstep(0.022, 0.006, min(f, 1.0 - f)); alb *= (0.80 + 0.22 * hash21(vec2f(id, 3.0)) + 0.34 * (fn1 - 0.5)) * mix(vec3f(1.0), vec3f(1.0, 0.93, 0.85), noise3(b * 0.18)); alb = mix(alb, vec3f(0.075, 0.034, 0.014) * (0.6 + 0.8 * fn1), pit * 0.90); alb *= 1.0 - 0.38 * glue; h = fn1 * 0.35 - pit * 1.0 - glue * 0.5; amp = 0.00016; ao = 1.0 - 0.5 * pit; rough = 0.88; }
    else if (c == 5) { // 波爬塗裝
      let y = i.lp.y / 0.0108; let z = q.z; let t = atan2(i.lp.y, abs(i.lp.x)); let sc = lure_scale(-z / 3.1, t / 0.285 + 20.0); let e = smoothstep(0.0, 0.10, sc.x) * smoothstep(0.42, 0.10, sc.x); let on = smoothstep(-8.0, -20.0, z) * smoothstep(-74.0, -60.0, z) * smoothstep(0.92, 0.55, y) * smoothstep(-0.75, -0.25, y) * smoothstep(0.0011, 0.0004, plp);
      let back = smoothstep(0.30, 0.80, y + 0.10 * noise3(q * 0.5)); let side = smoothstep(-0.55, 0.10, y); var p = mix(vec3f(0.60, 0.56, 0.50), vec3f(0.020, 0.080, 0.110), side); p = mix(p, vec3f(0.006, 0.012, 0.042), back); let gl = 1.0 - back; p *= 1.0 + on * (0.55 * (sc.y - 0.5)) * gl; p = mix(p, vec3f(0.26, 0.44, 0.46), e * on * 0.62 * (0.35 + 0.65 * gl)); p *= 1.0 - on * 0.42 * smoothstep(0.80, 0.99, sc.x);
      p = mix(p, vec3f(0.48, 0.060, 0.038), smoothstep(-0.05, -0.45, y) * smoothstep(-21.0, -9.0, z) * 0.9); let lip = smoothstep(-5.8, -3.6, z); p = mix(p, vec3f(0.34, 0.036, 0.024), lip); let rr = length(i.lp.xy / vec2f(0.90, 1.08)); let deep = step(-10.8, z) * max(step(rr, 0.0088), step(rr, 0.0124) * step(dot(normalize(i.n).xy, i.lp.xy), 0.0)); p = mix(p, vec3f(0.30, 0.030, 0.020), deep); p *= mix(1.0, 0.45 + 0.55 * smoothstep(-9.5, -1.5, z), deep); let rim = smoothstep(-1.5, -0.5, z); p = mix(p, vec3f(0.50, 0.13, 0.085), rim * 0.5);
      alb = p; let mtl = on * gl * side; rough = 0.30; ao = 1.0; h = (1.0 - sc.x) * on; amp = 0.00012; coat = 0.75 * (1.0 - 0.6 * lip); alb *= 1.0 + 0.25 * mtl; }
    else if (c == 9) { // 米諾塗裝：深橄欖背、銀綠鱗片側、珍珠腹、喉下一抹橘
      let zz = -q.z; let y = i.lp.y / 0.0100; let t = atan2(i.lp.y, abs(i.lp.x)); let sc = lure_scale(zz / 2.1, t / 0.235 + 20.0); let on = smoothstep(17.0, 24.0, zz) * smoothstep(93.0, 84.0, zz) * smoothstep(0.85, 0.45, y) * smoothstep(-0.80, -0.35, y) * smoothstep(0.0009, 0.0003, plp);
      let back = smoothstep(0.22, 0.62, y + 0.10 * (noise3(q * 0.6) - 0.5)); var p = mix(vec3f(0.62, 0.59, 0.52), vec3f(0.24, 0.27, 0.20), smoothstep(-0.62, 0.02, y)); p = mix(p, vec3f(0.030, 0.034, 0.014), back);
      p = mix(p, vec3f(0.018, 0.020, 0.012), smoothstep(0.16, 0.06, abs(y - 0.10 + 0.06 * (noise3(vec3f(zz * 0.35, 3.0, 1.0)) - 0.5))) * smoothstep(16.0, 24.0, zz) * (0.55 + 0.45 * smoothstep(0.35, 0.6, noise3(vec3f(zz * 0.22, 7.0, 2.0)))));
      p *= 1.0 + on * 0.7 * (sc.y - 0.5); p *= 1.0 - on * 0.45 * smoothstep(0.78, 0.98, sc.x); p = mix(p, vec3f(0.50, 0.13, 0.035), smoothstep(-0.25, -0.65, y) * smoothstep(24.0, 9.0, zz) * 0.85);
      let gill = abs(zz - 17.5 + 3.2 * y * y); p *= 1.0 - 0.6 * smoothstep(0.55, 0.15, gill) * smoothstep(0.7, 0.4, abs(y)); alb = p; rough = 0.26; ao = 1.0; h = (1.0 - sc.x) * on - 1.5 * smoothstep(0.6, 0.1, gill) * smoothstep(0.7, 0.4, abs(y)); amp = 0.00010; coat = 0.60; }
    else if (c == 6) { h = noise3(q * 4.0); amp = 0.00002; alb *= 0.8 + 0.4 * h; }
    else if (c == 7) { alb *= 0.75 + 0.4 * noise3(q * 0.9); }
  } else if (k > 5.5) { // 手套皮革與外套布料：以物件座標加細紋
    let q = i.lp * 1000.0; var seam = 0.0; var thr = 0.0;
    if (i.uv.x < 1.5) { let s = i.uv.y; seam = smoothstep(0.75, 0.15, abs(s)); thr = smoothstep(0.34, 0.16, abs(abs(s) - 1.35)) * smoothstep(0.15, 0.40, abs(fract(dot(q, vec3f(0.33, 0.41, 0.37))) - 0.5) + 0.12) * smoothstep(3.0, 2.0, abs(s)); ao *= 1.0 - 0.7 * seam; }
    if (i.uv.x < 0.5) { let g = noise3(q * 1.5); let cr = 1.0 - abs(noise3(q * vec3f(0.32, 0.32, 0.32) + 0.6 * noise3(q * 0.9)) * 2.0 - 1.0); h = g * 0.45 + noise3(q * 3.6) * 0.35 - 0.7 * pow(cr, 14.0); amp = 0.00009; alb *= 0.82 + 0.36 * noise3(q * 0.10); rough = clamp(rough + 0.05 * (noise3(q * 0.16) - 0.5), 0.3, 0.9); }
    else if (i.uv.x < 1.5) { let aa = smoothstep(0.00045, 0.00012, plp); let w = sin((q.x + q.z * 0.6) * 6.6) * sin((q.y - q.z * 0.7) * 6.6); h = 0.5 + 0.5 * w * aa; amp = 0.000028; alb *= (0.86 + 0.20 * w * aa) * (0.85 + 0.3 * noise3(q * 0.4)); }
    else { let w = vec2f(fract(i.uv.x) * 300.0, i.uv.y * 420.0); let aaf = smoothstep(1.4, 0.35, max(fuv, flp)); let aar = smoothstep(6.0, 1.6, max(fuv, flp)); let rip = aar * max(smoothstep(0.90, 1.0, cos(w.x * 0.785)), smoothstep(0.90, 1.0, cos(w.y * 0.785))); h = 0.5 + 0.25 * aaf * sin(w.x * 6.283) * sin(w.y * 6.283) + 0.5 * rip + 0.5 * noise3(q * 0.35); amp = 0.00016; alb *= 0.78 + 0.24 * noise3(q * 0.05) + 0.16 * noise3(q * 0.4); alb *= 1.0 + 0.26 * rip; let e = i.uv.y / 3.0 * 1000.0; let st = max(smoothstep(0.55, 0.25, abs(e - 13.6)), smoothstep(0.55, 0.25, abs(e - 5.2))) * smoothstep(0.12, 0.2, abs(fract(i.uv.x * 95.0) - 0.5)); alb = mix(alb, vec3f(0.115, 0.115, 0.085), st * 0.6); ao *= 1.0 - 0.6 * smoothstep(1.3, 0.2, abs(e - 17.4)); }
    if (i.uv.x < 1.5) { seamh = (thr * 0.9 - seam * 2.4) * 0.00009 / amp; alb = mix(alb, vec3f(0.115, 0.105, 0.090), thr * 0.75); }
  }
  h += seamh; let hx = dpdx(h); let hy = dpdy(h);
  if (amp > 0.0) {
    let f = smoothstep(1.6, 0.5, distance(G.cam.xyz, i.w)); let r1 = cross(sy, n); let r2 = cross(n, sx); let dt = dot(sx, r1); n = normalize(abs(dt) * n - sign(dt) * (hx * r1 + hy * r2) * amp * f);
  }
  if (k > 5.5 && k < 6.5) { let o = occl(i.w, n, 2.0); ao *= o; sv *= mix(1.0, o, 0.6) * smoothstep(0.08, 0.42, dot(normalize(i.n), G.sun.xyz)); } // 幾乎側對太陽處的陰影圖會出格紋，直接淡掉
  // 逆光時手上的東西靠身後被曬亮的岸和衣服補光，也像眼睛對近處的適應：越正對太陽看補得越多
  if (k > 6.1 && G.flags.x < 0.5) { let fl = smoothstep(-0.1, 0.85, dot(-v, G.sun.xyz)) * smoothstep(1.6, 0.9, distance(G.cam.xyz, i.w)); let ck = k > 6.5 && i.uv.x > 3.5 && i.uv.x < 4.5; ao *= 1.0 + select(select(1.65, 0.9, i.uv.x > 1.5 && k < 6.5), 0.35, ck) * fl; // 軟木與袖子本來就亮，少補一點
    alb *= mix(vec3f(1.0), vec3f(1.08, 1.01, 0.93), fl); }
  var sp = i.w;
  // 湧上岸的薄水舌：底下的泥與石頭變深，表面是一層會流動的鏡面；退下去之後還亮一下才乾
  if (k > 0.5 && k < 3.5 && G.flags.x < 0.5 && i.w.y > -0.02 && i.w.y < 0.045 && far < 26.0) {
    let p = i.w.xz; let t = G.cam.w; let r0 = swash(p, t); let d = r0 - i.w.y; let fm = smoothstep(0.0, 0.004, d); let gl = max(fm, max(0.75 * smoothstep(0.0, 0.004, swash(p, t - 0.45) - i.w.y), 0.45 * smoothstep(0.0, 0.004, swash(p, t - 1.0) - i.w.y)));
    let q = p * 26.0 + vec2f(t * 0.7, -t * 0.4); let e = noise2(q); let rn = normalize(vec3f((e - noise2(q + vec2f(0.6, 0.0))) * 0.16, 1.0, (e - noise2(q + vec2f(0.0, 0.6))) * 0.16));
    n = normalize(mix(n, rn, 0.92 * fm + 0.30 * (gl - fm))); alb *= 1.0 - 0.45 * gl; rough = mix(rough, 0.16, gl); coat = mix(coat, 0.55 * fm + 0.25 * gl * (1.0 - fm), gl); ao = mix(ao, mix(0.62, 0.28, pow(1.0 - sat(v.y), 3.0)), fm); // 低角度看時映的是岸上的草木，不是天空
    sp.y = max(sp.y, 0.0005); // 浪谷比平均水面低，露出來的底不能當成在水裡，不然是一條黑線
    let edge = smoothstep(-0.0005, 0.0012, d) * smoothstep(0.0075, 0.0015, d) * smoothstep(12.0, 5.0, far); let bub = smoothstep(0.42, 0.66, noise2(p * 9.0 + 2.0) * 0.45 + noise2(p * 61.0) * 0.55) * (0.35 + 0.65 * (1.0 - smoothstep(0.0, 0.16, abs(noise2(p * 170.0) - 0.5)))); // 水舌前緣一道細泡
    alb = mix(alb, vec3f(0.42, 0.39, 0.33), edge * bub * 0.75); rough = mix(rough, 0.8, edge * bub); coat *= 1.0 - edge * bub;
  }
  let tr = alb * i.mat.w * trc;
  let L = shade(Surf(alb, n, rough, i.mat.y, ao, tr, vec3f(0.0), coat), sp, v, shadow_at(i.w, select(n, normalize(i.n) * 1.6, (k > 0.5 && k < 3.5) || k > 5.5)) * sv);
  return Out(vec4f(finish(L.c, i.w), select(L.amb, distance(G.cam.xyz, i.w), G.flags.y > 0.5)), motion(i.cur, i.prev), vec4f(enc_n(n), i.mat.x, 0.0));
}
