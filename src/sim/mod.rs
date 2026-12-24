//! 模擬世界：固定時間步（每刻 1/240 秒、內含 4 個子步 = 960 Hz），與畫面更新率無關。
pub mod brain; pub mod chain; pub mod fish; pub mod rill; pub mod spray; pub mod tackle; pub mod terrain; pub mod water;
use crate::math::*;
use brain::*; use chain::*; use fish::*; use spray::*; use tackle::*; use water::*;

pub const TICK: f32 = 1.0 / 240.0;
pub const SUBS: usize = 4;

#[derive(Clone, Copy, Debug)]
pub enum Event { Land { p: Vec3, v: f32 }, Pop { p: Vec3, k: f32 }, Strike { p: Vec3, k: f32 }, Splash { p: Vec3, k: f32 }, Breach { p: Vec3, k: f32 }, Plop { p: Vec3, n: u32 }, HookSet, Thrown, Broke, Bump { p: Vec3 } }

#[derive(Clone)]
pub struct Fish { pub b: Body, pub mind: Brain }

#[derive(Clone)]
pub struct World {
    pub t: f64, pub ticks: u64,
    pub water: Water, pub tk: Tackle, pub fish: Vec<Fish>, pub spray: Spray, pub ev: Vec<Event>,
    pub hand: Hand, hand0: Hand,
    pub angler: Vec3,
    pub hooked: Option<usize>, pub pen: f32, pub loose: f32,
    pub lure_out: bool, still: f32, dry: f32, sound: f32, pop_cd: f32, prev_cup_v: f32, was_wet: bool,
    prev_sub: Vec<[f32; N]>, wet: Vec<[f32; N]>, air: Vec<[f32; N]>,
    /// 等著彈起的水柱（倒數、位置、強度）與正在掀開的水冠（剩餘時間、總時間、位置、環半徑、往上、往外、來源）
    jets: Vec<(f32, Vec3, f32)>, rings: Vec<(f32, f32, Vec3, f32, f32, f32, u32)>,
    /// 捧魚時的支撐點（節點, 位置）與魚的朝向
    pub hold: Option<Hold>, /// 捧著的魚身上往下流的水
    pub rill: Option<Box<rill::Rill>>, /// 正在把魚拉到腳邊撈：不會再脫鉤
    pub landing: bool, /// 新手導覽的第一條魚：咬餌撐久一點，刺中後不會脫鉤
    pub gentle: bool,
    n: Vec<Node>, l: Vec<Link>, f: [f32; 96],
    pub rng: Rng, pub wind: Vec3, pub focus: Vec3,
    pub sense: Sense,
}

impl World {
    pub fn new(seed: u64, hand: Hand) -> Self {
        let mut rng = Rng::new(seed);
        let mut fish = Vec::new();
        for c in terrain::COVERS.iter() {
            let len = (0.36 + 0.13 * rng.f() + 0.10 * rng.f() * rng.f()).min(0.60);
            let g = terrain::height(c.0, c.1);
            let home = terrain::clear(vec3(c.0, (g + 0.5).min(-0.35), c.1), 0.40);
            let a = rng.r(0.0, 6.28);
            fish.push(Fish { b: Body::new(len, home, vec3(a.cos(), 0.0, a.sin())), mind: Brain::new(&mut rng, home) });
        }
        let n = fish.len();
        World { t: 0.0, ticks: 0, water: Water::new(seed), tk: Tackle::new(hand, LureKind::Popper), fish, spray: Spray::new(seed), ev: vec![], hand, hand0: hand, angler: hand.pos, hooked: None, gentle: false, pen: 0.0, loose: 0.0,
            landing: false, lure_out: false, still: 0.0, dry: 9.0, sound: 0.0, pop_cd: 0.0, prev_cup_v: 0.0, was_wet: false, prev_sub: vec![[1.0; N]; n], wet: vec![[0.0; N]; n], air: vec![[0.0; N]; n], jets: vec![], rings: vec![], hold: None, rill: None, n: Vec::with_capacity(96), l: Vec::with_capacity(96), f: [0.0; 96], rng, wind: vec3(0.8, 0.0, 0.5), focus: vec3(0.0, 0.0, -6.0), sense: Sense::default() }
    }
    /// 剛離水：整條魚還濕透
    pub fn soak(&mut self, i: usize) { self.wet[i] = [1.0; N]; }
    pub fn hand_to(&mut self, h: Hand) { self.hand = h; }

    /// 前進一刻
    pub fn tick(&mut self) {
        let dt = TICK; let sd = dt / SUBS as f32;
        self.ticks += 1; self.t += dt as f64;
        self.water.follow(self.focus.x, self.focus.z);
        self.water.step(dt);
        self.perceive(dt);
        for i in 0..self.fish.len() {
            let t = if self.hooked == Some(i) { self.tk.tension } else { 0.0 };
            let Fish { b, mind } = &mut self.fish[i];
            b.drive = mind.think(b, &self.sense, &self.water, t, dt);
        }
        self.tk.sample_env(&self.water); for f in self.fish.iter_mut() { f.b.sample_env(&self.water); }
        for s in 0..SUBS {
            let f = (s + 1) as f32 / SUBS as f32;
            let h = Hand { pos: self.hand0.pos.lerp(self.hand.pos, f), dir: self.hand0.dir.lerp(self.hand.dir, f).normalize() };
            self.tk.predict(sd, h, &self.water, self.wind);
            for (i, fi) in self.fish.iter_mut().enumerate() {
                if let Some(h) = &mut self.hold { if h.fish == i { h.step(&mut fi.b, sd); } }
                fi.b.predict(sd);
            }
            self.solve(sd);
            for f in self.fish.iter_mut() { f.b.finish(sd); }
        }
        self.hand0 = self.hand;
        self.interact(dt); self.eruptions(dt);
        self.spray.step(dt, &mut self.water);
        if self.spray.fell > 3 { let p = self.focus; self.ev.push(Event::Plop { p, n: self.spray.fell }); }
        self.hooking(dt);
    }

    fn solve(&mut self, dt: f32) {
        let dt2 = dt * dt;
        let mut f = self.f;
        self.tk.gather(&mut self.n, &mut self.l, dt);
        let base = self.n.len();
        if let Some(h) = self.hooked {
            let b = &self.fish[h].b;
            self.l.push(Link { rest: 0.022, soft: 0.0, pull_only: false });
            for i in 0..N { self.n.push(Node::new(b.p[i], b.compliance(i, dt2))); if i > 0 { self.l.push(Link { rest: b.ds, soft: 0.0, pull_only: false }); } }
        }
        solve(&mut self.n, &self.l, &mut f, 2);
        self.tk.scatter(&self.n[..base], &f[..base - 1], dt);
        if let Some(h) = self.hooked { let b = &mut self.fish[h].b; for i in 0..N { b.moved(i, &self.n[base + i]); } self.tk.rest_on(b); }
        for i in 0..self.fish.len() {
            if self.hooked == Some(i) { continue; }
            let b = &mut self.fish[i].b;
            self.n.clear(); self.l.clear();
            for k in 0..N { self.n.push(Node::new(b.p[k], b.compliance(k, dt2))); if k > 0 { self.l.push(Link { rest: b.ds, soft: 0.0, pull_only: false }); } }
            solve(&mut self.n, &self.l, &mut f, 1);
            for k in 0..N { b.moved(k, &self.n[k]); }
        }
    }

    fn perceive(&mut self, dt: f32) {
        let tk = &self.tk; let p = tk.lure_mid(); let v = tk.lure_vel();
        let wet = tk.lure_sub > 0.12;
        self.dry = if wet { 0.0 } else { self.dry + dt };
        self.still = if v.length() > 0.16 || !wet { 0.0 } else { self.still + dt };
        self.sense = Sense { on: self.lure_out && self.dry < 1.0 && self.hooked.is_none(), pos: p, vel: v, sound: self.sound, still: self.still, angler: self.angler + if self.gentle && self.hooked.is_none() { (self.angler - self.tk.lure_mid()).normalize_or(Vec3::Z) * 6.0 } else { Vec3::ZERO } };
        self.sound = 0.0;
        // 同時只讓一條魚追
        let chasing = self.fish.iter().position(|f| matches!(f.mind.mood, Mood::Follow | Mood::Hesitate | Mood::Strike | Mood::Notice));
        if let Some(c) = chasing { for (i, f) in self.fish.iter_mut().enumerate() { if i != c && matches!(f.mind.mood, Mood::Cruise) { f.mind.interest = f.mind.interest.min(0.3); } } }
    }

    /// 物體與水面互動：漣漪、水花、聲音事件
    fn interact(&mut self, dt: f32) {
        let tk = &self.tk; let p = tk.nose; let v = tk.nose_v; let ax = tk.axis();
        let h = self.water.height(p.x, p.z);
        let wet = tk.lure_sub > 0.02;
        self.pop_cd -= dt;
        if self.lure_out {
            if wet && !self.was_wet {
                let s = tk.lure_vel().length();
                if s > 1.0 {
                    let k = (s / 12.0).min(1.5);
                    self.water.push(p.x, p.z, 0.05, -1.6 * k); self.water.add_foam(p.x, p.z, 0.05, 0.6 * k);
                    let bias = vec3(v.x, 0.0, v.z) * 0.10;
                    self.spray.crown(vec3(p.x, h + 0.004, p.z), 0.015, (90.0 * k) as usize, 1.9 * k.sqrt(), 0.9 * k.sqrt(), bias);
                    self.rings.push((0.045, 0.045, vec3(p.x, h, p.z), 0.013, 1.5 * k.sqrt(), 0.75 * k.sqrt(), 900)); self.jets.push((0.11, vec3(p.x, 0.0, p.z), 0.55 * k.sqrt()));
                    self.ev.push(Event::Land { p, v: s }); self.sound += 0.45 * k;
                }
            }
            let near = (tk.nose.y - h).abs() < 0.03;
            if wet && near { self.water.push(p.x, p.z, 0.026, (v.y * 6.0 + v.dot(ax).max(0.0) * 1.2) * dt); let t = tk.tail; self.water.push(t.x, t.z, 0.024, tk.tail_v.y * 5.0 * dt); }
            // 波爬：嘴往前推水超過門檻就「啵」一聲，水往前噴
            let fv = v.dot(ax).max(0.0);
            if tk.spec.cup > 0.0 && tk.cup_sub > 0.12 && fv > 0.6 && fv > self.prev_cup_v + 0.4 && self.hooked.is_none() && self.pop_cd <= 0.0 { self.pop_cd = 0.22; }
            if tk.spec.cup > 0.0 && self.pop_cd > 0.12 && tk.cup_sub > 0.05 && fv > 0.4 {
                let k = (fv / 2.2).min(1.4);
                if self.pop_cd > 0.22 - dt * 1.5 { self.ev.push(Event::Pop { p, k }); self.sound += 0.5 * k + 0.15; self.water.add_foam(p.x + ax.x * 0.02, p.z + ax.z * 0.02, 0.05, 0.5 * k); }
                let f = vec3(ax.x, 0.0, ax.z).normalize_or(Vec3::X);
                self.water.push(p.x + f.x * 0.03, p.z + f.z * 0.03, 0.034, 16.0 * k * dt);
                self.water.push(p.x - f.x * 0.03, p.z - f.z * 0.03, 0.04, -9.0 * k * dt);
                let sd = f.cross(Vec3::Y);
                for _ in 0..(3.0 * k) as usize {
                    let sz = self.spray.size(); let r = &mut self.spray.rng; let a = r.r(-1.0, 1.0);
                    let vel = f * r.r(0.5, 1.9) * k + sd * a * 0.9 * k + Vec3::Y * r.r(0.5, 1.7) * k + v * 0.35; let q = vec3(p.x, h + 0.006, p.z) + f * 0.012 + sd * a * 0.010; let j = r.r(1.1, 1.4);
                    if r.f() < 0.25 { self.spray.thread(q, q + vel.normalize_or(Vec3::Y) * 0.005, vel, vel * j, sz.min(0.0012)); } else { self.spray.add(q, vel, sz, 0); }
                }
                if self.ticks % 3 == 0 { let ph = (self.ticks / 40) as i32;
                    let pts = (0..15).map(|j| { let a = (j as f32 / 7.0 - 1.0) * 1.25; let g = 0.7 + 0.6 * hash2(j, ph); let d = f * a.cos() + sd * a.sin(); FV { p: vec3(p.x, h - 0.001, p.z) + d * 0.013, v: d * 0.95 * k * g + Vec3::Y * 1.15 * k * g + v * 0.3, th: 1.0 - 0.6 * a.abs() / 1.25 } }).collect(); self.spray.sheet(901, false, 0.085, pts); }
                if self.spray.rng.f() < 0.35 { let r = &mut self.spray.rng; let q = vec3(p.x + r.r(-0.05, 0.05), h, p.z + r.r(-0.05, 0.05)); let sz = r.r(0.0015, 0.006); let vv = f * 0.15; self.spray.add(q, vv, sz, 1); }
            }
            self.prev_cup_v += (fv - self.prev_cup_v) * damp(6.0, dt); // 平均速度：突然加速才會「啵」，等速收線不會
            // 線切過水面的細紋
            if self.ticks % 4 == 0 { for j in 1..LS { let q = tk.line[j]; let hh = self.water.height(q.x, q.z); let s = tk.line_v[j]; if (q.y - hh).abs() < 0.004 && s.length() > 0.3 { self.water.push(q.x, q.z, 0.02, s.y * 0.3 * dt + 0.25 * dt); } } }
        }
        self.was_wet = wet;
        for (i, f) in self.fish.iter().enumerate() {
            let b = &f.b;
            let com_v = b.vel(); let mut out_k = 0.0f32; let mut in_k = 0.0f32; let mut at = Vec3::ZERO;
            for k in 0..N {
                let q = b.p[k]; let vv = b.v[k]; let hh = self.water.height(q.x, q.z); let dep = hh - q.y;
                let r = b.hh[k].max(0.02);
                if dep < r * 3.5 && dep > -r * 1.2 {
                    let near = (-(dep.max(0.0)) / (1.3 * r)).exp();
                    let fw = vv.dot(b.t[k]);
                    self.water.push(q.x, q.z, (r * 0.9).max(0.03), near * dt * (vv.y * 9.0 * (1.0 - 0.7 * b.t[k].y.abs()) * (b.hw[k] / 0.03).min(1.6) + fw.abs() * if k < 3 { 1.6 } else { -0.4 }) * 0.7);
                    let sub = b.sub[k]; let ps = self.prev_sub[i][k]; let sp = vv.length();
                    if sub > 0.02 && sub < 0.98 && sp > 0.7 {
                        // 破水：身體兩側帶起的水撕成水絲與水滴；尾鰭側向掃過時甩出一片扇形
                        let lat = (vv - b.t[k] * fw).length(); let tail = k >= N - 2 && lat > 1.0;
                        let e = ((sp - 0.6) * (sp - 0.6) * r / 0.055).min(9.0) * dt * if tail { 480.0 } else { 240.0 + 1500.0 * b.t[k].y.abs() * smooth(0.5, 2.0, vv.y) };
                        let nn = (e + self.spray.rng.f()) as usize;
                        for _ in 0..nn.min(40) {
                            let sz = self.spray.size(); let rg = &mut self.spray.rng; let sg = if rg.f() < 0.5 { 1.0 } else { -1.0 };
                            let hs = vec3(b.side[k].x, 0.0, b.side[k].z).normalize_or(Vec3::X) * sg; let hs = if b.t[k].y.abs() > 0.5 { let a = rg.r(-1.35, 1.35); hs * a.cos() + hs.cross(Vec3::Y) * a.sin() } else { hs };
                            let (q2, vel) = if tail { (q + b.up[k] * rg.r(-1.0, 1.0) * r * 1.3 + b.t[k] * rg.r(-0.04, 0.0), vv * rg.r(0.45, 1.25) + Vec3::Y * rg.r(0.0, 0.45) * lat + rg.dir() * 0.16 * lat) }
                                else { (vec3(q.x, hh, q.z) + hs * (b.hw[k] * 1.05 + 0.004) + b.t[k] * rg.r(-0.5, 0.5) * b.ds, vv * { let u = rg.f(); 0.15 + 1.25 * u } + hs * (0.15 + rg.r(0.06, 0.60) * sp * 0.80) + Vec3::Y * (rg.r(0.0, 0.45) * lat + rg.r(0.0, 0.75) * vv.y.max(0.0) * b.t[k].y.abs()) + rg.dir() * 0.2) };
                            let vel = vel.clamp_length_max(4.2); let k = rg.r(1.05, 1.35);
                            if rg.f() < if tail { 0.30 } else { 0.24 } { let g = rg.r(0.55, 0.9); self.spray.thread(q2, q2 + vel.normalize_or(Vec3::Y) * 0.012, vel * g, vel * k, sz.clamp(0.0009, 0.0016)); } else { self.spray.add(q2, vel, sz, 0); }
                        }
                        self.water.add_foam(q.x, q.z, r * 1.2, (sp * 0.8 * dt).min(0.05));
                    }
                    if ps > 0.5 && sub <= 0.5 && vv.y > 0.6 { out_k = out_k.max(vv.y); at = q;
                        // 每一節衝出水面時，把貼著身體的水往上往外甩成一圈
                        let n = (b.hh[k] * 1900.0 * (vv.y - 0.6)) as usize; self.spray.crown(vec3(q.x, hh + 0.004, q.z), b.hw[k].max(0.012) + 0.012, n.min(170), 1.45 * vv.y, 0.72 * vv.y, vec3(vv.x, 0.0, vv.z) * 0.35);
                        // 身體把水往上帶，四周隆起一圈；尾巴離開後留下的洞被水填平，往外推出漣漪
                        self.water.push(q.x, q.z, r * 1.6, vv.y * 0.022); if k >= N - 2 { self.water.push(q.x, q.z, 0.085, -0.15 * vv.y); } self.water.add_foam(q.x, q.z, r * 2.2, 0.07);
                        // 尾鰭最後一下掃離水面：整片水順著掃的方向甩成扇形，先成絲再成珠
                        let l = vv - b.t[k] * fw; let ls = l.length();
                        if k >= N - 3 && ls > 0.6 { let ld = l / ls; let sp = (0.55 * vv.y + 0.75 * ls).min(3.4);
                            for _ in 0..(11.0 * ls.min(3.0)) as usize { let rg = &mut self.spray.rng; let e = rg.r(0.25, 1.05); let u = rg.r(0.55, 1.20);
                                let v = (ld * e.cos() + Vec3::Y * e.sin()) * sp * u * 1.25 + rg.dir() * 0.10 * sp; let p = vec3(q.x, hh + 0.004, q.z) + ld * rg.r(-0.02, 0.05) + b.up[k] * rg.r(-1.0, 1.0) * r;
                                let m = 4 + (rg.f() * 5.0) as usize; self.spray.finger(p, v, m); } }
                    }
                    if ps < 0.5 && sub >= 0.5 && vv.y < -0.5 {
                        in_k = in_k.max(-vv.y); at = q;
                        let n = (b.hh[k] * 1500.0 * -vv.y) as usize; let bias = vec3(vv.x, 0.0, vv.z) * 0.25;
                        self.spray.crown(vec3(q.x, hh + 0.005, q.z), b.hw[k].max(0.012) + 0.01, n.min(170), 1.15 * -vv.y, 0.62 * -vv.y, bias);
                        self.water.push(q.x, q.z, r * 1.2, vv.y * 0.30); self.water.add_foam(q.x, q.z, r * 2.0, 0.22);
                        // 空腔合攏後，中心會彈起一根水柱
                        if b.hh[k] > 0.03 && vv.y < -1.0 && !self.jets.iter().any(|j| j.1.distance(q) < 0.25) { self.jets.push((0.13 + 0.03 * -vv.y, vec3(q.x, 0.0, q.z), (-vv.y / 2.4).min(1.3))); }
                        self.air[i][k] = (-vv.y / 2.0).min(1.4);
                        for _ in 0..n / 6 { let rg = &mut self.spray.rng; let c = q + rg.dir() * r; let vd = vv * 0.4 + rg.dir() * 0.3; let sz = 0.0004 + 0.0021 * rg.r(0.0, 1.0).powi(3); self.spray.add(c - Vec3::Y * r, vd, sz, 2); }
                    }
                }
                // 入水時裹進去的空氣：跟著身體往下拖出一串氣泡，約四分之一秒放完
                let ar = &mut self.air[i][k]; if *ar > 0.03 {
                    *ar *= 1.0 - dt / 0.22; let m = (*ar * 520.0 * (0.4 + vv.length() * 0.4) * dt + self.spray.rng.f()) as usize;
                    if b.sub[k] > 0.9 { for _ in 0..m { let rg = &mut self.spray.rng; let c = q + (b.side[k] * rg.r(-1.0, 1.0) * b.hw[k] + b.up[k] * rg.r(-1.0, 1.0) * b.hh[k]) * 1.1; let vd = vv * rg.r(0.3, 0.8) + rg.dir() * 0.25; let sz = 0.0006 + 0.0032 * rg.f().powi(4); self.spray.add(c, vd, sz, 2); } }
                }
                // 離水的身體會滴水：甩得越快掉得越多，約半秒後剩零星幾滴
                let wt = &mut self.wet[i][k]; if b.sub[k] > 0.3 { *wt = 1.0; } else if *wt > 0.02 {
                    *wt *= 1.0 - dt / if b.held { 3.2 } else { 0.45 }; let whip = (vv - com_v).length();
                    if self.spray.rng.f() < *wt * (if b.held { 1.0 + 95.0 * wt.powi(9) } else { 14.0 } + if b.held { 45.0 } else { 26.0 } * whip) * dt {
                        let sz = self.spray.size(); let rg = &mut self.spray.rng; let edge = if k > N - 3 { b.up[k] * rg.r(-1.0, 1.0) * b.hh[k] * 1.6 } else { b.up[k] * if rg.f() < 0.75 { -b.hh[k] } else { b.hh[k] } + b.side[k] * rg.r(-0.6, 0.6) * b.hw[k] };
                        let p = q + edge + b.t[k] * rg.r(-0.5, 0.5) * b.ds; let vel = vv * rg.r(0.85, 1.05) + rg.dir() * 0.12;
                        if rg.f() < 0.35 { let d = rg.r(0.15, 0.6); self.spray.thread(p, p - Vec3::Y * 0.006, vel, vel - Vec3::Y * d, 0.0008); } else { self.spray.add(p, vel, sz, 0); }
                    }
                }
                self.prev_sub[i][k] = b.sub[k];
            }
            // 捧著時，水珠沿魚皮往下流（每四刻算一次就夠）
            if self.hold.is_some_and(|h| h.fish == i) { if self.ticks % 4 == 0 { let r = self.rill.get_or_insert_with(|| Box::new(rill::Rill::new(i as u64 + 5))); let c = b.p[N / 2]; let lv = self.water.height(c.x, c.z); r.step(b, &self.wet[i], lv, &mut self.spray, TICK * 4.0); } } else if self.hold.is_none() { self.rill = None; }
            // 水膜：每三刻接一排
            if self.ticks % 3 == 0 {
                let top = b.p.iter().fold(-9.0f32, |a, p| a.max(p.y)); let low = b.p.iter().fold(9.0f32, |a, p| a.min(p.y));
                if top > -0.02 && low < 0.02 {
                    // 身軸穿過水面：出水時水貼著身體被帶上去，入水時往外掀成冠
                    for k in 0..N - 1 {
                        let (p0, p1) = (b.p[k], b.p[k + 1]); let (h0, h1) = (p0.y - self.water.height(p0.x, p0.z), p1.y - self.water.height(p1.x, p1.z));
                        if h0 * h1 >= 0.0 || b.t[k].y.abs() < 0.30 { continue; }
                        let f = h0 / (h0 - h1); let c = p0.lerp(p1, f); let v = b.v[k].lerp(b.v[k + 1], f); let (hw, hv) = (lerp(b.hw[k], b.hw[k + 1], f), lerp(b.hh[k], b.hh[k + 1], f));
                        let s = v.length(); if v.y.abs() < 0.8 { continue; }
                        let e1 = vec3(b.side[k].x, 0.0, b.side[k].z).normalize_or(Vec3::X); let e2 = e1.cross(Vec3::Y); let rising = v.y > 0.0; let tail = k > N - 5; let amt = smooth(0.7, 1.8, s);
                        const C: usize = 30; let mut pts = Vec::with_capacity(C); let ph = (i as f32) * 1.7 + (self.ticks / 90) as f32;
                        for j in 0..C {
                            let a = j as f32 / C as f32 * std::f32::consts::TAU; let o = e1 * a.cos() * (hw + 0.004) + e2 * a.sin() * (hv + 0.004) / b.t[k].y.abs().max(0.5); let d = (e1 * a.cos() + e2 * a.sin() * 0.7).normalize();
                            let m = 0.5 + 0.28 * (a * 3.0 + ph).sin() + 0.22 * (a * 7.0 - ph * 2.3).sin(); let g = 0.75 + 0.5 * jag(j as i32, C as i32, (ph * 10.0) as i32);
                            let vel = if rising { v * (0.45 + 0.45 * m) + d * (0.14 + 0.20 * s) * g + if tail { vec3(v.x, 0.0, v.z) * 0.4 } else { Vec3::ZERO } } else { d * s * 0.50 * g + Vec3::Y * s * (0.42 + 0.72 * m) * g + vec3(v.x, 0.0, v.z) * 0.25 };
                            pts.push(FV { p: vec3(c.x + o.x, c.y - 0.004, c.z + o.z), v: vel, th: amt * smooth(0.10, 0.45, m) });
                        }
                        self.spray.sheet(i as u32 * 8 + if rising { 0 } else { 1 }, true, if rising { 0.13 } else { 0.21 }, pts);
                        // 紊亂的小波與泡沫
                        for _ in 0..2 { let rg = &mut self.spray.rng; let q = c + vec3(rg.r(-1.0, 1.0), 0.0, rg.r(-1.0, 1.0)) * (0.05 + hv); let dv = rg.r(-0.09, 0.09) * s; self.water.push(q.x, q.z, 0.026, dv); }
                        self.water.add_foam(c.x, c.z, 0.07 + hv * 1.4, 0.035 * amt);
                        break;
                    }
                    // 橫著破水：背與體側沿水線帶起兩道水簾
                    for sg in [-1.0f32, 1.0] {
                        let mut pts = Vec::with_capacity(N); let mut on = 0;
                        for k in 0..N {
                            let q = b.p[k]; let v = b.v[k]; let s = v.length(); let hs = vec3(b.side[k].x, 0.0, b.side[k].z).normalize_or(Vec3::X) * sg; let h = self.water.height(q.x, q.z);
                            let ok = b.sub[k] > 0.05 && b.sub[k] < 0.92 && b.t[k].y.abs() < 0.55 && s > 0.8; if ok { on += 1; }
                            let push = v.dot(hs).max(0.0); let g = 0.7 + 0.6 * hash2(k as i32, (self.ticks / 60) as i32);
                            pts.push(FV { p: vec3(q.x, h - 0.003, q.z) + hs * (b.hw[k] + 0.003), v: v * 0.40 + hs * (0.12 + 0.20 * s + 0.4 * push) * g + Vec3::Y * (0.30 * s + 0.35 * v.y.max(0.0) + 0.3 * push) * g, th: if ok { smooth(0.7, 1.7, s) * (0.55 + 0.45 * g) } else { 0.0 } });
                        }
                        if on >= 3 { self.spray.sheet(i as u32 * 8 + if sg > 0.0 { 2 } else { 3 }, false, 0.12, pts); }
                    }
                }
            }
            if out_k > 0.0 && b.p[0].y > 0.0 { self.ev.push(Event::Breach { p: at, k: out_k }); }
            if in_k > 0.0 { self.ev.push(Event::Splash { p: at, k: in_k * b.mass.sqrt() }); }
        }
    }

    /// 有時間過程的水花：掀開的水冠、空腔合攏後彈起的水柱
    fn eruptions(&mut self, dt: f32) {
        for j in &mut self.jets { j.0 -= dt; }
        while let Some(i) = self.jets.iter().position(|j| j.0 <= 0.0) {
            let (_, p, k) = self.jets.swap_remove(i); let c = vec3(p.x, self.water.height(p.x, p.z), p.z);
            self.water.push(p.x, p.z, 0.055, 0.6 * k); self.water.add_foam(p.x, p.z, 0.09, 0.12 * k);
            for _ in 0..(9.0 * k) as usize + 2 { let r = &mut self.spray.rng; let u = Vec3::Y * r.r(0.7, 1.9) * k.sqrt() + r.dir() * 0.16; let q = c + r.dir() * 0.012; let (a, w) = (r.r(0.15, 0.5), r.r(0.0012, 0.0030) * k.sqrt()); self.spray.thread(q, q + Vec3::Y * 0.008, u * a, u, w); }
            for _ in 0..(26.0 * k) as usize { let sz = self.spray.size() * 1.25; let r = &mut self.spray.rng; let u = Vec3::Y * r.r(0.5, 1.9) * k.sqrt() + r.dir() * 0.42; let q = c + r.dir() * 0.02 + Vec3::Y * 0.02; self.spray.add(q, u, sz, 0); }
        }
        if self.ticks % 3 == 0 { for q in &self.rings {
            let &(left, all, p, r, up, out, key) = q; let g = (left / all).sqrt();
            let pts = (0..26).map(|j| { let a = j as f32 / 26.0 * std::f32::consts::TAU; let d = vec3(a.cos(), 0.0, a.sin()); let n = 0.7 + 0.6 * jag(j, 26, (p.x * 997.0) as i32); FV { p: p + d * r - Vec3::Y * 0.002, v: d * out * g * n + Vec3::Y * up * g * n, th: 0.6 + 0.4 * n } }).collect();
            self.spray.sheet(key, true, 0.10, pts);
        } }
        for q in &mut self.rings { q.0 -= dt; } self.rings.retain(|q| q.0 > 0.0);
    }

    /// 咬餌、刺魚、脫鉤、斷線
    fn hooking(&mut self, dt: f32) {
        if self.tk.broken {
            if let Some(h) = self.hooked.take() { self.fish[h].mind.go(Mood::Flee, 6.0); }
            if self.lure_out { self.lure_out = false; self.ev.push(Event::Broke); }
            return;
        }
        if self.landing { return; }
        match self.hooked {
            None => {
                if !self.sense.on { return; }
                for (i, f) in self.fish.iter_mut().enumerate() {
                    if f.mind.mood != Mood::Strike { continue; }
                    let m = f.b.p[0]; let mid = self.tk.lure_mid(); let d = mid.distance(m);
                    // 吸入：張嘴瞬間水流把餌帶進嘴裡
                    if f.b.mouth > 0.4 && d < 0.16 { let pull = (m - mid).normalize_or(Vec3::ZERO) * (0.16 - d) / 0.16 * 90.0 * dt; self.tk.nose_v += pull * 0.6; self.tk.tail_v += pull; }
                    let r = if self.gentle { 0.045 } else { 0.0 }; if d < 0.062 + r || self.tk.tail.distance(m) < 0.05 + r {
                        self.hooked = Some(i); self.pen = 0.0; self.loose = 0.0;
                        let k = f.b.vel().length();
                        let a = f.mind.rng.r(-0.9, 0.9); f.mind.run_dir = Quat::from_rotation_y(a) * vec3(m.x - self.angler.x, 0.0, m.z - self.angler.z).normalize_or(Vec3::NEG_Z);
                        let w = if self.gentle { 3.2 } else { 1.1 + 0.7 * (1.0 - f.mind.tr.wary) }; f.mind.go(Mood::Bitten, w);
                        self.ev.push(Event::Strike { p: m, k }); self.tk.tension_max = 0.0;
                        break;
                    }
                }
            }
            Some(i) => {
                let t = self.tk.tension; let f = &mut self.fish[i];
                if f.mind.mood == Mood::Held { return; }
                let was = self.pen >= 1.0;
                // 魚咬著餌時鉤子卡在嘴裡滑動，要一記急拉（明顯超過平常的拉力）才刺得進去
                self.pen += if f.mind.mood == Mood::Bitten { (t - 9.5).max(0.0) * 2.6 } else { (t - 5.0).max(0.0) * 0.30 } * dt; self.pen = self.pen.min(1.9);
                // 魚在空中甩頭時線還繃著，餌的重量會像槓桿一樣把鉤子撬鬆：這時要放低竿子
                if f.mind.mood == Mood::Air { self.pen -= (t - 2.5).max(0.0) * 0.32 * dt; if self.gentle { self.pen = self.pen.max(0.8); } if self.pen < 0.55 { self.throw(i); return; } } // 刺進去之後，線保持繃緊會越吃越深
                if !was && self.pen >= 1.0 && f.mind.mood == Mood::Bitten { self.ev.push(Event::HookSet); f.mind.energy = 1.0; f.mind.jumps = 0; f.mind.go(Mood::Run, 0.9); }
                if f.mind.mood == Mood::Bitten && f.mind.t > f.mind.next {
                    if self.pen > 0.45 { self.pen = self.pen.min(0.8); self.ev.push(Event::HookSet); f.mind.energy = 1.0; f.mind.jumps = 0; f.mind.go(Mood::Run, 0.9); } else { self.throw(i); return; }
                }
                // 鬆線時甩頭會把鉤甩掉
                let slack = smooth(3.0, 0.6, t);
                let shake = (f.b.cur.shake + 0.25) * if f.mind.mood == Mood::Air { 0.60 } else { 1.0 }; // 在空中線鬆著時餌跟著頭一起動，鉤子沒有受力，比在水裡甩頭安全；會甩掉的是線繃著的時候
                self.loose = (self.loose + dt * slack * shake * (1.5 - self.pen.min(1.2)) * 1.12 - dt * 0.12 * (1.0 - slack)).max(0.0);
                if self.gentle { self.loose = 0.0; f.mind.energy = (f.mind.energy - 0.030 * dt).max(0.0); } // 第一條魚累得比較快
                if self.loose > 1.0 { self.throw(i); }
            }
        }
    }
    fn throw(&mut self, i: usize) { self.hooked = None; self.fish[i].mind.interest = 0.0; self.fish[i].mind.fear = 0.8; self.fish[i].mind.go(Mood::Flee, 3.0); self.ev.push(Event::Thrown); }
    pub fn finite(&self) -> bool { self.tk.finite() && self.fish.iter().all(|f| f.b.finite()) && self.water.h.iter().all(|h| h.is_finite()) && self.spray.finite() }
}

/// 水冠一圈的高低不齊：相鄰幾格平均過，不然膜會折成一片片平面
fn jag(j: i32, n: i32, k: i32) -> f32 { let h = |i: i32| hash2(i.rem_euclid(n), k); 0.4 * h(j) + 0.3 * (h(j - 1) + h(j + 1)) }
/// 捧魚的兩隻手：各有質量，由手臂的肌肉拉在想停的位置附近。魚身靠掌心托著、手指與拇指夾著：
/// 魚一扭，力就傳到手上，手被帶開、再慢慢穩住。`s` 是握在魚身的哪裡（0 頭 1 尾），`x` 是那一點的脊椎該在的位置
#[derive(Clone, Copy)]
pub struct Hold { pub fish: usize, pub left: Vec3, pub s: [f32; 2], pub at: [Vec3; 2], pub x: [Vec3; 2], pub v: [Vec3; 2], load: [f32; 2], pub grip: f32, pub t: f32,
    /// 撈魚時：身體面向哪、兩手伸到幾成（1 才碰到魚）、從哪裡伸出來、想停的位置移動多快、已經托起幾成
    pub face: Vec3, pub reach: [f32; 2], pub from: [Vec3; 2], pub av: [Vec3; 2], pub rise: f32,
    /// 已經鬆手：兩手從這裡收回去
    pub free: Option<[Vec3; 2]> }
impl Hold {
    pub fn new(fish: usize, left: Vec3, s: [f32; 2], at: [Vec3; 2], b: &Body) -> Self {
        // 兩手一開始各分擔多少重量：由重心落在兩手之間的位置決定
        let c = (0..N).map(|i| b.m[i] * i as f32 / (N - 1) as f32).sum::<f32>() / b.mass; let r = ((c - s[0]) / (s[1] - s[0])).clamp(0.05, 0.95); let w = b.mass * 9.81;
        Hold { fish, left, s, at, x: at, v: [Vec3::ZERO; 2], load: [w * (1.0 - r), w * r], grip: 0.0, t: 0.0, face: left.cross(Vec3::Y).normalize_or(Vec3::NEG_Z), reach: [1.0; 2], from: at, av: [Vec3::ZERO; 2], rise: 1.0, free: None }
    }
    /// 兩手從身前伸出去，先往下探再從魚腹下面托上來；碰到之前不出力
    pub fn scoop(fish: usize, left: Vec3, s: [f32; 2], face: Vec3, from: [Vec3; 2], b: &Body) -> Self { let at = [Self::grip_at(b, s[0]).0, Self::grip_at(b, s[1]).0]; let mut h = Self::new(fish, left, s, at, b); h.load = [0.0; 2]; h.face = face; h.from = from; h.reach = [0.0; 2]; h.rise = 0.0; h }
    pub fn grip_at(b: &Body, s: f32) -> (Vec3, Vec3) { let (ks, ws) = Self::weights(s); let (mut p, mut v) = (Vec3::ZERO, Vec3::ZERO); for j in 0..4 { p += b.p[ks[j]] * ws[j]; v += b.v[ks[j]] * ws[j]; } (p, v) }
    /// 還沒碰到魚的手在哪裡：goal 是要去的位置
    pub fn path(&self, h: usize, goal: Vec3) -> Vec3 { let e = smooth(0.0, 1.0, self.reach[h]); self.from[h].lerp(goal, e) - Vec3::Y * 0.09 * (e * std::f32::consts::PI).sin() }
    /// 魚身在握點附近幾節的權重
    fn weights(s: f32) -> ([usize; 4], [f32; 4]) { let q = s * (N - 1) as f32; let k0 = (q as usize).clamp(1, N - 3) - 1; let k = std::array::from_fn(|j| k0 + j); let w: [f32; 4] = std::array::from_fn(|j| (1.6 - (k[j] as f32 - q).abs()).max(0.0)); let t: f32 = w.iter().sum(); (k, w.map(|x| x / t)) }
    pub fn step(&mut self, b: &mut Body, dt: f32) {
        self.t += dt; let t = self.t; let fwd = self.left.cross(Vec3::Y); let mut push = 0.0; let on = self.reach.iter().filter(|r| **r >= 1.0).count() as f32 * 0.5; const MH: f32 = 0.38;
        for h in 0..2 {
            let (ks, ws) = Self::weights(self.s[h]); let (mut p, mut v) = (Vec3::ZERO, Vec3::ZERO); for j in 0..4 { p += b.p[ks[j]] * ws[j]; v += b.v[ks[j]] * ws[j]; }
            if let Some(g) = self.free { let q = self.path(h, g[h]); self.v[h] = ((q - self.x[h]) / dt).clamp_length_max(3.0); self.x[h] = q; self.at[h] = q; continue; }
            if self.reach[h] < 1.0 { let q = self.path(h, p); self.v[h] = ((q - self.x[h]) / dt).clamp_length_max(3.0); self.x[h] = q; self.at[h] = q; continue; }
            // 鉛直靠掌心托住最硬；左右靠手指與拇指夾住，軟一些；沿著魚身只剩摩擦
            let (e, d) = (self.x[h] - p, self.v[h] - v); let part = |a: Vec3, k: f32, c: f32| a * (e.dot(a) * k + d.dot(a) * c);
            let f = (part(Vec3::Y, 3200.0, 30.0) + part(fwd, 1500.0, 16.0) + part(self.left, 900.0, 18.0)).clamp_length_max(110.0);
            for j in 0..4 { b.v[ks[j]] += f * (ws[j] / b.m[ks[j]] * dt); } push += f.dot(fwd);
            // 手臂：想停的點會隨呼吸與站姿微微飄；被甩動後約 0.1 秒才繃緊手臂
            let n = |r: f32, k: f32| noise2(t * r + k * 13.7 + h as f32 * 5.3, k * 3.1 + 0.5); let shaky = 0.25 + self.grip;
            let sway = Vec3::Y * (0.0042 * (t * 1.75).sin() + 0.0050 * n(0.55, 1.0) + 0.0011 * shaky * n(8.5, 2.0)) + self.left * (0.0055 * n(0.40, 3.0)) + fwd * (0.0060 * n(0.45, 4.0) + 0.0009 * shaky * n(7.5, 5.0));
            let ka = 170.0 * (1.0 + 1.1 * self.grip); let m = MH + 0.5 * b.mass; let ca = 2.0 * 0.34 * (ka * m).sqrt();
            self.load[h] += (f.y - self.load[h]) * dt / 0.45; // 手臂出的力慢慢跟上手上的重量
            let a = ((self.at[h] + sway - self.x[h]) * ka + (self.av[h] - self.v[h]) * ca - f + Vec3::Y * self.load[h]) / MH; self.v[h] += a * dt; self.x[h] += self.v[h] * dt;
        }
        if self.free.is_some() { return; }
        let sp = self.v[0].length().max(self.v[1].length()); let want = smooth(0.08, 0.55, sp); self.grip += (want - self.grip) * damp(if want > self.grip { 9.0 } else { 1.1 }, dt);
        // 側向的力落在腹部、質量在脊椎：一扭身整條魚就跟著側翻，手指再把背扶正
        let (k, h) = (6, 0.10 * b.hh[6]); let tq = push * h / (b.mass * 0.7 * (b.hh[k] * b.hh[k] + b.hw[k] * b.hw[k]) * 0.25);
        for i in 0..N { b.v[i] *= 1.0 - 0.8 * on * dt; b.roll_v[i] += on * (tq + b.up[i].cross(Vec3::Y).dot(b.t[i]) * 130.0 - 9.0 * b.roll_v[i]) * dt; }
    }
}
