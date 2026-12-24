// 網頁版截圖：xvfb-run -a node tools/webshot.mjs out.png [查詢字串]
import http from 'node:http'; import fs from 'node:fs'; import path from 'node:path';
import { chromium } from 'playwright';
const root = path.resolve(import.meta.dirname, '../web');
const mime = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const srv = http.createServer((q, r) => {
  const f = path.join(root, decodeURIComponent(q.url.split('?')[0]).replace(/\/$/, '/index.html'));
  if (!f.startsWith(root) || !fs.existsSync(f)) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { 'content-type': mime[path.extname(f)] || 'application/octet-stream' }); fs.createReadStream(f).pipe(r);
}).listen(0, '127.0.0.1');
await new Promise(r => srv.once('listening', r));
const b = await chromium.launch({ headless: false, executablePath: process.env.CHROME || process.env.HOME + '/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome', ignoreDefaultArgs: ['--enable-unsafe-swiftshader'],
  args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan', '--disable-vulkan-surface', '--ignore-gpu-blocklist'] });
const p = await b.newPage({ viewport: { width: 1280, height: 720 } });
p.on('console', m => console.log('[console]', m.type(), m.text())); p.on('pageerror', e => console.log('[error]', e.message));
await p.goto(`http://127.0.0.1:${srv.address().port}/${process.argv[3] || ''}`);
await p.waitForFunction(() => window.__result, null, { timeout: 60000 }).catch(e => console.log(e.message));
console.log(await p.evaluate(() => ({ adapter: window.__adapter, result: window.__result })));
await p.waitForTimeout(500); await p.screenshot({ path: process.argv[2] }); await b.close(); srv.close();
