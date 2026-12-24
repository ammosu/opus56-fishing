//! 釣組：會彎的竿（隱式彈性梁）、質點鏈釣線、捲線器與拖曳力、兩質點剛體的餌。
use super::{chain::*, terrain, water::Water};
use crate::math::*;

pub const RN: usize = 14;            // 竿節點（0、1 固定在手上）
const RF: usize = RN - 2;
pub const LS: usize = 40;            // 線段數
pub const ROD_LEN: f32 = 1.98;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LureKind { Popper, Minnow }

#[derive(Clone, Copy)]
pub struct LureSpec { pub kind: LureKind, pub len: f32, pub mass: f32, pub vol: f32, pub rad: f32, pub cup: f32, pub lip: f32, pub tail_mass: f32, pub cb: f32 }
impl LureSpec {
    pub fn of(kind: LureKind) -> Self { match kind {
        // 浮力中心在 0.434，重心只比它後面一點：靜止時尾巴略沉、幾乎平浮
        LureKind::Popper => LureSpec { kind, len: 0.076, mass: 0.0118, vol: 0.0118 / 1000.0 * 1.62, rad: 0.0098, cup: 1.0, lip: 0.0, tail_mass: 0.485, cb: 0.45 },
        LureKind::Minnow => LureSpec { kind, len: 0.095, mass: 0.0125, vol: 0.0125 / 1000.0 * 1.045, rad: 0.0082, cup: 0.0, lip: 1.0, tail_mass: 0.46, cb: 0.50 },
    } }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hand { pub pos: Vec3, pub dir: Vec3 }

#[derive(Clone)]
pub struct Tackle {
    pub rod: [Vec3; RN], rod_v: [Vec3; RN], rod_m: [f32; RN],
    kfull: [[f32; RN]; RN], ainv: [[f32; RF]; RF], a_dt: f32,
    pub line: [Vec3; LS + 1], pub line_v: [Vec3; LS + 1], frac: [f32; LS],
    line0: [Vec3; LS + 1], rod0: [Vec3; RN],
    pub spec: LureSpec,
    /// 餌：前環與尾環
    pub nose: Vec3, pub tail: Vec3, pub nose_v: Vec3, pub tail_v: Vec3, nose0: Vec3, tail0: Vec3,
    pub roll: f32, pub roll_v: f32, pub wob: f32, pub lure_sub: f32, pub cup_sub: f32,
    /// 竿尖外的線長
    pub out: f32,
    pub reel_rate: f32, pub drag_set: f32, pub spool_v: f32, pub bail_open: bool, /// 拋投時手指壓線杯的力（牛頓）
    pub finger: f32,
    /// 捲線器轉子角度與收線累計（畫面與聲音用）
    pub rotor: f32, pub osc: f32,
    pub tension: f32, pub tension_max: f32, pub strength: f32, pub broken: bool,
    pub force: [f32; 96], env_h: [f32; LS + 1], env_g: [f32; LS + 1], near_solid: bool,
}

/// 竿的抗彎剛度 EI（N·m²），s 為 0（握把）～1（竿尖）
fn rod_ei(s: f32) -> f32 { 62.0 * (1.0 - 0.9 * s).powf(2.6) + 0.35 }

impl Tackle {
    pub fn new(hand: Hand, kind: LureKind) -> Self {
        let l = ROD_LEN / (RN - 1) as f32;
        let mut m = [0.0; RN];
        for (i, m) in m.iter_mut().enumerate() { let s = i as f32 / (RN - 1) as f32; *m = 0.0145 * (1.0 - 0.93 * s).powf(1.5) + 0.0010; }
        let mut k = [[0.0f32; RN]; RN];
        for i in 1..RN - 1 {
            let b = rod_ei(i as f32 / (RN - 1) as f32) / (l * l * l);
            let g = [(i - 1, 1.0), (i, -2.0), (i + 1, 1.0)];
            for (a, x) in g { for (c, y) in g { k[a][c] += b * x * y; } }
        }
        let mut w = [0.0; LS]; let mut tot = 0.0;
        for (j, w) in w.iter_mut().enumerate() { let s = (j as f32 + 0.5) / LS as f32; *w = 0.25 + (std::f32::consts::PI * s).sin(); tot += *w; }
        for w in &mut w { *w /= tot; }
        let z = Vec3::ZERO;
        let mut t = Tackle { rod: [z; RN], rod_v: [z; RN], rod_m: m, kfull: k, ainv: [[0.0; RF]; RF], a_dt: 0.0, line: [z; LS + 1], line_v: [z; LS + 1], frac: w, line0: [z; LS + 1], rod0: [z; RN],
            spec: LureSpec::of(kind), nose: z, tail: z, nose_v: z, tail_v: z, nose0: z, tail0: z, roll: 0.0, roll_v: 0.0, wob: 0.0, lure_sub: 0.0, cup_sub: 0.0,
            out: 0.55, reel_rate: 0.0, drag_set: 8.5, spool_v: 0.0, bail_open: false, finger: 0.0, rotor: 0.0, osc: 0.0, tension: 0.0, tension_max: 0.0, strength: 48.0, broken: false, force: [0.0; 96], env_h: [0.0; LS + 1], env_g: [-99.0; LS + 1], near_solid: false };
        t.reset(hand); t
    }
    /// 收到竿尖下，準備再拋
    pub fn reset(&mut self, h: Hand) {
        let l = ROD_LEN / (RN - 1) as f32;
        for i in 0..RN { self.rod[i] = h.pos + h.dir * (l * i as f32); self.rod_v[i] = Vec3::ZERO; }
        self.out = 0.55; let tip = self.rod[RN - 1];
        for j in 0..=LS { self.line[j] = tip - Vec3::Y * (self.out * j as f32 / LS as f32); self.line_v[j] = Vec3::ZERO; }
        // 竿子壓得低時，竿尖下可能就是泥岸：線和餌躺在地面上，不能生在土裡再被頂出來
        let lay = |p: Vec3, up: f32| vec3(p.x, p.y.max(terrain::height(p.x, p.z) + up), p.z); for p in &mut self.line[1..] { *p = lay(*p, 0.004); }
        self.nose = lay(self.line[LS], self.spec.rad + 0.002); self.line[LS] = self.nose; self.out = self.out.max(self.nose.distance(tip) + 0.02);
        let t = self.nose - Vec3::Y * self.spec.len; self.tail = lay(t, self.spec.rad + 0.002); if self.tail.distance(t) > 1e-4 { let d = vec3(h.dir.x, 0.0, h.dir.z).normalize_or(Vec3::X); let q = self.nose + d * self.spec.len; self.tail = lay(q, self.spec.rad + 0.002); self.tail = self.nose + (self.tail - self.nose).normalize_or(d) * self.spec.len; }
        self.nose_v = Vec3::ZERO; self.tail_v = Vec3::ZERO;
        self.spool_v = 0.0; self.reel_rate = 0.0; self.bail_open = false; self.broken = false; self.tension = 0.0;
    }
    /// 出手前手會順著擺動微調，讓餌穩穩垂著
    pub fn steady(&mut self, dt: f32) { let v = self.rod_v[RN - 1]; let k = 1.0 - (-5.0 * dt).exp(); self.nose_v += (v - self.nose_v) * k; self.tail_v += (v - self.tail_v) * k; }
    /// 餌相對竿尖晃得多快
    pub fn swing(&self) -> f32 { (self.lure_vel() - self.rod_v[RN - 1]).length() }
    pub fn tip(&self) -> Vec3 { self.rod[RN - 1] }
    pub fn lure_mid(&self) -> Vec3 { (self.nose + self.tail) * 0.5 }
    pub fn lure_vel(&self) -> Vec3 { (self.nose_v + self.tail_v) * 0.5 }
    pub fn axis(&self) -> Vec3 { (self.nose - self.tail).normalize_or(Vec3::Z) }
    pub fn path_len(&self) -> f32 { (0..LS).map(|j| self.line[j].distance(self.line[j + 1])).sum() }
    const BETA: f32 = 0.0035;
    fn factor(&mut self, dt: f32) {
        // A = M/dt² + γK 的反矩陣（只算一次）
        let g = 1.0 + Self::BETA / dt;
        let mut a = [[0f64; 2 * RF]; RF];
        for i in 0..RF { for j in 0..RF { a[i][j] = (g * self.kfull[i + 2][j + 2]) as f64; } a[i][i] += (self.rod_m[i + 2] / (dt * dt)) as f64; a[i][RF + i] = 1.0; }
        for i in 0..RF { let p = 1.0 / a[i][i]; for x in a[i].iter_mut() { *x *= p; }
            for r in 0..RF { if r != i { let q = a[r][i]; if q != 0.0 { for c in 0..2 * RF { let y = a[i][c]; a[r][c] -= q * y; } } } } }
        for i in 0..RF { for j in 0..RF { self.ainv[i][j] = a[i][RF + j] as f32; } }
        self.a_dt = dt;
    }
    /// 每刻取樣一次線與餌附近的水面、地面高度
    pub fn sample_env(&mut self, w: &Water) {
        self.near_solid = terrain::solid(self.nose, 0.4).is_some();
        for j in 0..=LS { let p = self.line[j]; self.env_h[j] = if p.y > 0.30 || p.y < -0.30 { 0.0 } else { w.height(p.x, p.z) }; self.env_g[j] = if j % 4 == 0 { terrain::height(p.x, p.z) } else { 0.0 }; }
        for j in 0..LS { let k = j / 4 * 4; self.env_g[j] = lerp(self.env_g[k], self.env_g[k + 4], (j - k) as f32 / 4.0); }
    }
    pub fn predict(&mut self, dt: f32, h: Hand, w: &Water, wind: Vec3) {
        if self.a_dt != dt { self.factor(dt); }
        // 竿：隱式彈性梁
        let l = ROD_LEN / (RN - 1) as f32;
        self.rod0 = self.rod;
        let old = self.rod;
        self.rod[0] = h.pos; self.rod[1] = h.pos + h.dir * l;
        let (g, bd) = (1.0 + Self::BETA / dt, Self::BETA / dt);
        let mut rhs = [Vec3::ZERO; RF];
        for i in 0..RF {
            let n = i + 2; let m = self.rod_m[n] / (dt * dt);
            let mut r = (old[n] + self.rod_v[n] * dt - Vec3::Y * (9.81 * dt * dt)) * m;
            r -= (self.rod[0] * self.kfull[n][0] + self.rod[1] * self.kfull[n][1]) * g;
            for j in 0..RN { r += old[j] * (self.kfull[n][j] * bd); }
            rhs[i] = r;
        }
        for i in 0..RF { let mut x = Vec3::ZERO; for j in 0..RF { x += rhs[j] * self.ainv[i][j]; } self.rod[i + 2] = x; }

        // 線：重力、空氣阻力、水阻力、浮在水面
        self.line0 = self.line;
        for j in 1..LS {
            let ln = self.out * 0.5 * (self.frac[j - 1] + self.frac[j]);
            let m = self.node_mass(j);
            let p = self.line[j]; let mut v = self.line_v[j];
            let depth = self.env_h[j] - p.y;
            if depth > -0.0015 {
                // 編織線會浮；水的阻力很大（隱式）
                v.y += (if depth > 0.004 { 1.2 } else { -9.81 * 0.35 }) * dt;
                let k = (0.5 * RHOW * 1.2 * 0.00022 * ln * v.length() + 0.012 * ln) * dt / m;
                v /= 1.0 + k;
                if depth < 0.004 { v.y /= 1.0 + 60.0 * dt; }
            } else {
                v.y -= 9.81 * dt;
                let rel = v - wind;
                let k = (0.5 * 1.2 * 1.15 * 0.00022 * ln * rel.length() + 2e-5 * ln) * dt / m;
                v = wind + rel / (1.0 + k);
            }
            let gnd = self.env_g[j] + 0.003;
            if p.y < gnd { v *= 0.8; if v.y < 0.0 { v.y = 0.0; } self.line[j].y = gnd; self.line0[j].y = gnd; }
            self.line_v[j] = v; self.line[j] += v * dt;
        }
        self.lure_forces(dt, w);
        self.nose0 = self.nose; self.tail0 = self.tail;
        if self.bail_open {
            // 拋投：線一圈圈脫出線杯，沒有慣量，只有出線的摩擦（隨速度平方增加）
            let d = self.nose - self.rod[RN - 1]; let u = d.normalize_or(Vec3::ZERO); let v = self.nose_v.dot(u).max(0.0);
            let brake = (0.02 + 0.00016 * v * v + self.finger) * dt / self.spec.mass;
            self.nose_v -= u * brake.min(v); self.tail_v -= u * brake.min(v);
            self.out = self.out.max((d + self.nose_v * dt).length() * 1.004 + 0.02);
        }
        self.nose += self.nose_v * dt; self.tail += self.tail_v * dt;
    }
    fn node_mass(&self, j: usize) -> f32 { let ln = self.out * 0.5 * (self.frac[j - 1] + self.frac[j]); 0.00019 * ln + 2.0e-5 }
    pub fn lure_masses(&self) -> (f32, f32) { let am = 1.0 + 0.9 * self.lure_sub; (self.spec.mass * (1.0 - self.spec.tail_mass) * am, self.spec.mass * self.spec.tail_mass * am) }
    fn lure_forces(&mut self, dt: f32, w: &Water) {
        let s = self.spec; let ax = self.axis();
        let (mn, mt) = self.lure_masses();
        let (mut fnose, mut ftail) = (Vec3::Y * (-9.81 * s.mass * (1.0 - s.tail_mass)), Vec3::Y * (-9.81 * s.mass * s.tail_mass));
        let vm = self.lure_vel(); let fwd = vm.dot(ax);
        // 五個取樣點：分段的浮力與阻力
        const F: [f32; 5] = [0.08, 0.28, 0.5, 0.72, 0.92];
        let volw = [0.22, 0.26, 0.24, 0.17, 0.11];
        let mut wet = 0.0; let mut first = 0.0;
        for (i, &f) in F.iter().enumerate() {
            let f2 = (f + (s.cb - 0.45)).clamp(0.0, 1.0);
            let p = self.nose.lerp(self.tail, f); let v = self.nose_v.lerp(self.tail_v, f);
            let h = w.height(p.x, p.z);
            let sub = ((h - p.y) / (2.0 * s.rad) + 0.5).clamp(0.0, 1.0);
            wet += sub * 0.2; if i == 0 { first = sub; }
            let b = Vec3::Y * (9.81 * RHOW * s.vol * volw[i] * sub);
            let vx = ax * v.dot(ax); let vn = v - vx;
            let a_n = 2.0 * s.rad * s.len * 0.2;
            let rho = lerp(1.2, RHOW, sub);
            let kn = 0.5 * rho * lerp(0.55, 1.1, sub) * a_n * vn.length() + (0.30 + if i == 4 { 0.5 } else { 0.0 }) * sub * 0.2; // 線性項含三本鉤與尾羽的拖曳
            let kx = 0.5 * rho * 0.10 * a_n * vx.length() + 0.01 * sub * 0.2;
            let m = s.mass * 0.5;
            let d = -(vn * (kn / (1.0 + kn * dt / m * 1.5)) + vx * (kx / (1.0 + kx * dt / m * 1.5)));
            let fsum = d; fnose += fsum * (1.0 - f) + b * (1.0 - f2); ftail += fsum * f + b * f2;
        }
        self.lure_sub = wet; self.cup_sub = first;
        if s.cup > 0.0 && first > 0.0 {
            // 凹面嘴：往前推水時阻力很大
            let v = self.nose_v.dot(ax).max(0.0);
            let k = 0.5 * RHOW * 1.25 * 4.2e-4 * v * first;
            fnose -= ax * (v * k / (1.0 + k * dt / mn));
        }
        if s.lip > 0.0 && wet > 0.2 {
            // 舌板：前進時把頭往下壓並左右擺
            let v = fwd.clamp(0.0, 4.0);
            let q = 0.5 * RHOW * v * v;
            let side = ax.cross(Vec3::Y).normalize_or(Vec3::X);
            self.wob = (self.wob + std::f32::consts::TAU * (4.2 * v + 0.2) * dt) % std::f32::consts::TAU;
            let dn = side.cross(ax).normalize_or(Vec3::Y);
            fnose -= dn * (q * 2.3e-4 * wet);
            fnose += side * (self.wob.sin() * q * 3.2e-4 * wet);
            self.roll_v += (self.wob.cos() * (v * 260.0).min(300.0)) * dt;
        }
        self.roll_v += (-520.0 * self.roll.sin() * (0.25 + wet) - 12.0 * self.roll_v) * dt;
        self.roll += self.roll_v * dt;
        self.nose_v += fnose / mn * dt; self.tail_v += ftail / mt * dt;
        for (p, v) in [(&mut self.nose, &mut self.nose_v), (&mut self.tail, &mut self.tail_v)] {
            let g = self.env_g[LS] + s.rad;
            if p.y < g { p.y = g; if v.y < 0.0 { v.y *= -0.15; } v.x *= 1.0 - (14.0 * dt).min(0.9); v.z *= 1.0 - (14.0 * dt).min(0.9); }
            // 撞到石頭或沉木
            if self.near_solid && let Some((d, n)) = terrain::solid(*p, 0.05) { let pen = s.rad - d; if pen > 0.0 { *p += n * pen.min(0.01); let vn = v.dot(n); if vn < 0.0 { *v -= n * (vn * 1.25); } *v *= 1.0 - (6.0 * dt).min(0.5); } }
        }
    }
    /// 把釣組寫進鏈：n[0] 竿尖、n[1] 餌前環、n[2] 餌尾環（之後可再接魚的脊椎）。
    /// 第 0 段是整條線：只能拉、有彈性，張力由直接解得到，不受線節點極輕的質量影響。
    pub fn gather(&self, n: &mut Vec<Node>, l: &mut Vec<Link>, dt: f32) {
        n.clear(); l.clear();
        let dt2 = dt * dt; let id = Mat3::IDENTITY;
        n.push(Node::new(self.rod[RN - 1], id * self.ainv[RF - 1][RF - 1]));
        let (mn, mt) = self.lure_masses();
        n.push(Node::new(self.nose, id * (dt2 / mn)));
        n.push(Node::new(self.tail, id * (dt2 / mt)));
        l.push(Link { rest: self.out, soft: self.out / 2400.0, pull_only: true });
        l.push(Link { rest: self.spec.len, soft: 0.0, pull_only: false });
    }
    pub fn scatter(&mut self, n: &[Node], f: &[f32], dt: f32) {
        // 竿尖受到的力由位移與順應性反推，套到整支竿
        let tipf = (n[0].x - self.rod[RN - 1]) / self.ainv[RF - 1][RF - 1];
        for i in 0..RF { self.rod[i + 2] += tipf * self.ainv[i][RF - 1]; }
        // 竿身不會伸長
        let l = ROD_LEN / (RN - 1) as f32;
        for i in 2..RN { let d = (self.rod[i] - self.rod[i - 1]).normalize_or(Vec3::Y); self.rod[i] = self.rod[i - 1] + d * l; }
        for i in 0..RN { self.rod_v[i] = (self.rod[i] - self.rod0[i]) / dt; }
        self.nose = n[1].x; self.tail = n[2].x;
        self.nose_v = (self.nose - self.nose0) / dt; self.tail_v = (self.tail - self.tail0) / dt;
        self.line[0] = self.rod[RN - 1]; self.line[LS] = self.nose; self.line_v[LS] = self.nose_v;
        // 線節點：不可伸長、可以垂下。從兩端各掃一次，把超過段長的拉回
        let r = |j: usize, o: f32, fr: &[f32; LS]| o * fr[j];
        for pass in 0..4 {
            if pass % 2 == 0 { for j in 1..LS { let d = self.line[j] - self.line[j - 1]; let len = d.length(); let q = r(j - 1, self.out, &self.frac); if len > q { self.line[j] -= d * (1.0 - q / len); } } }
            else { for j in (1..LS).rev() { let d = self.line[j] - self.line[j + 1]; let len = d.length(); let q = r(j, self.out, &self.frac); if len > q { self.line[j] -= d * (1.0 - q / len); } } }
        }
        for j in 1..LS { self.line_v[j] = ((self.line[j] - self.line0[j]) / dt).clamp_length_max(60.0) * 0.9995; }
        self.force[..f.len().min(96)].copy_from_slice(&f[..f.len().min(96)]);
        let t = f[0].max(0.0);
        self.tension += (t - self.tension) * damp(220.0, dt);
        self.tension_max = self.tension_max.max(self.tension);
        // 捲線器：拖曳力是有慣量的摩擦離合器
        if self.bail_open { self.spool_v = 0.0; } else { self.spool_v = (self.spool_v + (t - self.drag_set) / 0.03 * dt).max(0.0); }
        self.out = (self.out + (self.spool_v - self.reel_rate) * dt).max(0.30);
        self.rotor = (self.rotor + self.reel_rate / 0.145 * std::f32::consts::TAU * dt) % (std::f32::consts::TAU * 1000.0);
        self.osc += self.reel_rate * dt;
        if self.tension > self.strength { self.broken = true; }
    }
    /// 鉤在嘴上的餌往回倒時會靠在魚頭外面，不會穿進去：把餌身三個點推出頭部的橢圓截面
    pub fn rest_on(&mut self, b: &super::fish::Body) {
        for f in [0.0f32, 0.35, 0.7] {
            let q = self.nose.lerp(self.tail, f); let mut best = (f32::MAX, 0usize, 0.0f32);
            for i in 0..6 { let d = b.p[i + 1] - b.p[i]; let u = ((q - b.p[i]).dot(d) / d.length_squared().max(1e-8)).clamp(0.0, 1.0); let e = (b.p[i] + d * u).distance(q); if e < best.0 { best = (e, i, u); } }
            let (_, i, u) = best; if i == 0 && u <= 0.0 { continue; }
            let d = q - b.p[i].lerp(b.p[i + 1], u); let (s, up) = (b.side[i], b.up[i]); let (rs, ru) = (lerp(b.hw[i], b.hw[i + 1], u) + self.spec.rad, lerp(b.hh[i], b.hh[i + 1], u) + self.spec.rad);
            let (x, y) = (d.dot(s), d.dot(up)); let e = ((x / rs).powi(2) + (y / ru).powi(2)).sqrt(); if e >= 1.0 { continue; }
            // 往最近的皮膚推；正好在中線上時往側邊滑
            let g = s * ((x + 0.002 * if x < 0.0 { -1.0 } else { 1.0 }) / (rs * rs)) + up * (y / (ru * ru)); let n = g.normalize_or(s); let pen = (1.0 - e) * rs.min(ru);
            self.nose += n * pen.min(0.004); let vn = (self.nose_v - b.v[i]).dot(n); if vn < 0.0 { self.nose_v -= n * vn; }
        }
        self.line[LS] = self.nose;
    }
    pub fn finite(&self) -> bool { self.line.iter().chain(self.rod.iter()).all(|p| p.is_finite()) && self.nose.is_finite() && self.tail.is_finite() }
    pub fn rod_bend(&self) -> f32 { (self.rod[1] - self.rod[0]).normalize().angle_between((self.rod[RN - 1] - self.rod[RN - 2]).normalize()) }
}
const RHOW: f32 = 1000.0;
