//! 鏡頭後製：接觸陰影、景深、動態模糊、泛光。著色器在 `lens.wgsl`。
//! 順序：主畫面 → 接觸陰影 → 霧、水、水花 →（景深）→ 反鋸齒 →（動態模糊）→ 泛光 → 成像。
//! 景深放在反鋸齒之前，焦點物體的邊緣才會一起被磨平；動態模糊放在之後，歷史畫面才不會越抹越糊。
use super::*;

pub const LEVELS: usize = 6;
pub(super) struct Lens { ao: RenderPipeline, ao_mix: RenderPipeline, pre: RenderPipeline, gather: RenderPipeline, dof: RenderPipeline, tile: RenderPipeline, blur: RenderPipeline, down: RenderPipeline, up: RenderPipeline }
pub(super) struct LensT { ao: Tex, half: Tex, dof: Tex, tile: Tex, pub mb: Tex, pub bloom: Vec<Tex>, bg_ao: BindGroup, bg_ao_mix: BindGroup, bg_pre: BindGroup, bg_gather: BindGroup, bg_dof: BindGroup, bg_tile: BindGroup, bg_blur: [BindGroup; 2], bg_first: [BindGroup; 3], bg_b: Vec<BindGroup> }

impl Lens {
    pub fn new(dev: &Device, l: &PipelineLayout, m: &ShaderModule) -> Self {
        let one = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        let mk = |f: &str, t: TextureFormat, add: bool| dev.create_render_pipeline(&RenderPipelineDescriptor { label: Some(f), layout: Some(l), vertex: VertexState { module: m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(FragmentState { module: m, entry_point: Some(f), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: t, blend: add.then_some(BlendState { color: one, alpha: one }), write_mask: ColorWrites::ALL })] }), multiview_mask: None, cache: None });
        Lens { ao: mk("fs_ao", VEL, false), ao_mix: mk("fs_ao_mix", HDR, false), pre: mk("fs_pre", HDR, false), gather: mk("fs_gather", HDR, false), dof: mk("fs_dof", HDR, false), tile: mk("fs_tile", VEL, false), blur: mk("fs_blur", HDR, false), down: mk("fs_down", HDR, false), up: mk("fs_up", HDR, true) }
    }
}
impl LensT {
    #[allow(clippy::too_many_arguments)]
    pub fn new(d: &Device, l: &BindGroupLayout, w: u32, h: u32, color: &Tex, color2: &Tex, depth: &Tex, vel: &Tex, nrm: &Tex, hist: &[Tex; 2]) -> Self {
        let u = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING; let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        let (ao, half, dof, tile, mb) = (tex(d, hw, hh, VEL, u), tex(d, hw, hh, HDR, u), tex(d, hw, hh, HDR, u), tex(d, w.div_ceil(16), h.div_ceil(16), VEL, u), tex(d, w, h, HDR, u));
        let bloom: Vec<Tex> = (1..=LEVELS as u32).map(|k| tex(d, (w >> k).max(1), (h >> k).max(1), HDR, u)).collect();
        let bg = |v: [&Tex; 4]| { let e: Vec<BindGroupEntry> = v.iter().enumerate().map(|(k, v)| BindGroupEntry { binding: k as u32, resource: BindingResource::TextureView(&v.v) }).collect(); d.create_bind_group(&BindGroupDescriptor { label: None, layout: l, entries: &e }) };
        LensT { bg_ao: bg([nrm, depth, nrm, nrm]), bg_ao_mix: bg([color2, depth, &ao, nrm]), bg_pre: bg([color, depth, nrm, nrm]), bg_gather: bg([&half, depth, nrm, nrm]), bg_dof: bg([color, depth, &dof, nrm]), bg_tile: bg([vel, depth, nrm, nrm]),
            bg_blur: [bg([&hist[0], depth, vel, &tile]), bg([&hist[1], depth, vel, &tile])], bg_first: [bg([&hist[0], depth, nrm, nrm]), bg([&hist[1], depth, nrm, nrm]), bg([&mb, depth, nrm, nrm])], bg_b: bloom.iter().map(|b| bg([b, depth, nrm, nrm])).collect(), ao, half, dof, tile, mb, bloom }
    }
}
/// 一次全螢幕繪製
fn full(enc: &mut CommandEncoder, to: &TextureView, keep: bool, p: &RenderPipeline, g0: &BindGroup, g1: &BindGroup) {
    let load = if keep { LoadOp::Load } else { LoadOp::Clear(Color::TRANSPARENT) };
    let mut r = enc.begin_render_pass(&RenderPassDescriptor { label: Some("lens"), color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })], ..Default::default() });
    r.set_pipeline(p); r.set_bind_group(0, g0, &[]); r.set_bind_group(1, g1, &[]); r.draw(0..3, 0..1);
}
impl Lens {
    /// 主畫面畫完、霧還沒加的時候：算遮蔽，只壓暗環境光的那一份（顏色圖的 alpha 存著比例）。呼叫前 color 要先拷到 color2
    pub fn occlude(&self, enc: &mut CommandEncoder, t: &LensT, g: &BindGroup, color: &Tex) { full(enc, &t.ao.v, false, &self.ao, g, &t.bg_ao); full(enc, &color.v, false, &self.ao_mix, g, &t.bg_ao_mix); }
    /// 讀 color，結果寫到 to
    pub fn focus(&self, enc: &mut CommandEncoder, t: &LensT, g: &BindGroup, to: &Tex) { full(enc, &t.half.v, false, &self.pre, g, &t.bg_pre); full(enc, &t.dof.v, false, &self.gather, g, &t.bg_gather); full(enc, &to.v, false, &self.dof, g, &t.bg_dof); }
    /// 讀這一格的反鋸齒結果，寫到 `mb`
    pub fn motion(&self, enc: &mut CommandEncoder, t: &LensT, g: &BindGroup, hi: usize) { full(enc, &t.tile.v, false, &self.tile, g, &t.bg_tile); full(enc, &t.mb.v, false, &self.blur, g, &t.bg_blur[hi]); }
    /// src：0、1 是反鋸齒的兩張，2 是動態模糊的結果
    pub fn bloom(&self, enc: &mut CommandEncoder, t: &LensT, g: &BindGroup, src: usize) {
        for k in 0..LEVELS { full(enc, &t.bloom[k].v, false, &self.down, g, if k == 0 { &t.bg_first[src] } else { &t.bg_b[k - 1] }); }
        for k in (0..LEVELS - 1).rev() { full(enc, &t.bloom[k].v, true, &self.up, g, &t.bg_b[k + 1]); }
    }
}
