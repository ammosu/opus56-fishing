//! 離水的魚身上的水：皮膚上一顆顆水珠受重力與魚身加速度拉動，克服附著力才開始滑，
//! 沿路留下水膜、吃掉遇到的水珠，流到腹底夠重了才滴落。水膜會慢慢流乾。
//! 座標：橫 = 從嘴到尾（全長比例），縱 q = 繞身體一圈，0 背、0.5 腹、1 回到背（前半是 side 那一側）。
use super::fish::{Body, N};
use super::spray::Spray;
use crate::gfx::fishmesh::{Ring, SMAX};
use crate::math::*;

pub const W: usize = 512; pub const H: usize = 256;
const TS: usize = 64; const TV: usize = 32; const MAX: usize = 900;
/// 水珠：位置、體積（立方毫米）、沿身軸與繞身的速度（公尺／秒）、是否在滑
#[derive(Clone, Copy)]
pub struct Bead { pub s: f32, pub q: f32, pub m: f32, pub v: Vec2, pub run: bool }
#[derive(Clone)]
pub struct Rill { pub d: Vec<Bead>, pub h: Vec<f32>, tab: Vec<Vec2>, pub girth: Vec<f32>, pv: [Vec3; N], rng: Rng, pub dripped: u32, fresh: bool }

/// 半徑（毫米）：扁扁攤在皮膚上的水珠，接觸面比同體積的半球大
pub fn radius(m: f32) -> f32 { 1.25 * (m * 0.4775).cbrt() }

impl Rill {
    pub fn new(seed: u64) -> Self {
        let mut tab = Vec::with_capacity((TS + 1) * (TV + 1)); let mut girth = vec![];
        for i in 0..=TS { let r = Ring::new(SMAX * i as f32 / TS as f32); girth.push(r.len()); for j in 0..=TV { let p = r.at(j as f32 / TV as f32); tab.push(vec2(p.y, p.z)); } }
        Rill { d: Vec::with_capacity(MAX), h: vec![0.0; W * H], tab, girth, pv: [Vec3::ZERO; N], rng: Rng::new(seed ^ 0x51ab), dripped: 0, fresh: true }
    }
    fn skin(&self, s: f32, v: f32) -> Vec2 {
        let (a, b) = ((s / SMAX).clamp(0.0, 0.9999) * TS as f32, v.clamp(0.0, 0.9999) * TV as f32); let (i, j) = (a as usize, b as usize); let (f, g) = (a.fract(), b.fract()); let t = |i: usize, j: usize| self.tab[i * (TV + 1) + j];
        t(i, j).lerp(t(i + 1, j), f).lerp(t(i, j + 1).lerp(t(i + 1, j + 1), f), g)
    }
    /// 半圈的長度（全長比例）
    pub fn half(&self, s: f32) -> f32 { let a = (s / SMAX).clamp(0.0, 0.9999) * TS as f32; let i = a as usize; lerp(self.girth[i], self.girth[i + 1], a.fract()).max(0.01) }
    fn wet_at(&self, s: f32, q: f32) -> f32 { let i = ((s / SMAX).clamp(0.0, 0.9999) * W as f32) as usize; let j = (q.rem_euclid(1.0) * H as f32) as usize % H; self.h[j * W + i] }
    /// 前進一小段（約 1/60 秒）。wet 是每一節還有多濕；level 是水面高度，水下的部分不算
    pub fn step(&mut self, b: &Body, wet: &[f32; N], level: f32, spray: &mut Spray, dt: f32) {
        if self.fresh { self.pv = b.v; self.fresh = false; }
        let acc: [Vec3; N] = std::array::from_fn(|k| ((b.v[k] - self.pv[k]) / dt).clamp_length_max(70.0)); self.pv = b.v;
        for h in self.h.iter_mut() { *h = (*h - dt * (1.0 * *h * *h + 0.09 * *h + 0.002)).max(0.0); } // 越薄流得越慢
        // 還在水裡或剛離水的那幾節整片裹著水
        for i in 0..W { let x = SMAX * (i as f32 + 0.5) / W as f32 * (N - 1) as f32; let k = (x as usize).min(N - 2); let w = lerp(wet[k], wet[k + 1], x - k as f32); if w > 0.90 { for j in 0..H { let c = &mut self.h[j * W + i]; *c = c.max(0.055 * smooth(0.88, 1.0, w)); } } }
        // 供水：剛離水時整片往下流，之後只剩鰓、嘴、鰭根慢慢滲出來
        for k in 0..N { if b.p[k].y < level { continue; } let r = 75.0 * wet[k].powi(6) + 1.3 * wet[k].max(0.12); let n = (r * dt + self.rng.f()) as usize;
            for _ in 0..n { if self.d.len() >= MAX { break; } let s = ((k as f32 + self.rng.r(-0.5, 0.5)) / (N - 1) as f32).clamp(0.01, SMAX - 0.005); let u = 0.46 * self.rng.f().powf(1.35); let q = if self.rng.f() < 0.5 { u } else { 1.0 - u }; let m = 0.25 + 5.0 * self.rng.f().powi(3) * (0.4 + 0.6 * wet[k]); self.d.push(Bead { s, q, m, v: Vec2::ZERO, run: false }); } }
        let mut d = std::mem::take(&mut self.d); let len = b.len;
        for p in d.iter_mut() {
            let x = p.s * (N - 1) as f32; let k = (x as usize).min(N - 2); let f = x - k as f32; let c = b.p[k].lerp(b.p[k + 1], f); if c.y < level { p.m = 0.0; continue; }
            let (sd, up, t) = (b.side[k].lerp(b.side[k + 1], f), b.up[k].lerp(b.up[k + 1], f), b.t[k].lerp(b.t[k + 1], f)); let g = Vec3::NEG_Y * 9.81 - acc[k].lerp(acc[k + 1], f);
            let (sg, v, dq) = if p.q < 0.5 { (1.0, p.q * 2.0, 1.0) } else { (-1.0, 2.0 - p.q * 2.0, -1.0) }; let e = 0.02; let (a0, a1) = (self.skin(p.s, v - e), self.skin(p.s, v + e)); let (b0, b1) = (self.skin(p.s - 0.012, v), self.skin(p.s + 0.012, v));
            let dv = a1 - a0; let ev = (sd * (sg * dv.x) + up * dv.y).normalize_or(-up); let ds = (b1 - b0) / 0.024; let es = (-t + sd * (sg * ds.x) + up * ds.y).normalize_or(-t); let no = { let n = es.cross(ev); if n.dot(sd * sg * dv.y.abs().max(0.02) - up * (dv.x * dv.y.signum())) < 0.0 { -n } else { n } };
            let gt = vec2(g.dot(es), g.dot(ev) * dq); let pull = g.dot(no); // gt 的第二軸朝 q 增加
            // 太重或被甩：離開皮膚，變成真的水滴
            let hang = p.m.powf(0.6667) * pull / 9.81; if hang > 6.0 { let r = (p.m * 0.2387).cbrt() * 0.001; let y = self.skin(p.s, v); let w = c + (sd * (sg * y.x) + up * y.y) * len + no * r; let bv = b.v[k].lerp(b.v[k + 1], f); spray.add(w, bv + es * p.v.x + ev * (p.v.y * dq), r.min(0.0042), 0); self.dripped += 1; p.m = 0.0; continue; }
            // 附著力與接觸線成正比；已經濕的地方比較滑
            let at = gt.length(); let wh = self.wet_at(p.s, p.q); let mc = if p.run { 0.9 } else { 2.3 } * lerp(1.0, 0.28, smooth(0.010, 0.050, wh)); let ratio = p.m.powf(0.6667) * at / 9.81 / mc; p.run = ratio > 1.0;
            if p.run && at > 1e-3 {
                let l = self.half(p.s) * len; let mut dir = gt / at; let o = vec2(-dir.y, dir.x); let pr = 0.0024; let hq = |a: Vec2| self.wet_at(p.s + a.x / len, p.q + a.y / (2.0 * l));
                // 鱗片與黏液讓路徑歪扭；旁邊已有水路就被吸過去
                let bend = 0.75 * noise2(p.s * len * 190.0, p.q * l * 380.0 + 7.0) + 1.6 * (hq(dir * pr + o * pr) - hq(dir * pr - o * pr)).clamp(-0.5, 0.5); dir = (dir + o * bend).normalize();
                let sp = (0.030 * (ratio - 1.0) + 0.006).min(0.38); p.v += (dir * sp - p.v) * damp(16.0, dt); let mv = p.v * dt; let n = ((mv.length() / 0.0007).ceil() as usize).clamp(1, 12); let r = radius(p.m) * 0.001;
                for _ in 0..n { p.s += mv.x / n as f32 / len; p.q = (p.q + mv.y / n as f32 / (2.0 * l)).rem_euclid(1.0); splat(&mut self.h, p.s, p.q, r * 0.95, 0.26 + 0.06 * p.m.min(6.0), len, l); }
                p.m -= 0.045 * p.m.cbrt() * mv.length() * 1000.0 * 0.22; if p.s <= 0.004 || p.s >= SMAX - 0.004 { p.s = p.s.clamp(0.004, SMAX - 0.004); p.v.x = 0.0; }
            } else { p.v *= 1.0 - damp(30.0, dt); p.m -= 0.012 * dt; }
        }
        // 滑動的水珠吃掉路上的
        let n = d.len(); for i in 0..n { if !d[i].run || d[i].m <= 0.0 { continue; } let l = self.half(d[i].s) * len * 2.0; let r = radius(d[i].m) * 0.001; for j in 0..n { if j == i || d[j].m <= 0.0 { continue; } let dx = (d[j].s - d[i].s) * len; if dx.abs() > 0.006 { continue; } let mut dy = (d[j].q - d[i].q).abs(); if dy > 0.5 { dy = 1.0 - dy; } let dy = dy * l; let rr = r + radius(d[j].m) * 0.0007; if dx * dx + dy * dy < rr * rr && d[j].m <= d[i].m { d[i].m += d[j].m; d[j].m = 0.0; } } }
        d.retain(|p| p.m > 0.12); self.d = d;
    }
    /// 給畫面用：水膜加上每顆水珠的凸起，0~255 對應 0~2 毫米
    pub fn image(&self, len: f32, out: &mut Vec<u8>) {
        let mut h = self.h.clone(); for p in &self.d { let r = radius(p.m); splat(&mut h, p.s, p.q, r * 0.0012, r * 0.62, len, self.half(p.s) * len); }
        out.clear(); out.extend(h.iter().map(|x| (x * 127.5).min(255.0) as u8));
    }
}
/// 在水膜圖上抹一點；r 是半徑（公尺）、t 是厚度（毫米）
fn splat(h: &mut [f32], s: f32, q: f32, r: f32, t: f32, len: f32, half: f32) {
    let (cx, cy) = (SMAX * len / W as f32, 2.0 * half / H as f32); let (x, y) = (s / SMAX * W as f32 - 0.5, q * H as f32 - 0.5); let r = r.max(0.0011); let (nx, ny) = ((r / cx).ceil() as i32, ((r / cy).ceil() as i32).min(H as i32 / 4));
    for j in -ny..=ny + 1 { for i in -nx..=nx + 1 { let (ix, iy) = (x.floor() as i32 + i, y.floor() as i32 + j); if ix < 0 || ix >= W as i32 { continue; } let (dx, dy) = ((ix as f32 - x) * cx / r, (iy as f32 - y) * cy / r); let e = 1.0 - dx * dx - dy * dy; if e > 0.0 { let c = &mut h[iy.rem_euclid(H as i32) as usize * W + ix as usize]; *c = c.max(t * e.sqrt()); } } }
}
