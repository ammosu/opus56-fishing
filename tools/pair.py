"""同鏡位前後（或參考圖）並排：python tools/pair.py 輸出.jpg 左1 右1 左2 右2 …"""
import sys
from PIL import Image
a = sys.argv[2:]; n = len(a) // 2; W, H = 1000, 562; S = Image.new('RGB', (W * 2, H * n))
for i, f in enumerate(a[:n * 2]): im = Image.open(f).convert('RGB'); S.paste(im.resize((W, int(W * im.height / im.width)), Image.LANCZOS).crop((0, 0, W, H)), (i % 2 * W, i // 2 * H))
import os
for q in (90, 82, 74, 66, 58, 50):  # 縮圖對照要在 500 KB 以內
    S.save(sys.argv[1], quality=q, optimize=True)
    if os.path.getsize(sys.argv[1]) < 490_000: break
