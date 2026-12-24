// 網頁版新手導覽實測：xvfb-run -a node tools/guidecheck.mjs 輸出目錄。滑鼠拋竿抽竿、按 H 略過、重新整理、?guide=1、觸控，各截圖
import http from 'node:http'; import fs from 'node:fs'; import path from 'node:path'; import { chromium } from 'playwright';
const root = path.resolve(import.meta.dirname, '../web'), out = process.argv[2] || 'out/input'; fs.mkdirSync(out, { recursive: true });
const mime = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const srv = http.createServer((q, r) => { const f = path.join(root, decodeURIComponent(q.url.split('?')[0]).replace(/\/$/, '/index.html')); if (!f.startsWith(root) || !fs.existsSync(f)) { r.writeHead(404); return r.end(); } r.writeHead(200, { 'content-type': mime[path.extname(f)] || 'application/octet-stream' }); fs.createReadStream(f).pipe(r); }).listen(0, '127.0.0.1');
await new Promise(r => srv.once('listening', r)); const url = `http://127.0.0.1:${srv.address().port}/`;
if (/xvfb-run/.test(process.env.XAUTHORITY || '')) { delete process.env.WAYLAND_DISPLAY; process.env.XDG_SESSION_TYPE = 'x11'; } // 視窗只開在虛擬螢幕
const b = await chromium.launch({ headless: false, executablePath: process.env.CHROME || process.env.HOME + '/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome', ignoreDefaultArgs: ['--enable-unsafe-swiftshader'], args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-angle=vulkan', '--disable-vulkan-surface', '--ignore-gpu-blocklist'] });
const open = async (init) => { const c = await b.newContext({ viewport: { width: 960, height: 540 }, hasTouch: true }); const p = await c.newPage(); p.on('pageerror', e => console.log('[error]', e.message)); p.on('console', m => { if (m.type() === 'error') console.log('[console]', m.text()); }); if (init) await p.addInitScript(init); await p.goto(url); await p.waitForFunction(() => window.__result, null, { timeout: 60000 }); await p.waitForTimeout(500); return [c, p]; };
{ const [c, p] = await open(); const shot = n => p.screenshot({ path: `${out}/${n}.png` }); const saved = () => p.evaluate(() => localStorage.getItem('bass_guide'));
  await p.waitForTimeout(700); await shot('1_first'); await p.mouse.move(480, 270); await p.mouse.down(); await p.waitForTimeout(1700); await shot('2_charge'); await p.mouse.up(); await p.waitForTimeout(3000); await shot('3_tug');
  for (let k = 0; k < 2; k++) { await p.mouse.down({ button: 'right' }); await p.waitForTimeout(150); await p.mouse.up({ button: 'right' }); await p.waitForTimeout(600); } await shot('4_reel'); console.log('略過前', await saved());
  await p.keyboard.press('KeyH'); await p.waitForTimeout(400); await shot('5_skipped'); console.log('略過後', await saved());
  await p.reload(); await p.waitForFunction(() => window.__result); await p.waitForTimeout(1500); await shot('6_reload'); await p.goto(url + '?guide=1'); await p.waitForFunction(() => window.__result); await p.waitForTimeout(1500); await shot('7_again'); await c.close(); }
{ const [c, p] = await open(); const s = await c.newCDPSession(p); const t = (type, x, y) => s.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
  await t('touchStart', 700, 300); await p.waitForTimeout(1700); await t('touchEnd'); await p.waitForTimeout(3000); await p.screenshot({ path: out + '/8_touch.png' });
  await t('touchStart', 910, 116); await t('touchEnd'); await p.waitForTimeout(400); await p.screenshot({ path: out + '/9_touch_skip.png' }); await c.close(); }
await b.close(); srv.close(); console.log('導覽實測完成');
