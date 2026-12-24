//! 握竿的兩隻手臂：竿座的座標系、右前臂，以及左手捏著手把繞圈、拋竿時放開。純計算，測試也用得到。
use super::gear;
use crate::game::{Game, Phase};
use crate::math::*;

/// 竿座座標系：x 朝釣手左側、y 朝上、z 朝竿尖，原點在捲線器腳座上方的竿軸。握竿時手腕微轉，捲線器會往左偏一點
pub fn rod_frame(g: &Game) -> Mat4 {
    let tk = &g.w.tk; let d = (tk.rod[1] - tk.rod[0]).normalize(); let s0 = g.rod_side(); let s0 = (s0 - d * d.dot(s0)).normalize_or(Vec3::X); let u0 = s0.cross(d);
    let (s, c) = g.cant.sin_cos(); let (side, up) = (s0 * c - u0 * s, u0 * c + s0 * s); Mat4::from_cols((-side).extend(0.0), up.extend(0.0), d.extend(0.0), tk.rod[0].extend(1.0))
}
pub fn handle_frame(g: &Game, b: Mat4) -> Mat4 { b * Mat4::from_translation(vec3(0.0, -0.0105 - 0.066, -0.018)) * Mat4::from_rotation_x(g.handle_angle()) }
/// 由肩膀與手腕解出手肘，回傳手腕往手肘的方向；手腕離自然方向 wd 最多彎 45 度
fn forearm(w: Vec3, wd: Vec3, sh: Vec3, hint: Vec3) -> Vec3 {
    let v = sh - w; let l = v.length().clamp(0.12, 0.57); let v = v.normalize_or(Vec3::Z); let (fa, ua) = (0.28f32, 0.30f32); let x = ((l * l + fa * fa - ua * ua) / (2.0 * l)).clamp(-fa, fa);
    let hp = (hint - v * v.dot(hint)).normalize_or(Vec3::NEG_Y); (v * x + hp * (fa * fa - x * x).max(0.0).sqrt()).normalize_or(wd)
}
fn limit(wd: Vec3, arm: Vec3, most: f32) -> Vec3 { let an = wd.angle_between(arm); if an > most { Quat::from_rotation_arc(wd, arm).slerp(Quat::IDENTITY, 1.0 - most / an) * wd } else { arm } }
fn sleeve(w: Vec3, arm: Vec3, up: Vec3) -> Mat4 { let up = (up - arm * arm.dot(up)).normalize_or(Vec3::Y); Mat4::from_cols(up.cross(arm).extend(0.0), up.extend(0.0), arm.extend(0.0), w.extend(1.0)) }
/// 眼睛的位置（肩膀從這裡量）：蹲下撈魚時身體跟著鏡頭走，剛開始蹲的半秒內接過去
pub fn body(g: &Game) -> (Vec3, Quat) { let e = crate::game::eye(); (if g.phase == Phase::Scoop { e.lerp(g.cam.pos, smooth(0.0, 0.6, g.t)) } else { e }, Quat::from_rotation_y(-g.yaw)) }
/// 右手袖子
pub fn right_sleeve(g: &Game, b: Mat4) -> Mat4 {
    let (e, q) = body(g); let (w, wd) = gear::wrist(); let w = b.transform_point3(w); let wd = b.transform_vector3(wd).normalize();
    let arm = limit(wd, forearm(w, wd, e + q * vec3(0.21, -0.27, 0.10), q * vec3(0.45, -1.0, 0.25)), 0.785); sleeve(w, arm, b.y_axis.truncate())
}
const HINT: Vec3 = vec3(-0.45, -1.0, 0.0);
/// 左手的位置：握著時就在握丸上；放開時先沿著握丸的軸往外滑出，再往左下收回身側
fn left_at(g: &Game, b: Mat4) -> Vec3 {
    let (e, q) = body(g); let k = handle_frame(g, b).transform_point3(gear::KNOB); let s = 1.0 - g.lh;
    (k + b.x_axis.truncate() * 0.055 * smooth(0.0, 0.40, s)).lerp(e + q * vec3(-0.17, -0.66, -0.16), smooth(0.12, 1.0, s))
}
/// 左手肘該在哪（相對於眼睛、朝身體正面的座標）。`Game` 讓真正的手肘慢慢跟過去：上臂有重量，手繞小圈時手肘幾乎不動
pub fn left_elbow(g: &Game) -> Vec3 {
    let b = rod_frame(g); let (e, q) = body(g); let r = Quat::from_mat4(&b).normalize(); let (cw, cd) = gear::crank_wrist(); let w = left_at(g, b) + r * cw; q.inverse() * (w + forearm(w, r * cd, e + q * vec3(-0.20, -0.27, 0.06), q * HINT) * 0.28 - e)
}
/// 左手與左袖子。握著的時候握丸在手裡轉，手本身只跟著繞圈；手肘留在身側，所以手腕會隨圈數前後擺
pub fn left_hand(g: &Game, b: Mat4) -> Option<(Mat4, Mat4)> {
    if g.lh <= 0.0 { return None; }
    let (e, q) = body(g); let el = e + q * g.elbow; let p = left_at(g, b); let (x, r0) = (b.x_axis.truncate(), Quat::from_mat4(&b).normalize()); let (cw, cd) = gear::crank_wrist();
    // 繞握丸軸的轉動不費力，手跟著手肘轉（手肘幾乎在軸的正側面時方向不明確，就少轉一點）；剩下的交給手腕，超過 45 度才整隻手一起歪
    let flat = |v: Vec3| v - x * x.dot(v); let f = flat(el - p); let (u, v) = (flat(r0 * cd).normalize(), f.normalize_or(Vec3::Y)); let tw = u.cross(v).dot(x).atan2(u.dot(v)).clamp(-0.5, 1.9) * smooth(0.04, 0.22, f.length()); let mut r = Quat::from_axis_angle(x, tw) * r0;
    let wd = r * cd; let a = (el - p - r * cw).normalize_or(wd); let an = wd.angle_between(a); if an > 1e-3 { r = Quat::from_axis_angle(wd.cross(a).normalize_or(Vec3::Y), (an * 0.35).max(an - 0.70)) * r; }
    let h = Mat4::from_rotation_translation(r.normalize(), p); let w = p + r * cw; let wd = r * cd; Some((h, sleeve(w, limit(wd, (el - w).normalize_or(wd), 0.785), r * Vec3::Y)))
}
