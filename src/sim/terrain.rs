//! 湖岸與湖底高度。物理與畫面共用同一個函式。水面在 y=0。
use crate::math::*;
pub const LAKE_C: Vec2 = vec2(6.0, -58.0);

/// 到岸線的近似有號距離（正值在岸上）
pub fn shore(x: f32, z: f32) -> f32 { shore0(x, z).max(cape(x, z)) }
/// 右前方 50 公尺外的岬角（正值在陸上）。離拋投範圍很遠，不影響魚與餌
pub fn cape(x: f32, z: f32) -> f32 {
    let (a, b, p) = (vec2(88.0, -36.0), vec2(8.0, -65.0), vec2(x, z)); let ab = b - a; let k = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    lerp(13.0, 4.0, k) + 2.2 * noise2(x * 0.11 + 3.0, z * 0.11) + 0.8 * noise2(x * 0.4, z * 0.4 + 7.0) - p.distance(a + ab * k)
}
/// 不含岬角的湖岸：原有的石頭與草木照它擺，亂數順序才不會變
pub fn shore0(x: f32, z: f32) -> f32 {
    let d = vec2(x, z) - LAKE_C;
    let r = d.length().max(0.01);
    let (c, s) = (d.x / r, d.y / r); // s=+1 是玩家這側
    // 湖的形狀：左右較寬、對岸有凸出的岬角
    let mut rad = 57.0 + 26.0 * c * c + 5.0 * noise2(c * 2.1 + 9.0, s * 2.1) + 3.0 * noise2(c * 5.3 + 2.0, s * 5.3 + 4.0) + 1.1 * noise2(c * 14.0, s * 14.0 + 1.0) + 0.45 * noise2(c * 41.0, s * 41.0);
    // 玩家站的小岬角：固定讓原點離水約 0.9 公尺
    let w = (-((x * x) / 22.0)).exp() * smooth(0.6, 0.95, s);
    let want = LAKE_C.distance(vec2(0.0, 0.0)) - 0.9 + 0.25 * noise2(x * 1.3, 5.0);
    rad = lerp(rad, want, w);
    r - rad
}
pub fn height(x: f32, z: f32) -> f32 {
    let d = shore(x, z);
    if d > 0.0 {
        let base = 0.33 * (1.0 - (-d * 1.6).exp()) + 0.035 * d + 0.0009 * d * d;
        base + 0.07 * fbm2(x * 0.9, z * 0.9, 4) * smooth(0.0, 1.5, d) + smooth(12.0, 60.0, d) * 3.0 * (0.4 + fbm2(x * 0.04, z * 0.04, 4))
    } else {
        let w = -d;
        let deep = 0.42 * (1.0 - (-w * 1.4).exp()) + 3.6 * (1.0 - (-(w / 11.0).powf(1.35)).exp());
        -deep + (0.28 * fbm2(x * 0.33, z * 0.33, 4) + 0.05 * fbm2(x * 2.3, z * 2.3, 3)) * smooth(0.3, 5.0, w)
    }
}
pub fn normal(x: f32, z: f32, e: f32) -> Vec3 {
    vec3(height(x - e, z) - height(x + e, z), 2.0 * e, height(x, z - e) - height(x, z + e)).normalize()
}
/// 遮蔽物：沉木與石頭附近，魚喜歡待的位置（x, z, 半徑, 強度）
pub const COVERS: [(f32, f32, f32, f32); 6] = [(-6.5, -9.0, 2.2, 1.0), (4.6, -13.5, 2.0, 0.9), (-2.0, -18.0, 2.5, 0.7), (9.5, -20.0, 3.0, 1.0), (-11.0, -17.0, 3.0, 0.9), (1.8, -27.0, 3.0, 0.6)];
pub fn cover_at(x: f32, z: f32) -> f32 {
    COVERS.iter().map(|c| c.3 * (-((x - c.0).powi(2) + (z - c.1).powi(2)) / (c.2 * c.2)).exp()).fold(0.0, f32::max)
}

/// 石頭：位置、轉角、縮放、色偏。畫面與碰撞用同一份；r 必須是剛用 42 起頭的亂數，順序不能動，否則整個場景會重排
pub struct Rock { pub p: Vec3, pub yaw: f32, pub sc: Vec3, pub tint: [f32; 3] }
pub fn rocks(r: &mut Rng) -> [Vec<Rock>; 4] {
    std::array::from_fn(|s| {
        let mut v: Vec<Rock> = vec![];
        for _ in 0..50 { let a = r.r(0.0, 6.28); let (x, z) = if v.len() < 5 { (r.r(-5.0, 6.0), r.r(-1.6, 1.0)) } else { (6.0 + a.cos() * r.r(48.0, 88.0), -58.0 + a.sin() * r.r(48.0, 66.0)) }; let d = shore0(x, z); if d.abs() > 1.6 || (x.abs() < 0.9 && z > -1.5) { continue; } let sc = r.r(0.12, 0.55) * if v.len() > 5 { 1.8 } else { 1.0 }; let g = height(x, z); v.push(Rock { p: vec3(x, g - sc * 0.15, z), yaw: a, sc: vec3(sc * r.r(0.8, 1.4), sc * r.r(0.7, 1.2), sc), tint: std::array::from_fn(|_| r.r(0.85, 1.1)) }); }
        // 遮蔽物旁的石頭
        if s < 2 { for c in COVERS { let (x, z) = (c.0 + r.r(-1.5, 1.5), c.1 + r.r(-1.5, 1.5)); let sc = r.r(0.4, 1.1); v.push(Rock { p: vec3(x, height(x, z), z), yaw: r.r(0.0, 6.28), sc: Vec3::splat(sc), tint: [1.0; 3] }); } }
        if s == 2 { v.push(Rock { p: vec3(-0.95, 0.02, -1.55), yaw: 0.6, sc: vec3(0.62, 0.72, 0.5), tint: [1.0; 3] });
            // 露出水面的大石：一路坐到湖底，腳邊堆兩塊小的
            v.push(Rock { p: vec3(-8.3, -1.18, -10.7), yaw: 1.6, sc: vec3(1.45, 2.50, 1.15), tint: [1.0; 3] }); for (x, z, y, sc) in [(-9.3, -9.5, 0.7, vec3(0.85, 0.9, 0.8)), (-9.6, -11.4, 2.4, vec3(1.0, 1.1, 0.9))] { v.push(Rock { p: vec3(x, height(x, z) + 0.12, z), yaw: y, sc, tint: [0.95; 3] }); } }
        v
    })
}
/// 沉木：（位置、轉角、縮放、梢端抬高的角度），樹幹中心線由 log_path 給。岸邊那根根部擱在岸上、梢端斜進水裡；另外兩根根部沉在湖底、梢端斜著往水面翹
pub type Log = (Vec3, f32, f32, f32);
pub const LOGS: [Log; 3] = [(vec3(2.1, -0.08, -1.35), 0.32, 1.0, -0.085), (vec3(-6.3, -1.05, -8.4), 1.1, 1.35, 0.24), (vec3(9.2, -2.24, -19.0), 2.2, 1.5, 0.43)];
pub fn log_rot(l: Log) -> Quat { Quat::from_rotation_y(l.1) * Quat::from_rotation_z(l.3) }
/// 樹幹中心線上一點的世界座標
pub fn log_at(l: Log, x: Vec3) -> Vec3 { l.0 + log_rot(l) * (x * l.2) }
pub fn log_path(r: &mut Rng) -> Vec<Vec3> { let mut p = vec3(-1.8, 0.0, 0.0); (0..14).map(|_| { let q = p; p += vec3(0.28, r.r(-0.03, 0.03), r.r(-0.06, 0.06)); q }).collect() }

enum Shape { Rock { inv: Quat, ax: Vec3 }, Log { pts: Vec<(Vec3, f32)> } }
struct Solid { c: Vec3, bound: f32, shape: Shape }
fn solids() -> &'static [Solid] {
    static S: std::sync::OnceLock<Vec<Solid>> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        let mut v = vec![];
        for r in rocks(&mut Rng::new(42)).iter().flatten() { let ax = r.sc * vec3(1.0, 0.62, 0.8) * 0.95; if vec2(r.p.x, r.p.z).length() < 40.0 { v.push(Solid { c: r.p, bound: ax.max_element(), shape: Shape::Rock { inv: Quat::from_rotation_y(-r.yaw), ax } }); } }
        let path = log_path(&mut Rng::new(3));
        for l in LOGS { let sc = l.2; let pts: Vec<(Vec3, f32)> = path.iter().enumerate().map(|(i, x)| (log_at(l, *x), (0.17 - 0.07 * i as f32 / 13.0) * sc)).collect(); v.push(Solid { c: (pts[0].0 + pts[13].0) * 0.5, bound: 2.2 * sc, shape: Shape::Log { pts } }); }
        v
    })
}
/// 把一點挪到離石頭、沉木至少 r 公尺的地方（魚的窩用）：水平往外推，留在湖底上方
pub fn clear(mut p: Vec3, r: f32) -> Vec3 {
    for _ in 0..40 { let Some((d, n)) = solid(p, r) else { break }; let h = vec3(n.x, 0.0, n.z).normalize_or(Vec3::Z); p += h * (r - d).clamp(0.03, 0.20); p.y = p.y.max(height(p.x, p.z) + 0.35).min(-0.35); }
    p
}
/// 離最近的石頭或沉木表面多遠（負值在裡面）與往外的方向；reach 以外不算
/// 從 t 看到 p 的視線有沒有被石頭、沉木或岸邊擋住（鏡頭選位用）
pub fn blocked(t: Vec3, p: Vec3) -> bool { (1..=12).any(|i| { let q = t.lerp(p, i as f32 / 12.0); solid(q, 0.14).is_some() || height(q.x, q.z) > q.y - 0.05 }) }
/// 繞著 t 找一個看得清楚的鏡位：先用原本的 o，再換到對面，再往兩旁轉；都被擋就用原本的
pub fn vantage(t: Vec3, o: Vec3, toward: Vec3, y: f32) -> Vec3 {
    let at = |o: Vec3| { let p = t + o; vec3(p.x, y, p.z) }; let eye = vec3(t.x, y.max(0.12), t.z); let m = o - toward.cross(Vec3::Y) * (2.0 * o.dot(toward.cross(Vec3::Y)));
    [(o, 0.0f32), (m, 0.0), (o, 0.5), (m, -0.5), (o, -0.5), (m, 0.5), (o, 1.0), (m, -1.0)].into_iter().map(|(o, a)| at(Quat::from_rotation_y(a) * o)).find(|p| !blocked(eye, *p)).unwrap_or(at(o))
}
/// 拍躍出水面用：離目標 r 公尺、不擋線也不撞石頭的角度裡，挑背後水面最開闊的（背景是遠岸與天空，不是一堵草牆）
pub fn vista(t: Vec3, r: f32, toward: Vec3, y: f32) -> Vec3 {
    let eye = vec3(t.x, y.max(0.12), t.z); let mut best = (f32::MIN, None);
    for a in [80.0f32, -80.0, 100.0, -100.0, 62.0, -62.0, 48.0, -48.0, 125.0, -125.0] {
        let o = Quat::from_rotation_y(a.to_radians()) * -toward; let q = t + o * r; let p = vec3(q.x, y, q.z);
        if height(p.x, p.z) > -0.12 || blocked(eye, p) { continue; }
        // 正中與左右各一道視線，取最近的岸；超過 70 公尺一律算夠開闊
        let open = [-0.28f32, 0.0, 0.28].iter().map(|w| { let d = Quat::from_rotation_y(*w) * -o; (1..=35).map(|i| i as f32 * 2.0).find(|s| shore(t.x + d.x * s, t.z + d.z * s) > 0.0).unwrap_or(72.0) }).sum::<f32>() / 3.0;
        let k = open - 0.12 * (a.abs() - 75.0).abs(); if k > best.0 { best = (k, Some(p)); }
    }
    best.1.unwrap_or_else(|| vantage(t, toward.cross(Vec3::Y) * r, toward, y))
}
pub fn solid(p: Vec3, reach: f32) -> Option<(f32, Vec3)> {
    let mut best: Option<(f32, Vec3)> = None;
    for s in solids() {
        if (p - s.c).length_squared() > (s.bound + reach).powi(2) { continue; }
        let (d, n) = match &s.shape {
            Shape::Rock { inv, ax } => { let q = *inv * (p - s.c); let a = q / *ax; let b = a / *ax; let (k0, k1) = (a.length(), b.length().max(1e-4)); (k0 * (k0 - 1.0) / k1, inv.inverse() * b.normalize_or(Vec3::Y)) }
            Shape::Log { pts } => { let mut m = (1e9f32, Vec3::Y); for w in pts.windows(2) { let (a, b) = (w[0].0, w[1].0); let ab = b - a; let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0); let e = p - (a + ab * t); let l = e.length(); let d = l - lerp(w[0].1, w[1].1, t); if d < m.0 { m = (d, e / l.max(1e-5)); } } m }
        };
        if d < reach && best.is_none_or(|b| d < b.0) { best = Some((d, n)); }
    }
    best
}
