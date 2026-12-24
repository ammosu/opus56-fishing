//! 竿尖 → 線 → 餌 → 魚 的整條鏈：距離約束組成三對角系統，直接解（不是疊代逼近），
//! 所以質量差一萬倍也能得到正確的張力。
use crate::math::*;

#[derive(Clone, Copy)]
pub struct Node { pub x: Vec3, /// 順應性：受 1 牛頓時一個時間步內的位移
    pub c: Mat3, /// 解算累積的位移。另外存是為了精度：離原點幾十公尺時 f32 的刻度有幾微米，
    /// 從兩個大座標相減反推速度，會漏掉每 1/960 秒的微小位移，等於憑空多出外力
    pub d: Vec3 }
impl Node { pub fn new(x: Vec3, c: Mat3) -> Self { Node { x, c, d: Vec3::ZERO } } }
#[derive(Clone, Copy)]
pub struct Link { pub rest: f32, /// 彈性順應性（公尺／牛頓）
    pub soft: f32, /// 只能拉不能推
    pub pull_only: bool }

/// 解完後 f[j] 是第 j 段的張力（牛頓，正值為拉）
pub fn solve(n: &mut [Node], l: &[Link], f: &mut [f32], iters: usize) {
    let m = l.len();
    debug_assert!(n.len() == m + 1 && f.len() >= m);
    let mut dir = [Vec3::ZERO; 96]; let mut on = [true; 96];
    let (mut dg, mut up, mut rh) = ([0f32; 96], [0f32; 96], [0f32; 96]);
    for x in f.iter_mut() { *x = 0.0; }
    for _ in 0..iters {
        for j in 0..m {
            let d = n[j + 1].x - n[j].x; let len = d.length();
            dir[j] = if len > 1e-7 { d / len } else { Vec3::Y };
            rh[j] = len - l[j].rest - f[j] * l[j].soft;
            // 幾乎繃直的段先當作有張力，解出負力再放掉：否則張力一次只能傳一段
            on[j] = !l[j].pull_only || rh[j] > -0.04 * l[j].rest || f[j] > 0.0;
        }
        let mut df = [0f32; 96];
        for _pass in 0..8 {
            for j in 0..m {
                let cd = n[j].c * dir[j]; let cu = n[j + 1].c * dir[j];
                dg[j] = dir[j].dot(cd) + dir[j].dot(cu) + l[j].soft;
                up[j] = if j + 1 < m { -dir[j + 1].dot(cu) } else { 0.0 };
            }
            // Thomas 消去
            let (mut cp, mut dp) = ([0f32; 96], [0f32; 96]);
            for j in 0..m {
                let lo = if j > 0 && on[j] && on[j - 1] { up[j - 1] } else { 0.0 };
                let hi = if j + 1 < m && on[j] && on[j + 1] { up[j] } else { 0.0 };
                if !on[j] { cp[j] = 0.0; dp[j] = -f[j]; continue; }
                // 被關掉的鄰段把已累積的力釋放
                let mut r = rh[j];
                if j > 0 && !on[j - 1] { r -= up[j - 1] * -f[j - 1]; }
                if j + 1 < m && !on[j + 1] { r -= up[j] * -f[j + 1]; }
                let q = 1.0 / (dg[j] - lo * if j > 0 { cp[j - 1] } else { 0.0 });
                cp[j] = hi * q;
                dp[j] = (r - lo * if j > 0 && on[j - 1] { dp[j - 1] } else { 0.0 }) * q;
            }
            df[m - 1] = dp[m - 1];
            for j in (0..m - 1).rev() { df[j] = dp[j] - if on[j] { cp[j] * df[j + 1] } else { 0.0 }; }
            let mut bad = false;
            for j in 0..m { if l[j].pull_only && on[j] && f[j] + df[j] < 0.0 { on[j] = false; bad = true; } }
            if !bad { break; }
        }
        for j in 0..m { f[j] += df[j]; let g = dir[j] * df[j]; let (a, b) = (n[j].c * g, n[j + 1].c * g); n[j].x += a; n[j].d += a; n[j + 1].x -= b; n[j + 1].d -= b; }
    }
}
