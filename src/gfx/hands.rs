//! 手套與袖子：用距離場把手指、掌、腕融成一塊，再取等值面。
use super::mesh::*;
use crate::math::*;

/// 控制點內插成密的平滑曲線：直接取最近距離就很順，不必圓滑接合（接合處會鼓起來）
pub fn curve(p: &[Vec3], sub: usize) -> Vec<Vec3> { let n = p.len(); let mut o = vec![]; for k in 0..n - 1 { let g = |i: isize| p[(k as isize + i).clamp(0, n as isize - 1) as usize]; let (a, b, c, d) = (g(-1), g(0), g(1), g(2)); for j in 0..sub { let f = j as f32 / sub as f32; o.push(b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))); } } o.push(p[n - 1]); o }
pub fn smin(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.min(b) - h * h * k * 0.25 }
/// 錐狀膠囊：回傳（距離, 沿線位置）
pub fn cone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> (f32, f32) { let d = b - a; let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0); (p.distance(a + d * t) - lerp(ra, rb, t), t) }
pub fn ellip(p: Vec3, c: Vec3, r: Vec3) -> f32 { let q = (p - c) / r; let k = q.length(); (k - 1.0) * r.min_element() * lerp(1.0, 1.25, (k - 1.0).clamp(0.0, 1.0)) }

/// 表面網（surface nets）：等值面頂點取格內交點平均，法線取梯度
pub fn iso(lo: Vec3, hi: Vec3, c: f32, f: &dyn Fn(Vec3) -> f32) -> (Vec<Vec3>, Vec<Vec3>, Vec<u32>) {
    let n = ((hi - lo) / c).ceil() + Vec3::ONE; let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize); let at = |i: usize, j: usize, k: usize| lo + vec3(i as f32, j as f32, k as f32) * c;
    let mut d = vec![0f32; nx * ny * nz]; const B: usize = 8; // 先看 8 格見方的中心：離表面比半條對角線還遠就整塊略過
    for k0 in (0..nz).step_by(B) { for j0 in (0..ny).step_by(B) { for i0 in (0..nx).step_by(B) { let (i1, j1, k1) = ((i0 + B).min(nx), (j0 + B).min(ny), (k0 + B).min(nz)); let v = f(at(i0, j0, k0) + Vec3::splat(c * (B as f32 - 1.0) * 0.5)); let far = v.abs() > c * B as f32 * 1.15;
        for k in k0..k1 { for j in j0..j1 { let r = (k * ny + j) * nx; if far { d[r + i0..r + i1].fill(v); continue; } let mut i = i0; while i < i1 { let v = f(at(i, j, k)); d[r + i] = v; let skip = ((v.abs() / c * 0.7) as usize).saturating_sub(2).min(i1 - 1 - i); d[r + i + 1..r + i + 1 + skip].fill(v); i += 1 + skip; } } } } } }
    let id = |i: usize, j: usize, k: usize| (k * ny + j) * nx + i; let mut cell = vec![u32::MAX; nx * ny * nz]; let (mut p, mut ix) = (vec![], vec![]);
    for k in 0..nz - 1 { for j in 0..ny - 1 { for i in 0..nx - 1 {
        let co: [f32; 8] = std::array::from_fn(|q| d[id(i + (q & 1), j + (q >> 1 & 1), k + (q >> 2))]); let s = co.iter().filter(|v| **v < 0.0).count(); if s == 0 || s == 8 { continue; }
        let (mut a, mut m) = (Vec3::ZERO, 0.0); for q in 0..8usize { for b in [1usize, 2, 4] { if q & b != 0 { continue; } let (u, v) = (co[q], co[q | b]); if (u < 0.0) == (v < 0.0) { continue; } let t = u / (u - v); let o = |q: usize| vec3((q & 1) as f32, (q >> 1 & 1) as f32, (q >> 2) as f32); a += o(q).lerp(o(q | b), t); m += 1.0; } }
        cell[id(i, j, k)] = p.len() as u32; p.push(at(i, j, k) + a / m * c); } } }
    for k in 1..nz - 1 { for j in 1..ny - 1 { for i in 1..nx - 1 { let v = d[id(i, j, k)] < 0.0; for (e, o) in [(id(i + 1, j, k), [(0, 1, 1), (0, 0, 1), (0, 0, 0), (0, 1, 0)]), (id(i, j + 1, k), [(1, 0, 1), (1, 0, 0), (0, 0, 0), (0, 0, 1)]), (id(i, j, k + 1), [(1, 1, 0), (0, 1, 0), (0, 0, 0), (1, 0, 0)])] { if (d[e] < 0.0) == v { continue; }
        let q: [u32; 4] = std::array::from_fn(|z| cell[id(i - o[z].0, j - o[z].1, k - o[z].2)]); if q.contains(&u32::MAX) { continue; } ix.extend([q[0], q[1], q[2], q[0], q[2], q[3]]); } } } }
    let e = c * 0.75; const T: [Vec3; 4] = [vec3(1.0, -1.0, -1.0), vec3(-1.0, -1.0, 1.0), vec3(-1.0, 1.0, -1.0), vec3(1.0, 1.0, 1.0)]; let nn = p.iter().map(|q: &Vec3| T.iter().map(|t| *t * f(*q + *t * e)).sum::<Vec3>().normalize_or(Vec3::Y)).collect(); (p, nn, ix) // 法線用四面體差分，比中央差分少算兩次
}
const LEATHER: Mat = mat([0.0245, 0.0315, 0.0410], 0.80, 0.0, NAP, 0.0);
/// 清漆欄給負值：絨面布料反光弱，留下幾成鏡面反射由這裡扣
const NAP: f32 = -0.55;
const PANEL: Mat = mat([0.0560, 0.0660, 0.0670], 0.88, 0.0, NAP, 0.0);
const CUFF: Mat = mat([0.0260, 0.0340, 0.0450], 0.80, 0.0, NAP, 0.0);
const STRAP: Mat = mat([0.0170, 0.0220, 0.0300], 0.74, 0.0, NAP, 0.0);
const SLEEVE: Mat = mat([0.0480, 0.0590, 0.0535], 0.84, 0.0, -0.45, 0.0);
const TRIM: Mat = mat([0.0330, 0.0340, 0.0220], 0.85, 0.0, 0.0, 0.0);

/// 拇指粗細：掌根粗、第一節收細、指節略寬、指腹再收到指尖
fn thumb_r(u: f32) -> f32 { crate::math::curve(&[0.0140, 0.0128, 0.0108, 0.0092, 0.0084, 0.0083, 0.0091, 0.0086, 0.0082, 0.0075, 0.0056], u) }
/// 托魚的手：掌心朝 +Y，手指朝 -Z 並往上勾到魚的另一側，拇指在外側貼著魚身近側。s=1 拇指在 -X
pub fn cradle(s: f32) -> Mesh {
    let mut fingers: Vec<(Vec<Vec3>, f32, f32)> = vec![];
    for f in 0..4 { let x = (f as f32 - 1.45) * 0.0172; let l = [0.92, 1.0, 0.96, 0.80][f]; let sp = (f as f32 - 1.5) * 0.004; fingers.push((vec![vec3(x * 0.92, -0.007, -0.058), vec3(x + sp, -0.005, -0.088), vec3(x + sp * 2.0, 0.011 * l, -0.088 - 0.022 * l), vec3(x + sp * 2.4, 0.033 * l, -0.088 - 0.017 * l), vec3(x + sp * 2.4, 0.049 * l, -0.088 + 0.002 * l)], 0.0094, 0.0074)); }
    // 拇指：從掌根斜著往外伸，過了掌指關節才往上折，指節處再轉直貼住魚身
    fingers.push((curve(&[vec3(-0.010, -0.011, 0.012), vec3(-0.0345, -0.0035, 0.0065), vec3(-0.0440, 0.0110, 0.0050), vec3(-0.0510, 0.0275, 0.0025), vec3(-0.0518, 0.0430, -0.0045), vec3(-0.0500, 0.0590, -0.0120)], 3), 0.0140, 0.0080)); let nt = fingers[4].0.len() - 1;
    let sd = |p: Vec3| { let q = vec3(p.x * s, p.y, p.z); let mut d = ellip(q, vec3(0.002, -0.010, -0.044), vec3(0.0360, 0.0140, 0.048)); d = smin(d, ellip(q, vec3(-0.016, -0.007, -0.006), vec3(0.0195, 0.0155, 0.031)), 0.016); d = smin(d, ellip(q, vec3(0.019, -0.008, -0.012), vec3(0.0160, 0.0138, 0.030)), 0.014);
        let w = { let c = vec2(q.x / 1.30, q.y + 0.010 + 0.10 * (q.z - 0.02).max(0.0)); c.length() - 0.0208 - 0.0030 * smooth(0.0, 0.06, q.z) }; d = smin(d, w.max(-0.012 - q.z).max(q.z - 0.075), 0.018); let mut tu = (9.0f32, 0.0f32);
        for (path, r0, r1) in &fingers { let n = path.len() - 1; let mut fd = 9.0f32; for i in 0..n { let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32); let ra = |u: f32| if n > 5 { thumb_r(u) } else { lerp(*r0, *r1, u) }; let (e, t) = cone(q, path[i], path[i + 1], ra(a), ra(b)); if n > 5 && e < tu.0 { tu = (e, a + (b - a) * t); } let crease = if i > 0 && n < 6 { 0.0009 * (-((t - 0.06) / 0.10).powi(2)).exp() } else { 0.0 }; fd = smin(fd, e + crease, 0.0035); } d = smin(d, fd, if n > 5 { 0.0125 } else { 0.0065 }); }
        // 皺褶：指節彎折處幾道橫紋、虎口被拉開的放射褶、掌面的橫向摺痕
        let fold = if d.abs() < 0.003 { let nz = noise3(q * 160.0); let mut c = 0.0; if tu.0 < 0.004 { for (u, wd, a) in [(0.545, 0.010, 0.45), (0.585, 0.011, 0.9), (0.622, 0.010, 0.7), (0.29, 0.013, 0.8), (0.335, 0.011, 0.5)] { let z = (tu.1 - u - 0.020 * nz - 0.25 * (q.z + 0.002)) / wd; c += a * (-z * z).exp(); } c *= 0.55 + 0.9 * (nz + 0.5).clamp(0.0, 1.0); }
            let r = q - vec3(-0.030, 0.006, -0.018); let l = r.length(); let web = (-((l - 0.014) / 0.008).powi(2)).exp() * (r.y.atan2(r.x + 0.4 * r.z) * 9.0 + 5.0 * nz).sin() * 0.55; let v = noise3(vec3(q.x * 30.0, q.y * 30.0, q.z * 105.0) + 3.0); let palm = (1.0 - (v * 3.2).abs().min(1.0)).powi(2) * smooth(0.012, -0.004, q.z) * smooth(-0.030, -0.012, q.x);
            0.00058 * c + 0.00050 * web + 0.00055 * palm } else { 0.0 };
        // 護腕鬆緊帶與魔鬼氈
        let band = 0.0024 * smooth(0.024, 0.027, q.z) * smooth(0.0705, 0.0675, q.z); let ang = (q.y + 0.012).atan2(q.x); let strap = 0.0019 * smooth(0.034, 0.0355, q.z) * smooth(0.0575, 0.056, q.z) * smooth(-0.35, -0.28, ang) * smooth(2.45, 2.38, ang);
        let wr = 0.0006 * (q.z * 300.0 + 2.0 * (q.x * 50.0).sin()).sin() * smooth(0.010, 0.016, q.z) * smooth(0.024, 0.019, q.z); d + fold - band - strap - wr };
    let (p, n, ix) = iso(vec3(-0.074, -0.050, -0.132), vec3(0.070, 0.074, 0.080), 0.0010, &sd); let mut m = Mesh::default();
    for (p, n) in p.iter().zip(&n) { let q = vec3(p.x * s, p.y, p.z); let ang = (q.y + 0.012).atan2(q.x); let inb = q.z > 0.0255 && q.z < 0.0695 && q.y < 0.030; let ins = inb && q.z > 0.0347 && q.z < 0.0568 && ang > -0.32 && ang < 2.42; let mut seam = -9.0f32; let t = if ins { let (a, b) = (q.z - 0.0370, q.z - 0.0545); seam = a.min(-b) * 1000.0; // 縫線之間為正、之外為負，內插時才不會多出假線
            STRAP } else if inb { CUFF } else { // 虎口一片布料，邊緣車線
            let th = &fingers[4].0; let mut b = (9.0f32, 0.0f32); for i in 0..nt { let (e, t) = cone(q, th[i], th[i + 1], 0.011, 0.011); if e < b.0 { b = (e, (i as f32 + t) / nt as f32); } } let w = b.1 + 1.6 * (q.z - 0.004); let near = b.0 < 0.0075 && q.x < -0.012; if near { let (a, c) = ((w - 0.31) * 105.0, (w - 0.52) * 105.0); seam = a.min(-c); } if near && w < 0.31 { PANEL } else { LEATHER } };
        m.vert(*p, *n, vec2(if inb || t.r > 0.79 { 1.0 } else { 0.0 }, seam), &t, 0.0); }
    m.i = ix; sleeve(&mut m, &|t| { let t = t * 2.10; let (a, b) = (t.min(1.2), (t - 1.2).max(0.0)); // 過了手肘就往上接到肩膀，伸手撈魚時才看不到斷口
        vec3(-s * (0.050 * a * a + 0.012 * a + 0.090 * b), -0.014 - 0.060 * a - 0.170 * a * a - 0.468 * b + 0.42 * b * b, 0.060 + 0.330 * t) }, 0.0325, 0.0854, 0.0); m
}
/// 外套袖子：袖口一圈車線的滾邊，布料在手腕上方一褶壓一褶，往手肘漸寬；一條包邊沿著手臂走
pub fn sleeve(m: &mut Mesh, path: &dyn Fn(f32) -> Vec3, r0: f32, r1: f32, seed: f32) {
    use std::f32::consts::TAU; let len = (0..20).map(|i| (path((i + 1) as f32 / 20.0) - path(i as f32 / 20.0)).length()).sum::<f32>(); let (nk, na) = (((len * 340.0) as u32).clamp(300, 420), 132u32);
    let fr = |t: f32| { let c = path(t); let d = (path(t + 0.004) - path(t - 0.004)).normalize(); let x = Vec3::Y.cross(d).normalize_or(Vec3::X); (c, x, d.cross(x)) };
    let pt = |t: f32, a: f32| { let (c, x, y) = fr(t.max(0.0)); let (sa, ca) = a.sin_cos(); let s = t.max(0.0) * len; let bunch = 0.50 + 0.50 * smooth(0.20, 0.05, s); let on = smooth(0.016, 0.040, s);
        // 一褶一褶：靠手腕那側陡、往手肘那側緩，布像往前擠著疊上去；袖口後面兩三道幾乎繞滿，再往後每褶只繞半圈多
        let ph = s / 0.036 + 1.6 * noise2(s * 17.0 + seed, ca * 0.9 + 3.0) * smooth(0.05, 0.12, s) + 0.45 * (a + seed * 1.7).sin() + 0.30 * (a * 2.0 + 1.1 + seed).sin() + lerp(1.0, 0.62, smooth(0.105, 0.065, s)) * noise2(ca * 1.2 + seed * 3.1 + s * 6.0, sa * 1.2 + s * 19.0); let k = ph.floor(); let u = ph - k; let h = |z: f32| { let v = ((k * 12.99 + z + seed * 7.7).sin() * 43758.547).fract(); v.abs() };
        let arc = smooth(-0.75, 0.55, (a - h(1.0) * TAU).cos()); let wr = smooth(0.105, 0.065, s); let arc = arc.max(0.95 * wr); let roll = smooth(0.02, 0.17, u) * (1.0 - smooth(0.22, 1.02, u)); let fold = roll * lerp(0.0125 * smooth(0.30, 0.85, h(5.0)), 0.0055 + 0.0060 * h(5.0), wr) * arc * bunch * on;
        // 斜向的拉扯細褶
        let w = noise2(ca * 1.5 + s * 15.0 + seed, sa * 1.5 + s * 9.0 + 5.0); let fine = (1.0 - (w * 2.0).abs().min(1.0)).powi(3) * 0.0022 * on; let sag = 0.0110 * smooth(0.03, 0.16, s) * (-sa).max(0.0);
        let mut r = lerp(r0, r1, t.powf(0.8)) + 0.0050 * smooth(0.012, 0.045, s) + fold + fine + sag + 0.0030 * noise2(ca * 2.1 + 9.0, sa * 2.1 + s * 12.0) * on; r += 0.0016 * smooth(0.0002, 0.0016, s) * smooth(0.0175, 0.0160, s); if t <= 0.0 { r -= 0.006; } c + (x * ca * 1.08 + y * sa * 0.96) * r };
    let nrm = |t: f32, a: f32| { let t = t.max(0.001); let e = 0.0011 / len; let n = (pt(t + e, a) - pt((t - e).max(0.0002), a)).cross(pt(t, a + 0.02) - pt(t, a - 0.02)).normalize_or(Vec3::Y); if n.dot(pt(t, a) - fr(t).0) < 0.0 { -n } else { n } };
    let base = m.v.len() as u32; for k in 0..=nk { let t = if k == 0 { -0.01 } else { ((k - 1) as f32 / (nk - 1) as f32).powf(1.35) }; for j in 0..=na { let a = j as f32 / na as f32 * TAU; let n = nrm(t, a); let mut mt = if t * len < 0.0032 { TRIM } else { SLEEVE }; let hr = |t: f32| (pt(t.clamp(0.0, 1.0), a) - fr(t.clamp(0.0, 1.0)).0).length(); if t * len > 0.020 { let e = 0.008 / len; let o = 0.42 + 0.58 * smooth(-0.0026, 0.0006, hr(t) - 0.5 * (hr(t - e) + hr(t + e))); mt.c = mt.c.map(|c| c * o); } m.vert(pt(t, a), n, vec2(2.0 + j as f32 / na as f32 * 0.98, t.max(0.0) * len * 3.0), &mt, 0.0); } }
    for k in 0..nk { for j in 0..na { let a = base + k * (na + 1) + j; m.i.extend([a, a + 1, a + na + 2, a, a + na + 2, a + na + 1]); } }
    let a0 = 1.57 + 0.85 * if path(1.0).x > path(0.0).x { -1.0 } else { 1.0 }; let q: Vec<Vec3> = (0..170).map(|i| { let t = (0.0175 + (len - 0.02) * i as f32 / 169.0) / len; pt(t, a0) + nrm(t, a0) * 0.0004 }).collect(); m.tube(&q, |_| Vec2::splat(0.00135), 7, &STRAP, false); for v in &mut m.v[(base + (nk + 1) * (na + 1)) as usize..] { v.uv = [1.0, -9.0]; }
}

/// 握東西的手：四指各四個關節點（掌指、近端、遠端、指尖），拇指四點，手腕位置、往手肘的方向、手背朝外的方向
pub struct Glove { pub f: [[Vec3; 4]; 4], pub th: [Vec3; 4], pub w: Vec3, pub dir: Vec3, pub back: Vec3 }
const DARK: Mat = mat([0.0285, 0.0350, 0.0435], 0.66, 0.0, -0.45, 0.0);
const GREY: Mat = mat([0.0660, 0.0745, 0.0660], 0.88, 0.0, NAP, 0.0);
const BAND: Mat = mat([0.0270, 0.0320, 0.0390], 0.80, 0.0, NAP, 0.0);
const TAB: Mat = mat([0.0180, 0.0215, 0.0270], 0.74, 0.0, NAP, 0.0);
/// 手指粗細：u 是 0～3（每節一單位）。指節略寬、節與節之間收細、指尖再收
fn finger_r(u: f32) -> f32 { crate::math::curve(&[0.0100, 0.0091, 0.0087, 0.0093, 0.0083, 0.0087, 0.0081, 0.0066], u / 3.0) }
/// 拇指從腕掌關節起算
fn thumb_g(u: f32) -> f32 { crate::math::curve(&[0.0150, 0.0132, 0.0112, 0.0104, 0.0094, 0.0101, 0.0094, 0.0072], u / 3.0) }
/// 一根手指：回傳（距離, 沿線位置 0～3, 最近點）
fn digit(q: Vec3, p: &[Vec3; 4], r: &dyn Fn(f32) -> f32) -> (f32, f32, Vec3) {
    let mut o = (9.0f32, 0.0f32, p[0]); let mut d = 9.0f32;
    for i in 0..6 { let (u0, u1) = (i as f32 * 0.5, (i + 1) as f32 * 0.5); let at = |u: f32| { let k = (u as usize).min(2); p[k].lerp(p[k + 1], u - k as f32) }; let (a, b) = (at(u0), at(u1)); let (e, t) = cone(q, a, b, r(u0), r(u1)); if e < o.0 { o = (e, lerp(u0, u1, t), a.lerp(b, t)); } d = smin(d, e, 0.0022); } o.0 = d; o }
pub fn glove(g: &Glove, cell: f32) -> Mesh {
    // 每根手指的包圍球：離得遠就不必逐節算距離
    let ball: [(Vec3, f32); 5] = std::array::from_fn(|i| { let p = if i < 4 { &g.f[i] } else { &g.th }; let c = (p[0] + p[1] + p[2] + p[3]) * 0.25; (c, p.iter().map(|q| q.distance(c)).fold(0.0, f32::max) + 0.0155) });
    let dir = g.dir.normalize(); let back = (g.back - dir * dir.dot(g.back)).normalize(); let mut side = back.cross(dir); if side.dot(g.f[0][0] - g.f[3][0]) < 0.0 { side = -side; } // side 朝拇指那邊
    let sz = [0.97f32, 1.0, 0.96, 0.87]; let w = g.w; let heel: [Vec3; 4] = std::array::from_fn(|i| w + side * (0.0135 - 0.0090 * i as f32) - dir * 0.004);
    // 每根手指彎曲面的法線：分出手背側與手掌側
    let ax: [Vec3; 5] = std::array::from_fn(|i| { let p = if i < 4 { &g.f[i] } else { &g.th }; (p[1] - p[0]).cross(p[3] - p[1]).normalize_or(side) });
    let info = |q: Vec3| { let mut b = (9.0f32, 0.0f32, Vec3::ZERO, 0usize); for i in 0..5 { if q.distance(ball[i].0) - ball[i].1 > b.0.min(0.004) { continue; } let e = if i < 4 { let s = sz[i]; digit(q, &g.f[i], &|u| finger_r(u) * s) } else { digit(q, &g.th, &thumb_g) }; if e.0 < b.0 { b = (e.0, e.1, e.2, i); } } b };
    // 手指上一點朝手背的程度（-1～1）
    let dorsal = |q: Vec3, u: f32, c: Vec3, i: usize| { let p = if i < 4 { &g.f[i] } else { &g.th }; let k = (u as usize).min(2); let t = (p[k + 1] - p[k]).normalize(); let mut n = t.cross(ax[i]); let bend = (p[0] + p[3]) * 0.5 - (p[1] + p[2]) * 0.5; if n.dot(bend) > 0.0 { n = -n; } let r = q - c; let r = (r - t * r.dot(t)).normalize_or(n); r.dot(n) };
    let sd = |q: Vec3| {
        let mut f = 9.0f32; let mut near = (9.0f32, 0.0f32, Vec3::ZERO, 0usize); for i in 0..4 { let lb = q.distance(ball[i].0) - ball[i].1; if lb > 0.012 { f = f.min(lb); continue; } let s = sz[i]; let e = digit(q, &g.f[i], &|u| finger_r(u) * s); f = f.min(e.0); if e.0 < near.0 { near = (e.0, e.1, e.2, i); } }
        // 掌：四根掌骨、掌指關節的突起、小指側的肉、拇指根
        let mut d = 9.0f32; for i in 0..4 { let c = g.f[i][0]; d = smin(d, cone(q, heel[i], c - back * 0.0015, 0.0128, 0.0108).0, 0.012); } d = smin(d, cone(q, heel[3] - back * 0.005 - side * 0.002, g.f[3][0] - back * 0.007, 0.0135, 0.0105).0, 0.010);
        for i in 0..4 { d = smin(d, q.distance(g.f[i][0] + back * 0.0022) - 0.0102 * sz[i], 0.0055); }
        d = smin(d, f, 0.0065); let lb = q.distance(ball[4].0) - ball[4].1; let th = if lb > 0.012 { (lb, 0.0, Vec3::ZERO) } else { digit(q, &g.th, &thumb_g) }; d = smin(d, th.0, 0.0085); if th.0 < near.0 { near = (th.0, th.1, th.2, 4); }
        let v = q - w; let t = v.dot(dir); let (cx, cy) = (v.dot(side), v.dot(back)); let c = vec2(cx / 1.26, cy).length() - 0.0218 - 0.0042 * smooth(0.0, 0.06, t) + 0.0100 * smooth(0.010, -0.030, t); d = smin(d, c.max(-0.034 - t).max(t - 0.080), 0.016);
        if d.abs() > 0.0065 { return d; }
        // 布料的褶：彎曲處內側擠出橫紋，手背側的指節上兩三道淺紋；手掌連到手腕處也有
        let nz = noise3(q * 170.0); let nl = noise3(q * 60.0 + 7.0); let mut fold = 0.0;
        let on = smooth(0.0040, 0.0010, near.0) * smooth(0.25, 0.75, near.1); if on > 0.0 { let (u, i) = (near.1, near.3); let dl = dorsal(q, u, near.2, i); for j in [1.0f32, 2.0] { let len = if j < 1.5 { 0.032 } else { 0.024 }; let s = (u - j) * len; let env = (-(s / 0.0075).powi(2)).exp(); let ph = s / 0.0050 + 1.5 * nz + j * 1.7; let rp = 0.5 + 0.5 * (ph * std::f32::consts::TAU).sin(); fold += on * env * rp * rp * (0.00080 * smooth(0.25, -0.45, dl) + 0.00048 * smooth(0.2, 0.7, dl)) * (0.75 + 0.9 * nl).max(0.1); }
            fold += 0.00070 * on * smooth(0.9, 0.2, dl.abs()) * (1.0 - (noise3(vec3(u * 6.0, dl * 1.6, i as f32 * 5.0) + nz * 0.3) * 2.6).abs()).max(0.0).powi(2); }
        let ridge = |p: Vec3| (1.0 - (noise3(p) * 2.6).abs()).max(0.0).powi(2); let mx = cx * 34.0; let flat = smooth(0.002, 0.008, near.0) * smooth(0.012, -0.004, t);
        fold += 0.00095 * ridge(vec3(mx, cy * 34.0, t * 95.0)) * smooth(-0.030, -0.006, t) * smooth(0.024, 0.012, t); fold += flat * (0.00070 * ridge(vec3(cx * 26.0, cy * 26.0, t * 62.0) + 3.0) + 0.00055 * ridge(vec3(cx * 80.0 + t * 30.0, cy * 40.0, t * 40.0) + 9.0));
        // 護腕的鬆緊帶與束帶
        let ang = cy.atan2(cx); let band = 0.0024 * smooth(0.020, 0.0225, t) * smooth(0.0705, 0.0675, t); let strap = 0.0019 * smooth(0.030, 0.0315, t) * smooth(0.0535, 0.052, t) * smooth(-0.35, -0.28, ang) * smooth(2.45, 2.38, ang);
        let rib = 0.0005 * (t * 1500.0).sin() * smooth(0.055, 0.057, t) * smooth(0.069, 0.067, t); d + fold - band - strap - rib };
    let mut pts: Vec<Vec3> = g.f.iter().flatten().copied().collect(); pts.extend(g.th); pts.extend([w, w + dir * 0.082 + side * 0.036, w + dir * 0.082 - side * 0.036, w + dir * 0.082 + back * 0.028, w + dir * 0.082 - back * 0.028]); let lo = pts.iter().fold(Vec3::splat(9.0), |a, b| a.min(*b)) - 0.019; let hi = pts.iter().fold(Vec3::splat(-9.0), |a, b| a.max(*b)) + 0.019;
    let (p, n, ix) = iso(lo, hi, cell, &sd); let mut m = Mesh::default();
    for (p, n) in p.iter().zip(&n) { let v = *p - w; let t = v.dot(dir); let (cx, cy) = (v.dot(side), v.dot(back)); let ang = cy.atan2(cx); let inb = t > 0.0212 && t < 0.0692; let ins = inb && t > 0.0305 && t < 0.0530 && ang > -0.32 && ang < 2.42; let mut seam = -9.0f32;
        let (mt, u) = if ins { let (a, b) = (t - 0.0330, t - 0.0505); seam = a.min(-b) * 1000.0; (TAB, 1.0) } else if inb { (BAND, 1.0) } else { let e = info(*p); let (u, i) = (e.1, e.3);
            // 手指：手背側深色皮、兩側與指腹灰綠布料，沿著指側車一道線
            let on = e.0 < 0.0022 && (u > 0.30 || i == 4 && u > 0.9); if on { let dl = dorsal(*p, u, e.2, i); let r = if i < 4 { finger_r(u) } else { thumb_g(u) } * 1000.0; let s = (dl - 0.10).clamp(-1.0, 1.0) * r; seam = s; if i < 4 { let a = (u - 1.62) * 24.0; if u > 1.4 && s > 0.6 && a.abs() < s.abs() { seam = a; } } let cap = (2.72 - u) * 20.0; if cap.abs() < seam.abs() && u > 2.5 { seam = cap; } if u > 2.72 { (DARK, 0.0) } else if s < 0.0 || i < 4 && u > 1.62 { (GREY, 1.0) } else { (DARK, 0.0) } }
            else { // 手背三道立體車線從指縫往手腕走；掌心一片灰綠布料
                let bk = n.dot(back); if bk > 0.25 { for k in 0..3 { let a = (g.f[k][0] + g.f[k + 1][0]) * 0.5; let b = heel[k].lerp(heel[k + 1], 0.5); let ab = b - a; let tt = (*p - a).dot(ab) / ab.length_squared(); if tt > 0.06 && tt < 0.72 { let c = a + ab * tt; let s = (*p - c).dot(side) * 1000.0; if s.abs() < seam.abs() { seam = s; } } } } let (mut e, mut low) = (9.0f32, 0.0f32); for k in 0..4 { let (a, b) = (g.f[k][0], heel[k]); let ab = b - a; let c = a + ab * ((*p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.3); let l = p.distance(c); if l < e { e = l; low = (*p - c).dot(back); } } let s = (low + 0.0042) * 1000.0; if s.abs() < seam.abs() { seam = s; } if s < 0.0 { (GREY, 1.0) } else { (DARK, 0.0) } } };
        let seam = if ins || inb { seam } else { (seam * 1.55).clamp(-9.0, 9.0) }; // 指側的車線細一點
        m.vert(*p, *n, vec2(u, seam), &mt, 0.0); }
    m.i = ix; m
}
