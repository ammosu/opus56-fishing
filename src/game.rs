//! 遊戲流程、玩家手部動作、鏡頭。物理全部在 sim；這裡只決定「手怎麼動」與「從哪裡看」。
use crate::math::*;
use crate::sim::{brain::*, fish::*, tackle::*, terrain, *};

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// 視角增量（弧度）
    pub look: Vec2,
    /// 主要動作：按住蓄力／收線
    pub main: bool,
    /// 抽竿／揚竿
    pub twitch: bool,
    /// 竿的上下左右（-1～1）
    pub rod: Vec2,
    /// 拖曳力調整量（牛頓）
    pub drag: f32,
    pub cam: bool, pub lure: bool, pub release: bool, /// 開關新手導覽
    pub help: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Ready, Charge, Swing, Flight, Fishing, Fight, /// 把魚引到腳邊、伸手撈起
    Scoop, Hold, Release, Lost }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CamMode { Auto, Eye, Lure, Under }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View { Eye, Lure, Under, Jump, Scoop, Hold, Release, Fixed }

/// 貼水拍餌時站的方位：在餌的外側斜著往回看，水面映的是頭頂的藍天白雲而不是近岸樹林。
/// 遊戲裡沒有釣客的身體，所以釣客要留在畫面外；餌越靠近人就越轉回正側面
pub fn lure_side(side: Vec3, toward: Vec3, dist: f32) -> Vec3 { let a = 48f32.to_radians() * smooth(3.0, 7.0, dist); side * a.cos() + toward * a.sin() }
#[derive(Clone, Copy, Debug)]
pub struct Camera { pub pos: Vec3, pub dir: Vec3, pub up: Vec3, pub fov: f32, pub focus: f32, pub aperture: f32 }
impl Camera {
    pub fn view(&self) -> Mat4 { glam::camera::rh::view::look_to_mat4(self.pos, self.dir, self.up) }
    pub fn at(pos: Vec3, target: Vec3, fov: f32) -> Self { let d = target - pos; Camera { pos, dir: d.normalize(), up: Vec3::Y, fov, focus: d.length(), aperture: 0.0 } }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Catch { pub len_cm: f32, pub kg: f32, pub jumps: u32, pub secs: f32 }

/// 撈魚的進度：朝哪邊撈、開始伸手與兩手都碰到魚的時刻（負值表示還沒）、托起的起點與魚頭起始方向、起始鏡頭
#[derive(Clone, Copy, Debug)]
pub struct Scoop { pub dir: Vec3, /// 魚在哪裡被撈起來（岸上的魚就地撈）
    pub spot: Vec3, pub land: bool, pub t0: f32, pub t1: f32, c0: Vec3, h0: Vec3, cam0: Camera, look: Vec3, turn: f32 }

#[derive(Clone)]
pub struct Game {
    pub coach: crate::coach::Coach,
    pub sc: Scoop, near_wait: f32,
    pub w: World, pub phase: Phase, pub t: f32, pub power: f32,
    pub yaw: f32, pub pitch: f32,
    rod_el: f32, rod_yaw: f32, tw: f32, strike: f32,
    pub reel: f32, handle: f32, pub lh: f32, pub cant: f32, pub elbow: Vec3, // lh：左手握住手把的程度；cant：捲線器往左偏的角度
   
    pub mode: CamMode, pub view: View, view_t: f32, pub cam: Camera, prev_cam: Camera, pub fixed: Option<Camera>,
    pub slow: f32, acc: f32, pub lead: f32,
    pub catch: Option<Catch>, pub best: f32, pub count: u32,
    pub msg: Option<(&'static str, f32)>, pub hint: f32,
    fight_t: f32, held_main: bool, queued: bool, pub ev: Vec<Event>, pub kind: LureKind, orbit: f32, shake: f32, pub time: f32,
    air_t: f32, rel_side: f32, rel_h: Vec3, jump_pos: Vec3, last: Option<usize>, peak: f32, ncast: u32,
    /// 視線：自動看向餌或魚的方向與比重、多久沒動滑鼠；fade 是換場的黑幕
    gaze: Vec3, gaze_w: f32, sub: bool, idle: f32, near_t: f32, cuts: u32, air: bool, under_t: f32, /// 魚被拉到水面時的低角度鏡頭：倒數秒數，負值表示這一場已經拍過
    surf_t: f32, gap: f32, /// 鏡頭連續地移到下一個鏡位：起點、已經過幾秒（負值表示沒有）、往下潛還是往上浮
    glide: (Camera, f32, bool), dodge: Vec3, pub fade: f32, eye_fov: f32, lift: f32,
}
pub fn eye() -> Vec3 { vec3(0.0, terrain::height(0.0, 0.0) + 1.60, 0.25) }

impl Game {
    pub fn new(seed: u64) -> Self {
        let h = Hand { pos: eye() + vec3(0.24, -0.42, -0.40), dir: vec3(0.1, 0.6, -0.8).normalize() };
        let cam = Camera { pos: eye(), dir: vec3(0.0, -0.1, -1.0).normalize(), up: Vec3::Y, fov: 58.0, focus: 12.0, aperture: 0.0 };
        let mut g = Game { coach: Default::default(), near_wait: 0.0, sc: Scoop { dir: Vec3::NEG_Z, spot: Vec3::NEG_Z * SPOT, land: false, t0: -1.0, t1: -1.0, c0: Vec3::ZERO, h0: Vec3::X, cam0: cam, look: Vec3::NEG_Z, turn: 0.0 }, w: World::new(seed, h), phase: Phase::Ready, t: 0.0, power: 0.0, yaw: 0.10, pitch: -0.10, rod_el: 0.75, rod_yaw: 0.12, tw: 9.0, strike: 9.0, reel: 0.0, handle: 0.0, lh: 1.0, cant: 0.38, elbow: vec3(-0.22, -0.56, -0.12), mode: CamMode::Auto, view: View::Eye, view_t: 9.0, cam, prev_cam: cam, fixed: None,
            slow: 1.0, acc: 0.0, lead: 0.0, catch: None, best: 0.0, count: 0, msg: None, hint: 0.0, fight_t: 0.0, held_main: false, queued: false, ev: vec![], kind: LureKind::Popper, orbit: 0.0, shake: 0.0, time: 0.0, sub: false, surf_t: 0.0, air_t: 0.0, rel_side: 1.0, rel_h: Vec3::NEG_Z, jump_pos: Vec3::ZERO, last: None, peak: 0.0, ncast: 0, gaze: Vec3::NEG_Z, gaze_w: 0.0, idle: 9.0, near_t: 0.0, cuts: 0, air: false, under_t: 0.0, gap: 0.0, glide: (cam, -1.0, false), dodge: Vec3::ZERO, fade: 1.0, eye_fov: 58.0, lift: 0.0 };
        g.w.angler = eye();
        g
    }
    fn go(&mut self, p: Phase) { self.phase = p; self.t = 0.0; }
    pub fn say(&mut self, m: &'static str, s: f32) { self.msg = Some((m, s)); }
    pub fn hooked_fish(&self) -> Option<&Fish> { self.w.hooked.map(|i| &self.w.fish[i]) }
    pub fn subject(&self) -> Option<usize> { self.w.hooked.or(self.w.hold.map(|h| h.fish)).or(self.w.fish.iter().position(|f| matches!(f.mind.mood, Mood::Strike | Mood::Follow | Mood::Hesitate | Mood::Notice))) }

    /// 每格呼叫一次；內部以固定時間步推進
    pub fn update(&mut self, dt: f32, inp: &Input) {
        let dt = dt.min(0.1); self.time += dt;
        self.ev.clear();
        self.idle = if inp.look.length() > 1e-4 { 0.0 } else { self.idle + dt }; self.fade = (self.fade - dt * 2.2).max(0.0);
        self.yaw = (self.yaw + inp.look.x).clamp(-1.3, 1.3); self.pitch = (self.pitch + inp.look.y).clamp(-0.9, 0.5);
        self.w.tk.drag_set = (self.w.tk.drag_set + inp.drag).clamp(2.0, 60.0);
        if let Some(m) = &mut self.msg { m.1 -= dt; if m.1 <= 0.0 { self.msg = None; } }
        self.flow(dt, inp);
        let mut c = std::mem::take(&mut self.coach); if inp.help { if c.on { c.stop(); } else { c.start(self.count); } } c.update(self, inp, dt); self.w.gentle = c.first(self.count);
        if self.w.gentle { self.w.tk.drag_set = self.w.tk.drag_set.clamp(6.0, 16.0); }
        if c.calls(self.count, dt) && self.w.lure_out && self.w.hooked.is_none() && !self.w.fish.iter().any(|f| matches!(f.mind.mood, Mood::Notice | Mood::Follow | Mood::Hesitate | Mood::Strike)) {
            let l = self.w.tk.lure_mid(); if let Some(f) = self.w.fish.iter_mut().filter(|f| matches!(f.mind.mood, Mood::Cruise | Mood::Flee)).min_by(|a, b| a.b.com().distance(l).total_cmp(&b.b.com().distance(l))) { let m = &mut f.mind; m.go(Mood::Cruise, 4.0); m.fear = 0.0; m.interest = 0.5; m.tr.wary = m.tr.wary.min(0.2); m.tr.hunger = 1.0; m.tr.bold = m.tr.bold.max(0.8); } }
        self.coach = c;
        // 導覽中關鍵動作第一次出現時放慢，新手才來得及做（平常咬餌只有一秒多）
        let easy = if !self.coach.on || self.strike < 0.5 { 1.0 } else { self.coach.slow };
        let want = if self.view == View::Jump { 0.22f32 } else { 1.0 }.min(easy);
        self.slow += (want - self.slow) * damp(if want < 1.0 { 18.0 } else { 5.0 }, dt);
        // 固定時間步
        self.acc += dt * self.slow;
        while self.acc >= TICK {
            self.acc -= TICK;
            self.hands(TICK, inp);
            self.w.tick();
            let ev = std::mem::take(&mut self.w.ev);
            for e in &ev { self.on_event(*e); }
            self.ev.extend(ev);
        }
        self.lead = self.acc;
        self.camera(dt);
        self.held_main = inp.main;
    }

    fn on_event(&mut self, e: Event) {
        match e {
            Event::Strike { .. } => { self.shake = 0.6; self.hint = 0.0; if self.phase == Phase::Fishing || self.phase == Phase::Flight { if !self.coach.on { self.say("揚竿！", 0.9); } } }
            Event::HookSet => { self.fight_t = 0.0; self.cuts = 0; self.gap = 0.0; self.under_t = 0.0; self.surf_t = 0.0; self.go(Phase::Fight); }
            Event::Thrown => { self.say(if self.phase == Phase::Fight { "脫鉤了" } else { "沒刺中，魚吐餌了" }, 2.0); self.go(Phase::Fishing); }
            Event::Broke => { self.say("斷線了", 2.2); self.go(Phase::Lost); }
            _ => {}
        }
    }

    fn flow(&mut self, dt: f32, inp: &Input) {
        self.t += dt;
        let press = inp.main && !self.held_main; let rel = !inp.main && self.held_main;
        let mut reel = 0.0;
        match self.phase {
            Phase::Ready => {
                self.w.lure_out = false;
                if inp.lure { self.kind = if self.kind == LureKind::Popper { LureKind::Minnow } else { LureKind::Popper }; self.w.tk.spec = LureSpec::of(self.kind); self.say(if self.kind == LureKind::Popper { "波爬" } else { "米諾" }, 1.2); }
                // 出手前先把多的線捲到竿尖下，等餌不亂晃才往後擺；太早按就先記著，好了立刻蓄力
                if press { self.queued = true; }
                let tk = &self.w.tk; let calm = tk.out < 0.68 && tk.swing() < 1.0 && (self.rod_el - 0.72).abs() < 0.22; // 竿還沒舉回來就不算穩
                if self.queued && self.t > 0.3 && (calm || self.t > 3.0) { self.queued = false; self.power = 0.0; self.go(Phase::Charge); }
            }
            Phase::Charge => { if inp.main && self.power >= 0.0 { self.power = (self.t / 1.15).min(1.0); } if (rel || !inp.main) && self.t > 0.5 { self.go(Phase::Swing); } }
            Phase::Swing => {}
            Phase::Flight => {
                let tk = &mut self.w.tk;
                if tk.lure_sub > 0.15 || tk.nose.y < terrain::height(tk.nose.x, tk.nose.z) + 0.03 || self.t > 5.0 { tk.bail_open = false; tk.spool_v = 0.0; let c = tk.tip().distance(tk.nose); tk.out = tk.out.min(c * 1.004 + 0.06); self.go(Phase::Fishing); }
            }
            Phase::Fishing => {
                if inp.main { reel = 0.62; }
                let tk = &self.w.tk;
                if self.w.hooked.is_none() && self.t > 0.5 && (tk.out < 1.7 || tk.lure_mid().distance(self.w.angler) < 2.4) { self.stow(); }
            }
            Phase::Fight => {
                self.fight_t += dt;
                // 負重越大手把越重：魚在衝時硬收只會空轉拖曳
                if inp.main { reel = 0.72 * (1.0 - 0.7 * smooth(0.55, 1.15, self.w.tk.tension / self.w.tk.drag_set.max(6.0))); }
                if let Some(i) = self.w.hooked {
                    let f = &self.w.fish[i]; let d = f.b.com() - self.w.angler; let flat = vec2(d.x, d.z).length();
                    // 路上有石頭或已經在岸上時先不撈，讓玩家再引一下；等太久就算了
                    if f.mind.energy < 0.35 && flat < 3.3 && f.b.com().y > -0.75 { self.near_wait += dt; if self.near_wait > 1.2 || self.spot_for(i).1 < 0.6 { 
                        // 自動鏡頭還在水邊或跟著跳躍時，先切回釣手眼裡再蹲下，不用黑幕
                        if self.mode == CamMode::Auto && self.view != View::Eye { self.air_t = 0.0; self.near_t = 0.0; self.under_t = 0.0; if self.surf_t > 0.0 { self.surf_t = -1.0; } } else { self.near_wait = 0.0; self.scoop(i); }
                    } }
                } else { self.go(Phase::Fishing); }
            }
            Phase::Scoop => self.scooping(dt),
            Phase::Hold => { if self.t > 0.8 && (press || inp.release) { self.let_go(); } }
            Phase::Release => { self.releasing(dt); let u = if self.sc.t1 < 0.0 { 0.0 } else { self.t - self.sc.t1 }; if u > 6.2 || (u > 1.5 && press) { if let Some(i) = self.last { self.w.fish[i].mind.go(Mood::Cruise, 4.0); } self.stow(); } }
            Phase::Lost => { if self.t > 1.8 { self.stow(); } }
        }
        if inp.cam { self.mode = match self.mode { CamMode::Auto => CamMode::Eye, CamMode::Eye => CamMode::Lure, CamMode::Lure => CamMode::Under, CamMode::Under => CamMode::Auto };
            self.say(match self.mode { CamMode::Auto => "鏡頭：自動", CamMode::Eye => "鏡頭：第一人稱", CamMode::Lure => "鏡頭：跟著餌", CamMode::Under => "鏡頭：水下" }, 1.2); }
        if inp.twitch && matches!(self.phase, Phase::Fishing | Phase::Fight) {
            let bitten = self.hooked_fish().is_some_and(|f| f.mind.mood == Mood::Bitten);
            if bitten { if self.strike > 0.5 { self.strike = 0.0; } } else if self.tw > 0.30 && self.w.hooked.is_none() { self.tw = 0.0; }
        }
        // 沒在動滑鼠時，身體慢慢轉向魚或餌
        if self.idle > 0.8 && self.w.lure_out && matches!(self.phase, Phase::Fishing | Phase::Fight) { let t = self.hooked_fish().map(|f| f.b.com()).unwrap_or(self.w.tk.lure_mid()) - self.w.angler; let a = (t.x.atan2(-t.z) - self.yaw).clamp(-0.8, 0.8); if a.abs() > 0.06 { self.yaw = (self.yaw + a * damp(0.9, dt)).clamp(-1.3, 1.3); } }
        self.reel += (reel - self.reel) * damp(9.0, dt);
    }
    pub fn stow(&mut self) { self.w.lure_out = false; self.w.hooked = None; self.w.hold = None; self.w.landing = false; self.catch = None; let h = self.w.hand; self.w.tk.spec = LureSpec::of(self.kind); self.w.tk.reset(h); if self.view == View::Release { self.glide = (self.cam, 0.0, false); self.view_t = 0.0; self.gaze_w = 0.0; } self.view = View::Eye; self.go(Phase::Ready); }

    /// 雙手把魚托起來：身體橫在面前
    pub fn hold_pose(&self) -> (Vec3, Vec3) {
        let fw = Quat::from_rotation_y(-HOLD_YAW) * Vec3::NEG_Z; let left = Vec3::Y.cross(fw).normalize() * 1.0;
        (vec3(0.0, terrain::height(0.0, 0.0) + 1.26, 0.10) + fw * 0.56, left)
    }
    /// 跪在水邊往前傾，眼睛離魚約一條手臂遠，手才搆得到
    fn kneel(&self) -> Vec3 { let s = self.sc.spot; let p = s - self.sc.dir * 0.56; vec3(p.x, (s.y + 0.64).max(terrain::height(p.x, p.z) + 0.42), p.z) }
    /// 走過去加蹲下要多久：魚越遠走越久
    fn kneel_secs(&self) -> f32 { 1.25 + 0.55 * (vec2(self.sc.spot.x, self.sc.spot.z).length() - SPOT).max(0.0) }
    /// 右手還握著竿子：左手快碰到魚才放下，線才會一直繃著，魚不會沉下去
    pub fn rodding(&self) -> bool { self.w.hold.is_none() || self.t - self.sc.t0 < RODDING }
    /// 挑撈魚的方向：水夠深，而且魚到那裡的路上沒有石頭和陸地。回傳（方位角, 擋住的程度）
    fn spot_for(&self, i: usize) -> (f32, f32) {
        let c = self.w.fish[i].b.com(); let a0 = c.x.atan2(-c.z); let dir = |t: f32| vec3(t.sin(), 0.0, -t.cos()); let mut best = (0.0, 9.0, 99.0f32);
        for k in -34..=34 { let t = k as f32 * 0.04; let p = dir(t) * SPOT; if terrain::height(p.x, p.z) > -0.17 || terrain::height(p.x * 0.8, p.z * 0.8) > -0.07 { continue; }
            let mut hit = 2.0 * terrain::solid(p, 0.45).map_or(0.0, |s| smooth(0.42, 0.10, s.0)); for j in 0..=8 { let q = vec3(c.x, 0.0, c.z).lerp(p, j as f32 / 8.0) - Vec3::Y * 0.05; hit += terrain::solid(q, 0.18).map_or(0.0, |s| smooth(0.16, 0.04, s.0)) + smooth(-0.14, -0.04, terrain::height(q.x, q.z)); }
            let e = (t - a0).abs() + hit * 0.8 + 0.25 * t.abs(); if e < best.2 { best = (t, hit, e); } }
        (best.0, best.1)
    }
    /// 魚累了、也夠近了：蹲下，把竿子往後帶，魚就被線引到腳邊
    fn scoop(&mut self, i: usize) {
        let t = self.spot_for(i).0; let dir = vec3(t.sin(), 0.0, -t.cos()); let c = self.w.fish[i].b.com(); let gy = terrain::height(c.x, c.z); let land = gy > -0.07;
        let (dir, spot) = if land { (facing(c), vec3(c.x, gy.max(0.0), c.z)) } else { (dir, dir * SPOT) };
        self.sc = Scoop { dir, spot, land, t0: -1.0, t1: -1.0, c0: Vec3::ZERO, h0: Vec3::X, cam0: self.cam, look: self.cam.dir, turn: 0.0 }; self.last = Some(i); self.w.landing = true;
        let m = &mut self.w.fish[i].mind; m.go(Mood::Tired, 99.0); m.energy = m.energy.min(0.10); self.go(Phase::Scoop);
    }
    fn scooping(&mut self, dt: f32) {
        let Some(i) = self.last else { return }; let t = self.t;
        // 撈點跟著魚：魚在岸上就走過去，不把牠拖過草地；在水裡則是伸手時身體再往魚那邊傾一點；
        // 被沉木擋住拉不過來時，往前跨一步踩進淺水裡去撈
        if self.sc.t1 < 0.0 && (self.sc.land || self.w.hold.is_some() || t > 2.2) { let c = self.w.fish[i].b.com(); let n = vec3(c.x, if self.sc.land { terrain::height(c.x, c.z).max(0.0) } else { 0.0 }, c.z);
            let (k, v) = if self.w.hold.is_none() && self.sc.land { (4.0, 9.0) } else { (5.0, 0.9) }; self.sc.spot += ((n - self.sc.spot) * damp(k, dt)).clamp_length_max(v * dt); if !self.sc.land { self.sc.spot = self.sc.spot.clamp_length_max(2.5); } self.sc.dir = aim(self.sc.dir, facing(self.sc.spot), damp(6.0, dt), 0.0); }
        let dir = self.sc.dir; let spot = self.sc.spot;
        let yaw = if self.sc.land && !self.rodding() { 0.0 } else { dir.x.atan2(-dir.z) }; self.yaw += (yaw - self.yaw) * damp(3.0, dt); let side = dir.cross(Vec3::Y);
        let from = |c: &Camera| [c.pos + dir * 0.22 - side * 0.30 - Vec3::Y * 0.40, c.pos + dir * 0.18 + side * 0.32 - Vec3::Y * 0.40];
        if self.w.hold.is_none() {
            let b = &self.w.fish[i].b; let c = b.com(); let far = vec2(c.x - spot.x, c.z - spot.z).length();
            if t > 6.5 && far > 0.75 { // 魚卡在別處拉不過來：退回原本的做法，不讓玩家卡住
                #[cfg(not(target_arch = "wasm32"))] if std::env::var("SCOOP_DBG").is_ok() { let c0 = b.com(); println!("退回：魚 ({:.2},{:.2},{:.2}) 水深 {:.2} 撈點 ({:.2},{:.2}) 差 {far:.2} 竿尖 {:?} 線 {:.2} 張力 {:.1} 石 {:?}", c0.x, c0.y, c0.z, -terrain::height(c0.x, c0.z), spot.x, spot.z, self.w.tk.tip(), self.w.tk.out, self.w.tk.tension, terrain::solid(c0, 0.25).map(|s| s.0)); }
                self.fade = 1.0; self.landed(i); self.lift(i); return; }
            if (t > self.kneel_secs() * 0.8 && far < 0.42 && b.vel().length() < 1.2) || (t > 2.2 && far < 0.60) || (t > 5.0 && far <= 0.75) {
                let gap = (0.112 * b.len).max(0.049) / b.len; let s = [0.462 - gap - 0.055, 0.462 + gap + 0.005]; let f = b.forward(); let left = vec3(f.x, 0.0, f.z).normalize_or(side * -1.0);
                self.w.hold = Some(crate::sim::Hold::scoop(i, left, s, dir, from(&self.cam), b)); self.sc.t0 = t;
            }
            return;
        }
        let (hc, left) = self.hold_pose(); let f1 = left.cross(Vec3::Y).normalize(); let len = self.w.fish[i].b.len; let fr = from(&self.cam);
        let Some(mut h) = self.w.hold else { return }; let u = t - self.sc.t0;
        // 左手先到頭後面，右手放下竿子後跟上
        if u > RODDING { self.w.tk.bail_open = true; } let r = [((u - 0.20) / 0.55).clamp(0.0, 1.0), ((u - RODDING) / 0.60).clamp(0.0, 1.0)]; for q in 0..2 { h.from[q] = fr[q]; if h.reach[q] < 1.0 { h.reach[q] = r[q]; } } if self.sc.t1 < 0.0 { h.face = dir; }
        let sm = 0.5 * (h.s[0] + h.s[1]);
        // 先碰到的那隻手就把魚托在水面，不讓牠沉下去
        if self.sc.t1 < 0.0 && !self.sc.land { for q in 0..2 { if h.reach[q] >= 1.0 { let d = (-0.05 - h.at[q].y).max(0.0).min(0.35 * dt); h.at[q].y += d; h.av[q] = Vec3::Y * (d / dt.max(1e-4)); } } }
        if self.sc.t1 < 0.0 { if r[1] >= 1.0 {
            self.sc.t1 = t; let b = &mut self.w.fish[i].b; b.held = true; self.sc.c0 = Hold::grip_at(b, sm).0; self.sc.h0 = (h.x[0] - h.x[1]).normalize_or(left);
            self.w.hooked = None; self.w.fish[i].mind.go(Mood::Held, 1e9); self.w.fish[i].mind.energy = 0.5; } }
        if self.sc.t1 >= 0.0 {
            // 托起：先離水，再轉身把魚橫到面前
            let (h0, h1) = (self.sc.h0, (left + Vec3::Y * 0.15).normalize()); let yw = |v: Vec3| v.z.atan2(v.x); let near = |a: f32| (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let (g0, dg) = (yw(dir), near(yw(f1) - yw(dir))); self.sc.turn = dg; let a0 = near(yw(h0) - g0); let da = near(near(yw(h1) - yw(f1)) - a0);
            let dur = 1.7 + 0.35 * da.abs() + 0.45 * (self.kneel().distance(self.hold_pose().0) - 0.9).max(0.0); let w = (t - self.sc.t1) / dur; let (kv, kh) = (smooth(0.0, 0.85, w), smooth(0.12, 1.0, w));
            let (a, p) = (g0 + dg * kh + a0 + da * kh, lerp(h0.y.clamp(-0.9, 0.9).asin(), h1.y.asin(), smooth(0.0, 0.5, w))); let hd = vec3(a.cos() * p.cos(), p.sin(), a.sin() * p.cos());
            let c1 = hc + left * (len * 0.46) - h1 * (len * sm); let (k0, k1) = (self.kneel(), self.hold_cam(false, 0.0).pos); // 相對於眼睛的前後左右各自內插，再跟著身體轉
            let loc = |v: Vec3, f: Vec3| vec2(v.dot(f), v.dot(f.cross(Vec3::Y))); let o = loc(self.sc.c0 - k0, dir).lerp(loc(c1 - k1, f1), kh); let f = vec3((g0 + dg * kh).cos(), 0.0, (g0 + dg * kh).sin()); let c = k0.lerp(k1, kh) + f * o.x + f.cross(Vec3::Y) * o.y; let c = vec3(c.x, lerp(self.sc.c0.y, c1.y, kv), c.z);
            for q in 0..2 { let n = c + hd * (len * (sm - h.s[q])); h.av[q] = ((n - h.at[q]) / dt.max(1e-4)).clamp_length_max(2.0); h.at[q] = n; }
            h.left = vec3(hd.x, 0.0, hd.z).normalize_or(left); h.rise = kh; h.face = aim(dir, f1, kh, dg);
            if w >= 1.0 { h.av = [Vec3::ZERO; 2]; h.rise = 1.0; h.left = left; h.face = f1; self.w.hold = Some(h); self.landed(i); return; }
        }
        self.w.hold = Some(h);
    }
    /// 魚到手了：記下成績
    fn landed(&mut self, i: usize) {
        let f = &mut self.w.fish[i]; let c = Catch { len_cm: f.b.len * 100.0, kg: f.b.mass, jumps: f.mind.jumps, secs: self.fight_t }; if f.mind.mood != Mood::Held { f.mind.go(Mood::Held, 1e9); f.mind.energy = 0.5; }
        self.best = self.best.max(c.kg); self.count += 1; self.catch = Some(c); self.w.hooked = None; self.w.landing = false; self.go(Phase::Hold);
    }
    pub fn lift(&mut self, i: usize) {
        let (c, left) = self.hold_pose();
        let b = &mut self.w.fish[i].b; let old = b.clone();
        let nb = { let mut n = Body::new(old.len, c + left * (old.len * 0.46) + Vec3::Y * 0.03, (left + Vec3::Y * 0.15).normalize()); n.phase = old.phase; n.mouth = old.mouth; n.held = true; n };
        *b = nb;
        let up = Vec3::Y * 0.15;
        let c0 = c + left * (old.len * 0.46);
        let gap = (0.112 * old.len).max(0.049) / old.len; let s = [0.462 - gap - 0.055, 0.462 + gap + 0.005]; let at = |s: f32| c0 - (left + up).normalize() * (old.len * s);
        let h = crate::sim::Hold::new(i, left, s, [at(s[0]), at(s[1])], &self.w.fish[i].b); self.w.hold = Some(h); self.w.soak(i);
        self.last = Some(i);
    }
    /// 放流：彎下腰把魚放回水裡，魚頭朝外；在水裡托著讓牠喘一口氣，鬆手後由牠自己踢尾游走
    fn let_go(&mut self) { self.sc.dir = vec3(-0.02, 0.0, -1.0).normalize(); self.sc.spot = self.sc.dir * SPOT; self.sc.land = false; self.sc.t0 = 0.0; self.sc.t1 = -1.0; self.w.landing = false; self.w.lure_out = false; self.go(Phase::Release); }
    fn releasing(&mut self, dt: f32) {
        let t = self.t; let dir = self.sc.dir; let side = dir.cross(Vec3::Y); let Some(mut h) = self.w.hold else { return }; let i = h.fish;
        let c = &self.cam; h.from = [c.pos + dir * 0.22 - side * 0.30 - Vec3::Y * 0.40, c.pos + dir * 0.18 + side * 0.32 - Vec3::Y * 0.40];
        if h.free.is_some() { let u = 1.0 - (t - self.sc.t1) / 0.75; h.reach = [u.clamp(0.0, 0.999); 2]; self.w.hold = if u > 0.0 { Some(h) } else { None }; return; }
        let (hc, left) = self.hold_pose(); let f1 = left.cross(Vec3::Y).normalize(); let len = self.w.fish[i].b.len; let sm = 0.5 * (h.s[0] + h.s[1]);
        let h0 = (left + Vec3::Y * 0.15).normalize(); let h1 = (dir - side * 0.45 - Vec3::Y * 0.06).normalize(); let (a0, a1) = (h0.z.atan2(h0.x), h1.z.atan2(h1.x)); let mut da = a1 - a0; if da > std::f32::consts::PI { da -= std::f32::consts::TAU; } if da < -std::f32::consts::PI { da += std::f32::consts::TAU; }
        let w = t / 1.9; let (kv, kh) = (smooth(0.08, 1.0, w), smooth(0.0, 0.92, w)); let (a, p) = (a0 + da * kh, lerp(h0.y.asin(), h1.y.asin(), kv)); let hd = vec3(a.cos() * p.cos(), p.sin(), a.sin() * p.cos());
        let c0 = hc + left * (len * 0.46) - h0 * (len * sm); let c1 = dir * (SPOT + 0.10) - Vec3::Y * 0.11; let c = c0.lerp(c1, kh); let c = vec3(c.x, lerp(c0.y, c1.y, kv), c.z);
        for q in 0..2 { let n = c + hd * (len * (sm - h.s[q])); h.av[q] = ((n - h.at[q]) / dt.max(1e-4)).clamp_length_max(2.0); h.at[q] = n; }
        h.left = vec3(hd.x, 0.0, hd.z).normalize_or(left); h.rise = 1.0 - kh; h.face = f1.lerp(dir, kh).normalize_or(dir);
        if t > 2.5 { // 鬆手
            self.sc.t1 = t; h.free = Some(h.x); h.reach = [0.999; 2]; let f = &mut self.w.fish[i]; f.b.held = false; f.mind.energy = 0.45; f.mind.go(Mood::Flee, 9.0); }
        self.w.hold = Some(h);
    }

    /// 手的動作：把輸入變成握把位置與竿的方向
    fn hands(&mut self, dt: f32, inp: &Input) {
        self.tw += dt; self.strike += dt;
        let aside = self.phase == Phase::Scoop && self.sc.land && !self.rodding(); let e = if self.phase == Phase::Scoop && !aside { crate::gfx::arms::body(self).0 } else { eye() }; // 蹲下時手跟著身體走
        let (mut el, mut yo, mut rate) = (0.72f32, 0.10f32, 9.0f32);
        let mut grip = vec3(0.215, -0.365, -0.43);
        match self.phase {
            // 剛放流或剛收完線時竿子還壓得很低：先慢後快舉回來，猛抽會把垂在水裡的餌扯斷
            Phase::Ready => rate = 0.3 + 4.2 * smooth(0.0, 1.2, self.t),
            Phase::Lost => {}
            Phase::Charge => { let k = smooth(0.0, 0.45, self.t); el = lerp(0.72, 2.2, k); yo = 0.04; grip = vec3(0.215, -0.365 + 0.305 * k, -0.43 + 0.35 * k); rate = 14.0; }
            Phase::Swing => {
                // 前揮：先慢後快再煞停；竿身儲能把餌甩出去
                let dur = 0.25;
                let x = (self.t / dur).min(1.0); let s = x * x * (1.9 - 0.9 * x);
                el = lerp(2.2, 0.62, s.min(1.0)); yo = 0.03; rate = 70.0;
                grip = vec3(0.21, -0.06 - 0.26 * s, -0.08 - 0.52 * s);
                let v = self.w.tk.lure_vel(); let fwd = Quat::from_rotation_y(-self.yaw) * Vec3::NEG_Z;
                let ang = v.y.atan2(v.dot(fwd).max(0.01));
                let sp = v.length(); let fading = sp < self.peak * 0.985; self.peak = self.peak.max(sp);
                let ahead = (self.w.tk.nose - self.w.tk.tip()).dot(fwd);
                if (x > 0.6 && v.dot(fwd) > 8.0 && ang < 0.60 && ang > 0.12 && (fading || ang < 0.40)) || (self.t > dur && ahead > 0.0 && ang < 0.8 && ang > 0.1) || self.t > dur + 0.35 {
                    self.peak = 0.0; self.w.tk.bail_open = true; self.w.lure_out = true; self.ncast += 1; self.go(Phase::Flight); }
            }
            Phase::Flight => {
                el = 0.50; yo = 0.04; rate = 10.0; grip = vec3(0.21, -0.34, -0.60);
                // 手指輕壓線杯控制落點：估計照現在的速度會落在哪，超過想要的距離就多壓一點
                let tk = &self.w.tk; let mut p = tk.lure_mid() - self.w.angler; let mut v = tk.lure_vel(); let h = -self.w.angler.y;
                for _ in 0..60 { if p.y < h { break; } v += (vec3(0.0, -9.81, 0.0) - v * v.length() * 0.0125) * 0.05; p += v * 0.05; }
                self.w.tk.finger = ((vec2(p.x, p.z).length() - Self::reach(self.power)) * 0.12).clamp(0.0, 1.6);
            }
            Phase::Fishing => {
                el = 0.24 + inp.rod.y * 0.5; yo = 0.42 + inp.rod.x * 0.7;
                // 抽竿：竿尖往側後方抖一下再送回
                let k = if self.tw < 0.12 { smooth(0.0, 0.12, self.tw) } else { 1.0 - smooth(0.14, 0.50, self.tw) };
                yo += 0.175 * k; el -= 0.03 * k; if self.tw < 0.5 { rate = 30.0; }
            }
            Phase::Fight => { el = 0.76 + inp.rod.y * 0.55; yo = 0.30 + inp.rod.x * 0.9; rate = 7.0; }
            // 竿尖往後帶到撈魚處的正上方；伸手時把竿子往右後方放下
            Phase::Scoop if self.rodding() => { // 看著竿尖修正：讓它停在撈點正上方
                let e = self.w.tk.tip() - self.sc.spot; let sd = self.sc.dir.cross(Vec3::Y); el = (1.42 + 1.9 * e.dot(self.sc.dir)).clamp(0.9, 2.35); yo = (0.0 - 1.2 * e.dot(sd)).clamp(-0.9, 0.9); rate = 3.6; grip = vec3(0.25, -0.42, -0.26); }
            Phase::Hold | Phase::Release | Phase::Scoop if aside || self.phase != Phase::Scoop => { el = -0.6; yo = 0.9; grip = vec3(0.45, -0.75, -0.1); }
            Phase::Scoop => { el = 0.35; yo = 1.90; grip = vec3(1.15, -0.30, 0.45); rate = 6.0; }
            Phase::Hold | Phase::Release => {}
        }
        if self.strike < 0.7 && matches!(self.phase, Phase::Fishing | Phase::Fight) { let k = smooth(0.0, 0.16, self.strike); el = lerp(el, 1.35, k); yo = lerp(yo, 0.35, k); rate = 20.0; }
        if matches!(self.phase, Phase::Ready | Phase::Charge) { self.w.tk.steady(dt); }
        self.rod_el += (el - self.rod_el) * damp(rate, dt); self.rod_yaw += (yo - self.rod_yaw) * damp(rate, dt);
        let q = Quat::from_rotation_y(-self.yaw);
        let sway = vec3((self.time * 1.1).sin() * 0.004, (self.time * 1.7).sin() * 0.005, 0.0);
        let r = Quat::from_rotation_y(-self.rod_yaw) * vec3(0.0, self.rod_el.sin(), -self.rod_el.cos());
        let want = e + q * (grip + sway); let cur = self.w.hand.pos; let pos = cur + (want - cur) * damp(if self.phase == Phase::Ready { rate * 2.0 } else { rate.max(14.0) }, dt);
        self.w.hand_to(Hand { pos, dir: (q * r).normalize() });
        // 左手：拋竿與伸手撈魚時放開手把，餌快落水時握回去；沒握著就收不了線
        let want = match self.phase { Phase::Ready | Phase::Fishing | Phase::Fight => true, Phase::Flight => self.t > 0.55, Phase::Scoop => self.w.hold.is_none(), _ => false }; self.lh = (self.lh + if want { dt / 0.45 } else { -dt / 0.24 }).clamp(0.0, 1.0); let on = smooth(0.85, 1.0, self.lh);
        let cw = match self.phase { Phase::Charge | Phase::Swing => 0.05, Phase::Flight => 0.20, Phase::Scoop => 0.15, _ => 0.42 }; self.cant += (cw - self.cant) * damp(6.0, dt);
        let t = &mut self.w.tk;
        let spot = self.sc.spot + Vec3::Y * if self.sc.land { -0.12 } else { 0.0 }; let rodding = self.w.hold.is_none() || self.t - self.sc.t0 < RODDING;
        t.reel_rate = if matches!(self.phase, Phase::Fishing | Phase::Fight) { self.reel * on } else if self.phase == Phase::Scoop && rodding { ((t.out - t.tip().distance(spot) + 0.05) * 2.5).clamp(-0.9, 1.1) } else if matches!(self.phase, Phase::Ready | Phase::Charge) { ((t.out - 0.57) * 6.0).clamp(0.0, 2.4) } else { 0.0 };
        self.handle += t.reel_rate * dt; let el = crate::gfx::arms::left_elbow(self); self.elbow = self.elbow.lerp(el, damp(11.0 + 45.0 * (1.0 - self.lh), dt));
        let t = &self.w.tk;
        let f = if let Some(i) = self.subject() { let b = &self.w.fish[i].b; if self.w.lure_out && b.com().distance(t.nose) > 3.0 { t.nose } else { b.p[4] } } else if self.w.lure_out { t.nose } else { vec3(0.0, 0.0, -4.5) };
        self.w.focus = f;
    }

    /// 捧魚的鏡位：魚橫在面前
    fn hold_cam(&mut self, first: bool, dt: f32) -> Camera {
        let (hc, left) = self.hold_pose(); let i = self.last.unwrap_or(0); let l = self.w.fish[i].b.len;
                let fw = Quat::from_rotation_y(-HOLD_YAW) * Vec3::NEG_Z; let p = hc - fw * (0.17 + l * 0.80) + Vec3::Y * 0.095;
                // 手被魚甩開時，身體也跟著晃一點點
                let give = self.w.hold.map_or(Vec3::ZERO, |h| (h.x[0] - h.at[0] + h.x[1] - h.at[1]) * 0.5); self.rel_h = if first { give } else { self.rel_h.lerp(give, damp(5.0, dt)) };
                let sw = vec3((self.time * 0.6).sin() * 0.012, (self.time * 0.8).sin() * 0.008, 0.0) - self.rel_h * 0.35;
                Camera { aperture: 0.0021, ..Camera::at(p + sw, hc + left * (l * 0.02) - vec3(0.0, 0.010 + l * 0.02, 0.0), 37.0) }
    }
    fn camera(&mut self, dt: f32) {
        self.view_t += dt; self.shake = (self.shake - dt * 1.6).max(0.0);
        let airborne = self.hooked_fish().is_some_and(|f| (f.mind.mood == Mood::Air && (self.air || f.b.com().y > 0.0)) || (f.mind.mood == Mood::Jump && f.b.p[0].y > -0.10 && f.b.v[1].y > 1.4));
        // 慢動作只給每場的第一跳，之後要夠高、夠久沒切過才再給一次；其他的跳躍留在釣手眼裡看
        if airborne && !self.air { let v = self.hooked_fish().map_or(0.0, |f| f.b.vel().y); if self.cuts == 0 || (self.cuts < 3 && v > 1.9 && self.air_t < -9.0) { self.cuts += 1; self.air_t = 0.40; } }
        if airborne && self.air_t > 0.0 { self.air_t = 0.40; } else { self.air_t -= dt * self.slow.max(0.55); } self.air = airborne;
        // 有魚靠過來：自動鏡頭切到餌旁邊，看得到波爬的動作和咬餌那一下
        let l0 = self.w.tk.lure_mid(); let near = self.w.lure_out && self.phase == Phase::Fishing && self.w.fish.iter().any(|f| matches!(f.mind.mood, Mood::Follow | Mood::Hesitate | Mood::Strike | Mood::Bitten) && f.b.p[0].distance(l0) < 2.2);
        self.near_t = if near { (self.near_t + dt).clamp(0.0, 1.6) } else if self.phase == Phase::Fishing { if self.near_t > 0.3 { self.near_t - dt * 0.9 } else { 0.0 } } else { (self.near_t - dt * 2.2).max(0.0) };
        // 搏魚拖久了就潛到水下看幾秒：魚夠深、正在用力時才切，一跳起來馬上切回
        let deep = self.hooked_fish().is_some_and(|f| matches!(f.mind.mood, Mood::Run | Mood::Dive | Mood::Shake) && f.b.com().y < -0.28 && f.b.com().distance(self.w.angler) > 4.0);
        if self.phase != Phase::Fight || self.air { self.under_t = 0.0; } else if self.under_t > 0.0 { self.under_t -= dt; self.gap = 0.0; } else { self.gap = if self.view == View::Eye { self.gap + dt } else { 0.0 }; if self.gap > 4.5 && deep { self.under_t = 3.4; } }
        // 魚累了被拖到水面、離岸還有一小段：切到水邊低角度看牠翻身拍水，一場只切一次
        let up = self.hooked_fish().is_some_and(|f| { let c = f.b.com(); f.mind.mood == Mood::Tired && c.y > -0.13 && (3.6..7.0).contains(&vec2(c.x - self.w.angler.x, c.z - self.w.angler.z).length()) });
        if self.phase == Phase::Fight && self.surf_t == 0.0 && self.mode == CamMode::Auto && up && self.view == View::Eye && self.view_t > 2.0 { self.surf_t = 3.4; }
        if self.surf_t > 0.0 { self.surf_t -= dt; let gone = self.surf_t < 2.4 && self.hooked_fish().is_none_or(|f| f.b.p.iter().all(|p| p.y < -0.22)); if self.surf_t <= 0.0 || self.phase != Phase::Fight || self.air || gone { self.surf_t = -1.0; } } // 魚潛下去就切回來，不空拍水面
        let want = match (self.phase, self.mode) {
            (Phase::Scoop, _) => View::Scoop, (Phase::Hold, _) => View::Hold, (Phase::Release, _) => if self.sc.t1 < 0.0 || self.t < self.sc.t1 + 1.0 { View::Scoop } else { View::Release },
            (Phase::Fight, CamMode::Auto) if self.air_t > 0.0 => View::Jump,
            (Phase::Fishing | Phase::Fight, CamMode::Auto) if self.near_t > 0.3 => View::Lure,
            (Phase::Fight, CamMode::Auto) if self.surf_t > 0.0 => View::Lure,
            (Phase::Fight, CamMode::Auto) if self.under_t > 0.0 => View::Under,
            (Phase::Fishing | Phase::Fight, CamMode::Lure) => View::Lure,
            (Phase::Fishing | Phase::Fight, CamMode::Under) => View::Under,
            _ => View::Eye,
        };
        if want != self.view { let cut = if want == View::Scoop { !matches!(self.view, View::Eye | View::Hold) } else { !(want == View::Hold && self.view == View::Scoop) && (matches!(want, View::Hold | View::Release) || matches!(self.view, View::Hold | View::Release)) && !(want == View::Release && self.view == View::Scoop) }; if want == View::Release && !cut { self.glide = (self.cam, 0.0, true); } if cut { self.fade = 1.0; } if want == View::Scoop { self.sc.cam0 = self.cam; if cut { self.sc.cam0.pos = Vec3::ZERO; } } self.view = want; self.view_t = 0.0; self.prev_cam = self.cam; }
        // 米諾潛下去以後，跟餌的鏡頭也要下水，不然只拍得到水面的倒影
        let dive = self.kind == LureKind::Minnow && self.view == View::Lure && l0.y < if self.sub { -0.10 } else { -0.24 };
        if dive != self.sub { self.sub = dive; if self.view == View::Lure { self.view_t = 0.0; self.prev_cam = self.cam; } }
        let first = self.view_t == 0.0;
        let q = Quat::from_rotation_y(-self.yaw);
        let bob = vec3((self.time * 0.9).sin() * 0.006, (self.time * 1.3).sin() * 0.008, 0.0);
        let mut c = Camera { pos: eye() + bob + q * vec3(0.03, -0.09, 0.27), dir: (q * Quat::from_rotation_x(self.pitch) * Vec3::NEG_Z).normalize(), up: Vec3::Y, fov: 58.0, focus: 14.0, aperture: 0.0008 };
        let lure = self.w.tk.lure_mid(); let toward = { let d = lure - eye(); vec3(d.x, 0.0, d.z).normalize_or(Vec3::NEG_Z) };
        match self.view {
            View::Eye | View::Fixed => {
                // 視線自然跟著餌或魚；專注時視野收窄一點，換目標時眼睛是轉過去的，不會瞬移
                let on = matches!(self.phase, Phase::Flight | Phase::Fishing | Phase::Fight); let t = self.hooked_fish().map(|f| f.b.p[3]).unwrap_or(lure); let d = (t - c.pos).normalize_or(Vec3::NEG_Z);
                if self.gaze_w < 0.01 || first { self.gaze = d; } else { let a = self.gaze.angle_between(d); self.gaze = self.gaze.lerp(d, damp(5.0, dt).min(1.7 * dt / a.max(1e-3))).normalize_or(d); } // 頭轉得再快也有上限，魚在腳邊亂竄時才不會跟著猛甩
                // 魚拉到腳邊就低頭盯著牠看，不再望著遠方的湖面
                let nk = if self.phase == Phase::Fight && !self.air { smooth(7.0, 2.8, (t - c.pos).length()) } else { 0.0 };
                self.gaze_w += (if on { 1.0 + 0.80 * nk } else { 0.0 } - self.gaze_w) * damp(if on { 2.2 } else { 3.5 }, dt);
                c.dir = c.dir.lerp(self.gaze, 0.45 * self.gaze_w).normalize(); let up = if self.phase == Phase::Fight && !self.air { 0.075 * (1.0 - nk) } else { 0.0 }; self.lift += (up - self.lift) * damp(2.5, dt); c.dir = (c.dir + Vec3::Y * self.lift).normalize(); // 搏魚時頭抬高一點，看得到竿尖
                if on { c.focus = (t - c.pos).length(); }
                let far = smooth(4.0, 12.0, (t - c.pos).length()); let fv = if !on { 58.0 } else if self.phase == Phase::Fight { if self.air { 50.0 } else { lerp(64.0, 47.0, nk) } } else { lerp(58.0, 49.0, far) };
                c.fov = if first { fv } else { self.eye_fov + (fv - self.eye_fov) * damp(if self.air { 6.0 } else { 1.8 }, dt) }; self.eye_fov = c.fov;
                c.pos += vec3((self.time * 47.0).sin(), (self.time * 39.0).sin(), 0.0) * 0.006 * self.shake;
            }
            View::Lure if self.sub => {
                // 在餌的側前方、比餌低一點，往回看：餌在前、跟上來的魚在後
                let side = toward.cross(Vec3::Y); let l = lure;
                let fish = self.hooked_fish().or_else(|| self.w.fish.iter().filter(|f| matches!(f.mind.mood, Mood::Follow | Mood::Hesitate | Mood::Strike | Mood::Bitten)).min_by(|a, b| a.b.p[0].distance(l).total_cmp(&b.b.p[0].distance(l)))).map(|f| f.b.p[1]).filter(|p| p.distance(l) < 2.6);
                let want = fish.map_or(l, |f| l.lerp(f, 0.34)); if first { self.jump_pos = want; } else { self.jump_pos = self.jump_pos.lerp(want, damp(8.0, dt)); } let t = self.jump_pos;
                let r = 0.62 + 0.55 * fish.map_or(0.0, |f| f.distance(l)).min(1.6); if first { self.rel_side = r; } else { self.rel_side += (r - self.rel_side) * damp(1.6, dt); } let r = self.rel_side;
                let mut p = t + side * r * 0.86 - toward * r * 0.50 - Vec3::Y * 0.10 * r; p.y = p.y.min(-0.14).max(terrain::height(p.x, p.z) + 0.14);
                c = Camera { aperture: 0.003, ..Camera::at(p, t, 44.0) }; c.focus = (l - p).length();
            }
            View::Lure => {
                let side = toward.cross(Vec3::Y);
                let t = self.hooked_fish().map(|f| f.b.p[3]).unwrap_or(lure); let r = if self.w.hooked.is_some() { 1.15 } else if self.mode == CamMode::Auto { 0.80 } else { 0.42 };
                let mut p = t + lure_side(side, toward, vec2(t.x - eye().x, t.z - eye().z).length()) * r; p.y = self.w.water.height(p.x, p.z).max(-0.02) + 0.11 * (r / 0.42).sqrt();
                if self.surf_t > 0.0 { if first { self.jump_pos = terrain::vista(t, 1.25, toward, 0.20) - t; } p = t + self.jump_pos; p.y = self.w.water.height(p.x, p.z).max(-0.02) + 0.20; }
                c = Camera { aperture: 0.004, ..Camera::at(p, vec3(t.x, t.y.max(-0.05), t.z), 34.0) };
            }
            View::Under => {
                let i = self.subject(); let (t, len) = i.map(|i| (self.w.fish[i].b.p[5], self.w.fish[i].b.len)).unwrap_or((lure, 0.3));
                self.orbit += dt * 0.12;
                // 搏鬥時貼近拍，魚身才有明暗
                let ft = self.phase == Phase::Fight; let a = 0.9 + 0.5 * self.orbit.sin(); let mut dv = vec3(a.cos(), -0.18, a.sin());
                // 慢慢繞到魚的側面，一開始在哪一側就維持那一側；魚自己轉身仍看得到
                if let (true, Some(i)) = (ft, i) { let b = &self.w.fish[i].b; let h = b.p[2] - b.p[7]; let h = vec3(h.x, 0.0, h.z); let h = if h.length() > 0.25 * len { h.normalize() } else if first { Vec3::X } else { self.rel_h };
                    if first { self.rel_h = h; self.rel_side = if h.cross(Vec3::Y).dot(vec3(0.90, 0.0, 0.43)) < 0.0 { -1.0 } else { 1.0 }; } else { self.rel_h = self.rel_h.lerp(h, damp(1.1, dt)).normalize_or(h); }
                    dv = (self.rel_h.cross(Vec3::Y) * self.rel_side.signum() + self.rel_h * (0.30 + 0.25 * (self.orbit * 2.0).sin())).normalize_or(Vec3::X) - Vec3::Y * 0.18; }
                let mut p = t + dv * if ft { (len * 1.45).max(0.48) } else { (len * 2.3).max(0.6) };
                p.y = p.y.min(-0.12).max(terrain::height(p.x, p.z) + 0.12); if ft { p = terrain::clear(p, 0.15); }
                c = Camera { aperture: 0.002, ..Camera::at(p, t, 46.0) };
            }
            View::Jump => {
                let b = &self.w.fish[self.w.hooked.or(self.last).unwrap_or(0)].b; let t = b.p[6];
                if first { self.jump_pos = terrain::vista(t, 1.5, toward, 0.18); }
                // 魚往鏡頭跳過來時往後退，保持一個人蹲在旁邊拍的距離
                let away = vec3(self.jump_pos.x - t.x, 0.0, self.jump_pos.z - t.z); let near = 1.45 - away.length(); if near > 0.0 { self.jump_pos += away.normalize_or(Vec3::X) * near * damp(7.0, dt); }
                let p = self.jump_pos; let tt = vec3(t.x, t.y.clamp(-0.1, 0.9) * 0.75 + 0.12, t.z);
                // 像用變焦鏡頭：畫面高度不到兩個魚身
                let z = (2.0 * (b.len * 0.82 / p.distance(tt)).atan()).to_degrees().clamp(20.0, 38.0); self.rel_side = if first { z } else { lerp(self.rel_side, z, damp(3.0, dt)) };
                c = Camera { aperture: 0.006, ..Camera::at(p, tt, self.rel_side) };
            }
            View::Scoop => {
                // 蹲低、低頭看魚，再抱著魚站起來；整段一鏡到底，最後正好停在捧魚的鏡位
                if self.sc.cam0.pos == Vec3::ZERO { self.sc.cam0 = c; } let c0 = self.sc.cam0; let back = self.phase == Phase::Release; let kn = if back { 1.0 } else { smooth(0.0, self.kneel_secs(), self.t) }; let r = if self.phase == Phase::Release && self.sc.t1 >= 0.0 { 0.0 } else { self.w.hold.map_or(0.0, |h| h.rise) }; let rd = if self.phase == Phase::Release { smooth(0.66, 1.0, r) } else { r }; let b = self.w.fish[self.last.unwrap_or(0)].b.p[5]; if first { self.jump_pos = b; } else { self.jump_pos = self.jump_pos.lerp(b, damp(if back { 14.0 } else { 6.0 }, dt)); }
                let hc = self.hold_cam(first, dt); let kp = self.kneel() + bob; let pos = c0.pos.lerp(kp, kn).lerp(hc.pos, r); let look = (self.jump_pos + Vec3::Y * 0.05 - pos).normalize_or(c0.dir);
                let up = !back && self.sc.t1 >= 0.0; if !up { self.sc.look = look; } let look = if up { let l = self.sc.look; let h = vec2(l.x, l.z).normalize_or(vec2(0.0, -1.0)) * vec2(look.x, look.z).length(); vec3(h.x, look.y, h.y).normalize_or(l) } else { look }; // 站起來轉身時，視線左右跟著身體轉、上下跟著魚
                c = Camera { pos, dir: aim(aim(c0.dir, look, if back { 1.0 } else { smooth(0.0, 0.9 * self.kneel_secs() / 1.25, self.t) }, 0.0), hc.dir, rd, if up { self.sc.turn } else { 0.0 }), up: Vec3::Y, fov: lerp(lerp(c0.fov, 50.0, kn), hc.fov, r), focus: lerp((self.jump_pos - pos).length(), hc.focus, r), aperture: lerp(lerp(c0.aperture, 0.0030, kn), hc.aperture, r) };
            }
            View::Hold => c = self.hold_cam(false, dt),
            View::Release => {
                let b = &self.w.fish[self.last.unwrap_or(0)].b; let t = b.p[5];
                if first { self.jump_pos = vec3(-0.35, -0.42, -2.35); }
                // 在魚的側面並行，略微超前，看得到頭；一開始在哪一側就維持那一側
                let h = b.p[1] - b.p[8]; let h = vec3(h.x, 0.0, h.z).normalize_or(Vec3::NEG_Z);
                // 鏡頭只慢慢跟上魚的方向，看得到魚自己轉彎、尾巴甩向哪邊
                if first { self.rel_h = h; } else { self.rel_h = self.rel_h.lerp(h, damp(0.7, dt)).normalize_or(h); } let h = self.rel_h;
                let sd = h.cross(Vec3::Y); let sd = if first { let at = |k: f32| t + sd * k * (0.15 + 0.66 * b.len) + h * (0.42 * b.len) - Vec3::Y * 0.03; let k = if terrain::blocked(t, at(-1.0)) && !terrain::blocked(t, at(1.0)) { 1.0 } else { -1.0 }; self.rel_side = k; // 魚頭朝畫面左邊，那一側被擋住才換邊
                    sd * k } else { sd * self.rel_side };
                let goal = t + sd * (0.15 + 0.66 * b.len) + h * (0.42 * b.len) - Vec3::Y * 0.03; let mut want = if first { goal } else { self.jump_pos }; want += (goal - want) * damp(2.6, dt);
                let d = t - want; let near = 0.55 * b.len + 0.12; if d.length() < near { want = t - d.normalize_or(Vec3::X) * near; }
                want.y = want.y.min(-0.2).max(terrain::height(want.x, want.z) + 0.15); self.jump_pos = want;
                c = Camera { aperture: 0.003, ..Camera::at(want, t, 42.0) };
            }
        }
        // 同一視角內平滑，換視角直接剪接
        if self.view_t > 0.0 && matches!(self.view, View::Lure | View::Under | View::Jump) { let k = damp(9.0, dt); c.pos = self.cam.pos.lerp(c.pos, k); c.dir = self.cam.dir.lerp(c.dir, k).normalize(); c.focus = lerp(self.cam.focus, c.focus, k); }
        // 放流時鏡頭跟著魚潛下水、看完再浮上來退回原位：下潛先往外再往下，上浮先出水再後退，中途一直看著魚
        if self.glide.1 >= 0.0 { let (g, t0, down) = self.glide; let t = t0 + dt; let k = t / if down { 1.9 } else { 2.5 };
            if k >= 1.0 { self.glide.1 = -1.0; } else { self.glide.1 = t; let end = c.pos; let at = |k: f32| { let (kh, kv) = if down { (smooth(0.0, 0.90, k), smooth(0.22, 1.0, k)) } else { (smooth(0.15, 1.0, k), smooth(0.0, 0.75, k)) }; let p = g.pos.lerp(end, kh); vec3(p.x, lerp(g.pos.y, end.y, kv), p.z) }; c.pos = at(k);
                if t0 == 0.0 { self.dodge = Vec3::ZERO; } let side = vec3(end.x - g.pos.x, 0.0, end.z - g.pos.z).normalize_or(c.dir).cross(Vec3::Y); let had = self.dodge.dot(side); // 往路線的側邊讓，選了哪一側就不換；照石面方向推的話，越過石頭中線時會被推回來
                let push = |p: Vec3| terrain::solid(p, 0.45).map_or(Vec3::ZERO, |(d, n)| side * if had.abs() > 0.01 { had.signum() } else { n.dot(side).signum() } * (0.45 - d).max(0.0)); let (p0, p1) = (push(c.pos), push(at((k + 0.14).min(1.0)))); let away = if p1.length() > p0.length() { p1 } else { p0 }; // 也看前面一小段路，才來得及提早讓開
                self.dodge = self.dodge.lerp(away, damp(8.0, dt)); c.pos += self.dodge * smooth(0.0, 0.25, 1.0 - k); // 繞開大石，推開的量慢慢跟上
                let to = if down { (self.w.fish[self.last.unwrap_or(0)].b.p[5] - c.pos).normalize_or(c.dir) } else { c.dir };
                c.dir = aim(g.dir, to, if down { smooth(0.0, 0.6, k) } else { smooth(0.0, 1.0, k) }, 0.0); let an = self.cam.dir.angle_between(c.dir); if an > 3.4 * dt { c.dir = aim(self.cam.dir, c.dir, 3.4 * dt / an, 0.0); } let e = smooth(0.0, 1.0, k); c.fov = lerp(g.fov, c.fov, e); c.focus = lerp(g.focus, c.focus, e); c.aperture = lerp(g.aperture, c.aperture, e); } }
        if let Some(f) = self.fixed { c = f; }
        self.cam = c;
    }
    pub fn released(&self) -> Option<usize> { self.last }
    /// 蓄力對應想拋的距離（公尺）
    pub fn reach(power: f32) -> f32 { lerp(5.0, 27.0, power) }
    pub fn casts(&self) -> u32 { self.ncast }
    /// 握竿的右側方向：跟著身體與手腕轉，竿舉過頭時不會左右翻面
    pub fn rod_side(&self) -> Vec3 { Quat::from_rotation_y(-self.yaw - self.rod_yaw) * Vec3::X }
    pub fn handle_angle(&self) -> f32 { self.handle / 0.72 * std::f32::consts::TAU }
}
pub const HOLD_YAW: f32 = 0.42;
/// 撈魚的地方離人多遠
pub const SPOT: f32 = 1.15;
const RODDING: f32 = 0.45;
/// 撈魚時身體朝哪邊：朝著魚；魚就在腳邊時改成面向湖，人退後一步
fn facing(p: Vec3) -> Vec3 { let d = vec3(p.x, 0.0, p.z); let l = d.length(); Vec3::NEG_Z.lerp(d / l.max(1e-3), smooth(0.45, 1.0, l)).normalize_or(Vec3::NEG_Z) }
/// 視線從 a 轉到 b：方位與仰角分開轉，轉大角度時也是等速、不會翻過頭頂；turn 是大約要轉多少，差近半圈時才知道往哪邊轉
fn aim(a: Vec3, b: Vec3, k: f32, turn: f32) -> Vec3 { use std::f32::consts::{PI, TAU}; let (ya, yb) = (a.x.atan2(-a.z), b.x.atan2(-b.z)); let d = turn + (yb - ya - turn + PI).rem_euclid(TAU) - PI; let y = ya + d * k; let p = lerp(a.y.clamp(-1.0, 1.0).asin(), b.y.clamp(-1.0, 1.0).asin(), k); vec3(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos()) }

/// 自動遊玩：依遊戲狀態產生輸入，用來測試與錄影
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style { Good, Tight, Loose, Lazy, /// 新手：反應慢、只會一直收，魚跳也不放低竿子
    Novice, /// 正常打法，但用米諾
    Minnow, /// 第一次玩：只照新手導覽的提示做，不會瞄準
    Student, /// 手忙腳亂的新手：反應要 1.3 秒，每三個提示漏掉一個，而且一直按著收線
    Clumsy }
#[derive(Clone)]
pub struct Auto { pub style: Style, t: f32, next: f32, rng: Rng, pub casts: u32, react: f32, pub hold_secs: f32, pub yaw_goal: f32, pub power: f32 }
impl Auto {
    pub fn new(seed: u64, style: Style) -> Self { Auto { style, t: 0.0, next: 1.2, rng: Rng::new(seed ^ 5), casts: 0, react: 0.0, hold_secs: 5.0, yaw_goal: -0.45, power: 0.62 } }
    pub fn drive(&mut self, g: &Game, dt: f32) -> Input {
        let mut i = Input::default(); self.t += dt;
        let tk = &g.w.tk; if matches!(self.style, Style::Student | Style::Clumsy) { return self.obey(g, dt); }
        match g.phase {
            Phase::Ready => {
                if self.style == Style::Minnow && g.kind == LureKind::Popper { i.lure = true; }
                if self.style == Style::Loose { i.drag = 8.5 - tk.drag_set; }
                let c = terrain::COVERS[(self.casts as usize * 1) % 4]; self.yaw_goal = c.0.atan2(-c.1) ; let d = vec2(c.0, c.1).length(); self.power = ((d - 5.0) / 22.0).clamp(0.05, 1.0);
                i.look.x = (self.yaw_goal - g.yaw).clamp(-0.8 * dt, 0.8 * dt);
                if self.style == Style::Tight { i.drag = 1.0; } 
                if g.t > 1.0 && (self.yaw_goal - g.yaw).abs() < 0.02 { i.main = true; }
            }
            Phase::Charge => { i.main = g.power < self.power; if !i.main { self.casts += 1; self.t = 0.0; self.next = 1.6; } }
            Phase::Fishing => {
                let b = g.hooked_fish().is_some_and(|f| f.mind.mood == Mood::Bitten);
                if b { self.react += dt; if self.react > if self.style == Style::Novice { 0.75 } else { 0.18 } && self.style != Style::Lazy { i.twitch = true; i.main = true; } }
                else {
                    self.react = 0.0;
                    let slack = tk.out - tk.tip().distance(tk.nose);
                    if g.kind == LureKind::Popper { if self.t > self.next && g.t > 2.2 { self.t = 0.0; self.next = self.rng.r(1.2, 2.6); i.twitch = true; } i.main = slack > 0.07 && self.t > 0.45; }
                    else { i.main = self.t < self.next * 0.55; if self.t > self.next { self.t = 0.0; self.next = self.rng.r(1.6, 2.8); i.twitch = true; } } // 抽一下、收一段、停一下
                }
            }
            Phase::Fight => {
                let t = tk.tension;
                match self.style { Style::Tight => { i.main = true; i.rod.y = 1.0; i.drag = 0.5; } Style::Loose => { i.main = false; i.rod.y = -1.0; i.drag = -0.5; } Style::Novice => { i.main = (g.time * 0.37).fract() < 0.72; i.rod.y = 0.5; }
                    _ => { let air = g.hooked_fish().is_some_and(|f| f.mind.mood == Mood::Air); i.main = !air && t < 0.72 * tk.drag_set.min(24.0); i.rod.y = if air { -1.0 } else { 0.2 }; // 魚跳起來就放低竿子、停手
                        if let Some(f) = g.hooked_fish() { let d = f.b.com() - g.w.angler; let a = d.x.atan2(-d.z) - g.yaw; i.look.x = a.clamp(-0.6 * dt, 0.6 * dt); i.rod.x = -a.signum() * 0.25; } } }
            }
            Phase::Hold => { if g.t > self.hold_secs { i.main = !g.held_main; } }
            _ => {}
        }
        i
    }
    /// 看到提示後約 0.4 秒才反應，提示說什麼就做什麼
    fn obey(&mut self, g: &Game, dt: f32) -> Input {
        use crate::coach::Act; let mut i = Input::default(); let bad = self.style == Style::Clumsy; if bad && self.casts == 0 { self.casts = 1; self.yaw_goal = self.rng.r(-1.0, 1.0); self.power = self.rng.r(0.05, 1.0); }
        if bad && g.phase == Phase::Ready { i.look.x = (self.yaw_goal - g.yaw).clamp(-1.2 * dt, 1.2 * dt); } if bad && g.phase == Phase::Charge { i.main = g.power < self.power; if !i.main { self.casts = 0; } return i; } // 亂瞄、力道亂抓
        let Some(c) = g.coach.cue.filter(|_| g.coach.cue_t > if bad { 1.3 } else { 0.4 }) else { i.main = bad && g.phase == Phase::Fight; return i }; self.next -= dt; if bad && g.phase == Phase::Fight && (g.time * 0.21).fract() < 0.33 { i.main = true; return i; }
        match c.act { Act::Hold if g.phase == Phase::Hold => i.main = !g.held_main, Act::Hold => i.main = true, Act::Tug => { if self.next < 0.0 { self.next = 0.7; } i.twitch = self.next > 0.55; } Act::Down => i.rod.y = -1.0, Act::Loosen => i.drag = -0.5, Act::Free | Act::Wait | Act::Keys => {} }
        i
    }
}
