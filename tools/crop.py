"""裁切放大看細節：python tools/crop.py 輸出.jpg 倍率 圖:x0,y0,x1,y1 …（直向排列）"""
import sys
from PIL import Image
out, k = sys.argv[1], float(sys.argv[2]); ims = []
for a in sys.argv[3:]:
    f, b = a.rsplit(':', 1); im = Image.open(f).convert('RGB').crop(tuple(int(v) for v in b.split(','))); ims.append(im.resize((int(im.width * k), int(im.height * k)), Image.LANCZOS))
S = Image.new('RGB', (max(i.width for i in ims), sum(i.height for i in ims))); y = 0
for i in ims: S.paste(i, (0, y)); y += i.height
S.save(out, quality=92)
