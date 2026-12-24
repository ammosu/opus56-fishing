//! 水花：水膜 → 水絲 → 水滴。
//! 水膜是一排排彈道質點連成的薄片，越拉越薄後破洞；破掉的地方留下水絲；
//! 水絲受表面張力收縮，斷成一串水珠；水珠落回水面激起小漣漪，夠大的再濺一次。
use super::water::Water;
use crate::math::*;
use std::collections::VecDeque;

#[derive(Clone, Copy)]
pub struct Drop { pub p: Vec3, pub v: Vec3, pub r: f32, pub age: f32, pub kind: u8 } // 0 水滴 1 水面泡泡 2 水中氣泡
/// 水絲：兩端各自走彈道，體積守恆，拉長就變細
#[derive(Clone, Copy)]
pub struct Thread { pub a: Vec3, pub b: Vec3, pub va: Vec3, pub vb: Vec3, pub vol: f32, pub age: f32, pub life: f32, pub seed: f32 }
impl Thread { pub fn r(&self) -> f32 { (self.vol / (std::f32::consts::PI * self.a.distance(self.b).max(0.002))).sqrt().min(0.004) } }
#[derive(Clone, Copy)]
pub struct FV { pub p: Vec3, pub v: Vec3, pub th: f32 }
#[derive(Clone)]
pub struct Row { pub age: f32, pub u: f32, pub torn: bool, pub pts: Vec<FV> }
/// 水膜：同一個來源連續噴出的水，一排排接起來。key 是來源編號，來源停了就只剩彈道
#[derive(Clone)]
pub struct Film { pub key: u32, pub closed: bool, pub rows: VecDeque<Row>, pub seed: f32, pub life: f32, idle: f32, u: f32 }
impl Film { /// 來源還在供水
    pub fn fed(&self) -> bool { self.idle < 0.02 } }

#[derive(Clone)]
pub struct Spray { pub d: Vec<Drop>, pub th: Vec<Thread>, pub films: Vec<Film>, pub rng: Rng, pub fell: u32 }
pub const MAX: usize = 8000;
pub const MAX_TH: usize = 1500;
pub const MAX_FILM: usize = 40;

/// 空氣阻力（球體 Cd≈0.5）加重力
fn fly(p: &mut Vec3, v: &mut Vec3, r: f32, dt: f32) {
    let k = 0.225 * 1.2 / 1000.0 * v.length() / r;
    *v = (*v - Vec3::Y * 9.81 * dt) / (1.0 + k * dt); *p += *v * dt;
}

impl Spray {
    pub fn new(seed: u64) -> Self { Spray { d: Vec::with_capacity(MAX), th: vec![], films: vec![], rng: Rng::new(seed ^ 991), fell: 0 } }
    pub fn add(&mut self, p: Vec3, v: Vec3, r: f32, kind: u8) { if self.d.len() < MAX { self.d.push(Drop { p, v, r, age: 0.0, kind }); } }
    /// 水滴半徑分布：冪次分布，一半不到 0.9 毫米，超過 1.5 毫米的約六分之一，最大 4.2 毫米
    pub fn size(&mut self) -> f32 { (0.0006 * (1.0 - self.rng.f() * 0.985).powf(-0.52)).min(0.0042) }
    /// 一道水柱：同一處噴出的水方向幾乎一樣、快慢不同，先拉成水絲，再斷成排在一條線上的水珠
    pub fn finger(&mut self, p: Vec3, v: Vec3, n: usize) {
        let s = v.length(); let r = self.rng.r(0.0011, 0.0022); let (k, g) = (self.rng.r(0.66, 0.88), self.rng.r(1.0, 1.08)); self.thread(p, p + v.normalize_or(Vec3::Y) * 0.018, v * k, v * g, r);
        let bow = self.rng.dir() * s * self.rng.r(0.15, 0.65); // 噴口一直在動，一道水柱不會是筆直的
        for _ in 0..n { let u = self.rng.r(0.40, 1.16); let j = self.rng.dir() * 0.055 * s + bow * (u - 0.78) * (u - 0.78) * 2.0; let q = self.size(); self.add(p + v.normalize_or(Vec3::Y) * 0.012 * u, v * u + j, q, 0); }
    }
    pub fn thread(&mut self, a: Vec3, b: Vec3, va: Vec3, vb: Vec3, r: f32) {
        if self.th.len() >= MAX_TH { return; }
        let l = a.distance(b).max(0.004); let life = self.rng.r(0.6, 1.6) * 0.055 * (r / 0.001).powf(1.2).min(3.0); let seed = self.rng.f();
        self.th.push(Thread { a, b, va, vb, vol: std::f32::consts::PI * r * r * l, age: 0.0, life, seed });
    }
    /// 冠狀水花：沿著環往外上方噴
    pub fn crown(&mut self, c: Vec3, r: f32, n: usize, up: f32, out: f32, bias: Vec3) {
        // 分成一道道水柱，往外與往上的比例大致固定：張開成空心的錐形，不是一團均勻的水珠
        let m = n / 7; let a0 = self.rng.f() * std::f32::consts::TAU;
        for i in 0..m {
            let a = a0 + (i as f32 + self.rng.r(0.0, 0.9)) / m as f32 * std::f32::consts::TAU; let d = vec3(a.cos(), 0.0, a.sin()); let q = 0.40 + 0.75 * self.rng.f().powf(1.5);
            let v = d * out * q * self.rng.r(0.85, 1.30) + Vec3::Y * up * q * self.rng.r(0.78, 1.08) + bias * self.rng.r(0.5, 1.0); let p = c + d * r * self.rng.r(0.9, 1.15);
            let k = 3 + (self.rng.f() * 6.0) as usize; self.finger(p, v, k);
        }
    }
    /// 往來源 key 的水膜接上一排。pts 為 (位置, 速度, 厚度 0..1)
    pub fn sheet(&mut self, key: u32, closed: bool, life: f32, pts: Vec<FV>) {
        let n = pts.len();
        let i = match self.films.iter().position(|f| f.key == key && f.idle < 0.03 && f.rows.back().is_some_and(|r| r.pts.len() == n)) {
            Some(i) => i,
            None => { if self.films.len() >= MAX_FILM { return; } let seed = self.rng.f() * 40.0; self.films.push(Film { key, closed, rows: VecDeque::new(), seed, life, idle: 0.0, u: 0.0 }); self.films.len() - 1 }
        };
        let first = self.films[i].rows.is_empty();
        if first { // 膜的前緣：表面張力把邊緣收成一圈粗邊，不均勻處伸出水絲
            for p in &pts { if p.th > 0.3 && self.rng.f() < 0.75 { let k = self.rng.r(1.12, 1.55); let r = self.rng.r(0.0007, 0.0015); let j = self.rng.dir() * 0.12; self.thread(p.p, p.p + p.v.normalize_or(Vec3::Y) * 0.005, p.v, p.v * k + j, r); } }
        }
        let f = &mut self.films[i]; f.idle = 0.0; f.life = life; let u = f.u; f.rows.push_back(Row { age: 0.0, u, torn: false, pts });
    }
    pub fn step(&mut self, dt: f32, w: &mut Water) {
        self.fell = 0;
        self.step_films(dt);
        self.step_threads(dt, w);
        let mut again: Vec<(Vec3, f32, f32)> = vec![];
        let mut i = 0;
        while i < self.d.len() {
            let d = &mut self.d[i]; d.age += dt;
            let mut dead = false;
            match d.kind {
                0 => {
                    fly(&mut d.p, &mut d.v, d.r, dt);
                    if d.v.y < 0.0 && d.p.y < 0.03 + w.ripple(d.p.x, d.p.z) { let h = w.height(d.p.x, d.p.z); if d.p.y < h {
                        dead = true; self.fell += 1; let vol = (d.r / 0.003).powi(3).min(2.0); w.push(d.p.x, d.p.z, 0.024, d.v.y * 0.05 * vol);
                        if d.r > 0.0013 && d.v.y < -1.0 { again.push((vec3(d.p.x, h + 0.002, d.p.z), d.r, -d.v.y)); }
                    } }
                }
                1 => { if (d.age / dt) as u32 % 5 == 0 { d.p.y = w.height(d.p.x, d.p.z); } d.p += vec3(d.v.x, 0.0, d.v.z) * dt; d.v *= 1.0 - 1.5 * dt; dead = d.age > 1.2 + d.r * 400.0 * ((d.p.x * 917.0).sin() * 0.5 + 0.5); }
                _ => { d.v.y += (0.24 - d.v.y) * (8.0 * dt).min(1.0); d.v.x *= 1.0 - 2.0 * dt; d.v.z *= 1.0 - 2.0 * dt; d.p += d.v * dt; if d.p.y > w.ripple(d.p.x, d.p.z) - 0.03 && d.p.y > w.height(d.p.x, d.p.z) { d.kind = 1; d.age = 0.0; } dead = d.age > 8.0; }
            }
            if dead || d.age > 10.0 { self.d.swap_remove(i); } else { i += 1; }
        }
        // 二次飛濺：落下的動能約一成變成更小的水珠往上跳，加上一根短水柱
        for (p, r, s) in again {
            let n = ((r / 0.0016).powi(2) * s * 0.9 + self.rng.f()) as usize;
            for _ in 0..n.min(7) { let a = self.rng.r(0.0, std::f32::consts::TAU); let v = vec3(a.cos(), 0.0, a.sin()) * s * self.rng.r(0.06, 0.22) + Vec3::Y * s * self.rng.r(0.18, 0.42); let q = r * self.rng.r(0.22, 0.45); self.add(p, v, q.max(0.0004), 0); }
            if r > 0.0022 { let u = s * self.rng.r(0.22, 0.36); self.thread(p, p + Vec3::Y * 0.004, Vec3::Y * u * 0.25, Vec3::Y * u, r * 0.6); }
        }
    }
    fn step_films(&mut self, dt: f32) {
        let mut born: Vec<(FV, FV)> = vec![];
        for f in &mut self.films {
            f.idle += dt; f.u += dt;
            for r in &mut f.rows { r.age += dt; for q in &mut r.pts { fly(&mut q.p, &mut q.v, 0.003, dt); } }
            for k in 0..f.rows.len() {
                if !f.rows[k].torn && f.rows[k].age > f.life * 0.5 { f.rows[k].torn = true; if k + 1 < f.rows.len() { for c in 0..f.rows[k].pts.len() { let (a, b) = (f.rows[k].pts[c], f.rows[k + 1].pts[c]); if a.th > 0.15 { born.push((a, b)); } } } }
            }
            while f.rows.front().is_some_and(|r| r.age > f.life) { f.rows.pop_front(); }
        }
        self.films.retain(|f| f.idle < 0.03 || f.rows.len() > 1);
        for (a, b) in born {
            let q = self.rng.f() / a.th.max(0.3);
            if q < 0.34 { let r = self.rng.r(0.0007, 0.0014); let j = self.rng.dir() * 0.10; self.thread(a.p, b.p, a.v + j, b.v, r); }
            else if q < 0.85 { let r = self.size(); let v = a.v * self.rng.r(0.85, 1.1) + self.rng.dir() * 0.16; let k = self.rng.f(); self.add(a.p.lerp(b.p, k), v, r, 0); }
        }
    }
    fn step_threads(&mut self, dt: f32, w: &Water) {
        let mut i = 0; let mut cut: Vec<Thread> = vec![];
        while i < self.th.len() {
            let t = &mut self.th[i]; t.age += dt; let r = t.r();
            fly(&mut t.a, &mut t.va, r, dt); fly(&mut t.b, &mut t.vb, r, dt);
            // 兩端被表面張力往內拉（Taylor–Culick 速度），細的收得快
            let d = t.b - t.a; let l = d.length().max(1e-4); let pull = (0.072 / (1000.0 * r.max(0.0003))).sqrt().min(0.5); let e = d / l * (pull * 6.0 * dt).min(0.02); if l > 0.006 { t.va += e; t.vb -= e; }
            let y = t.a.y.min(t.b.y); let low = t.va.y < 0.0 && y < 0.03 + w.ripple(t.a.x, t.a.z) && y < w.height(t.a.x, t.a.z) - 0.004; // 風浪總高不到 3 公分：先用便宜的漣漪高度篩掉多數
            if t.age > t.life || r < 0.00028 || l > 0.075 || low { cut.push(self.th.swap_remove(i)); } else { i += 1; }
        }
        // Rayleigh–Plateau：斷成間距約 9r、半徑約 1.9r 的水珠
        for t in cut {
            let r = t.r(); let n = ((t.a.distance(t.b) / (9.0 * r)) as usize).clamp(1, 20); let q0 = (t.vol * 0.75 / (std::f32::consts::PI * n as f32)).cbrt(); // 體積守恆
            let bow = self.rng.dir() * self.rng.r(0.10, 0.45);
            for k in 0..n { let f = (k as f32 + 0.5 + self.rng.r(-0.48, 0.48)) / n as f32; let v = t.va.lerp(t.vb, f) + self.rng.dir() * 0.11 + bow * (f * (1.0 - f) * 4.0 - 0.5); let q = (q0 * self.rng.r(0.75, 1.18)).clamp(0.0004, 0.0042); self.add(t.a.lerp(t.b, f), v, q, 0); }
        }
    }
    pub fn finite(&self) -> bool { self.d.iter().all(|d| d.p.is_finite() && d.v.is_finite()) && self.th.iter().all(|t| t.a.is_finite() && t.b.is_finite()) && self.films.iter().all(|f| f.rows.iter().all(|r| r.pts.iter().all(|p| p.p.is_finite()))) }
}
