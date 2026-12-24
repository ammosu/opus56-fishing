//! 極簡介面：線張力、出線長度、拖曳力。文字用預烘字圖。
use crate::{coach::*, game::*, math::*};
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
        let u = (h / 1080.0).max(0.55); let mut v = vec![("鏡頭", w - 90.0 * u, 80.0 * u, 80.0 * u), (if g.coach.on { "略過" } else { "教學" }, w - 90.0 * u, 210.0 * u, 60.0 * u)]; if g.phase == Phase::Ready { v.push(("換餌", 90.0 * u, 80.0 * u, 80.0 * u)); }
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
        if g.coach.on { self.coach(g, w, h, u, touch); }
        else if g.phase == Phase::Hold && self.help_t > 3.0 { self.cue(&Cue { act: Act::Hold, text: "放流", prog: -1.0, pips: (0, 0), hot: false }, self.help_t - 3.0, g.time, w, h * 0.83, u, touch); }
    }
    /// 新手導覽：上方一排進度，下方一次一個動作
    fn coach(&mut self, g: &Game, w: f32, h: f32, u: f32, touch: bool) {
        let c = &g.coach; let ink = |a: f32| [0.96, 0.95, 0.92, a]; let s = 25.0 * u; let gap = 46.0 * u;
        let tw: f32 = STAGES.iter().map(|t| self.width(t, s)).sum::<f32>() + gap * 4.0; let mut x = w * 0.5 - tw * 0.5; let y = 34.0 * u;
        self.pill(x - 26.0 * u, y - 8.0 * u, tw + 52.0 * u, 52.0 * u, 0.46);
        for (k, t) in STAGES.iter().enumerate() { let tw = self.width(t, s); let now = k == c.stage; self.text(x, y - 1.0 * u, s, t, if now { [1.0, 0.80, 0.42, 1.0] } else { ink(if k < c.stage { 0.80 } else { 0.55 }) });
            if k <= c.stage { self.rect(x, y + 35.0 * u, tw, 2.5 * u, if now { [1.0, 0.80, 0.42, 1.0] } else { ink(0.55) }); }
            if k < 4 { self.rect(x + tw + 12.0 * u, y + 17.0 * u, gap - 24.0 * u, 2.0 * u, ink(if k < c.stage { 0.55 } else { 0.22 })); } x += tw + gap; }
        if let Some(q) = c.cue { let y = if matches!(g.phase, Phase::Fishing | Phase::Fight | Phase::Charge) { 0.80 } else { 0.84 }; if q.act == Act::Keys { self.outro(w, h * 0.84, u, touch, c.cue_t); } else { self.cue(&q, c.cue_t, g.time, w, h * y, u, touch); } }
        if !touch { let (s, t) = (21.0 * u, "略過教學"); let tw = self.width(t, s); let x = w - 34.0 * u - tw; self.text(x, h - 52.0 * u, s, t, ink(0.55)); self.key("H", x - 46.0 * u, h - 58.0 * u, 36.0 * u, 0.6); }
    }
    /// 半透明的膠囊底；左右兩個半圓是字圖裡的圖形
    fn pill(&mut self, x: f32, y: f32, w: f32, h: f32, a: f32) {
        let c = [0.02, 0.03, 0.035, a]; let r = h * 0.5; self.icon(PILL_L, x, y, h, c); self.icon(PILL_R, x + w - r, y, h, c); self.rect(x + r, y, w - h, h, c);
    }
    fn icon(&mut self, ch: char, x: f32, y: f32, h: f32, c: [f32; 4]) -> f32 { let Some(&g) = self.g.get(&ch) else { return 0.0 }; let k = h / g.h; self.quad(x, y, g.w * k, h, [g.x / self.tw, g.y / self.th, (g.x + g.w) / self.tw, (g.y + g.h) / self.th], c); g.w * k }
    /// 鍵帽：外框加一個字；回傳寬度
    fn key(&mut self, t: &str, x: f32, y: f32, h: f32, a: f32) -> f32 {
        let c = [0.96, 0.95, 0.92, a]; let kw = self.icon(if t.chars().count() > 1 { KEY_WIDE } else { KEY }, x, y, h, c); let s = h * 0.52; let tw = self.width(t, s); self.text(x + (kw - tw) * 0.5, y + h * 0.5 - s * 0.74, s, t, c); kw
    }
    fn cue(&mut self, q: &Cue, t: f32, time: f32, w: f32, cy: f32, u: f32, touch: bool) {
        // 觸控的抽竿是連點兩下；咬餌時點一下就好
        let text = if touch && q.act == Act::Tug && !q.hot { if q.pips.1 > 0 { "連點兩下抽竿" } else { "再連點兩下" } } else { q.text };
        let beat = 0.5 + 0.5 * (time * if q.hot { 15.0 } else { 5.0 }).sin(); let k = smooth(0.0, 0.18, t); let pop = 1.0 + 0.10 * (1.0 - smooth(0.0, 0.22, t)); let z = u * pop * if q.hot { 1.28 } else { 1.0 };
        let ic = match (q.act, touch) { (Act::Hold, false) => MOUSE_L, (Act::Tug, false) => MOUSE_R, (Act::Free, false) => MOUSE, (Act::Loosen, false) => WHEEL, (Act::Hold | Act::Tug, true) => TAP_R, (Act::Free, true) => TAP, (Act::Down, true) => DRAG_L, (Act::Loosen, true) => TAP, _ => PAUSE };
        let (s, ih) = (36.0 * z, 62.0 * z); let tw = self.width(text, s); let iw = if q.act == Act::Down && !touch { ih } else { self.g.get(&ic).map_or(0.0, |g| g.w * ih / g.h) }; let pw = if q.pips.1 > 0 { 14.0 * z + 24.0 * z * q.pips.1 as f32 } else { 0.0 };
        let full = iw + 18.0 * z + tw + pw; let x = w * 0.5 - full * 0.5; let ph = 88.0 * z;
        self.pill(x - 34.0 * z, cy - ph * 0.5, full + 68.0 * z, ph, 0.42 * k);
        let gold = [1.0, 0.80, 0.42, k]; let c = if q.hot { gold } else { [0.96, 0.95, 0.92, k] }; let press = if matches!(q.act, Act::Hold | Act::Tug | Act::Down) { beat * 3.0 * z } else { 0.0 };
        if q.act == Act::Down && !touch { self.key("S", x, cy - ih * 0.5 + press, ih, k); } else { self.icon(ic, x, cy - ih * 0.5 + press, ih, [c[0], c[1], c[2], k * (0.72 + 0.28 * beat)]); }
        let tx = x + iw + 18.0 * z; self.text(tx, cy - s * 0.74, s, text, c);
        for i in 0..q.pips.1 { let d = 15.0 * z; self.icon(if i < q.pips.0 { DOT } else { RING }, tx + tw + 14.0 * z + 24.0 * z * i as f32, cy - d * 0.5, d, gold); }
        if q.prog >= 0.0 { let y = cy + 27.0 * z; self.rect(tx, y, tw, 3.0 * z, [1.0, 1.0, 1.0, 0.22 * k]); self.rect(tx, y, tw * q.prog, 3.0 * z, gold); }
    }
    /// 學完之後只提一次：換餌、換鏡頭、拖曳力
    fn outro(&mut self, w: f32, cy: f32, u: f32, touch: bool, t: f32) {
        let k = smooth(0.0, 0.4, t) * smooth(6.0, 5.4, t); let c = [0.96, 0.95, 0.92, k]; let (s, ih) = (32.0 * u, 52.0 * u);
        if touch { let m = "學會了，再來一條！"; let tw = self.width(m, s); self.pill(w * 0.5 - tw * 0.5 - 34.0 * u, cy - 40.0 * u, tw + 68.0 * u, 80.0 * u, 0.42 * k); self.text(w * 0.5 - tw * 0.5, cy - s * 0.74, s, m, c); return; }
        let items = [("Tab", "換餌"), ("C", "換鏡頭"), ("", "拖曳力")]; let kw = |me: &Self, t: &str| me.g.get(&if t.is_empty() { WHEEL } else if t.len() > 1 { KEY_WIDE } else { KEY }).map_or(0.0, |g| g.w * ih / g.h);
        let full: f32 = items.iter().map(|i| kw(self, i.0) + 14.0 * u + self.width(i.1, s)).sum::<f32>() + 56.0 * u * 2.0; let mut x = w * 0.5 - full * 0.5; self.pill(x - 36.0 * u, cy - 42.0 * u, full + 72.0 * u, 84.0 * u, 0.42 * k);
        for (a, b) in items { let iw = if a.is_empty() { self.icon(WHEEL, x, cy - ih * 0.5, ih, c) } else { self.key(a, x, cy - ih * 0.5, ih, k) }; x += iw + 14.0 * u; self.text(x, cy - s * 0.74, s, b, c); x += self.width(b, s) + 56.0 * u; }
    }
}
// 圖示由 tools/font_atlas.py 畫進字圖，用私用區的字碼
const MOUSE: char = '\u{e000}'; const MOUSE_L: char = '\u{e001}'; const MOUSE_R: char = '\u{e002}'; const WHEEL: char = '\u{e003}'; const KEY: char = '\u{e004}'; const KEY_WIDE: char = '\u{e005}'; const TAP: char = '\u{e006}'; const TAP_R: char = '\u{e007}'; const DRAG_L: char = '\u{e008}'; const PAUSE: char = '\u{e009}'; const DOT: char = '\u{e00a}'; const RING: char = '\u{e00b}'; const PILL_L: char = '\u{e00c}'; const PILL_R: char = '\u{e00d}';
