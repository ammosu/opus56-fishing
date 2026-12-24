use bass::{audio, game::*, gfx::*, sim::*};
use std::{sync::Arc, time::Instant};
use winit::{application::ApplicationHandler, event::{DeviceEvent, DeviceId, MouseButton, MouseScrollDelta, WindowEvent}, event_loop::*, keyboard::*, window::*};
mod shots;

struct Off { r: Renderer, t: wgpu::Texture, v: wgpu::TextureView, buf: wgpu::Buffer, w: u32, h: u32, stride: u32, touch: bool }
impl Off {
    fn new(w: u32, h: u32) -> Self {
        let inst = wgpu::Instance::default(); let (a, d, q) = pollster::block_on(bass::device(&inst, None)); eprintln!("adapter={}", a.get_info().name);
        let f = wgpu::TextureFormat::Rgba8UnormSrgb; let t = d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: f, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
        let stride = (w * 4).next_multiple_of(256); let buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        Off { touch: false, v: t.create_view(&Default::default()), t, buf, w, h, stride, r: Renderer::new(d, q, f, w, h) }
    }
    fn draw(&mut self, g: &Game) { let mut e = self.r.dev.create_command_encoder(&Default::default()); self.r.render(g, &mut e, &self.v, 1.0 / 60.0, self.touch); self.r.q.submit([e.finish()]); }
    fn read(&mut self) -> Vec<u8> {
        let mut e = self.r.dev.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(self.t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &self.buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.stride), rows_per_image: None } }, wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 });
        self.r.q.submit([e.finish()]); self.buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap()); self.r.dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let o = { let d = self.buf.slice(..).get_mapped_range().unwrap(); let mut o = Vec::with_capacity((self.w * self.h * 4) as usize); for r in d.chunks(self.stride as usize) { o.extend_from_slice(&r[..(self.w * 4) as usize]); } o }; self.buf.unmap(); o
    }
}
fn save(path: &str, px: &[u8], w: u32, h: u32) { let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h); e.set_color(png::ColorType::Rgba); e.set_compression(png::Compression::Fast); e.write_header().unwrap().write_image_data(px).unwrap(); }

/// 固定鏡位截圖：每個鏡位的模擬各用一條執行緒，GPU 依序畫
fn scenes(names: Vec<String>, dir: &str, w: u32, h: u32, seed: u64) {
    std::fs::create_dir_all(dir).unwrap(); for n in &names { let _ = std::fs::remove_file(format!("{dir}/{n}.png")); } // 舊圖先清掉，沒拍到就是沒有
    let t0 = Instant::now(); let (tx, rx) = std::sync::mpsc::channel();
    let sim = std::thread::spawn(move || shots::capture(&names, seed, |n, s| { let _ = tx.send((n.to_string(), s.0)); }));
    let mut o = Off::new(w, h); let mut wr = vec![];
    for (n, g) in rx { o.r.hud.off = n != "hold"; o.r.still = true; for _ in 0..24 { o.draw(&g); } let px = o.read(); let p = format!("{dir}/{n}.png"); println!("{p}  {:.1}s", t0.elapsed().as_secs_f32()); wr.push(std::thread::spawn(move || save(&p, &px, w, h))); }
    let _ = sim.join(); for h in wr { let _ = h.join(); }
}
/// 連續格：從鏡位開始，每隔 step 格存一張
fn seq(name: &str, dir: &str, n: usize, step: usize, w: u32, h: u32, seed: u64) {
    std::fs::create_dir_all(dir).unwrap(); let (mut g, mut a) = shots::setup(name, seed); if matches!(name, "hold" | "head") { a.hold_secs = 60.0; } let mut o = Off::new(w, h); o.r.hud.off = true; let mut wr = vec![]; let mut fol = shots::Follow::new(name, &g);
    for i in 0..n { for _ in 0..step { let inp = a.drive(&g, 1.0 / 60.0); g.update(1.0 / 60.0, &inp); fol.apply(&mut g); if name.starts_with("lake") { g.view = bass::game::View::Hold; } o.draw(&g); } let px = o.read(); let p = format!("{dir}/{i:03}.png"); wr.push(std::thread::spawn(move || save(&p, &px, w, h))); }
    for h in wr { let _ = h.join(); }
}
/// 照玩家真正看到的樣子（自動鏡頭＋介面）錄一局：從 a 秒到 b 秒，每 step 格存一張
fn watch(dir: &str, seed: u64, style: &str, a: f32, b: f32, step: usize, w: u32, h: u32) {
    std::fs::create_dir_all(dir).unwrap(); let mut g = Game::new(seed); let mut au = Auto::new(seed, style_of(style)); let dt = 1.0 / 60.0; let mut o = Off::new(w, h); let mut wr = vec![]; let mut n = 0usize;
    for k in 0..(b / dt) as usize { let i = au.drive(&g, dt); g.update(dt, &i); let t = k as f32 * dt; if t < a { continue; } n += 1; let left = (step - n % step) % step; if left < 10 { o.draw(&g); } if left == 0 { let px = o.read(); let p = format!("{dir}/{:03}_{t:.1}.png", n / step); wr.push(std::thread::spawn(move || save(&p, &px, w, h))); } }
    for h in wr { let _ = h.join(); }
}
/// 種子 9 一整局裡要留下的段落；都剪在自動鏡頭本來就會切換的那一格。物理或試玩策略改了就要用 --play 9 good 60 重看鏡頭時間
const DEMO: &str = "0.5-16.2,22.33-25.75,32.2-51.65";
/// 錄精華片：自動遊玩同一個種子，只留 segs（遊戲秒數「起-迄,起-迄」）裡的格子，每一格都實際算、連同遊戲聲音交給 ffmpeg 編成影片
fn demo(path: &str, seed: u64, segs: &str, w: u32, h: u32, hud: bool) {
    use std::{io::Write, process::*}; let dt = 1.0 / 60.0; let fr = |x: &str| (x.parse::<f32>().expect("段落要寫成 起-迄") * 60.0).round() as usize;
    let segs: Vec<(usize, usize)> = segs.split(',').map(|s| { let (a, b) = s.split_once('-').expect("段落要寫成 起-迄"); (fr(a), fr(b)) }).collect(); let end = segs.iter().map(|s| s.1).max().unwrap(); let t0 = Instant::now();
    // 先不畫圖跑一遍收聲音；同一個種子每次都走一樣的路，所以跟後面的畫面對得上
    let snd = std::thread::spawn(move || { let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let mut s = audio::Synth::new(48000.0); let mut all = vec![0f32; (end + 30) * 1600]; for c in all.chunks_mut(1600) { let i = a.drive(&g, dt); g.update(dt, &i); s.feed(&g, dt); s.fill(c); } all }).join().unwrap();
    let mut cut: Vec<f32> = vec![]; let n = 9600; // 剪接處：上一段的尾音在 0.1 秒內讓給下一段，不會喀一聲
    for (k, &(a, b)) in segs.iter().enumerate() { for i in a * 1600..b * 1600 { let j = i - a * 1600; let mut x = snd[i]; if j < n { let f = (j / 2) as f32 / (n / 2) as f32; x *= f.sqrt(); if k > 0 { x += snd[segs[k - 1].1 * 1600 + j] * (1.0 - f).sqrt(); } } cut.push(x * 0.88); } } // 留一點餘裕，AAC 編碼後才不會衝過 1
    let m = cut.len(); for (i, x) in cut.iter_mut().enumerate() { *x *= ((m - i) as f32 / 48000.0).min(1.0); }
    let wavp = format!("{path}.wav"); wav_write(&wavp, &cut); let size = format!("{w}x{h}");
    let mut ff = Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "60", "-i", "-", "-i", &wavp, "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "fast", "-crf", "17", "-threads", "14", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", path]).stdin(Stdio::piped()).spawn().expect("需要 ffmpeg");
    let mut pipe = ff.stdin.take().unwrap(); let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(8); let wr = std::thread::spawn(move || for px in rx { pipe.write_all(&px).unwrap(); });
    let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let mut o = Off::new(w, h); o.r.hud.off = !hud; let mut out = 0;
    for k in 0..end { let i = a.drive(&g, dt); g.update(dt, &i); o.draw(&g); if segs.iter().any(|s| (s.0..s.1).contains(&k)) { tx.send(o.read()).unwrap(); out += 1; } }
    drop(tx); wr.join().unwrap(); let ok = ff.wait().unwrap().success(); let _ = std::fs::remove_file(&wavp); println!("{path}：{out} 格、{:.1} 秒，編碼{}，花了 {:.0} 秒", out as f32 / 60.0, if ok { "成功" } else { "失敗" }, t0.elapsed().as_secs_f32()); if !ok { exit(1); }
}
/// 新手導覽的每種提示各截一張：照提示玩一整局，提示第一次出現後半秒拍下
fn coach(dir: &str, seed: u64, touch: bool, w: u32, h: u32) {
    std::fs::create_dir_all(dir).unwrap(); let mut g = Game::new(seed); g.coach.start(0); let mut a = Auto::new(seed, Style::Student); let mut seen = vec![]; let mut o = Off::new(w, h); o.touch = touch;
    for _ in 0..60 * 130 { let i = a.drive(&g, 1.0 / 60.0); g.update(1.0 / 60.0, &i); if !g.coach.on { break; }
        if let Some(c) = g.coach.cue.filter(|_| g.coach.cue_t > 0.38) { if !seen.contains(&(c.text, g.phase)) { seen.push((c.text, g.phase)); for _ in 0..16 { o.draw(&g); } let px = o.read(); let p = format!("{dir}/{:02}_{:?}.png", seen.len(), g.phase); println!("{p} {:.1}s {} 倍率 {:.2}", g.time, c.text, g.slow); save(&p, &px, w, h); } } }
}
fn style_of(s: &str) -> Style { match s { "tight" => Style::Tight, "loose" => Style::Loose, "lazy" => Style::Lazy, "novice" => Style::Novice, "minnow" => Style::Minnow, "student" => Style::Student, "clumsy" => Style::Clumsy, _ => Style::Good } }
/// 無畫面試玩：每個種子×策略一條執行緒
fn play_many(seeds: &str, styles: &str, secs: f32) {
    let mut hs = vec![]; for st in styles.split(',') { for sd in seeds.split(',').filter_map(|s| s.parse().ok()) { let style = style_of(st); hs.push(std::thread::spawn(move || play(sd, style, secs))); } }
    for h in hs { print!("{}", h.join().unwrap()); }
}
fn play(seed: u64, style: Style, secs: f32) -> String {
    use std::fmt::Write; let mut o = format!("=== 種子{seed} {style:?}\n"); let mut g = Game::new(seed); let mut au = Auto::new(seed, style); if matches!(style, Style::Student | Style::Clumsy) { g.coach.start(0); } let dt = 1.0 / 60.0;
    let mut ph = Phase::Ready; let mut mood = brain::Mood::Cruise; let t0 = Instant::now(); let mut tmax = 0.0f32; let mut hi = 0.0f32; let mut last = 0.0; let (mut land, mut lost, mut broke) = (0, 0, 0); let mut counted = false; let mut view0 = View::Eye; let mut cam0 = View::Eye; let (mut bites, mut wait, mut t_in, mut bend, mut gave, mut out0, mut turn, mut dir0) = (0, vec![], 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, g.cam.dir);
    for k in 0..(secs / dt) as usize {
        let i = au.drive(&g, dt); g.update(dt, &i); let t = k as f32 * dt;
        if g.phase != Phase::Hold { counted = false; }
        if g.phase == Phase::Flight { t_in = t; } if g.phase == Phase::Fight { bend = bend.max(g.w.tk.rod_bend()); gave += (g.w.tk.out - out0).max(0.0); } out0 = g.w.tk.out; if t > 1.0 && g.view == View::Eye && view0 == View::Eye { let w = g.cam.dir.angle_between(dir0) / dt; if w > 2.4 && turn <= 2.4 { let _ = writeln!(o, "  {t:6.2} 視線轉太快 {:.0}°/s {:?}", w.to_degrees(), g.phase); } turn = turn.max(w); } dir0 = g.cam.dir; view0 = g.view; if g.view != cam0 { cam0 = g.view; let _ = writeln!(o, "{t:7.2} 鏡頭 {:?}", g.view); }
        if !g.w.finite() { let _ = writeln!(o, "{t:.2} NaN!"); break; }
        if g.phase != ph { let tk = &g.w.tk; let _ = writeln!(o, "{t:7.2} {ph:?}->{:?} 餌({:.1},{:.2},{:.1}) 線長{:.1} 張力{:.1}", g.phase, tk.nose.x, tk.nose.y, tk.nose.z, tk.out, tk.tension); ph = g.phase; }
        if let Some(f) = g.subject() { let f = &g.w.fish[f]; if f.mind.mood != mood { mood = f.mind.mood; let _ = writeln!(o, "{t:7.2}   魚 {:?} 興趣{:.2} 體力{:.2} 位置({:.1},{:.2},{:.1}) v={:.2}m/s 張力{:.1} 線{:.1}", mood, f.mind.interest, f.mind.energy, f.b.p[4].x, f.b.p[4].y, f.b.p[4].z, f.b.vel().length(), g.w.tk.tension, g.w.tk.out); }
            if g.w.hooked.is_some() { hi = hi.max(f.b.com().y); tmax = tmax.max(g.w.tk.tension); } }
        for e in &g.ev { if let Event::Strike { .. } = e { bites += 1; wait.push(t - t_in); } match e { Event::Thrown => lost += 1, Event::Broke => broke += 1, _ => {} } match e { Event::Plop { .. } => {} Event::Pop { .. } | Event::Splash { .. } if t - last < 0.5 => {} e => { last = t; let _ = writeln!(o, "{t:7.2}     {e:?}"); } } }
        if let (Phase::Hold, Some(c)) = (g.phase, g.catch) { if !counted { counted = true; land += 1; let _ = writeln!(o, "   >> {:.1} cm {:.2} kg 跳{}次 搏魚{:.0}秒", c.len_cm, c.kg, c.jumps, c.secs); } }
    }
    let _ = writeln!(o, "小計 種子{seed} {style:?}：上岸{land} 脫鉤{lost} 斷線{broke}，張力峰值 {tmax:.1} N，魚身最高 {hi:.2} m，咬{bites}次、落水後平均 {:.0} 秒，竿彎 {:.0}°，被拉出 {gave:.1} m，視線最快 {:.0}°/s，{secs:.0}s 模擬用 {:.2}s", wait.iter().sum::<f32>() / wait.len().max(1) as f32, bend.to_degrees(), turn.to_degrees(), t0.elapsed().as_secs_f32()); o
}

/// 是不是在 xvfb-run 的虛擬螢幕裡跑。xvfb-run 只換掉 DISPLAY，桌面的 WAYLAND_DISPLAY 還在，winit 會優先把視窗開到真正的桌面上
fn virtual_screen() -> bool { cfg!(target_os = "linux") && std::env::var("XAUTHORITY").is_ok_and(|x| x.contains("xvfb-run")) }
/// 事件迴圈；在虛擬螢幕裡一定走 X11，視窗才不會跳到使用者的桌面
fn event_loop() -> EventLoop<()> {
    let mut b = EventLoop::builder(); #[cfg(target_os = "linux")] if virtual_screen() { use winit::platform::x11::EventLoopBuilderExtX11; b.with_x11(); } b.build().unwrap()
}
/// 開啟音效裝置；沒有裝置就安靜地繼續。在虛擬螢幕裡照樣合成，但不出聲
fn sound() -> Option<(cpal::Stream, Arc<std::sync::Mutex<audio::Synth>>)> {
    use cpal::traits::*; let d = cpal::default_host().default_output_device()?; let c = d.default_output_config().ok()?; let ch = c.channels() as usize; if c.sample_format() != cpal::SampleFormat::F32 { return None; }
    let s = Arc::new(std::sync::Mutex::new(audio::Synth::new(c.sample_rate() as f32))); let s2 = s.clone(); let mut b = vec![]; let vol = if virtual_screen() { 0.0 } else { 1.0 };
    let st = d.build_output_stream(c.into(), move |o: &mut [f32], _| { b.resize(o.len() / ch * 2, 0.0); if let Ok(mut s) = s2.lock() { s.fill(&mut b); } for (o, i) in o.chunks_mut(ch).zip(b.chunks(2)) { for (k, x) in o.iter_mut().enumerate() { *x = if k < 2 { i[k] * vol } else { 0.0 }; } } }, |e| eprintln!("音效：{e}"), None).ok()?; st.play().ok()?; Some((st, s))
}
/// 量每格 GPU 時間：每個鏡位連畫多格並等 GPU 做完
fn perf(w: u32, h: u32, seed: u64) {
    let mut o = Off::new(w, h); let mut all = vec![]; shots::capture(&["lake", "bed", "weeds", "reel", "popper", "snell", "strike", "fight", "jump", "hold"].map(String::from), seed, |n, s| all.push((n.to_string(), s.0)));
    for (n, g) in all { for _ in 0..8 { o.draw(&g); } let _ = o.r.dev.poll(wgpu::PollType::wait_indefinitely()); let mut cpu = 0f32; let mut v: Vec<f32> = (0..60).map(|_| { let t = Instant::now(); o.draw(&g); cpu += t.elapsed().as_secs_f32() * 1000.0 / 60.0; let _ = o.r.dev.poll(wgpu::PollType::wait_indefinitely()); t.elapsed().as_secs_f32() * 1000.0 }).collect(); v.sort_by(f32::total_cmp); o.r.timer = timer::Timer::new(&o.r.dev, &o.r.q); let mut sum: Vec<(&str, f32)> = vec![]; for _ in 0..12 { o.draw(&g); if let Some(t) = &o.r.timer { for (k, x) in t.read(&o.r.dev).into_iter().enumerate() { if sum.len() <= k { sum.push((x.0, 0.0)); } sum[k].1 += x.1 / 12.0; } } } o.r.timer = None;
        println!("{n:8} 中位 {:5.2} ms　最慢一成 {:5.2} ms　CPU 準備 {cpu:4.2} ms　GPU {:5.2} ms：{}", v[30], v[54], sum.iter().map(|x| x.1).sum::<f32>(), sum.iter().map(|x| format!("{} {:.2}", x.0, x.1)).collect::<Vec<_>>().join("、")); }
}
/// 自動遊玩並把聲音寫成 WAV，同時印出每秒音量
fn wav(path: &str, secs: usize, seed: u64) {
    let mut g = Game::new(seed); let mut a = Auto::new(seed, Style::Good); let mut s = audio::Synth::new(48000.0); let mut all = vec![0f32; secs * 96000]; let dt = 1.0 / 60.0;
    for (k, c) in all.chunks_mut(1600).enumerate() { let i = a.drive(&g, dt); g.update(dt, &i); s.feed(&g, dt); s.fill(c); if (k + 1) % 60 == 0 { let _ = k; } }
    let db: Vec<String> = all.chunks(96000).map(|c| format!("{:.0}", 10.0 * (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).log10())).collect(); println!("每秒音量 dB：{}　峰值 {:.2}　NaN {}", db.join(" "), all.iter().fold(0f32, |m, x| m.max(x.abs())), all.iter().any(|x| x.is_nan()));
    wav_write(path, &all);
}
fn wav_write(path: &str, all: &[f32]) {
    let mut o = Vec::with_capacity(all.len() * 2 + 44); let n = all.len() as u32 * 2; o.extend(b"RIFF"); o.extend((36 + n).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes()); o.extend([1, 0, 2, 0]); o.extend(48000u32.to_le_bytes()); o.extend(192000u32.to_le_bytes()); o.extend([4, 0, 16, 0]); o.extend(b"data"); o.extend(n.to_le_bytes()); for x in all { o.extend(((x * 32000.0) as i16).to_le_bytes()); } std::fs::write(path, o).unwrap();
}

struct Win { window: Arc<Window>, surface: wgpu::Surface<'static>, cfg: wgpu::SurfaceConfiguration, r: Renderer }
struct App { win: Option<Win>, g: Game, inp: Input, last: Instant, quit_after: f32, t: f32, keys: [bool; 8], auto: Option<Auto>, grab: bool, snd: Option<(cpal::Stream, Arc<std::sync::Mutex<audio::Synth>>)> }
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let window = Arc::new(el.create_window(Window::default_attributes().with_title("路亞").with_inner_size(winit::dpi::LogicalSize::new(1600.0, 900.0))).unwrap());
        let inst = wgpu::Instance::default(); let surface = inst.create_surface(window.clone()).unwrap(); let (a, d, q) = pollster::block_on(bass::device(&inst, Some(&surface)));
        let s = window.inner_size(); let mut cfg = surface.get_default_config(&a, s.width.max(1), s.height.max(1)).expect("surface unsupported");
        if let Some(f) = surface.get_capabilities(&a).formats.iter().find(|f| matches!(f, wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb)) { cfg.format = *f; }
        surface.configure(&d, &cfg); println!("window adapter={}", a.get_info().name);
        let mut r = Renderer::new(d, q, cfg.format, cfg.width, cfg.height); r.auto = Renderer::env_quality().is_none(); self.win = Some(Win { r, window, surface, cfg }); self.last = Instant::now();
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, e: DeviceEvent) { if let DeviceEvent::MouseMotion { delta } = e { if self.grab { self.inp.look += bass::math::vec2(delta.0 as f32, -delta.1 as f32) * 0.0016; } } }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let Some(w) = &mut self.win else { return };
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => { w.cfg.width = s.width.max(1); w.cfg.height = s.height.max(1); w.surface.configure(&w.r.dev, &w.cfg); w.r.resize(w.cfg.width, w.cfg.height); }
            WindowEvent::MouseInput { state, button, .. } => { let d = state.is_pressed(); if d && !self.grab { self.grab = true; let _ = w.window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| w.window.set_cursor_grab(CursorGrabMode::Confined)); w.window.set_cursor_visible(false); } match button { MouseButton::Left => self.inp.main = d, MouseButton::Right => self.inp.twitch = d, _ => {} } }
            WindowEvent::MouseWheel { delta, .. } => { self.inp.drag += match delta { MouseScrollDelta::LineDelta(_, y) => y, MouseScrollDelta::PixelDelta(p) => p.y as f32 * 0.02 } }
            WindowEvent::KeyboardInput { event, .. } => { let d = event.state.is_pressed(); if let PhysicalKey::Code(k) = event.physical_key { match k {
                KeyCode::KeyW | KeyCode::ArrowUp => self.keys[0] = d, KeyCode::KeyS | KeyCode::ArrowDown => self.keys[1] = d, KeyCode::KeyA | KeyCode::ArrowLeft => self.keys[2] = d, KeyCode::KeyD | KeyCode::ArrowRight => self.keys[3] = d, KeyCode::Space => self.inp.twitch = d,
                KeyCode::KeyE if d => self.inp.drag += 1.0, KeyCode::KeyQ if d => self.inp.drag -= 1.0, KeyCode::KeyC if d && !event.repeat => self.inp.cam = true, KeyCode::Tab if d && !event.repeat => self.inp.lure = true, KeyCode::KeyH if d && !event.repeat => self.inp.help = true, KeyCode::F5 if d => w.r.reload(),
                KeyCode::Escape if d => { self.grab = false; let _ = w.window.set_cursor_grab(CursorGrabMode::None); w.window.set_cursor_visible(true); } _ => {} } } }
            WindowEvent::RedrawRequested => {
                let dt = self.last.elapsed().as_secs_f32(); self.last = Instant::now(); self.t += dt;
                let b = |k: bool| k as i32 as f32; self.inp.rod = bass::math::vec2(b(self.keys[3]) - b(self.keys[2]), b(self.keys[0]) - b(self.keys[1]));
                let i = if let Some(a) = &mut self.auto { a.drive(&self.g, dt) } else { self.inp }; self.g.update(dt, &i); if let Some((_, s)) = &self.snd { if let Ok(mut s) = s.lock() { s.feed(&self.g, dt.min(0.1)); } } self.inp.look = Default::default(); self.inp.drag = 0.0; self.inp.cam = false; self.inp.lure = false; self.inp.help = false;
                use wgpu::CurrentSurfaceTexture::*;
                match w.surface.get_current_texture() { Success(t) | Suboptimal(t) => { let v = t.texture.create_view(&Default::default()); let mut e = w.r.dev.create_command_encoder(&Default::default()); w.r.render(&self.g, &mut e, &v, dt, false); w.r.q.submit([e.finish()]); w.r.q.present(t); } _ => w.surface.configure(&w.r.dev, &w.cfg) }
                if self.quit_after > 0.0 && self.t > self.quit_after { println!("{} 格，平均 {:.1} fps，畫質 {}", w.r.frame, w.r.frame as f32 / self.t, w.r.quality); el.exit(); }
                w.window.request_redraw();
            }
            _ => {}
        }
    }
}

fn main() {
    env_logger::init(); let a: Vec<String> = std::env::args().skip(1).collect();
    let s = |i: usize| a.get(i).map(String::as_str); let n = |i: usize, d: u32| s(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    match s(0) {
        Some("--shot") => { let (w, h) = (n(2, 1920), n(3, 1080)); let (g, _) = shots::setup("lake", 1); let mut o = Off::new(w, h); o.r.hud.off = true; o.r.still = true; for _ in 0..24 { o.draw(&g); } let px = o.read(); save(&a[1], &px, w, h); }
        Some("--scenes") => { let v = match s(1) { None | Some("all") => shots::NAMES.iter().map(|x| x.to_string()).collect(), Some(x) => x.split(',').map(String::from).collect() }; scenes(v, s(2).unwrap_or("out/s"), n(3, 1920), n(4, 1080), n(5, 1) as u64) }
        Some("--watch") => watch(s(1).unwrap(), n(2, 5) as u64, s(3).unwrap_or("good"), s(4).and_then(|x| x.parse().ok()).unwrap_or(0.0), s(5).and_then(|x| x.parse().ok()).unwrap_or(60.0), n(6, 60) as usize, n(7, 960), n(8, 540)),
        Some("--seq") => seq(s(1).unwrap(), s(2).unwrap(), n(3, 16) as usize, n(4, 3) as usize, n(5, 960), n(6, 540), n(7, 1) as u64),
        Some("--bake-fish") => { let t = Instant::now(); bass::gfx::bake::run("assets"); println!("{:.1}s", t.elapsed().as_secs_f32()); }
        Some("--perf") => perf(n(1, 2560), n(2, 1440), n(3, 1) as u64),
        Some("--coach") => coach(s(1).unwrap_or("out/coach"), n(2, 1) as u64, s(3) == Some("touch"), n(4, 1280), n(5, 720)),
        Some("--wav") => wav(s(1).unwrap(), n(2, 40) as usize, n(3, 1) as u64),
        Some("--demo") => demo(s(1).unwrap_or("out/demo.mp4"), n(2, 9) as u64, s(3).unwrap_or(DEMO), n(4, 1920), n(5, 1080), s(6) == Some("hud")),
        Some("--play") => play_many(s(1).unwrap_or("1"), s(2).unwrap_or("good"), n(3, 120) as f32),
        Some(x) if x.starts_with('-') => { eprintln!("不認得的參數 {x}；可用：--shot --scenes --seq --watch --perf --wav --demo --play --bake-fish，不加參數就開遊戲視窗"); std::process::exit(2); }
        _ => { let el = event_loop(); let q = std::env::var("BASS_SECS").ok().and_then(|x| x.parse().ok()).unwrap_or(0.0); let auto = std::env::var("BASS_AUTO").is_ok().then(|| Auto::new(1, Style::Good));
            el.run_app(&mut App { win: None, g: { let mut g = Game::new(1); if auto.is_none() { g.coach.start(0); } g }, inp: Input::default(), last: Instant::now(), quit_after: q, t: 0.0, keys: [false; 8], auto, grab: false, snd: sound() }).unwrap(); }
    }
}
