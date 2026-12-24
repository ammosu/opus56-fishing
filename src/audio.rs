//! 聲音：全部即時合成，由遊戲事件與狀態驅動。原生、網頁、錄影共用同一份。
use crate::{game::*, math::*, sim::{Event, SUBS}};

#[derive(Clone, Copy, PartialEq)]
enum K { Tone, Noise }
/// 一個短聲：正弦或帶通噪音，頻率從 f0 滑到 f1，起音 atk、指數衰減 dec
#[derive(Clone, Copy)]
struct Voice { k: K, wait: f32, t: f32, atk: f32, dec: f32, f0: f32, f1: f32, q: f32, amp: f32, pan: f32, ph: f32, a: f32, b: f32 }

pub struct Synth {
    sr: f32, rng: Rng, v: Vec<Voice>, t: f32,
    // 連續聲的目標與目前值：0 收線 1 出線 2 張力 3 水下
    goal: [f32; 4], cur: [f32; 4],
    lap: [f32; 4], wind: [f32; 3], leaf: [f32; 4], gear: [f32; 2], crick: [(f32, f32, f32, f32); 4], echo: Vec<[f32; 2]>, ei: usize, el: [f32; 2], line: [f32; 2], crank: f32, lp: [f32; 4],
    last_phase: Phase, handle: f32, spool: f32, bird: f32, bub: f32, cam: (Vec3, Vec3),
}
impl Synth {
    pub fn new(sr: f32) -> Self { Synth { sr, rng: Rng::new(77), v: Vec::with_capacity(160), t: 0.0, goal: [0.0; 4], cur: [0.0; 4], lap: [0.0; 4], wind: [0.0; 3], leaf: [0.0; 4], gear: [0.0; 2], crick: [(0.3, 0.0, 4480.0, -0.7), (0.9, 0.0, 3950.0, 0.5), (1.7, 0.0, 5230.0, 0.85), (2.4, 0.0, 4720.0, -0.2)], echo: vec![[0.0; 2]; (sr * 0.95) as usize], ei: 0, el: [0.0; 2], line: [0.0; 2], crank: 0.0, lp: [0.0; 4], last_phase: Phase::Ready, handle: 0.0, spool: 0.0, bird: 1.5, bub: 0.5, cam: (Vec3::ZERO, Vec3::NEG_Z) } }
    fn add(&mut self, k: K, wait: f32, atk: f32, dec: f32, f0: f32, f1: f32, q: f32, amp: f32, pan: f32) { if self.v.len() < 150 && amp > 1e-4 { self.v.push(Voice { k, wait, t: 0.0, atk, dec, f0, f1, q, amp, pan, ph: 0.0, a: 0.0, b: 0.0 }); } }
    fn at(&self, p: Vec3) -> (f32, f32) { let d = p - self.cam.0; let l = d.length(); let r = self.cam.1.cross(Vec3::Y).normalize_or(Vec3::X); (1.0 / (1.0 + l / 5.0), (d.dot(r) / l.max(0.3)).clamp(-0.8, 0.8)) }
    /// 氣泡聲：半徑越小音越高，浮升時音調略升
    fn bubbles(&mut self, n: usize, lo: f32, hi: f32, spread: f32, amp: f32, pan: f32) { for _ in 0..n { let f = self.rng.r(lo, hi); let w = self.rng.f() * spread; let d = 9.0 / f + 0.006; let a = amp * self.rng.r(0.3, 1.0); let up = self.rng.r(1.1, 1.5); self.add(K::Tone, w, 0.001, d, f, f * up, 0.0, a, pan); } }
    /// 每格呼叫：把這一格的事件與狀態變成聲音
    pub fn feed(&mut self, g: &Game, dt: f32) {
        self.cam = (g.cam.pos, g.cam.dir); let tk = &g.w.tk; let _ = SUBS;
        let under = g.cam.pos.y < g.w.water.height(g.cam.pos.x, g.cam.pos.z);
        self.goal = [tk.reel_rate, tk.spool_v, smooth(5.0, 24.0, tk.tension), under as u32 as f32];
        for e in &g.ev { match *e {
            Event::Land { p, v } => { let (a, pan) = self.at(p); let k = (v / 12.0).min(1.2); self.add(K::Noise, 0.0, 0.002, 0.06, 2100.0, 600.0, 0.9, 1.1 * a * k, pan); self.add(K::Tone, 0.01, 0.002, 0.045, 260.0, 520.0, 0.0, 0.8 * a * k, pan); self.bubbles(4, 500.0, 1500.0, 0.16, 0.16 * a * k, pan); }
            Event::Pop { p, k } => { let (a, pan) = self.at(p); let k = k.min(1.3); self.add(K::Tone, 0.0, 0.004, 0.040, 170.0, 430.0, 0.0, 1.5 * a * k.sqrt(), pan); self.add(K::Tone, 0.012, 0.002, 0.022, 420.0, 900.0, 0.0, 0.6 * a * k, pan); self.add(K::Noise, 0.01, 0.004, 0.07, 1300.0, 600.0, 1.0, 0.45 * a * k, pan); self.bubbles(5, 600.0, 1900.0, 0.28, 0.13 * a, pan); }
            Event::Strike { p, k } => { let (a, pan) = self.at(p); let k = (k / 2.0).clamp(0.5, 1.5); self.add(K::Noise, 0.0, 0.006, 0.17, 900.0, 260.0, 0.7, 2.6 * a * k, pan); self.add(K::Tone, 0.0, 0.008, 0.07, 95.0, 190.0, 0.0, 1.8 * a * k, pan); self.bubbles(14, 300.0, 1600.0, 0.5, 0.25 * a, pan); }
            Event::Breach { p, k } | Event::Splash { p, k } => { let (a, pan) = self.at(p); let k = (k / 4.0).min(1.5); if k > 0.12 { self.add(K::Noise, 0.0, 0.008, 0.07 + 0.12 * k, 1500.0, 380.0, 0.6, 1.5 * a * k, pan); self.bubbles((6.0 * k) as usize + 1, 350.0, 1900.0, 0.35, 0.18 * a * k.sqrt(), pan); if k > 0.5 && self.v.len() < 90 { self.bubbles((9.0 * k) as usize, 1500.0, 5200.0, 1.1, 0.055 * a, pan); self.add(K::Tone, 0.0, 0.010, 0.055, 120.0, 70.0, 0.0, 0.8 * a * k, pan); } } }
            Event::Plop { p, n } => { let (a, pan) = self.at(p); self.bubbles((n as usize / 6).clamp(1, 4), 1000.0, 3600.0, 0.08, 0.05 * a, pan); }
            Event::HookSet => { self.add(K::Noise, 0.0, 0.002, 0.03, 700.0, 300.0, 1.0, 0.25, 0.1); self.add(K::Tone, 0.0, 0.002, 0.10, 150.0, 118.0, 0.0, 0.22, 0.1); }
            Event::Broke => { self.add(K::Noise, 0.0, 0.0005, 0.012, 4200.0, 1800.0, 0.8, 1.2, 0.1); self.add(K::Tone, 0.0, 0.001, 0.09, 190.0, 90.0, 0.0, 0.35, 0.1); }
            Event::Thrown => self.add(K::Tone, 0.0, 0.002, 0.08, 160.0, 105.0, 0.0, 0.25, 0.1),
            Event::Bump { .. } => self.add(K::Noise, 0.0, 0.001, 0.02, 500.0, 300.0, 2.0, 0.2, 0.0),
        } }
        if g.phase != self.last_phase { match g.phase {
            Phase::Swing => { self.add(K::Noise, 0.02, 0.10, 0.07, 420.0, 1500.0, 1.6, 0.9, 0.2); }
            Phase::Flight => { self.add(K::Noise, 0.0, 0.03, 0.40, 2600.0, 1500.0, 1.4, 0.16, 0.1); }
            Phase::Fishing if self.last_phase == Phase::Flight => { self.add(K::Noise, 0.12, 0.0005, 0.010, 2600.0, 2200.0, 3.0, 0.5, 0.1); self.add(K::Tone, 0.12, 0.0005, 0.012, 1750.0, 1700.0, 0.0, 0.10, 0.1); }
            _ => {} } self.last_phase = g.phase; }
        // 捲線器齒輪聲與拖曳喀喀聲：跟著真正收放的線長響
        self.handle += tk.reel_rate * dt; while self.handle > 0.036 { self.handle -= 0.036; let a = self.rng.r(0.5, 1.0); let w = self.rng.f() * dt; let f = self.rng.r(1900.0, 2700.0); self.add(K::Noise, w, 0.0003, 0.0035, f, f * 0.9, 4.0, 0.075 * a, 0.15); }
        self.spool += tk.spool_v * dt; let mut n = 0; while self.spool > 0.011 { self.spool -= 0.011; n += 1; if n < 10 { let w = dt * n as f32 / (tk.spool_v * dt / 0.011).max(1.0); self.add(K::Tone, w, 0.0002, 0.0035, 3300.0, 3100.0, 0.0, 0.16, 0.15); self.add(K::Noise, w, 0.0002, 0.002, 5200.0, 4200.0, 1.5, 0.12, 0.15); } }
        // 鳥：幾種叫法，遠近左右不同
        self.bird -= dt; if self.bird < 0.0 { self.bird = self.rng.r(1.6, 6.5); let kind = (self.rng.f() * 3.0) as u32; let pan = self.rng.r(-0.9, 0.9); let a = self.rng.r(0.010, 0.035); let f = self.rng.r(2600.0, 4600.0); let n = 2 + (self.rng.f() * 4.0) as u32;
            for i in 0..n { let w = i as f32 * [0.13, 0.24, 0.085][kind as usize]; let (f0, f1, d) = match kind { 0 => (f * 1.25, f * 0.85, 0.035), 1 => (f * 0.8, f * (1.05 + 0.1 * (i % 2) as f32), 0.070), _ => (f, f * 1.12, 0.022) }; self.add(K::Tone, w, 0.012, d, f0, f1, 0.0, a, pan); self.add(K::Tone, w + 0.19, 0.03, d * 2.2, f0, f1, 0.0, a * 0.22, -pan * 0.5); } }
        // 岸邊輕拍的小水聲
        self.bub -= dt; if self.bub < 0.0 { self.bub = self.rng.r(0.25, 1.6); let pan = self.rng.r(-0.7, 0.7); let n = 1 + (self.rng.f() * 3.0) as usize; self.bubbles(n, 280.0, 900.0, 0.2, 0.035, pan); }
    }

    /// 產生交錯的左右聲道
    pub fn fill(&mut self, out: &mut [f32]) {
        let dt = 1.0 / self.sr; let tau = std::f32::consts::TAU;
        for fr in out.chunks_mut(2) {
            self.t += dt; let k = 1.0 - (-dt * 18.0).exp(); for i in 0..4 { self.cur[i] += (self.goal[i] - self.cur[i]) * k; }
            let (n1, n2) = (self.rng.f() * 2.0 - 1.0, self.rng.f() * 2.0 - 1.0); let t = self.t; let (mut l, mut r) = (0.0f32, 0.0f32);
            // 風與湖面底噪
            self.wind[0] += (n1 - self.wind[0]) * (tau * 260.0 * dt); self.wind[1] += (self.wind[0] - self.wind[1]) * (tau * 420.0 * dt); let gust = 0.55 + 0.3 * (t * 0.23).sin() + 0.15 * (t * 0.61 + 1.0).sin(); self.wind[2] += (self.wind[1] - self.wind[2]) * (tau * 70.0 * dt); let w = (self.wind[1] - self.wind[2]) * 0.085 * gust; l += w; r += w * 0.9;
            // 風吹過岸邊蘆葦與樹葉：高一點的沙沙聲，左右各自起伏
            for (i, n) in [n1, n2].into_iter().enumerate() { let g = (tau * 3300.0 * dt).min(0.6); let (a, b) = (self.leaf[i * 2], self.leaf[i * 2 + 1]); let hp = n - b - a * 1.3; let a2 = a + g * hp; self.leaf[i * 2] = a2; self.leaf[i * 2 + 1] = b + g * a2; let e = (0.5 + 0.5 * (t * 0.23 + i as f32 * 1.3).sin()) * (0.55 + 0.45 * (t * 1.7 + i as f32 * 2.1).sin() * (t * 0.77).sin()); let s = a2 * 0.0075 * e; if i == 0 { l += s; r += s * 0.25 } else { r += s; l += s * 0.25 } }
            // 小浪拍岸：兩條帶通噪音各自緩慢起伏
            for (i, (n, f, rate)) in [(n1, 520.0, 0.42), (n2, 760.0, 0.57)].into_iter().enumerate() { let (a, b) = (self.lap[i * 2], self.lap[i * 2 + 1]); let g = (tau * f * dt).min(0.5); let hp = n - b - a * 0.9; let a2 = a + g * hp; let b2 = b + g * a2; self.lap[i * 2] = a2; self.lap[i * 2 + 1] = b2; let e = (t * rate * tau * 0.5 + i as f32 * 1.9).sin().max(0.0).powi(3) * (0.5 + 0.5 * (t * 0.31 + i as f32).sin()); let s = a2 * 0.085 * e; if i == 0 { l += s; r += s * 0.35 } else { r += s; l += s * 0.35 } }
            // 蟲鳴
            for c in self.crick.iter_mut() { // 四隻蟋蟀各唱各的：每次叫三四個短音，音高微微下滑，間隔不一
                c.0 -= dt; if c.0 < -0.115 { c.0 = 0.55 + 1.9 * (c.1 * 7.13).sin().abs(); } if c.0 < 0.0 { let u = -c.0; let k = (u / 0.0325).fract(); let e = smooth(0.0, 0.25, k) * smooth(0.72, 0.40, k); c.1 = (c.1 + c.2 * (1.0 - 0.05 * k) * (1.0 + 0.004 * n1) * dt).fract(); let s = (c.1 * tau).sin() * e * 0.0021; l += s * (1.0 - c.3.max(0.0)); r += s * (1.0 + c.3.min(0.0)); } }
            // 線繃緊時在風中的嗡鳴
            let ten = self.cur[2]; if ten > 0.02 { let f = 420.0 + 620.0 * ten; let g = (tau * f * dt).min(0.5); let hp = n2 - self.line[1] - self.line[0] * 0.09; self.line[0] += g * hp; self.line[1] += g * self.line[0]; let s = self.line[0] * 0.012 * ten; l += s * 0.8; r += s; }
            // 捲線器轉動的低沉機械聲
            let rr = self.cur[0]; if rr > 0.02 { let g = (tau * (520.0 + 700.0 * rr) * dt).min(0.5); let hp = n1 - self.gear[1] - self.gear[0] * 0.45; self.gear[0] += g * hp; self.gear[1] += g * self.gear[0]; let turn = 0.65 + 0.35 * (self.crank * tau).sin(); self.crank = (self.crank + rr / 0.72 * dt).fract(); let s = self.gear[0] * 0.020 * rr * turn; l += s * 0.8; r += s; }
            for v in self.v.iter_mut() {
                if v.wait > 0.0 { v.wait -= dt; continue; } v.t += dt; let x = v.t / (v.atk + v.dec * 3.0); let f = v.f0 + (v.f1 - v.f0) * x.min(1.0);
                let e = if v.t < v.atk { v.t / v.atk } else { (-(v.t - v.atk) / v.dec).exp() };
                let s = match v.k { K::Tone => { v.ph += f * dt; if v.ph > 1.0 { v.ph -= 1.0; } (v.ph * tau).sin() } K::Noise => { let g = (tau * f * dt).min(0.6); let hp = n1 - v.b - v.a / v.q; v.a += g * hp; v.b += g * v.a; v.a * 0.9 } } * e * v.amp * 0.5;
                l += s * (1.0 - v.pan.max(0.0) * 0.8); r += s * (1.0 + v.pan.min(0.0) * 0.8);
            }
            // 開闊湖面的回聲：對岸林線把大一點的聲音悶悶地彈回來
            let n = self.echo.len(); let tap = |s: f32| self.echo[(self.ei + n - (s * self.sr) as usize) % n]; let (e1, e2) = (tap(0.37), tap(0.83)); self.el[0] += (e1[1] * 0.9 + e2[0] * 0.6 - self.el[0]) * (tau * 900.0 * dt); self.el[1] += (e1[0] * 0.6 + e2[1] * 0.9 - self.el[1]) * (tau * 900.0 * dt); self.echo[self.ei] = [l, r]; self.ei = (self.ei + 1) % n; l += self.el[0] * 0.10; r += self.el[1] * 0.10;
            // 水下：整體變悶、變近
            let u = self.cur[3]; let fc = lerp(16000.0, 420.0, u.sqrt()); let g = 1.0 - (-tau * fc * dt).exp();
            self.lp[0] += (l - self.lp[0]) * g; self.lp[1] += (self.lp[0] - self.lp[1]) * g; self.lp[2] += (r - self.lp[2]) * g; self.lp[3] += (self.lp[2] - self.lp[3]) * g;
            let m = 1.5 * (1.0 + 0.9 * u); fr[0] = (self.lp[1] * m).tanh(); fr[1] = (self.lp[3] * m).tanh();
        }
        self.v.retain(|v| v.wait > 0.0 || v.t < v.atk + v.dec * 6.0);
    }
}
