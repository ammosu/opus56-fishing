//! 渲染器：HDR 前向、陰影、平面反射、折射水面、水滴、後製。
pub mod fishmesh;
pub mod hands;
mod lens;
pub mod arms;
pub mod timer;
pub mod tier;
#[cfg(not(target_arch = "wasm32"))]
pub mod bake; pub mod foliage; pub mod gear; pub mod mesh; pub mod models;
use crate::{game::*, hud::*, math::*, sim::{tackle::*, *}};
use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};
use glam::camera::rh::proj::directx as proj;
use mesh::*;
use wgpu::*;

/// 左手的四個模型：捏著、張開三分之一、三分之二、全開
const LEFT: [usize; 4] = [11, 13, 14, 15];
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals { vp: Mat4, ivp: Mat4, pvp: Mat4, view: Mat4, refl_vp: Mat4, shadow: [Mat4; 3], cam: [f32; 4], sun: [f32; 4], sun_col: [f32; 4], screen: [f32; 4], jitter: [f32; 4], ripple: [f32; 4], lens: [f32; 4], flags: [f32; 4], shadow_sz: [f32; 4], wind: [f32; 4], waves: [[f32; 4]; 24], occ: [[f32; 4]; 18] }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
struct FishU { fr: [[f32; 4]; 48], prv: [[f32; 4]; 16], fin: [[f32; 4]; 9], a: [f32; 4], b: [f32; 4] }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
struct DropV { p: [f32; 4], v: [f32; 4], e: [f32; 4] }
const FILMV: usize = 90_000;

pub const HDR: TextureFormat = TextureFormat::Rgba16Float;
/// 細波貼圖：邊長（公尺）、像素、mip 數
pub const WL: [f32; 2] = [6.3, 1.7]; const WN: u32 = 512; const WM: u32 = 7;
const VEL: TextureFormat = TextureFormat::Rg16Float;
const NRM: TextureFormat = TextureFormat::Rgba8Unorm;
const DEP: TextureFormat = TextureFormat::Depth32Float;
const SHSZ: u32 = 2048;
/// 焦散貼圖邊長、水下微粒數
const CAU: u32 = 512; const MOTES: u32 = 4200;
const MAXFISH: usize = 8;

struct Batch { vb: Buffer, ib: Buffer, n: u32, inst: Buffer, cells: Vec<(Vec3, f32, u32, u32)>, shadow: bool, /// 整批的最低與最高點：整批在水下或水上時，有些趟可以整批跳過
    y: (f32, f32), /// 草木才可以在低畫質疏化；石頭與沉木有碰撞，不能少
    plant: bool }
/// 每格更新的零件（剛體）
struct Part { vb: Buffer, ib: Buffer, n: u32, inst: Buffer, prev: Buffer, was: Option<Mat4>, on: bool }
struct Tex { v: TextureView, t: Texture }
struct Targets { w: u32, h: u32, color: Tex, vel: Tex, nrm: Tex, depth: Tex, color2: Tex, depth2: Tex, rc: Tex, rv: Tex, rn: Tex, rd: Tex, screen_bg: BindGroup, hist: [Tex; 2], taa_bg: [BindGroup; 2], post_bg: [BindGroup; 3], taa_dof: [BindGroup; 2], lens: lens::LensT }

pub struct Renderer {
    pub dev: Device, pub q: Queue, pub fmt: TextureFormat,
    bgl0: BindGroupLayout, bgl_scr: BindGroupLayout, bgl_taa: BindGroupLayout, bgl_hud: BindGroupLayout, bgl_fish: BindGroupLayout,
    p: Pipes, gbuf: [Buffer; 5], gbg: [BindGroup; 5], gbg_sky: BindGroup, ripple: Texture,
    batches: Vec<Batch>, cull: [[Vec4; 5]; 5], eye: Vec3, parts: Vec<Part>, fish_vb: Buffer, fish_ib: Buffer, fish_n: u32, fish_u: Buffer, fish_bg: BindGroup, rill: Texture, rill_buf: Vec<u8>,
    dyn_vb: Buffer, dyn_ib: Buffer, dyn_n: u32, /// 接觸遮蔽用的膠囊：每兩格一根（端點＋半徑、端點＋對象 1 魚 2 手）
    occ: [[f32; 4]; 18], rod_n: u32, one: Buffer, rod_prev: Buffer, wv: Waves, cau: TextureView, cau_ib: Buffer, water_vb: Buffer, water_ib: Buffer, water_n: u32, drops: Buffer, ndrops: u32, film: Buffer, nfilm: u32,
    shadow_v: [TextureView; 3], hud_vb: Buffer, hud_bg: BindGroup, hud_n: u32, pub hud: Hud,
    tg: Option<Targets>, prev_vp: Mat4, prev_j: Vec2, last: Option<(Vec3, Vec3, f32)>, stills: u32, pub still: bool, pub frame: u64, pub exposure: f32, ripple_buf: Vec<u16>, /// 遠景陰影上次畫的投影：中低畫質隔幾格才重畫
    far: Mat4,
    /// 畫質 0 低、1 中、2 高；auto 開著時太慢會自動降級
    pub quality: u8, pub auto: bool, under: bool, out: (u32, u32), tier: tier::Tier, pub timer: Option<timer::Timer>,
}
struct Waves { list: [[[f32; 4]; 64]; 2], om: [[f32; 64]; 2], ub: [Buffer; 2], views: [Vec<TextureView>; 2], bg: [Vec<BindGroup>; 2], gen_: RenderPipeline, mip: RenderPipeline, skyv: Vec<TextureView>, sky_bg: Vec<BindGroup> }
struct Pipes { mesh: RenderPipeline, fish: RenderPipeline, mesh_s: RenderPipeline, fish_s: RenderPipeline, water: RenderPipeline, drops: RenderPipeline, soft: RenderPipeline, film: RenderPipeline, sky: RenderPipeline, fog: RenderPipeline, fin: RenderPipeline, hud: RenderPipeline, taa: RenderPipeline, skymap: RenderPipeline, caustic: RenderPipeline, beam: RenderPipeline, mote: RenderPipeline, lens: lens::Lens }

#[cfg(not(target_arch = "wasm32"))]
fn src(name: &str, built_in: &str) -> String { std::fs::read_to_string(format!("{}/src/gfx/shaders/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|_| built_in.into()) }
#[cfg(target_arch = "wasm32")]
fn src(_: &str, built_in: &str) -> String { built_in.into() }
macro_rules! shader { ($n:literal) => { src($n, include_str!(concat!("shaders/", $n))) } }

#[inline(always)]
pub fn half(f: f32) -> u16 { let b = f.to_bits(); let a = f32::from_bits(b & 0x7fff_ffff); // 沒有分支才能向量化；很小的數用加法對齊，若用乘法會產生非正規數，反而慢好幾倍
    let small = (a + 0.5).to_bits().wrapping_sub(0x3f00_0000); let big = (a.to_bits() >> 13).wrapping_sub(112 << 10).min(0x7bff); (if a < 6.103_515_6e-5 { small } else { big }) as u16 | ((b >> 16) & 0x8000) as u16 }

fn vbl<'a>(stride: u64, step: VertexStepMode, a: &'a [VertexAttribute]) -> Option<VertexBufferLayout<'a>> { Some(VertexBufferLayout { array_stride: stride, step_mode: step, attributes: a }) }
fn buf(d: &Device, data: &[u8], u: BufferUsages) -> Buffer { use wgpu::util::DeviceExt; d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: data, usage: u }) }
fn ebuf(d: &Device, size: u64, u: BufferUsages) -> Buffer { d.create_buffer(&BufferDescriptor { label: None, size, usage: u | BufferUsages::COPY_DST, mapped_at_creation: false }) }
fn tex(d: &Device, w: u32, h: u32, f: TextureFormat, u: TextureUsages) -> Tex { let t = d.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: f, usage: u, view_formats: &[] , texture_binding_view_dimension: None }); Tex { v: t.create_view(&Default::default()), t } }

pub fn sun_dir() -> Vec3 { vec3(-0.27, 0.150, -1.0).normalize() }

impl Renderer {
    pub fn new(dev: Device, q: Queue, fmt: TextureFormat, w: u32, h: u32) -> Self {
        let vf = ShaderStages::VERTEX_FRAGMENT;
        let ub = |b: u32, dynamic: bool| BindGroupLayoutEntry { binding: b, visibility: vf, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: None }, count: None };
        let tx = |b: u32, st: TextureSampleType, d: TextureViewDimension| BindGroupLayoutEntry { binding: b, visibility: vf, ty: BindingType::Texture { sample_type: st, view_dimension: d, multisampled: false }, count: None };
        let sm = |b: u32, t: SamplerBindingType| BindGroupLayoutEntry { binding: b, visibility: vf, ty: BindingType::Sampler(t), count: None };
        let fl = TextureSampleType::Float { filterable: true }; let d2 = TextureViewDimension::D2;
        let mk = |e: &[BindGroupLayoutEntry]| dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: e });
        let bgl0 = mk(&[ub(0, false), sm(1, SamplerBindingType::Filtering), sm(2, SamplerBindingType::Filtering), sm(3, SamplerBindingType::Comparison), tx(4, TextureSampleType::Depth, TextureViewDimension::D2Array), tx(5, fl, d2), tx(6, fl, d2), tx(7, fl, d2), tx(8, fl, d2), tx(9, fl, d2), tx(10, fl, d2)]);
        let bgl_scr = mk(&[tx(0, fl, d2), tx(1, TextureSampleType::Depth, d2), tx(2, fl, d2)]);
        let bgl_taa = mk(&[tx(0, fl, d2), tx(1, TextureSampleType::Depth, d2), tx(2, fl, d2), tx(3, fl, d2)]);
        let bgl_fish = mk(&[ub(0, true), tx(1, fl, d2), tx(2, fl, d2), tx(3, fl, d2)]);
        let bgl_hud = mk(&[tx(0, fl, d2), sm(1, SamplerBindingType::Filtering)]);
        let p = Self::pipes(&dev, fmt, &bgl0, &bgl_scr, &bgl_fish, &bgl_hud, &bgl_taa);

        // 固定資源
        let samp = |a: AddressMode, cmp: Option<CompareFunction>, aniso: u16| dev.create_sampler(&SamplerDescriptor { address_mode_u: a, address_mode_v: a, address_mode_w: a, mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: if cmp.is_some() { MipmapFilterMode::Nearest } else { MipmapFilterMode::Linear }, compare: cmp, anisotropy_clamp: aniso, ..Default::default() });
        let (s0, s1, s2) = (samp(AddressMode::Repeat, None, 8), samp(AddressMode::ClampToEdge, None, 1), samp(AddressMode::ClampToEdge, Some(CompareFunction::GreaterEqual), 1));
        let shadow_t = dev.create_texture(&TextureDescriptor { label: Some("shadow"), size: Extent3d { width: SHSZ, height: SHSZ, depth_or_array_layers: 3 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: DEP, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None });
        let shadow_v = std::array::from_fn(|i| shadow_t.create_view(&TextureViewDescriptor { dimension: Some(d2), base_array_layer: i as u32, array_layer_count: Some(1), ..Default::default() }));
        let shadow_all = shadow_t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
        let dummy = dev.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: 1, height: 1, depth_or_array_layers: 3 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: DEP, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None }).create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
        let gn = water::GN as u32;
        let ripple = tex(&dev, gn, gn, HDR, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
        let noise = Self::leaves(&dev, &q); let (wgen, wfull) = Self::waves(&dev);
        let gbuf: [Buffer; 5] = std::array::from_fn(|_| ebuf(&dev, size_of::<Globals>() as u64, BufferUsages::UNIFORM));
        let cau = tex(&dev, CAU, CAU, HDR, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).v;
        let mkg = |i: usize, sky: &TextureView, cau: &TextureView| dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &bgl0, entries: &[BindGroupEntry { binding: 0, resource: gbuf[i].as_entire_binding() }, BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&s0) }, BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&s1) }, BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&s2) }, BindGroupEntry { binding: 4, resource: BindingResource::TextureView(if i < 2 { &shadow_all } else { &dummy }) }, BindGroupEntry { binding: 5, resource: BindingResource::TextureView(&ripple.v) }, BindGroupEntry { binding: 6, resource: BindingResource::TextureView(&noise) }, BindGroupEntry { binding: 7, resource: BindingResource::TextureView(&wfull[0]) }, BindGroupEntry { binding: 8, resource: BindingResource::TextureView(&wfull[1]) }, BindGroupEntry { binding: 9, resource: BindingResource::TextureView(sky) }, BindGroupEntry { binding: 10, resource: BindingResource::TextureView(cau) }] });
        let gbg = std::array::from_fn(|i| mkg(i, &wfull[2], &cau)); let gbg_sky = mkg(0, &noise, &noise);

        let (fv, fi) = fishmesh::build();
        let fish_u = ebuf(&dev, 1536 * MAXFISH as u64, BufferUsages::UNIFORM);
        let (fc, fn_) = (Self::png(&dev, &q, "fish_col.png", include_bytes!("../../assets/fish_col.png"), TextureFormat::Rgba8UnormSrgb), Self::png(&dev, &q, "fish_nrm.png", include_bytes!("../../assets/fish_nrm.png"), TextureFormat::Rgba8Unorm));
        let rill = tex(&dev, crate::sim::rill::W as u32, crate::sim::rill::H as u32, TextureFormat::R8Unorm, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
        let fish_bg = dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &bgl_fish, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::Buffer(BufferBinding { buffer: &fish_u, offset: 0, size: BufferSize::new(size_of::<FishU>() as u64) }) }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&fc) }, BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&fn_) }, BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&rill.v) }] });
        let (ft, fw, fh) = Self::font(&dev, &q);
        let hud_bg = dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &bgl_hud, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&ft) }, BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&s1) }] });
        // 水面格網：放射狀
        let (mut wv, mut wi) = (vec![], vec![]); let (na, nr) = (256u32, 240u32);
        for k in 0..=nr { let r = if k == 0 { 0.0 } else { 0.05 * ((k as f32 / nr as f32) * 9.2).exp() }; for j in 0..na { let a = (j as f32 + 0.5 * (k % 2) as f32) / na as f32 * std::f32::consts::TAU; wv.push([a.cos() * r, a.sin() * r]); } }
        for k in 0..nr { for j in 0..na { let a = k * na + j; let b = k * na + (j + 1) % na; wi.extend([a, b, b + na, a, b + na, a + na]); } }
        let ci: Vec<u32> = (0..256u32 * 256).flat_map(|k| { let a = k / 256 * 257 + k % 256; [a, a + 1, a + 258, a, a + 258, a + 257] }).collect();
        let (v, i) = (BufferUsages::VERTEX, BufferUsages::INDEX);
        let mut r = Renderer { cau, cau_ib: buf(&dev, cast_slice(&ci), i), batches: vec![], cull: [[Vec4::ZERO; 5]; 5], eye: Vec3::ZERO, parts: vec![], fish_vb: buf(&dev, cast_slice(&fv), v), fish_ib: buf(&dev, cast_slice(&fi), i), fish_n: fi.len() as u32, fish_u, fish_bg,
            occ: [[0.0; 4]; 18], dyn_vb: ebuf(&dev, 1 << 20, v), dyn_ib: ebuf(&dev, 1 << 20, i), dyn_n: 0, rod_n: 0, wv: wgen, rod_prev: buf(&dev, bytes_of(&Inst::new(Mat4::IDENTITY, [1.0; 3], 0.0)), v | BufferUsages::COPY_DST), one: buf(&dev, bytes_of(&Inst::new(Mat4::IDENTITY, [1.0; 3], 0.0)), v), water_vb: buf(&dev, cast_slice(&wv), v), water_ib: buf(&dev, cast_slice(&wi), i), water_n: wi.len() as u32,
            drops: ebuf(&dev, ((spray::MAX + spray::MAX_TH) * size_of::<DropV>()) as u64, v), ndrops: 0, film: ebuf(&dev, (FILMV * size_of::<DropV>()) as u64, v), nfilm: 0, shadow_v, hud_vb: ebuf(&dev, 1 << 19, v), hud_bg, hud_n: 0, hud: Hud::new(fw, fh), tg: None, prev_vp: Mat4::IDENTITY, prev_j: Vec2::ZERO, last: None, stills: 0, still: false, frame: 0, exposure: 1.0, ripple_buf: vec![0; (gn * gn * 4) as usize], far: Mat4::IDENTITY, quality: Self::env_quality().unwrap_or(2), auto: false, under: false, out: (w, h), tier: tier::Tier::default(), timer: None,
            p, gbuf, gbg, gbg_sky, ripple: ripple.t, rill: rill.t, rill_buf: vec![], bgl0, bgl_scr, bgl_taa, bgl_hud, bgl_fish, dev, q, fmt };
        r.scene(); r.resize(w, h); r
    }
    pub fn reload(&mut self) { self.p = Self::pipes(&self.dev, self.fmt, &self.bgl0, &self.bgl_scr, &self.bgl_fish, &self.bgl_hud, &self.bgl_taa); }

    fn pipes(dev: &Device, fmt: TextureFormat, bgl0: &BindGroupLayout, scr: &BindGroupLayout, fish: &BindGroupLayout, hud: &BindGroupLayout, taa: &BindGroupLayout) -> Pipes {
        let common = shader!("common.wgsl");
        let sh = |n: &str, s: String, c: bool| dev.create_shader_module(ShaderModuleDescriptor { label: Some(n), source: ShaderSource::Wgsl(if c { format!("{common}\n{s}") } else { s }.into()) });
        let (m_mesh, m_fish, m_water, m_drops, m_post, m_hud) = (sh("mesh", shader!("mesh.wgsl"), true), sh("fish", shader!("fish.wgsl"), true), sh("water", shader!("water.wgsl"), true), sh("drops", shader!("drops.wgsl"), true), sh("post", shader!("post.wgsl"), true), sh("hud", shader!("hud.wgsl"), false));
        let m_lens = sh("lens", shader!("lens.wgsl"), true); let (m_taa, m_cau, m_murk) = (sh("taa", shader!("taa.wgsl"), true), sh("caustic", shader!("caustic.wgsl"), true), sh("murk", shader!("murk.wgsl"), true));
        let lay = |g: &[Option<&BindGroupLayout>]| dev.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: g, immediate_size: 0 });
        let lt = lay(&[Some(bgl0), Some(taa)]); let (l0, ls, lf, lh) = (lay(&[Some(bgl0)]), lay(&[Some(bgl0), Some(scr)]), lay(&[Some(bgl0), Some(fish)]), lay(&[Some(hud)]));
        let va = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 4 => Float32x4];
        let pa = vertex_attr_array![9 => Float32x4, 10 => Float32x4, 11 => Float32x4];
        let ia = vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
        let fa = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4];
        let wa = vertex_attr_array![0 => Float32x2]; let da = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4]; let ha = vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];
        let vm = [vbl(size_of::<Vtx>() as u64, VertexStepMode::Vertex, &va), vbl(size_of::<Inst>() as u64, VertexStepMode::Instance, &ia), vbl(size_of::<Inst>() as u64, VertexStepMode::Instance, &pa)];
        let vfi = [vbl(size_of::<fishmesh::FV>() as u64, VertexStepMode::Vertex, &fa)]; let vw = [vbl(8, VertexStepMode::Vertex, &wa)]; let vd = [vbl(48, VertexStepMode::Instance, &da)]; let vf = [vbl(48, VertexStepMode::Vertex, &da)]; let vh = [vbl(32, VertexStepMode::Vertex, &ha)];
        let full = [Some(HDR.into()), Some(VEL.into()), Some(NRM.into())];
        let blend = [Some(ColorTargetState { format: HDR, blend: Some(BlendState { color: BlendComponent { src_factor: BlendFactor::SrcAlpha, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add }, alpha: BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add } }), write_mask: ColorWrites::ALL }), Some(ColorTargetState { format: VEL, blend: None, write_mask: ColorWrites::empty() }), Some(ColorTargetState { format: NRM, blend: None, write_mask: ColorWrites::empty() })];
        let off = |f: TextureFormat| Some(ColorTargetState { format: f, blend: None, write_mask: ColorWrites::empty() }); let one = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let add = [Some(ColorTargetState { format: HDR, blend: Some(BlendState { color: one, alpha: one }), write_mask: ColorWrites::ALL }), off(VEL), off(NRM)]; let mote = [blend[0].clone(), Some(VEL.into()), off(NRM)];
        let out = [Some(ColorTargetState { format: fmt, blend: None, write_mask: ColorWrites::ALL })]; let outb = [Some(ColorTargetState { format: fmt, blend: Some(BlendState::ALPHA_BLENDING), write_mask: ColorWrites::ALL })];
        let mk = |n: &str, l: &PipelineLayout, m: &ShaderModule, vs: &str, fs: Option<&str>, vb: &[Option<VertexBufferLayout>], tg: &[Option<ColorTargetState>], depth: Option<(bool, CompareFunction)>, bias: i32, topo: PrimitiveTopology| dev.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(n), layout: Some(l), vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: vb }, primitive: PrimitiveState { topology: topo, ..Default::default() },
            depth_stencil: depth.map(|(w, c)| DepthStencilState { format: DEP, depth_write_enabled: Some(w), depth_compare: Some(c), stencil: Default::default(), bias: DepthBiasState { constant: bias, slope_scale: if bias != 0 { -1.6 } else { 0.0 }, clamp: 0.0 } }), multisample: Default::default(),
            fragment: fs.map(|f| FragmentState { module: m, entry_point: Some(f), compilation_options: Default::default(), targets: tg }), multiview_mask: None, cache: None });
        let g = Some((true, CompareFunction::GreaterEqual)); let ro = Some((false, CompareFunction::GreaterEqual)); let t = PrimitiveTopology::TriangleList;
        Pipes { lens: lens::Lens::new(dev, &lt, &m_lens), mesh: mk("mesh", &l0, &m_mesh, "vs", Some("fs"), &vm, &full, g, 0, t), fish: mk("fish", &lf, &m_fish, "vs", Some("fs"), &vfi, &full, g, 0, t), mesh_s: mk("mesh_s", &l0, &m_mesh, "vs_shadow", Some("fs_shadow"), &vm, &[], g, -2, t), fish_s: mk("fish_s", &lf, &m_fish, "vs_shadow", None, &vfi, &[], g, -2, t),
            water: mk("water", &ls, &m_water, "vs", Some("fs"), &vw, &full, g, 0, t), drops: mk("drops", &ls, &m_drops, "vs", Some("fs"), &vd, &mote, g, 0, PrimitiveTopology::TriangleStrip), soft: mk("soft", &ls, &m_drops, "vs_soft", Some("fs_soft"), &vd, &blend, ro, 0, PrimitiveTopology::TriangleStrip), film: mk("film", &ls, &m_drops, "vs_film", Some("fs_film"), &vf, &mote, g, 0, t), sky: mk("sky", &l0, &m_post, "vs", Some("fs_sky"), &[], &full, ro, 0, t),
            fog: mk("fog", &ls, &m_post, "vs", Some("fs_fog"), &[], &blend, Some((false, CompareFunction::Always)), 0, t),
            fin: mk("final", &ls, &m_post, "vs", Some("fs_final"), &[], &out, None, 0, t), hud: mk("hud", &lh, &m_hud, "vs", Some("fs"), &vh, &outb, None, 0, t), taa: mk("taa", &lt, &m_taa, "vs", Some("fs"), &[], &[Some(HDR.into())], None, 0, t), caustic: mk("caustic", &l0, &m_cau, "vs", Some("fs"), &[], &add[..1], None, 0, t), beam: mk("beam", &ls, &m_murk, "vs_beam", Some("fs_beam"), &[], &add, Some((false, CompareFunction::Always)), 0, t), mote: mk("mote", &ls, &m_murk, "vs_mote", Some("fs_mote"), &[], &mote, ro, 0, PrimitiveTopology::TriangleStrip),
            skymap: mk("skymap", &l0, &m_post, "vs", Some("fs_skymap"), &[], &[Some(HDR.into())], None, 0, t) }
    }
    /// 細波：每層 64 道方向各異的波，週期是整數所以能無縫平鋪，頻率照重力加表面張力的色散關係
    fn waves(dev: &Device) -> (Waves, Vec<TextureView>) {
        let mut r = crate::math::Rng::new(9041); let mut list = [[[0f32; 4]; 64]; 2]; let mut om = [[0f32; 64]; 2]; let wind = vec2(0.86, 0.5).normalize();
        for (l, (lo, hi, spread, mss)) in [(0.24f32, 1.5f32, 0.64f32, 0.0050f32), (0.017, 0.30, 0.85, 0.0058)].into_iter().enumerate() { let tau = std::f32::consts::TAU; let mut sum = 0.0;
            for i in 0..64 { let len = lo * (hi / lo).powf((i as f32 + r.f()) / 64.0); let a = r.n() * spread + if r.f() < 0.12 { 3.1 } else { 0.0 }; let d = vec2(wind.x * a.cos() - wind.y * a.sin(), wind.x * a.sin() + wind.y * a.cos()) * (WL[l] / len); let (mut m, n) = (d.x.round(), d.y.round()); if m == 0.0 && n == 0.0 { m = 1.0; }
                let k = tau * vec2(m, n).length() / WL[l]; om[l][i] = (9.81 * k + 7.3e-5 * k * k * k).sqrt(); let s = r.r(0.4, 1.4) * if l == 1 { smooth(0.010, 0.060, len) * 0.6 + 0.4 } else { 1.0 }; sum += 0.5 * s * s; list[l][i] = [m, n, r.r(0.0, tau), s]; }
            let g = (mss / sum).sqrt(); for w in &mut list[l] { w[3] *= g; } }
        let ub: [Buffer; 2] = std::array::from_fn(|_| ebuf(dev, 1024, BufferUsages::UNIFORM));
        let t: Vec<Texture> = (0..2).map(|_| dev.create_texture(&TextureDescriptor { label: Some("waves"), size: Extent3d { width: WN, height: WN, depth_or_array_layers: 1 }, mip_level_count: WM, sample_count: 1, dimension: TextureDimension::D2, format: HDR, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None })).collect();
        let views: [Vec<TextureView>; 2] = std::array::from_fn(|l| (0..WM).map(|m| t[l].create_view(&TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect());
        let vf = ShaderStages::FRAGMENT; let bgl = dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[BindGroupLayoutEntry { binding: 0, visibility: vf, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }, BindGroupLayoutEntry { binding: 1, visibility: vf, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None }, BindGroupLayoutEntry { binding: 2, visibility: vf, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None }] });
        let sm = dev.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        // 第 0 級只用到波表，來源貼圖綁最後一級湊數（不會被同一趟寫入）
        let bg: [Vec<BindGroup>; 2] = std::array::from_fn(|l| (0..WM as usize).map(|m| dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &bgl, entries: &[BindGroupEntry { binding: 0, resource: ub[l].as_entire_binding() }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&views[l][if m == 0 { WM as usize - 1 } else { m - 1 }]) }, BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&sm) }] })).collect());
        let sh = dev.create_shader_module(ShaderModuleDescriptor { label: Some("wavegen"), source: ShaderSource::Wgsl(shader!("wavegen.wgsl").into()) }); let lay = dev.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let mk = |f: &str| dev.create_render_pipeline(&RenderPipelineDescriptor { label: Some("wavegen"), layout: Some(&lay), vertex: VertexState { module: &sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(), fragment: Some(FragmentState { module: &sh, entry_point: Some(f), compilation_options: Default::default(), targets: &[Some(HDR.into())] }), multiview_mask: None, cache: None });
        let (gen_, mip) = (mk("fs"), mk("fs_mip")); let mut full: Vec<TextureView> = t.iter().map(|t| t.create_view(&Default::default())).collect();
        // 天空貼圖（方位×仰角開根號），環境反射用
        let st = dev.create_texture(&TextureDescriptor { label: Some("sky"), size: Extent3d { width: 1024, height: 256, depth_or_array_layers: 1 }, mip_level_count: WM, sample_count: 1, dimension: TextureDimension::D2, format: HDR, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None }); let skyv: Vec<TextureView> = (0..WM).map(|m| st.create_view(&TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect();
        let sky_bg = (1..WM as usize).map(|m| dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &bgl, entries: &[BindGroupEntry { binding: 0, resource: ub[0].as_entire_binding() }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&skyv[m - 1]) }, BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&sm) }] })).collect(); full.push(st.create_view(&Default::default()));
        (Waves { skyv, sky_bg, list, om, ub, views, bg, gen_, mip }, full)
    }
    /// 枝葉貼圖：各階縮圖由 foliage 算好（保持覆蓋率），直接上傳
    fn leaves(dev: &Device, q: &Queue) -> TextureView { let l = foliage::atlas(); let w = l[0].0; let t = dev.create_texture(&TextureDescriptor { label: Some("leaves"), size: Extent3d { width: w, height: w, depth_or_array_layers: 1 }, mip_level_count: l.len() as u32, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Rgba8Unorm, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        for (m, (w, d)) in l.iter().enumerate() { q.write_texture(TexelCopyTextureInfo { texture: &t, mip_level: m as u32, origin: Origin3d::ZERO, aspect: TextureAspect::All }, d, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, Extent3d { width: *w, height: *w, depth_or_array_layers: 1 }); } t.create_view(&Default::default()) }
    /// 上傳並在 CPU 算 mip（bpp 1 或 4）
    pub fn upload(dev: &Device, q: &Queue, d: &[u8], w: u32, h: u32, bpp: u32, f: TextureFormat) -> TextureView {
        let mips = 32 - w.max(h).leading_zeros(); let t = dev.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: 1, dimension: TextureDimension::D2, format: f, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        let (mut cur, mut cw, mut ch) = (d.to_vec(), w, h);
        for m in 0..mips { q.write_texture(TexelCopyTextureInfo { texture: &t, mip_level: m, origin: Origin3d::ZERO, aspect: TextureAspect::All }, &cur, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(cw * bpp), rows_per_image: None }, Extent3d { width: cw, height: ch, depth_or_array_layers: 1 });
            let (nw, nh) = ((cw / 2).max(1), (ch / 2).max(1)); let mut nx = vec![0u8; (nw * nh * bpp) as usize];
            for y in 0..nh { for x in 0..nw { for c in 0..bpp { let g = |i: u32, j: u32| cur[((j.min(ch - 1) * cw + i.min(cw - 1)) * bpp + c) as usize] as u32; nx[((y * nw + x) * bpp + c) as usize] = ((g(2 * x, 2 * y) + g(2 * x + 1, 2 * y) + g(2 * x, 2 * y + 1) + g(2 * x + 1, 2 * y + 1) + 2) / 4) as u8; } } } cur = nx; cw = nw; ch = nh; }
        t.create_view(&Default::default())
    }
    /// 讀 RGBA PNG 貼圖：原生先看磁碟（重烘後不必重編），否則用編進去的
    fn png(dev: &Device, q: &Queue, name: &str, built_in: &[u8], f: TextureFormat) -> TextureView {
        let disk = if cfg!(target_arch = "wasm32") { None } else { std::fs::read(format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"))).ok() }; let d: &[u8] = disk.as_deref().unwrap_or(built_in);
        let mut r = png::Decoder::new(std::io::Cursor::new(d)).read_info().unwrap(); let mut b = vec![0; r.output_buffer_size().unwrap()]; let i = r.next_frame(&mut b).unwrap(); Self::upload(dev, q, &b[..(i.width * i.height * 4) as usize], i.width, i.height, 4, f)
    }
    fn font(dev: &Device, q: &Queue) -> (TextureView, f32, f32) { let mut r = png::Decoder::new(std::io::Cursor::new(&include_bytes!("../../assets/font.png")[..])).read_info().unwrap(); let mut b = vec![0; r.output_buffer_size().unwrap()]; let i = r.next_frame(&mut b).unwrap(); (Self::upload(dev, q, &b[..(i.width * i.height) as usize], i.width, i.height, 1, TextureFormat::R8Unorm), i.width as f32, i.height as f32) }

    /// 一種網格的許多份。數量多時依位置分格，每格一個包圍球，繪製時整格裁掉
    fn batch(&mut self, m: &Mesh, inst: &[Inst], shadow: bool) { if inst.is_empty() { return; } let (v, i) = (BufferUsages::VERTEX, BufferUsages::INDEX); let mut l = inst.to_vec(); let cell = |k: &Inst| if inst.len() < 24 { (0, 0) } else { let s = if vec2(k.m[0][3], k.m[2][3] + 55.0).length() > 180.0 { 160.0 } else { 26.0 }; ((k.m[0][3] / s).floor() as i32 + if s > 100.0 { 1000 } else { 0 }, (k.m[2][3] / s).floor() as i32) }; l.sort_by_key(cell);
        let mr = m.v.iter().map(|v| Vec3::from(v.p).length()).fold(0.0, f32::max); let rad = |k: &Inst| mr * (0..3).map(|c| vec3(k.m[0][c], k.m[1][c], k.m[2][c]).length()).fold(0.0, f32::max) + 0.3; let pos = |k: &Inst| vec3(k.m[0][3], k.m[1][3], k.m[2][3]);
        let mut cells = vec![]; let mut a = 0; while a < l.len() { let mut b = a; while b < l.len() && cell(&l[b]) == cell(&l[a]) { b += 1; } let g = &l[a..b]; let c = g.iter().map(pos).sum::<Vec3>() / g.len() as f32; cells.push((c, g.iter().map(|k| pos(k).distance(c) + rad(k)).fold(0.0, f32::max), a as u32, b as u32)); a = b; }
        let (lo, hi) = m.v.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.p.into()), b.max(v.p.into()))); let y = inst.iter().fold((f32::MAX, f32::MIN), |r, k| (0..8).fold(r, |r, c| { let q = [c & 1, c >> 1 & 1, c >> 2 & 1].iter().enumerate().map(|(i, h)| k.m[1][i] * if *h == 1 { hi[i] } else { lo[i] }).sum::<f32>() + k.m[1][3]; (r.0.min(q), r.1.max(q)) }));
        self.batches.push(Batch { y, plant: inst[0].tint[3] >= 4.9, vb: buf(&self.dev, cast_slice(&m.v), v), ib: buf(&self.dev, cast_slice(&m.i), i), n: m.i.len() as u32, inst: buf(&self.dev, cast_slice(&l), v), cells, shadow }); }
    /// 湖邊的林子：灌木貼著水，後面闊葉樹、楊樹與針葉樹交錯；密度與高度跟著低頻雜訊起伏，天際線才不會齊
    fn forest(&mut self) {
        use foliage::*; use models::{cattail, grass}; let mut r = Rng::new(907); let c0 = terrain::LAKE_C; let sun = vec2(sun_dir().x, sun_dir().z).normalize();
        let at = |a: f32, d: f32| { let u = vec2(a.cos(), a.sin()); let mut rr = 90.0; for _ in 0..3 { let q = c0 + u * rr; rr += d - terrain::shore0(q.x, q.y); } c0 + u * rr };
        let put = |r: &mut Rng, n: usize, d0: f32, d1: f32, pw: f32, off: f32, cut: f32, s0: f32, s1: f32| { let mut v = vec![];
            for _ in 0..n { let a = r.r(0.0, std::f32::consts::TAU); let d = lerp(d0, d1, r.f().powf(pw)); let p = at(a, d); let (x, z) = (p.x, p.y); if (x.abs() < 10.0 && z > -4.0) || terrain::shore0(x, z) < d0 * 0.7 { continue; } let den = noise2(x * 0.055 + off, z * 0.055) + 0.4 * noise2(x * 0.17, z * 0.17 + off); if den < cut { continue; }
                let e = (vec2(x, z).normalize() - sun).length(); let low = lerp(0.62, 1.0, smooth(0.04, 0.22, e)); let sc = r.r(s0, s1) * (1.0 + 0.16 * noise2(x * 0.03 + 9.0, z * 0.03 + off)) * low; let hue = r.r(0.80, 1.20); let warm = if r.f() < 0.035 { r.r(1.12, 1.32) } else { r.r(0.84, 1.10) };
                v.push(Inst::new(Mat4::from_scale_rotation_translation(vec3(sc, sc * r.r(0.9, 1.12), sc), Quat::from_rotation_y(r.r(0.0, 6.28)) * Quat::from_rotation_x(r.n() * 0.035), vec3(x, terrain::height(x, z) - 0.08, z)), [hue * warm, hue, hue * r.r(0.8, 1.1)], 5.45)); } v };
        for s in 0..4u64 { let v = put(&mut r, 420, 0.25, 9.0, 1.7, s as f32 * 3.0, -0.35, 0.55, 1.55); self.batch(&broad(s + 40, Kind::Shrub), &v, true); }
        for s in 0..5u64 { let v = put(&mut r, 210, 2.2, 52.0, 1.25, s as f32 * 7.0 + 1.0, -0.30, 0.62, 1.18); self.batch(&broad(s + 1, Kind::Broad), &v, true); }
        for s in 0..2u64 { let v = put(&mut r, 190, 4.0, 34.0, 1.0, s as f32 * 5.0 + 60.0, 0.18, 0.75, 1.15); self.batch(&broad(s + 20, Kind::Poplar), &v, true); }
        for s in 0..4u64 { let v = put(&mut r, 260, 4.0, 62.0, 1.0, s as f32 * 9.0 + 30.0, -0.12, 0.60, 1.25); let (a, b): (Vec<Inst>, Vec<Inst>) = v.into_iter().partition(|i| vec2(i.m[0][3], i.m[2][3]).length() < 42.0); self.batch(&conifer(s + 1, true), &a, true); self.batch(&conifer(s + 1, false), &b, true); }
        // 玩家背後的空地往後 11 公尺起補上林子：貼水鏡頭回頭看時，倒影裡才不會是一片光禿的坡
        { let mut r = Rng::new(5107); let mut back = |n: usize, z0: f32, z1: f32, s0: f32, s1: f32| -> Vec<Inst> { (0..n).map(|_| { let (x, z) = (r.r(-13.0, 13.0), lerp(z0, z1, r.f().powf(1.3))); let sc = r.r(s0, s1); let q = r.r(0.75, 1.15); Inst::new(Mat4::from_scale_rotation_translation(vec3(sc, sc * r.r(0.9, 1.12), sc), Quat::from_rotation_y(r.r(0.0, 6.28)) * Quat::from_rotation_x(r.n() * 0.035), vec3(x, terrain::height(x, z) - 0.08, z)), [q * r.r(0.85, 1.25), q, q * r.r(0.8, 1.05)], 5.45) }).collect() };
            let sets = [(broad(46, Kind::Shrub), back(34, 11.0, 30.0, 0.7, 1.5)), (broad(7, Kind::Broad), back(10, 22.0, 50.0, 0.42, 0.72)), (broad(8, Kind::Broad), back(10, 20.0, 50.0, 0.40, 0.70)), (broad(22, Kind::Poplar), back(3, 30.0, 50.0, 0.55, 0.80)), (conifer(6, true), back(7, 26.0, 52.0, 0.45, 0.80))]; for (m, v) in &sets { self.batch(m, v, true); } }
        // 岬角：自己的亂數，不動到上面的布置。邊緣灌木，中間闊葉、楊樹與針葉
        { let mut r = Rng::new(3301); let mut cape = |n: usize, d0: f32, s0: f32, s1: f32| { let mut v = vec![]; while v.len() < n { let (x, z) = (r.r(-2.0, 78.0), r.r(-82.0, -26.0)); let d = terrain::cape(x, z); if d < d0 || (d0 < 1.0 && d > 2.6) || terrain::shore0(x, z) > 6.0 { continue; } let sc = r.r(s0, s1) * lerp(0.60, 1.0, smooth(6.0, 36.0, x)); let q = r.r(0.72, 1.12);
                v.push(Inst::new(Mat4::from_scale_rotation_translation(vec3(sc, sc * r.r(0.9, 1.15), sc), Quat::from_rotation_y(r.r(0.0, 6.28)) * Quat::from_rotation_x(r.n() * 0.04), vec3(x, terrain::height(x, z) - 0.08, z)), [q * r.r(0.85, 1.08), q, q * r.r(0.8, 1.05)], 5.45)); } v };
            let sets = [(broad(44, Kind::Shrub), cape(85, 0.1, 0.7, 1.5)), (broad(45, Kind::Shrub), cape(85, 0.1, 0.6, 1.3)), (broad(3, Kind::Broad), cape(30, 2.0, 0.7, 1.15)), (broad(6, Kind::Broad), cape(32, 1.4, 0.6, 1.05)), (broad(21, Kind::Poplar), cape(12, 2.4, 0.85, 1.2)), (conifer(5, false), cape(26, 1.8, 0.7, 1.35))]; for (m, v) in &sets { self.batch(m, v, true); }
            let mut v = vec![]; while v.len() < 900 { let (x, z) = (r.r(-2.0, 78.0), r.r(-82.0, -26.0)); let d = terrain::cape(x, z); if !(-0.15..1.6).contains(&d) || terrain::shore0(x, z) > 2.0 { continue; } let sc = r.r(0.8, 1.9); let q = r.r(0.65, 1.1); v.push(Inst::at(vec3(x, terrain::height(x, z) - 0.03, z), r.r(0.0, 6.28), vec3(sc * 1.2, sc, sc * 1.2), [q, q, q], 5.0)); } self.batch(&grass(62, 34, 0.46, 1.5, [0.030, 0.046, 0.013], [0.120, 0.118, 0.040]), &v, true); }
        // 水線上的草叢與蘆葦：遮住岸邊裸露的泥
        for s in 0..2u64 { let mut v = vec![]; for _ in 0..3600 { let a = r.r(0.0, std::f32::consts::TAU); let d = -0.10 + 2.6 * r.f().powf(1.6); let p = at(a, d); if (p.x.abs() < 7.0 && p.y > -4.0) || noise2(p.x * 0.35 + s as f32 * 9.0, p.y * 0.35) + 0.8 * noise2(p.x * 0.11, p.y * 0.11 + 4.0) < 0.10 { continue; } let sc = r.r(0.7, 1.9) * (1.0 + 0.45 * noise2(p.x * 0.22 + 3.0, p.y * 0.22)); let q = r.r(0.65, 1.15); v.push(Inst::at(vec3(p.x, terrain::height(p.x, p.y) - 0.03, p.y), r.r(0.0, 6.28), vec3(sc * 1.15, sc * r.r(0.7, 1.25), sc * 1.15), [q * r.r(0.85, 1.25), q, q], 5.0)); } self.batch(&grass(s + 60, 34, 0.46, 1.5, [0.030, 0.046, 0.013], [0.120, 0.118, 0.040]), &v, true); }
        { let mut v = vec![]; for _ in 0..2600 { let a = r.r(0.0, std::f32::consts::TAU); let d = r.r(-0.85, 0.15); let p = at(a, d); if (p.x.abs() < 7.0 && p.y > -5.0) || noise2(p.x * 0.12 + 5.0, p.y * 0.12 + 2.0) + 0.5 * noise2(p.x * 0.5, p.y * 0.5) < 0.34 { continue; } v.push(Inst::at(vec3(p.x, terrain::height(p.x, p.y) - 0.03, p.y), r.r(0.0, 6.28), Vec3::splat(r.r(0.8, 1.3)), [r.r(0.8, 1.2), 1.0, 1.0], 5.0)); } self.batch(&cattail(9), &v, true); }
        // 玩家腳邊的矮草與苔草，蓋住裸土
        for s in 0..2u64 { let mut v = vec![]; for _ in 0..2600 { let (x, z) = (r.n() * 5.5, r.r(-2.4, 5.0)); let d = terrain::shore0(x, z); if d < 0.10 || noise2(x * 0.9 + s as f32 * 4.0, z * 0.9) < -0.20 || vec2(x, z).length() < 0.35 { continue; } let sc = r.r(0.6, 1.3) * smooth(0.0, 0.7, d).max(0.35); let q = r.r(0.7, 1.15); v.push(Inst::at(vec3(x, terrain::height(x, z) - 0.01, z), r.r(0.0, 6.28), vec3(sc * 1.4, sc, sc * 1.4), [q * r.r(0.8, 1.2), q, q], 5.0)); } self.batch(&grass(s + 80, 16, 0.10 + 0.07 * s as f32, 0.55, [0.024, 0.040, 0.011], [0.085, 0.098, 0.030]), &v, s == 1); }
        // 水線附近的細石：越靠近水越多，大小差很多
        for s in 0..2u64 { let mut v = vec![]; for _ in 0..1500 { let (x, z) = (r.n() * 6.5, r.r(-3.0, 4.0)); let d = terrain::shore0(x, z); if !(-0.9..1.6).contains(&d) || r.f() > (-(d - 0.05).abs() * 1.9).exp() * 1.1 || noise2(x * 1.1 + 7.0, z * 1.1) < -0.25 { continue; } let k = 0.010 + 0.075 * r.f().powi(4); let q = r.r(0.6, 1.15); v.push(Inst::new(Mat4::from_scale_rotation_translation(vec3(k * r.r(0.8, 1.5), k * r.r(0.6, 1.0), k), Quat::from_rotation_y(r.r(0.0, 6.28)) * Quat::from_rotation_x(r.n() * 0.25), vec3(x, terrain::height(x, z) + k * 0.10, z)), [q * r.r(0.9, 1.1), q, q * r.r(0.9, 1.1)], 1.0)); } self.batch(&models::rock(2.3 + s as f32 * 4.1, 18), &v, true); }
        for con in [true, false] { let mut v = vec![]; for ring in 0..2usize { for _ in 0..if con { [5200, 9000][ring] } else { [2600, 3000][ring] } { let a = r.r(0.0, std::f32::consts::TAU); let t = r.f().powf(0.8); let p = models::hill(ring, a, t); if noise2(p.x * 0.02, p.z * 0.02) + 0.5 * noise2(p.x * 0.07, p.z * 0.07) < if con { -0.45 } else { 0.05 } { continue; } let h = if con { r.r(8.0, 17.0) } else { r.r(7.0, 12.0) }; v.push(Inst::at(p - Vec3::Y * 0.6, r.r(0.0, 6.28), vec3(h, h, h), std::array::from_fn(|_| r.r(0.75, 1.25)), 5.45)); } } self.batch(&far_tree(con), &v, false); }
        // 林子後面的地面還會一路升到幾十公尺高（網格到半徑 240 公尺）：整圈坡面種上遠樹，樹縫和倒影裡才不會露出平塗的土坡
        { let mut r = Rng::new(7411); for con in [true, false] { let mut v = vec![]; for _ in 0..if con { 2300 } else { 2100 } { let a = r.r(0.0, std::f32::consts::TAU); let d = (r.r(75.0f32.powi(2), 232.0f32.powi(2))).sqrt(); let (x, z) = (a.cos() * d, a.sin() * d - 1.0); let sh = terrain::shore0(x, z).min(terrain::shore(x, z)); if sh < 44.0 { continue; }
            let e = (vec2(x, z).normalize() - sun).length(); let h = (if con { r.r(5.5, 11.5) } else { r.r(4.5, 8.0) }) * lerp(0.42, 1.0, smooth(0.05, 0.45, e)) * (1.0 + 0.25 * noise2(x * 0.03, z * 0.03)); let q = r.r(0.75, 1.2);
            v.push(Inst::at(vec3(x, terrain::height(x, z) - 0.4, z), r.r(0.0, 6.28), { let w = h * if con { 1.25 } else { 1.9 }; vec3(w, h, w) }, [q * r.r(0.85, 1.12), q, q * r.r(0.85, 1.05)], 5.45)); } self.batch(&far_tree(con), &v, false); } }
        // 太陽方位的林子刻意壓低，對岸地面隆起的坡頂就成了一條光禿的天際線：從釣點看出去，沿看得到的稜線補一排，越靠近太陽越矮
        { let mut r = Rng::new(6203); let a0 = sun.y.atan2(sun.x); for con in [true, false] { let mut v = vec![]; for _ in 0..if con { 230 } else { 170 } { let a = a0 + r.r(-0.50, 0.50); let u = vec2(a.cos(), a.sin());
            let e = |d: f32| (terrain::height(u.x * d, u.y * d) - 1.6) / d; let mut d = 90.0; for k in 0..=36 { let q = 90.0 + 4.0 * k as f32; /* 地面網格只到 240 公尺，再遠就是半空 */ if e(q) > e(d) { d = q; } }
            if noise2(a * 26.0, 5.0) + 0.6 * noise2(a * 90.0, 3.0) < if con { -0.30 } else { -0.15 } { continue; } let d = d - 26.0 * r.f().powi(2); let p = u * d; let h = (if con { r.r(0.55, 1.20) } else { r.r(0.45, 0.85) }) * lerp(0.62, 1.0, smooth(0.03, 0.20, (a - a0).abs())) * (1.0 + 0.35 * noise2(a * 17.0, 9.0)); let q = r.r(0.75, 1.15);
            v.push(Inst::new(Mat4::from_scale_rotation_translation(vec3(h, h * r.r(0.9, 1.15), h), Quat::from_rotation_y(r.r(0.0, 6.28)) * Quat::from_rotation_x(r.n() * 0.035), vec3(p.x, terrain::height(p.x, p.y) - 0.2, p.y)), [q * r.r(0.85, 1.1), q, q * r.r(0.8, 1.05)], 5.45)); }
            let n = v.len() / 2; let w = v.split_off(n); if con { self.batch(&conifer(2, false), &v, false); self.batch(&conifer(4, false), &w, false); } else { self.batch(&broad(4, Kind::Broad), &v, false); self.batch(&broad(21, Kind::Poplar), &w, false); } } }
    }
    fn scene(&mut self) {
        use models::*; let mut r = Rng::new(42); let w1 = [1.0; 3];
        self.batch(&ground(), &[Inst::new(Mat4::IDENTITY, w1, 2.0)], true);
        self.batch(&hills(), &[Inst::new(Mat4::IDENTITY, w1, 0.0)], false);
        for (s, k) in terrain::rocks(&mut r).iter().enumerate() { let v: Vec<Inst> = k.iter().map(|k| Inst::at(k.p, k.yaw, k.sc, k.tint, 1.0)).collect();
            let (near, far): (Vec<Inst>, Vec<Inst>) = v.into_iter().partition(|i| vec2(i.m[0][3], i.m[2][3]).length() < 16.0); self.batch(&rock(s as f32 * 3.7, 84), &near, true); self.batch(&rock(s as f32 * 3.7, 26), &far, true); }
        self.batch(&log(3), &terrain::LOGS.map(|l| Inst::new(Mat4::from_scale_rotation_translation(Vec3::splat(l.2), terrain::log_rot(l), l.0), w1, 3.0)), true);
        for s in 0..4u64 { let mut v = vec![]; let near = s < 3; for _ in 0..if near { 900 } else { 2600 } { let (x, z) = if near { (r.n() * 7.0, r.r(-2.2, 7.0)) } else { let a = r.r(0.0, 6.28); (6.0 + a.cos() * r.r(50.0, 92.0), -58.0 + a.sin() * r.r(50.0, 72.0)) }; let d = terrain::shore0(x, z); if d < 0.05 || d > 9.0 || (x * x + z * z < 0.5) { continue; } if noise2(x * 0.7, z * 0.7) < -0.25 { continue; } let sc = r.r(0.6, 1.3) * if near { 1.0 } else { 2.0 }; v.push(Inst::at(vec3(x, terrain::height(x, z) - 0.02, z), r.r(0.0, 6.28), vec3(sc, sc * r.r(0.7, 1.2), sc), std::array::from_fn(|i| [r.r(0.8, 1.25), r.r(0.85, 1.1), 1.0][i]), 5.0)); }
            self.batch(&grass(s + 1, if near { 26 } else { 22 }, [0.34, 0.5, 0.26, 0.55][s as usize], 1.0, [0.030, 0.048, 0.013], [0.120, 0.120, 0.042]), &v, near); }
        { let mut v = vec![]; for _ in 0..260 { let (x, z) = if v.len() < 7 { (r.r(2.2, 5.5) * if r.f() < 0.5 { 1.0 } else { -1.15 }, r.r(-3.0, -0.4)) } else { let a = r.r(0.0, 6.28); (6.0 + a.cos() * r.r(50.0, 90.0), -58.0 + a.sin() * r.r(50.0, 64.0)) }; let d = terrain::shore0(x, z); if !(-0.9..0.25).contains(&d) || (z > -9.0 && x > 0.2 && x < 5.5) { continue; } v.push(Inst::at(vec3(x, terrain::height(x, z) - 0.02, z), r.r(0.0, 6.28), Vec3::splat(r.r(0.8, 1.2)), w1, 5.0)); } self.batch(&cattail(4), &v, true); }
        self.forest();
        // 水底：遮蔽物旁與淺坡上一叢叢的水草、碎石
        { let mut r = Rng::new(77); let mut v: [Vec<Inst>; 6] = Default::default(); let mut spots: Vec<(f32, f32, f32)> = vec![];
            for c in terrain::COVERS { for _ in 0..7 { spots.push((c.0 + r.n() * c.2 * 0.8, c.1 + r.n() * c.2 * 0.8, 0.55)); } }
            for _ in 0..60 { spots.push((r.r(-24.0, 26.0), r.r(-34.0, -2.0), r.r(0.4, 1.1))); }
            for (x, z) in [(-1.5, -3.1), (-0.3, -3.6), (1.2, -3.3), (2.2, -2.5), (-2.4, -2.6), (0.5, -4.6)] { spots.push((x, z, 0.22)); } // 放流的地方
            for (cx, cz, sp) in spots { let kind = r.f(); for _ in 0..r.r(4.0, 13.0) as usize { let (x, z) = (cx + r.n() * sp, cz + r.n() * sp); let dep = -terrain::height(x, z); if dep < 0.55 { continue; } let eel = r.f() < if kind < 0.45 { 0.85 } else { 0.12 };
                let h = if eel { r.r(0.45, 1.0) } else { r.r(0.55, 1.35) }.min((dep - 0.28) * 0.95).max(0.15); let k = (r.f() * 2.0) as usize + if eel { 2 } else { 0 }; let wd = r.r(0.8, 1.2) * h.sqrt().max(0.6); v[k].push(Inst::at(vec3(x, -dep - 0.02, z), r.r(0.0, 6.28), vec3(wd, h, wd), std::array::from_fn(|i| [r.r(0.75, 1.3), r.r(0.85, 1.15), 0.95][i]), 5.2)); } }
            for _ in 0..900 { let (x, z) = (r.r(-16.0, 18.0), r.r(-24.0, -0.6)); if noise2(x * 0.45 + 4.0, z * 0.45) < 0.05 * r.n() { continue; } let dep = -terrain::height(x, z); if dep < 0.12 { continue; } let s = 0.022 + 0.13 * r.f().powi(4); v[4 + (r.f() * 2.0) as usize].push(Inst::at(vec3(x, -dep - s * 0.12, z), r.r(0.0, 6.28), vec3(s * r.r(0.8, 1.4), s * r.r(0.6, 1.0), s), std::array::from_fn(|_| r.r(0.75, 1.1)), 1.0)); }
            self.batch(&pondweed(5), &v[0], true); self.batch(&pondweed(6), &v[1], true); self.batch(&eelgrass(7), &v[2], true); self.batch(&eelgrass(8), &v[3], true); self.batch(&rock(1.3, 14), &v[4], true); self.batch(&rock(6.1, 14), &v[5], true); }
        // 會動的零件，順序見 pose()
        const MAKE: [fn() -> Mesh; 16] = [gear::popper, gear::minnow, gear::reel_body, gear::reel_rotor, gear::reel_spool, gear::reel_handle, gear::grip, gear::grip_hand, || hands::cradle(-1.0), || hands::cradle(1.0), || gear::grip_sleeve(2.0), || gear::crank_hand(0.0), || gear::grip_sleeve(5.3), || gear::crank_hand(0.33), || gear::crank_hand(0.67), || gear::crank_hand(1.0)];
        #[cfg(target_arch = "wasm32")] let made: Vec<Mesh> = MAKE.iter().map(|f| f()).collect();
        #[cfg(not(target_arch = "wasm32"))] let made: Vec<Mesh> = std::thread::scope(|s| { let h: Vec<_> = MAKE.iter().map(|f| s.spawn(f)).collect(); h.into_iter().map(|h| h.join().unwrap()).collect() });
        for m in made {
            let (v, i) = (BufferUsages::VERTEX, BufferUsages::INDEX); self.parts.push(Part { vb: buf(&self.dev, cast_slice(&m.v), v), ib: buf(&self.dev, cast_slice(&m.i), i), n: m.i.len() as u32, inst: ebuf(&self.dev, size_of::<Inst>() as u64, v), prev: ebuf(&self.dev, size_of::<Inst>() as u64, v), was: None, on: false }); }
    }
    /// 原生可用環境變數 BASS_Q=0、1、2 指定畫質
    pub fn env_quality() -> Option<u8> { if cfg!(target_arch = "wasm32") { None } else { std::env::var("BASS_Q").ok()?.parse().ok() } }
    pub fn set_quality(&mut self, q: u8) { if q != self.quality { self.quality = q; self.resize(self.out.0, self.out.1); } }
    fn adapt(&mut self, dt: f32) { if self.auto { let q = self.tier.step(dt, self.quality); self.set_quality(q); } }
    pub fn resize(&mut self, w: u32, h: u32) {
        self.out = (w, h); let s = [0.60, 0.80, 1.0][self.quality.min(2) as usize]; let (w, h) = (((w as f32 * s) as u32).max(16), ((h as f32 * s) as u32).max(16)); let d = &self.dev; let ra = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING; let cp = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST; let cs = ra | TextureUsages::COPY_SRC;
        let k = if self.quality == 0 { 3 } else { 2 }; let (rw, rh) = (w / k, h / k);
        let (color, vel, nrm, depth) = (tex(d, w, h, HDR, cs), tex(d, w, h, VEL, ra), tex(d, w, h, NRM, ra), tex(d, w, h, DEP, cs)); let (color2, depth2) = (tex(d, w, h, HDR, cp | TextureUsages::RENDER_ATTACHMENT), tex(d, w, h, DEP, cp | TextureUsages::RENDER_ATTACHMENT));
        let (rc, rv, rn, rd) = (tex(d, rw, rh, HDR, ra), tex(d, rw, rh, VEL, ra), tex(d, rw, rh, NRM, ra), tex(d, rw, rh, DEP, ra));
        let bg = |a: &TextureView, b: &TextureView, c: &TextureView| d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.bgl_scr, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(a) }, BindGroupEntry { binding: 1, resource: BindingResource::TextureView(b) }, BindGroupEntry { binding: 2, resource: BindingResource::TextureView(c) }] });
        let hist = [tex(d, w, h, HDR, ra), tex(d, w, h, HDR, ra)]; self.last = None;
        let mk_taa = |c: &Tex| std::array::from_fn(|i| { let v = [&c.v, &depth.v, &vel.v, &hist[1 - i].v]; let e: Vec<BindGroupEntry> = v.iter().enumerate().map(|(k, v)| BindGroupEntry { binding: k as u32, resource: BindingResource::TextureView(v) }).collect(); d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.bgl_taa, entries: &e }) }); let (taa_bg, taa_dof) = (mk_taa(&color), mk_taa(&color2));
        let lens = lens::LensT::new(d, &self.bgl_taa, w, h, &color, &color2, &depth, &vel, &nrm, &hist);
        self.tg = Some(Targets { w, h, screen_bg: bg(&color2.v, &depth2.v, &rc.v), post_bg: std::array::from_fn(|i| bg(if i < 2 { &hist[i].v } else { &lens.mb.v }, &depth2.v, &lens.bloom[0].v)), taa_bg, taa_dof, lens, hist, color, vel, nrm, depth, color2, depth2, rc, rv, rn, rd });
    }

    /// 釣具與手的位置
    fn pose(&mut self, g: &Game) {
        let lead = g.lead; let tk = &g.w.tk; let mut m: [Option<Mat4>; 16] = [None; 16]; let b0 = arms::rod_frame(g); self.occ = [[0.0; 4]; 18];
        // 餌：+Z 為前，+Y 為背
        let nose = tk.nose + tk.nose_v * lead; let tail = tk.tail + tk.tail_v * lead; let z = (nose - tail).normalize_or(Vec3::Z);
        let x0 = Vec3::Y.cross(z).normalize_or(Vec3::X); let y0 = z.cross(x0); let (s, c) = tk.roll.sin_cos(); let (x, y) = (x0 * c + y0 * s, y0 * c - x0 * s);
        let k = if g.w.tk.spec.kind == LureKind::Popper { 0 } else { 1 }; if g.phase != Phase::Lost && !matches!(g.phase, Phase::Hold | Phase::Release) { m[k] = Some(Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), nose.extend(1.0))); }
        // 竿與捲線器
        let laid = g.phase == Phase::Scoop && !g.rodding() && g.t - g.sc.t0 > 0.75; // 竿子已經放下，那隻手在捧魚
        let show = matches!(g.view, View::Eye | View::Lure | View::Under | View::Jump | View::Fixed | View::Scoop) && !matches!(g.phase, Phase::Hold | Phase::Release) && !(laid && g.sc.land && g.w.hold.is_some_and(|h| h.rise > 0.0));
        if show { let b = b0;
            m[2] = Some(b * Mat4::from_translation(vec3(0.0, -0.0105, 0.0))); let ax = b * Mat4::from_translation(vec3(0.0, -0.0105 - 0.066, 0.004)); let osc = 0.0065 * (tk.osc * 3.1).sin();
            m[3] = Some(ax * Mat4::from_rotation_z(tk.rotor)); m[4] = Some(ax * Mat4::from_translation(vec3(0.0, 0.0, osc))); m[5] = Some(arms::handle_frame(g, b)); m[6] = Some(b);
            m[7] = Some(b); m[10] = Some(arms::right_sleeve(g, b)); if let Some((h, s)) = arms::left_hand(g, b) { let k = LEFT[(smooth(0.02, 0.42, 1.0 - g.lh) * 3.0).round() as usize]; let was = LEFT.iter().find_map(|i| self.parts[*i].was); self.parts[k].was = was; m[k] = Some(h); m[12] = Some(s); } // 手指張開的程度分四個模型，換模型時上一格的位置要接過去
            if laid { m[7] = None; m[10] = None; } }
        if matches!(g.phase, Phase::Hold | Phase::Scoop | Phase::Release) { if let Some(hd) = g.w.hold { let i = hd.fish; let b = &g.w.fish[i].b; let fw = hd.face; let left = Vec3::Y.cross(fw).normalize_or(hd.left);
            // 左手在頭側、右手在尾側：掌心托住腹部，拇指朝外
            for (q, mi) in [9usize, 8].into_iter().enumerate() { if hd.reach[q] <= 0.0 { continue; } let sg = if q == 0 { 1.0 } else { -1.0 }; let f = hd.s[q] * 15.0; let k = f as usize; let f = f - k as f32; let at = |k: usize| b.p[k] + b.v[k] * lead - b.up[k] * (b.hh[k] * 0.93); let p = at(k).lerp(at(k + 1), f); let z0 = (-fw + Vec3::NEG_Y * 0.22 + left * (0.30 * sg)).normalize(); let sh = (hd.from[q] - fw * 0.45 + Vec3::Y * 0.26 - hd.x[q]).normalize_or(z0); let z0 = sh.lerp(z0, smooth(0.0, 0.7, hd.rise)).normalize_or(z0); // 手肘大致不動：手被帶開多少，前臂就繞著手肘轉多少；掌心跟著魚身側翻一點
                let off = (hd.x[q] + hd.v[q] * lead - hd.at[q]).clamp_length_max(0.10); let zdir = (z0 * 0.30 - off).normalize(); let ux = if hd.free.is_some() { Vec3::Y } else { Vec3::Y.lerp(b.up[k], 0.85 * smooth(0.15, 0.70, b.up[k].y)) }; /* 魚側躺時手掌不跟著翻，不然前臂會甩到旁邊 */ let y = (ux - zdir * zdir.dot(ux)).normalize(); let x = y.cross(zdir); m[mi] = Some(Mat4::from_cols(x.extend(0.0), y.extend(0.0), zdir.extend(0.0), { let goal = if let Some(f) = hd.free { f[q] } else { p + zdir * ((lerp(b.hw[k], b.hw[k + 1], f) + 0.0172 + 0.050 * (0.98 - zdir.cross(b.t[k]).length()).clamp(0.0, 0.30)) * smooth(0.10, 0.60, zdir.cross(b.t[k]).length())) - y * 0.0018 }; if hd.reach[q] < 1.0 { hd.path(q, goal) } else { goal } }.extend(1.0)));
                let h = m[mi].unwrap(); let sx = sg; let pt = |x: f32, y: f32, z: f32| h.transform_point3(vec3(x * sx, y, z)); for (j, (a, b, r)) in [(pt(-0.0345, -0.0035, 0.0065), pt(-0.0510, 0.0275, 0.0025), 0.0096f32), (pt(-0.0510, 0.0275, 0.0025), pt(-0.0500, 0.0570, -0.0110), 0.0080), (pt(0.0, -0.012, -0.004), pt(0.0, -0.012, -0.084), 0.0150)].into_iter().enumerate() { let o = (q * 3 + j) * 2; self.occ[o] = a.extend(r).to_array(); self.occ[o + 1] = b.extend(1.0).to_array(); } }
            for (j, (u, v)) in [(2usize, 5usize), (5, 8), (8, 12)].into_iter().enumerate() { let o = (6 + j) * 2; let e = |k: usize| b.p[k] + b.v[k] * lead; self.occ[o] = e(u).extend(0.45 * (b.hw[u] + b.hh[u])).to_array(); self.occ[o + 1] = e(v).extend(2.0).to_array(); } } }
        // 上一格的位置：反鋸齒要靠它找回歷史；竿身當成跟著握把一起動的剛體
        let still = self.still; let rel = match (m[6], self.parts[6].was) { (Some(a), Some(b)) if !still => b * a.inverse(), _ => Mat4::IDENTITY }; self.q.write_buffer(&self.rod_prev, 0, bytes_of(&Inst::new(rel, [1.0; 3], 0.0)));
        for (p, m) in self.parts.iter_mut().zip(m.iter()) { if let Some(m) = *m { let w = if still { m } else { p.was.unwrap_or(m) }; self.q.write_buffer(&p.prev, 0, bytes_of(&Inst::new(w, [1.0; 3], 0.0))); } p.was = *m; }
        for (p, m) in self.parts.iter_mut().zip(m) { p.on = m.is_some(); if let Some(m) = m { let kind = 0.0; self.q.write_buffer(&p.inst, 0, bytes_of(&Inst::new(m, [1.0; 3], kind))); } }
        for i in 7..16 { if self.parts[i].on { self.q.write_buffer(&self.parts[i].inst, 48, bytes_of(&[1.0f32, 1.0, 1.0, if i == 8 || i == 9 { 6.0 } else { 6.2 }])); } } // 6.2：握竿的手
        for i in 0..7 { if self.parts[i].on { self.q.write_buffer(&self.parts[i].inst, 48, bytes_of(&[1.0f32, 1.0, 1.0, 7.0])); } }
        // 竿身與釣線每格重建
        let mut dm = Mesh::default(); let mut rod_n = 0;
        if show {
            let rod: Vec<Vec3> = (0..=40).map(|i| { let t = i as f32 / 40.0 * (RN - 1) as f32; let k = (t as usize).min(RN - 2); let f = t - k as f32; let p = |i: isize| tk.rod[(k as isize + i).clamp(0, RN as isize - 1) as usize] + Vec3::ZERO; let (a, b, c, d) = (p(-1), p(0), p(1), p(2)); b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a))) }).collect();
            dm.tube(&rod, |t| Vec2::splat(0.0052 * (1.0 - 0.86 * t)), 16, &mat([0.0085, 0.0095, 0.0120], 0.34, 0.0, 0.35, 0.0), true);
            let g0 = mat([0.5, 0.5, 0.52], 0.18, 1.0, 0.0, 0.0); let roller = m[3].map_or(tk.rod[0], |a| a.transform_point3(gear::ROLLER + vec3(-0.0024, 0.0, 0.0012))); let lay = m[4].map_or(roller, |a| { let c = a.transform_point3(vec3(0.0, 0.0, 0.0405)); let ax = a.z_axis.truncate(); let v = roller - c; let v = v - ax * v.dot(ax); let l = v.length().max(1e-4); let u = v / l; let k = (0.0199 / l).min(1.0); c + (u * k + ax.cross(u) * (1.0 - k * k).sqrt()) * 0.0199 }); let mut last = roller; let ln = mat([0.55, 0.60, 0.56], 0.5, 0.0, 0.0, 0.4); let mut gp = vec![lay, last];
            for k in [10usize, 17, 23, 28, 32, 36, 40] { let p = rod[k]; let d = (rod[k] - rod[k - 1]).normalize(); let sd = d.cross(b0.y_axis.truncate()).normalize_or(Vec3::X); let dn = d.cross(sd).normalize(); let dn = if dn.dot(b0.y_axis.truncate()) > 0.0 { -dn } else { dn }; let r = 0.010 * (1.0 - k as f32 / 46.0) + 0.0020; let c = p + dn * (r + 0.006 * (1.0 - k as f32 / 42.0)); let ring: Vec<Vec3> = (0..=14).map(|i| { let a = i as f32 / 14.0 * 6.2832; c + (sd * a.cos() + dn * a.sin()) * r }).collect(); dm.tube(&ring, |_| Vec2::splat(0.0007), 6, &g0, false); 
                // 導環腳架前後各一支，外面纏線上膠，兩端一圈金線
                let rr = 0.0052 * (1.0 - 0.86 * k as f32 / 40.0); let q = 1.0 - 0.55 * k as f32 / 40.0; let at = |s: f32| p + d * s * q; let foot = |s: f32| at(s) + dn * rr; let (th, gl) = (mat([0.060, 0.010, 0.010], 0.22, 0.0, 0.6, 0.0), mat([0.55, 0.36, 0.13], 0.30, 1.0, 0.3, 0.0));
                for s in [-1.0f32, 1.0] { if k == 40 && s > 0.0 { continue; } dm.tube(&[c - dn * r * 0.9, foot(s * 0.010), foot(s * 0.019)], |_| Vec2::splat(0.00075 * q), 6, &g0, false); dm.tube(&[at(s * 0.0085), at(s * 0.0095), at(s * 0.0150), at(s * 0.0215), at(s * 0.0225)], |t| Vec2::splat(rr + 0.0009 * q * (1.0 - (2.0 * t - 1.0).abs().powi(6))), 14, &th, false); for e in [0.0092f32, 0.0216] { dm.tube(&[at(s * e - 0.0006), at(s * e + 0.0006)], |_| Vec2::splat(rr + 0.00055 * q), 14, &gl, false); } }
                gp.push(c); last = c; }
            let _ = last; dm.tube(&gp, |_| Vec2::splat(0.00022), 4, &ln, false);
            rod_n = dm.i.len() as u32;
            // 外面的線：依距離加粗到約半個像素，遠處才不會斷斷續續
            if g.phase != Phase::Lost { let e = g.cam.pos; let pts: Vec<Vec3> = (0..=(LS * 3)).map(|i| { let t = i as f32 / 3.0; let k = (t as usize).min(LS - 1); let f = t - k as f32; let p = |i: isize| { let j = (k as isize + i).clamp(0, LS as isize) as usize; tk.line[j] + tk.line_v[j] * lead }; let (a, b, c, d) = (p(-1), p(0), p(1), p(2)); b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a))) }).collect(); let h = self.tg.as_ref().unwrap().h as f32; let px = (g.cam.fov.to_radians() * 0.5).tan() * 2.0 / h; let rad: Vec<f32> = pts.iter().map(|p| (p.distance(e) * px * 0.80).max(0.00013)).collect(); let nn = pts.len() - 1; let ln = mat([0.20, 0.205, 0.165], 0.38, 0.0, 0.25, 0.25); dm.tube(&pts, |t| Vec2::splat(rad[((t * nn as f32) as usize).min(nn)]), 4, &ln, false); }
        }
        self.rod_n = rod_n; self.dyn_n = dm.i.len() as u32; if self.dyn_n > 0 { self.q.write_buffer(&self.dyn_vb, 0, cast_slice(&dm.v)); self.q.write_buffer(&self.dyn_ib, 0, cast_slice(&dm.i)); }
        // 捧著的魚身上的水：高度圖每格上傳一次
        if let (Some(r), Some(h)) = (&g.w.rill, g.w.hold) { use crate::sim::rill::{H, W}; r.image(g.w.fish[h.fish].b.len, &mut self.rill_buf); self.q.write_texture(self.rill.as_image_copy(), &self.rill_buf, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(W as u32), rows_per_image: None }, Extent3d { width: W as u32, height: H as u32, depth_or_array_layers: 1 }); }
        // 魚
        for (i, f) in g.w.fish.iter().enumerate().take(MAXFISH) { let b = &f.b; let mut u = FishU::zeroed(); for k in 0..fish::N { let p = b.p[k] + b.v[k] * lead; u.fr[k] = p.extend(if let (true, Some(r)) = (b.held || g.w.hold.is_some_and(|h| h.fish == i), &g.w.rill) { r.half(k as f32 / 15.0) } else { 0.0 }).to_array(); u.fr[16 + k] = b.t[k].extend(0.0).to_array(); u.fr[32 + k] = b.up[k].extend(0.0).to_array(); u.prv[k] = (b.v[k] * if self.still { 0.0 } else { g.slow / 60.0 }).extend(0.0).to_array(); } u.fin = b.fin; u.a = [b.len, b.mouth, b.gill, 1.0]; u.b = [i as f32 * 1.37 + 0.2, if b.held { f.mind.act.look[0] } else { 0.0 }, if b.held { f.mind.act.look[1] } else { 0.0 }, if let (true, Some(h)) = (b.held, g.w.hold) { h.rise } else { 0.0 }]; self.q.write_buffer(&self.fish_u, i as u64 * 1536, bytes_of(&u)); }
    }
    fn draw_all(&self, r: &mut RenderPass, gi: usize, shadow: bool, big: bool, nf: usize) {
        r.set_bind_group(0, &self.gbg[gi], &[]); r.set_pipeline(if shadow { &self.p.mesh_s } else { &self.p.mesh });
        if big { // 只畫看得到的格子，由近到遠，後面被擋住的葉子就不必算光影
            let mut l: Vec<(f32, usize, u32, u32)> = vec![]; for (k, b) in self.batches.iter().enumerate() { let sunk = b.y.1 < 0.0; if (shadow && (!b.shadow || (sunk && !self.under))) || (gi == 1 && if self.under { b.y.0 > 0.0 } else { sunk }) { continue; } for c in &b.cells { if self.cull[gi].iter().all(|p| p.dot(c.0.extend(1.0)) > -c.1) { let z = if self.quality == 2 || !b.plant || c.3 - c.2 < 6 { c.3 } else { let far = smooth(8.0, 45.0, (c.0 - eye()).length() - c.1); let f = if self.quality == 1 { lerp(1.0, 0.72, far) } else { lerp(0.75, 0.40, far) } * if gi == 0 { 1.0 } else { 0.72 }; c.2 + ((c.3 - c.2) as f32 * f).ceil() as u32 }; l.push((if shadow { 0.0 } else { (c.0 - self.eye).length() - c.1 }, k, c.2, z)); } } }
            if !shadow { l.sort_by(|a, b| a.0.total_cmp(&b.0)); } let mut cur = usize::MAX;
            for (_, k, a, z) in l { let b = &self.batches[k]; if k != cur { cur = k; r.set_vertex_buffer(0, b.vb.slice(..)); r.set_vertex_buffer(1, b.inst.slice(..)); r.set_vertex_buffer(2, b.inst.slice(..)); r.set_index_buffer(b.ib.slice(..), IndexFormat::Uint32); } r.draw_indexed(0..b.n, 0, a..z); } }
        for p in self.parts.iter().filter(|p| p.on) { r.set_vertex_buffer(0, p.vb.slice(..)); r.set_vertex_buffer(1, p.inst.slice(..)); r.set_vertex_buffer(2, p.prev.slice(..)); r.set_index_buffer(p.ib.slice(..), IndexFormat::Uint32); r.draw_indexed(0..p.n, 0, 0..1); }
        if self.dyn_n > 0 { r.set_vertex_buffer(0, self.dyn_vb.slice(..)); r.set_vertex_buffer(1, self.one.slice(..)); r.set_index_buffer(self.dyn_ib.slice(..), IndexFormat::Uint32); r.set_vertex_buffer(2, self.rod_prev.slice(..)); r.draw_indexed(0..self.rod_n, 0, 0..1); r.set_vertex_buffer(2, self.one.slice(..)); r.draw_indexed(self.rod_n..self.dyn_n, 0, 0..1); }
        r.set_pipeline(if shadow { &self.p.fish_s } else { &self.p.fish }); r.set_vertex_buffer(0, self.fish_vb.slice(..)); r.set_index_buffer(self.fish_ib.slice(..), IndexFormat::Uint32);
        for i in 0..nf { r.set_bind_group(1, &self.fish_bg, &[i as u32 * 1536]); r.draw_indexed(0..self.fish_n, 0, 0..1); }
    }
    pub fn render(&mut self, g: &Game, enc: &mut CommandEncoder, out: &TextureView, dt: f32, touch: bool) {
        self.adapt(dt); self.pose(g); self.frame += 1; self.eye = g.cam.pos;
        let (w, h) = { let t = self.tg.as_ref().unwrap(); (t.w, t.h) }; let near = 0.04; let c = g.cam; let t = g.w.t as f32 + g.lead;
        let under = { let up = c.dir.cross(Vec3::Y).normalize_or(Vec3::X).cross(c.dir); let p = c.pos + (c.dir + up * (c.fov.to_radians() * 0.5).tan()) * near; p.y < g.w.water.height(p.x, p.z) }; // 看近平面的上緣：低頭鑽進水裡時鏡頭還在水面上，畫面卻已經全在水下 self.under = under;
        let pr = proj::perspective_infinite_reverse(c.fov.to_radians(), w as f32 / h as f32, near); let view = c.view();
        // 次像素抖動（Halton 2、3）；換鏡頭就丟掉歷史
        let cut = self.last.is_none_or(|(p, d, f)| p.distance(c.pos) > if self.still { 1e-4 } else { 0.6 } || d.dot(c.dir) < 0.85 || (f / c.fov - 1.0).abs() > 0.25); self.last = Some((c.pos, c.dir, c.fov)); if cut || !self.still { self.stills = 0; } self.stills += 1;
        let hal = |mut i: u64, b: u64| { let (mut f, mut r) = (1.0f32, 0.0f32); while i > 0 { f /= b as f32; r += f * (i % b) as f32; i /= b; } r - 0.5 }; let ji = self.frame % 16 + 1; let jt = vec2(hal(ji, 2) * 2.0 / w as f32, hal(ji, 3) * 2.0 / h as f32);
        let blend = if cut { 1.0 } else if self.still { -1.0 / self.stills as f32 } else { 0.085 };
        let vp = Mat4::from_translation(jt.extend(0.0)) * pr * view;
        let mirror = Mat4::from_scale(vec3(1.0, -1.0, 1.0)); let rview = view * mirror; let wide = 2.0 * ((c.fov.to_radians() * 0.5).tan() * 1.28).atan(); let rvp = proj::perspective_infinite_reverse(wide, w as f32 / h as f32, near) * rview; let rvp = Mat4::from_translation(jt.extend(0.0) * 2.0) * rvp; let sun = sun_dir();
        // 陰影：近身、中景、遠景三級
        let focus = [g.w.focus, c.pos + c.dir * 5.0, c.pos + vec3(c.dir.x, 0.0, c.dir.z).normalize_or(Vec3::NEG_Z) * 34.0]; let hero = if g.phase == Phase::Hold { g.hold_pose().0 } else if g.phase == Phase::Scoop { g.w.focus } else if matches!(g.phase, Phase::Ready | Phase::Charge | Phase::Swing) || (g.w.hold.is_none() && c.pos.distance(g.w.hand.pos) < 1.1) { g.w.hand.pos } else { focus[0] }; let ext = [0.75f32, 7.5, 52.0];
        let sv = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, -sun, Vec3::Y);
        let shadow: [Mat4; 3] = std::array::from_fn(|i| { let p = sv.transform_point3(if i == 0 { hero } else { focus[i] }); let tx = 2.0 * ext[i] / SHSZ as f32; let (x, y) = ((p.x / tx).round() * tx, (p.y / tx).round() * tx); proj::orthographic(x - ext[i], x + ext[i], y - ext[i], y + ext[i], -p.z + 120.0, -p.z - 160.0) * sv });
        let every = [6, 3, 1][self.quality.min(2) as usize]; let redo = cut || self.still || self.frame % every == 0; let mut shadow = shadow; if redo { self.far = shadow[2]; } else { shadow[2] = self.far; }
        let wt = &g.w.water; let waves = std::array::from_fn(|i| { let w = &wt.waves[i]; [w.kx, w.kz, w.ph - ((w.w as f64 * (wt.t + g.lead as f64)) % std::f64::consts::TAU) as f32, w.amp] });
        let mut gl = Globals { vp, ivp: vp.inverse(), pvp: self.prev_vp, view, refl_vp: rvp, shadow, cam: [c.pos.x, c.pos.y, c.pos.z, t], sun: [sun.x, sun.y, sun.z, 3.2], sun_col: [1.95, 1.16, 0.64, if self.still || cut { 0.0 } else { (0.0125 / dt.max(0.002)).clamp(0.25, 2.5) }], screen: [w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32], jitter: [jt.x, jt.y, self.prev_j.x, self.prev_j.y], ripple: [wt.ox as f32, wt.oz as f32, water::CELL, water::GN as f32], lens: [c.focus, c.aperture, self.exposure * if under { 0.88 } else { 0.95 * (1.0 + 0.25 * smooth(0.85, 0.36, c.pos.y)) }, near], flags: [under as u32 as f32, 0.0, blend, (self.frame % 64) as f32],
            shadow_sz: [2.0 * ext[0] / SHSZ as f32, 2.0 * ext[1] / SHSZ as f32, 2.0 * ext[2] / SHSZ as f32, SHSZ as f32], wind: [g.w.wind.x, self.quality as f32, g.w.wind.z, c.aperture * 0.5 * h as f32 / (c.fov.to_radians() * 0.5).tan()], waves, occ: self.occ };
        let planes = |m: Mat4, o: bool| { let r = m.transpose(); [r.w_axis + r.x_axis, r.w_axis - r.x_axis, r.w_axis + r.y_axis, r.w_axis - r.y_axis, if o { Vec4::W } else { r.w_axis }].map(|p| p / p.truncate().length().max(1e-6)) }; self.cull = [planes(vp, false), planes(rvp, false), planes(shadow[0], true), planes(shadow[1], true), planes(shadow[2], true)];
        self.q.write_buffer(&self.gbuf[0], 0, bytes_of(&gl)); self.prev_vp = vp; self.prev_j = jt;
        gl.vp = rvp; gl.ivp = rvp.inverse(); gl.view = rview; gl.cam[1] = -c.pos.y; gl.flags[1] = 1.0; self.q.write_buffer(&self.gbuf[1], 0, bytes_of(&gl));
        for i in 0..3 { gl.vp = shadow[i]; self.q.write_buffer(&self.gbuf[2 + i], 0, bytes_of(&gl)); }
        // 漣漪貼圖：高度、泡沫、坡度
        let n = water::GN; let s = 0.5 / water::CELL; for j in 1..n - 1 { let k = j * n; let (h, up, dn, fo) = (&wt.h[k..k + n], &wt.h[k - n..k], &wt.h[k + n..k + 2 * n], &wt.foam[k..k + n]);
            for (i, o) in self.ripple_buf[k * 4..(k + n) * 4].as_chunks_mut::<4>().0.iter_mut().enumerate().take(n - 1).skip(1) { *o = [half(h[i]), half(fo[i]), half((h[i + 1] - h[i - 1]) * s), half((dn[i] - up[i]) * s)]; } }
        self.q.write_texture(self.ripple.as_image_copy(), cast_slice(&self.ripple_buf), TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n as u32 * 8), rows_per_image: None }, Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 });
        // 水花：從水下看不到水面以上的水滴、水絲與水膜
        let ld = g.lead; let mut dv: Vec<DropV> = g.w.spray.th.iter().filter(|_| !under).map(|t| { let (a, b) = (t.a + t.va * ld, t.b + t.vb * ld); let (p, h) = ((a + b) * 0.5, (b - a) * 0.5); DropV { p: [p.x, p.y, p.z, t.r()], v: [h.x, h.y, h.z, 3.0], e: [(t.age / t.life).min(1.0), (t.seed * 60.0).floor(), 0.0, 0.0] } }).collect();
        dv.extend(g.w.spray.d.iter().filter(|d| !under || d.kind > 0).map(|d| { let p = d.p + d.v * ld; DropV { p: [p.x, p.y, p.z, d.r], v: [d.v.x, d.v.y, d.v.z, d.kind as f32], e: [0.0; 4] } }));
        let fv = if under { vec![] } else { film_verts(&g.w.spray.films, ld) }; self.nfilm = fv.len() as u32; if self.nfilm > 0 { self.q.write_buffer(&self.film, 0, cast_slice(&fv)); } self.ndrops = dv.len() as u32; if self.ndrops > 0 { self.q.write_buffer(&self.drops, 0, cast_slice(&dv)); }
        self.hud.build(g, w as f32, h as f32, dt, touch); self.hud_n = self.hud.v.len().min((1 << 19) / 32) as u32; if self.hud_n > 0 { self.q.write_buffer(&self.hud_vb, 0, cast_slice(&self.hud.v[..self.hud_n as usize])); }

        let mut tm = self.timer.take(); if let Some(t) = &mut tm { t.start(enc); } macro_rules! mark { ($n:literal) => { if let Some(t) = &mut tm { t.mark(enc, $n); } } }
        let tg = self.tg.as_ref().unwrap(); let nf = g.w.fish.len().min(MAXFISH); let clear = LoadOp::Clear(Color::TRANSPARENT);
        if self.frame % 256 == 1 { for m in 0..WM as usize { let w = &self.wv; let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("skymap"), color_attachments: &[Some(RenderPassColorAttachment { view: &w.skyv[m], depth_slice: None, resolve_target: None, ops: Operations { load: clear, store: StoreOp::Store } })], ..Default::default() }); if m == 0 { r.set_pipeline(&self.p.skymap); r.set_bind_group(0, &self.gbg_sky, &[]); } else { r.set_pipeline(&w.mip); r.set_bind_group(0, &w.sky_bg[m - 1], &[]); } r.draw(0..3, 0..1); } }
        for l in 0..2 { let t = wt.t + g.lead as f64; let w = &self.wv; let mut u = w.list[l]; for (u, om) in u.iter_mut().zip(&w.om[l]) { u[2] -= ((*om as f64 * t) % std::f64::consts::TAU) as f32; } self.q.write_buffer(&w.ub[l], 0, cast_slice(&u));
            for m in 0..WM as usize { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("waves"), color_attachments: &[Some(RenderPassColorAttachment { view: &w.views[l][m], depth_slice: None, resolve_target: None, ops: Operations { load: clear, store: StoreOp::Store } })], ..Default::default() }); r.set_pipeline(if m == 0 { &w.gen_ } else { &w.mip }); r.set_bind_group(0, &w.bg[l][m], &[]); r.draw(0..3, 0..1); } }
        { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("caustic"), color_attachments: &[Some(RenderPassColorAttachment { view: &self.cau, depth_slice: None, resolve_target: None, ops: Operations { load: clear, store: StoreOp::Store } })], ..Default::default() }); r.set_bind_group(0, &self.gbg_sky, &[]); r.set_pipeline(&self.p.caustic); r.set_index_buffer(self.cau_ib.slice(..), IndexFormat::Uint32); r.draw_indexed(0..256 * 256 * 6, 0, 0..4); }
        mark!("波與焦散");
        for i in 0..if redo { 3 } else { 2 } { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("shadow"), color_attachments: &[], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &self.shadow_v[i], depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }), stencil_ops: None }), ..Default::default() }); self.draw_all(&mut r, 2 + i, true, true, nf); }
        let ca = |v: &'_ Tex, l: LoadOp<Color>| -> Option<RenderPassColorAttachment<'_>> { Some(RenderPassColorAttachment { view: unsafe { &*(&v.v as *const TextureView) }, depth_slice: None, resolve_target: None, ops: Operations { load: l, store: StoreOp::Store } }) };
        mark!("陰影");
        { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("reflect"), color_attachments: &[ca(&tg.rc, clear), ca(&tg.rv, clear), ca(&tg.rn, clear)], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &tg.rd.v, depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }), stencil_ops: None }), ..Default::default() }); r.set_bind_group(0, &self.gbg[1], &[]); self.draw_all(&mut r, 1, false, true, nf); r.set_bind_group(0, &self.gbg[1], &[]); r.set_pipeline(&self.p.sky); r.draw(0..3, 0..1); }
        mark!("倒影");
        { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("main"), color_attachments: &[ca(&tg.color, clear), ca(&tg.vel, clear), ca(&tg.nrm, clear)], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &tg.depth.v, depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }), stencil_ops: None }), ..Default::default() }); r.set_bind_group(0, &self.gbg[0], &[]); self.draw_all(&mut r, 0, false, true, nf); r.set_bind_group(0, &self.gbg[0], &[]); r.set_pipeline(&self.p.sky); r.draw(0..3, 0..1); /* 天空最後畫，只算沒被擋住的像素：雲要走好幾步，很貴 */ }
        mark!("主畫面");
        let sz = Extent3d { width: w, height: h, depth_or_array_layers: 1 }; if self.quality > 0 { enc.copy_texture_to_texture(tg.color.t.as_image_copy(), tg.color2.t.as_image_copy(), sz); self.p.lens.occlude(enc, &tg.lens, &self.gbg[0], &tg.color); mark!("接觸陰影"); }
        enc.copy_texture_to_texture(tg.depth.t.as_image_copy(), tg.depth2.t.as_image_copy(), sz);
        let ld = LoadOp::Load; let da = |v: &'_ Tex| RenderPassDepthStencilAttachment { view: unsafe { &*(&v.v as *const TextureView) }, depth_ops: Some(Operations { load: LoadOp::Load, store: StoreOp::Store }), stencil_ops: None };
        if !under { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("fog"), color_attachments: &[ca(&tg.color, ld), ca(&tg.vel, ld), ca(&tg.nrm, ld)], depth_stencil_attachment: Some(da(&tg.depth)), ..Default::default() }); r.set_bind_group(0, &self.gbg[0], &[]); r.set_bind_group(1, &tg.screen_bg, &[]); r.set_pipeline(&self.p.fog); r.draw(0..3, 0..1); }
        mark!("霧"); enc.copy_texture_to_texture(tg.color.t.as_image_copy(), tg.color2.t.as_image_copy(), sz);
        { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("water"), color_attachments: &[ca(&tg.color, ld), ca(&tg.vel, ld), ca(&tg.nrm, ld)], depth_stencil_attachment: Some(da(&tg.depth)), ..Default::default() }); r.set_bind_group(0, &self.gbg[0], &[]); r.set_bind_group(1, &tg.screen_bg, &[]); r.set_pipeline(&self.p.water); r.set_vertex_buffer(0, self.water_vb.slice(..)); r.set_index_buffer(self.water_ib.slice(..), IndexFormat::Uint32); r.draw_indexed(0..self.water_n, 0, 0..1); }
        if self.ndrops + self.nfilm > 0 { enc.copy_texture_to_texture(tg.color.t.as_image_copy(), tg.color2.t.as_image_copy(), sz); let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("drops"), color_attachments: &[ca(&tg.color, ld), ca(&tg.vel, ld), ca(&tg.nrm, ld)], depth_stencil_attachment: Some(da(&tg.depth)), ..Default::default() }); r.set_bind_group(0, &self.gbg[0], &[]); r.set_bind_group(1, &tg.screen_bg, &[]); if self.nfilm > 0 { r.set_pipeline(&self.p.film); r.set_vertex_buffer(0, self.film.slice(..)); r.draw(0..self.nfilm, 0..1); } if self.ndrops > 0 { r.set_pipeline(&self.p.drops); r.set_vertex_buffer(0, self.drops.slice(..)); r.draw(0..4, 0..self.ndrops); r.set_pipeline(&self.p.soft); r.draw(0..4, 0..self.ndrops); } }
        if under { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("murk"), color_attachments: &[ca(&tg.color, ld), ca(&tg.vel, ld), ca(&tg.nrm, ld)], depth_stencil_attachment: Some(da(&tg.depth)), ..Default::default() }); r.set_bind_group(0, &self.gbg[0], &[]); r.set_bind_group(1, &tg.screen_bg, &[]); r.set_pipeline(&self.p.beam); r.draw(0..3, 0..1); r.set_pipeline(&self.p.mote); r.draw(0..4, 0..MOTES); }
        mark!("水與水花"); let blurry = gl.wind[3] > 0.25; if blurry { self.p.lens.focus(enc, &tg.lens, &self.gbg[0], &tg.color2); mark!("景深"); }
        let hi = (self.frame & 1) as usize;
        { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("taa"), color_attachments: &[ca(&tg.hist[hi], clear)], ..Default::default() }); r.set_bind_group(0, &self.gbg[0], &[]); r.set_bind_group(1, if blurry { &tg.taa_dof[hi] } else { &tg.taa_bg[hi] }, &[]); r.set_pipeline(&self.p.taa); r.draw(0..3, 0..1); }
        mark!("反鋸齒"); let moving = self.quality > 0 && gl.sun_col[3] > 0.0; if moving { self.p.lens.motion(enc, &tg.lens, &self.gbg[0], hi); mark!("動態模糊"); } let src = if moving { 2 } else { hi }; self.p.lens.bloom(enc, &tg.lens, &self.gbg[0], src); mark!("泛光");
        { let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("final"), color_attachments: &[Some(RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: Operations { load: clear, store: StoreOp::Store } })], ..Default::default() }); r.set_bind_group(0, &self.gbg[0], &[]); r.set_bind_group(1, &tg.post_bg[src], &[]); r.set_pipeline(&self.p.fin); r.draw(0..3, 0..1);
            if self.hud_n > 0 { r.set_pipeline(&self.p.hud); r.set_bind_group(0, &self.hud_bg, &[]); r.set_vertex_buffer(0, self.hud_vb.slice(..)); r.draw(0..self.hud_n, 0..1); } }
        mark!("成像與介面"); if let Some(t) = &mut tm { t.end(enc); } self.timer = tm;
    }
}

/// 水膜：質點格網用 Catmull-Rom 細分一倍再接成三角形，輪廓才不會一折一折；法線取自格網的兩個切線。
/// 自由的邊緣厚度歸零，交給著色器的雜訊去咬出不規則的邊；拉得太開的地方膜已經破了，不畫。
fn film_verts(films: &[spray::Film], lead: f32) -> Vec<DropV> {
    let cr = |a: Vec4, b: Vec4, c: Vec4, d: Vec4| (b + c) * 0.5625 - (a + d) * 0.0625;
    let mut o: Vec<DropV> = vec![]; let mut g: Vec<Vec4> = vec![];
    for f in films { let nr = f.rows.len(); if nr < 3 { continue; } let nc = f.rows[0].pts.len(); let wrap = |c: i32| if f.closed { c.rem_euclid(nc as i32) as usize } else { c.clamp(0, nc as i32 - 1) as usize };
        let (w, h) = (if f.closed { nc * 2 } else { nc * 2 - 1 }, nr * 2 - 1);
        // xyz 位置、w 厚度
        let base = |r: usize, c: i32| { let c = wrap(c); let q = &f.rows[r].pts[c]; let p = q.p + q.v * lead; let edge = if r == 0 || (r + 1 == nr && !f.fed()) || (!f.closed && (c == 0 || c + 1 == nc)) { 0.0 } else { 1.0 };
            let far = |k: i32, l: usize| (f.rows[l].pts[wrap(k)].p - q.p).length(); let ci = c as i32; let m = far(ci + 1, r).max(far(ci - 1, r)).max(far(ci, (r + 1).min(nr - 1)) * 0.8); p.extend(q.th * edge * smooth(0.075, 0.026, m)) };
        g.clear(); g.resize(w * h, Vec4::ZERO);
        for r in 0..nr { for c in 0..nc as i32 { let k = r * 2 * w + c as usize * 2; g[k] = base(r, c); if c as usize * 2 + 1 < w { g[k + 1] = cr(base(r, c - 1), base(r, c), base(r, c + 1), base(r, c + 2)); } } }
        for r in (1..h).step_by(2) { for c in 0..w { let at = |k: i32| g[(k.clamp(0, nr as i32 - 1) as usize) * 2 * w + c]; let k = (r / 2) as i32; g[r * w + c] = cr(at(k - 1), at(k), at(k + 1), at(k + 2)); } }
        let cw = |c: i32| if f.closed { c.rem_euclid(w as i32) as usize } else { c.clamp(0, w as i32 - 1) as usize };
        let mk = |r: usize, c: usize, uc: usize| { let q = g[r * w + c]; let a = g[r * w + cw(c as i32 + 1)] - g[r * w + cw(c as i32 - 1)]; let b = g[(r + 1).min(h - 1) * w + c] - g[r.saturating_sub(1) * w + c]; let n = a.truncate().cross(b.truncate()).normalize_or(Vec3::Y);
            let (r0, r1) = (&f.rows[r / 2], &f.rows[r.div_ceil(2)]); DropV { p: [q.x, q.y, q.z, q.w.max(0.0)], v: [n.x, n.y, n.z, ((r0.age + r1.age) * 0.5 / f.life).min(1.0)], e: [uc as f32 * 0.0055, (r0.u + r1.u) * 0.8, f.seed, 0.0] } };
        for r in 0..h - 1 { for c in 0..if f.closed { w } else { w - 1 } { let d = (c + 1) % w; if g[r * w + c].w + g[r * w + d].w + g[(r + 1) * w + c].w + g[(r + 1) * w + d].w < 0.05 { continue; } if o.len() + 6 > FILMV { return o; }
            let (a, b, e, g) = (mk(r, c, c), mk(r, d, c + 1), mk(r + 1, c, c), mk(r + 1, d, c + 1)); o.extend([a, b, e, e, b, g]); } }
    }
    o
}
