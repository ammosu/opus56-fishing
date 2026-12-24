pub mod audio;
pub mod coach;
pub mod game;
pub mod gfx;
pub mod hud;
pub mod math;
pub mod sim;
#[cfg(target_arch = "wasm32")]
pub mod web;

/// 要求裝置：盡量用預設限制，瀏覽器與手機才跑得動
pub async fn device(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let a = instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: surface, ..Default::default() }).await.expect("no adapter");
    let want = (wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS) & a.features();
    let (d, q) = a.request_device(&wgpu::DeviceDescriptor { required_features: want, ..Default::default() }).await.expect("no device");
    (a, d, q)
}
