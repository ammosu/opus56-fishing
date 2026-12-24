"""縮圖對照表：python tools/sheet.py 輸出.jpg 欄數 格寬 圖1 圖2 …（目錄會展開成裡面的 png）；檔案壓在 500 KB 內"""
import os, sys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageDraw
out, cols, tw = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]); fs = []
for a in sys.argv[4:]: fs += sorted(os.path.join(a, f) for f in os.listdir(a) if f.endswith('.png')) if os.path.isdir(a) else [a]
miss = [f for f in fs if not os.path.exists(f)]; fs = [f for f in fs if os.path.exists(f)]
if miss: print('缺圖：', *miss)
if not fs: sys.exit('沒有任何圖')
def load(f):
    im = Image.open(f).convert('RGB'); im.thumbnail((tw, tw * 2), Image.LANCZOS); ImageDraw.Draw(im).text((5, 3), os.path.basename(f)[:-4], fill=(255, 255, 255), stroke_width=2, stroke_fill=(0, 0, 0)); return im
with ThreadPoolExecutor(8) as ex: ims = list(ex.map(load, fs))
th = max(i.height for i in ims); rows = -(-len(ims) // cols); S = Image.new('RGB', (cols * tw, rows * th), (20, 20, 20))
for k, im in enumerate(ims): S.paste(im, (k % cols * tw, k // cols * th))
os.makedirs(os.path.dirname(out) or '.', exist_ok=True); q = 88
while True:
    S.save(out, quality=q)
    if os.path.getsize(out) < 500_000 or q < 40: break
    q -= 8
print(out, S.size, os.path.getsize(out) // 1024, 'KB')
