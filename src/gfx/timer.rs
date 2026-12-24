//! GPU 計時：在各段繪製之間記時間戳，`--perf` 用來找最貴的一段。瀏覽器與不支援的裝置會自動略過。
use wgpu::*;
const N: u32 = 24;
pub struct Timer { set: QuerySet, raw: Buffer, read: Buffer, names: Vec<&'static str>, period: f32 }
impl Timer {
    pub fn new(d: &Device, q: &Queue) -> Option<Self> {
        if !d.features().contains(Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS) { return None; }
        let b = |u| d.create_buffer(&BufferDescriptor { label: None, size: N as u64 * 8, usage: u, mapped_at_creation: false });
        Some(Timer { set: d.create_query_set(&QuerySetDescriptor { label: None, ty: QueryType::Timestamp, count: N }), raw: b(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC), read: b(BufferUsages::COPY_DST | BufferUsages::MAP_READ), names: vec![], period: q.get_timestamp_period() })
    }
    pub fn start(&mut self, e: &mut CommandEncoder) { self.names.clear(); e.write_timestamp(&self.set, 0); }
    /// 上一個記號到這裡的時間記在 name 名下
    pub fn mark(&mut self, e: &mut CommandEncoder, name: &'static str) { if self.names.len() as u32 + 1 < N { self.names.push(name); e.write_timestamp(&self.set, self.names.len() as u32); } }
    pub fn end(&mut self, e: &mut CommandEncoder) { let n = self.names.len() as u32 + 1; e.resolve_query_set(&self.set, 0..n, &self.raw, 0); e.copy_buffer_to_buffer(&self.raw, 0, &self.read, 0, n as u64 * 8); }
    /// 送出並等 GPU 做完之後才能呼叫：各段的毫秒數
    pub fn read(&self, d: &Device) -> Vec<(&'static str, f32)> {
        self.read.slice(..).map_async(MapMode::Read, |_| {}); let _ = d.poll(PollType::wait_indefinitely());
        let t: Vec<u64> = { let m = self.read.slice(..).get_mapped_range().unwrap(); m.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect() }; self.read.unmap();
        self.names.iter().enumerate().map(|(i, n)| (*n, t[i + 1].saturating_sub(t[i]) as f32 * self.period * 1e-6)).collect()
    }
}
