//! 大口黑鱸的外形與網格。座標以全長為 1：x=從嘴到尾、y=側向、z=上下。
//! 輪廓比例量自參考影片；頭部的骨板、眼窩、唇是起伏函式 `relief`，貼圖烘焙（bake.rs）與網格共用同一份外形。
use crate::math::*;
use bytemuck::{Pod, Zeroable};
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
/// part.x 類別：0 皮膚 1 鰭 2 眼球 3 上頜板 4 口腔
pub struct FV { pub p: [f32; 3], pub n: [f32; 3], pub uv: [f32; 2], pub part: [f32; 4] }

pub const SMAX: f32 = 0.885;
/// 嘴角位置
pub const XC: f32 = 0.110;
pub const EYE: (f32, f32) = (0.091, 0.022);
const TOP: [(f32, f32); 18] = [(0.0, -0.011), (0.003, -0.003), (0.009, 0.006), (0.02, 0.0155), (0.04, 0.029), (0.074, 0.050), (0.12, 0.076), (0.17, 0.100), (0.22, 0.120), (0.27, 0.133), (0.34, 0.141), (0.42, 0.138), (0.50, 0.124), (0.58, 0.101), (0.66, 0.077), (0.74, 0.057), (0.82, 0.047), (0.90, 0.049)];
const BOT: [(f32, f32); 17] = [(0.0, 0.017), (0.003, 0.028), (0.009, 0.037), (0.02, 0.0475), (0.05, 0.0670), (0.09, 0.0850), (0.137, 0.0945), (0.20, 0.103), (0.28, 0.117), (0.36, 0.122), (0.44, 0.119), (0.52, 0.108), (0.60, 0.090), (0.68, 0.068), (0.76, 0.052), (0.83, 0.046), (0.90, 0.049)];
const WID: [(f32, f32); 18] = [(0.0, 0.007), (0.003, 0.016), (0.009, 0.0235), (0.02, 0.031), (0.05, 0.0425), (0.09, 0.053), (0.14, 0.0625), (0.20, 0.070), (0.24, 0.0725), (0.30, 0.076), (0.38, 0.0755), (0.48, 0.067), (0.58, 0.053), (0.68, 0.036), (0.77, 0.0225), (0.835, 0.0125), (0.87, 0.0060), (0.90, 0.0022)];
/// 閉嘴時的嘴線；嘴角之後延伸成下頜與鰓蓋下緣的接線
pub fn mouth(x: f32) -> f32 { spline(&[(0.0, -0.013), (0.02, -0.0145), (0.05, -0.0255), (0.085, -0.0465), (0.112, -0.0635), (0.16, -0.0765), (0.24, -0.079), (0.40, -0.064), (0.90, -0.020)], x) }
/// 鰓蓋後緣、前鰓蓋骨後緣：給高度，回傳 x
pub fn opercle(z: f32) -> f32 { spline(&[(-0.115, 0.070), (-0.100, 0.118), (-0.085, 0.165), (-0.066, 0.203), (-0.045, 0.229), (-0.022, 0.246), (-0.006, 0.250), (0.010, 0.243), (0.030, 0.222), (0.055, 0.196), (0.078, 0.166), (0.10, 0.12)], z) }
pub fn preop(z: f32) -> f32 { spline(&[(-0.085, 0.105), (-0.076, 0.135), (-0.062, 0.160), (-0.040, 0.176), (-0.010, 0.172), (0.020, 0.162), (0.050, 0.150), (0.075, 0.142)], z) }

const M: usize = 160;
/// 一側的截面：由背中線到腹中線，附累積弧長
pub struct Ring { p: [Vec3; M + 1], a: [f32; M + 1] }
impl Ring {
    pub fn new(s: f32) -> Self {
        let (t, b, w) = (spline(&TOP, s), -spline(&BOT, s), spline(&WID, s)); let (c, h) = ((t + b) * 0.5, (t - b) * 0.5); let e = lerp(0.72, 0.92, smooth(0.06, 0.30, s));
        let mut p = [Vec3::ZERO; M + 1]; let mut a = [0.0; M + 1];
        for i in 0..=M { let q = i as f32 / M as f32 * std::f32::consts::PI; let (sn, cs) = q.sin_cos(); let keel = 1.0 - 0.10 * smooth(0.45, 1.0, cs) * smooth(0.18, 0.3, s); p[i] = vec3(s, w * sn.max(0.0).powf(e) * keel, c + h * cs); if i > 0 { a[i] = a[i - 1] + p[i].distance(p[i - 1]); } }
        Ring { p, a }
    }
    pub fn len(&self) -> f32 { self.a[M] }
    pub fn at(&self, v: f32) -> Vec3 { let d = v.clamp(0.0, 1.0) * self.a[M]; let i = self.a.partition_point(|x| *x < d).clamp(1, M); let k = (d - self.a[i - 1]) / (self.a[i] - self.a[i - 1]).max(1e-9); self.p[i - 1].lerp(self.p[i], k) }
    pub fn v_of_z(&self, z: f32) -> f32 { let i = self.p.partition_point(|q| q.z > z).clamp(1, M); let k = ((self.p[i - 1].z - z) / (self.p[i - 1].z - self.p[i].z).max(1e-9)).clamp(0.0, 1.0); lerp(self.a[i - 1], self.a[i], k) / self.a[M] }
}
/// 頭部的大起伏：鰓蓋、前鰓蓋、眼窩、鼻孔、唇。單位：全長
pub fn relief(x: f32, z: f32) -> f32 {
    let mut h = 0.0; let op = x - opercle(z); let g = smooth(0.082, 0.060, z) * smooth(-0.112, -0.092, z);
    h += g * (0.0050 * smooth(-0.050, -0.004, op) * smooth(0.0012, -0.0008, op) - 0.0022 * (-(op.max(0.0)) / 0.010).exp() * smooth(-0.001, 0.001, op));
    let pr = x - preop(z); let gp = smooth(0.060, 0.035, z) * smooth(-0.088, -0.070, z);
    h += gp * (0.0015 * smooth(-0.026, -0.003, pr) * smooth(0.0030, -0.0014, pr) - 0.0004 * (-(pr / 0.0022).powi(2)).exp());
    let r = vec2(x - EYE.0, z - EYE.1).length();
    h += 0.0005 * (-((r - 0.0194) / 0.0036).powi(2)).exp() - 0.0105 * smooth(0.0158, 0.0132, r) - 0.0004 * (-((r - 0.0245) / 0.004).powi(2)).exp();
    for (nx, nz) in [(0.0445, 0.0165), (0.0535, 0.0205)] { let d = vec2(x - nx, z - nz).length(); h += 0.0006 * (-((d - 0.0036) / 0.0012).powi(2)).exp() - 0.0022 * smooth(0.0027, 0.0012, d); }
    if x < XC + 0.02 { let d = z - mouth(x); let k = smooth(XC + 0.02, XC - 0.01, x); h += k * (0.0016 * (-((d + 0.0042) / 0.0034).powi(2)).exp() + 0.0010 * (-((d - 0.0036) / 0.003).powi(2)).exp() - 0.0009 * (-((d + 0.0105) / 0.0022).powi(2)).exp()); }
    h
}
/// 上顎比下顎短一點：上半部往後縮
fn upper_dx(x: f32) -> f32 { let k = (1.0 - x / 0.07).max(0.0); 0.0095 * k * k }

pub fn build() -> (Vec<FV>, Vec<u32>) {
    let (mut v, mut ix): (Vec<FV>, Vec<u32>) = (vec![], vec![]);
    let quad = |ix: &mut Vec<u32>, base: u32, rows: u32, w: u32| for i in 0..rows { for j in 0..w - 1 { let a = base + i * w + j; ix.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]); } };
    let ns = 250u32; let mut sl: Vec<f32> = (0..=ns).map(|i| SMAX * (i as f32 / ns as f32).powf(1.45)).collect(); { let c = sl.partition_point(|s| *s < 0.205); for (k, d) in [-0.0030f32, -0.0009, 0.0009, 0.0030].into_iter().enumerate() { sl[c - 2 + k] = 0.205 + d; } } let rings: Vec<Ring> = sl.iter().map(|s| Ring::new(*s)).collect();
    // 鰓蓋後緣：把直的格線推成跟著邊緣走，邊緣才不會變成鋸齒。S0 附近的格線對準邊緣，兩側線性退回原位
    const S0: f32 = 0.205; let hat = |s: f32| (1.0 - if s < S0 { (S0 - s) / (S0 - 0.118) } else { (s - S0) / 0.115 }).max(0.0);
    let seam_w = |s: f32| smooth(XC, XC - 0.022, s);
    let (ju, jl) = (46u32, 46u32);
    for sg in [1.0f32, -1.0] {
        for low in [false, true] {
            let base = v.len() as u32; let nj = if low { jl } else { ju }; let vat = |r: &Ring, s: f32, f: f32| { let vm = r.v_of_z(mouth(s)); if low { lerp(vm, 1.0, f) } else { vm * f } };
            let xs: Vec<f32> = (0..=nj).map(|j| { let f = j as f32 / nj as f32; let mut x = S0; for _ in 0..14 { let r = Ring::new(x); x = lerp(x, opercle(r.at(vat(&r, x, f)).z).clamp(0.150, 0.262), 0.5); } x - S0 }).collect();
            for i in 0..=ns as usize { for j in 0..=nj { let f = j as f32 / nj as f32; let s = sl[i] + xs[j as usize] * hat(sl[i]); let r = &if s == sl[i] { Ring { p: rings[i].p, a: rings[i].a } } else { Ring::new(s) }; let vv = vat(r, s, f); let mut p = r.at(vv); let e = 0.0012f32.min(s * 0.5 + 0.0004);
                    let dv = 0.006; let tv = r.at((vv + dv).min(1.0)) - r.at((vv - dv).max(0.0)); let tv = if vv < 0.006 || vv > 0.994 { vec3(0.0, if vv < 0.5 { 1.0 } else { -1.0 }, 0.0) } else { tv }; let ts = Ring::new(s + e).at(vv) - Ring::new((s - e).max(0.0)).at(vv);
                    let n = tv.cross(ts).normalize_or(Vec3::Y); let out = vec3(0.0, p.y, p.z - (r.p[0].z + r.p[M].z) * 0.5); let n = if n.dot(out) < 0.0 { -n } else { n };
                    let edge = smooth(0.0, 0.004, s); p += n * relief(s, p.z) * edge; if !low { p.x += upper_dx(s); }
                    let wj = if low { lerp(seam_w(s), smooth(0.185, 0.060, s), smooth(0.0, 0.35, f)) } else { 0.0 };
                    let op = s - opercle(p.z); let gill = if s < 0.27 { smooth(0.10, 0.22, s) * smooth(0.0008, -0.0008, op) * smooth(0.10, 0.22, vv) * smooth(1.0, 0.92, vv) } else { 0.0 };
                    v.push(FV { p: [p.x, p.y * sg, p.z], n: [n.x, n.y * sg, n.z], uv: [s / SMAX, vv], part: [0.0, wj, gill, sg] }); } }
            quad(&mut ix, base, ns, nj + 1);
            // 口腔：從唇往內翻，後端收成喉嚨
            let base = v.len() as u32; let mut rows = 0; const SE: f32 = 0.172;
            for i in 0..=ns as usize { let s = sl[i]; if s > SE + 0.004 { break; } rows += 1; let sm = s.min(XC); let r = Ring::new(sm); let mut p = r.at(r.v_of_z(mouth(sm))); let k = ((s - XC) / (SE - XC)).clamp(0.0, 1.0); p.x = s; if s < XC { p.y += 0.0008; if !low { p.x += upper_dx(s); } } else { p.y *= (1.0 - k * k).sqrt(); p.z = lerp(p.z, -0.040, k); }
                let c = smooth(-0.004, 0.035, s) * (1.0 - k * k).max(0.0).sqrt(); let d = if low { -1.0 } else { 1.0 }; let w = if low { seam_w(s) } else { 0.0 };
                for (q, (fy, dz)) in [(1.0, 0.0), (0.965, 0.0030), (0.88, 0.0045), (0.80, 0.010), (0.55, 0.0150), (0.28, 0.0165), (0.0, 0.0170)].into_iter().enumerate() { let e = if q == 0 { 1.0 } else { c }; let n = [vec3(0.0, 1.0, 0.0), vec3(0.0, 0.6, -0.8 * d), vec3(0.0, -0.4, -0.9 * d), vec3(0.0, -0.9, -0.4 * d), vec3(0.0, -0.6, -0.8 * d), vec3(0.0, -0.2, -1.0 * d), vec3(0.0, 0.0, -d)][q].normalize(); v.push(FV { p: [p.x, p.y * lerp(1.0, fy, if q == 0 { 0.0 } else { 1.0 }) * sg, p.z + dz * d * e], n: [n.x, n.y * sg, n.z], uv: [s, q as f32 / 6.0], part: [4.0, w, k, d] }); } }
            quad(&mut ix, base, rows - 1, 7);
        }
        // 嘴角皮膜：上下唇之間的一片，閉嘴時收成一線，張嘴時被下顎撐開，前緣往內凹
        let base = v.len() as u32; let (nq, nt) = (10u32, 12u32);
        for i in 0..=nt { for j in 0..=nq { let q = j as f32 / nq as f32; let b = 4.0 * q * (1.0 - q); let s = lerp(lerp(0.050, 0.086, b.sqrt()), XC + 0.003, i as f32 / nt as f32); let r = Ring::new(s); let p = r.at(r.v_of_z(mouth(s))); let y = p.y * (1.0 - 0.10 * b); v.push(FV { p: [s, (y - 0.0004) * sg, p.z], n: [0.30, 0.95 * sg, 0.0], uv: [0.01, 0.05 + 0.16 * b], part: [4.0, q * seam_w(s), 0.0, 1.0] }); } }
        quad(&mut ix, base, nt, nq + 1);
        // 眼球：半埋在眼窩裡的球
        let r = Ring::new(EYE.0); let ve = r.v_of_z(EYE.1); let c0 = r.at(ve); let e = 0.003; let ts = Ring::new(EYE.0 + e).at(ve) - Ring::new(EYE.0 - e).at(ve); let tv = r.at(ve + 0.02) - r.at(ve - 0.02); let ne = { let n = tv.cross(ts).normalize(); if n.y < 0.0 { -n } else { n } }; let rr = 0.0178; let c = c0 - ne * 0.0088; let t1 = ts.normalize(); let t2 = ne.cross(t1).normalize(); let t2 = if t2.z < 0.0 { -t2 } else { t2 };
        let base = v.len() as u32; for i in 0..=18 { let th = i as f32 / 18.0 * 1.55; for j in 0..=36 { let ph = j as f32 / 36.0 * std::f32::consts::TAU; let d = ne * th.cos() + (t1 * ph.cos() + t2 * ph.sin()) * th.sin(); let p = c + d * rr; v.push(FV { p: [p.x, p.y * sg, p.z], n: [d.x, d.y * sg, d.z], uv: [th.sin() * ph.cos(), th.sin() * ph.sin()], part: [2.0, 0.0, 0.0, sg] }); } } quad(&mut ix, base, 18, 37);
        // 上頜板：前端固定在吻部，後端寬圓，開口時往下擺
        let (nl, nw) = (44u32, 12u32); let pt = |l: f32, w: f32| { let x = lerp(0.012, 0.1235, l); let sl = (mouth(x + 0.002) - mouth(x - 0.002)) / 0.004; let nrm = vec2(-sl, 1.0).normalize(); let hw = lerp(0.0036, 0.0158, smooth(0.05, 0.85, l)) * if l > 0.84 { (1.0 - ((l - 0.84) / 0.16).powi(2)).max(0.0).sqrt() } else { 1.0 }; let q = vec2(x, mouth(x) + lerp(0.0048, 0.0078, l)) + nrm * (w * hw); let r = Ring::new(q.x.max(0.002)); let s = r.at(r.v_of_z(q.y)); let dome = (1.0 - w * w).max(0.0).sqrt() * (1.0 + 0.30 * smooth(0.25, 0.55, l) * ((-((w - 0.30) / 0.30f32).powi(2)).exp() - 0.8 * (-((w + 0.18) / 0.16f32).powi(2)).exp())); vec3(q.x + upper_dx(q.x), s.y + 0.0006 + 0.0036 * dome * smooth(0.0, 0.25, l) + 0.0010 * l, q.y) };
        let base = v.len() as u32; for i in 0..=nl { for j in 0..=nw { let (l, w) = (i as f32 / nl as f32, j as f32 / nw as f32 * 2.0 - 1.0); let p = pt(l, w); let (dl, dw) = (pt((l + 0.01).min(0.985), w * 0.98) - pt((l - 0.01).max(0.0), w * 0.98), pt(l.min(0.985), (w + 0.05).min(0.99)) - pt(l.min(0.985), (w - 0.05).max(-0.99))); let n = dl.cross(dw).normalize_or(Vec3::Y); let n = if n.y < 0.0 { -n } else { n }; v.push(FV { p: [p.x, p.y * sg, p.z], n: [n.x, n.y * sg, n.z], uv: [l, w], part: [3.0, 0.0, 0.0, sg] }); } } quad(&mut ix, base, nl, nw + 1);
    }
    // 鰭：每根鰭條由基點與尖端定義，膜在鰭條之間內凹。法線由著色器依擺角算，n 欄改放鰭條基點
    let mut fin = |id: f32, rays: u32, web: f32, spiny: f32, b: &dyn Fn(f32) -> Vec3, t: &dyn Fn(f32) -> Vec3, n: Vec3, bow: Vec3| {
        let base = v.len() as u32; let (nu, nv) = (rays * if spiny > 0.5 { 14 } else { 8 }, 18u32);
        for i in 0..=nu { let u = i as f32 / nu as f32; let (p, q) = (b(u), t(u)); let f = (u * rays as f32).fract(); let sag = if spiny > 0.5 { if f < 0.24 { smooth(-0.02, 0.24, f) } else { 1.0 - ((f - 0.24) / 0.76).powf(1.75) } } else { (std::f32::consts::PI * f).sin().max(0.0) }; let fi = (u * rays as f32).floor(); let h = |k: f32| crate::math::noise2(k * 1.73 + id * 9.1, 0.37 + id); let len = 1.0 - web * sag * if spiny > 0.5 { 1.0 } else { 0.40 + 0.55 * h(fi).abs() } - if spiny > 0.5 { 0.0 } else { (if id > 7.5 { 0.030 * smooth(0.0, 0.16, u) * smooth(1.0, 0.84, u) } else { 0.040 }) * smooth(0.16, 0.34, h(fi * 2.9 + 77.0)) * sag * sag + if id > 7.5 { 0.012 } else { 0.030 } * (0.5 + 0.5 * h(u * rays as f32 * 0.45 + 31.0)) };
            for j in 0..=nv { let k = j as f32 / nv as f32; let kk = k * lerp(1.0, len, k); let ruf = ((u * rays as f32) * std::f32::consts::PI).sin() * 0.0016 + (u * 9.0 + 1.3 * id).sin() * 0.0030; let x = p.lerp(q, kk) + bow * (4.0 * kk * (1.0 - kk)) + n * (ruf * kk * (1.0 - 0.5 * spiny)); v.push(FV { p: x.to_array(), n: p.to_array(), uv: [u * rays as f32, k], part: [1.0, k, id, spiny] }); } }
        quad(&mut ix, base, nu, nv + 1); };
    let top = |s: f32| spline(&TOP, s) - 0.004; let bot = |s: f32| -spline(&BOT, s) + 0.004;
    // 背鰭：前段九根硬棘，後段軟條
    fin(0.0, 10, 0.235, 1.0, &|u| { let s = 0.283 + 0.225 * u; vec3(s, 0.0, top(s)) }, &|u| { let h = curve(&[0.022, 0.041, 0.051, 0.054, 0.053, 0.050, 0.046, 0.040, 0.033, 0.025, 0.013], u); let s = 0.283 + 0.225 * u; vec3(s + 0.010 + h * 0.34 * (1.0 - 0.45 * u), 0.0, top(s) + h) }, Vec3::Y, Vec3::ZERO);
    fin(1.0, 13, 0.07, 0.0, &|u| { let s = 0.510 + 0.150 * u; vec3(s, 0.0, top(s)) }, &|u| { let h = curve(&[0.034, 0.055, 0.064, 0.066, 0.064, 0.060, 0.054, 0.047, 0.041], u); let s = 0.510 + 0.150 * u; vec3(s + 0.020 + 0.045 * u, 0.0, top(s) + h - 0.020 * u) }, Vec3::Y, vec3(-0.003, 0.0, 0.002));
    fin(2.0, 12, 0.050, 0.0, &|u| { let s = 0.598 + 0.122 * u; vec3(s, 0.0, bot(s)) }, &|u| { let h = curve(&[0.024, 0.050, 0.065, 0.070, 0.068, 0.062, 0.052, 0.036], u); let s = 0.598 + 0.122 * u; vec3(s + 0.022 + 0.040 * u, 0.0, bot(s) - h + 0.012 * u) }, Vec3::Y, vec3(-0.003, 0.0, -0.002));
    for (id, sg) in [(3.0, 1.0f32), (4.0, -1.0)] { let y0 = Ring::new(0.252); let yb = y0.at(y0.v_of_z(-0.034)).y; fin(id, 14, 0.030, 0.0, &|u| { let z = -0.020 - 0.030 * u; let x = opercle(z) - 0.0045; let r = Ring::new(x); vec3(x, sg * (r.at(r.v_of_z(z)).y - 0.0005), z) }, &|u| { let a = lerp(-0.26, 0.74, u); let r = curve(&[0.112, 0.130, 0.137, 0.138, 0.133, 0.123, 0.108, 0.086], u); vec3(0.250 + r * a.cos(), sg * (yb + 0.024 - 0.006 * u), -0.026 - r * a.sin()) }, vec3(-0.18, sg, 0.0).normalize(), vec3(0.0, sg * 0.007, 0.0065)); }
    for (id, sg) in [(5.0, 1.0f32), (6.0, -1.0)] { fin(id, 9, 0.030, 0.0, &|u| vec3(0.276 + 0.034 * u, sg * (0.027 - 0.013 * u), bot(0.29) + 0.004), &|u| { let r = curve(&[0.074, 0.094, 0.104, 0.107, 0.104, 0.095, 0.078], u); let a = lerp(1.22, 0.16, u); vec3(0.282 + 0.020 * u + r * a.cos(), sg * (0.056 - 0.028 * u), bot(0.30) - r * a.sin() * 0.84) }, vec3(0.0, sg, -0.35).normalize(), Vec3::ZERO); }
    // 尾鰭：淺叉，上下葉圓鈍
    fin(8.0, 36, 0.014, 0.0, &|u| { let y = 1.0 - 2.0 * u; vec3(0.822 + 0.012 * (1.0 - y * y), 0.0, 0.0440 * y) }, &|u| { let y = 1.0 - 2.0 * u; let ay = y.abs(); vec3(curve(&[0.975, 0.982, 0.996, 1.010, 1.017, 1.012, 0.982], ay), 0.0, y.signum() * curve(&[0.0, 0.022, 0.044, 0.066, 0.086, 0.101, 0.106], ay)) }, Vec3::Y, Vec3::ZERO);
    (v, ix)
}
