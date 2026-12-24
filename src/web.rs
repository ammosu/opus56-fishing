//! 網頁版入口：畫布、滑鼠鍵盤觸控、每格更新。
use crate::{audio::Synth, game::*, gfx::*, math::*};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, prelude::*};
use wgpu::TextureFormat as TF;

struct App { canvas: web_sys::HtmlCanvasElement, surface: wgpu::Surface<'static>, cfg: wgpu::SurfaceConfiguration, view: TF, r: Renderer, g: Game, inp: Input, keys: [bool; 4], pad0: [bool; 4], auto: Option<Auto>, last: f64, touch: bool, drag_id: Option<i32>, at: (f32, f32), tap: f64, snd: Option<(web_sys::AudioContext, Rc<RefCell<Synth>>)> }
impl App {
    fn frame(&mut self, now: f64) -> bool {
        let dt = if self.last == 0.0 { 1.0 / 60.0 } else { ((now - self.last) / 1000.0) as f32 }; self.last = now;
        let (w, h) = (self.canvas.width().max(8), self.canvas.height().max(8));
        if (w, h) != (self.cfg.width, self.cfg.height) { self.cfg.width = w; self.cfg.height = h; self.surface.configure(&self.r.dev, &self.cfg); self.r.resize(w, h); }
        let b = |k: bool| k as i32 as f32; if !self.touch { self.inp.rod = vec2(b(self.keys[3]) - b(self.keys[2]), b(self.keys[0]) - b(self.keys[1])); }
        let pad = self.pad(dt);
        let i = if let Some(a) = &mut self.auto { a.drive(&self.g, dt) } else { pad.unwrap_or(self.inp) }; self.g.update(dt, &i); if let Some((_, s)) = &self.snd { s.borrow_mut().feed(&self.g, dt.min(0.1)); }
        self.inp.look = Vec2::ZERO; self.inp.drag = 0.0; self.inp.cam = false; self.inp.lure = false; self.inp.help = false; if std::mem::take(&mut self.g.coach.learned) { remember(); } if self.touch { self.inp.twitch = false; }
        use wgpu::CurrentSurfaceTexture::*;
        match self.surface.get_current_texture() {
            Success(t) | Suboptimal(t) => { let v = t.texture.create_view(&wgpu::TextureViewDescriptor { format: Some(self.view), ..Default::default() }); let mut e = self.r.dev.create_command_encoder(&Default::default()); self.r.render(&self.g, &mut e, &v, dt, self.touch); self.r.q.submit([e.finish()]); self.r.q.present(t); true }
            _ => { self.surface.configure(&self.r.dev, &self.cfg); false }
        }
    }
    /// 手把（標準配置）：RT 或 A 蓄力收線、RB 或 X 抽竿揚竿、左搖桿帶竿、右搖桿看、十字上下調拖曳、Y 鏡頭、B 換餌。沒碰手把時回傳 None，照用滑鼠鍵盤
    fn pad(&mut self, dt: f32) -> Option<Input> {
        let l = web_sys::window()?.navigator().get_gamepads().ok()?; let p: web_sys::Gamepad = l.iter().find_map(|p| p.dyn_into().ok())?;
        let ax = |i: u32| { let v = p.axes().get(i).as_f64().unwrap_or(0.0) as f32; if v.abs() < 0.14 { 0.0 } else { (v - 0.14 * v.signum()) / 0.86 } };
        let bt = |i: u32| p.buttons().get(i).dyn_into::<web_sys::GamepadButton>().is_ok_and(|b| b.pressed() || b.value() > 0.35);
        let now = [bt(3), bt(1), bt(12), bt(13)]; let was = std::mem::replace(&mut self.pad0, now); let hit = |k: usize| now[k] && !was[k];
        let mut i = self.inp; i.main |= bt(7) || bt(0); i.twitch |= bt(5) || bt(2); let r = vec2(ax(0), -ax(1)); if r != Vec2::ZERO { i.rod = r; } i.look += vec2(ax(2), -ax(3)) * 1.6 * dt; i.cam |= hit(0); i.lure |= hit(1); i.drag += hit(2) as i32 as f32 - hit(3) as i32 as f32; Some(i)
    }
    fn key(&mut self, code: &str, d: bool, rep: bool) -> bool {
        match code { "KeyW" | "ArrowUp" => self.keys[0] = d, "KeyS" | "ArrowDown" => self.keys[1] = d, "KeyA" | "ArrowLeft" => self.keys[2] = d, "KeyD" | "ArrowRight" => self.keys[3] = d, "Space" => self.inp.twitch = d,
            "KeyE" if d => self.inp.drag += 1.0, "KeyQ" if d => self.inp.drag -= 1.0, "KeyC" if d && !rep => self.inp.cam = true, "Tab" if d && !rep => self.inp.lure = true, "KeyH" if d && !rep => self.inp.help = true, _ => return false } true
    }
}
/// 學過就記在瀏覽器裡，下次不再自動出現；按 H 可以重看，網址加 ?guide=1 也會重新開始
fn store() -> Option<web_sys::Storage> { web_sys::window()?.local_storage().ok()? }
fn remember() { if let Some(s) = store() { let _ = s.set_item("bass_guide", "done"); } }
/// 瀏覽器要有使用者動作才准出聲，所以第一次點擊時才建立
fn sound() -> Option<(web_sys::AudioContext, Rc<RefCell<Synth>>)> {
    let c = web_sys::AudioContext::new().ok()?; let s = Rc::new(RefCell::new(Synth::new(c.sample_rate()))); let s2 = s.clone();
    let n = c.create_script_processor_with_buffer_size_and_number_of_input_channels_and_number_of_output_channels(1024, 0, 2).ok()?; let (mut b, mut l, mut r) = (vec![0f32; 2048], vec![0f32; 1024], vec![0f32; 1024]);
    let f = Closure::<dyn FnMut(web_sys::AudioProcessingEvent)>::new(move |e: web_sys::AudioProcessingEvent| { s2.borrow_mut().fill(&mut b); for (i, x) in b.chunks(2).enumerate() { l[i] = x[0]; r[i] = x[1]; } if let Ok(o) = e.output_buffer() { let _ = o.copy_to_channel(&l, 0); let _ = o.copy_to_channel(&r, 1); } });
    n.set_onaudioprocess(Some(f.as_ref().unchecked_ref())); f.forget(); n.connect_with_audio_node(&c.destination()).ok()?; std::mem::forget(n); Some((c, s))
}
fn on<E: JsCast + 'static>(t: &web_sys::EventTarget, name: &str, app: &Rc<RefCell<App>>, mut f: impl FnMut(&mut App, E) + 'static) {
    let a = app.clone(); let c = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| { if let (Ok(mut a), Ok(e)) = (a.try_borrow_mut(), e.dyn_into::<E>()) { f(&mut a, e); } });
    let _ = t.add_event_listener_with_callback(name, c.as_ref().unchecked_ref()); c.forget();
}

#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement) -> String {
    console_error_panic_hook::set_once(); let _ = console_log::init_with_level(log::Level::Warn);
    let win = web_sys::window().unwrap(); let query = win.location().search().unwrap_or_default();
    let (w, h) = (canvas.width().max(8), canvas.height().max(8)); let inst = wgpu::Instance::default();
    let surface = inst.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())).unwrap(); let (a, d, q) = crate::device(&inst, Some(&surface)).await;
    // 瀏覽器的畫布格式不帶 sRGB，改用 sRGB 檢視寫入，色調才和原生版一致
    let mut cfg = surface.get_default_config(&a, w, h).expect("surface unsupported"); let view = match cfg.format { TF::Bgra8Unorm => TF::Bgra8UnormSrgb, TF::Rgba8Unorm => TF::Rgba8UnormSrgb, f => f }; if view != cfg.format { cfg.view_formats.push(view); }
    surface.configure(&d, &cfg); let backend = a.get_info().backend;
    let auto = query.contains("auto").then(|| Auto::new(1, Style::Good));
    // 畫質：網址 ?q=0、1、2 指定；沒指定就自動，觸控裝置從中畫質開始，太慢會再往下降
    let mut r = Renderer::new(d, q, view, w, h); let pick = query.split(['?', '&']).find_map(|s| s.strip_prefix("q=")?.parse::<u8>().ok()); r.auto = pick.is_none(); r.set_quality(pick.unwrap_or(if win.navigator().max_touch_points() > 0 { 1 } else { 2 }).min(2));
    let app = Rc::new(RefCell::new(App { r, canvas: canvas.clone(), surface, cfg, view, g: Game::new(1), inp: Input::default(), keys: [false; 4], pad0: [false; 4], auto, last: 0.0, touch: false, drag_id: None, at: (0.0, 0.0), tap: 0.0, snd: None }));
    { let mut a = app.borrow_mut(); a.touch = win.match_media("(pointer: coarse)").ok().flatten().is_some_and(|m| m.matches());
        let seen = store().and_then(|s| s.get_item("bass_guide").ok().flatten()).is_some(); if a.auto.is_none() && (!seen || query.contains("guide")) { a.g.coach.start(0); } }
    let ok = app.borrow_mut().frame(0.0);
    on(&canvas, "pointerdown", &app, |a, e: web_sys::PointerEvent| { e.prevent_default(); a.touch = e.pointer_type() == "touch"; if a.snd.is_none() { a.snd = sound(); }
        if a.touch { let k = a.canvas.width() as f32 / a.canvas.client_width().max(1) as f32; let (x, y) = (e.client_x() as f32 * k, e.client_y() as f32 * k);
            if let Some(b) = crate::hud::Hud::buttons(&a.g, a.canvas.width() as f32, a.canvas.height() as f32).into_iter().find(|b| vec2(x - b.1, y - b.2).length() < b.3) { match b.0 { "鏡頭" => a.inp.cam = true, "換餌" => a.inp.lure = true, "略過" | "教學" => a.inp.help = true, "-" => a.inp.drag -= 1.0, _ => a.inp.drag += 1.0 } return; }
            if a.g.hooked_fish().is_some_and(|f| f.mind.mood == crate::sim::brain::Mood::Bitten) { a.inp.twitch = true; } // 咬住時點一下就揚竿
            // 右半邊按住＝蓄力／收線，連點兩下＝抽竿；左半邊拖曳＝轉視角與帶竿
            if (e.client_x() as f32) < a.canvas.client_width() as f32 * 0.45 { a.drag_id = Some(e.pointer_id()); a.at = (e.client_x() as f32, e.client_y() as f32); } else { if e.time_stamp() - a.tap < 320.0 { a.inp.twitch = true; } a.tap = e.time_stamp(); a.inp.main = true; }
        } else { a.canvas.request_pointer_lock(); match e.button() { 0 => a.inp.main = true, 2 => a.inp.twitch = true, _ => {} } } });
    for n in ["pointerup", "pointercancel"] { on(&win, n, &app, |a, e: web_sys::PointerEvent| { if a.drag_id == Some(e.pointer_id()) { a.drag_id = None; a.inp.rod = Vec2::ZERO; } else if e.button() == 2 { a.inp.twitch = false; } else { a.inp.main = false; } }); }
    on(&win, "pointermove", &app, |a, e: web_sys::PointerEvent| { if a.drag_id == Some(e.pointer_id()) { let p = (e.client_x() as f32, e.client_y() as f32); let d = vec2(p.0 - a.at.0, a.at.1 - p.1); a.at = p; a.inp.look += d * 0.004; a.inp.rod = (a.inp.rod + d * 0.012).clamp(Vec2::splat(-1.0), Vec2::ONE); } else if !a.touch && web_sys::window().and_then(|w| w.document()).and_then(|d| d.pointer_lock_element()).is_some() { a.inp.look += vec2(e.movement_x() as f32, -e.movement_y() as f32) * 0.0016; } });
    on(&canvas, "wheel", &app, |a, e: web_sys::WheelEvent| { e.prevent_default(); a.inp.drag -= e.delta_y().signum() as f32; });
    on(&canvas, "contextmenu", &app, |_, e: web_sys::MouseEvent| e.prevent_default());
    on(&win, "keydown", &app, |a, e: web_sys::KeyboardEvent| { if a.key(&e.code(), true, e.repeat()) { e.prevent_default(); } });
    on(&win, "keyup", &app, |a, e: web_sys::KeyboardEvent| { a.key(&e.code(), false, false); });
    // 每格更新
    let f: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None)); let f2 = f.clone();
    let raf = |c: &Closure<dyn FnMut(f64)>| { let _ = web_sys::window().unwrap().request_animation_frame(c.as_ref().unchecked_ref()); };
    *f.borrow_mut() = Some(Closure::new(move |t: f64| { app.borrow_mut().frame(t); if let Some(c) = f2.borrow().as_ref() { raf(c); } })); raf(f.borrow().as_ref().unwrap());
    format!("present={ok} backend={backend:?}")
}
