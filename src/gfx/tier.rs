//! 自動畫質：太慢就降一級，但要真的變快才留下。瓶頸在 CPU（或別的程式搶資源）時，降了也沒用，就退回原來的畫質。

const LIMIT: f32 = 0.0215;

/// `n`、`s`＝換畫質後過了幾格、幾秒，`big`＝連續幾格超過 0.25 秒，`from`＝試降之前的畫質與每格秒數，`hold`＝還要等幾格才能再試
#[derive(Default)]
pub struct Tier { slow: f32, n: u32, s: f32, big: u32, from: Option<(u8, f32)>, hold: u32 }

impl Tier {
    /// 餵進這一格的秒數與目前畫質，回傳接下來該用的畫質
    pub fn step(&mut self, dt: f32, q: u8) -> u8 {
        if dt > 0.25 { self.big += 1; if self.big < 4 { return q; } } else { self.big = 0; } // 切到別的分頁再回來只有一格特別久，不算；一直這麼久就是真的慢
        let dt = dt.min(0.25); if self.n == 0 { self.s = 0.0; } self.n += 1; self.s += dt; self.hold = self.hold.saturating_sub(1);
        // 很慢的機器每秒只有幾格，光數格數要等十幾秒才降；所以格數或秒數夠了就判斷
        if self.n < 30 && (self.s < 1.0 || self.n < 5) { self.slow = dt; return q; } // 剛換畫質要重建貼圖，不準
        self.slow += (dt - self.slow) * (dt * 1.2).clamp(0.04, 0.25); if self.n < 120 && (self.s < 2.2 || self.n < 10) { return q; }
        if let Some((q0, was)) = self.from {
            if self.slow < was * 0.92 { self.from = None; }
            else if q > 0 { self.n = 0; return q - 1; } // 垂直同步會把時間卡在整數倍，再降一級才看得出差別
            else { self.from = None; self.hold = 3600; self.n = 0; return q0; }
        }
        if q > 0 && self.hold == 0 && self.slow > LIMIT { self.from = Some((q, self.slow)); self.n = 0; return q - 1; }
        q
    }
}
