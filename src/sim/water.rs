//! 水面：風浪（解析的正弦波組）加上互動漣漪（高度場）。物理與畫面用同一份資料。
use crate::math::*;

pub const GN: usize = 384;
pub const CELL: f32 = 0.02;
pub const NW: usize = 24;

#[derive(Clone, Copy, Default)]
pub struct Wave { pub kx: f32, pub kz: f32, pub w: f32, pub amp: f32, pub ph: f32 }

#[derive(Clone)]
pub struct Water {
    pub t: f64,
    pub waves: [Wave; NW],
    /// 漣漪格的原點（格子座標，隨焦點捲動）
    pub ox: i32, pub oz: i32,
    pub h: Vec<f32>, vel: Vec<f32>, tmp: Vec<f32>,
    pub foam: Vec<f32>,
    pub wind: Vec2,
    acc: f32,
    calm: bool, sponge: [f32; GN],
}
impl Water {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng::new(seed ^ 77);
        let wind = vec2(0.86, 0.5).normalize();
        let mut waves = [Wave::default(); NW];
        for (i, w) in waves.iter_mut().enumerate() {
            // 小湖微風：波長 0.16～3.2 公尺，波高總和約 2 公分
            let f = i as f32 / (NW - 1) as f32;
            let len = 3.2 * (0.16f32 / 3.2).powf(f) * r.r(0.9, 1.1);
            let k = std::f32::consts::TAU / len;
            let a = r.n() * 0.55 + r.r(-0.25, 0.25);
            let d = vec2(wind.x * a.cos() - wind.y * a.sin(), wind.x * a.sin() + wind.y * a.cos());
            let om = (9.81 * k + 7.3e-5 * k * k * k).sqrt();
            *w = Wave { kx: d.x * k, kz: d.y * k, w: om, amp: 0.0105 * (len / 3.2).powf(1.05), ph: r.r(0.0, std::f32::consts::TAU) };
        }
        let n = GN * GN;
        Water { t: 0.0, waves, ox: -(GN as i32) / 2, oz: -(GN as i32), h: vec![0.0; n], vel: vec![0.0; n], tmp: vec![0.0; n], foam: vec![0.0; n], wind, acc: 0.0, calm: true,
            sponge: std::array::from_fn(|i| { let e = i.min(GN - 1 - i); if e < 24 { (24 - e) as f32 * 0.35 } else { 0.0 } }) }
    }
    /// 風的疏密：有些地方平靜、有些地方皺。畫面端用同一個式子。
    pub fn gust(&self, x: f32, z: f32) -> f32 {
        let t = self.t as f32;
        let a = (x * 0.061 + z * 0.113 + t * 0.05).sin() + (x * 0.127 - z * 0.049 + 1.7 - t * 0.037).sin() + 0.7 * (x * 0.031 + z * 0.29 + 0.6 + t * 0.03).sin();
        0.30 + 0.70 * smooth(-1.3, 1.6, a)
    }
    pub fn wave_h(&self, x: f32, z: f32) -> f32 {
        let t = self.t;
        let mut h = 0.0;
        for w in &self.waves { h += w.amp * ((w.kx * x + w.kz * z + w.ph) - ((w.w as f64 * t) % std::f64::consts::TAU) as f32).sin(); }
        h * self.gust(x, z)
    }
    fn cell(&self, x: f32, z: f32) -> Option<(usize, usize, f32, f32)> {
        let (gx, gz) = (x / CELL - self.ox as f32, z / CELL - self.oz as f32);
        if gx < 1.0 || gz < 1.0 || gx >= (GN - 2) as f32 || gz >= (GN - 2) as f32 { return None; }
        let (i, j) = (gx as usize, gz as usize);
        Some((i, j, gx - i as f32, gz - j as f32))
    }
    pub fn ripple(&self, x: f32, z: f32) -> f32 {
        let Some((i, j, u, v)) = self.cell(x, z) else { return 0.0 };
        let k = j * GN + i;
        let e = self.edge(i, j);
        e * ((self.h[k] * (1.0 - u) + self.h[k + 1] * u) * (1.0 - v) + (self.h[k + GN] * (1.0 - u) + self.h[k + GN + 1] * u) * v)
    }
    fn edge(&self, i: usize, j: usize) -> f32 {
        let d = i.min(j).min(GN - 1 - i).min(GN - 1 - j) as f32;
        (d / 10.0).min(1.0)
    }
    /// 水面高度（公尺）
    pub fn height(&self, x: f32, z: f32) -> f32 { self.wave_h(x, z) + self.ripple(x, z) }
    /// 對水面施加垂直速度脈衝：半徑 r，中心速度 dv（向上為正）；外圈反向補償，體積守恆
    pub fn push(&mut self, x: f32, z: f32, r: f32, dv: f32) {
        let r = r.max(CELL * 1.2);
        let Some((ci, cj, _, _)) = self.cell(x, z) else { return };
        if dv.abs() < 1e-7 { return; }
        self.calm = false;
        let n = (r * 2.2 / CELL).ceil() as i32;
        let mut sum = 0.0; let mut wsum = 0.0;
        for pass in 0..2 { for dj in -n..=n { for di in -n..=n {
            let (i, j) = (ci as i32 + di, cj as i32 + dj);
            if i < 1 || j < 1 || i >= GN as i32 - 1 || j >= GN as i32 - 1 { continue; }
            let px = (i + self.ox) as f32 * CELL - x; let pz = (j + self.oz) as f32 * CELL - z;
            let q = (px * px + pz * pz) / (r * r);
            let a = (-q * 1.6).exp(); let b = q * (-q).exp();
            if pass == 0 { sum += a; wsum += b; } else { self.vel[j as usize * GN + i as usize] += dv * (a - b * sum / wsum.max(1e-6)); }
        } } }
    }
    pub fn add_foam(&mut self, x: f32, z: f32, r: f32, a: f32) {
        let Some((ci, cj, _, _)) = self.cell(x, z) else { return };
        let n = (r * 1.5 / CELL).ceil() as i32;
        for dj in -n..=n { for di in -n..=n {
            let (i, j) = (ci as i32 + di, cj as i32 + dj);
            if i < 1 || j < 1 || i >= GN as i32 - 1 || j >= GN as i32 - 1 { continue; }
            let px = (i + self.ox) as f32 * CELL - x; let pz = (j + self.oz) as f32 * CELL - z;
            let f = &mut self.foam[j as usize * GN + i as usize];
            *f = (*f + a * (-(px * px + pz * pz) / (r * r)).exp()).min(1.0);
        } }
    }
    /// 讓漣漪格跟著焦點走（整格捲動，內容不變形）
    pub fn follow(&mut self, x: f32, z: f32) {
        let want = ((x / CELL) as i32 - GN as i32 / 2, (z / CELL) as i32 - GN as i32 / 2);
        let (dx, dz) = (want.0 - self.ox, want.1 - self.oz);
        if dx.abs() < 24 && dz.abs() < 24 { return; }
        let shift = |src: &Vec<f32>| { let mut o = vec![0.0; GN * GN];
            for j in 0..GN as i32 { let sj = j + dz; if sj < 0 || sj >= GN as i32 { continue; }
                for i in 0..GN as i32 { let si = i + dx; if si >= 0 && si < GN as i32 { o[(j as usize) * GN + i as usize] = src[sj as usize * GN + si as usize]; } } } o };
        self.h = shift(&self.h); self.vel = shift(&self.vel); self.foam = shift(&self.foam);
        self.ox = want.0; self.oz = want.1;
    }
    pub fn step(&mut self, dt: f32) {
        self.t += dt as f64;
        self.acc += dt;
        const H: f32 = 1.0 / 120.0;
        while self.acc >= H { self.acc -= H; self.ripple_step(H); }
    }
    /// 波動方程加黏滯：v' = c²∇²(h + ν v)。逐列切片運算，讓編譯器能向量化；整片平靜時略過。
    fn ripple_step(&mut self, dt: f32) {
        if self.calm { return; }
        const C2: f32 = 0.30; const NU: f32 = 0.0009;
        let g = C2 * dt / (CELL * CELL); let q = NU / C2;
        for (t, (h, v)) in self.tmp.iter_mut().zip(self.h.iter().zip(&self.vel)) { *t = h + q * v; }
        let mut act = 0.0f32;
        for j in 1..GN - 1 {
            let r = j * GN;
            let up = &self.tmp[r - GN..r]; let mid = &self.tmp[r..r + GN]; let dn = &self.tmp[r + GN..r + 2 * GN];
            let v = &mut self.vel[r..r + GN]; let h = &mut self.h[r..r + GN]; let sp = &self.sponge; let sj = self.sponge[j];
            let n = GN - 2;
            let (ul, uc, ur) = (&up[..n], &up[1..n + 1], &up[2..n + 2]); let (ml, mc, mr) = (&mid[..n], &mid[1..n + 1], &mid[2..n + 2]); let (dl, dc, dr) = (&dn[..n], &dn[1..n + 1], &dn[2..n + 2]);
            let (v, h, sp) = (&mut v[1..n + 1], &mut h[1..n + 1], &sp[1..n + 1]);
            let mut a = 0.0f32;
            for i in 0..n {
                let l = (ml[i] + mr[i] + uc[i] + dc[i]) * 0.6666667 + (ul[i] + ur[i] + dl[i] + dr[i]) * 0.16666667 - 3.3333333 * mc[i];
                let nv = (v[i] + g * l) * (1.0 - dt * (0.22 + sp[i].max(sj)));
                let nv = nv.max(-4.0).min(4.0); v[i] = nv;
                let nh = (h[i] + dt * nv) * (1.0 - dt * 0.05); h[i] = nh - 0.22 * (nh - nh.max(-0.055).min(0.045)); // 超過五、六公分就往回收：再陡的水面會崩落，不會一直長高
                a = a.max(nv.abs());
            }
            act = act.max(a);
        }
        let fd = 1.0 - dt * 0.8;
        for f in self.foam.iter_mut() { *f *= fd; }
        if act < 2e-5 { self.calm = true; }
    }
    pub fn energy(&self) -> f32 {
        let a = CELL * CELL * 1000.0;
        self.h.iter().map(|h| 0.5 * 9.81 * a * h * h).sum::<f32>() + self.vel.iter().map(|v| 0.5 * a * 0.05 * v * v).sum::<f32>()
    }
}
