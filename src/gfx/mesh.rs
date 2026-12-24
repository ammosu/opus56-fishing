//! 網格資料與程序化基本形狀
use crate::math::*;
use bytemuck::{Pod, Zeroable};

#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Vtx { pub p: [f32; 3], pub n: [f32; 3], pub uv: [f32; 2], pub col: [f32; 4], pub mat: [f32; 4] }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Inst { pub m: [[f32; 4]; 3], pub tint: [f32; 4] }
impl Inst {
    pub fn new(m: Mat4, tint: [f32; 3], kind: f32) -> Self { let r = m.transpose(); Inst { m: [r.x_axis.to_array(), r.y_axis.to_array(), r.z_axis.to_array()], tint: [tint[0], tint[1], tint[2], kind] } }
    pub fn at(p: Vec3, yaw: f32, s: Vec3, tint: [f32; 3], kind: f32) -> Self { Self::new(Mat4::from_scale_rotation_translation(s, Quat::from_rotation_y(yaw), p), tint, kind) }
}
/// 材質：粗糙度、金屬、清漆、透光
#[derive(Clone, Copy)]
pub struct Mat { pub c: [f32; 3], pub r: f32, pub m: f32, pub coat: f32, pub tr: f32 }
pub const fn mat(c: [f32; 3], r: f32, m: f32, coat: f32, tr: f32) -> Mat { Mat { c, r, m, coat, tr } }

#[derive(Default, Clone)]
pub struct Mesh { pub v: Vec<Vtx>, pub i: Vec<u32> }
impl Mesh {
    pub fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2, m: &Mat, sway: f32) -> u32 {
        // 頂點色以平方根存（著色器平方回來），暗色比較不失真
        self.v.push(Vtx { p: p.to_array(), n: n.to_array(), uv: uv.to_array(), col: [m.c[0].sqrt(), m.c[1].sqrt(), m.c[2].sqrt(), sway], mat: [m.r, m.m, m.coat, m.tr] }); self.v.len() as u32 - 1
    }
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) { self.i.extend([a, b, c, a, c, d]); }
    /// 沿路徑掃出管子；r(t) 為半徑（可給橢圓）
    pub fn tube(&mut self, path: &[Vec3], r: impl Fn(f32) -> Vec2, seg: u32, m: &Mat, cap: bool) {
        let n = path.len(); let mut up = (path[1] - path[0]).normalize().any_orthonormal_vector(); let base = self.v.len() as u32;
        for k in 0..n {
            let t = (path[(k + 1).min(n - 1)] - path[k.saturating_sub(1)]).normalize_or(Vec3::Y);
            up = (up - t * up.dot(t)).normalize_or(t.any_orthonormal_vector()); let s = t.cross(up); let f = k as f32 / (n - 1) as f32; let q = r(f);
            for j in 0..=seg { let a = j as f32 / seg as f32 * std::f32::consts::TAU; let (sa, ca) = a.sin_cos();
                let d = s * ca * q.x + up * sa * q.y; let nn = (s * ca * q.y + up * sa * q.x).normalize_or(d.normalize_or(up)); self.vert(path[k] + d, nn, vec2(j as f32 / seg as f32, f), m, 0.0); }
        }
        let w = seg + 1;
        for k in 0..n as u32 - 1 { for j in 0..seg { let a = base + k * w + j; self.quad(a, a + 1, a + w + 1, a + w); } }
        if cap { for (k, s) in [(0usize, -1.0f32), (n - 1, 1.0)] { let t = (path[(k + 1).min(n - 1)] - path[k.saturating_sub(1)]).normalize_or(Vec3::Y) * s; let c = self.vert(path[k], t, vec2(0.5, 0.5), m, 0.0); let ring = base + k as u32 * w;
            for j in 0..seg { let p = self.v[(ring + j) as usize]; let q = self.v[(ring + j + 1) as usize]; let a = self.vert(Vec3::from(p.p), t, vec2(0.0, 0.0), m, 0.0); let b = self.vert(Vec3::from(q.p), t, vec2(0.0, 0.0), m, 0.0); self.i.extend([c, a, b]); } } }
    }
    /// 旋轉體：prof 為 (沿軸位置, 半徑)，軸為 +Z
    pub fn lathe(&mut self, prof: &[(f32, f32)], seg: u32, m: impl Fn(f32) -> Mat, squash: Vec2) {
        let base = self.v.len() as u32; let n = prof.len();
        for k in 0..n { let (z, r) = prof[k]; let a = prof[k.saturating_sub(1)]; let b = prof[(k + 1).min(n - 1)]; let (dz, dr) = (b.0 - a.0, b.1 - a.1); let mm = m(k as f32 / (n - 1) as f32);
            for j in 0..=seg { let t = j as f32 / seg as f32 * std::f32::consts::TAU; let (s, c) = t.sin_cos(); let nn = vec3(c * dz / squash.x, s * dz / squash.y, -dr).normalize_or(Vec3::Z); self.vert(vec3(c * r * squash.x, s * r * squash.y, z), nn, vec2(j as f32 / seg as f32, k as f32 / (n - 1) as f32), &mm, 0.0); } }
        let w = seg + 1; for k in 0..n as u32 - 1 { for j in 0..seg { let a = base + k * w + j; self.quad(a, a + w, a + w + 1, a + 1); } }
    }
    pub fn sphere(&mut self, c: Vec3, r: Vec3, seg: u32, m: &Mat, f: impl Fn(Vec3) -> f32) {
        let base = self.v.len() as u32; let h = seg / 2;
        let pt = |d: Vec3| c + d * r * f(d);
        for k in 0..=h { for j in 0..=seg { let a = j as f32 / seg as f32 * std::f32::consts::TAU; let b = k as f32 / h as f32 * std::f32::consts::PI; let d = vec3(b.sin() * a.cos(), b.cos(), b.sin() * a.sin());
            let e = 0.03; let t1 = d.any_orthonormal_vector(); let t2 = d.cross(t1); let nn = (pt((d + t1 * e).normalize()) - pt((d - t1 * e).normalize())).cross(pt((d + t2 * e).normalize()) - pt((d - t2 * e).normalize())).normalize_or(d); let nn = if nn.dot(d) < 0.0 { -nn } else { nn };
            self.vert(pt(d), nn, vec2(j as f32 / seg as f32, k as f32 / h as f32), m, 0.0); } }
        let w = seg + 1; for k in 0..h { for j in 0..seg { let a = base + k * w + j; self.quad(a, a + 1, a + w + 1, a + w); } }
    }
    /// 由三角形重算平滑法線；接縫處位置相同的頂點合在一起算
    pub fn smooth(&mut self) { let key = |p: [f32; 3]| p.map(|x| (x * 20000.0).round() as i32); let mut h: std::collections::HashMap<[i32; 3], Vec3> = Default::default();
        for t in self.i.chunks(3) { let p: [Vec3; 3] = std::array::from_fn(|k| Vec3::from(self.v[t[k] as usize].p)); let n = (p[1] - p[0]).cross(p[2] - p[0]); for k in t { *h.entry(key(self.v[*k as usize].p)).or_default() += n; } }
        for v in self.v.iter_mut() { let n = h.get(&key(v.p)).copied().unwrap_or(Vec3::Y).normalize_or(Vec3::Y); v.n = if n.dot(Vec3::from(v.n)) < 0.0 && v.uv[1] < 8.0 { -n } else { n }.to_array(); } }
    pub fn append(&mut self, o: &Mesh, m: Mat4) { let b = self.v.len() as u32; let nm = Mat3::from_mat4(m).inverse().transpose();
        for v in &o.v { let mut v = *v; v.p = m.transform_point3(Vec3::from(v.p)).to_array(); v.n = (nm * Vec3::from(v.n)).normalize_or(Vec3::Y).to_array(); self.v.push(v); } self.i.extend(o.i.iter().map(|i| i + b)); }
    pub fn boxy(&mut self, c: Vec3, h: Vec3, m: &Mat) { for (n, u) in [(Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::NEG_Y, Vec3::Z), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::X)] { let w = n.cross(u);
        let q: Vec<u32> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|&(a, b)| self.vert(c + (n + u * a + w * b) * h, n, vec2(a, b), m, 0.0)).collect(); self.quad(q[0], q[1], q[2], q[3]); } }
}
