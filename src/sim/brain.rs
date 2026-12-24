//! 魚的行為：巡游、注意、跟隨、猶豫、咬或放棄；上鉤後衝刺、鑽底、甩頭、跳躍。
//! 只輸出肌肉與鰭的驅動訊號，身體怎麼動由物理決定。
use super::{fish::*, terrain, water::Water};
use crate::math::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood { Cruise, Notice, Follow, Hesitate, Strike, Bitten, Run, Dive, Shake, Jump, Air, Tired, Flee, Held }

#[derive(Clone, Copy, Debug)]
pub struct Traits { pub bold: f32, pub wary: f32, pub hunger: f32, pub power: f32, pub jumpy: f32 }

/// 魚感受到的餌
#[derive(Clone, Copy, Debug, Default)]
pub struct Sense { pub on: bool, pub pos: Vec3, pub vel: Vec3, /// 這一刻的聲響（波爬啵聲、落水）
    pub sound: f32, pub still: f32, pub angler: Vec3 }

/// 被捧著時的動作排程：一次收縮（起點、長度、哪一種、往哪側、多用力、拍幾下）與呼吸（進度、週期、深淺）
#[derive(Clone, Copy, Debug)]
pub struct Act { pub t0: f32, pub dur: f32, pub kind: u8, pub side: f32, pub k: f32, pub beats: f32, pub next: f32, pub br: f32, pub bp: f32, pub bd: f32, pub n: u32,
    /// 眼球朝向（前後、上下）、想看的方向與下次轉動的時間
    pub look: [f32; 2], pub aim: [f32; 2], pub saccade: f32 }

#[derive(Clone)]
pub struct Brain {
    pub act: Act,
    pub mood: Mood, pub t: f32, pub next: f32,
    pub tr: Traits, pub interest: f32, pub energy: f32, pub fear: f32,
    pub way: Vec3, pub home: Vec3, pub rng: Rng,
    pub run_dir: Vec3, pub jumps: u32, rise: bool, pub tilt: f32, i_speed: f32, side: f32, gain: f32, err: f32,
}

impl Brain {
    pub fn new(rng: &mut Rng, home: Vec3) -> Self {
        let tr = Traits { bold: rng.r(0.35, 1.0), wary: rng.r(0.1, 0.8), hunger: rng.r(0.4, 1.0), power: rng.r(0.8, 1.15), jumpy: rng.r(0.4, 1.0) };
        Brain { act: Act { t0: -9.0, dur: 0.1, kind: 0, side: 1.0, k: 0.0, beats: 1.0, next: 0.0, br: 0.0, bp: 1.2, bd: 1.0, n: 0, look: [0.0; 2], aim: [0.0; 2], saccade: 0.0 }, mood: Mood::Cruise, t: 0.0, next: 3.0, tr, interest: 0.0, energy: 1.0, fear: 0.0, way: home, home, rng: Rng::new(rng.u() as u64), run_dir: Vec3::NEG_Z, jumps: 0, rise: false, tilt: 0.0, i_speed: 0.0, side: 0.0, gain: 1.0, err: 0.0 }
    }
    pub fn go(&mut self, m: Mood, dur: f32) { self.mood = m; self.t = 0.0; self.next = dur; }
    pub fn hooked(&self) -> bool { matches!(self.mood, Mood::Run | Mood::Dive | Mood::Shake | Mood::Jump | Mood::Air | Mood::Tired) }

    /// 朝 dir 方向以 speed（體長／秒）游：換成尾拍頻率、出力與轉向肌肉
    pub fn swim(&mut self, b: &Body, dir: Vec3, speed: f32, dt: f32) -> Drive {
        let fw = b.forward(); let d = dir.normalize_or(fw);
        let yaw = |v: Vec3| (-v.x).atan2(-v.z);
        let mut e = yaw(d) - yaw(fw);
        e = (e + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        // 幾乎直上直下時水平方位沒有意義，硬轉只會讓身體打滾：越陡轉得越少
        let hz = |v: Vec3| smooth(0.15, 0.70, vec2(v.x, v.z).length()); e *= hz(d) * hz(fw);
        // 頭在每一拍都會左右晃，濾掉再拿來轉向，不然轉向肌會抵銷擺尾；大角度時立刻反應
        let k = damp(lerp(3.0, 40.0, smooth(0.35, 0.9, (e - self.err).abs())), dt); self.err += (e - self.err) * k; let e = self.err;
        let real = b.speed_bl();
        self.i_speed = (self.i_speed + (speed - real) * dt * 0.35).clamp(-0.5, 1.2);
        let burst = speed > 4.0;
        // 尾拍頻率與出力：由 tests 的游速曲線反推
        let freq = if speed < 0.12 { 0.7 } else { 0.70 + 1.35 * speed + 0.07 * speed * speed };
        let amp = if speed < 0.12 { 0.05 } else { ((0.26 + 0.05 * speed + 0.015 * speed * speed) * (1.0 + 1.3 * self.i_speed + 1.6 * (speed - real) / speed.max(0.5)).clamp(0.12, 2.0)).clamp(0.03, 1.0) };
        let slow = smooth(1.2, 0.2, speed).max(smooth(0.15, 0.7, real - speed) * smooth(3.0, 1.5, speed)); // 太快時張開胸鰭煞車
        let pitch = d.y.clamp(-0.95, 0.95).asin();
        Drive { burst: 0.0, freq: freq.min(10.5), amp: if burst { amp.max(0.8) } else { amp } * self.tr.power, turn: (e * 1.1).clamp(-1.0, 1.0) * (0.30 + 0.35 * smooth(0.5, 2.0, e.abs()) + 0.12 * speed.min(3.5)), pitch,
            roll: self.tilt, shake: 0.0, flex: 0.0, mouth: 0.05 + 0.03 * (self.t * 2.2).sin(), gill: 0.12 + 0.12 * (self.t * 2.2 - 0.8).sin(), pect: slow, scull: vec3(0.0, d.y * 0.35 * slow, 0.0), tense: 0.0 }
    }

    /// C 形起步：先用全力往一側彎（轉向 dir 的那側），再反向甩尾推出去；時間隨體長變化。結束後回 false
    fn kick(&mut self, b: &Body, dir: Vec3, o: &mut Drive) -> bool {
        let ts = 0.072 * (b.len / 0.45); let fw = b.forward();
        if self.t < 0.02 || self.side == 0.0 { let e = fw.x * dir.z - fw.z * dir.x; self.side = if e < 0.0 { 1.0 } else { -1.0 }; let back = 0.5 - 0.5 * fw.dot(vec3(dir.x, 0.0, dir.z).normalize_or(fw)); self.gain = 0.55 + 1.35 * back.sqrt(); }
        o.pect = 0.0; o.mouth = o.mouth.max(0.12);
        if self.t < ts { o.turn = self.side * self.gain; o.amp = 0.0; true }
        else if self.t < ts * 1.9 { o.turn = -self.side * (0.35 + 0.45 * self.gain); o.amp = 0.3; o.freq = 6.0; true } else { false }
    }
    /// 量測用：從靜止起步往 dir 逃
    pub fn kick_for_test(&mut self, b: &Body, dir: Vec3, speed: f32, dt: f32) -> Drive { self.t += dt; let mut o = self.swim(b, dir, speed, dt); self.kick(b, dir, &mut o); o }
    pub fn think(&mut self, b: &Body, s: &Sense, w: &Water, tension: f32, dt: f32) -> Drive {
        self.t += dt; self.tilt = 0.0;
        let mouth = b.p[0]; let com = b.p[5];
        let surf = w.height(com.x, com.z); let bed = terrain::height(com.x, com.z);
        let depth = surf - com.y; let clear = com.y - bed;
        let tired = 1.0 - self.energy;
        // 避開湖底、岸邊與水面
        let avoid = |mut d: Vec3| {
            let ahead = com + b.forward() * b.len * 1.6;
            let g = terrain::height(ahead.x, ahead.z);
            if ahead.y - g < 0.25 { d.y += (0.35 - (ahead.y - g)).max(0.0) * 2.0; let n = terrain::normal(ahead.x, ahead.z, 0.3); d += vec3(n.x, 0.0, n.z) * 1.6; }
            // 前方有石頭或沉木就繞開
            for q in [com + b.forward() * b.len * 0.9, com + b.forward() * b.len * 1.7] { if let Some((s, n)) = terrain::solid(q, 0.30) { d += (n - d * n.dot(d).min(0.0)) * ((0.30 - s) * 3.2).min(1.6); } }
            if depth < b.len * 0.45 { d.y -= (b.len * 0.45 - depth) * 3.0; }
            let h = vec2(d.x, d.z).length().max(1e-3); d.y = d.y.clamp(-0.65 * h, 0.65 * h); // 平常游動不會爬升或俯衝得太陡
            d
        };
        let to = s.pos - mouth; let dist = to.length();
        match self.mood {
            Mood::Cruise => {
                if self.t > self.next || (self.way - com).length() < 0.6 {
                    let a = self.rng.r(0.0, 6.28); let r = self.rng.r(0.8, 3.6);
                    let (x, z) = (self.home.x + a.cos() * r, self.home.z + a.sin() * r);
                    let g = terrain::height(x, z);
                    self.way = terrain::clear(vec3(x, (g + self.rng.r(0.3, 1.1)).min(-0.35), z), 0.35); let d = self.rng.r(5.0, 12.0); self.go(Mood::Cruise, d);
                }
                self.energy = (self.energy + dt * 0.02).min(1.0); self.fear = (self.fear - dt * 0.05).max(0.0);
                // 注意到餌：聲音傳得遠，視線較短，遮蔽物旁的魚比較大膽
                if s.on && self.fear < 0.5 {
                    let near = (-(dist / 3.2).powi(2)).exp(); let hear = s.sound * (-(dist / 7.5).powi(2)).exp();
                    let mv = smooth(0.05, 0.6, s.vel.length());
                    self.interest += dt * near * (0.25 + mv) * self.tr.hunger + hear * 0.55 * self.tr.bold;
                    if self.interest > 0.45 { self.go(Mood::Notice, 0.35 + 0.5 * self.tr.wary); }
                }
                self.interest = (self.interest - dt * 0.03).max(0.0);
                let d = avoid(Quat::from_rotation_y(0.45 * (self.t * 0.8 + self.tr.wary * 9.0).sin()) * (self.way - com).normalize_or(Vec3::Z));
                let gait = 0.55 + 0.45 * (self.t * 0.7).sin().max(-0.6);
                self.swim(b, d, gait, dt)
            }
            Mood::Notice => {
                if self.t > self.next { let d = self.rng.r(6.0, 14.0); self.go(Mood::Follow, d); }
                if !s.on { self.go(Mood::Cruise, 4.0); }
                let mut o = self.swim(b, avoid(to), 0.25, dt); o.pect = 1.0; o
            }
            Mood::Follow => {
                if !s.on { self.interest = 0.0; self.go(Mood::Cruise, 4.0); }
                // 停頓後的動作最誘魚；一直不動會失去興趣；太靠近人會怕
                let pause = smooth(0.4, 1.6, s.still) * smooth(5.0, 2.5, s.still);
                self.interest += dt * (0.07 + 0.30 * pause * self.tr.hunger - 0.10 * smooth(4.0, 8.0, s.still)) + s.sound * 0.34 * self.tr.bold;
                self.interest -= dt * 0.08 * smooth(1.8, 3.2, s.vel.length());
                let scare = smooth(4.5, 2.0, (s.angler - com).length());
                self.interest -= dt * scare * 0.6;
                if dist < 1.6 && self.interest > 0.68 + 0.45 * self.tr.wary { self.go(Mood::Strike, 1.4); }
                else if dist < 1.1 && self.t > 1.0 { let d = self.rng.r(0.5, 1.8); self.go(Mood::Hesitate, d); }
                else if self.interest < 0.2 || self.t > self.next + 8.0 { self.interest = 0.0; self.fear = 0.6; self.go(Mood::Cruise, 5.0); }
                let aim = s.pos + vec3(0.0, -0.45, 0.0) - mouth;
                let sp = ((dist - 0.8) * 1.6).clamp(0.2, 2.8);
                self.swim(b, avoid(aim), sp, dt)
            }
            Mood::Hesitate => {
                if s.sound > 0.05 || s.vel.length() > 0.35 { self.interest += dt * 0.5 * self.tr.bold + s.sound * 0.35; }
                self.interest += dt * 0.16 * self.tr.hunger * smooth(0.3, 1.2, s.still);
                if !s.on { self.go(Mood::Cruise, 4.0); }
                if self.interest > 0.68 + 0.45 * self.tr.wary { self.go(Mood::Strike, 1.4); }
                else if self.t > self.next { if self.interest < 0.55 && self.rng.f() < self.tr.wary { self.interest = 0.0; self.fear = 0.7; self.go(Mood::Cruise, 6.0); } else { self.go(Mood::Follow, 6.0); } }
                let mut o = self.swim(b, vec3(to.x, to.y - 0.25, to.z), if dist > 0.7 { 0.5 } else { 0.0 }, dt); o.pect = 1.0; o
            }
            Mood::Strike => {
                // 衝刺咬餌：接近時張嘴吸入
                // 餌在水面時從下往上撞，頭與背會衝出水面
                let up = if s.pos.y > -0.10 { 0.55 * dist.min(0.35) * smooth(0.75, 0.30, dist) + 0.05 } else { 0.0 };
                let lead = s.pos + s.vel * (dist / 2.5).min(0.25) - mouth + Vec3::Y * up;
                let mut o = self.swim(b, lead, 6.0, dt);
                if self.t < 0.14 { o.amp = 1.0; o.freq = 8.0; } o.turn *= 1.3; o.mouth = smooth(0.42, 0.16, dist); o.gill = smooth(0.25, 0.08, dist);
                if self.t > self.next || !s.on { self.interest = 0.35; self.fear = 0.2; self.go(Mood::Follow, 5.0); }
                o
            }
            Mood::Bitten => {
                // 咬住後轉身往下帶
                let away = (com - s.angler).normalize_or(Vec3::NEG_Z);
                let y = if com.y > -0.22 { lerp(0.55, -0.55, smooth(0.08, 0.30, self.t)) } else { -0.55 }; // 在水面咬到的話先翻出水面再往下鑽
                let d = vec3(away.x + self.run_dir.x, y, away.z + self.run_dir.z); let mut o = self.swim(b, d, 2.6, dt); self.kick(b, d, &mut o);
                o.mouth = 0.12 + 0.6 * smooth(0.12, 0.0, self.t); o.gill = 0.9 * smooth(0.3, 0.05, self.t); o
            }
            Mood::Run | Mood::Dive | Mood::Shake | Mood::Jump | Mood::Air | Mood::Tired => self.fight(b, s, depth, clear, tension, tired, dt),
            Mood::Flee => {
                if self.t > self.next { self.fear = 1.0; self.interest = 0.0; self.go(Mood::Cruise, 8.0); }
                let g = terrain::height(self.home.x, self.home.z);
                let d = vec3(self.home.x, g + 0.5, self.home.z) - com;
                // 有體力的魚猛地彎身衝走；搏鬥後力竭的魚只是緩緩擺尾離開
                let sp = lerp(4.5, 1.2, smooth(0.3, 2.5, self.t)) * lerp(0.42, 1.0, smooth(0.35, 0.8, self.energy));
                let wander = 0.75 * (self.t * 1.15 + self.tr.bold * 9.0).sin() * smooth(0.5, 1.4, self.t); // 邊游邊左右探路
                let d = avoid(Quat::from_rotation_y(wander) * d.normalize_or(Vec3::NEG_Z)); let mut o = self.swim(b, d, sp, dt); if self.energy > 0.6 { self.kick(b, d, &mut o); } o
            }
            Mood::Held => self.held(dt),
        }
    }

    /// 被捧著：大半時間攤著喘氣，隔一陣子突然使勁。什麼時候動、動多久、往哪側都由亂數決定，不會一再重複
    fn held(&mut self, dt: f32) -> Drive {
        let r = &mut self.rng; let a = &mut self.act; let t = self.t; let tau = std::f32::consts::TAU;
        if t <= dt * 1.5 { *a = Act { t0: -9.0, next: r.r(0.35, 0.70), n: 0, br: r.f(), bp: 0.9, saccade: 0.6, ..*a }; }
        // 眼睛：定住一陣子，忽然轉一下；使勁時往後縮
        if t > a.saccade { a.saccade = t + r.r(0.5, 2.6); a.aim = [r.r(-0.13, 0.10), r.r(-0.10, 0.06)]; } for q in 0..2 { a.look[q] += (a.aim[q] - a.look[q]) * damp(38.0, dt); }
        if t >= a.next {
            // 剛離水時掙扎得最兇，之後越來越沒力
            let u = r.f(); a.kind = if a.n == 0 { 1 } else if u < 0.34 { 0 } else if u < 0.62 { 1 } else if u < 0.84 { 2 } else { 3 };
            a.t0 = t; a.side = if r.f() < 0.5 { 1.0 } else { -1.0 }; let e = 0.55 + 0.45 * self.energy; a.k = r.r(0.70, 1.10) * e / (1.0 + 0.05 * a.n as f32);
            (a.beats, a.dur) = match a.kind { 0 => { let b = r.r(1.0, 1.7); (b, b * r.r(0.20, 0.27)) } 1 => { let b = r.r(2.5, 5.0); (b, b * r.r(0.19, 0.25)) } 2 => (1.0, r.r(0.8, 1.5)), _ => (r.r(3.0, 6.0), r.r(0.45, 0.8)) };
            // 使勁之後要喘久一點；偶爾連著來兩下
            a.next = t + a.dur + if r.f() < 0.18 { r.r(0.15, 0.4) } else { r.r(0.9, 3.0) }; a.n += 1;
        }
        // 呼吸：嘴先張開，接著合上、鰓蓋掀開，再停一下。每一口的長短深淺都不同，偶爾大口喘
        a.br += dt / a.bp; if a.br >= 1.0 { a.br -= 1.0; let worn = (-(t - a.t0 - a.dur).max(0.0) / 2.5).exp() * a.k; a.bp = r.r(0.95, 1.65) * (1.0 - 0.32 * worn); a.bd = r.r(0.55, 1.0) + 0.35 * worn; if r.f() < 0.13 { a.bd = 1.7; a.bp *= 1.45; } }
        let x = a.br; let mut o = Drive { freq: 1.4, amp: 0.05, pect: 0.4, mouth: 0.13 + 0.33 * a.bd * smooth(0.0, 0.26, x) * smooth(0.66, 0.34, x), gill: 0.08 + 0.72 * a.bd * smooth(0.28, 0.54, x) * smooth(0.98, 0.62, x), ..Default::default() };
        // 閒著時身體也不是直的：微微彎著，隔一陣子換邊
        o.turn = 0.16 * noise2(t * 0.45, 7.7 + self.tr.bold * 31.0); o.flex = 0.0;
        let q = (t - a.t0) / a.dur; let left = t - a.t0 - a.dur; o.tense = smooth(0.0, 0.04, t - a.t0) * if left > 0.0 { (-left * 2.6).exp() } else { 1.0 } * match a.kind { 2 => 0.45, 3 => 0.5, _ => 1.0 };
        if (0.0..1.0).contains(&q) {
            let env = smooth(0.0, 0.10, q) * smooth(1.0, 0.45, q);
            match a.kind {
                0 => { o.turn += a.side * 1.55 * a.k * (q * a.beats * tau * 0.5 + 0.2).sin() * env; o.mouth += 0.22 * env; }
                1 => { // 拍子越來越慢、越來越小；一側比另一側用力
                    let ph = tau * a.beats * (q - 0.16 * q * q) * 1.1; let s = ph.sin(); o.turn += a.side * 1.95 * a.k * (s + 0.22) * env; o.amp = 0.45 * a.k * env; o.freq = a.beats / a.dur; o.flex = 1.5 * a.k * env; o.mouth = o.mouth.max((0.50 + 0.30 * a.k) * env); o.gill = o.gill.max(0.85 * env * smooth(0.08, 0.30, q)); }
                2 => { let env = smooth(0.0, 0.35, q) * smooth(1.0, 0.55, q); o.turn += a.side * 0.75 * a.k * env; }
                _ => { o.amp = 0.42 * a.k * env; o.freq = a.beats / a.dur; }
            }
        }
        o
    }

    fn fight(&mut self, b: &Body, s: &Sense, depth: f32, clear: f32, tension: f32, tired: f32, dt: f32) -> Drive {
        let com = b.p[5];
        let away = { let d = com - s.angler; vec3(d.x, 0.0, d.z).normalize_or(Vec3::NEG_Z) };
        // 體力：出力、張力都會消耗
        let effort = match self.mood { Mood::Run => 0.050, Mood::Dive => 0.040, Mood::Shake => 0.045, Mood::Jump => 0.075, Mood::Air => 0.03, _ => -0.012 };
        self.energy = (self.energy - dt * 1.20 * (effort + 0.0016 * tension) * (1.0 / self.tr.power)).clamp(0.0, 1.0);
        let air = b.sub[4] < 0.2 && b.sub[8] < 0.5;
        if air && self.mood != Mood::Air && (self.mood == Mood::Jump || b.vel().y > if self.energy > 0.12 { 0.55 } else { 0.9 }) { if self.mood == Mood::Jump || b.vel().y > 1.2 { self.jumps += 1; } self.go(Mood::Air, 1.5); }
        if self.t > self.next && self.mood != Mood::Air {
            let r = self.rng.f(); let e = self.energy;
            let near = depth < 1.9 && clear + depth > 0.8 && com.distance(s.angler) > 4.5; // 線太短時起跳會被竿子整條吊起來
            if e < 0.14 { let d = self.rng.r(1.5, 3.0); self.go(Mood::Tired, d); }
            else if near && r < 0.95 * self.tr.jumpy.sqrt() / (1.0 + 0.16 * self.jumps as f32) && e > 0.24 { self.rise = false; self.go(Mood::Jump, 1.9);
                // 順著線轉身往上衝：背對竿子時線從後面拉住嘴，頭會被扳下去，永遠出不了水面
                let sd = if (away.cross(Vec3::Y)).dot(b.forward()) < 0.0 { 1.0 } else { -1.0 }; let a = self.rng.r(1.7, 2.5); self.run_dir = Quat::from_rotation_y(a * sd) * away; }
            else if r < 0.62 { let d = self.rng.r(0.9, 2.2) * (0.5 + 0.7 * e); self.go(Mood::Run, d); let a = self.rng.r(-1.2, 1.2); self.run_dir = Quat::from_rotation_y(a) * away; }
            else if r < 0.80 { let d = self.rng.r(0.8, 1.6); self.go(Mood::Dive, d); }
            else if r < 0.94 { let d = self.rng.r(0.5, 1.1); self.go(Mood::Shake, d); }
            else { let d = self.rng.r(0.6, 1.8) * (0.5 + tired); self.go(Mood::Tired, d); }
        }
        let k = 0.45 + 0.55 * self.energy;
        let cover = terrain::COVERS.iter().map(|c| vec3(c.0, 0.0, c.1)).min_by(|a, b| a.distance(vec3(com.x, 0.0, com.z)).total_cmp(&b.distance(vec3(com.x, 0.0, com.z)))).unwrap();
        self.tilt = 0.0;
        let mouth = 0.35 + 0.3 * (tension / 20.0).min(1.0);
        let mut o = match self.mood {
            Mood::Run => { let mut d = self.run_dir; // 被線往上提到水面附近時，拚命往下鑽
                if clear > 0.3 { d.y = -0.42 * smooth(0.25, 0.70, clear) - 0.80 * smooth(0.55, 0.15, depth); } else { d.y = 0.15; } self.swim(b, d, 5.0 * k, dt) }
            Mood::Dive => { let mut d = (cover - vec3(com.x, 0.0, com.z)).normalize_or(away); d.y = if clear > 0.35 { -0.8 } else { 0.0 }; self.swim(b, d, 4.6 * k, dt) }
            Mood::Shake => { let mut o = self.swim(b, away + vec3(0.0, 0.25, 0.0), 1.0, dt); o.shake = 1.0; o }
            Mood::Jump => {
                // 太淺就先壓低一點換助衝距離，再抬頭全力往水面衝。肌肉只撐得住一瞬間的高頻擺尾；高頻時出力約 0.8 最快，再大反而失速（tests 的 scan_burst）
                let h = vec3(self.run_dir.x, 0.0, self.run_dir.z).normalize_or(away);
                if !self.rise && ((depth > 1.10 && b.forward().dot(h) > 0.2) || clear < 0.22 || self.t > 1.1) { self.rise = true; self.t = 0.0; }
                if !self.rise { let mut o = self.swim(b, h - Vec3::Y * 0.8, 4.5, dt); o.pect = 0.0; o }
                else { let mut o = self.swim(b, h + Vec3::Y * 3.0, 9.0, dt); o.amp = (0.80 * self.tr.power).clamp(0.70, 0.86); o.freq = 16.5 * (0.40 / b.len).sqrt().clamp(0.88, 1.12); o.burst = smooth(0.10, 0.45, self.energy); o.turn *= 0.5; o.pect = 0.0; o }
            }
            Mood::Air => {
                if b.sub[4] > 0.6 && self.t > 0.15 { let d = self.rng.r(0.35, 0.9); self.go(if self.energy > 0.12 { Mood::Run } else { Mood::Tired }, d); let a = self.rng.r(-0.9, 0.9); self.run_dir = Quat::from_rotation_y(a) * away; }
                // 離水後沒有水可推，整條身體左右翻成 C 形猛甩；游動波只剩一點，不然會和甩動抵成小 S 形
                let k = 2.2 * (0.55 + 0.45 * self.energy);
                Drive { freq: 4.6, amp: 0.10, turn: 0.35 * (self.t * 9.0).sin(), shake: k, flex: 0.5, roll: 0.0, mouth: 0.95, gill: 0.9, pect: 1.0, ..Default::default() }
            }
            _ => {
                // 累了還是想往深處去，但只剩一點力氣：線把頭吊住，身體就斜斜掛在線下掙扎；完全沒力才側身浮上來
                let left = smooth(0.0, 0.10, self.energy); self.tilt = 0.80 * (1.0 - left);
                // 被拉到水面時一陣一陣地翻身甩頭、用尾巴拍水，中間喘一口氣；越沒力拍得越輕
                let w = smooth(0.34, 0.14, depth) * smooth(0.10, 0.22, self.t) * smooth(0.95, 0.70, self.t) * (0.35 + 0.65 * left);
                let sg = if (self.run_dir.x * 37.0).sin() > 0.0 { 1.0 } else { -1.0 }; self.tilt = self.tilt.max(0.0) * (1.0 - w) + 0.85 * w * sg;
                let mut o = self.swim(b, away * 0.7 + Vec3::Y * if clear < 0.3 { 0.3 } else { -0.55 * left * smooth(0.75, 0.40, depth) }, lerp(0.6, 1.5, left) * k, dt);
                o.shake = o.shake.max(1.7 * w); o.amp = lerp(o.amp, 0.55, w); o.freq = lerp(o.freq, 6.0, w); o.gill = o.gill.max(0.9 * w); o
            }
        };
        if self.mood != Mood::Air { o.mouth = mouth; o.gill = o.gill.max(0.3 + 0.3 * (self.t * 7.0).sin()); }
        o
    }
}
