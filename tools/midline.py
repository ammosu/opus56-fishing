"""畫脊椎中線的俯視圖：先跑 cargo test --test motion -- --ignored midlines，再 python tools/midline.py 輸出.png"""
import sys
from PIL import Image, ImageDraw
R = {}
for l in open('out/midlines.txt'):
    a = l.split(); R.setdefault(a[0], []).append((float(a[1]), [(float(a[i]), float(a[i + 1])) for i in range(2, len(a), 2)]))
W, H = 460, 760; S = Image.new('RGB', (W * len(R), H), (245, 245, 242)); D = ImageDraw.Draw(S)
for c, (n, L) in enumerate(R.items()):
    P = [p for _, l in L for p in l]; x0, x1, y0, y1 = min(p[0] for p in P), max(p[0] for p in P), min(p[1] for p in P), max(p[1] for p in P)
    k = min((W - 60) / max(x1 - x0, 0.30), (H - 80) / max(y1 - y0, 0.30)); ox = c * W + W / 2 - (x0 + x1) / 2 * k; oy = 40 + (H - 40) / 2 - (y0 + y1) / 2 * k
    for i, (t, l) in enumerate(L):
        f = i / max(len(L) - 1, 1); col = (int(30 + 200 * f), int(90 - 40 * f), int(200 - 170 * f)); q = [(ox + x * k, oy + y * k) for x, y in l]
        D.line(q, fill=col, width=3); D.ellipse([q[0][0] - 5, q[0][1] - 5, q[0][0] + 5, q[0][1] + 5], fill=col)
    D.text((c * W + 10, 8), f'{n}  {L[0][0]:.2f}-{L[-1][0]:.2f}s  1L={0.45 * k:.0f}px', fill=(0, 0, 0))
S.save(sys.argv[1])
