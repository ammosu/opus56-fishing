//! 小工具：亂數、雜訊、內插。物理與畫面共用，結果必須可重現。
pub use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};

#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self { let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03); r.u(); r.u(); r }
    pub fn u(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let x = (((self.0 >> 18) ^ self.0) >> 27) as u32;
        x.rotate_right((self.0 >> 59) as u32)
    }
    pub fn f(&mut self) -> f32 { (self.u() >> 8) as f32 / 16777216.0 }
    pub fn r(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    pub fn n(&mut self) -> f32 { (self.f() + self.f() + self.f() + self.f() - 2.0) * 1.732 }
    pub fn dir(&mut self) -> Vec3 { let z = self.r(-1.0, 1.0); let a = self.r(0.0, std::f32::consts::TAU); let s = (1.0 - z * z).sqrt(); vec3(s * a.cos(), z, s * a.sin()) }
}
pub fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841);
    h ^= h >> 13; h = h.wrapping_mul(0x5bd1e995); h ^= h >> 15; h = h.wrapping_mul(0x27d4eb2d); h ^= h >> 15;
    (h & 0xffffff) as f32 / 16777216.0
}
/// 三維值雜訊，-1..1
pub fn noise3(p: Vec3) -> f32 {
    let i = p.floor(); let f = p - i; let u = f * f * (3.0 - 2.0 * f); let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let h = |a: i32, b: i32, c: i32| hash2(x + a + (z + c) * 7919, y + b + (z + c) * 104729); let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let q = |c: i32| l(l(h(0, 0, c), h(1, 0, c), u.x), l(h(0, 1, c), h(1, 1, c), u.x), u.y); l(q(0), q(1), u.z) * 2.0 - 1.0
}
pub fn noise2(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (u, v) = (fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0), fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0));
    let (i, j) = (ix as i32, iy as i32);
    let a = hash2(i, j) + (hash2(i + 1, j) - hash2(i, j)) * u;
    let b = hash2(i, j + 1) + (hash2(i + 1, j + 1) - hash2(i, j + 1)) * u;
    (a + (b - a) * v) * 2.0 - 1.0
}
pub fn fbm2(mut x: f32, mut y: f32, oct: u32) -> f32 {
    let (mut s, mut a) = (0.0, 0.5);
    for _ in 0..oct { s += a * noise2(x, y); let nx = 1.6 * x - 1.2 * y + 3.1; y = 1.2 * x + 1.6 * y - 7.7; x = nx; a *= 0.5; }
    s
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
/// 與更新率無關的趨近係數
pub fn damp(rate: f32, dt: f32) -> f32 { 1.0 - (-rate * dt).exp() }
/// 以等距節點取樣的平滑曲線（Catmull-Rom）
pub fn curve(pts: &[f32], t: f32) -> f32 {
    let n = pts.len() - 1; let x = t.clamp(0.0, 1.0) * n as f32; let i = (x as usize).min(n - 1); let f = x - i as f32;
    let g = |k: isize| pts[(i as isize + k).clamp(0, n as isize) as usize];
    let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
    b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
}
/// 任意節點 (x,y) 的單調三次內插
pub fn spline(k: &[(f32, f32)], x: f32) -> f32 {
    let n = k.len(); if x <= k[0].0 { return k[0].1; } if x >= k[n - 1].0 { return k[n - 1].1; }
    let i = k.windows(2).position(|w| x < w[1].0).unwrap();
    let d = |i: usize| (k[i + 1].1 - k[i].1) / (k[i + 1].0 - k[i].0);
    let m = |i: usize| if i == 0 { d(0) } else if i == n - 1 { d(n - 2) } else { let (a, b) = (d(i - 1), d(i)); if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) } };
    let h = k[i + 1].0 - k[i].0; let t = (x - k[i].0) / h; let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * k[i].1 + (t3 - 2.0 * t2 + t) * h * m(i) + (3.0 * t2 - 2.0 * t3) * k[i + 1].1 + (t3 - t2) * h * m(i + 1)
}
