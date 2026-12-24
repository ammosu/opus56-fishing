use bass::{math::*, sim, sim::{*, fish::*, tackle::*, water::*}};

fn swim(len: f32, freq: f32, amp: f32, secs: f32) -> (f32, f32, Body) { swim0(len, freq, amp, secs, 0.4 * freq * len) }
fn swim0(len: f32, freq: f32, amp: f32, secs: f32, v0: f32) -> (f32, f32, Body) {
    // 固定頻率與出力，量穩定游速與尾端振幅
    let mut w = Water::new(1); for x in w.waves.iter_mut() { x.amp = 0.0; }
    let mut b = Body::new(len, vec3(6.0, -1.5, -40.0), Vec3::NEG_Z);
    for v in b.v.iter_mut() { *v = vec3(0.05, 0.0, -v0); }
    let dt = TICK / SUBS as f32; let n = (secs / dt) as usize;
    let mut start = Vec3::ZERO; let (mut lo, mut hi) = (1e9f32, -1e9f32); let mut nodes = vec![]; let mut links = vec![]; let mut f = [0.0; 96];
    for i in 0..n {
        b.drive = Drive { freq, amp, turn: if amp > 0.0 { (-Vec3::NEG_Z.cross(b.forward()).y * 0.33).clamp(-0.4, 0.4) } else { 0.0 }, ..Default::default() };
        b.predict(dt);
        nodes.clear(); links.clear();
        for k in 0..N { nodes.push(chain::Node::new(b.p[k], b.compliance(k, dt * dt))); if k > 0 { links.push(chain::Link { rest: b.ds, soft: 0.0, pull_only: false }); } }
        chain::solve(&mut nodes, &links, &mut f, 1);
        for k in 0..N { b.moved(k, &nodes[k]); }
        b.finish(dt);
        assert!(b.finite(), "NaN at {i}");
        if amp == 0.0 && i % (n / 8) == 0 { println!("  滑行 t={:.2} v={:.2} m/s KE={:.3}", i as f32 * dt, b.vel().length(), b.kinetic()); }
        if i == n * 2 / 3 { start = b.com(); }
        if i > n * 2 / 3 { let fw = b.forward(); let s = fw.cross(Vec3::Y).normalize(); let y = (b.p[N - 1] - b.com()).dot(s); lo = lo.min(y); hi = hi.max(y); }
    }
    (b.com().distance(start) / (secs / 3.0) / len, (hi - lo) / len, b)
}
#[test]
fn glide_loses_energy() { // 不出力時只會變慢，而且要合乎阻力公式：v' = -k v² - c v，k 含皮膚摩擦與收攏的鰭
    let (_, _, b) = swim0(0.45, 1.0, 0.0, 4.0, 2.0); let v = b.vel().length();
    let area: f32 = (0..N).map(|i| 4.4 * (b.hh[i] + b.hw[i]) * 0.5 * b.ds * if i == 0 || i == N - 1 { 0.5 } else { 1.0 }).sum(); let k = 0.5 * RHO * (0.013 * area + 0.002 * b.len * b.len) / b.mass; let e = (-0.02f32 * 4.0).exp(); let want = 2.0 * e / (1.0 + k * 2.0 * (1.0 - e) / 0.02);
    println!("滑行 4 秒後 {v:.3} m/s，公式 {want:.3}（濕面積 {area:.4} m²）"); assert!((v / want - 1.0).abs() < 0.15, "滑行 4 秒後 {v} m/s，公式 {want}");
}
#[test]
fn swim_speed() { // 2–4 Hz 對應約 1–2 體長／秒
    for (f, a, lo, hi) in [(2.0, 0.32, 0.6, 1.6), (3.0, 0.4, 1.0, 2.2), (4.0, 0.45, 1.4, 3.0)] {
        let (u, amp, _) = swim(0.45, f, a, 6.0); println!("{f} Hz → {u:.2} BL/s，擺幅 {amp:.2} L");
        assert!(u > lo && u < hi, "{f} Hz 游速 {u}"); assert!(amp > 0.05 && amp < 0.35, "擺幅 {amp}");
    }
}
#[test]
fn ripples_decay() { // 沒有新的擾動時，漣漪能量只減不增
    let mut w = Water::new(3); w.push((w.ox as f32 + GN as f32 * 0.5) * CELL, (w.oz as f32 + GN as f32 * 0.5) * CELL, 0.08, 1.2); let mut e = vec![]; for _ in 0..8 { for _ in 0..120 { w.step(TICK); } e.push(w.energy()); }
    println!("漣漪能量 {e:?}"); assert!(e.iter().all(|x| x.is_finite())); for k in 1..e.len() { assert!(e[k] <= e[k - 1] * 1.02 + 1e-9, "能量增加 {e:?}"); }
}
#[test]
fn table() {
    for (f, a) in [(1.0, 0.1), (2.0, 0.1), (2.0, 0.2), (3.0, 0.2), (3.0, 0.35), (4.0, 0.35), (5.0, 0.5), (7.0, 0.8), (10.5, 1.0)] {
        let (u, amp, b) = swim(0.45, f, a, 6.0);
        println!("f={f:.1}Hz amp={a:.2} -> U={u:.2} BL/s, 尾端擺幅={amp:.2} L, St={:.2}, 方向y={:.2}", f * amp / u.max(0.01), b.forward().y);
    }
}

#[test]
fn line_probe() {
    // 不經遊戲流程：竿固定，餌以 18 m/s 甩出去，線杯打開
    let mut w = Water::new(1); w.t = 0.0;
    let h = Hand { pos: vec3(0.0, 2.0, 0.0), dir: vec3(0.0, 0.5, -0.86).normalize() };
    let mut t = Tackle::new(h, LureKind::Popper); let dt = TICK / SUBS as f32;
    let (mut n, mut l, mut f) = (vec![], vec![], [0.0; 96]);
    let mut step = |t: &mut Tackle| { t.predict(dt, h, &w, Vec3::ZERO); t.gather(&mut n, &mut l, dt); let k = n.len(); chain::solve(&mut n, &l, &mut f, 2); t.scatter(&n, &f[..k - 1], dt); };
    for _ in 0..960 { step(&mut t); }
    let bend0 = t.rod_bend();
    assert!((t.tension - t.spec.mass * 9.81).abs() < 0.04 && (t.path_len() - t.out).abs() < 0.004, "靜置張力 {} 長度差 {}", t.tension, t.path_len() - t.out);
    println!("靜置：張力 {:.3} N（餌重 {:.3} N） 竿彎 {:.3} 線長誤差 {:.4}", t.tension, t.spec.mass * 9.81, bend0, t.path_len() - t.out);
    t.nose_v = vec3(0.0, 9.0, -16.0); t.tail_v = t.nose_v; t.bail_open = true;
    for i in 0..1400 { step(&mut t); if i % 100 == 0 { println!("飛行 {:.2}s 餌({:.2},{:.2}) v={:.1} out={:.2} 路徑={:.2} 弦長={:.2} T={:.2} 線杯{:.1}", i as f32 * dt, t.nose.y, t.nose.z, t.nose_v.length(), t.out, t.path_len(), t.tip().distance(t.nose), t.tension, t.spool_v); } }
}

#[test]
fn swing_probe() {
    let w = Water::new(1);
    let hand = |a: f32| Hand { pos: vec3(0.0, 2.0, 0.0), dir: vec3(0.0, a.sin(), -a.cos()) };
    let mut t = Tackle::new(hand(0.7), LureKind::Popper); let dt = TICK / SUBS as f32;
    let (mut n, mut l, mut f) = (vec![], vec![], [0.0; 96]);
    let mut worst = 0f32;
    for i in 0..1500 {
        let s = i as f32 * dt; let a = 0.7 + 1.3 * smooth(0.5, 1.0, s);
        t.predict(dt, hand(a), &w, Vec3::ZERO); t.gather(&mut n, &mut l, dt); let k = n.len();
        let pre: f32 = (0..k - 1).map(|j| (n[j].x.distance(n[j + 1].x) - l[j].rest).abs()).sum();
        chain::solve(&mut n, &l, &mut f, 2);
        let post: f32 = (0..k - 1).map(|j| (n[j].x.distance(n[j + 1].x) - l[j].rest).abs()).sum();
        t.scatter(&n, &f[..k - 1], dt);
        let e = t.path_len() - t.out; worst = worst.max(e);
        if i % 100 == 0 { println!("搖竿 {s:.2}s 角{a:.2} 前{pre:.5} 後{post:.5} 路徑誤差{e:.5} T={:.3} 弦超出{:.5}", f[0], t.tip().distance(t.nose) - t.out); }
    }
    println!("最大誤差 {worst}"); assert!(worst < 0.025, "甩竿時線長誤差 {worst}");
}

use bass::game::*;
/// 用遊戲流程拋投：回傳（距離, 方位偏差）
fn cast(g: &mut Game, power: f32) -> (f32, f32) {
    let dt = 1.0 / 60.0; for _ in 0..90 { g.update(dt, &Input::default()); }
    let hold = (power * 1.15 / dt) as usize; for _ in 0..hold { g.update(dt, &Input { main: true, ..Default::default() }); }
    for _ in 0..400 { g.update(dt, &Input::default()); if g.phase == Phase::Fishing { break; } }
    let d = g.w.tk.lure_mid() - g.w.angler; let r = (vec2(d.x, d.z).length(), d.x.atan2(-d.z) - g.yaw); g.stow(); r
}
#[test]
fn casts() { // 不同力道、方向、第二次拋投都要飛得出去
    let hs: Vec<_> = [-0.6f32, 0.0, 0.5].into_iter().map(|yaw| std::thread::spawn(move || { let mut g = Game::new(3); g.w.fish.clear(); g.yaw = yaw; let mut last = 0.0;
        for (p, lo) in [(0.3, 4.0), (0.6, 8.0), (1.0, 14.0)] { let (d, a) = cast(&mut g, p); println!("朝向{yaw:+.1} 力道{p} → {d:.1} m，偏 {a:+.2}"); assert!(d > lo && d < 40.0 && a.abs() < 0.30, "朝向{yaw} 力道{p} 只有 {d} m 偏 {a}"); if std::env::var("BASS_DBG").is_err() { assert!(d > last, "力道越大要越遠"); } last = d; } })).collect();
    for h in hs { h.join().unwrap(); }
}
/// 放流後竿子還壓得很低、餌泡在水裡：手把竿舉回來不能猛抽，否則還沒拋線就斷了
#[test]
fn recast_after_release() {
    let dt = 1.0 / 60.0; let (mut top, mut fast) = (0f32, 0f32);
    let hs: Vec<_> = (0..12u64).map(|s| std::thread::spawn(move || {
        let mut g = Game::new(s + 1); let (mut top, mut fast) = (0f32, 0f32); g.yaw = -0.6 + 0.11 * s as f32;
        g.lift(0); g.phase = Phase::Hold; g.t = 0.0;
        for k in 0..60 * 16 { let main = match g.phase { Phase::Hold => k > 70 + s as usize * 3 && k % 2 == 0, Phase::Ready => k % 2 == 0, Phase::Charge => g.t < 0.7, _ => false };
            let q = g.w.tk.tip(); g.update(dt, &Input { main, ..Default::default() });
            if matches!(g.phase, Phase::Ready | Phase::Charge) { top = top.max(g.w.tk.tension); if g.phase == Phase::Ready && g.t > 0.05 { fast = fast.max(g.w.tk.tip().distance(q) / dt); } assert!(!g.w.tk.broken, "種子{} 還沒拋線就斷了，張力 {}", s + 1, g.w.tk.tension); }
            if g.phase == Phase::Fishing { return (top, fast); } }
        panic!("種子{} 放流後拋不出去，停在 {:?}", s + 1, g.phase)
    })).collect();
    for h in hs { let (a, b) = h.join().unwrap(); top = top.max(a); fast = fast.max(b); }
    println!("放流後再拋：出手前張力最高 {top:.1} N，舉竿時竿尖最快 {fast:.1} m/s"); assert!(top < 12.0 && fast < 12.0); // 餌離開水面時，被壓彎的竿尖會彈到約 10 m/s；猛抽的舊動作是 35 N、46 m/s
}
#[test]
fn lures() { // 波爬浮在水面；抽竿時不會整個飛起來
    let mut g = Game::new(3); g.w.fish.clear(); cast(&mut g, 0.7); let dt = 1.0 / 60.0;
    for _ in 0..90 { g.update(dt, &Input::default()); } for _ in 0..42 { g.update(dt, &Input { main: true, ..Default::default() }); } for _ in 0..400 { g.update(dt, &Input::default()); if g.phase == Phase::Fishing { break; } }
    let mut pitch = vec![]; for k in 0..240 { let t = &g.w.tk; let slack = t.out - t.tip().distance(t.nose); if k > 120 { pitch.push(t.axis().y.clamp(-1.0, 1.0).asin().to_degrees()); } g.update(dt, &Input { main: slack > 0.04, ..Default::default() }); }
    let (lo, hi) = (pitch.iter().cloned().fold(90f32, f32::min), pitch.iter().cloned().fold(-90f32, f32::max)); println!("靜止波爬仰角 {lo:.0}°～{hi:.0}°，張力 {:.3} N", g.w.tk.tension); assert!(lo > -10.0 && hi < 20.0, "波爬停著時要幾乎平浮");
    let y = g.w.tk.lure_mid().y - g.w.water.height(g.w.tk.lure_mid().x, g.w.tk.lure_mid().z); println!("靜止波爬高度 {y:.3} m 浸沒 {:.2}", g.w.tk.lure_sub); assert!(y.abs() < 0.03);
    let p = g.w.tk.lure_mid(); let (mut top, mut pops, mut vm, mut low) = (0f32, 0, 0f32, 0f32);
    for k in 0..120 { g.update(dt, &Input { twitch: k < 5, ..Default::default() }); top = top.max(g.w.tk.lure_mid().y); low = low.min(g.w.tk.lure_mid().y); vm = vm.max(g.w.tk.lure_vel().length()); if std::env::var("BASS_DBG").is_ok() && k % 3 == 0 && k < 45 { let t = &g.w.tk; println!("  k{k} 前進{:.2} 嘴浸{:.2} 仰{:.2} T{:.2}", t.nose_v.dot(t.axis()), t.cup_sub, t.axis().y, t.tension); } pops += g.ev.iter().filter(|e| matches!(e, sim::Event::Pop { .. })).count(); }
    let m = g.w.tk.lure_mid().distance(p); println!("抽一下：移動 {m:.2} m，最快 {vm:.1} m/s，最高 {top:.2} m，最深 {low:.2} m，啵 {pops} 次"); assert!(m > 0.04 && m < 0.9 && top < 0.10 && pops >= 1);
}

#[test] #[ignore]
fn scan() { let v: Vec<String> = (0..17).map(|k| { let mut g = Game::new(3); g.w.fish.clear(); let p = 0.2 + 0.05 * k as f32; let a = cast(&mut g, p).0; g.yaw = -0.5; let b = cast(&mut g, p).0; format!("{a:.0}/{b:.0}") }).collect(); println!("SCAN {}", v.join("  ")); }

/// 完整玩一段：沒有 NaN、線長守得住、張力不超過線的強度、跳起高度合理
fn session(seed: u64, style: Style, secs: f32) -> (u32, u32, u32, u32, f32, f32) {
    let dt = 1.0 / 60.0; let mut g = Game::new(seed); let mut a = Auto::new(seed, style); let (mut bites, mut land, mut lost, mut broke, mut hi, mut top) = (0, 0, 0, 0, 0f32, 0f32); let mut held = false;
    for k in 0..(secs / dt) as usize {
        let i = a.drive(&g, dt); g.update(dt, &i); assert!(g.w.finite(), "種子{seed} 第{k}格 NaN");
        for e in &g.ev { match e { sim::Event::Strike { .. } => bites += 1, sim::Event::Thrown => lost += 1, sim::Event::Broke => broke += 1, _ => {} } }
        let t = &g.w.tk; if !t.broken { assert!(t.tension.is_finite() && t.tension <= t.strength * 1.6, "張力 {}", t.tension); if g.phase == Phase::Fight { let e = t.tip().distance(t.nose) - t.out; assert!(e < 0.05 + t.out * t.tension.max(5.0) / 2400.0 * 1.5, "種子{seed} 線超出彈性伸長 {e} m（線長 {} 張力 {}）", t.out, t.tension); top = top.max(t.tension); } }
        if let Some(f) = g.hooked_fish() { hi = hi.max(f.b.com().y); assert!(f.b.vel().length() < 8.0, "魚速 {}", f.b.vel().length()); }
        if g.phase == Phase::Hold && !held { land += 1; } held = g.phase == Phase::Hold;
    }
    println!("種子{seed} {style:?}：咬{bites} 上岸{land} 脫鉤{lost} 斷線{broke} 最高{hi:.2} m 張力{top:.1} N"); (bites, land, lost, broke, hi, top)
}
#[test]
fn play_good() { // 正常打法：多數種子 60 秒內會有魚咬，至少一條上岸
    let hs: Vec<_> = [1u64, 2, 4, 5].into_iter().map(|s| std::thread::spawn(move || session(s, Style::Good, 60.0))).collect(); let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(r.iter().filter(|x| x.0 > 0).count() >= 3, "咬餌太少"); assert!(r.iter().map(|x| x.1).sum::<u32>() >= 1, "沒有魚上岸"); assert!(r.iter().all(|x| x.4 < 1.3), "跳太高");
}
#[test]
fn play_bad() { // 太緊會斷線、太鬆會脫鉤：八個種子裡至少三個斷線、四個種子裡至少兩個脫鉤
    let hs: Vec<_> = (1u64..=8).map(|s| (s, Style::Tight)).chain((1..=4).map(|s| (s, Style::Loose))).map(|(s, y)| std::thread::spawn(move || (y, session(s, y, 55.0)))).collect(); let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(r.iter().filter(|x| x.0 == Style::Tight && x.1.3 > 0).count() >= 3, "太緊很少斷線"); assert!(r.iter().filter(|x| x.0 == Style::Loose && x.1.2 > 0).count() >= 2, "太鬆很少脫鉤");
}
#[test]
fn play_lazy() { // 咬了不揚竿：鉤子刺不進去，魚會吐餌，不能自己上岸
    let hs: Vec<_> = (1u64..=5).map(|s| std::thread::spawn(move || session(s, Style::Lazy, 45.0))).collect(); let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(r.iter().filter(|x| x.0 > 0).count() >= 3, "咬餌太少"); assert_eq!(r.iter().map(|x| x.1).sum::<u32>(), 0, "沒揚竿也釣得到"); assert!(r.iter().map(|x| x.2).sum::<u32>() >= 3, "魚沒有吐餌");
}
#[test]
fn play_minnow() { // 米諾：抽、收、停，也要有魚咬、釣得上來；鉤在嘴上的餌不會穿進魚頭
    let hs: Vec<_> = [1u64, 3, 6, 8].into_iter().map(|s| std::thread::spawn(move || session(s, Style::Minnow, 55.0))).collect(); let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(r.iter().filter(|x| x.0 > 0).count() >= 3, "咬餌太少"); assert!(r.iter().map(|x| x.1).sum::<u32>() >= 1, "沒有魚上岸");
}
/// 線往魚背後拉時，餌要靠在魚頭外面
#[test]
fn lure_stays_outside_head() {
    let dt = 1.0 / 60.0; let (mut n, mut inside, mut worst) = (0, 0, 1.0f32);
    for seed in [1u64, 2, 5] { let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good);
        for _ in 0..(45.0 / dt) as usize { let i = a.drive(&g, dt); g.update(dt, &i); if g.phase != Phase::Fight { continue; } let Some(f) = g.hooked_fish() else { continue }; let b = &f.b; let q = g.w.tk.nose;
            let k = (1..7).min_by(|&x, &y| b.p[x].distance(q).total_cmp(&b.p[y].distance(q))).unwrap(); let d = q - b.p[k]; if d.dot(b.t[k]).abs() > b.ds * 0.5 { continue; }
            let e = ((d.dot(b.side[k]) / b.hw[k]).powi(2) + (d.dot(b.up[k]) / b.hh[k]).powi(2)).sqrt(); n += 1; worst = worst.min(e); if e < 0.85 { inside += 1; } } }
    println!("餌貼著魚頭 {n} 格，杯口在魚頭裡 {inside} 格，最深 {worst:.2}（1 = 皮膚表面）"); assert!(inside * 50 <= n.max(50), "餌穿進魚頭 {inside}/{n}");
}

/// 水花：彈道高度合乎 v²/2g、會落回水面、水絲斷成水珠後體積對得上、不會無限增加
#[test]
fn spray_is_ballistic() {
    use bass::sim::spray::*;
    let mut w = Water::new(3); let mut s = Spray::new(5); let c = vec3((w.ox as f32 + GN as f32 * 0.5) * CELL, 0.03, (w.oz as f32 + GN as f32 * 0.5) * CELL);
    s.crown(c, 0.03, 600, 2.4, 1.2, Vec3::ZERO); let n0 = s.d.len() + s.th.len(); let v = s.d.iter().map(|d| d.v.y).chain(s.th.iter().map(|t| t.vb.y)).fold(0.0f32, f32::max);
    let (mut top, mut most, mut t, mut last) = (0.0f32, 0, 0.0f32, 0.0f32);
    while t < 3.0 { s.step(TICK, &mut w); w.step(TICK); t += TICK; most = most.max(s.d.len() + s.th.len()); for d in &s.d { if d.kind == 0 { top = top.max(d.p.y); last = t; } } assert!(s.finite()); }
    let lim = c.y + v * v / (2.0 * 9.81); println!("水冠：{n0} 顆，同時最多 {most}，最高 {top:.2} m（真空中上限 {lim:.2}），{last:.2} 秒後全部落回水面"); assert!(top > 0.12 && top < lim * 1.03 + 0.01 && last < 1.6 && most < n0 * 6);
    // 水絲
    let r = 0.001; let mut s = Spray::new(6); s.thread(vec3(0.0, 1.0, 0.0), vec3(0.0, 1.04, 0.0), Vec3::ZERO, Vec3::Y * 1.0, r); let v0 = s.th[0].vol; let mut t = 0.0; while !s.th.is_empty() && t < 1.0 { s.step(TICK, &mut w); t += TICK; }
    let v1: f32 = s.d.iter().map(|d| 4.18879 * d.r.powi(3)).sum(); println!("水絲 {:.0} 毫秒後斷成 {} 顆，體積比 {:.2}", t * 1000.0, s.d.len(), v1 / v0); assert!(s.d.len() >= 2 && t < 0.3 && v1 / v0 > 0.5 && v1 / v0 < 1.6);
}
#[test]
fn nothing_hovers_over_the_bed() { // 石頭與沉木都要碰得到湖底或岸，不能懸在水中間
    use bass::sim::terrain as t; let mut bad = vec![];
    for r in t::rocks(&mut Rng::new(42)).iter().flatten() { if vec2(r.p.x, r.p.z).length() > 40.0 { continue; } let gap = r.p.y - r.sc.y * 0.60 - t::height(r.p.x, r.p.z); if gap > 0.0 { bad.push(format!("石頭 {:.2?} 離底 {gap:.2}", r.p)); } }
    let path = t::log_path(&mut Rng::new(3));
    for l in t::LOGS { let g: Vec<f32> = path.iter().enumerate().map(|(i, x)| { let p = t::log_at(l, *x); p.y - (0.17 - 0.07 * i as f32 / 13.0) * l.2 - t::height(p.x, p.z) }).collect(); println!("沉木 {:.1?} 離底 {:.2?}", l.0, g); if g.iter().fold(9.0f32, |a, b| a.min(*b)) > 0.0 { bad.push(format!("沉木 {:.2?}", l.0)); } }
    println!("{bad:#?}"); assert!(bad.is_empty());
}
