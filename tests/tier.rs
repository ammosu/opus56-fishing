use bass::gfx::tier::Tier;

/// 模擬 `frames` 格：每格時間取 CPU 與 GPU 較長的，`vsync` 時再進位到 1/60 秒的倍數。回傳最後的畫質與換了幾次
fn run(cpu: f32, gpu: [f32; 3], vsync: bool, frames: u32) -> (u8, u32) {
    let (mut t, mut q, mut n) = (Tier::default(), 2u8, 0);
    for i in 0..frames {
        let mut dt = cpu.max(gpu[q as usize]) * (1.0 + 0.08 * (i as f32 * 1.7).sin()); if vsync { dt = (dt * 60.0).ceil() / 60.0; }
        let to = t.step(dt, q); if to != q { n += 1; q = to; }
    }
    (q, n)
}

#[test]
fn fast_stays_high() { assert_eq!(run(0.004, [0.003, 0.006, 0.012], true, 4000), (2, 0)); }

#[test]
fn gpu_bound_steps_down() {
    assert_eq!(run(0.004, [0.008, 0.015, 0.030], false, 4000), (1, 1));
    assert_eq!(run(0.004, [0.014, 0.028, 0.050], false, 4000), (0, 2));
    // 垂直同步讓第一級看起來沒變快，還是要走到真的夠快的那一級
    assert_eq!(run(0.004, [0.014, 0.027, 0.031], true, 4000), (0, 2));
}

/// 很慢的筆電或手機：不能等十幾秒才降。回傳降到最低要幾秒；每格都超過 0.25 秒的也要降
#[test]
fn very_slow_steps_down_soon() {
    for gpu in [[0.05f32, 0.08, 0.13], [0.12, 0.20, 0.40]] {
        let (mut t, mut q, mut s) = (Tier::default(), 2u8, 0.0f32); while q > 0 && s < 30.0 { let dt = gpu[q as usize]; q = t.step(dt, q); s += dt; }
        println!("{gpu:?}：{s:.1} 秒降到最低"); assert!(q == 0 && s < 8.0, "{s:.1} 秒了還在 {q}");
    }
}
/// 切到別的分頁再回來（一格特別久）不能因此降畫質
#[test]
fn one_long_frame_is_ignored() { let mut t = Tier::default(); for i in 0..4000 { assert_eq!(t.step(if i % 400 == 399 { 3.0 } else { 1.0 / 60.0 }, 2), 2); } }

#[test]
fn cpu_bound_returns_to_high() { let (q, n) = run(0.030, [0.003, 0.006, 0.012], false, 3000); assert_eq!(q, 2); assert!(n <= 3, "換了 {n} 次"); }
#[test] #[ignore]
fn glove_time() { let t = std::time::Instant::now(); let m = bass::gfx::gear::crank_hand(0.0); println!("一隻手 {:.2} 秒，{} 頂點 {} 三角形", t.elapsed().as_secs_f32(), m.v.len(), m.i.len() / 3); let t = std::time::Instant::now(); let m = bass::gfx::hands::cradle(1.0); println!("捧魚的手 {:.2} 秒，{} 頂點", t.elapsed().as_secs_f32(), m.v.len()); }
