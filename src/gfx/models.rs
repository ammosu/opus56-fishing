//! 程序化模型：環境、釣具、手。魚在 fishmesh.rs。
use super::mesh::*;
use crate::math::*;
use crate::sim::terrain;

/// 畫面用的地面高度：岸緣多幾公分的起伏，水線才會是一個個小灣。只影響畫面，物理用的高度不變
fn bank(x: f32, z: f32) -> f32 { let d = terrain::shore(x, z); let k = (-(d / 0.55) * (d / 0.55)).exp(); let h = terrain::height(x, z); if k < 0.01 { h } else { h + k * (0.085 * fbm2(x * 1.9 + 3.0, z * 1.9, 3) + 0.045 * noise2(x * 6.3, z * 6.3 + 8.0)) } }
pub fn ground() -> Mesh {
    // 極座標格網：玩家腳邊密、遠處疏
    let mut m = Mesh::default(); let (na, nr) = (360u32, 230u32);
    for k in 0..=nr { let r = 0.12 * ((k as f32 / nr as f32) * 7.6).exp() - 0.12;
        for j in 0..=na { let a = j as f32 / na as f32 * std::f32::consts::TAU; let (x, z) = (a.cos() * r, a.sin() * r - 1.0); let d = terrain::shore(x, z); let y = bank(x, z);
            let g = fbm2(x * 0.5, z * 0.5, 4) * 0.5 + 0.5; let gr = smooth(0.6, 2.2, d + g - 0.5);
            let mud = [0.072, 0.058, 0.042]; let grass = [0.050, 0.060, 0.022]; let bed = [0.105, 0.094, 0.070];
            let c: [f32; 3] = std::array::from_fn(|i| if d < 0.0 { lerp(mud[i], bed[i], smooth(0.0, -2.0, d)) } else { lerp(mud[i], grass[i], gr) });
            m.vert(vec3(x, y, z), { let e = (r * 0.03).max(0.02); vec3(bank(x - e, z) - bank(x + e, z), 2.0 * e, bank(x, z - e) - bank(x, z + e)).normalize() }, vec2(x, z), &mat(c, 0.92, 0.0, 0.0, 0.0), 0.0); } }
    let w = na + 1; for k in 0..nr { for j in 0..na { let a = k * w + j; m.quad(a, a + 1, a + w + 1, a + w); } }
    m
}
/// 層狀岩石：先切出幾個大平面，再加斜向層理的階梯與裂縫
pub fn rock(seed: f32, seg: u32) -> Mesh { let mut m = Mesh::default(); let mut r = Rng::new((seed * 1000.0) as u64 + 3); let o = Vec3::splat(seed * 5.1);
    let cuts: Vec<(Vec3, f32)> = (0..11).map(|_| (r.dir(), r.r(0.66, 0.95))).collect(); let ax = vec3(r.r(-0.35, 0.35), 1.0, r.r(-0.35, 0.35)).normalize();
    m.sphere(Vec3::ZERO, vec3(1.0, 0.62, 0.8), seg, &mat([0.155, 0.128, 0.102], 0.82, 0.0, 0.0, 0.0), |d| {
        let mut h = 1.05 + 0.12 * noise3(d * 1.4 + o); for (n, c) in &cuts { let k = d.dot(*n); if k > 0.05 { h = -((-h * 14.0).exp() + (-(c / k) * 14.0).exp()).ln() / 14.0; } }
        let p = d * h; let w = 0.10 * noise3(p * 2.2 + o) + 0.03 * noise3(p * 6.0 + o); let st = (p.dot(ax) + w) * 6.5; let f = st - st.floor(); let id = hash2(st.floor() as i32 + (seed * 31.0) as i32, 7);
        h += (0.020 + 0.035 * id) * (smooth(0.0, 0.22, f) - 0.7) + 0.035 * noise3(p * 4.0 + o) + 0.018 * noise3(p * 9.0 + o); let c = 1.0 - (noise3(p * 3.1 + o + 9.0)).abs(); h - 0.016 * c.powi(34) * smooth(0.2, 0.6, noise3(p * 1.3 + o)) }); m }
/// 沉木：泡過水的樹幹。中心線與粗細跟碰撞用的膠囊一致，表面加上節瘤、縱裂、斷口與殘枝；uv 存（繞圈, 沿長度公尺）給木紋用
pub fn log(seed: u64) -> Mesh { let mut m = Mesh::default(); let mut r = Rng::new(seed); let path = crate::sim::terrain::log_path(&mut r); let wood = mat([0.13, 0.098, 0.068], 0.9, 0.0, 0.0, 0.0);
    let knots: Vec<(f32, f32, f32)> = (0..9).map(|_| (r.r(0.05, 0.95), r.r(0.0, 6.28), r.r(0.010, 0.024))).collect(); let sd = r.r(0.0, 50.0);
    // 分支：樹幹與殘枝共用同一個掃描，斷口是參差的木刺
    let limb = |m: &mut Mesh, pts: &[Vec3], rad: &dyn Fn(f32) -> f32, nu: usize, seg: u32, main: bool, splint: f32, so: f32| {
        let n = pts.len(); let at = |t: f32| { let x = t * (n - 1) as f32; let k = (x as usize).min(n - 2); let f = x - k as f32; let (a, b, c, d) = (pts[k.saturating_sub(1)], pts[k], pts[k + 1], pts[(k + 2).min(n - 1)]); b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a))) }; let len: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum(); let base = m.v.len() as u32; let mut up = (pts[1] - pts[0]).normalize().any_orthonormal_vector(); let w = seg + 1;
        for k in 0..=nu { let t = k as f32 / nu as f32; let d = (at((t + 0.03).min(1.0)) - at((t - 0.03).max(0.0))).normalize(); up = (up - d * up.dot(d)).normalize(); let s = d.cross(up); let c = at(t);
            for j in 0..=seg { let a = (j % seg) as f32 / seg as f32 * std::f32::consts::TAU; let (sa, ca) = a.sin_cos(); let dir = s * ca + up * sa; let q = vec3(ca * 2.2 + so, sa * 2.2, t * len * 1.6 + sd);
                let mut h = 1.0 + 0.10 * noise3(q) + 0.055 * noise3(vec3(ca * 6.0, sa * 6.0 + so, t * len * 1.1)) - 0.05 * (1.0 - noise3(vec3(ca * 9.0 + so, sa * 9.0, t * len * 0.7)).abs()).powi(7);
                if main { for (kt, ka, kh) in &knots { let e = ((t - kt) * len / 0.085).powi(2) + ((a - ka + 9.4248).rem_euclid(6.2832) - 3.1416).powi(2) / 0.30; h += kh / 0.15 * ((-e).exp() * 1.6 - 0.9 * (-e * 6.0).exp()); } }
                // 斷口：每條木纖維長短不一
                let end = if k == nu { splint } else if k == 0 && main { -splint } else { 0.0 }; let j2 = end * (0.5 + 0.9 * noise3(vec3(ca * 3.5, sa * 3.5, so + 2.0)) + 0.6 * noise3(vec3(ca * 11.0, sa * 11.0, so)));
                m.vert(c + dir * rad(t) * h + d * j2, dir, vec2(j as f32 / seg as f32, t * len), &wood, 0.0); } }
        for k in 0..nu as u32 { for j in 0..seg { let a = base + k * w + j; m.quad(a, a + 1, a + w + 1, a + w); } }
        for (k, s) in [(0usize, 1.0f32), (nu, -1.0)] { if k == 0 && !main { continue; } let c = at(k as f32 / nu as f32) + (at(1.0) - at(0.9)).normalize() * (0.055 * s) * (rad(0.0) / 0.17); let c = m.vert(c, Vec3::Y, vec2(0.5, 9.0), &wood, 0.0); let ring = base + k as u32 * w; for j in 0..seg { m.i.extend([c, ring + j, ring + j + 1]); } } };
    limb(&mut m, &path, &|t| 0.17 - 0.07 * t, 110, 44, true, 0.05, 0.0);
    for (q, k) in [3usize, 6, 9, 11].into_iter().enumerate() { let mut p = path[k]; let mut d = vec3(r.r(0.0, 0.8), r.r(0.5, 1.0), r.r(-0.9, 0.9)).normalize(); let mut b = vec![]; for _ in 0..7 { b.push(p); p += d * 0.13; d = (d + r.dir() * 0.42).normalize(); } let s = r.r(0.02, 0.04); let stub = q % 2 == 0; if stub { b.truncate(4); }
        limb(&mut m, &b, &|t| s * (1.0 - if stub { 0.35 } else { 0.86 } * t) + 0.030 * (-t * if stub { 7.0 } else { 14.0 }).exp(), 26, 12, false, if stub { 0.03 } else { 0.0 }, q as f32 * 7.0 + 3.0);
        // 長枝上的小分叉，末端折斷
        if !stub { for k in [2usize, 3, 4, 5] { let mut p = b[k]; let mut d = ((b[k + 1] - b[k]).normalize() + r.dir() * 0.95).normalize(); let mut c = vec![]; let n = 3 + (r.f() * 4.0) as usize; for _ in 0..n { c.push(p); p += d * r.r(0.05, 0.085); d = (d + r.dir() * 0.40).normalize(); } let w = s * r.r(0.22, 0.36) * (1.0 - 0.1 * k as f32); limb(&mut m, &c, &|t| w * (1.0 - 0.75 * t), 10, 8, false, 0.004, k as f32 * 3.0 + 11.0); } } }
    m.smooth(); m }
/// 眼子菜一類的水草：幾枝細莖往上，葉子互生、頂端較密。高度 1，擺動量隨高度增加
pub fn pondweed(seed: u64) -> Mesh { let mut m = Mesh::default(); let mut r = Rng::new(seed); let stem = mat([0.060, 0.058, 0.022], 0.6, 0.0, 0.0, 0.3);
    for _ in 0..5 { let b = vec3(r.n() * 0.07, 0.0, r.n() * 0.07); let h = r.r(0.55, 1.0); let l = vec3(r.n() * 0.13, 0.0, r.n() * 0.13); let ph = r.r(0.0, 6.28); let at = |t: f32| b + Vec3::Y * h * t + l * t * t + vec3((t * 7.0 + ph).sin(), 0.0, (t * 6.0 + ph * 2.0).cos()) * 0.018 * t; let path: Vec<Vec3> = (0..13).map(|k| at(k as f32 / 12.0)).collect(); m.tube(&path, |t| Vec2::splat(0.0019 - 0.0010 * t), 5, &stem, false);
        let n = (h * 34.0) as usize; for k in 0..n { let t = 0.10 + 0.90 * ((k as f32 + r.f() * 0.5) / n as f32).powf(0.8); if t > 1.0 || (t < 0.5 && r.f() < 0.35) { continue; } let a = k as f32 * 2.4 + r.r(-0.4, 0.4); let out = vec3(a.cos(), 0.0, a.sin()); let sd = vec3(-a.sin(), 0.0, a.cos()); let ln = r.r(0.050, 0.085) * (1.15 - 0.5 * t); let w = ln * r.r(0.10, 0.15); let q = r.r(0.65, 1.25); let c = [lerp(0.050, 0.095, t) * q, lerp(0.066, 0.092, t) * q, 0.022 * q]; let mt = mat(c, 0.55, 0.0, 0.0, 0.9); let o = at(t); let rise = r.r(0.1, 1.5); let sd = (sd + Vec3::Y * r.r(-0.7, 0.7)).normalize(); let mut prev = None;
            for g in 0..=6 { let u = g as f32 / 6.0; let p = o + out * ln * u + Vec3::Y * ln * (rise * u - 0.75 * u * u); let ww = w * (u.powf(0.8) * 3.14).sin().max(0.0).powf(0.8) + 0.0004; let nn = (Vec3::Y * 0.8 - out * (rise - 1.5 * u) * 0.6).normalize(); let cr = Vec3::Y * ww * 0.35; let x = m.vert(p - sd * ww + cr, (nn + sd * 0.35).normalize(), vec2(0.0, u), &mt, 0.0); let y = m.vert(p + sd * ww + cr, (nn - sd * 0.35).normalize(), vec2(1.0, u), &mt, 0.0); if let Some((e, f)) = prev { m.quad(e, f, y, x); } prev = Some((x, y)); } } }
    for v in m.v.iter_mut() { v.col[3] = v.p[1].max(0.0).powf(1.4) * 1.7 + 0.001; } m }
/// 苦草：從根部長出的長帶狀葉
pub fn eelgrass(seed: u64) -> Mesh { let mut m = Mesh::default(); let mut r = Rng::new(seed);
    for _ in 0..16 { let a = r.r(0.0, 6.28); let o = vec3(r.n() * 0.05, 0.0, r.n() * 0.05); let h = r.r(0.45, 1.0); let dir = vec3(a.cos(), 0.0, a.sin()); let sd = vec3(-a.sin(), 0.0, a.cos()); let w0 = r.r(0.0028, 0.0050); let q = r.r(0.6, 1.2); let ph = r.r(0.0, 6.28); let bend = r.r(0.05, 0.40); let mut prev = None;
        for k in 0..=11 { let t = k as f32 / 11.0; let p = o + Vec3::Y * h * (t - 0.35 * bend * t * t * t) + dir * (bend * t * t * 0.7) + sd * 0.02 * (t * 6.0 + ph).sin() * t; let tw = sd * (t * 2.4 + ph).cos() + dir * (t * 2.4 + ph).sin(); let w = w0 * (1.0 - t.powi(6)) + 0.0004; let mt = mat([lerp(0.020, 0.046, t) * q, lerp(0.042, 0.080, t) * q, 0.018 * q], 0.5, 0.0, 0.0, 0.9); let n = (tw.cross(Vec3::Y) + Vec3::Y * 0.35).normalize(); let x = m.vert(p - tw * w, n, vec2(0.0, t), &mt, 0.0); let y = m.vert(p + tw * w, n, vec2(1.0, t), &mt, 0.0); if let Some((e, f)) = prev { m.quad(e, f, y, x); } prev = Some((x, y)); } }
    for v in m.v.iter_mut() { v.col[3] = v.p[1].max(0.0).powf(1.4) * 2.2 + 0.001; } m }
pub fn grass(seed: u64, n: u32, h: f32, wide: f32, c0: [f32; 3], c1: [f32; 3]) -> Mesh { let mut m = Mesh::default(); let mut r = Rng::new(seed);
    for _ in 0..n { let a = r.r(0.0, 6.28); let o = vec3(r.n() * 0.10, 0.0, r.n() * 0.10); let hh = h * r.r(0.45, 1.15); let lean = r.r(0.05, 0.55); let dir = vec3(a.cos(), 0.0, a.sin()); let side = vec3(-a.sin(), 0.0, a.cos()) * (r.r(0.0028, 0.0060) * wide); let mix = r.f(); let seg = 5; let mut prev = None;
        for k in 0..=seg { let t = k as f32 / seg as f32; let p = o + Vec3::Y * hh * (t - 0.18 * lean * t * t) + dir * hh * lean * t * t; let w = (1.0 - t).powf(0.6) + 0.02; let c = std::array::from_fn(|i| lerp(c0[i], c1[i], (mix * 0.7 + t * 0.4).min(1.0)) * (0.35 + 0.65 * t)); let mt = mat(c, 0.55, 0.0, 0.0, 0.9);
            let n = (Vec3::Y * 0.55 + dir * -0.3 + side.normalize() * 0.35).normalize(); let a = m.vert(p - side * w, n, vec2(0.0, t), &mt, t * t); let b = m.vert(p + side * w, n, vec2(1.0, t), &mt, t * t); if let Some((x, y)) = prev { m.quad(x, y, b, a); } prev = Some((a, b)); } } m }
pub fn cattail(seed: u64) -> Mesh { let mut m = grass(seed, 12, 1.45, 2.3, [0.040, 0.066, 0.020], [0.115, 0.125, 0.042]); let mut r = Rng::new(seed + 9);
    for _ in 0..3 { let b = vec3(r.n() * 0.09, 0.0, r.n() * 0.09); let h = r.r(1.2, 1.7); let l = vec3(r.n() * 0.10, 0.0, r.n() * 0.10); let path: Vec<Vec3> = (0..9).map(|k| { let t = k as f32 / 8.0; b + Vec3::Y * h * t + l * t * t }).collect(); m.tube(&path, |_| Vec2::splat(0.0035), 6, &mat([0.12, 0.13, 0.05], 0.7, 0.0, 0.0, 0.2), false);
        let e = path[7]; let d = (path[8] - path[7]).normalize(); let c: Vec<Vec3> = (0..8).map(|k| e + d * (0.17 * (k as f32 / 7.0) - 0.06)).collect(); let (l, w) = (r.r(0.75, 1.1), r.r(0.0085, 0.0115)); let c: Vec<Vec3> = (0..17).map(|k| c[0] + (c[7] - c[0]) * (k as f32 / 16.0 * l)).collect(); let sd = r.r(0.0, 9.0); m.tube(&c, |t| Vec2::splat(w * (1.0 - (t * 2.0 - 1.0).abs().powf(7.0)).powf(0.55) * (1.0 + 0.10 * noise2(t * 9.0 + sd, sd))), 12, &mat([0.052, 0.030, 0.017], 0.98, 0.0, 0.0, 0.0), true); } m }
/// 遠山三層：近的是林坡，中間是長滿樹的山，最遠是岩峰。太陽那一側壓低，才不會擋住日出
pub fn hill(ring: usize, a: f32, t: f32) -> Vec3 {
    let (r0, dr, hh, fr) = [(205.0, 130.0, 34.0, 0.012), (380.0, 280.0, 120.0, 0.0062), (850.0, 700.0, 290.0, 0.0014)][ring]; let r = r0 + dr * t; let (x, z) = (a.cos() * r, a.sin() * r - 55.0);
    let sun = super::sun_dir(); let e = (vec2(x, z).normalize() - vec2(sun.x, sun.z).normalize()).length(); let low = lerp([0.50, 0.36, 0.20][ring], 1.0, smooth(0.06, 0.34, e));
    if ring == 2 { // 圓緩的山體決定輪廓，山體越高細脊越明顯；尖脊直接相交會長成一根根角
        let q = vec2(x, z) * fr + 27.4; let q = q + vec2(noise2(q.x * 0.9 + 5.0, q.y * 0.9), noise2(q.x * 0.9, q.y * 0.9 + 9.0)) * 0.45; let b = (0.52 + 0.75 * noise2(q.x, q.y) + 0.34 * noise2(q.x * 2.1 + 3.0, q.y * 2.1)).max(0.0).powf(1.15);
        let (mut p, mut s, mut w) = (q * 3.1 + 11.0, 0.0, 0.34); for _ in 0..7 { let v = noise2(p.x, p.y); s += w * (1.0 - 1.5 * (v * v + 0.003).sqrt()); p = vec2(1.6 * p.x - 1.2 * p.y, 1.2 * p.x + 1.6 * p.y) + 3.1; w *= 0.52; }
        return vec3(x, -2.0 + hh * low * smooth(-0.1, 0.80, t) * (0.12 + b * (0.62 + 0.60 * s)), z); }
    let (mut q, mut s, mut w) = (vec2(x, z) * fr + ring as f32 * 13.7, 0.0, 0.5); for _ in 0..8 { let v = noise2(q.x, q.y); let n = 1.03 - (v * v + 0.004).sqrt(); s += w * n * n; q = vec2(1.6 * q.x - 1.2 * q.y, 1.2 * q.x + 1.6 * q.y) + 3.1; w *= [0.5, 0.46][ring]; }
    let big = 0.62 + 0.55 * noise2(x * fr * 0.45 + 40.0, z * fr * 0.45); vec3(x, -2.0 + hh * low * t.powf(0.85) * (0.10 + 1.05 * s * big.max(0.15)), z)
}
pub fn hills() -> Mesh { let mut m = Mesh::default();
    for ring in 0..3usize { let n = [500u32, 700, 1500][ring]; let base = m.v.len() as u32; let rows = [30u32, 36, 80][ring];
        for k in 0..=rows { let t = k as f32 / rows as f32; for j in 0..=n { let a = (j % n) as f32 / n as f32 * std::f32::consts::TAU; let p = hill(ring, a, t); let g = fbm2(p.x * 0.03, p.z * 0.03, 4); let rock = if ring == 2 { smooth(0.10, 0.42, p.y / 330.0 + 0.25 * g) } else { 0.0 };
            let col = std::array::from_fn(|i| lerp(lerp([0.022, 0.030, 0.014][i], [0.055, 0.055, 0.026][i], (0.35 + g).clamp(0.0, 1.0)), [0.135, 0.112, 0.100][i] * (1.0 + 0.6 * g), rock)); m.vert(p, Vec3::Y, vec2(0.0, 0.0), &mat(col, 0.95, 0.0, 0.0, 0.0), 0.0); } }
        let w = n + 1; for k in 0..rows { for j in 0..n { let a = base + k * w + j; m.quad(a, a + 1, a + w + 1, a + w); } } } m.smooth(); m }

// ---- 釣具（單位公尺） ----
/// 餌的立體眼：一顆球，依離外側軸的角度上色（瞳孔、銀黃虹膜、深色外圈）
pub fn lure_eye(m: &mut Mesh, c: Vec3, r: f32) { for s in [-1.0f32, 1.0] { let b = m.v.len(); let c = vec3(c.x * s, c.y, c.z); m.sphere(c, vec3(r * 0.8, r, r), 56, &mat([0.70, 0.62, 0.35], 0.12, 0.0, 1.0, 0.0), |_| 1.0);
    for v in &mut m.v[b..] { let d = (Vec3::from(v.p) - c) / r; let q = vec2(d.y, d.z).length() + if d.x * s < 0.0 { 2.0 } else { 0.0 }; let (p, e) = (smooth(0.47, 0.52, q), smooth(0.82, 0.88, q)); let k = 0.75 + 0.35 * (d.y.atan2(d.z) * 11.0).sin().abs() * smooth(0.5, 0.8, q); for (i, (a, z)) in [(0.72, 0.030), (0.60, 0.028), (0.30, 0.024)].into_iter().enumerate() { v.col[i] = lerp(lerp(0.004, a * k, p), z, e).sqrt(); } } } }
pub fn treble(m: &mut Mesh, at: Vec3) { let st = mat([0.16, 0.16, 0.17], 0.3, 1.0, 0.3, 0.0);
    m.tube(&[at + Vec3::Y * 0.002, at - Vec3::Y * 0.010], |_| Vec2::splat(0.00055), 6, &st, true);
    for k in 0..3 { let a = k as f32 * 2.094 + 0.5; let d = vec3(a.cos(), 0.0, a.sin()); let p: Vec<Vec3> = (0..12).map(|i| { let t = i as f32 / 11.0; let q = t * 3.6; at - Vec3::Y * 0.010 + d * (0.0042 * (1.0 - q.cos())) - Vec3::Y * 0.0045 * q.sin() + if q > 3.14 { d * (3.14 - q) * 0.001 + Vec3::Y * (q - 3.14) * 0.003 } else { Vec3::ZERO } }).collect(); m.tube(&p, |t| Vec2::splat(0.00050 * (1.0 - 0.8 * smooth(0.85, 1.0, t))), 6, &st, false); } }
