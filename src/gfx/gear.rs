//! 釣具與握竿的手。公尺為單位；捲線器零件以腳座為原點：+Z 朝竿尖、-Y 朝下、+X 是釣手左側（手把在這側）。
//! 頂點 uv.x 存表面種類（著色器種類 7）：0 烤漆、1 光面金屬、2 髮絲金屬、3 線杯上的編織線、4 軟木、5 餌身塗裝、6 橡膠、7 羽毛、8 照頂點色。
use super::hands::{Glove, cone, curve, glove, iso, sleeve, smin};
use super::mesh::*;
use crate::math::*;

pub const AXIS_Y: f32 = -0.066; // 線杯軸在腳座下方多少
const PAINT: Mat = mat([0.0100, 0.0145, 0.0255], 0.36, 0.0, 0.30, 0.0);
const SATIN: Mat = mat([0.0190, 0.0215, 0.0270], 0.55, 0.0, 0.0, 0.0);
const CHROME: Mat = mat([0.66, 0.67, 0.69], 0.16, 1.0, 0.0, 0.0);
const GOLD: Mat = mat([0.70, 0.47, 0.19], 0.24, 1.0, 0.0, 0.0);
const BRASS: Mat = mat([0.70, 0.49, 0.29], 0.38, 1.0, 0.0, 0.0);
const RUBBER: Mat = mat([0.0070, 0.0070, 0.0078], 0.80, 0.0, -0.65, 0.0);
const BLACK: Mat = mat([0.0040, 0.0040, 0.0050], 0.60, 0.0, 0.0, 0.0);
const LINE: Mat = mat([0.40, 0.43, 0.42], 0.62, 0.0, 0.0, 0.0);
const CORK: Mat = mat([0.50, 0.325, 0.170], 0.86, 0.0, 0.0, 0.0);

/// 之後加進來的頂點都標成表面種類 c
fn code(m: &mut Mesh, from: usize, c: f32) { for v in &mut m.v[from..] { v.uv[0] = c; } }
/// 車床件：每個轉角前後補點，平面保持平、稜角有一道小圓邊
fn turn(m: &mut Mesh, prof: &[(f32, f32)], seg: u32, mt: Mat, c: f32) {
    let q: Vec<Vec2> = prof.iter().map(|p| vec2(p.0, p.1)).collect(); let mut o = vec![prof[0]];
    for k in 1..q.len() - 1 { let (a, b) = (q[k - 1] - q[k], q[k + 1] - q[k]); let e = 0.00022f32.min(a.length() * 0.3).min(b.length() * 0.3); for p in [q[k] + a.normalize_or(Vec2::X) * e, q[k] + (a.normalize_or(Vec2::X) + b.normalize_or(Vec2::X)) * e * 0.25, q[k] + b.normalize_or(Vec2::X) * e] { o.push((p.x, p.y)); } }
    o.push(prof[prof.len() - 1]); let s = m.v.len(); m.lathe(&o, seg, |_| mt, Vec2::ONE); code(m, s, c);
}
/// 沿 X 擺的車床件
fn turn_x(m: &mut Mesh, prof: &[(f32, f32)], seg: u32, mt: Mat, c: f32, at: Vec3) { let mut t = Mesh::default(); turn(&mut t, prof, seg, mt, c); m.append(&t, Mat4::from_translation(at) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)); }
/// 多邊形板子：poly 是（z, y），轉角半徑 r，從 x0 擠到 x1，外緣倒圓 b
fn plate(m: &mut Mesh, poly: &[(f32, f32)], r: f32, x0: f32, x1: f32, b: f32, mt: Mat, c: f32) {
    let s0 = m.v.len(); let n = poly.len(); let p: Vec<Vec2> = poly.iter().map(|p| vec2(p.0, p.1)).collect(); let area: f32 = (0..n).map(|i| p[i].perp_dot(p[(i + 1) % n])).sum(); let sg = area.signum();
    let mut o: Vec<(Vec2, Vec2)> = vec![]; // 位置、外法線
    for i in 0..n { let (a, q, d) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]); let (u, v) = ((q - a).normalize(), (d - q).normalize()); let nr = |t: Vec2| vec2(t.y, -t.x) * sg; let (n0, n1) = (nr(u), nr(v)); let h = (n0 + n1).normalize(); let c = q - h * (r / h.dot(n0).max(0.3)); for k in 0..=7 { let t = k as f32 / 7.0; let e = n0.lerp(n1, t).normalize(); o.push((c + e * r, e)); } }
    let k = o.len(); let dir = (x1 - x0).signum(); let mut rings = vec![(x0, 0.0, 0.0f32)]; for j in 0..=4 { let a = j as f32 / 4.0 * std::f32::consts::FRAC_PI_2; rings.push((x1 - dir * b * (1.0 - a.sin()), b * (1.0 - a.cos()), a)); }
    let base = m.v.len() as u32; for (x, ins, a) in &rings { for (q, e) in &o { let w = *q - *e * *ins; m.vert(vec3(*x, w.y, w.x), vec3(dir * a.sin(), e.y * a.cos(), e.x * a.cos()), Vec2::ZERO, &mt, 0.0); } }
    for j in 0..rings.len() as u32 - 1 { for i in 0..k as u32 { let i1 = (i + 1) % k as u32; let a = base + j * k as u32; m.quad(a + i, a + i1, a + k as u32 + i1, a + k as u32 + i); } }
    let mid = o.iter().map(|q| q.0).sum::<Vec2>() / k as f32; let ce = m.vert(vec3(x1, mid.y, mid.x), Vec3::X * dir, Vec2::ZERO, &mt, 0.0); let last = base + (rings.len() as u32 - 1) * k as u32; for i in 0..k as u32 { m.i.extend([ce, last + i, last + (i + 1) % k as u32]); } code(m, s0, c);
}
fn solid(m: &mut Mesh, lo: Vec3, hi: Vec3, cell: f32, mt: Mat, c: f32, f: &dyn Fn(Vec3) -> f32) { let (p, n, ix) = iso(lo, hi, cell, f); let b = m.v.len() as u32; for (p, n) in p.iter().zip(&n) { m.vert(*p, *n, vec2(c, 0.0), &mt, 0.0); } m.i.extend(ix.iter().map(|i| i + b)); }
fn rope(q: Vec3, p: &[Vec3], r0: f32, r1: f32) -> f32 { let n = p.len() - 1; let mut d = 9.0f32; for i in 0..n { let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32); d = d.min(cone(q, p[i], p[i + 1], lerp(r0, r1, a), lerp(r0, r1, b)).0); } d }
/// 固定部分：腳座、雙支柱、齒輪箱與兩側的板子
pub fn reel_body() -> Mesh {
    let mut m = Mesh::default(); let a = AXIS_Y; let y = |v: &[(f32, f32)]| v.iter().map(|p| (p.0, p.1 + a)).collect::<Vec<_>>();
    // 腳座與支柱：前柱在兩指之間往上接腳座，後柱斜撐，中間鏤空
    let front = [vec3(0.0, a + 0.014, -0.0125), vec3(0.0, a + 0.030, -0.0120), vec3(0.0, -0.018, -0.0070), vec3(0.0, -0.003, -0.0040)]; let rear = [vec3(0.0, a + 0.012, -0.0360), vec3(0.0, a + 0.026, -0.0260), vec3(0.0, -0.020, -0.0110), vec3(0.0, -0.010, -0.0060)];
    let (front, rear) = (curve(&front, 5), curve(&rear, 5)); let leg = move |p: Vec3| { let q = vec3(p.x / 1.12, p.y, p.z); let d = smin(rope(q, &front, 0.0050, 0.0040), rope(vec3(p.x / 1.05, p.y, p.z), &rear, 0.0040, 0.0032), 0.0040); let foot = { let e = vec3(p.x.abs() - 0.0036, p.y + 0.0002 + 0.35 * p.z * p.z / 0.03, p.z.abs() - 0.0250).max(Vec3::ZERO); let e2 = vec3(e.x, (p.y + 0.0004).abs(), e.z); e2.length() - 0.0024 }; smin(d, foot, 0.0050) };
    solid(&mut m, vec3(-0.011, a + 0.006, -0.044), vec3(0.011, 0.005, 0.030), 0.00075, PAINT, 0.0, &leg);
    let core = y(&[(0.0045, 0.0165), (-0.0060, 0.0215), (-0.0280, 0.0190), (-0.0455, 0.0060), (-0.0480, -0.0060), (-0.0350, -0.0215), (0.0045, -0.0170)]);
    for s in [-1.0f32, 1.0] { plate(&mut m, &core, 0.0050, 0.0, s * 0.0118, 0.0034, PAINT, 0.0); }
    // 手把側：髮絲紋金屬尾蓋在下，深色側板蓋在前，再一層內板
    let tail = y(&[(-0.0180, 0.0125), (-0.0270, 0.0165), (-0.0438, 0.0045), (-0.0458, -0.0060), (-0.0345, -0.0194), (-0.0100, -0.0170)]); plate(&mut m, &tail, 0.0016, 0.0100, 0.0128, 0.0006, BRASS, 2.0); plate(&mut m, &tail.iter().map(|p| (p.0 * 1.012 + 0.0003, (p.1 - a) * 1.035 + a)).collect::<Vec<_>>(), 0.0018, 0.0100, 0.0122, 0.0005, CHROME, 1.0);
    let cover = y(&[(0.0030, 0.0125), (-0.0070, 0.0182), (-0.0185, 0.0165), (-0.0385, -0.0040), (-0.0310, -0.0170), (0.0030, -0.0145)]); plate(&mut m, &cover, 0.0030, 0.0100, 0.0144, 0.0011, SATIN, 0.0);
    let inner = y(&[(0.0010, 0.0095), (-0.0068, 0.0138), (-0.0165, 0.0125), (-0.0335, -0.0045), (-0.0285, -0.0140), (0.0010, -0.0115)]); plate(&mut m, &inner, 0.0028, 0.0130, 0.0158, 0.0009, PAINT, 0.0);
    for s in [-1.0f32] { plate(&mut m, &cover, 0.0030, s * 0.0100, s * 0.0144, 0.0011, SATIN, 0.0); turn_x(&mut m, &[(-0.0185, 0.0), (-0.0185, 0.0055), (-0.0172, 0.0072), (-0.0140, 0.0076)], 32, CHROME, 1.0, vec3(0.0, a, -0.018)); }
    // 手把軸承座：外黑環、亮環、金環
    let h = vec3(0.0, a, -0.018); turn_x(&mut m, &[(0.0140, 0.0108), (0.0172, 0.0106), (0.0176, 0.0098), (0.0170, 0.0092)], 48, PAINT, 0.0, h); turn_x(&mut m, &[(0.0150, 0.0092), (0.0184, 0.0091), (0.0188, 0.0082), (0.0180, 0.0077)], 48, CHROME, 1.0, h); turn_x(&mut m, &[(0.0160, 0.0077), (0.0190, 0.0076), (0.0192, 0.0066), (0.0184, 0.0062), (0.0170, 0.0)], 48, GOLD, 1.0, h);
    // 十字螺絲
    for (z, yy) in [(-0.0088, 0.0152), (-0.0325, -0.0100)] { let at = vec3(0.0, a + yy, z); turn_x(&mut m, &[(0.0138, 0.0019), (0.0150, 0.0019), (0.0153, 0.0014), (0.0153, 0.0)], 20, CHROME, 1.0, at); let s = m.v.len(); for (u, v) in [(0.0010, 0.00025), (0.00025, 0.0010)] { m.boxy(at + Vec3::X * 0.0153, vec3(0.0001, u, v), &BLACK); } code(&mut m, s, 6.0); }
    turn(&mut m, &[(-0.002, 0.0120), (0.0060, 0.0150), (0.0066, 0.0150)], 40, PAINT, 0.0); let k = m.v.len() - 41 * 5; for v in &mut m.v[k..] { v.p[1] += a; } // 轉子後面的頸
    m
}
/// 轉子、兩臂、線弧與導線輪（繞 +Z 轉）。導線輪在 ROLLER
pub const ROLLER: Vec3 = vec3(-0.0312, 0.0012, 0.0515);
pub fn reel_rotor() -> Mesh {
    let mut m = Mesh::default();
    turn(&mut m, &[(0.0, 0.0120), (0.0008, 0.0182), (0.0030, 0.0204), (0.0088, 0.0212), (0.0090, 0.0206), (0.0098, 0.0206), (0.0100, 0.0213), (0.0166, 0.0215), (0.0174, 0.0208), (0.0174, 0.0192), (0.0100, 0.0186)], 72, PAINT, 0.0);
    turn(&mut m, &[(0.0091, 0.0207), (0.0091, 0.02095), (0.0097, 0.02095), (0.0097, 0.0207)], 72, RUBBER, 6.0);
    for s in [-1.0f32, 1.0] { let e = if s < 0.0 { 0.0505 } else { 0.0480 }; let p = [vec3(s * 0.0170, 0.0, 0.0050), vec3(s * 0.0262, 0.0, 0.0058), vec3(s * 0.0296, 0.0, 0.0150), vec3(s * 0.0300, 0.0, 0.0300), vec3(s * 0.0302, 0.0, e)]; let p = curve(&p, 5);
        let f = move |q: Vec3| { let w = lerp(1.95, 1.25, smooth(0.005, 0.045, q.z)); let r = vec3(q.x, q.y / w, q.z); let d = rope(r, &p, 0.0040, 0.0026); let rib = 0.0006 * smooth(0.0010, 0.0004, (q.y.abs() - 0.0022).abs()) * smooth(0.012, 0.016, q.z) * smooth(0.046, 0.042, q.z) * smooth(0.0300, 0.0312, q.x.abs()); d + rib };
        let (x0, x1) = if s < 0.0 { (-0.037, -0.012) } else { (0.012, 0.037) }; solid(&mut m, vec3(x0, -0.0095, -0.001), vec3(x1, 0.0095, e + 0.006), 0.0006, PAINT, 0.0, &f); }
    // 導線輪：中間凹的金色滾輪，兩側亮蓋
    let mut r = Mesh::default(); turn(&mut r, &[(-0.0030, 0.0022), (-0.0030, 0.0041), (-0.0022, 0.0042), (-0.0008, 0.0030), (0.0010, 0.0030), (0.0024, 0.0042), (0.0032, 0.0041), (0.0032, 0.0022)], 36, GOLD, 1.0); turn(&mut r, &[(0.0032, 0.0046), (0.0046, 0.0044), (0.0058, 0.0030), (0.0060, 0.0)], 36, CHROME, 1.0); turn(&mut r, &[(-0.0062, 0.0), (-0.0060, 0.0036), (-0.0044, 0.0046), (-0.0030, 0.0046)], 36, PAINT, 0.0);
    m.append(&r, Mat4::from_translation(ROLLER) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2));
    // 線弧：從導線輪的錐座繞過線杯前方到另一臂
    let (s, c) = 0.80f32.sin_cos(); let w: Vec<Vec3> = (0..=56).map(|k| { let a = k as f32 / 56.0 * std::f32::consts::PI; let b = 0.0355 * a.sin().powf(0.85); vec3(-0.0312 * a.cos(), 0.0052 * (1.0 - k as f32 / 56.0).powi(3) + b * s, 0.0515 - 0.0035 * (k as f32 / 56.0) + b * c) }).collect(); let b0 = m.v.len(); m.tube(&w, |t| Vec2::splat(0.00085 + 0.0012 * (-t * 17.0).exp() + 0.0006 * (-(1.0 - t) * 30.0).exp()), 12, &CHROME, true); code(&mut m, b0, 1.0);
    turn_x(&mut m, &[(0.0285, 0.0040), (0.0335, 0.0040), (0.0342, 0.0030), (0.0342, 0.0)], 28, PAINT, 0.0, vec3(0.0, 0.0, 0.0480)); m
}
/// 線杯（沿 +Z 往復）：裙部鏤空金環、深色帶、兩道金邊、編織線、煞車鈕
pub fn reel_spool() -> Mesh {
    let mut m = Mesh::default(); let z = 0.0182; turn(&mut m, &[(z - 0.0085, 0.0100), (z - 0.0084, 0.0186), (z + 0.0010, 0.0186), (z + 0.0012, 0.0180)], 64, PAINT, 0.0); // 裙部內筒套在轉子裡，往復時才不會露出空縫
    turn(&mut m, &[(z, 0.0180), (z, 0.0209), (z + 0.0004, 0.0213), (z + 0.0016, 0.0213), (z + 0.0018, 0.0208)], 80, CHROME, 1.0); turn(&mut m, &[(z + 0.0016, 0.0203), (z + 0.0066, 0.0203)], 80, GOLD, 1.0);
    let s = m.v.len(); for k in 0..20 { let mut b = Mesh::default(); b.boxy(vec3(0.0205, 0.0, z + 0.0041), vec3(0.0005, 0.00055, 0.0022), &BLACK); m.append(&b, Mat4::from_rotation_z(k as f32 / 20.0 * std::f32::consts::TAU)); } code(&mut m, s, 6.0); turn(&mut m, &[(z + 0.0038, 0.0204), (z + 0.0038, 0.0207), (z + 0.0043, 0.0207), (z + 0.0043, 0.0204)], 80, BLACK, 6.0);
    turn(&mut m, &[(z + 0.0062, 0.0202), (z + 0.0064, 0.0212), (z + 0.0130, 0.0213), (z + 0.0132, 0.0208)], 80, PAINT, 0.0);
    let s = m.v.len(); for k in 0..3 { for j in 0..3 { let mut b = Mesh::default(); b.boxy(vec3(0.02130, 0.0, z + 0.0082 + 0.0013 * j as f32), vec3(0.00006, 0.0036 - 0.0009 * j as f32, 0.00016), &GOLD); m.append(&b, Mat4::from_rotation_z(k as f32 * 2.094 + 0.4)); } } code(&mut m, s, 1.0); // 三道短金線，不是任何品牌
    turn(&mut m, &[(z + 0.0130, 0.0205), (z + 0.0131, 0.0217), (z + 0.0142, 0.0218), (z + 0.0146, 0.0204), (z + 0.0146, 0.0180)], 80, GOLD, 1.0);
    let s = m.v.len(); let p: Vec<(f32, f32)> = (0..=24).map(|k| { let t = k as f32 / 24.0; (z + 0.0144 + 0.0152 * t, 0.0200 - 0.0007 * t - 0.0005 * (2.0 * t - 1.0).powi(4) + 0.00012 * (t * 19.0).sin()) }).collect(); m.lathe(&p, 80, |_| LINE, Vec2::ONE); code(&mut m, s, 3.0);
    turn(&mut m, &[(z + 0.0294, 0.0180), (z + 0.0294, 0.0206), (z + 0.0300, 0.0213), (z + 0.0312, 0.0209), (z + 0.0322, 0.0186)], 80, GOLD, 1.0);
    turn(&mut m, &[(z + 0.0318, 0.0188), (z + 0.0330, 0.0180), (z + 0.0336, 0.0172)], 80, PAINT, 0.0); let s = m.v.len(); // 煞車鈕外緣滾花
    { let mut b = Mesh::default(); let q = [(z + 0.0332, 0.0150), (z + 0.0336, 0.0164), (z + 0.0375, 0.0160), (z + 0.0386, 0.0146), (z + 0.0388, 0.0100)]; turn(&mut b, &q, 144, RUBBER, 6.0); for v in &mut b.v { let p = Vec3::from(v.p); let r = p.truncate().length(); if r > 0.0152 { let g = 0.00045 * (p.y.atan2(p.x) * 36.0).cos().signum(); v.p[0] *= 1.0 + g / r; v.p[1] *= 1.0 + g / r; } } m.append(&b, Mat4::IDENTITY); } code(&mut m, s, 6.0);
    turn(&mut m, &[(z + 0.0385, 0.0102), (z + 0.0392, 0.0100), (z + 0.0394, 0.0086), (z + 0.0388, 0.0080), (z + 0.0390, 0.0)], 48, CHROME, 1.0); m
}
/// 手把（繞 X 軸轉），在釣手左側
pub fn reel_handle() -> Mesh {
    let mut m = Mesh::default(); let p = [vec3(0.0150, 0.0, 0.0), vec3(0.0235, -0.0005, 0.0), vec3(0.0282, -0.0080, 0.0), vec3(0.0295, -0.0260, 0.0), vec3(0.0292, -0.0560, 0.0)]; let p = curve(&p, 6);
    let f = move |q: Vec3| { let w = lerp(1.0, 1.35, smooth(-0.004, -0.02, q.y)); rope(vec3(q.x, q.y, q.z / w), &p, 0.0064, 0.0030) }; solid(&mut m, vec3(0.013, -0.062, -0.0085), vec3(0.037, 0.0085, 0.0085), 0.0007, PAINT, 0.0, &f);
    let at = vec3(0.0, -0.0560, 0.0); turn_x(&mut m, &[(0.0300, 0.0030), (0.0335, 0.0030), (0.0335, 0.0050), (0.0350, 0.0052), (0.0352, 0.0044)], 28, CHROME, 1.0, at);
    let s = m.v.len(); turn_x(&mut m, &[(0.0350, 0.0044), (0.0360, 0.0066), (0.0400, 0.0082), (0.0470, 0.0096), (0.0535, 0.0098), (0.0568, 0.0084), (0.0576, 0.0060)], 40, RUBBER, 6.0, at); for v in &mut m.v[s..] { let d = Vec3::from(v.p) - at; v.p[1] = at.y + d.y * 1.12; v.p[2] = d.z * 0.88; } turn_x(&mut m, &[(0.0572, 0.0064), (0.0582, 0.0058), (0.0584, 0.0)], 32, GOLD, 1.0, at); m
}
/// 握把：後段軟木、竿座、前段軟木、尾塞與金環（軸 +Z，原點在捲線器腳座上方的竿軸）
pub fn grip() -> Mesh {
    let mut m = Mesh::default(); let seg = 56;
    turn(&mut m, &[(-0.262, 0.0), (-0.261, 0.0100), (-0.257, 0.0136), (-0.246, 0.0146), (-0.240, 0.0144)], seg, RUBBER, 6.0); turn(&mut m, &[(-0.2405, 0.0140), (-0.2403, 0.0148), (-0.2378, 0.0148), (-0.2376, 0.0140)], seg, GOLD, 1.0);
    let s = m.v.len(); let c = |a: f32, b: f32, f: &dyn Fn(f32) -> f32| (0..=40).map(|k| { let t = k as f32 / 40.0; (lerp(a, b, t), f(t)) }).collect::<Vec<_>>();
    m.lathe(&c(-0.2377, -0.052, &|t| 0.0128 + 0.0016 * (1.0 - t).powi(3) - 0.0008 * (t * 3.14).sin() + 0.0006 * smooth(0.8, 1.0, t)), seg, |_| CORK, Vec2::ONE); m.lathe(&c(0.054, 0.150, &|t| (0.0130 - 0.0042 * t.powf(1.3)) * (1.0 - 0.18 * smooth(0.93, 1.0, t))), seg, |_| CORK, Vec2::ONE); code(&mut m, s, 4.0);
    turn(&mut m, &[(0.1495, 0.0060), (0.1497, 0.0080), (0.1520, 0.0078), (0.1522, 0.0066), (0.1560, 0.0062), (0.1562, 0.0050)], seg, GOLD, 1.0);
    turn(&mut m, &[(-0.0522, 0.0100), (-0.0520, 0.0131), (-0.0490, 0.0131), (-0.0488, 0.0118)], seg, GOLD, 1.0); // 竿座：兩端套環，後端有螺牙
    turn(&mut m, &[(-0.0490, 0.0122), (-0.0380, 0.0126), (-0.0370, 0.0112), (0.0360, 0.0110), (0.0372, 0.0124), (0.0530, 0.0129), (0.0542, 0.0120)], seg, PAINT, 0.0); m
}

/// 米諾：細長側扁的身體、頭下一片透明舌板、兩個三爪鉤
pub fn minnow() -> Mesh {
    let mut m = Mesh::default(); let l = 0.095; let key = [(0.0, 0.0012), (0.004, 0.0026), (0.016, 0.0046), (0.032, 0.0066), (0.050, 0.0081), (0.066, 0.0085), (0.078, 0.0077), (0.086, 0.0061), (0.0915, 0.0041), (0.0942, 0.0022)];
    let mut p: Vec<(f32, f32)> = vec![(0.0, 0.0)]; for k in 0..key.len() - 1 { let g = |i: isize| { let v = key[(k as isize + i).clamp(0, key.len() as isize - 1) as usize]; vec2(v.0, v.1) }; let (a, b, c, d) = (g(-1), g(0), g(1), g(2)); for j in 0..8 { let f = j as f32 / 8.0; let q = b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a))); p.push((q.x, q.y)); } }
    p.extend([(0.0942, 0.0022), (0.0948, 0.0012), (0.0950, 0.0)]); m.lathe(&p, 64, |_| mat([0.3, 0.3, 0.3], 0.24, 0.0, 0.90, 0.0), vec2(0.74, 1.24)); code(&mut m, 0, 9.0);
    for v in &mut m.v { v.p[2] -= l; let z = v.p[2]; v.p[1] += 0.0012 * smooth(-0.045, -0.095, z) - 0.0008 * smooth(-0.030, 0.0, z); }
    let st = mat([0.10, 0.10, 0.11], 0.28, 1.0, 0.0, 0.0); let s = m.v.len(); super::models::lure_eye(&mut m, vec3(0.0041, 0.0016, -0.0125), 0.0029); code(&mut m, s, 8.0);
    // 舌板：聚碳酸酯，前緣圓、往前下方斜
    let s = m.v.len(); let mut b = Mesh::default(); plate(&mut b, &[(-0.0058, -0.0030), (-0.0058, 0.0030), (-0.0010, 0.0040), (0.0060, 0.0062), (0.0118, 0.0050), (0.0135, 0.0), (0.0118, -0.0050), (0.0060, -0.0062), (-0.0010, -0.0040)], 0.0022, -0.0005, 0.0005, 0.00025, mat([0.075, 0.085, 0.082], 0.06, 0.0, 1.0, 0.6), 8.0);
    m.append(&b, Mat4::from_translation(vec3(0.0, -0.0062, -0.0050)) * Mat4::from_rotation_x(0.62) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)); code(&mut m, s, 8.0);
    let ring = |m: &mut Mesh, c: Vec3, u: Vec3, w: Vec3, r: f32, t: f32| { let s = m.v.len(); let q: Vec<Vec3> = (0..=24).map(|k| { let a = k as f32 / 24.0 * std::f32::consts::TAU; c + (u * a.cos() + w * a.sin()) * r }).collect(); m.tube(&q, |_| Vec2::splat(t), 8, &st, false); code(m, s, 1.0); };
    ring(&mut m, vec3(0.0, -0.0010, 0.0008), Vec3::Y, Vec3::Z, 0.0015, 0.00036); ring(&mut m, vec3(0.0, -0.0010, 0.0040), Vec3::X, Vec3::Z, 0.0024, 0.00036);
    for (y, z) in [(-0.0102f32, -0.036f32), (-0.0004, -0.0965)] { ring(&mut m, vec3(0.0, y - 0.0006, z), Vec3::X, Vec3::Y, 0.0016, 0.00034); let s = m.v.len(); super::models::treble(&mut m, vec3(0.0, y - 0.0026, z)); code(&mut m, s, 1.0); }
    m
}
/// 波爬：背深腹白，前端是凹杯，杯口中央有穿線環，尾鉤綁白羽
pub fn popper() -> Mesh {
    let mut m = Mesh::default(); let l = 0.076; let key = [(0.0, 0.0014), (0.005, 0.0033), (0.015, 0.0063), (0.029, 0.0092), (0.043, 0.0107), (0.054, 0.0107), (0.062, 0.0101), (0.067, 0.0101), (0.0715, 0.0114), (0.0748, 0.0128)];
    let mut p: Vec<(f32, f32)> = vec![(0.0, 0.0)]; for k in 0..key.len() - 1 { let g = |i: isize| { let v = key[(k as isize + i).clamp(0, key.len() as isize - 1) as usize]; vec2(v.0, v.1) }; let (a, b, c, d) = (g(-1), g(0), g(1), g(2)); for j in 0..8 { let f = j as f32 / 8.0; let q = b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a))); p.push((q.x, q.y)); } }
    p.extend([(0.0748, 0.0128), (0.0756, 0.0130), (0.0760, 0.0127), (0.0757, 0.0122), (0.0742, 0.0112), (0.0722, 0.0098), (0.0700, 0.0080), (0.0682, 0.0060), (0.0668, 0.0036), (0.0662, 0.0)]);
    m.lathe(&p, 64, |_| mat([0.3, 0.3, 0.3], 0.30, 0.0, 0.85, 0.0), vec2(0.90, 1.08)); code(&mut m, 0, 5.0); for v in &mut m.v { v.p[2] -= l; }
    let s = m.v.len(); super::models::lure_eye(&mut m, vec3(0.0076, 0.0024, -0.0185), 0.0042); code(&mut m, s, 8.0);
    let ring = |m: &mut Mesh, c: Vec3, u: Vec3, w: Vec3, r: f32, t: f32| { let s = m.v.len(); let q: Vec<Vec3> = (0..=28).map(|k| { let a = k as f32 / 28.0 * std::f32::consts::TAU; c + (u * a.cos() + w * a.sin()) * r }).collect(); m.tube(&q, |_| Vec2::splat(t), 8, &mat([0.10, 0.10, 0.11], 0.28, 1.0, 0.0, 0.0), false); code(m, s, 1.0); };
    ring(&mut m, vec3(0.0, 0.0, -0.0075), Vec3::Y, Vec3::Z, 0.0021, 0.00042); ring(&mut m, vec3(0.0, 0.0, -0.0028), Vec3::X, Vec3::Z, 0.0028, 0.00040);
    let s = m.v.len(); super::models::treble(&mut m, vec3(0.0, -0.0135, -0.034)); super::models::treble(&mut m, vec3(0.0, -0.0040, -0.080)); code(&mut m, s, 1.0); ring(&mut m, vec3(0.0, -0.0125, -0.034), Vec3::X, Vec3::Y, 0.0016, 0.00035); { let s = m.v.len(); m.tube(&[vec3(0.0, 0.0, -0.0735), vec3(0.0, -0.0001, -0.0762), vec3(0.0, -0.0004, -0.0772)], |_| Vec2::splat(0.00055), 8, &mat([0.10, 0.10, 0.11], 0.28, 1.0, 0.0, 0.0), true); code(&mut m, s, 1.0); } ring(&mut m, vec3(0.0, -0.0018, -0.0779), Vec3::X, (Vec3::Y - Vec3::Z).normalize(), 0.0018, 0.00035);
    // 尾鉤上的白羽：一撮往後散開的細纖維
    let s = m.v.len(); let mut r = Rng::new(31); let o = vec3(0.0, -0.0075, -0.0800); let f = mat([0.62, 0.60, 0.56], 0.7, 0.0, 0.0, 0.8); for _ in 0..70 { let d = (vec3(r.n() * 0.26, -0.55 + r.n() * 0.24, -0.80)).normalize(); let q = vec3(r.n(), r.n(), 0.0) * 0.16; let ln = r.r(0.012, 0.028); let sd = d.cross(r.dir()).normalize(); let w = r.r(0.00008, 0.00022); let mut pr = None; for k in 0..=5 { let t = k as f32 / 5.0; let p = o + d * ln * t + q * ln * t * t; let ww = w * (1.0 - 0.8 * t); let n = d.cross(sd); let a = m.vert(p - sd * ww, n, vec2(7.0, t), &f, 0.0); let b = m.vert(p + sd * ww, n, vec2(7.0, t), &f, 0.0); if let Some((x, y)) = pr { m.quad(x, y, b, a); } pr = Some((a, b)); } } code(&mut m, s, 7.0); m
}

/// 握竿那隻手的手腕（手套原點座標）與往手肘的方向
const GW: Vec3 = vec3(-0.0385, 0.0085, -0.0860);
const GD: Vec3 = vec3(-0.40, -0.20, -0.90);
/// 右手握住竿座：掌在右上，四指從下方繞到左側，食指中指在支柱前、無名指小指在後，拇指斜壓在上面
pub fn grip_hand() -> Mesh {
    let l = [0.98f32, 1.0, 0.97, 0.88]; let z = [(0.0200, 0.0262, 0.0300, 0.0310), (0.0020, 0.0078, 0.0112, 0.0118), (-0.0158, -0.0142, -0.0128, -0.0122), (-0.0330, -0.0322, -0.0308, -0.0298)]; let c = [(-0.0290, 0.0125), (-0.0305, 0.0108), (-0.0305, 0.0070), (-0.0285, 0.0015)];
    let f = std::array::from_fn(|i| { let k = l[i]; let z = z[i]; [vec3(c[i].0, c[i].1, z.0), vec3(-0.0125, -0.0238 * lerp(1.0, k, 0.5), z.1), vec3(0.0128 * k, -0.0222 * lerp(1.0, k, 0.5), z.2), vec3(0.0192, -0.0030 - 0.004 * (1.0 - k) * 8.0, z.3)] });
    glove(&Glove { f, th: [vec3(-0.0275, 0.0145, -0.0640), vec3(-0.0135, 0.0250, -0.0340), vec3(0.0030, 0.0212, -0.0060), vec3(0.0108, 0.0163, 0.0165)], w: GW, dir: GD, back: vec3(-0.55, 0.80, 0.0) }, 0.0010)
}
/// 左手捏著手把的橡膠握丸：原點在握丸中心，握丸軸是 X。手心朝下，食指中指從前面繞下去，拇指從後面頂住。
/// open 從 0（捏著）到 1（張開）：每節手指朝張開的方向轉，長度不變
pub fn crank_hand(open: f32) -> Mesh {
    let f = [[vec3(0.0030, 0.0275, -0.0330), vec3(-0.0020, 0.0195, 0.0075), vec3(-0.0030, -0.0010, 0.0187), vec3(-0.0020, -0.0163, 0.0095)], [vec3(0.0210, 0.0285, -0.0320), vec3(0.0160, 0.0205, 0.0095), vec3(0.0145, -0.0015, 0.0200), vec3(0.0130, -0.0180, 0.0100)],
        [vec3(0.0385, 0.0250, -0.0370), vec3(0.0330, 0.0170, 0.0035), vec3(0.0305, -0.0065, 0.0125), vec3(0.0285, -0.0205, 0.0000)], [vec3(0.0545, 0.0180, -0.0450), vec3(0.0485, 0.0085, -0.0130), vec3(0.0455, -0.0115, -0.0060), vec3(0.0435, -0.0220, -0.0170)]];
    let th = [vec3(0.0085, 0.0060, -0.1000), vec3(-0.0095, -0.0020, -0.0690), vec3(-0.0010, -0.0125, -0.0410), vec3(0.0030, -0.0095, -0.0185)];
    let unfold = |p: [Vec3; 4], to: [Vec3; 3]| { let mut o = p; for k in 0..3 { let d = p[k + 1] - p[k]; o[k + 1] = o[k] + d.normalize().lerp(to[k].normalize(), open).normalize() * d.length(); } o };
    let f = std::array::from_fn(|i| { let x = 0.10 * (i as f32 - 1.2); unfold(f[i], [vec3(x, 0.10, 1.0), vec3(x, -0.26 - 0.05 * i as f32, 1.0), vec3(x * 0.6, -0.55 - 0.06 * i as f32, 1.0)]) });
    glove(&Glove { f, th: unfold(th, [vec3(-0.62, -0.20, 1.0), vec3(-0.30, -0.30, 1.0), vec3(-0.05, -0.28, 1.0)]), w: CW, dir: CD, back: vec3(0.25, 0.95, 0.0) }, if open > 0.0 { 0.0015 } else { 0.0010 }) // 張開的三個模型只在快速移動時出現，網格粗一點
}
const CW: Vec3 = vec3(0.0300, 0.0120, -0.1200);
const CD: Vec3 = vec3(0.35, -0.22, -0.90);
/// 握丸中心在手把座標裡的位置
pub const KNOB: Vec3 = vec3(0.0465, -0.0560, 0.0);
/// 手腕（袖口）的位置與手背延伸的方向：握竿手在捲線器座標、左手在握丸座標
pub fn wrist() -> (Vec3, Vec3) { let d = GD.normalize(); (GW + d * 0.055, d) }
pub fn crank_wrist() -> (Vec3, Vec3) { let d = CD.normalize(); (CW + d * 0.055, d) }
/// 袖子：原點在手腕，+Z 朝手肘，方向由 `Renderer::pose` 照肩膀位置決定
pub fn grip_sleeve(seed: f32) -> Mesh { let mut m = Mesh::default(); sleeve(&mut m, &|t| vec3(0.0, -0.05 * t * t, 0.70 * t), 0.0360, 0.074, seed); m }
