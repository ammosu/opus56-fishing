//! 大口黑鱸的身體：一串有質量的脊椎節點，節間有彎曲彈性、阻尼與左右肌肉力矩。
//! 水力（側向遠大於軸向的阻力、附加質量、尾鰭與鰭面的升力）作用在每一節；出水的部分不受水力。
//! 前進、轉彎、跳躍、甩頭都由這些力產生，沒有任何預錄動作。
use super::water::Water;
use super::terrain;
use crate::math::*;

pub const N: usize = 16;
pub const RHO: f32 = 1000.0;
/// 游動波：一個體長裡有幾個波
const WAVE: f32 = 0.85;
/// 爆發時身體硬度與肌肉力矩多出來的倍數
const BURST: f32 = 1.5;
/// 體高（半）與體寬（半）沿體長的輪廓，單位為全長
pub const HALF_H: [(f32, f32); 10] = [(0.0, 0.012), (0.06, 0.048), (0.13, 0.078), (0.22, 0.107), (0.36, 0.130), (0.50, 0.122), (0.64, 0.090), (0.76, 0.056), (0.83, 0.046), (1.0, 0.044)];
pub const HALF_W: [(f32, f32); 10] = [(0.0, 0.012), (0.06, 0.036), (0.13, 0.054), (0.22, 0.069), (0.36, 0.076), (0.50, 0.066), (0.64, 0.043), (0.76, 0.022), (0.83, 0.013), (1.0, 0.002)];

#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    /// 尾拍頻率（Hz）與肌肉出力（0～1）
    pub freq: f32, pub amp: f32,
    /// 爆發：白肌全部動員、左右同時繃緊，身體變硬、出力變大（0～1）。只撐得住一兩秒
    pub burst: f32,
    /// 轉向：正值向左彎（-1～1）
    pub turn: f32,
    /// 想要的俯仰（弧度，正值抬頭）與側傾
    pub pitch: f32, pub roll: f32,
    /// 頭部額外甩動（0～1）
    pub shake: f32,
    /// 上下甩（跳躍時身體在空中扭動）
    pub flex: f32,
    pub mouth: f32, pub gill: f32,
    /// 胸鰭張開程度
    pub pect: f32,
    /// 定速鰭的低速推力方向（懸停微調，世界座標、量值 0～1）
    pub scull: Vec3,
    /// 被捧著時身體繃緊的程度：背鰭豎起、鰭撐開
    pub tense: f32,
}

#[derive(Clone)]
pub struct Body {
    pub len: f32, pub mass: f32, pub ds: f32,
    pub p: [Vec3; N], pub v: [Vec3; N], pub up: [Vec3; N], pub roll_v: [f32; N],
    pub t: [Vec3; N], pub side: [Vec3; N],
    pub m: [f32; N], pub ma_l: [f32; N], pub ma_v: [f32; N],
    pub hh: [f32; N], pub hw: [f32; N],
    k_l: [f32; N], k_v: [f32; N], c_b: [f32; N], mus: [f32; N], mus_t: [f32; N],
    pub phase: f32, pub shake_ph: f32,
    pub drive: Drive, pub cur: Drive,
    pub sub: [f32; N],
    pub x0: [Vec3; N], /// 這個子步的位移（單獨累加以保住精度）
    pub u: [Vec3; N],
    pub mouth: f32, pub gill: f32,
    /// 鰭的狀態：[前緣擺角, 後緣擺角, 鰭尖捲曲, 張開程度]，順序為背鰭硬棘、背鰭軟條、臀鰭、左右胸鰭、左右腹鰭、（空）、尾鰭
    pub fin: [[f32; 4]; 9], pub fin_v: [[f32; 3]; 9], fin_l: [f32; 9], pub fin_ph: f32, pub held: bool, yaw_f: f32,
    /// 水對魚做的推進力（診斷用）
    pub thrust: f32,
    env_h: [f32; N], env_g: [f32; N],
    /// 最近的石頭或沉木：取樣位置、距離、往外的方向（每刻更新）
    env_s: [(Vec3, f32, Vec3); N],
}

pub fn weight_kg(len: f32) -> f32 {
    // 大口黑鱸標準體重式 log10 W(g) = -5.528 + 3.273 log10 TL(mm)
    10f32.powf(-5.528 + 3.273 * (len * 1000.0).log10()) * 0.001
}

impl Body {
    pub fn new(len: f32, head: Vec3, dir: Vec3) -> Self {
        let mass = weight_kg(len);
        let ds = len / (N - 1) as f32;
        let mut b = Body { len, mass, ds, p: [Vec3::ZERO; N], v: [Vec3::ZERO; N], up: [Vec3::Y; N], roll_v: [0.0; N], t: [dir; N], side: [Vec3::X; N],
            m: [0.0; N], ma_l: [0.0; N], ma_v: [0.0; N], hh: [0.0; N], hw: [0.0; N], k_l: [0.0; N], k_v: [0.0; N], c_b: [0.0; N], mus: [0.0; N], mus_t: [0.0; N],
            phase: 0.0, shake_ph: 0.0, drive: Drive::default(), cur: Drive::default(), sub: [1.0; N], x0: [Vec3::ZERO; N], u: [Vec3::ZERO; N], mouth: 0.0, gill: 0.0, fin: [[0.0, 0.0, 0.0, 0.8]; 9], fin_v: [[0.0; 3]; 9], fin_l: [0.0; 9], fin_ph: 0.0, held: false, yaw_f: 0.0, thrust: 0.0, env_h: [0.0; N], env_g: [-99.0; N], env_s: [(Vec3::ZERO, 99.0, Vec3::Y); N] };
        let mut tot = 0.0;
        for i in 0..N {
            let s = i as f32 / (N - 1) as f32;
            b.p[i] = head - dir * (s * len);
            b.hh[i] = spline(&HALF_H, s) * len; b.hw[i] = spline(&HALF_W, s) * len;
            if i == N - 1 { b.hh[i] = 0.112 * len; } else if i == N - 2 { b.hh[i] = 0.068 * len; }
            // 頭骨密實，最前面的節點不能輕到失真
            let bodypart = if s < 0.86 { (b.hh[i] * b.hw[i]).max(0.0026 * len * len) } else { 0.0011 * len * len };
            b.m[i] = bodypart; tot += bodypart;
            let end = if i == 0 || i == N - 1 { 0.5 } else { 1.0 };
            b.ma_l[i] = RHO * std::f32::consts::PI * b.hh[i] * b.hh[i] * ds * end * 0.9;
            b.ma_v[i] = RHO * std::f32::consts::PI * b.hw[i] * b.hw[i] * ds * end * 0.9;
        }
        // 尺度：以 0.45 公尺的魚為準，彎曲剛度 ∝ L^4（材料模數固定）；肌肉力矩 ∝ L^3
        let sc = len / 0.45;
        for i in 0..N {
            b.m[i] *= mass / tot;
            let s = i as f32 / (N - 1) as f32;
            let ei = 20.0 * spline(&[(0.0, 0.40), (0.2, 0.22), (0.36, 0.085), (0.55, 0.050), (0.72, 0.026), (0.85, 0.014), (1.0, 0.0045)], s);
            b.k_l[i] = ei * sc.powi(3) / (0.45 / 15.0);
            b.k_v[i] = b.k_l[i] * 4.0;
            b.c_b[i] = b.k_l[i] * 0.008;
// 每單位出力的目標彎角（弧度／節）。游動：由真魚的側擺包絡 a(x)=0.02-0.08x+0.16x² 反推曲率，往尾端漸大；
            // 轉向：整條身體彎成 C 形，中段最多。力矩 = 剛度 × 目標彎角，隨體型以 L³ 變化。
            b.mus[i] = spline(&[(0.0, 0.02), (0.2, 0.05), (0.4, 0.09), (0.6, 0.19), (0.8, 0.36), (0.93, 0.50), (1.0, 0.5)], s) * 1.75 * b.k_l[i];
            b.mus_t[i] = spline(&[(0.0, 0.05), (0.1, 0.12), (0.25, 0.22), (0.45, 0.27), (0.65, 0.24), (0.8, 0.15), (1.0, 0.03)], s) * 0.6 * b.k_l[i];
        }
        b.frames();
        b
    }
    /// 收下鏈解算對第 k 節的位移
    pub fn moved(&mut self, k: usize, n: &super::chain::Node) { self.p[k] = n.x; self.u[k] += n.d; }
    pub fn com(&self) -> Vec3 { let mut c = Vec3::ZERO; for i in 0..N { c += self.p[i] * self.m[i]; } c / self.mass }
    pub fn vel(&self) -> Vec3 { let mut c = Vec3::ZERO; for i in 0..N { c += self.v[i] * self.m[i]; } c / self.mass }
    pub fn forward(&self) -> Vec3 { (self.p[1] - self.p[N / 2 + 1]).normalize_or(Vec3::Z) }
    pub fn speed_bl(&self) -> f32 { self.vel().dot(self.forward()) / self.len }
    /// 用新的位置重建每節的座標系（切線、上、側）
    pub fn frames(&mut self) {
        for i in 0..N {
            let a = self.p[i.saturating_sub(1)]; let b = self.p[(i + 1).min(N - 1)];
            let t = (a - b).normalize_or(self.t[i]);
            let u = (self.up[i] - t * self.up[i].dot(t)).normalize_or(t.any_orthonormal_vector());
            self.t[i] = t; self.up[i] = u; self.side[i] = u.cross(t); // side = 魚的左側
        }
    }
    /// 有效慣量的倒數套在向量上（含附加質量的非等向性）
    #[inline]
    pub fn inv_mass(&self, i: usize, f: Vec3) -> Vec3 {
        let (s, u) = (self.side[i], self.up[i]);
        let m = self.m[i]; let (ml, mv) = (m + self.ma_l[i] * self.sub[i], m + self.ma_v[i] * self.sub[i]);
        let (fs, fu) = (f.dot(s), f.dot(u));
        (f - s * fs - u * fu) / m + s * (fs / ml) + u * (fu / mv)
    }
    pub fn compliance(&self, i: usize, dt2: f32) -> Mat3 {
        Mat3::from_cols(self.inv_mass(i, Vec3::X), self.inv_mass(i, Vec3::Y), self.inv_mass(i, Vec3::Z)) * dt2
    }
    /// 每刻取樣一次水面與湖底高度（1/240 秒內的變化可忽略），子步直接用
    pub fn sample_env(&mut self, w: &Water) {
        let mut g = [0.0f32; 4]; for (k, g) in g.iter_mut().enumerate() { let q = self.p[k * 5]; *g = terrain::height(q.x, q.z); }
        for i in 0..N { let q = self.p[i]; self.env_h[i] = if q.y < -0.30 { 0.0 } else { w.height(q.x, q.z) }; let f = i as f32 / 5.0; let k = (f as usize).min(2); self.env_g[i] = lerp(g[k], g[k + 1], f - k as f32); }
        let near = terrain::solid(self.p[N / 2], self.len).is_some();
        for i in 0..N { self.env_s[i] = if near { terrain::solid(self.p[i], 0.4).map_or((self.p[i], 99.0, Vec3::Y), |(d, n)| (self.p[i], d, n)) } else { (self.p[i], 99.0, Vec3::Y) }; }
    }
    /// 第一階段：算力、更新速度、預測位置
    pub fn predict(&mut self, dt: f32) {
        // 驅動訊號不瞬間跳變（神經與肌肉的反應時間約 30 ms）
        let k = damp(30.0, dt);
        let d = self.drive; let c = &mut self.cur;
        for (a, b) in [(&mut c.freq, d.freq), (&mut c.amp, d.amp), (&mut c.turn, d.turn), (&mut c.pitch, d.pitch), (&mut c.roll, d.roll), (&mut c.shake, d.shake), (&mut c.flex, d.flex), (&mut c.pect, d.pect), (&mut c.tense, d.tense), (&mut c.burst, d.burst)] { *a += (b - *a) * k; }
        c.scull += (d.scull - c.scull) * k;
        self.mouth += (d.mouth - self.mouth) * damp(if self.held { 16.0 } else { 45.0 }, dt);
        self.gill += (d.gill - self.gill) * damp(if self.held { 18.0 } else { 28.0 }, dt);
        let c = self.cur;
        let tau = std::f32::consts::TAU;
        self.phase = (self.phase + tau * c.freq * dt) % tau;
        self.shake_ph = (self.shake_ph + tau * 5.2 * dt) % tau;

        let mut f = [Vec3::ZERO; N];
        let mut roll_tq = [0.0f32; N];
        let mut wet = 0.0;
        for i in 0..N {
            // 沒入比例：以本節的體高跨過水面的程度計算
            let h = self.env_h[i];
            let ext = (self.up[i].y.abs() * self.hh[i] + self.side[i].y.abs() * self.hw[i]).max(0.004);
            self.sub[i] = ((h - self.p[i].y) / (2.0 * ext) + 0.5).clamp(0.0, 1.0);
            wet += self.sub[i] * self.m[i];
            f[i] += Vec3::Y * (-9.81 * self.m[i] * (1.0 - self.sub[i] * 0.998));
        }
        let wet = wet / self.mass;
        // 孟克力矩：附加質量的動量隨身體轉動時，水對身體的反作用力矩。
        // 少了它，轉動就會憑空給魚能量。以力偶加在決定該節朝向的前後兩節。
        for i in 0..N {
            if self.sub[i] <= 0.0 { continue; }
            let (a, b) = (i.saturating_sub(1), (i + 1).min(N - 1));
            let v = self.v[i];
            let pa = self.side[i] * (self.ma_l[i] * self.sub[i] * v.dot(self.side[i])) + self.up[i] * (self.ma_v[i] * self.sub[i] * v.dot(self.up[i]));
            let tq = pa.cross(v);
            let r = self.p[a] - self.p[b]; let g = tq.cross(r) / r.length_squared().max(1e-8);
            f[a] += g; f[b] -= g;
        }
        // 姿態控制：胸鰭、腹鰭與尾柄的升力；只有在水裡才有
        let vel = self.vel(); let fw = self.forward();
        let q = 0.5 * RHO * vel.length_squared();
        let fin_area = 0.012 * self.len * self.len;
        let auth = q * fin_area * 1.6 + self.mass * (0.55 + 2.6 * smooth(0.45, 0.85, c.amp)); // 低速靠撥水；全力衝刺時整條身體都在使勁，才扳得過釣線
        let pitch = fw.y.clamp(-1.0, 1.0).asin();
        let rate = { let (a, b) = (self.p[2], self.p[N - 4]); let r = a - b; r.cross(self.v[2] - self.v[N - 4]).dot(self.side[N / 2]) / r.length_squared() };
        // side = up×t，繞 side 正轉 = 低頭
        let fp = ((c.pitch - pitch) * 7.0 + rate * 1.1).clamp(-1.0, 1.0) * auth * wet;
        // 力矩依各節的有效質量分佈成整條身體一起轉，不會把背折彎
        let (mut mm, mut ms, mut i2) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..N { let m = self.m[i] + self.ma_v[i] * self.sub[i]; mm += m; ms += m * i as f32; }
        let cs = ms / mm; for i in 0..N { let r = cs - i as f32; i2 += (self.m[i] + self.ma_v[i] * self.sub[i]) * r * r; }
        // 方向取整條身體共同的上方與側面：逐節各用各的方向時，身體一彎合力就不為零，等於憑空推動魚
        let bs = self.up[N / 2].cross(fw).normalize_or(self.side[N / 2]); let bu = fw.cross(bs);
        let al = fp * 6.9 / i2; for i in 0..N { let r = cs - i as f32; f[i] += bu * (al * r * (self.m[i] + self.ma_v[i] * self.sub[i])); }
        // 偏航：慢游時光靠彎身轉不動，要靠單側胸鰭划水；沒有轉向意圖時同一組鰭負責穩住航向
        let (mut mm, mut ms, mut i2) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..N { let m = self.m[i] + self.ma_l[i] * self.sub[i]; mm += m; ms += m * i as f32; }
        let cs = ms / mm; for i in 0..N { let r = cs - i as f32; i2 += (self.m[i] + self.ma_l[i] * self.sub[i]) * r * r; }
        let yaw = { let (a, b) = (self.p[2], self.p[N - 4]); let r = a - b; r.cross(self.v[2] - self.v[N - 4]).dot(self.up[N / 2]) / r.length_squared() };
        self.yaw_f += (yaw - self.yaw_f) * damp(3.0, dt); // 只穩住平均航向，不去對抗每一拍的擺動
        let fy = (c.turn * 3.6 - self.yaw_f).clamp(-1.0, 1.0) * (q * fin_area * 1.2 + self.mass * 1.8) * wet * (1.0 - 0.6 * c.shake.min(1.0));
        let al = fy * 6.9 / i2; for i in 0..N { let r = cs - i as f32; f[i] += bs * (al * r * (self.m[i] + self.ma_l[i] * self.sub[i])); }
        for i in 2..9 { f[i] += c.scull * (self.mass * 1.1 / 7.0) * self.sub[i]; }

        self.thrust = 0.0;
        for i in 0..N {
            // 側傾：扶正（鰭與浮鰾）、相鄰節的扭轉彈性、水的阻尼
            // 側傾的基準用水平的側面；拿魚當下的側面來算，目標會跟著魚一起轉，超過 45° 就一路滾過去
            let hs = Vec3::Y.cross(self.t[i]); let hs = if hs.length_squared() > 0.04 { hs.normalize() } else { self.side[i] };
            let want = (Vec3::Y * c.roll.cos() + hs * -c.roll.sin()).normalize_or(Vec3::Y);
            let e = self.up[i].cross(want).dot(self.t[i]); let up = self.up[i].dot(want);
            let e = if up < 0.0 { e.signum() * e.hypot(up) } else { e }; // 翻過 90° 以後力矩不再變小：不然肚子朝天時正好沒有扶正力，會躺很久
            let righting = self.sub[i] * (85.0 * e - 12.0 * self.roll_v[i]);
            let mut tw = 0.0;
            if i > 0 { tw += self.up[i].cross(self.up[i - 1]).dot(self.t[i]) + 0.02 * (self.roll_v[i - 1] - self.roll_v[i]); }
            if i < N - 1 { tw += self.up[i].cross(self.up[i + 1]).dot(self.t[i]) + 0.02 * (self.roll_v[i + 1] - self.roll_v[i]); }
            // 躺在岸上：魚身高而扁，重力讓牠倒向側面
            let flop = if !self.held && self.sub[i] < 0.3 && self.p[i].y < self.env_g[i] + self.hh[i] { -(160.0 * self.up[i].y * self.t[i].cross(self.up[i]).y + 9.0 * self.roll_v[i]) } else { 0.0 };
            roll_tq[i] = righting + flop + 2600.0 * tw - 0.4 * self.roll_v[i];
            self.roll_v[i] = (self.roll_v[i] + roll_tq[i] * dt).clamp(-25.0, 25.0);

            self.v[i] += self.inv_mass(i, f[i]) * dt;
            if self.sub[i] > 0.0 { self.hydro(i, dt); }
        }
        self.fins(dt);
        self.x0 = self.p;
        for i in 0..N { self.u[i] = self.v[i] * dt; }
        self.bend(dt);
        for i in 0..N { self.p[i] = self.x0[i] + self.u[i]; }
    }
    /// 肌肉、彎曲彈性與阻尼：M = -K(θ-θ肌) - Cθ'，θ肌 = 肌肉力矩 / K。
    /// 整條脊椎一起隱式求解（相鄰三節共用節點，矩陣是五對角的）；力量是節間的內力偶：總動量與角動量不變。
    fn bend(&mut self, dt: f32) {
        let c = self.cur; let tau = std::f32::consts::TAU;
        let amp = c.amp / (1.0 + 0.9 * c.amp); // 肌肉出力飽和
        let mut ml = [0.0f32; N]; let mut mv = [0.0f32; N];
        for i in 1..N - 1 {
            let x = i as f32 / (N - 1) as f32;
            // 肌肉：往尾端傳的行進波（波長約一個體長）、轉向的持續收縮、甩頭
            // y = a(x) sin(ωt-kx) 的曲率是 -[(k²a-a'')sin + 2a'k cos]：擺幅往尾端變大，彎曲就比位移提前一個隨位置變的相位。
            // 漏了這一項，合成的波會偏向駐波，慢速大擺尾時身體中段反而把魚往後推。
            let lead = spline(&[(0.0, 1.35), (0.4, 1.29), (0.6, 1.06), (0.8, 0.87), (0.93, 0.77), (1.0, 0.72)], x);
            let wave = (self.phase - tau * WAVE * x + lead).sin();
            let sh = c.shake * (self.shake_ph - 1.2 * x).sin() * 0.6;
            // 捧著時頭骨與肩帶被手夾住：彎的是後半身，頭只跟著擺一點
            let front = if self.held { spline(&[(0.0, 0.18), (0.25, 0.30), (0.42, 0.75), (0.60, 1.08), (1.0, 1.25)], x) } else { 1.0 };
            ml[i] = self.mus[i] * amp * wave + self.mus_t[i] * front * (c.turn + sh * spline(&[(0.0, 1.6), (0.4, 1.1), (1.0, 0.7)], x));
            mv[i] = -self.mus_t[i] * 0.5 * c.flex * (self.shake_ph * 0.5 + 1.0).sin();
        }
        self.bend_dir(dt, false, &ml); self.bend_dir(dt, true, &mv);
    }
    fn bend_dir(&mut self, dt: f32, vertical: bool, mus: &[f32; N]) {
        const J: usize = N - 2; let l = self.ds; let w = [1.0 / l, -2.0 / l, 1.0 / l];
        let dir = if vertical { self.up } else { self.side }; let mut k = if vertical { self.k_v } else { self.k_l }; let mut cb = self.c_b;
        // 爆發時身體硬了，肌肉力矩也跟著變大（mus 是以硬度為單位的彎角）：同樣的彎角可以用更高的頻率甩出來
        let st = 1.0 + BURST * self.cur.burst; let mut mus = *mus; if self.cur.burst > 0.001 { for i in 0..N { k[i] *= st; cb[i] *= st.sqrt(); mus[i] *= st; } }
        let mut im = [[Vec3::ZERO; 3]; J]; let mut a = [[0.0f64; 3]; J]; let mut r = [0.0f64; J];
        for q in 0..J {
            let i = q + 1; let d = dir[i]; let (mut th, mut dth) = (0.0, 0.0);
            for e in 0..3 { let j = q + e; im[q][e] = self.inv_mass(j, d) * w[e]; let du = self.u[j].dot(d); th += w[e] * ((self.x0[j] - self.x0[i]).dot(d) + du); dth += w[e] * du; }
            let g = cb[i] / (k[i] * dt);
            r[q] = ((-(th - mus[i] / k[i]) - g * dth) / (1.0 + g)) as f64;
            // a[q][b]：與 q-b 節的耦合（共用節點的有效慣量倒數）
            for b in 0..=q.min(2) { let o = q - b; let mut sum = 0.0; for e in 0..3 - b { sum += w[e] * d.dot(im[o][e + b]); } a[q][b] = sum as f64; }
            a[q][0] += 1.0 / (k[i] * dt * dt * (1.0 + g)) as f64;
        }
        // 帶狀 Cholesky
        for q in 0..J {
            for b in (0..=q.min(2)).rev() { let o = q - b; let mut s = a[q][b]; for m in 1..=2 { if b + m <= 2 && o >= m { s -= a[q][b + m] * a[o][m]; } } a[q][b] = if b == 0 { s.max(1e-12).sqrt() } else { s / a[o][0] }; }
            let mut s = r[q]; for b in 1..=q.min(2) { s -= a[q][b] * r[q - b]; } r[q] = s / a[q][0];
        }
        for q in (0..J).rev() { let mut s = r[q]; for b in 1..=2 { if q + b < J { s -= a[q + b][b] * r[q + b]; } } r[q] = s / a[q][0]; }
        for q in 0..J { for e in 0..3 { self.u[q + e] += im[q][e] * r[q] as f32; } }
    }
    /// 每節水力，以線性化隱式處理，任何速度都不會爆
    fn hydro(&mut self, i: usize, dt: f32) {
        let (t, s, u) = (self.t[i], self.side[i], self.up[i]);
        let v = self.v[i]; let sub = self.sub[i];
        let (va, vs, vu) = (v.dot(t), v.dot(s), v.dot(u));
        let end = if i == 0 || i == N - 1 { 0.5 } else { 1.0 };
        let x = i as f32 / (N - 1) as f32;
        let (hh, hw) = (self.hh[i], self.hw[i]);
        let (al, av) = (2.0 * hh * self.ds * end, 2.0 * hw * self.ds * end);
        // 側向：橫流阻力 + 小攻角升力型法向力（尾鰭與背臀鰭段較大）
let cl = spline(&[(0.0, 0.3), (0.3, 0.35), (0.6, 0.6), (0.8, 0.5), (1.0, 0.5)], x);
        let speed = v.length();
        let mut ks = 0.5 * RHO * al * (1.15 * vs.abs() + cl * speed) * sub;
        let ku = 0.5 * RHO * av * (1.0 * vu.abs() + 0.8 * speed) * sub;
        // 尾緣：附加質量的動量從尾鰭後緣洩進尾流（Lighthill 大振幅細長體理論）。
        // 側向力 -m w u、軸向推力 ½ m w²；兩者合起來只會把能量交給尾流，不會憑空生出能量。
        // 少了它，附加質量的力在一個週期裡平均為零，魚擺尾也不會前進。
        let mut push = 0.0;
        if i == N - 1 && sub > 0.0 { let mt = RHO * std::f32::consts::PI * hh * hh * 0.9 * sub; ks += mt * va.max(0.0); push = 0.5 * mt * (vs * vs).min(16.0); }
        // 軸向：摩擦與形狀阻力；張嘴、張胸鰭時變大
        let wet = 4.4 * (hh + hw) * 0.5 * self.ds * end;
        // 擺尾時邊界層被攪薄，摩擦比滑行時大一倍多
        let cd = 0.013 + (0.021 - 0.005 * self.cur.burst) * smooth(0.0, 0.25, self.cur.amp);
        let mut ka = 0.5 * RHO * wet * cd * va.abs() * sub + 0.02 * self.m[i] * sub;
        if i == 1 { ka += 0.5 * RHO * va.max(0.0) * (hh * hw * 3.0 * self.mouth * 0.8) * sub; }
        if i == 4 { ka += 0.5 * RHO * va.abs() * (self.cur.pect * 0.006 + 0.001) * self.len * self.len * 2.0 * sub; }
        let m = self.m[i];
        let nva = (va + push * dt / m) / (1.0 + ka * dt / m);
        let nvs = vs / (1.0 + ks * dt / (m + self.ma_l[i] * sub));
        let nvu = vu / (1.0 + ku * dt / (m + self.ma_v[i] * sub));
        self.v[i] = t * nva + s * nvs + u * nvu;
    }
    /// 第二階段：約束解完後，由位移得到速度，並處理附加質量隨身體轉動的動量（推力的主要來源）
    pub fn finish(&mut self, dt: f32) {
        let (os, ou) = (self.side, self.up);
        for i in 0..N { self.v[i] = self.u[i] / dt; }
        self.frames();
        for i in 0..N {
            // 附加質量的動量在旋轉中守恆：m v + ma (v·s_old) s_old = M_new v'
            let v = self.v[i]; let sb = self.sub[i];
            if sb > 0.0 {
                let ps = self.ma_l[i] * sb * v.dot(os[i]); let pu = self.ma_v[i] * sb * v.dot(ou[i]);
                let mom = v * self.m[i] + os[i] * ps + ou[i] * pu;
                let nv = self.inv_mass(i, mom);
                self.thrust += (nv - v).dot(self.t[N / 2]) * self.m[i] / dt;
                self.v[i] = nv;
            }
            let a = self.roll_v[i] * dt; let (s, c) = a.sin_cos();
            self.up[i] = self.up[i] * c + self.t[i].cross(self.up[i]) * s;
            // 觸底：軟泥，非彈性
            let g = self.env_g[i] + if self.sub[i] < 0.3 { (self.hh[i] * self.up[i].y).hypot(self.hw[i] * self.side[i].y) * 0.85 } else { self.hh[i] * 0.7 };
            if self.p[i].y < g { self.p[i].y = g; if self.v[i].y < 0.0 { self.v[i].y = 0.0; } self.v[i] *= 1.0 - (3.0 * dt).min(0.5); }
            // 碰到石頭或沉木：推出表面，去掉往裡的速度，帶一點摩擦
            let (q, d, n) = self.env_s[i];
            if d < 90.0 { let pen = (n.dot(self.up[i]).abs() * self.hh[i]).hypot(n.dot(self.side[i]) * self.hw[i]) * 0.85 - (d + n.dot(self.p[i] - q));
                if pen > 0.0 { self.p[i] += n * pen.min(0.004); let vn = self.v[i].dot(n); if vn < 0.0 { self.v[i] -= n * vn; } self.v[i] *= 1.0 - (2.0 * dt).min(0.5); } }
        }
        for i in 0..N { self.side[i] = self.up[i].cross(self.t[i]); }
    }
    /// 鰭：每片鰭是帶彈性的軟面，前緣硬、後緣與鰭尖軟。肌肉給前緣目標角，水流推著整片鰭，
    /// 後緣跟著前緣、鰭尖再落後，划水時自然出現扭轉與捲曲。
    fn fins(&mut self, dt: f32) {
        // (節點, 前緣、後緣、鰭尖的固有頻率, 阻尼比, 水流耦合)
        const F: [(usize, [f32; 3], f32, f32); 9] = [(6, [42.0, 30.0, 26.0], 0.6, 0.20), (9, [24.0, 16.0, 13.0], 0.5, 0.62), (10, [24.0, 16.0, 13.0], 0.5, 0.62), (4, [17.0, 11.0, 10.0], 0.75, 0.30), (4, [17.0, 11.0, 10.0], 0.75, 0.30), (5, [16.0, 12.0, 10.0], 0.6, 0.45), (5, [16.0, 12.0, 10.0], 0.6, 0.45), (15, [20.0; 3], 0.6, 0.0), (15, [30.0, 19.0, 17.0], 0.5, 0.55)];
        let c = self.cur; let u = self.speed_bl(); let slow = c.pect.clamp(0.0, 1.0); let fast = smooth(1.2, 3.0, u.abs());
        self.fin_ph = (self.fin_ph + std::f32::consts::TAU * (1.05 + 0.75 * slow) * dt) % (std::f32::consts::TAU * 8.0);
        let ph = self.fin_ph; let turn = c.turn.clamp(-1.5, 1.5);
        for (k, &(n, w, z, cp)) in F.iter().enumerate() {
            let wet = self.sub[n];
            // 側向來流與前進速度的夾角決定軟面被推開多少
            let flow = (-self.v[n].dot(self.side[n]) / self.len / (0.7 + u.abs()) * cp * 1.5).tanh() * 0.62 * wet;
            // 離水後沒有水流，鰭膜靠自己的慣性：鰭根突然甩開，鰭尖留在後面
            let vs = self.v[n].dot(self.side[n]) / self.len; self.fin_l[k] += (vs - self.fin_l[k]) * damp(16.0, dt); let flow = flow - ((vs - self.fin_l[k]) * if k == 8 { 0.42 } else { 0.30 }).tanh() * 0.75 * (1.0 - wet);
            let [a, b, _, sp] = self.fin[k]; let da = self.fin_v[k][0];
            let (ta, tb, tc, ts) = match k {
                0 => (flow, a + flow * 0.6, flow * 0.5, (0.50 + 0.42 * slow - 0.22 * fast + 0.7 * turn.abs() + 0.6 * c.shake).min(1.0)),
                1 | 2 => { let act = 0.10 * slow * (ph * 1.27 + k as f32 * 1.9).sin(); (0.45 * flow + act, a * 0.5 + flow + 1.3 * act, 0.9 * flow - 0.030 * da, 0.80 + 0.20 * slow) }
                3 | 4 => {
                    // 胸鰭：慢游與懸停時左右輪流划，快游時收貼身體，轉彎時內側張開煞住
                    let sg = if k == 3 { 1.0 } else { -1.0 }; let inner = (turn * sg).max(0.0);
                    let open = (lerp(0.34, 0.54, slow) + 0.75 * inner) * (1.0 - 0.85 * fast * (1.0 - inner.min(1.0)));
                    let flap = (0.20 + 0.17 * slow) * (1.0 - 0.8 * fast) * (ph + if k == 3 { 0.0 } else { 2.5 }).sin();
                    (open + flap - 0.6 * flow * sg, 0.80 * a + 0.10 - 0.055 * da - flow * sg, -0.050 * da - 0.7 * flow * sg - 0.10, lerp(0.88, 1.0, (slow + inner).min(1.0)) - 0.35 * fast)
                }
                5 | 6 => {
                    let sg = if k == 5 { 1.0 } else { -1.0 }; let open = 0.10 + 0.28 * slow + 0.35 * turn.abs().min(1.0) + 0.09 * slow * (ph * 0.83 + sg).sin();
                    (open - flow * sg, 0.7 * a - 0.7 * flow * sg - 0.03 * da, -0.030 * da - flow * sg, lerp(0.80, 1.0, slow) - 0.30 * fast)
                }
                // 尾鰭：上葉擺得較大、下葉落後，擺到底時整片會扭轉；慢游時張開
                8 => (0.50 * flow + 0.10 * turn, 0.22 * flow - 0.10 * turn, 1.15 * flow, 0.74 + 0.26 * slow.max(fast)),
                _ => (0.0, 0.0, 0.0, 1.0),
            };
            // 離水後鰭膜失去水的支撐，收攏貼住
            let ts = ts * lerp(0.72, 1.0, wet);
            // 被捧著：平常鰭半垂著，一繃緊就整片豎起撐開；胸鰭貼著身側，隨呼吸微微掀動，扭身時亂拍
            let (ta, tb, tc, ts) = if self.held { let q = c.tense.clamp(0.0, 1.0); let sg = if k % 2 == 1 { 1.0 } else { -1.0 }; let br = 0.10 * (self.gill - 0.2); let flap = 0.30 * q * (ph * 3.3 + k as f32 * 1.7).sin(); match k {
                3 | 4 => (0.12 + br + 0.10 * q + flap + 0.5 * flow * sg, 0.18 + 1.3 * br + 0.7 * flap + 0.9 * flow * sg, -0.05 + 0.4 * flap + 0.8 * flow * sg, 0.90 + 0.10 * q), 5 | 6 => (0.18 + 0.20 * q + 0.4 * flow * sg, 0.14 + 0.5 * flap, 0.6 * flow * sg, 0.80 + 0.2 * q),
                0 => (ta + 0.8 * flow, tb + flow, tc + 0.6 * flow, 0.91 + 0.08 * q + 0.05 * (ph * 0.37).sin()), 8 => (0.55 * flow, 0.40 * flow, 1.5 * flow, 0.86 + 0.14 * q), _ => (ta + 0.7 * flow, tb + 0.8 * flow, tc + 0.8 * flow, 0.80 + 0.20 * q) } } else { (ta, tb, tc, ts) };
            for (e, t) in [ta, tb, tc].into_iter().enumerate() {
                let w = w[e]; self.fin_v[k][e] += (w * w * (t.clamp(-1.3, 1.3) - self.fin[k][e]) - 2.0 * z * w * self.fin_v[k][e]) * dt;
                self.fin[k][e] += self.fin_v[k][e] * dt;
            }
            let _ = b; self.fin[k][3] = sp + (ts - sp) * damp(9.0, dt);
        }
    }
    pub fn kinetic(&self) -> f32 { (0..N).map(|i| 0.5 * self.m[i] * self.v[i].length_squared()).sum() }
    pub fn finite(&self) -> bool { self.p.iter().chain(self.v.iter()).all(|x| x.is_finite()) }
}
