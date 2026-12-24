//! 把魚皮烘成兩張貼圖（離線執行：`bass --bake-fish`）。橫軸 = 從嘴到尾，縱軸 = 從背中線到腹中線的弧長。
//! fish_col.png：rgb 體色（sRGB），a = 鱗片銀光；fish_nrm.png：rg 坡度、b 凹處遮蔽、a 粗糙度。
use super::fishmesh::*;
use crate::math::{Vec3, hash2, lerp, smooth, spline, vec2, vec3};
/// 雜訊換成 0~1，平均 0.5
fn fbm2(x: f32, y: f32, o: u32) -> f32 { (0.5 + 0.62 * crate::math::fbm2(x, y, o)).clamp(0.0, 1.0) }
const W: usize = 4096; const H: usize = 1024;
#[derive(Clone, Copy, Default)]
struct Tx { h: f32, c: Vec3, silver: f32, ao: f32, rough: f32 }
fn mix(a: Vec3, b: Vec3, k: f32) -> Vec3 { a + (b - a) * k.clamp(0.0, 1.0) }
fn gauss(x: f32, w: f32) -> f32 { (-(x / w) * (x / w)).exp() }
/// 鱗片大小（全長比例）：身體中段最大，往頭與尾遞減
fn scale_size(s: f32) -> f32 { spline(&[(0.14, 0.0085), (0.24, 0.0112), (0.34, 0.0136), (0.48, 0.0134), (0.62, 0.0110), (0.76, 0.0082), (0.90, 0.0060)], s) }
/// 覆瓦狀鱗片的一點：高度 0~1、離自由緣的垂直距離、離壓在上面那片的垂直距離、那片在上方多少（−0.5~0.5）、編號雜湊、片內座標 b
struct Sc { h: f32, a: f32, prev: f32, up: f32, id: f32, b: f32 }
/// 自由緣是拉長的 U 形，像屋瓦一樣前片壓後片。垂直距離用斜率換算，U 形兩側才會也有壓影
fn scale(u: f32, v: f32) -> Sc {
    const R: f32 = 0.84; const HW: f32 = 0.565; let (mut prev, mut up) = (9.0f32, 0.0f32); let k0 = ((u - R) / 0.5).floor() as i32 - 1;
    for k in k0..k0 + 7 { let off = 0.5 * (k & 1) as f32; let m = (v - off).round(); let b = v - off - m; let r = |p: i32, q: i32| hash2(k * p + 3, m as i32 * q + 5) - 0.5; let b = b + r(11, 5) * 0.075; let sk = r(17, 29) * 0.30; let ln = R * (1.0 + r(23, 7) * 0.16);
        let q = (b.abs() / HW).min(0.999); let y = (1.0 - q.powf(2.5)).sqrt(); let e = k as f32 * 0.5 + r(7, 13) * 0.10 + ln * y + sk * b * 0.5; let sl = ln * 2.5 * q.powf(1.5) / (2.0 * y * HW) * b.signum() - sk * 0.5; let g = 1.0 / (1.0 + sl * sl).sqrt();
        if u <= e { return Sc { h: 1.0 - (e - u) / 1.35, a: (e - u) * g, prev, up, id: hash2(k, m as i32), b }; } let d = (u - e) * g; if d < prev { prev = d; up = b; } }
    Sc { h: 0.0, a: 1.0, prev: 1.0, up: 0.0, id: 0.0, b: 0.0 }
}
fn texel(s: f32, v: f32, r: &Ring, us: f32) -> Tx {
    let p = r.at(v); let (x, z) = (p.x, p.z); let (t, b) = (r.at(0.0).z, r.at(1.0).z); let zf = (z - (t + b) * 0.5) / ((t - b) * 0.5).max(1e-4); let len = r.len();
    let f = |fx: f32, fz: f32, o: u32| fbm2(s * fx + 13.7, v * len * fz + 5.1, o); let op = x - opercle(z); let head = smooth(0.0015, -0.0015, op) * smooth(0.100, 0.070, z); let nape = if z > 0.06 { smooth(0.150, 0.185, x) } else { 1.0 }; let body = (1.0 - head) * nape;
    let n1 = f(22.0, 22.0, 5); let n2 = f(70.0, 70.0, 4); let fine = f(420.0, 420.0, 3); let mic = f(1500.0, 1500.0, 2);
    // 體色：背暗藍綠、上側灰、中段橄欖黃、下側淡褐、腹米白
    let y = zf + (n1 - 0.5) * 0.34 + (n2 - 0.5) * 0.12; let tail = smooth(0.55, 0.85, s);
    let mut c = vec3(0.43, 0.40, 0.335);
    c = mix(c, vec3(0.330, 0.300, 0.210), smooth(-0.88, -0.45, y)); c = mix(c, vec3(0.160, 0.149, 0.080), smooth(-0.50, -0.08, y)); c = mix(c, vec3(0.112, 0.115, 0.056), smooth(0.05, 0.36, y)); c = mix(c, vec3(0.019, 0.028, 0.034), smooth(0.44, 0.76, y)); c = mix(c, vec3(0.006, 0.011, 0.017), smooth(0.70, 0.95, y));
    c = mix(c, c * vec3(0.82, 0.80, 0.70), tail * 0.6);
    let mut o = Tx { h: relief(x, z), c, silver: 0.0, ao: 1.0, rough: 0.34 };
    // 側帶：一串不規則暗斑，越往尾越連成線
    let wob = (fbm2(s * 13.0, 3.3, 3) - 0.5) * 0.30; let bz = 0.03 + wob * (1.0 - 0.5 * tail) - 0.02 * tail; let w = lerp(0.33, 0.30, tail) * (0.55 + 0.95 * fbm2(s * 17.0, 8.1, 3)); let blot = smooth(0.42, 0.63, fbm2(s * 19.0 + 2.0, z * 20.0 + 9.0, 4) + 0.10 * tail + 0.04 + 0.16 * gauss(s - 0.335, 0.055)); let bd = (zf - bz + (n2 - 0.5) * 0.30 + (fine - 0.5) * 0.14).abs();
    let band = smooth(w, w * 0.12, bd) * lerp(blot, 1.0, 0.35 * tail) * smooth(0.235, 0.285, s);
    // 上側的大暗塊與下側的碎斑
    let up = smooth(0.48, 0.66, f(20.0, 34.0, 4)) * smooth(0.10, 0.32, zf) * 0.86; let spk = smooth(0.58, 0.68, f(170.0, 190.0, 3)) * smooth(0.02, -0.12, zf) * smooth(-0.92, -0.55, zf) * 0.55 * smooth(0.45, 0.60, f(24.0, 30.0, 3) + 0.05);
    // 鱗片
    let sz = scale_size(s); let tt = (v - r.v_of_z(0.012)) * len / sz; let Sc { h: sh, a: edge, prev, up: pb, id, b: sb } = scale(us / 1.20 + 0.9 * (fbm2(us * 0.17, tt * 0.17 + 4.0, 2) - 0.5), tt + 0.9 * (fbm2(us * 0.15 + 9.0, tt * 0.15, 2) - 0.5)); let id2 = (id * 57.31).fract(); let id3 = (id * 191.7).fract();
    let fade = body * smooth(0.90, 0.855, s) * smooth(0.0, 0.03, v) * lerp(0.55, 1.0, smooth(-1.0, -0.55, zf)) * lerp(lerp(0.30, 0.85, smooth(0.40, 0.62, f(30.0, 36.0, 3))), 1.0, smooth(-0.55, -0.15, zf));
    let wb = 5.0 * fbm2(us * 1.3 + 3.0, tt * 1.3, 2); let radial = ((sb * 34.0 + wb).sin() * 0.5 + 0.5) * smooth(0.05, 0.35, edge) * smooth(0.75, 0.4, edge); let ring = ((edge * 44.0 + 1.7 * wb).sin() * 0.5 + 0.5) * smooth(0.4, 0.05, edge);
    o.h += fade * sz * (0.135 * sh - 0.034 * (-edge / 0.055).exp() + 0.0012 * ring + 0.0012 * radial + (id2 - 0.5) * 0.125 * sb + (id3 - 0.5) * 0.100 * (edge - 0.3) + 0.030 * (fbm2(us * 2.3 + 40.0, tt * 2.3, 2) - 0.5));
    let tone = lerp(1.0, 0.50 + 1.04 * id, fade * lerp(0.35, 1.0, smooth(-0.5, 0.1, zf))); o.c *= tone * lerp(1.0, 0.86 + 0.28 * mic, 0.8);
    o.c = mix(o.c, vec3(0.013, 0.017, 0.008), band * (0.84 + 0.14 * (1.0 - id2))); o.c = mix(o.c, vec3(0.020, 0.026, 0.022), up * (0.5 + 0.5 * id3)); o.c = mix(o.c, vec3(0.050, 0.045, 0.022), spk);
    // 上側有些鱗片反銀白光；每片後緣淡、片間凹處暗
    let patch = smooth(0.36, 0.62, f(13.0, 24.0, 3) + 0.14 * smooth(0.55, 0.30, zf)); let sil = fade * smooth(-0.05, 0.16, zf) * smooth(0.80, 0.48, zf) * (1.0 - band * 0.85) * (1.0 - up * 0.65) * smooth(0.56, 1.02, id2 * 0.82 + 0.38 * patch);
    // 反光集中在外緣一道細弧，往根部淡掉，被放射紋與細刮痕打散
    let arc = 0.52 + 0.50 * smooth(0.75, 0.10, edge + 0.22 * (mic - 0.5) + 0.05 * radial); let sil = sil * arc * (0.70 + 0.60 * fine); o.c = mix(o.c, mix(vec3(0.400, 0.375, 0.248), vec3(0.385, 0.400, 0.365), smooth(0.14, 0.56, zf + 0.3 * (n2 - 0.5))) * (0.72 + 0.5 * id3), sil * 0.84);
    o.silver = (sil * 0.62 + fade * 0.10 * smooth(0.7, 0.2, zf.abs())).min(1.0);
    let rim = gauss(edge - 0.028, 0.024) * fade * smooth(0.38, 0.70, fbm2(us * 2.1 + 21.0, tt * 2.1, 3)); o.c = mix(o.c, o.c * 1.5 + 0.035, rim * 0.60 * smooth(-0.75, -0.05, zf) * (1.0 - 0.8 * band));
    // 前一片壓在上面：影子落在它的下緣，光從上面來，所以下側寬而深、上側只有一線
    let lo = smooth(-0.35, 0.40, pb); let cast = fade * ((0.42 + 0.30 * lo) * (-prev / lerp(0.045, 0.115, lo)).exp()); o.c *= 1.0 - cast * lerp(0.62, 1.0, smooth(-0.8, -0.1, zf)); o.c *= lerp(1.0, 0.70 + 0.60 * fbm2(us * 1.9 + 7.0, tt * 1.9 + 3.0, 3), fade); o.ao *= lerp(1.0, 0.62 + 0.50 * id, fade * smooth(-0.35, 0.05, zf)) * (1.0 - 0.20 * band * fade); o.ao *= 1.0 - fade * 0.50 * (-prev / 0.12).exp(); o.rough = lerp(o.rough, 0.30 + 0.12 * id3 + 0.14 * smooth(0.35, 0.75, zf), fade);
    // 頭：上暗下淡、細碎斑駁，沒有鱗片
    if head > 0.0 || nape < 1.0 {
        let hy = zf + (f(9.0, 13.0, 2) - 0.5) * 0.24 + (n2 - 0.5) * 0.05; let mut hc = vec3(0.46, 0.40, 0.31); hc = mix(hc, vec3(0.395, 0.338, 0.262), smooth(-0.95, -0.50, hy)); hc = mix(hc, vec3(0.246, 0.268, 0.182), smooth(-0.35, 0.10, hy)); hc = mix(hc, vec3(0.086, 0.106, 0.078), smooth(0.08, 0.52, hy)); hc = mix(hc, vec3(0.028, 0.038, 0.034), smooth(0.48, 0.98, hy));
        let mot = smooth(0.40, 0.66, f(110.0, 110.0, 4)); let jw = smooth(0.0, -0.012, z - mouth(x)) * smooth(0.19, 0.13, x); hc *= lerp(0.76 + 0.42 * mot, 0.94 + 0.10 * mot, jw); hc *= 0.80 + 0.40 * fine; let dk = smooth(0.52, 0.64, f(44.0, 44.0, 4)); hc = mix(hc, vec3(0.040, 0.050, 0.036), dk * 0.38 * smooth(-0.5, 0.0, zf) * smooth(0.10, 0.17, x));
        // 眼後兩道斜暗紋、鰓蓋後上方的黑斑
        for (a, wd) in [(-0.34f32, 0.0052f32), (-0.05, 0.0045)] { let d = (z - (EYE.1 + a * (x - EYE.0) - 0.004)).abs(); hc = mix(hc, vec3(0.035, 0.045, 0.028), gauss(d, wd) * smooth(EYE.0 + 0.016, EYE.0 + 0.035, x) * smooth(0.215, 0.17, x) * 0.50 * (0.4 + mot)); }
        hc = mix(hc, vec3(0.018, 0.022, 0.016), gauss(vec2(x - 0.226, (z - 0.004) * 0.9).length(), 0.015) * 0.75 * (0.6 + 0.6 * mot));
        // 鰓蓋後緣的淡色軟膜、前鰓蓋淡線
        hc = mix(hc, vec3(0.48, 0.40, 0.30), smooth(-0.0065, -0.0025, op) * smooth(0.05, 0.02, z) * 0.70); hc = mix(hc, vec3(0.38, 0.38, 0.27), gauss(x - preop(z) + 0.0016, 0.0022) * smooth(0.060, 0.030, z) * 0.42 * (0.3 + mot));
        // 嘴邊與下頜泛粉
        let dm = z - mouth(x); let lip = gauss(dm + 0.003, 0.0075) * smooth(XC + 0.022, XC - 0.004, x); hc = mix(hc, vec3(0.40, 0.205, 0.155) * (0.75 + 0.5 * mot), lip * 0.72); let chin = smooth(0.0, -0.03, dm) * smooth(0.17, 0.10, x); hc = mix(hc, vec3(0.45, 0.305, 0.238) * (0.90 + 0.14 * mot), chin * 0.78);
        let pore = smooth(0.70, 0.78, f(330.0, 330.0, 2)); hc = mix(hc, vec3(0.05, 0.045, 0.03), pore * 0.5 * smooth(0.02, -0.03, dm.abs() - 0.03)); let tipd = smooth(0.030, 0.004, x) * smooth(0.0, 0.01, dm); hc = mix(hc, vec3(0.10, 0.085, 0.060), tipd * 0.5);
        let hk = 1.0 - body; o.c = mix(o.c, hc, hk); let vein = f(260.0, 260.0, 3); let pit = f(700.0, 700.0, 2); let cz = 0.0050; let Sc { h: csh, prev: cpr, id: cid, .. } = scale(s / cz + 0.8 * (f(60.0, 60.0, 2) - 0.5), v * len / cz + 0.8 * (f(55.0, 58.0, 2) - 0.5)); let chk = smooth(0.10, 0.14, x) * smooth(0.55, 0.20, zf) * smooth(0.004, -0.010, op); o.c *= lerp(1.0, 0.72 + 0.50 * cid, hk * chk); o.ao *= 1.0 - 0.52 * hk * chk * (-cpr / 0.18).exp(); o.h += hk * (lerp(1.0, 0.25, smooth(0.25, 0.60, zf)) * (0.00030 * (vein - 0.5) + 0.00022 * (pit - 0.5)) + cz * 0.105 * chk * csh); o.rough = lerp(o.rough, 0.30 + 0.14 * vein, hk); o.silver = lerp(o.silver, 0.10 * smooth(-0.6, 0.1, zf) * smooth(0.6, 0.2, zf), hk);
        let re = vec2(x - EYE.0, z - EYE.1).length(); o.c = mix(o.c, vec3(0.014, 0.017, 0.013), smooth(0.0182, 0.0160, re)); o.ao *= 1.0 - 0.55 * smooth(0.0205, 0.0155, re);
        for (nx, nz) in [(0.0445, 0.0165), (0.0535, 0.0205)] { let d = vec2(x - nx, z - nz).length(); let k = smooth(0.0030, 0.0018, d); o.c = mix(o.c, vec3(0.006, 0.006, 0.005), k); o.ao *= 1.0 - 0.8 * k; }
    }
    // 頭的底面：下顎骨內緣一道溝、鰓膜上幾條骨條，順著鰓蓋下緣往喉部收
    if x < 0.215 && zf < 0.0 { let fy = p.y / r.at(r.v_of_z((t + b) * 0.5)).y.max(1e-4); let wv = 0.05 * (n1 - 0.5);
        let d = fy - (0.66 - 1.3 * (x - 0.06).max(0.0) + wv); let g = smooth(0.012, 0.030, x) * smooth(0.150, 0.115, x) * smooth(-0.35, -0.6, zf); o.h -= 0.0011 * g * gauss(d, 0.055); o.h += 0.0012 * g * smooth(-0.05, 0.12, d); o.ao *= 1.0 - 0.50 * g * gauss(d + 0.02, 0.060); o.c = mix(o.c, o.c * vec3(0.72, 0.62, 0.58), 0.8 * g * gauss(d + 0.03, 0.09));
        let k = smooth(-0.045, -0.036, op) * smooth(-0.004, -0.009, op) * smooth(0.92, 0.75, fy) * smooth(0.16, 0.30, fy) * smooth(-0.45, -0.7, zf); let s1 = (op * 640.0 + 4.0 * wv).sin(); o.h += 0.00050 * k * s1; o.ao *= 1.0 - 0.32 * k * smooth(0.2, -1.0, s1); o.c = mix(o.c, vec3(0.47, 0.285, 0.225), 0.35 * k * smooth(0.1, -0.9, s1)); }
    // 鰓蓋縫的陰影
    if z < 0.085 { let g = smooth(0.082, 0.060, z) * smooth(-0.112, -0.092, z); o.ao *= 1.0 - 0.80 * g * smooth(-0.0010, 0.0006, op) * (-(op.max(0.0)) / 0.0065).exp(); }
    { let pr = x - preop(z); let g = smooth(0.060, 0.035, z) * smooth(-0.088, -0.070, z); o.ao *= 1.0 - 0.35 * g * gauss(pr - 0.0010, 0.0016); }
    o.c *= 0.90 + 0.20 * mic; o
}
pub fn run(dir: &str) {
    let ds = SMAX / W as f32; let mut us = vec![0f32; W + 2]; for i in 1..W + 2 { us[i] = us[i - 1] + ds / scale_size(i as f32 * ds); }
    let n = std::thread::available_parallelism().map_or(8, |x| (x.get() / 2).clamp(2, 14)); let us = &us;
    let cols: Vec<(Vec<Tx>, f32)> = std::thread::scope(|sc| { let hs: Vec<_> = (0..n).map(|k| sc.spawn(move || (k * W / n..(k + 1) * W / n).map(|i| { let s = (i as f32 + 0.5) * ds; let r = Ring::new(s); let l = r.len(); ((0..H).map(|j| texel(s, (j as f32 + 0.5) / H as f32, &r, us[i])).collect::<Vec<_>>(), l) }).collect::<Vec<_>>())).collect(); hs.into_iter().flat_map(|h| h.join().unwrap()).collect() });
    let (mut a, mut b) = (vec![0u8; W * H * 4], vec![0u8; W * H * 4]); let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; let srgb = |x: f32| q(if x < 0.0031308 { x * 12.92 } else { 1.055 * x.max(0.0).powf(1.0 / 2.4) - 0.055 });
    for i in 0..W { let (c, l) = &cols[i]; let (cl, cr) = (&cols[i.max(1) - 1].0, &cols[(i + 1).min(W - 1)].0); let dt = l / H as f32; for j in 0..H { let t = c[j]; let hs = (cr[j].h - cl[j].h) / (2.0 * ds); let ht = (c[(j + 1).min(H - 1)].h - c[j.max(1) - 1].h) / (2.0 * dt); let m = 1.0 / (1.0 + hs * hs + ht * ht).sqrt(); let k = (j * W + i) * 4;
        a[k] = srgb(t.c.x); a[k + 1] = srgb(t.c.y); a[k + 2] = srgb(t.c.z); a[k + 3] = q(t.silver); b[k] = q(0.5 - hs * m * 0.5); b[k + 1] = q(0.5 - ht * m * 0.5); b[k + 2] = q(t.ao); b[k + 3] = q(t.rough); } }
    for (f, d) in [("fish_col.png", &a), ("fish_nrm.png", &b)] { let p = format!("{dir}/{f}"); let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&p).unwrap()), W as u32, H as u32); e.set_color(png::ColorType::Rgba); e.set_compression(png::Compression::Balanced); e.write_header().unwrap().write_image_data(d).unwrap(); println!("{p} {} KB", std::fs::metadata(&p).unwrap().len() / 1024); }
}
