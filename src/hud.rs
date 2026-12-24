//! 極簡介面：線張力、出線長度、拖曳力。文字用預烘字圖。
use crate::game::*; use crate::math::*;
use bytemuck::{Pod, Zeroable};
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
pub struct HV { pub p: [f32; 2], pub uv: [f32; 2], pub c: [f32; 4] }
#[derive(Clone, Copy)] struct G { x: f32, y: f32, w: f32, h: f32, ox: f32, oy: f32, adv: f32 }
pub struct Hud { g: std::collections::HashMap<char, G>, pub tw: f32, pub th: f32, pub v: Vec<HV>, sw: f32, sh: f32, show_t: f32, help_t: f32, last: Option<Phase>, pub off: bool }
impl Hud {
    pub fn new(tw: f32, th: f32) -> Self {
        let g = include_str!("../assets/font.txt").lines().filter_map(|l| { let n: Vec<f32> = l.split(' ').filter_map(|x| x.parse().ok()).collect(); if n.len() < 8 { return None; } Some((char::from_u32(n[0] as u32)?, G { x: n[1], y: n[2], w: n[3], h: n[4], ox: n[5], oy: n[6], adv: n[7] })) }).collect();
        Hud { g, tw, th, v: vec![], sw: 1.0, sh: 1.0, show_t: 0.0, help_t: 0.0, last: None, off: false }
    }
    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], c: [f32; 4]) {
        let p = |x: f32, y: f32| [x / self.sw * 2.0 - 1.0, 1.0 - y / self.sh * 2.0];
        let (a, b, d, e) = (p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h));
        for (p, uv) in [(a, [uv[0], uv[1]]), (b, [uv[2], uv[1]]), (d, [uv[2], uv[3]]), (a, [uv[0], uv[1]]), (d, [uv[2], uv[3]]), (e, [uv[0], uv[3]])] { self.v.push(HV { p, uv, c }); }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [f32; 4]) { let q = 1.0; let (a, b) = (q / self.tw, q / self.th); self.quad(x, y, w, h, [a, b, a, b], c); }
    pub fn width(&self, t: &str, s: f32) -> f32 { t.chars().filter_map(|c| self.g.get(&c)).map(|g| g.adv * s / 48.0).sum() }
    pub fn text(&mut self, x: f32, y: f32, s: f32, t: &str, c: [f32; 4]) {
        for pass in 0..2 { let (o, col) = if pass == 0 { (s * 0.045, [0.0, 0.0, 0.0, c[3] * 0.45]) } else { (0.0, c) }; let mut px = x;
            for ch in t.chars() { let Some(&g) = self.g.get(&ch) else { continue }; let k = s / 48.0; self.quad(px + g.ox * k + o, y + g.oy * k + o, g.w * k, g.h * k, [g.x / self.tw, g.y / self.th, (g.x + g.w) / self.tw, (g.y + g.h) / self.th], col); px += g.adv * k; } }
    }
    /// 觸控畫面上的按鈕：回傳（標籤、中心 x、中心 y、半徑），畫圖與判斷點擊共用
    pub fn buttons(g: &Game, w: f32, h: f32) -> Vec<(&'static str, f32, f32, f32)> {
        let u = (h / 1080.0).max(0.55); let mut v = vec![("鏡頭", w - 90.0 * u, 80.0 * u, 80.0 * u)]; if g.phase == Phase::Ready { v.push(("換餌", 90.0 * u, 80.0 * u, 80.0 * u)); }
        if matches!(g.phase, Phase::Fishing | Phase::Fight) { v.push(("-", w * 0.5 - 205.0 * u, h - 62.0 * u, 48.0 * u)); v.push(("+", w * 0.5 + 205.0 * u, h - 62.0 * u, 48.0 * u)); } v
    }
    pub fn build(&mut self, g: &Game, w: f32, h: f32, dt: f32, touch: bool) {
        self.v.clear(); self.sw = w; self.sh = h; if self.off { return; }
        let u = (h / 1080.0).max(0.55); let ink = |a: f32| [0.96, 0.95, 0.92, a];
        if self.last != Some(g.phase) { self.last = Some(g.phase); self.help_t = 0.0; } self.help_t += dt;
        let busy = matches!(g.phase, Phase::Fishing | Phase::Fight | Phase::Flight); self.show_t += ((busy as u32 as f32) - self.show_t) * damp(6.0, dt);
        let a = self.show_t;
        if a > 0.02 {
            let tk = &g.w.tk; let (bw, y) = (300.0 * u, h - 74.0 * u); let x = w * 0.5 - bw * 0.5;
            let lim = tk.strength; let t = (tk.tension / lim).min(1.0); let warm = smooth(0.55, 0.9, t);
            self.rect(x, y, bw, 3.0 * u, [1.0, 1.0, 1.0, 0.22 * a]);
            self.rect(x, y - 1.0 * u, bw * t, 5.0 * u, [0.95, lerp(0.92, 0.30, warm), lerp(0.85, 0.16, warm), 0.95 * a]);
            self.rect(x + bw * (tk.drag_set / lim).min(1.0) - 1.0 * u, y - 7.0 * u, 2.0 * u, 17.0 * u, ink(0.8 * a));
            let s = 24.0 * u; let l = format!("{:.1} 公尺", tk.tip().distance(tk.nose)); let d = format!("拖曳 {:.1} 公斤", tk.drag_set / 9.81);
            self.text(x, y + 10.0 * u, s, &l, ink(0.85 * a)); let dw = self.width(&d, s); self.text(x + bw - dw, y + 10.0 * u, s, &d, ink(0.85 * a));
        }
        if g.phase == Phase::Charge { let bw = 220.0 * u; let (x, y) = (w * 0.5 - bw * 0.5, h * 0.72); self.rect(x, y, bw, 3.0 * u, [1.0, 1.0, 1.0, 0.25]); self.rect(x, y - 1.0 * u, bw * g.power, 5.0 * u, ink(0.95)); }
        if let Some((m, t)) = g.msg { let s = 40.0 * u; let mw = self.width(m, s); self.text(w * 0.5 - mw * 0.5, h * 0.735, s, m, ink((t * 3.0).min(1.0))); }
        if let (Phase::Hold, Some(c)) = (g.phase, g.catch) { let k = smooth(0.4, 1.1, g.t); let s = 52.0 * u; let t = format!("{:.1} 公分　{:.2} 公斤", c.len_cm, c.kg); let t = t.replace('　', "   "); let tw = self.width(&t, s); self.text(w * 0.5 - tw * 0.5, h * 0.905, s, &t, ink(k)); }
        if g.fade > 0.0 { let k = smooth(0.0, 1.0, g.fade); self.rect(0.0, 0.0, w, h, [0.0, 0.0, 0.0, k]); }
        if touch { for (t, x, y, _) in Self::buttons(g, w, h) { let s = if t.len() == 1 { 46.0 * u } else { 26.0 * u }; let tw = self.width(t, s); self.text(x - tw * 0.5, y - s * 0.6, s, t, ink(0.75)); } }
        // 說明只在需要時短暫出現
        let tip = match g.phase { Phase::Ready if g.count == 0 && self.help_t > 1.0 => if touch { "按住畫面蓄力，放開拋竿" } else { "按住左鍵蓄力，放開拋竿" }, Phase::Fishing if g.count == 0 && g.hooked_fish().is_some() => if touch { "點右側揚竿" } else { "按右鍵揚竿" }, Phase::Fishing if g.count == 0 && self.help_t < 7.0 && self.help_t > 0.8 => if touch { "右側連點兩下抽竿，按住收線" } else { "右鍵抽竿，按住左鍵收線" }, Phase::Fight if g.count == 0 && self.help_t < 6.0 => if touch { "太緊就放手，跳起來就壓低竿子" } else { "太緊就放開，魚跳就按 S 壓低竿子" }, Phase::Hold if self.help_t > 3.0 => if touch { "點一下放流" } else { "按左鍵放流" }, _ => "" };
        if !tip.is_empty() { let s = 28.0 * u; let tw = self.width(tip, s); let k = smooth(0.0, 0.5, self.help_t - 0.8).min(1.0); self.text(w * 0.5 - tw * 0.5, h * 0.92 - if a > 0.1 { 86.0 * u } else { 0.0 }, s, tip, ink(0.8 * k)); }
    }
}
