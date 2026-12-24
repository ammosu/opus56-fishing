//! 固定鏡位：用同一個種子自動玩到指定時刻，再把鏡頭放到固定位置。
use bass::{game::*, math::*, sim::{brain::Mood, *}};

pub const NAMES: [&str; 26] = ["grip", "scoop", "left", "right", "down", "exit", "bite", "pop", "land", "bed", "weeds", "mirror", "eye", "eye2", "lake", "lake2", "reel", "popper", "minnow", "snell", "strike", "fight", "jump", "hold", "head", "release"];
const DT: f32 = 1.0 / 60.0;


type Snap = (Game, Auto);
fn cam(g: &mut Game, pos: Vec3, target: Vec3, fov: f32, ap: f32) { g.fixed = Some(Camera { aperture: ap, ..Camera::at(pos, target, fov) }); g.cam = g.fixed.unwrap(); }

/// 只跑一次模擬，沿途在每個鏡位的時刻拍快照；拿到快照立刻回呼
pub fn capture(want: &[String], seed: u64, mut got: impl FnMut(&str, Snap)) {
    let e = eye(); let mut left: Vec<String> = want.to_vec();
    let side = |g: &Game| { let d = g.w.tk.lure_mid() - e; vec3(d.x, 0.0, d.z).normalize().cross(Vec3::Y) };
    let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); a.hold_secs = 3.0;
    let mut late: Vec<(String, f32, Vec3)> = vec![]; let mut hi = 0.0f32;
    for k in 0..(150.0 / DT) as usize {
        if left.is_empty() && late.is_empty() { return; }
        let i = a.drive(&g, DT); g.update(DT, &i); let mut fire: Vec<(&str, Game)> = vec![];
        let now: Vec<String> = left.clone(); let has = |n: &str| now.iter().any(|w| w == n);
        if k == 40 && has("eye") { fire.push(("eye", g.clone())); }
        if has("eye2") && g.phase == Phase::Fishing && g.view == View::Eye && g.t > 2.0 { fire.push(("eye2", g.clone())); }
        // 玩家轉頭看得到的岸邊：最左、最右、腳邊
        for (n, y, p) in [("left", -1.3f32, -0.10f32), ("right", 1.3, -0.10), ("down", 0.35, -0.75)] { if k == 24 && has(n) { let mut s = g.clone(); let q = Quat::from_rotation_y(-y) * Quat::from_rotation_x(p); cam(&mut s, e, e + q * Vec3::NEG_Z * 6.0, 58.0, 0.0); fire.push((n, s)); } }
        if k == 24 && has("lake") { let mut s = g.clone(); cam(&mut s, e + vec3(-0.35, -0.55, 0.0), e + vec3(0.28, -0.86, -6.0), 52.0, 0.0); s.view = View::Hold; fire.push(("lake", s)); }
        // 湖底與水草：淺坡往外看、遮蔽物旁平視
        if k == 24 && has("bed") { let mut s = g.clone(); let p = vec3(-3.4, terrain::height(-3.4, -5.2) + 0.55, -5.2); cam(&mut s, p, p + vec3(-0.7, -0.42, -1.0), 58.0, 0.0); fire.push(("bed", s)); }
        if k == 24 && has("weeds") { let mut s = g.clone(); let p = vec3(4.2, terrain::height(4.2, -10.6) + 0.75, -10.6); cam(&mut s, p, p + vec3(0.12, 0.05, -1.0), 58.0, 0.0); fire.push(("weeds", s)); }
        if k == 24 && has("lake2") { let mut s = g.clone(); cam(&mut s, e + vec3(-0.2, 0.3, -1.2), e + vec3(0.25, -1.6, -7.0), 52.0, 0.0); s.view = View::Hold; fire.push(("lake2", s)); }
        if has("reel") && g.phase == Phase::Fishing && g.t > 1.2 && g.w.tk.reel_rate > 0.4 { let mut s = g.clone(); let tk = &g.w.tk; let d = (tk.rod[1] - tk.rod[0]).normalize(); let sd = d.cross(Vec3::Y).normalize(); let c = tk.rod[0] - Vec3::Y * 0.045 + d * 0.015; let _ = sd; let b = bass::gfx::arms::rod_frame(&g); let l = b.x_axis.truncate(); cam(&mut s, c + l * 0.27 + Vec3::Y * 0.02 - d * 0.03, c + l * 0.02, 34.0, 0.004); fire.push(("reel", s)); }
        if has("grip") && g.phase == Phase::Fishing && g.t > 2.0 && g.view == View::Eye && g.w.tk.reel_rate > 0.4 { let mut s = g.clone(); let b = bass::gfx::arms::rod_frame(&g); let c = b.transform_point3(vec3(0.030, -0.030, -0.030)); let p = g.cam.pos; cam(&mut s, p, c, 27.0, 0.0); fire.push(("grip", s)); }
        let lure = g.w.tk.lure_mid();
        if has("popper") && g.ev.iter().any(|e| matches!(e, Event::Pop { .. })) && lure.distance(e) > 4.0 && lure.y > -0.04 { late.push(("popper".into(), g.time + 0.80, lure)); left.retain(|w| w != "popper"); }
        if has("minnow") && g.ev.iter().any(|e| matches!(e, Event::Pop { .. })) && lure.distance(e) > 4.0 && lure.y > -0.04 { late.push(("minnow".into(), g.time + 0.80, lure)); left.retain(|w| w != "minnow"); }
        // 「啵」的瞬間與餌落水的瞬間
        if has("pop") && lure.distance(e) > 4.0 && g.ev.iter().any(|e| matches!(e, Event::Pop { k, .. } if *k > 0.6)) { let mut s = g.clone(); let t = vec3(lure.x, 0.0, lure.z); cam(&mut s, t + side(&g) * 0.46 + Vec3::Y * 0.11, t + Vec3::Y * 0.02, 34.0, 0.003); fire.push(("pop", s)); }
        if has("land") && g.t > 0.0 && g.ev.iter().any(|e| matches!(e, Event::Land { v, .. } if *v > 6.0)) { let mut s = g.clone(); let t = vec3(lure.x, 0.0, lure.z); cam(&mut s, t + side(&g) * 0.80 + Vec3::Y * 0.16, t + Vec3::Y * 0.10, 40.0, 0.003); fire.push(("land", s)); }
        if has("snell") { if let Some(i) = g.subject() { let f = &g.w.fish[i]; if matches!(f.mind.mood, Mood::Follow | Mood::Hesitate | Mood::Strike) && f.b.p[0].y > -1.1 { let t = f.b.p[5]; let mut s = g.clone(); cam(&mut s, t + vec3(0.5, -0.9, 0.9), t + vec3(0.0, 0.25, 0.0), 62.0, 0.0); fire.push(("snell", s)); } } }
        if has("bite") { if let Some(i) = g.subject() { let f = &g.w.fish[i]; if f.mind.mood == Mood::Strike && f.b.p[0].distance(lure) < 0.42 { let mut c = lure + side(&g) * 1.15; c.y = 0.24; let mut s = g.clone(); cam(&mut s, c, vec3(lure.x, 0.05, lure.z), 40.0, 0.004); fire.push(("bite", s)); } } }
        if has("strike") && g.ev.iter().any(|e| matches!(e, Event::Strike { .. })) { late.push(("strike".into(), g.time + 0.18, lure)); left.retain(|w| w != "strike"); }
        if let Some(f) = g.hooked_fish() { let m = f.mind.mood; let b = &f.b;
            if has("fight") && matches!(m, Mood::Run | Mood::Dive | Mood::Shake) && b.p[4].y < -0.25 { let t = b.p[5]; let mut p = t + side(&g) * (b.len * 1.9) - Vec3::Y * 0.06; p.y = p.y.min(-0.15); let mut s = g.clone(); cam(&mut s, p, t, 44.0, 0.002); fire.push(("fight", s)); }
            if has("mirror") && m != Mood::Air && b.p[1].y < -0.08 && b.p[7].y < -0.10 && b.p[1].y > -0.24 && b.p[7].y > -0.30 { let t = b.p[6]; let mut p = t + side(&g) * (b.len * 1.75); p.y = t.y - 0.10; let mut s = g.clone(); cam(&mut s, p, t + Vec3::Y * 0.05, 44.0, 0.002); fire.push(("mirror", s)); }
            // 破水的那一刻：給連續格用，從頭露出水面拍到落水
            if has("exit") && m == Mood::Jump && b.p[0].y > -0.10 && b.v[1].y > 1.0 { let t = b.p[4]; let to = Vec3::Y.cross(side(&g)); let p = terrain::vista(t, 1.4, to, 0.18); let mut s = g.clone(); cam(&mut s, p, vec3(t.x, 0.24, t.z), (2.0 * (b.len * 0.85 / 1.4).atan()).to_degrees().clamp(20.0, 38.0), 0.005); fire.push(("exit", s)); }
            if m == Mood::Air { let y = b.com().y; if has("jump") && y > 0.10 && y <= hi { let t = b.p[7]; let p = terrain::vista(t, 1.35, Vec3::Y.cross(side(&g)), 0.20); let mut s = g.clone(); cam(&mut s, p, vec3(t.x, t.y * 0.8 + 0.05, t.z), 38.0, 0.005); fire.push(("jump", s)); } hi = y; } else { hi = 0.0; } }
        if g.phase == Phase::Hold && g.t > std::env::var("HOLD_T").ok().and_then(|s| s.parse().ok()).unwrap_or(2.2) { if has("hold") { fire.push(("hold", g.clone())); }
            if has("head") { let b = &g.w.fish[g.w.hold.map_or(0, |h| h.fish)].b; let t = b.p[2]; let v = (g.cam.pos - g.hold_pose().0).normalize(); let q = t + (b.p[4] - b.p[2]) * 0.4; let mut s = g.clone(); cam(&mut s, t + v * 0.42, q, 30.0, 0.0028); fire.push(("head", s)); } }
        if has("scoop") && g.phase == Phase::Scoop && g.t > std::env::var("SCOOP_T").ok().and_then(|s| s.parse().ok()).unwrap_or(2.2) { fire.push(("scoop", g.clone())); }
        if has("release") && g.phase == Phase::Release && g.t > std::env::var("REL_T").ok().and_then(|s| s.parse().ok()).unwrap_or(5.2) { fire.push(("release", g.clone())); }
        let mut l2 = vec![]; for (n, t, p) in late.drain(..) { if g.time >= t { let mut s = g.clone(); let sd = { let l = g.w.tk.lure_mid(); let sd = side(&g); lure_side(sd, Vec3::Y.cross(sd), vec2(l.x - eye().x, l.z - eye().z).length()) }; if n == "popper" || n == "minnow" { if n == "minnow" { s.w.tk.spec.kind = tackle::LureKind::Minnow; } let t = g.w.tk.lure_mid(); let h = g.w.water.height(t.x, t.z); let t = vec3(t.x, h, t.z); cam(&mut s, t + sd * 0.27 + Vec3::Y * 0.075, t + Vec3::Y * 0.004, 30.0, 0.0011); } else { let t = g.w.fish[g.w.hooked.unwrap_or(0)].b.p[5]; let mut c = t + sd * 1.15; c.y = 0.24; let up = t.y.clamp(0.0, 0.5); cam(&mut s, c, vec3(t.x, 0.045 + up * 0.75, t.z), 25.0 + 26.0 * up, 0.004); } got(&n, (s, a.clone())); } else { l2.push((n, t, p)); } } late = l2;
        for (n, s) in fire { left.retain(|w| w != n); got(n, (s, a.clone())); }
    }
    for n in left { eprintln!("注意：種子 {seed} 沒等到 {n}"); }
}
pub fn setup(name: &str, seed: u64) -> Snap { let mut o = None; capture(&[name.to_string()], seed, |_, s| o = Some(s)); o.unwrap_or_else(|| (Game::new(seed), Auto::new(seed, Style::Good))) }
/// 連續格的跟拍：搏魚與咬餌的鏡頭跟著魚身走（只平移，帶一點落後），其他鏡位不動
pub struct Follow { off: Vec3, at: Vec3, on: bool }
impl Follow {
    pub fn new(name: &str, g: &Game) -> Self { let on = name == "fight" && g.hooked_fish().is_some(); let t = g.hooked_fish().map_or(Vec3::ZERO, |f| f.b.p[5]); Follow { off: g.cam.pos - t, at: t, on } }
    pub fn apply(&mut self, g: &mut Game) { if !self.on { return; } let Some(f) = g.hooked_fish() else { return }; let t = f.b.p[5]; self.at += (t - self.at) * 0.22; let mut p = self.at + self.off; p.y = p.y.min(-0.12); let at = self.at; cam(g, p, at, 44.0, 0.002); }
}
