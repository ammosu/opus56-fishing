//! 魚的動作量測：沿體長的側擺振幅、游速、背腹彎曲、C 形起步、甩頭。
use bass::{math::*, sim::{*, fish::*, water::*}};

struct Tank { w: Water, b: Body, nodes: Vec<chain::Node>, links: Vec<chain::Link>, f: [f32; 96] }
const DT: f32 = TICK / SUBS as f32;
impl Tank {
    fn new(len: f32) -> Self { let mut w = Water::new(1); for x in w.waves.iter_mut() { x.amp = 0.0; } let b = Body::new(len, vec3(6.0, -1.5, -40.0), Vec3::NEG_Z); Tank { w, b, nodes: vec![], links: vec![], f: [0.0; 96] } }
    fn step(&mut self, d: Drive) {
        let b = &mut self.b; b.drive = d; b.sample_env(&self.w); b.predict(DT); self.nodes.clear(); self.links.clear();
        for k in 0..N { self.nodes.push(chain::Node::new(b.p[k], b.compliance(k, DT * DT))); if k > 0 { self.links.push(chain::Link { rest: b.ds, soft: 0.0, pull_only: false }); } }
        chain::solve(&mut self.nodes, &self.links, &mut self.f, 1);
        for k in 0..N { b.moved(k, &self.nodes[k]); } b.finish(DT); assert!(b.finite());
    }
}
/// 每節在背腹向與側向的彎角（弧度）總和的最大值
fn curl(b: &Body) -> (f32, f32) { let mut v = 0.0; let mut l = 0.0; for i in 2..N - 1 { let d = (b.p[i - 1] - b.p[i]).normalize() - (b.p[i] - b.p[i + 1]).normalize(); v += d.dot(b.up[i]); l += d.dot(b.side[i]); } (v.abs(), l.abs()) }
#[test]
fn steady() { // 由行為控制的游速：從靜止或從兩倍速開始，都要收斂到想要的速度
    let mut ok = true;
    use bass::sim::brain::*;
    for sp in [0.5, 1.0, 2.0] { let u: Vec<f32> = [0.0, 1.0, 2.0].iter().map(|k0| { let mut t = Tank::new(0.45); for v in t.b.v.iter_mut() { *v = Vec3::NEG_Z * 0.45 * sp * *k0; } let mut br = Brain::new(&mut Rng::new(3), Vec3::ZERO); let mut d = Drive::default(); let (mut s, mut n) = (0.0, 0.0f32);
        for i in 0..(15.0 / DT) as usize { if i % SUBS == 0 { br.t += TICK; d = br.swim(&t.b, Vec3::NEG_Z, sp, TICK); } t.step(d); if i as f32 * DT > 11.0 { s += t.b.speed_bl(); n += 1.0; } } s / n }).collect();
        println!("收斂 目標 {sp}：從靜止／同速／兩倍速 → {:.2} {:.2} {:.2} BL/s", u[0], u[1], u[2]); ok &= u.iter().all(|x| (x - sp).abs() < 0.15 * sp + 0.05); }
    assert!(ok, "控制不到想要的速度");
}
struct Gait { u: f32, amp: [f32; N], vert: f32 }
fn gait(len: f32, f: f32, a: f32, secs: f32, pitch: f32) -> Gait { gait0(len, f, a, secs, pitch, 0.4, 0.0) }
fn gait0(len: f32, f: f32, a: f32, secs: f32, pitch: f32, k0: f32, burst: f32) -> Gait {
    let mut t = Tank::new(len); for v in t.b.v.iter_mut() { *v = Vec3::NEG_Z * len * f * k0; } let n = (secs / DT) as usize; let n0 = n * 3 / 5; let mut rec: Vec<[Vec3; N]> = vec![]; let mut c0 = Vec3::ZERO; let mut vert = 0.0f32;
    for i in 0..n { let e = Vec3::NEG_Z.cross(t.b.forward()).y; t.step(Drive { freq: f, amp: a, burst, pitch, turn: (-e * 0.33).clamp(-0.4, 0.4), ..Default::default() }); if i == n0 { c0 = t.b.com(); } if i >= n0 && i % 8 == 0 { rec.push(t.b.p); } vert = vert.max(curl(&t.b).0); }
    let d = t.b.com() - c0; let u = d.length() / ((n - n0) as f32 * DT) / len; let s = d.normalize().cross(Vec3::Y).normalize(); let mut amp = [0.0; N];
    for k in 0..N { let y: Vec<f32> = rec.iter().map(|p| (p[k] - c0).dot(s)).collect(); let m = y.len() as f32; let mx = (m - 1.0) / 2.0; let my = y.iter().sum::<f32>() / m; let mut sxy = 0.0; let mut sxx = 0.0; for (i, v) in y.iter().enumerate() { let x = i as f32 - mx; sxy += x * (v - my); sxx += x * x; } let g = sxy / sxx; let (mut lo, mut hi) = (1e9f32, -1e9f32); for (i, v) in y.iter().enumerate() { let e = v - my - g * (i as f32 - mx); lo = lo.min(e); hi = hi.max(e); } amp[k] = (hi - lo) / len; }
    Gait { u, amp, vert }
}
#[test]
fn gaits() {
    let mut bad = vec![];
    for (f, a) in [(1.2, 0.10), (2.0, 0.15), (3.0, 0.3), (4.0, 0.4), (6.0, 0.7), (10.5, 1.0)] {
        let g = gait(0.45, f, a, 5.0, 0.0); let s: Vec<String> = [0, 3, 6, 9, 12, 13, 14, 15].iter().map(|&k| format!("{:.3}", g.amp[k])).collect();
        println!("{f:4.1} Hz 出力 {a:.2} → {:.2} BL/s 步長 {:.2} St {:.2} 背腹彎 {:.3} 振幅(頭→尾) {}", g.u, g.u / f, f * g.amp[15] / g.u.max(0.01), g.vert, s.join(" "));
let k = f * g.amp[15] / g.u; if !(g.amp[15] > 0.03 && g.amp[15] < 0.32 && g.amp[3] < 0.6 * g.amp[15] + 0.02 && k > 0.12 && k < 0.8 && g.vert < 0.05 && g.u / f > 0.25 && g.u / f < 0.95) { bad.push(f); }
    }
    assert!(bad.is_empty(), "這些頻率的包絡、步長或 St 不像真魚：{bad:?}");
}
#[test]
fn pitching() { // 俯仰 45°：身體該整條轉，不該折彎
    let mut t = Tank::new(0.45); let mut m = 0.0f32;
    for i in 0..(2.0 / DT) as usize { t.step(Drive { freq: 3.0, amp: 0.3, pitch: if i as f32 * DT > 1.0 { 0.7 } else { 0.0 }, ..Default::default() }); if i as f32 * DT > 0.9 { m = m.max(curl(&t.b).0); } }
    println!("抬頭後俯仰 {:.2} 背腹彎總角 {m:.3}", t.b.forward().y.asin()); assert!(m < 0.10, "俯仰時背折彎了"); assert!((t.b.forward().y.asin() - 0.7).abs() < 0.15);
}
#[test]
fn c_start() { // 靜止起步：先彎成 C 形，再甩尾衝出去
    for len in [0.36, 0.45, 0.55] {
        let mut t = Tank::new(len); for _ in 0..200 { t.step(Drive::default()); }
        let h0 = t.b.forward(); let c0 = t.b.com(); let mut s = String::new(); let mut bend = 0.0f32; let mut vmax = 0.0f32; let mut h1 = 0.0f32;
        for i in 0..(0.36 / DT) as usize { let q = i as f32 * DT; let d = if q < 0.075 { Drive { turn: 1.8, ..Default::default() } } else if q < 0.15 { Drive { turn: -1.3, freq: 5.0, ..Default::default() } } else { Drive { freq: 7.0, amp: 0.8, ..Default::default() } }; t.step(d); if (q - 0.08).abs() < DT { let f = (t.b.p[0] - t.b.p[4]).normalize(); h1 = h0.cross(f).y.atan2(h0.dot(f)).to_degrees(); }
            bend = bend.max(curl(&t.b).1); vmax = vmax.max(t.b.vel().length()); if i % 24 == 23 { let hd = { let f = (t.b.p[0] - t.b.p[4]).normalize(); h0.cross(f).y.atan2(h0.dot(f)).to_degrees() }; s += &format!(" {:.0}ms:{hd:.0}°/{:.2}m", q * 1000.0, t.b.com().distance(c0)); } }
        println!("C 起步 L={len} 最大彎 {:.0}° 最快 {vmax:.2} m/s ({:.1} BL/s){s}", bend.to_degrees(), vmax / len); assert!(h1 > 45.0 && h1 < 120.0, "80 ms 時頭轉 {h1}°"); assert!(vmax / len > 3.0 && vmax / len < 9.0);
    }
}
#[test]
fn head_shake() {
    let mut t = Tank::new(0.45); let mut hi = [0.0f32; 3]; let h = t.b.forward(); let mut mx = 0.0f32; let mut mn = 0.0f32;
    for i in 0..(1.5 / DT) as usize { t.step(Drive { freq: 1.5, amp: 0.1, shake: 1.0, ..Default::default() }); if i > 300 { let f = (t.b.p[0] - t.b.p[3]).normalize(); let a = h.cross(f).y; mx = mx.max(a); mn = mn.min(a); let c = curl(&t.b); hi[0] = hi[0].max(c.0); hi[1] = hi[1].max(c.1); } }
    println!("甩頭 {:.0}°～{:.0}° 側彎 {:.0}° 背腹彎 {:.0}°", mn.asin().to_degrees(), mx.asin().to_degrees(), hi[1].to_degrees(), hi[0].to_degrees()); assert!(mx - mn > 0.5 && mx - mn < 1.6 && hi[0] < 0.1);
}
#[test]
fn turning() { // 巡游中改變方向 90°：幾秒內轉過去，不繞圈、不來回擺盪
    use bass::sim::brain::*;
    for sp in [0.3, 0.8, 1.6, 3.0] {
        let mut t = Tank::new(0.45); let mut r = Rng::new(3); let mut br = Brain::new(&mut r, Vec3::ZERO); for v in t.b.v.iter_mut() { *v = Vec3::NEG_Z * 0.45 * sp; }
        let mut done = 0.0f32; let mut over = 0.0f32; let mut bend = 0.0f32; let mut s = String::new(); let mut d = Drive::default(); let mut us = 0.0; let mut un = 0;
        let (mut lo, mut hi) = (1e9f32, -1e9f32);
        for i in 0..(10.0 / DT) as usize { let q = i as f32 * DT - 3.0; if q > -1.0 && q < 2.0 { let f = t.b.forward(); let y = (t.b.p[N - 1] - t.b.p[3]).dot(f.cross(Vec3::Y)) / 0.45; lo = lo.min(y); hi = hi.max(y); } if i % SUBS == 0 { br.t += TICK; d = br.swim(&t.b, if q < 2.0 { Vec3::NEG_Z } else { Vec3::NEG_X }, sp, TICK); } t.step(d);
            if q > 1.0 && q < 2.0 { us += t.b.speed_bl(); un += 1; }
            if q > 2.0 { let f = t.b.forward(); let a = f.z.atan2(f.x).to_degrees(); let hd = (-f.x).atan2(-f.z).to_degrees(); let _ = a; if hd > 75.0 && done == 0.0 { done = q - 2.0; } over = over.max(hd - 90.0); bend = bend.max(curl(&t.b).1); if i % 240 == 0 && q < 5.0 { s += &format!(" {hd:.0}"); } } }
        println!("轉彎 {sp} BL/s（實際 {:.2}，尾幅 {:.2} L，{:.1} Hz）→ 75° 用 {done:.2} s，過頭 {over:.0}°，彎身 {:.0}°：{s}", us / un as f32, hi - lo, d.freq, bend.to_degrees()); assert!(done > 0.0 && done < 3.5 && over < 20.0);
    }
}
#[test]
fn stays_upright() { // 放流與游動時背要朝上：量全程最大側傾
    use bass::game::*; let hs: Vec<_> = [1u64, 2, 3, 6, 9].into_iter().map(|seed| std::thread::spawn(move || {
        let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let (mut held, mut rel, mut worst, mut wt) = (false, -1.0f32, 0.0f32, 0.0); let mut free = 0.0f32; let mut why = String::new();
        for _ in 0..(80.0 / dt) as usize { let i = a.drive(&g, dt); g.update(dt, &i); held |= g.phase == Phase::Hold; if held && g.phase == Phase::Release && rel < 0.0 { rel = 0.0; }
            for (k, f) in g.w.fish.iter().enumerate() { if g.w.hooked != Some(k) && !matches!(f.mind.mood, bass::sim::brain::Mood::Held) && f.b.com().y < -0.3 { let t = f.b.t[5]; if t.y.abs() > 0.9 { continue; } let best = (Vec3::Y - t * t.y).normalize(); let r = f.b.up[5].dot(best).clamp(-1.0, 1.0).acos().to_degrees(); if rel >= 0.0 && Some(k) == g.released() { if r > worst { worst = r; wt = rel; } } else if matches!(f.mind.mood, bass::sim::brain::Mood::Cruise | bass::sim::brain::Mood::Follow | bass::sim::brain::Mood::Hesitate) && f.mind.t > 1.0 && r > free { free = r; why = format!("{:.1}s {:?}已{:.1}s 俯仰{:.0}° 深{:.2} 速{:.2}", g.time, f.mind.mood, f.mind.t, t.y.asin().to_degrees(), -f.b.com().y, f.b.vel().length()); } } }
            if rel >= 0.0 { rel += dt; if rel > 7.0 { break; } } }
        (seed, rel, worst, wt, free, why) })).collect();
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect(); for x in &r { println!("側傾 種子{}：放流後 {:.1} 秒內最大 {:.0}°（第 {:.2} 秒），其他魚最大 {:.0}°（{}）", x.0, x.1, x.2, x.3, x.4, x.5); }
    assert!(r.iter().all(|x| x.2 < 35.0 && x.4 < 45.0), "魚翻身了");
}
#[test]
fn solids_are_solid() { // 整局裡魚身中心線不會鑽進石頭或沉木，魚也不會卡住不動
    use bass::game::*; let hs: Vec<_> = [1u64, 2, 3, 4, 5, 6].into_iter().map(|seed| std::thread::spawn(move || {
        let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let mut worst = 9.0f32; let mut lure = 9.0f32; let mut touch = 0u32;
        for _ in 0..(50.0 / dt) as usize { let i = a.drive(&g, dt); g.update(dt, &i);
            for f in &g.w.fish { if matches!(f.mind.mood, bass::sim::brain::Mood::Held) { continue; } for p in &f.b.p[..14] { if let Some((d, _)) = bass::sim::terrain::solid(*p, 0.1) { worst = worst.min(d); if d < 0.05 { touch += 1; } } } }
            if g.phase == Phase::Fishing || g.phase == Phase::Fight { if let Some((d, _)) = bass::sim::terrain::solid(g.w.tk.lure_mid(), 0.1) { lure = lure.min(d); } } }
        (seed, worst, lure, touch) })).collect();
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect(); for x in &r { println!("碰撞 種子{}：魚身中心離表面最近 {:.3} m，餌 {:.3} m，貼近次數 {}", x.0, x.1, x.2, x.3); }
    assert!(r.iter().all(|x| x.1 > -0.02 && x.2 > -0.02), "穿進石頭或沉木");
}
#[test] #[ignore]
fn scan_burst() { // 爆發游速表：尾拍頻率 × 出力，印出體長／秒（起跳用）。cargo test --test motion -- --ignored --nocapture scan_burst
    let amps = [0.4f32, 0.6, 0.8, 1.0, 1.3, 1.8];
    for burst in [0.0f32, 1.0] { println!("爆發 {burst}\n  Hz  出力 {amps:?}");
    let rows: Vec<_> = [6.0f32, 8.0, 9.0, 10.5, 12.0, 14.0, 16.0, 18.0, 20.0].into_iter().map(|f| std::thread::spawn(move || (f, amps.map(|a| gait0(0.44, f, a, 3.0, 0.0, 0.4, burst).u)))).collect();
    for r in rows { let (f, u) = r.join().unwrap(); println!("{f:5.1}  {}", u.map(|u| format!("{u:5.2}")).join(" ")); } }
}
/// 搏魚時的姿態：各情緒的時間、側傾、仰角、頭與線的夾角、離水面深度。cargo test --test motion -- --ignored --nocapture fight_pose
#[test] #[ignore]
fn fight_pose() {
    use bass::{game::*, sim::brain::Mood}; const M: [Mood; 6] = [Mood::Run, Mood::Dive, Mood::Shake, Mood::Jump, Mood::Air, Mood::Tired];
    let hs: Vec<_> = (1..=10u64).map(|seed| std::thread::spawn(move || { let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let mut s = [[0.0f64; 9]; 6];
        for _ in 0..(45.0 / dt) as usize { let i = a.drive(&g, dt); g.update(dt, &i); if g.phase != Phase::Fight { continue; } let Some(f) = g.hooked_fish() else { continue }; let Some(k) = M.iter().position(|m| *m == f.mind.mood) else { continue }; let b = &f.b;
            let t = b.t[5]; let best = (Vec3::Y - t * t.y).normalize_or(Vec3::Y); let roll = b.up[5].dot(best).clamp(-1.0, 1.0).acos().to_degrees() as f64; let fw = b.forward(); let l = (g.w.tk.rod[g.w.tk.rod.len() - 1] - b.p[0]).normalize(); let deep = b.com().y < -0.15;
            let r = &mut s[k]; r[0] += 1.0; r[1] += roll; r[2] += (roll > 60.0 && deep && t.y.abs() < 0.9) as u32 as f64; r[3] += fw.y.asin().to_degrees() as f64; r[4] += fw.dot(l).clamp(-1.0, 1.0).acos().to_degrees() as f64; r[5] += -b.com().y as f64; r[6] += (fw.y < -0.5) as u32 as f64; r[7] += b.vel().length() as f64; r[8] += g.w.tk.tension as f64; } s })).collect();
    let mut t = [[0.0f64; 9]; 6]; for h in hs { let s = h.join().unwrap(); for k in 0..6 { for j in 0..9 { t[k][j] += s[k][j]; } } }
    let all: f64 = t.iter().map(|r| r[0]).sum(); println!("情緒    時間%  側傾°  翻過60°%  仰角°  頭與線°  深度  頭朝下30°%  速度  張力");
    for k in 0..6 { let r = t[k]; let n = r[0].max(1.0); println!("{:6} {:6.1} {:6.0} {:8.1} {:6.0} {:7.0} {:6.2} {:8.1} {:6.2} {:5.1}", format!("{:?}", M[k]), 100.0 * r[0] / all, r[1] / n, 100.0 * r[2] / n, r[3] / n, r[4] / n, r[5] / n, 100.0 * r[6] / n, r[7] / n, r[8] / n); }
}
/// 拉力表：嘴上掛著固定的往後拉力（水平），魚全力往前游，印出最後的速度（體長／秒）。速度掉到 0 的那一格就是拔河的極限
#[test] #[ignore]
fn scan_pull() {
    let fs = [0.0f32, 3.0, 6.0, 9.0, 12.0, 16.0, 20.0, 26.0]; println!("  Hz 出力  拉力N {fs:?}");
    let hs: Vec<_> = [(4.0f32, 0.6f32), (6.0, 0.8), (8.0, 0.8), (9.2, 0.8), (10.5, 0.8), (10.5, 1.2)].into_iter().map(|(f, a)| std::thread::spawn(move || (f, a, fs.map(|pull| {
        let mut t = Tank::new(0.45); let mut e: f32 = 0.0; let mut u = 0.0; let mut n = 0.0; let mut ty: f32 = 0.0;
        for k in 0..(3.0 / DT) as usize { let fw = t.b.forward(); let yaw = (fw.x).atan2(-fw.z); e += (yaw - e) * 0.002; ty = (e * 1.2).clamp(-0.6, 0.6); let imp = t.b.inv_mass(0, Vec3::Z * pull) * DT; t.b.v[0] += imp;
            t.step(Drive { freq: f, amp: a, turn: ty, ..Default::default() }); if k as f32 * DT > 1.5 { u += -t.b.vel().z / 0.45; n += 1.0; } } let _ = ty; u / n })))).collect();
    for h in hs { let (f, a, u) = h.join().unwrap(); println!("{f:5.1} {a:4.1}  {}", u.map(|x| format!("{x:6.2}")).join(" ")); }
}
/// 把脊椎中線寫成文字檔給 tools/midline.py 畫圖：巡游、快游、C 形起步、甩頭、轉彎。cargo test --test motion -- --ignored midlines
#[test] #[ignore]
fn midlines() {
    use std::fmt::Write; let mut o = String::new();
    let mut rec = |name: &str, warm: f32, step: f32, n: usize, f: &mut dyn FnMut(f32, &Body, &mut bass::sim::brain::Brain) -> Drive| {
        let mut r = Rng::new(3); let mut br = bass::sim::brain::Brain::new(&mut r, Vec3::ZERO); br.tr.power = 1.0; let mut t = Tank::new(0.45); let k0 = (warm / DT) as usize; let ks = (step / DT) as usize; let mut d = Drive::default();
        for k in 0..k0 + ks * n { let s = k as f32 * DT - warm; if k % SUBS as usize == 0 { d = f(s, &t.b, &mut br); } t.step(d); if k >= k0 && (k - k0) % ks == 0 { let _ = write!(o, "{name} {s:.3}"); for p in &t.b.p { let _ = write!(o, " {:.4} {:.4}", p.x - 6.0, p.z + 40.0); } o.push('\n'); } } };
    rec("cruise", 4.0, 0.0625, 9, &mut |_, b, br| br.swim(b, Vec3::NEG_Z, 1.0, TICK));
    rec("fast", 2.5, 0.0167, 9, &mut |_, b, br| br.swim(b, Vec3::NEG_Z, 3.5, TICK));
    rec("cstart", 1.0, 0.0208, 14, &mut |s, b, br| { if s < 0.0 { br.t = 0.0; return br.swim(b, Vec3::NEG_Z, 0.0, TICK); } br.mood = bass::sim::brain::Mood::Flee; br.kick_for_test(b, vec3(1.0, 0.0, 0.4), 4.5, TICK) });
    rec("shake", 1.5, 0.0208, 14, &mut |s, b, br| { let mut d = br.swim(b, Vec3::NEG_Z, 1.0, TICK); if s > 0.0 { d.shake = 1.0; } d });
    rec("turn", 2.0, 0.125, 14, &mut |s, b, br| br.swim(b, if s < 0.0 { Vec3::NEG_Z } else { Vec3::X }, 1.0, TICK));
    std::fs::create_dir_all("out").unwrap(); std::fs::write("out/midlines.txt", o).unwrap();
}
/// 空中姿態表：每次完整離水的跳躍，印出滯空時間、最高點、頭尾夾角的左右極值（度）、甩了幾次、身體仰角從多少到多少。cargo test --test motion -- --ignored air_pose --nocapture
#[test] #[ignore]
fn air_pose() {
    use bass::{game::*, sim::brain::Mood};
    let hs: Vec<_> = (1..=12u64).map(|seed| std::thread::spawn(move || { let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 120.0; let mut out = vec![]; let mut c: Vec<[f32; 6]> = vec![]; let mut len = 0.0;
        for _ in 0..(60.0 / dt) as usize { let i = a.drive(&g, dt); g.update(dt, &i); if g.phase == Phase::Hold { break; }
            let air = g.phase == Phase::Fight && g.hooked_fish().is_some_and(|f| f.mind.mood == Mood::Air && f.b.sub[4] < 0.2);
            if air { let b = &g.hooked_fish().unwrap().b; len = b.len; let (h, t) = (b.t[1], b.t[N - 3]); let up = b.up[N / 2]; c.push([(up.dot(t.cross(h))).atan2(h.dot(t)).to_degrees(), b.com().y, b.forward().y.asin().to_degrees(), b.up[N / 2].y.asin().to_degrees(), g.w.tk.tension, b.p[0].distance(b.p[N - 1]) / b.len]); }
            else if !c.is_empty() { let v = std::mem::take(&mut c); let top = v.iter().map(|x| x[1]).fold(-9.0, f32::max); if v.len() > 30 && top > 0.12 { let (lo, hi) = v.iter().fold((0.0f32, 0.0f32), |s, x| (s.0.min(x[0]), s.1.max(x[0]))); let mut sg = 0.0f32; let mut n = 0; for x in &v { if x[0].abs() > 15.0 && x[0].signum() != sg { sg = x[0].signum(); n += 1; } }
                out.push(format!("{seed:3} {len:5.2} {:5.2} {top:6.2}  {lo:5.0} {hi:5.0}  {n:3}   {:4.0} → {:4.0}  {:5.1}  {:5.2} {:5.2}", v.len() as f32 * dt, v[0][2], v[v.len() - 1][2], v.iter().map(|x| x[4]).fold(0.0, f32::max), v.iter().map(|x| x[5]).fold(9.0, f32::min), v.iter().map(|x| x[5]).sum::<f32>() / v.len() as f32)); } } } out })).collect();
    println!("種子 體長  滯空  最高   右彎  左彎  甩動次   仰角        最大張力  頭尾距最小 平均"); for h in hs { for l in h.join().unwrap() { println!("{l}"); } }
}
/// 近岸最後一段，玩家眼睛看不看得到魚：線剩 7 公尺內時，每 0.8 秒印魚到眼睛的距離、深度、投影在畫面的位置（±1 是邊緣）。cargo test --test motion -- --ignored near_view --nocapture
#[test] #[ignore]
fn near_view() {
    use bass::game::*;
    let hs: Vec<_> = [2u64, 3, 6, 9].into_iter().map(|seed| std::thread::spawn(move || { let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let mut o = String::new(); let (mut n, mut inn) = (0, 0);
        for k in 0..(50.0 / dt) as usize { let i = a.drive(&g, dt); g.update(dt, &i); if g.phase == Phase::Hold { break; } if g.phase != Phase::Fight || g.view != View::Eye { continue; } let Some(f) = g.hooked_fish() else { continue }; let t = f.b.com(); let d = t - g.cam.pos; if d.length() > 7.0 { continue; }
            let r = g.cam.dir.cross(Vec3::Y).normalize(); let u = r.cross(g.cam.dir); let z = d.dot(g.cam.dir); let h = (g.cam.fov.to_radians() * 0.5).tan(); let (x, y) = (d.dot(r) / z / h / 1.778, d.dot(u) / z / h); n += 1; if x.abs() < 0.95 && y.abs() < 0.95 { inn += 1; }
            if k % 48 == 0 { o += &format!("{seed:3} {:5.1}s 距離{:4.1} 深{:5.2} 畫面({x:5.2},{y:5.2}) {:?} 體力{:.2} 速{:.2}\n", k as f32 * dt, d.length(), -t.y, f.mind.mood, f.mind.energy, f.b.vel().length()); } }
        (o, n, inn) })).collect();
    let (mut n, mut m) = (0, 0); for h in hs { let (o, a, b) = h.join().unwrap(); print!("{o}"); n += a; m += b; } println!("魚在畫面內的時間 {:.0}%", 100.0 * m as f32 / n as f32);
}
/// 收竿或放魚之後的拋投也要往前飛：線沒收短、餌還在晃就揮竿，餌會甩到身後
#[test]
fn every_cast_goes_forward() {
    use bass::game::*;
    let hs: Vec<_> = (1..=10u64).map(|seed| std::thread::spawn(move || { let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let mut was = Phase::Ready; let mut v = vec![];
        for _ in 0..(60.0 / dt) as usize { let i = a.drive(&g, dt); g.update(dt, &i); if was == Phase::Flight && g.phase == Phase::Fishing { v.push(g.w.tk.lure_mid() - g.w.angler); } was = g.phase; if v.len() >= 3 { break; } } (seed, v) })).collect();
    let mut n = 0; for h in hs { let (seed, v) = h.join().unwrap(); for (k, d) in v.iter().enumerate() { n += 1; assert!(d.z < -4.0, "種子 {seed} 第 {} 拋落在 {d:?}", k + 1); } } assert!(n >= 8, "只拋了 {n} 次");
}
/// 捧在手上的魚要像活的：會呼吸、會突然扭身甩尾，手被帶開後再穩住；動作不能是固定週期，魚也不能從手裡滑掉
#[test]
fn held_alive() {
    use bass::game::*; let dt = 1.0 / 60.0;
    let hs: Vec<_> = (0..8u64).map(|s| std::thread::spawn(move || {
        let mut g = Game::new(s + 1); g.lift(0); g.w.fish[0].mind.go(bass::sim::brain::Mood::Held, 1e9); g.w.fish[0].mind.energy = 0.5; g.phase = Phase::Hold; g.t = 0.0;
        let (mut mouth, mut gill) = ((9f32, 0f32), (9f32, 0f32)); let mut path = [vec![], vec![]]; let mut drift = 0f32; let (mut hand, mut calm, mut slip, mut tail, mut roll) = (0f32, 0f32, 0f32, 0f32, 0f32); let (mut starts, mut breaths) = (vec![], vec![]); let (mut last, mut pm, mut up) = (-9.0f32, 0f32, false);
        for k in 0..60 * 20 { g.update(dt, &Input::default()); let h = g.w.hold.unwrap(); let f = &g.w.fish[0]; let b = &f.b; let t = k as f32 * dt; assert!(b.finite());
            mouth = (mouth.0.min(b.mouth), mouth.1.max(b.mouth)); gill = (gill.0.min(b.gill), gill.1.max(b.gill)); roll = roll.max(b.up[6].dot(Vec3::Y).clamp(-1.0, 1.0).acos().to_degrees());
            for q in 0..2 { let x = h.s[q] * 15.0; let i = x as usize; let p = b.p[i].lerp(b.p[i + 1], x - i as f32); slip = slip.max(p.distance(h.x[q])); let w = &mut path[q]; w.push(h.x[q] - h.at[q]); if w.len() > 24 { w.remove(0); } let d = w.iter().fold(Vec3::MIN, |a, x| a.max(*x)) - w.iter().fold(Vec3::MAX, |a, x| a.min(*x)); let d = d.length(); hand = hand.max(d); drift = drift.max(h.x[q].distance(h.at[q])); if t > 1.5 && t - f.mind.act.t0 - f.mind.act.dur > 1.4 && t < f.mind.act.next { calm = calm.max(d); } }
            let ax = (b.p[4] - b.p[8]).normalize(); let r = b.p[15] - b.p[8]; tail = tail.max((r - ax * r.dot(ax)).length() / b.len);
            if f.mind.act.t0 != last { last = f.mind.act.t0; starts.push(last); } let m = b.mouth - pm; if up && m < 0.0 { breaths.push(t); } up = m > 0.0; pm = b.mouth; }
        let gap: Vec<f32> = starts.windows(2).map(|w| w[1] - w[0]).collect(); let (mn, mx) = gap.iter().fold((99f32, 0f32), |a, x| (a.0.min(*x), a.1.max(*x)));
        println!("種子{}：嘴 {:.2}–{:.2} 鰓蓋 {:.2}–{:.2}，20 秒動 {} 次、間隔 {mn:.1}–{mx:.1} 秒，吸氣 {} 口；0.4 秒內手被帶動最多 {:.1} cm、平靜時 {:.1} cm，離原位最遠 {:.1} cm，魚在手裡滑 {:.1} cm，尾巴甩 {:.2} 體長，側翻 {roll:.0}°", s + 1, mouth.0, mouth.1, gill.0, gill.1, starts.len(), breaths.len(), hand * 100.0, calm * 100.0, drift * 100.0, slip * 100.0, tail);
        assert!(mouth.1 - mouth.0 > 0.35 && gill.1 - gill.0 > 0.5, "沒在呼吸"); assert!(starts.len() >= 4 && mx > mn + 0.8, "動作太少或太規律"); assert!(hand > 0.015 && hand > 2.0 * calm && drift < 0.08, "手 {hand} 平靜 {calm}"); assert!(slip < 0.03, "魚滑掉 {slip}"); assert!(tail > 0.12 && roll < 40.0);
    })).collect();
    for h in hs { h.join().unwrap(); }
}

/// 撈魚：從搏魚到捧在手上要一鏡到底。魚與鏡頭都不能瞬移，兩手要先碰到魚才托得起來，離水時身上要帶著水
#[test]
fn scoop_continuous() {
    use bass::game::*;
    let hs: Vec<_> = [1u64, 3, 5, 9, 10, 11].map(|seed| std::thread::spawn(move || {
        let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let (mut n, mut hold, mut t_all) = (0, 0.0f32, 0.0f32); let (mut jump, mut cam, mut turn, mut fade) = (0.0f32, 0.0f32, 0.0f32, 0.0f32); let (mut lifted, mut drops) = (false, 0usize);
        for _ in 0..(60.0 / dt) as usize {
            let i = a.drive(&g, dt); let q = g.clone(); g.update(dt, &i); let on = |p: Phase| matches!(p, Phase::Scoop | Phase::Hold);
            if on(q.phase) && on(g.phase) { let k = g.w.hold.map(|h| h.fish).or(g.w.hooked).unwrap(); let (b0, b1) = (&q.w.fish[k].b, &g.w.fish[k].b); assert!(b1.finite());
                jump = jump.max(b0.com().distance(b1.com())); cam = cam.max(q.cam.pos.distance(g.cam.pos)); turn = turn.max(q.cam.dir.angle_between(g.cam.dir).to_degrees()); if g.phase == Phase::Scoop { t_all = g.t; n += 1; }
                if let Some(h) = g.w.hold { if h.rise > 0.0 { assert!(h.reach == [1.0; 2], "手還沒碰到魚就托起來了"); } if h.rise > 0.3 && !lifted { lifted = true; drops = g.w.spray.d.len(); } } fade = fade.max(g.fade); }
            if g.phase == Phase::Hold { hold += dt; if hold > 1.0 { break; } }
        }
        println!("種子{seed} 撈魚 {t_all:.1} 秒，每格最大位移 魚重心{:.1} 公分、鏡頭{:.1} 公分、轉{turn:.1}°，黑幕{fade:.1}，離水時空中水珠{drops}", jump * 100.0, cam * 100.0);
        assert!(n > 60 && hold > 0.9, "種子{seed} 沒有走完撈魚"); assert!(t_all < 9.5 && jump < 0.07 && cam < 0.05 && turn < 3.5, "不連續"); assert!(fade < 0.05 || t_all > 5.0, "撈魚不該有黑幕"); fade
    })).into_iter().collect();
    let f: Vec<f32> = hs.into_iter().map(|h| h.join().unwrap()).collect(); assert!(f.iter().filter(|x| **x > 0.05).count() <= 1, "太多次用黑幕帶過");
}

/// 沒拿來調過的種子各玩 60 秒：上岸幾場、撈魚退回黑幕幾場、在岸上撈幾場、最大位移。cargo test --test motion -- --ignored scoop_many --nocapture
#[test] #[ignore]
fn scoop_many() {
    use bass::game::*; use std::sync::{Arc, Mutex, atomic::{AtomicU64, Ordering::Relaxed}}; let next = Arc::new(AtomicU64::new(25)); let out = Arc::new(Mutex::new(vec![]));
    let hs: Vec<_> = (0..22).map(|_| { let (next, out) = (next.clone(), out.clone()); std::thread::spawn(move || loop { let seed = next.fetch_add(1, Relaxed); if seed > 72 { break; }
        let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let (mut fade, mut land, mut secs, mut done, mut cam, mut turn, mut fish) = (0.0f32, false, 0.0f32, false, 0.0f32, 0.0f32, 0.0f32);
        for _ in 0..3600 { let i = a.drive(&g, dt); let q = g.clone(); g.update(dt, &i); if q.phase == Phase::Scoop { fade = fade.max(g.fade); land = g.sc.land; secs = q.t; cam = cam.max(q.cam.pos.distance(g.cam.pos)); turn = turn.max(q.cam.dir.angle_between(g.cam.dir).to_degrees()); if let Some(h) = g.w.hold { fish = fish.max(q.w.fish[h.fish].b.com().distance(g.w.fish[h.fish].b.com())); } } if g.phase == Phase::Hold { done = true; break; } }
        out.lock().unwrap().push((seed, done, fade > 0.05, land, secs, cam, turn, fish)); }) }).collect(); for h in hs { h.join().unwrap(); }
    let mut o = out.lock().unwrap().clone(); o.sort_by_key(|x| x.0); let d: Vec<_> = o.iter().filter(|x| x.1).collect(); let bad = |f: &dyn Fn(&(u64, bool, bool, bool, f32, f32, f32, f32)) -> bool| d.iter().filter(|x| f(x)).map(|x| x.0).collect::<Vec<_>>();
    println!("上岸 {}／{}，退回黑幕 {:?}，在岸上撈 {:?}", d.len(), o.len(), bad(&|x| x.2), bad(&|x| x.3)); let s: Vec<_> = d.iter().filter(|x| !x.2).collect(); let m = |f: &dyn Fn(&(u64, bool, bool, bool, f32, f32, f32, f32)) -> f32| s.iter().map(|x| (f(x), x.0)).fold((0.0f32, 0), |a, b| if b.0 > a.0 { b } else { a });
    println!("撈魚平均 {:.1} 秒，最久 {:?}；每格最大：鏡頭 {:?} m、轉 {:?}°、魚 {:?} m", s.iter().map(|x| x.4).sum::<f32>() / s.len() as f32, m(&|x| x.4), m(&|x| x.5), m(&|x| x.6), m(&|x| x.7));
}

/// 放流：從捧著、放回水裡、跟著魚潛下去，到浮上來回到待拋，整段沒有黑幕，鏡頭與魚都不瞬移
#[test]
fn release_continuous() {
    use bass::game::*;
    let hs: Vec<_> = [1u64, 3, 9, 10, 11].map(|seed| std::thread::spawn(move || {
        let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let (mut cam, mut turn, mut fade, mut jump, mut after, mut rel) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32); let mut rock = 9.0f32;
        for _ in 0..(75.0 / dt) as usize {
            let i = a.drive(&g, dt); let q = g.clone(); g.update(dt, &i);
            if q.phase == Phase::Release { rel += dt; let k = g.released().unwrap(); jump = jump.max(q.w.fish[k].b.com().distance(g.w.fish[k].b.com())); }
            if rel > 0.0 { cam = cam.max(q.cam.pos.distance(g.cam.pos)); turn = turn.max(q.cam.dir.angle_between(g.cam.dir).to_degrees()); fade = fade.max(g.fade); if g.view == View::Release { if let Some((d, _)) = bass::sim::terrain::solid(g.cam.pos, 1.0) { rock = rock.min(d); if std::env::var("REL_DBG").is_ok() && d < 0.3 { println!("種子{seed} {rel:.2}s 石{d:.2} 每格{:.1}cm {:?}", q.cam.pos.distance(g.cam.pos) * 100.0, g.cam.pos); } } } if q.phase != Phase::Release { after += dt; if after > 2.6 { break; } } }
        }
        println!("種子{seed} 放流 {rel:.1} 秒，每格最大位移 魚{:.1} 公分、鏡頭{:.1} 公分、轉{turn:.1}°，黑幕{fade:.1}，離石頭最近 {rock:.2} 公尺", jump * 100.0, cam * 100.0);
        assert!(rock > 0.08, "種子{seed} 鏡頭穿進石頭"); assert!(rel > 5.0 && after > 2.5, "種子{seed} 沒有走完放流"); assert!(fade < 0.05 && cam < 0.10 && turn < 4.0 && jump < 0.07, "不連續");
    })).into_iter().collect(); for h in hs { h.join().unwrap(); }
}

/// 捧著的魚身上的水：往下流、流到腹底滴落、慢慢流乾，不會憑空變多
#[test]
fn water_runs_down() {
    use bass::game::*; use bass::sim::rill; let dt = 1.0 / 60.0;
    let hs: Vec<_> = (0..4u64).map(|s| std::thread::spawn(move || {
        let mut g = Game::new(s + 1); g.lift(0); g.w.fish[0].mind.go(bass::sim::brain::Mood::Held, 1e9); g.w.fish[0].mind.energy = 0.5; g.phase = Phase::Hold; g.t = 0.0;
        let mut row = String::new(); let (mut down, mut all) = (0f32, 0f32); let mut wet = vec![]; let mut img = vec![];
        for k in 0..60 * 9 { g.update(dt, &Input::default()); let len = g.w.fish[0].b.len; let Some(r) = &g.w.rill else { continue };
            assert!(r.d.iter().all(|p| p.s.is_finite() && p.q.is_finite() && p.m.is_finite() && p.m < 60.0) && r.h.iter().all(|h| (0.0..3.0).contains(h)));
            // 正常捧著時背朝上：往腹底靠近就是往下
            for p in r.d.iter().filter(|p| p.run && (p.q - 0.5).abs() > 0.10) { let v = if p.q < 0.5 { p.v.y } else { -p.v.y }; all += p.m * p.v.length(); down += p.m * v; }
            if [6, 30, 90, 180, 300, 530].contains(&k) { let cov = r.h.iter().filter(|h| **h > 0.03).count() as f32 / r.h.len() as f32; let run = r.d.iter().filter(|p| p.run).count(); let vm = r.d.iter().filter(|p| p.run).fold(0f32, |a, p| a.max(p.v.length())); wet.push(cov); row += &format!("　{:.1}s 濕 {:.0}% 珠 {} 滑 {run} 最快 {:.0} cm/s 滴 {}", k as f32 * dt, cov * 100.0, r.d.len(), vm * 100.0, r.dripped);
                if s == 0 && std::env::var("RILL").is_ok() { r.image(len, &mut img); let f = std::fs::File::create(format!("out/rill{k}.pgm")).unwrap(); use std::io::Write; let mut f = std::io::BufWriter::new(f); write!(f, "P5 {} {} 255\n", rill::W, rill::H).unwrap(); f.write_all(&img).unwrap(); } } }
        println!("種子{}：往下的比例 {:.2}{row}", s + 1, down / all.max(1e-9)); let r = g.w.rill.as_ref().unwrap();
        assert!(down / all > 0.6, "水沒往下流"); assert!(r.dripped > 15, "沒滴水"); assert!(wet[0] > 0.6 && wet[5] < 0.5 * wet[0], "沒流乾 {wet:?}");
        let b = &g.w.fish[0].b; let wt = [0.3f32; bass::sim::fish::N]; let mut r2 = r.clone(); let mut sp = g.w.spray.clone(); let t0 = std::time::Instant::now(); for _ in 0..60 { r2.step(b, &wt, -1.0, &mut sp, dt); r2.image(b.len, &mut img); } if s == 0 { println!("每格 {:.2} ms", t0.elapsed().as_secs_f32() * 1000.0 / 60.0); }
    })).collect(); for h in hs { h.join().unwrap(); }
}
/// 左手與手把：收線時握丸一直在手裡；沒握著時捲線器不轉；拋竿時手已經離開；手與前臂每格的移動連續、手腕不超過 45 度
#[test]
fn hand_on_the_handle() {
    use bass::{game::*, gfx::{arms, gear}}; let mut out = vec![]; std::thread::scope(|sc| { let h: Vec<_> = [1u64, 2, 5, 9].into_iter().map(|seed| sc.spawn(move || {
        let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let dt = 1.0 / 60.0; let (mut off, mut turned, mut free, mut bend, mut hop, mut twist, mut loose, mut swing) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 9.0f32); let mut was: Option<(Vec3, Vec3, Vec3)> = None; let mut a0 = g.handle_angle();
        for _ in 0..60 * 45 { let i = a.drive(&g, dt); g.update(dt, &i); let b = arms::rod_frame(&g); let k = arms::handle_frame(&g, b).transform_point3(gear::KNOB); let da = (g.handle_angle() - a0).abs(); a0 = g.handle_angle(); let casting = matches!(g.phase, Phase::Charge | Phase::Swing | Phase::Flight);
            if g.lh >= 1.0 { turned += da; } else if !casting && !matches!(g.phase, Phase::Ready | Phase::Scoop) && g.lh < 0.8 { free = free.max(da); }
            match arms::left_hand(&g, b) { None => was = None, Some((h, s)) => { let p = h.w_axis.truncate(); if g.lh >= 1.0 { off = off.max(p.distance(k)); } if g.phase == Phase::Swing { swing = swing.min(p.distance(k)); }
                let (w, d) = (s.w_axis.truncate(), s.z_axis.truncate()); bend = bend.max(h.transform_vector3(gear::crank_wrist().1).angle_between(d).to_degrees()); assert!(w.distance(h.transform_point3(gear::crank_wrist().0)) < 1e-4, "袖子沒接在手腕上");
                let rel = p - g.w.hand.pos; if let Some((r0, d0, _)) = was { hop = hop.max(rel.distance(r0)); let tw = d.angle_between(d0).to_degrees(); if g.lh >= 1.0 { twist = twist.max(tw); } else { loose = loose.max(tw); } } was = Some((rel, d, p)); } } }
        (seed, off, turned / 6.2832, free, bend, hop, twist, loose, swing) })).collect(); out = h.into_iter().map(|h| h.join().unwrap()).collect(); });
    for (seed, off, turned, free, bend, hop, twist, loose, swing) in out { println!("手把 種子 {seed}：握著時離握丸最多 {:.2} mm，手跟著轉了 {turned:.0} 圈；沒握著時每格最多轉 {:.3} 度；手腕最彎 {bend:.0} 度；每格手相對握把最多移 {:.1} cm、前臂最多轉 {twist:.1} 度（放開時 {loose:.1}）；{}", off * 1000.0, free.to_degrees(), hop * 100.0, if swing > 8.0 { "揮竿時手已收回身側".into() } else { format!("揮竿時離握丸 {:.0} cm", swing * 100.0) });
        assert!(off < 0.001 && turned > 5.0 && free < 0.02 && bend < 46.0 && hop < 0.09 && twist < 9.0 && loose < 24.0 && swing > 0.05, "種子 {seed} 的左手不對"); }
}
