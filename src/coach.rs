//! 新手導覽：一次只給一個動作，做到了才往下走。只看遊戲狀態與玩家輸入，不改物理；
//! 第一條魚例外：時間會放慢（`slow`）讓人來得及做，魚也比較好騙、不會脫鉤（`World::gentle`）。釣到之後就恢復正常。
use crate::{game::*, sim::brain::Mood};

/// 要玩家做的動作；圖示與測試用的學生都看它
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Hold, Free, Tug, Wait, Down, Loosen, Keys }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cue { pub act: Act, pub text: &'static str, /// 0～1 的進度條，負值不畫
    pub prog: f32, /// 做了幾下、總共幾下
    pub pips: (u8, u8), /// 緊急：放大並閃動
    pub hot: bool }
impl Cue { const fn new(act: Act, text: &'static str) -> Self { Cue { act, text, prog: -1.0, pips: (0, 0), hot: false } } }

pub const STAGES: [&str; 5] = ["拋竿", "誘魚", "揚竿", "搏魚", "放流"];

#[derive(Clone, Debug, Default)]
pub struct Coach {
    pub on: bool, /// 剛學完，前端要記下來，下次不再自動出現
    pub learned: bool,
    pub stage: usize, pub cue: Option<Cue>, /// 這個提示出現多久
    pub cue_t: f32,
    /// 時間倍率：關鍵動作第一次出現時放慢，做對了就恢復
    pub slow: f32, seen: u8, obey: f32, called: f32,
    step: u8, tugs: u8, reel: f32, still: f32, idle: f32, slack: f32, held: bool, outro: f32, caught: u32,
}
impl Coach {
    pub fn start(&mut self, g_count: u32) { *self = Coach { on: true, caught: g_count, slow: 1.0, ..Default::default() }; }
    pub fn stop(&mut self) { self.on = false; self.cue = None; self.learned = true; }
    pub fn update(&mut self, g: &Game, inp: &Input, dt: f32) {
        if !self.on { return; }
        let tug = inp.twitch && !self.held; self.held = inp.twitch;
        let want = self.pick(g, inp, tug, dt); self.cue_t += dt;
        // 一般提示至少停 0.6 秒，不跟著張力抖動；緊急的立刻換
        let same = match (&self.cue, &want) { (Some(a), Some(b)) => a.text == b.text, (None, None) => true, _ => false };
        self.slow = 1.0; if let Some(c) = self.cue { self.slow = self.pace(&c, g, inp, dt); }
        if same { self.cue = want; } else if self.cue.is_none() || self.cue_t > 0.6 || want.is_some_and(|c| c.hot) || g.phase != Phase::Fight || self.cue.is_some_and(|c| c.act == Act::Tug) { self.cue = want; self.cue_t = 0.0; }
    }
    /// 還在教第一條魚嗎
    pub fn first(&self, count: u32) -> bool { self.on && count == self.caught }
    /// 教到誘魚後，叫一條最近的魚來看餌；沒咬成就隔幾秒再叫一次
    pub fn calls(&mut self, g_count: u32, dt: f32) -> bool { if !self.first(g_count) || self.stage != 1 || self.step < 2 { return false; } self.called -= dt; if self.called <= 0.0 { self.called = 4.0; true } else { false } }
    fn pace(&mut self, c: &Cue, g: &Game, inp: &Input, dt: f32) -> f32 {
        if !self.first(g.count) { return 1.0; }
        if self.stage == 2 { return 0.22; } // 咬餌：等到揚竿為止
        if g.phase != Phase::Fight { return 1.0; }
        let (bit, did) = match c.act { Act::Hold => (1, inp.main), Act::Free => (2, !inp.main), Act::Down => (4, inp.rod.y < -0.3), Act::Loosen => (8, inp.drag < 0.0), _ => return 1.0 };
        if self.seen & bit != 0 { return 1.0; }
        if self.cue_t < 0.05 { self.obey = 0.0; } if did && self.cue_t > 0.35 { self.obey += dt; }
        if self.obey > 0.5 || self.cue_t > 5.0 { self.seen |= bit; self.obey = 0.0; } 0.30
    }
    fn pick(&mut self, g: &Game, inp: &Input, tug: bool, dt: f32) -> Option<Cue> {
        let tk = &g.w.tk; let fish = g.hooked_fish();
        match g.phase {
            Phase::Ready if g.count > self.caught => { // 釣到第一條了：最後只提一次換餌與鏡頭
                self.stage = 5; if g.t < 2.4 { return None; } self.outro += dt; if self.outro > 6.0 { self.stop(); return None; } Some(Cue::new(Act::Keys, "換餌")) }
            Phase::Ready => { self.stage = 0; (g.t > 0.6).then_some(Cue::new(Act::Hold, "按住蓄力")) }
            Phase::Charge => { self.stage = 0; Some(if g.power < 0.55 { Cue::new(Act::Hold, "按住蓄力") } else { Cue { hot: true, ..Cue::new(Act::Free, "放開") } }) }
            Phase::Swing | Phase::Flight => None,
            Phase::Fishing if fish.is_some_and(|f| f.mind.mood == Mood::Bitten) => { self.stage = 2; self.step = 3; self.idle = 0.0; Some(Cue { hot: true, ..Cue::new(Act::Tug, "魚咬了！揚竿") }) }
            Phase::Fishing => { self.stage = 1; self.lure(g, inp, tug, dt) }
            Phase::Fight => {
                self.stage = 3; let f = fish?; self.slack = if tk.tension < 2.5 { self.slack + dt } else { 0.0 };
                if matches!(f.mind.mood, Mood::Jump | Mood::Air) { Some(Cue { hot: true, ..Cue::new(Act::Down, "魚跳了！壓低竿子") }) }
                else if tk.drag_set > 24.0 { Some(Cue { hot: tk.tension > tk.strength * 0.6, ..Cue::new(Act::Loosen, "放鬆拖曳") }) }
                else if tk.tension > tk.drag_set * 0.96 && matches!(f.mind.mood, Mood::Run | Mood::Dive) { Some(Cue::new(Act::Free, "魚在衝，先放手")) }
                else if self.slack > 0.6 { Some(Cue::new(Act::Hold, "線鬆了，快收")) }
                else { Some(Cue::new(Act::Hold, "按住收線")) }
            }
            Phase::Scoop => { self.stage = 3; None }
            Phase::Hold => { self.stage = 4; (g.t > 2.0).then_some(Cue::new(Act::Hold, "放流")) }
            Phase::Release | Phase::Lost => None,
        }
    }
    /// 誘魚：抽兩下 → 收一段線 → 停一下，之後照節奏自己來
    fn lure(&mut self, g: &Game, inp: &Input, tug: bool, dt: f32) -> Option<Cue> {
        if g.t < 0.7 { return None; } // 等餌落定
        let near = g.w.fish.iter().any(|f| matches!(f.mind.mood, Mood::Notice | Mood::Follow | Mood::Hesitate | Mood::Strike) && f.b.p[0].distance(g.w.tk.lure_mid()) < 3.0);
        self.still = if inp.main || inp.twitch { 0.0 } else { self.still + dt };
        match self.step {
            0 => { if tug { self.tugs += 1; } if self.tugs >= 2 { self.step = 1; } Some(Cue { pips: (self.tugs, 2), ..Cue::new(Act::Tug, "抽竿") }) }
            1 => { if inp.main { self.reel += dt; } if self.reel > 0.9 { self.step = 2; self.still = 0.0; } Some(Cue { prog: (self.reel / 0.9).min(1.0), ..Cue::new(Act::Hold, "按住收線") }) }
            2 => { if self.still > 1.5 { self.step = 3; self.idle = 0.0; } Some(Cue { prog: (self.still / 1.5).min(1.0), ..Cue::new(Act::Wait, "停一下，等魚靠近") }) }
            _ => { // 沒動作一陣子就再抽一下；剛抽完就等
                if tug { self.idle = 0.0; } self.idle += dt;
                if self.idle < 1.8 { Some(Cue::new(Act::Wait, if near { "有魚跟來了" } else { "停一下" })) } else { Some(Cue::new(Act::Tug, "再抽一下")) }
            }
        }
    }
}
