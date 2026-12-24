//! 植被：程式畫出的枝葉貼圖（帶透明通道），以及用枝葉片組成的樹、灌木與遠山林木。
//! 枝葉片的 uv.x 存 10 + 2×貼圖格 + u；同一批裡 uv.x < 9.5 的是樹皮。材質的「清漆」欄存這一片的遮蔽。
use super::mesh::*;
use crate::math::*;

pub const SZ: usize = 1024; const T: usize = 512; const PI: f32 = std::f32::consts::PI;
/// 一格枝葉圖：葉面傾斜 x、y、明暗、不透明度
struct Tile(Vec<[f32; 4]>);
impl Tile {
    fn new() -> Self { Tile(vec![[0.0, 0.0, 0.5, 0.0]; T * T]) }
    /// 畫一片葉子（或針葉、枝條）：b 起點、d 方向、長、半寬，單位是整格
    fn leaf(&mut self, b: Vec2, d: Vec2, len: f32, wid: f32, br: f32, tilt: Vec2, blade: bool) {
        let s = vec2(-d.y, d.x); let e = b + d * len; let m = wid + 0.004; let lim = |v: f32| (v * T as f32).clamp(6.0, T as f32 - 7.0) as usize; let (x0, x1, y0, y1) = (lim(b.x.min(e.x) - m), lim(b.x.max(e.x) + m), lim(b.y.min(e.y) - m), lim(b.y.max(e.y) + m));
        for y in y0..=y1 { for x in x0..=x1 { let q = vec2(x as f32 + 0.5, y as f32 + 0.5) / T as f32 - b; let t = q.dot(d) / len; let c = q.dot(s); if !(0.0..=1.0).contains(&t) { continue; }
            let w = if blade { wid * (t.powf(0.72) * PI).sin().max(0.0).powf(0.85) } else { wid * (1.0 - 0.6 * t) }; let a = ((w - c.abs()) * T as f32 + 0.5).clamp(0.0, 1.0); if a <= 0.0 { continue; }
            let f = (c / w.max(1e-4)).clamp(-1.0, 1.0); let v = if blade { br * (0.82 + 0.25 * t) * (1.0 + 0.22 * smooth(0.16, 0.0, f.abs())) * (1.0 + 0.10 * f) } else { br }; let v = if blade { v.max(0.36) } else { v }; let n = tilt + s * f * if blade { 0.45 } else { 0.8 };
            let p = &mut self.0[y * T + x]; let new = [n.x, n.y, v, 1.0]; for i in 0..3 { p[i] = lerp(p[i], new[i], a); } p[3] = p[3].max(a); } }
    }
    fn stem(&mut self, a: Vec2, b: Vec2, w: f32, br: f32) { let d = b - a; self.leaf(a, d.normalize(), d.length(), w, br, Vec2::ZERO, false); }
}
fn rot(a: f32) -> Vec2 { vec2(a.sin(), a.cos()) } // 0 朝上
/// 四格：0 闊葉枝、1 針葉枝、2 遠看的針葉樹、3 遠看的闊葉樹
fn tiles() -> [Tile; 4] {
    let mut r = Rng::new(511); let mut t = [Tile::new(), Tile::new(), Tile::new(), Tile::new()];
    { let k = &mut t[0]; let mut tw = vec![(vec2(0.5, 0.0), vec2(0.52, 0.80))]; for i in 0..15 { let u = 0.08 + 0.050 * i as f32; let a = vec2(0.5 + 0.02 * u, u); let l = (0.40 - 0.22 * u) * r.r(0.45, 1.22); tw.push((a, a + rot((if r.f() < 0.5 { 1.0 } else { -1.0 }) * r.r(0.30, 1.45)) * l)); }
        for (a, b) in &tw { k.stem(*a, *b, 0.0045, 0.20); }
        let mut lv = vec![]; for (a, b) in &tw { let l = a.distance(*b); let n = (l / 0.021) as usize; let d = (*b - *a).normalize(); let an = d.x.atan2(d.y); for i in 0..n { let u = (i as f32 + 0.8) / n as f32; if u < 0.16 { continue; } let s = if i % 2 == 0 { 1.0 } else { -1.0 }; lv.push((*a + (*b - *a) * u, an + s * r.r(0.15, 1.60) * (1.15 - 0.5 * u), r.r(0.046, 0.078))); } lv.push((*b, an, 0.07)); }
        for i in (1..lv.len()).rev() { let j = (r.f() * (i + 1) as f32) as usize; lv.swap(i, j); }
        for (i, (p, a, l)) in lv.iter().enumerate() { let q = i as f32 / lv.len() as f32; let br = lerp(0.24, 0.86, q.powf(1.3)) * r.r(0.82, 1.18); let ti = vec2(r.n(), r.n()) * 0.45; k.leaf(*p, rot(*a), *l, l * r.r(0.23, 0.31), br, ti, true); } }
    { let k = &mut t[1]; let needles = |k: &mut Tile, r: &mut Rng, a: Vec2, b: Vec2, nl: f32, br: f32| { let l = a.distance(b); let d = (b - a).normalize(); let an = d.x.atan2(d.y); let n = (l / 0.0058) as usize; for i in 0..n { let u = i as f32 / n as f32; for s in [-1.0f32, 1.0] { let p = a + (b - a) * u; k.leaf(p, rot(an + s * r.r(0.45, 0.95)), nl * r.r(0.7, 1.1) * (1.0 - 0.45 * u.powi(4)), 0.0036, br * r.r(0.65, 1.2) * (0.75 + 0.45 * u), vec2(r.n(), r.n()) * 0.4 + vec2(s * 0.3, 0.0), true); } } };
        let mut tw = vec![]; for i in 0..34 { let u = 0.05 + 0.0275 * i as f32; let s = if i % 2 == 0 { 1.0 } else { -1.0 }; let l = (0.47 * (1.0 - u).powf(0.75) * smooth(-0.10, 0.22, u) + 0.03) * r.r(0.75, 1.08); let a = vec2(0.5, u); tw.push((a, a + rot(s * r.r(0.78, 1.02)) * l)); }
        for (a, b) in &tw { let (a, b) = (*a, *b); k.stem(a, b, 0.0035, 0.22); let l = a.distance(b); if l > 0.16 { let d = (b - a).normalize(); let an = d.x.atan2(d.y); for j in 0..4 { let u = 0.30 + 0.17 * j as f32; let p = a + (b - a) * u; let q = p + rot(an + if j % 2 == 0 { 0.7 } else { -0.7 }) * l * 0.30 * (1.2 - u); needles(k, &mut r, p, q, 0.019, 0.40); } } let v = r.r(0.42, 0.80); needles(k, &mut r, a, b, 0.024, v); }
        k.stem(vec2(0.5, 0.0), vec2(0.5, 0.96), 0.006, 0.20); needles(k, &mut r, vec2(0.5, 0.05), vec2(0.5, 0.97), 0.028, 0.58); }
    { let k = &mut t[2]; k.stem(vec2(0.5, 0.0), vec2(0.5, 0.95), 0.011, 0.20); for i in 0..340 { let u = 0.05 + 0.93 * (i as f32 + r.f()) / 340.0; let l = (0.34 * (1.0 - u).powf(0.80) + 0.012) * r.r(0.45, 1.12); let s = if r.f() < 0.5 { 1.0 } else { -1.0 }; let dr = vec2(s, lerp(-0.42, 0.25, u)).normalize(); let face = r.f(); let b = vec2(0.5, u); let br = lerp(0.34, 0.62, face) * (0.75 + 0.35 * u); k.leaf(b, dr, l * lerp(1.0, 0.55, face), 0.013, br, vec2(s * 0.5, 0.2), true);
            for j in 0..5 { let q = b + dr * l * (0.25 + 0.17 * j as f32) * lerp(1.0, 0.55, face); k.leaf(q, vec2(s * 0.7, -0.5 + 0.4 * r.n()).normalize(), 0.034 * (1.15 - 0.6 * u), 0.0075, br * r.r(0.75, 1.3), vec2(s * 0.4, 0.3), true); } } }
    { let k = &mut t[3]; k.stem(vec2(0.5, 0.0), vec2(0.5, 0.7), 0.013, 0.20); let lobes: Vec<(Vec2, f32)> = (0..17).map(|i| { let u = (i as f32 + 0.5) / 17.0; let y = 0.24 + 0.60 * u; let w = 0.30 * (PI * (0.18 + 0.78 * u)).sin().powf(0.8); (vec2(0.5 + r.r(-1.0, 1.0) * w, y), r.r(0.085, 0.13)) }).collect();
        for (c, _) in &lobes { k.stem(vec2(0.5, c.y * 0.55), *c, 0.005, 0.20); }
        for (c, l) in &lobes { for _ in 0..170 { let a = r.r(0.0, 6.28); let q = r.f().sqrt(); let o = rot(a) * q; let p = *c + o * *l * vec2(1.05, 0.85); k.leaf(p, rot(r.r(0.0, 6.28)), 0.032, 0.0095, (0.50 + 0.26 * o.y) * r.r(0.75, 1.25), o * 0.8, true); } } }
    t
}
/// 整張圖與縮圖階層。每一階都把不透明度調到與原圖覆蓋率相同，遠看的樹才不會越縮越稀
pub fn atlas() -> Vec<(u32, Vec<u8>)> {
    let ts = tiles(); let mut out = vec![]; let cover = |p: &[[f32; 4]], s: f32| p.iter().filter(|c| c[3] * s > 0.5).count() as f32 / p.len() as f32;
    let mut cur: Vec<(Vec<[f32; 4]>, f32)> = ts.into_iter().map(|t| { let c = cover(&t.0, 1.0); (t.0, c) }).collect(); let mut n = T;
    loop {
        let w = n * 2; let mut img = vec![0u8; w * w * 4];
        for (i, (p, want)) in cur.iter().enumerate() { let (mut lo, mut hi) = (0.5f32, 6.0f32); if n < T { for _ in 0..12 { let m = 0.5 * (lo + hi); if cover(p, m) < *want { lo = m; } else { hi = m; } } } else { hi = 1.0; }
            for y in 0..n { for x in 0..n { let c = p[y * n + x]; let k = (((i / 2) * n + (n - 1 - y)) * w + (i % 2) * n + x) * 4; let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; img[k] = b(0.5 + 0.5 * c[0]); img[k + 1] = b(0.5 + 0.5 * c[1]); img[k + 2] = b(c[2]); img[k + 3] = b(c[3] * hi); } } }
        out.push((w as u32, img)); if n == 1 { out.push((1, vec![128, 128, 128, 128])); break; }
        let h = n / 2; for (p, _) in cur.iter_mut() { let mut q = vec![[0.0f32; 4]; h * h]; for y in 0..h { for x in 0..h { let mut s = [0.0f32; 4]; let mut wt = 0.0; for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let c = p[(2 * y + dy) * n + 2 * x + dx]; let a = c[3] + 0.002; wt += a; for i in 0..3 { s[i] += c[i] * a; } s[3] += c[3] * 0.25; } q[y * h + x] = [s[0] / wt, s[1] / wt, s[2] / wt, s[3]]; } } *p = q; }
        n = h;
    }
    out
}

/// 一片枝葉：b 是枝的根部，d 枝的方向，s 片的寬度方向。n 是整團樹冠的法線，光影才會成團
#[allow(clippy::too_many_arguments)]
fn card(m: &mut Mesh, b: Vec3, d: Vec3, s: Vec3, len: f32, wid: f32, droop: f32, tile: u32, n: Vec3, c: [f32; 3], ao: f32, sway: f32) {
    let u0 = 10.0 + 2.0 * tile as f32; let mut prev = None; let seg = if droop > 0.0 { 3 } else { 1 };
    for k in 0..=seg { let t = k as f32 / seg as f32; let p = b + d * len * t - Vec3::Y * droop * t * t; let g = lerp(0.62, 1.08, t); let mt = mat(c.map(|c| c * g), 0.62, 0.0, ao, 1.0); let q = m.vert(p - s * wid * 0.5, n, vec2(u0 + 0.004, t), &mt, sway * t); let w = m.vert(p + s * wid * 0.5, n, vec2(u0 + 0.996, t), &mt, sway * t); if let Some((x, y)) = prev { m.quad(x, y, w, q); } prev = Some((q, w)); }
}
const BARK: Mat = mat([0.085, 0.070, 0.056], 0.95, 0.0, 0.0, 0.0);
#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Broad, Poplar, Shrub }
/// 樹幹與枝條：貼圖座標的第二軸改成公尺，樹皮的溝才會沿著枝條自己的方向、粗細一致
fn limb(m: &mut Mesh, path: &[Vec3], r: impl Fn(f32) -> Vec2, seg: u32, mat: &Mat, cap: bool) { let b = m.v.len(); m.tube(path, r, seg, mat, cap); let l: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum(); for v in &mut m.v[b..] { v.uv[1] = v.uv[1] * l + (b % 97) as f32 * 0.37; } }
/// 闊葉樹：樹幹分枝到一團團葉叢，每團表面貼枝葉片
pub fn broad(seed: u64, kind: Kind) -> Mesh {
    let mut m = Mesh::default(); let mut r = Rng::new(seed * 77 + 5); let (h, n, lr, cw, per) = match kind { Kind::Broad => (r.r(9.0, 11.5), 17, 1.35f32, r.r(2.7, 3.5), 40), Kind::Poplar => (r.r(13.0, 16.0), 21, 0.95, r.r(0.75, 1.0), 30), Kind::Shrub => (r.r(1.5, 1.9), 8, 0.52, 1.0, 24) };
    let y0 = match kind { Kind::Broad => 0.24, Kind::Poplar => 0.10, Kind::Shrub => 0.16 }; let bend = vec2(r.n(), r.n()) * 0.035 * h; let ph = r.r(0.0, 6.28); let trunk = |t: f32| vec3(bend.x * t * t + 0.02 * h * (t * 5.0 + ph).sin() * t, h * t, bend.y * t * t + 0.015 * h * (t * 4.0 + ph * 2.0).cos() * t);
    let tr = if kind == Kind::Shrub { 0.018 } else { 0.021 * h }; let path: Vec<Vec3> = (0..10).map(|k| trunk(k as f32 / 9.0 * 0.92) - Vec3::Y * if k == 0 { 0.3 } else { 0.0 }).collect(); limb(&mut m, &path, |t| Vec2::splat(tr * ((1.0 - t).powf(0.8) * 0.88 + 0.12 + 0.5 * (-t * 22.0).exp())), if kind == Kind::Shrub { 5 } else { 10 }, &BARK, false);
    let base = [r.r(0.040, 0.056), r.r(0.056, 0.068), r.r(0.020, 0.028)]; let cc = trunk(0.60); let cr = vec3(cw + lr, h * 0.42, cw + lr);
    for i in 0..n { let t = (i as f32 + r.r(0.2, 0.8)) / n as f32; let y = lerp(y0, 0.93, t); let a = i as f32 * 2.4 + r.r(-0.5, 0.5); let w = cw * (PI * (0.20 + 0.74 * t)).sin().max(0.0).powf(0.75) * r.r(0.45, 1.05); let c = trunk(y) + vec3(a.cos() * w, r.r(-0.03, 0.03) * h, a.sin() * w); let l = lr * r.r(0.75, 1.15) * (1.0 - 0.25 * t);
        let f = trunk((y - 0.16).max(0.05)); if kind == Kind::Broad || i % 2 == 0 { let mid = f.lerp(c, 0.55) + Vec3::Y * 0.02 * h; let dl = f.distance(c); let k = |q: f32| vec3((q * 12.9 + a * 7.1).sin(), 0.6 * (q * 9.7 + a * 3.3).sin(), (q * 11.3 + a * 5.7).cos()) * dl * 0.055; // 枝條不是直棍：每一節拐一點，末段往上翹
            limb(&mut m, &[f, f.lerp(mid, 0.35) - Vec3::Y * dl * 0.03 + k(1.0), f.lerp(mid, 0.72) + k(2.0), mid + k(3.0), mid.lerp(c, 0.5) + k(4.0) + Vec3::Y * dl * 0.02, c], |t| Vec2::splat(tr * 0.36 * (1.0 - 0.8 * t)), 5, &BARK, false); }
        let hue = { let l = r.r(0.82, 1.14); [l * r.r(0.92, 1.08), l, l * r.r(0.9, 1.1)] };
        for _ in 0..per { let mut d = r.dir(); if d.y < -0.35 && r.f() < 0.6 { d.y = -d.y; } let q = r.r(0.50, 1.0); let p = c + d * vec3(1.0, 0.78, 1.0) * l * q; let g = (d * 0.65 + r.dir() * 0.75 + Vec3::Y * 0.12).normalize(); let s = g.cross(d + r.dir() * 0.55).normalize_or(g.any_orthonormal_vector()); let len = lr * r.r(0.72, 1.02) * if kind == Kind::Shrub { 1.05 } else { 0.92 };
            let o = (p - cc) / cr; let nn = (d * 0.60 + o.normalize_or(Vec3::Y) * 0.55 + Vec3::Y * 0.12).normalize(); let ao = (0.10 + 0.90 * smooth(0.30, 1.0, o.length())) * (0.34 + 0.66 * smooth(-0.8, 0.7, d.y)) * (0.45 + 0.55 * smooth(0.5, 0.95, q)) * lerp(0.6, 1.0, y); let v = r.r(0.86, 1.14); card(&mut m, p - g * len * 0.5, g, s, len, len * 0.92, 0.0, 0, nn, std::array::from_fn(|i| base[i] * hue[i] * v), ao, 0.5); } }
    m
}
/// 針葉樹：一輪輪下垂的枝。遠樹每枝兩片交錯的針葉片；近樹（near）每枝有細木枝，左右長出七片小枝葉
pub fn conifer(seed: u64, near: bool) -> Mesh {
    let mut m = Mesh::default(); let mut r = Rng::new(seed * 131 + 9); let h = r.r(12.0, 14.0); let path: Vec<Vec3> = (0..9).map(|k| { let t = k as f32 / 8.0; vec3((t * 3.0 + seed as f32).sin() * 0.10 * t, h * t * 0.985 - if k == 0 { 0.3 } else { 0.0 }, (t * 2.3).cos() * 0.08 * t) }).collect(); limb(&mut m, &path, |t| Vec2::splat(0.20 * (1.0 - 0.94 * t) + 0.09 * (-t * 25.0).exp()), 9, &BARK, false);
    let n = 176; let wide = r.r(2.4, 3.0); let base = [r.r(0.027, 0.036), r.r(0.038, 0.046), r.r(0.013, 0.018)];
    for i in 0..n { let t = (i as f32 + r.f()) / n as f32; let y = lerp(0.07, 0.985, t); let a = i as f32 * 2.39996 + r.r(-0.35, 0.35); let l = (wide * (1.0 - t).powf(0.82) + 0.30) * r.r(0.50, 1.12) * smooth(-0.10, 0.10, t); let o = vec3(a.cos(), 0.0, a.sin()); let d = (o + Vec3::Y * lerp(-0.12, 0.85, t.powi(2)) + Vec3::Y * r.r(-0.22, 0.16)).normalize(); let b = path[0].lerp(path[8], y); let sd = o.cross(Vec3::Y);
        let v = r.r(0.80, 1.20); let c = base.map(|c| c * v); let ao = lerp(0.42, 0.95, t.sqrt()) * r.r(0.8, 1.1);
        if near { let dr = l * r.r(0.10, 0.28) * (1.0 - t); let on = |u: f32| b + d * l * u - Vec3::Y * dr * u * u; limb(&mut m, &[on(0.0), on(0.45), on(0.9)], |u| Vec2::splat((0.006 + 0.007 * l) * (1.0 - 0.8 * u)), 4, &BARK, false); let k = if l > 1.4 { 9 } else { 6 };
            for j in 0..k { let u = lerp(0.16, 0.94, j as f32 / (k - 1) as f32); let side = if j == k - 1 { 0.0 } else if j % 2 == 0 { 1.0 } else { -1.0 }; let e = (d * 0.8 + sd * side * r.r(0.55, 1.05) - Vec3::Y * r.r(0.02, 0.42)).normalize(); let ln = (l * lerp(0.46, 0.30, u) * r.r(0.75, 1.15)).max(0.34); let s = e.cross(Vec3::Y + r.dir() * 0.6).normalize(); let nn = (o * 0.55 + Vec3::Y * 0.60 + s * 0.25 + r.dir() * 0.2).normalize(); let q = r.r(0.82, 1.18); card(&mut m, on(u) - e * ln * 0.06, e, s, ln, ln * 0.66, 0.0, 1, nn, c.map(|c| c * q), (ao * lerp(0.45, 1.05, u)).min(1.0), 0.35); } continue; }
        for g in [r.r(0.15, 0.55), -r.r(0.35, 0.9)] { let s = (sd * f32::cos(g) + Vec3::Y * f32::sin(g)).normalize(); let nn = (o * 0.62 + Vec3::Y * 0.55 + s * 0.2).normalize(); card(&mut m, b, d, s, l, l * 0.72 + 0.20, l * r.r(0.08, 0.30) * (1.0 - t), 1, nn, c, ao.min(1.0), 0.35); } }
    for a in [0.0f32, 1.57] { card(&mut m, path[8] - Vec3::Y * 0.9, Vec3::Y, vec3(a.cos(), 0.0, a.sin()), 1.35, 0.42, 0.0, 1, Vec3::Y, base, 0.9, 0.3); }
    m
}
/// 遠山上的樹：兩片交叉的整株剪影，高度 1
pub fn far_tree(con: bool) -> Mesh { let mut m = Mesh::default(); for a in [0.3f32, 1.87] { let s = vec3(a.cos(), 0.0, a.sin()); let c = if con { [0.022, 0.036, 0.020] } else { [0.050, 0.062, 0.020] }; card(&mut m, Vec3::ZERO, Vec3::Y, s, 1.0, if con { 0.62 } else { 0.85 }, 0.0, if con { 2 } else { 3 }, vec3(0.0, 0.9, 0.44).normalize(), c, 0.75, 0.0); } m }
