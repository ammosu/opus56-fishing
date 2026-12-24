"""把介面用到的字烘成單張字圖。用法：.venv/bin/python tools/font_atlas.py（字型 Noto Sans CJK TC，OFL）"""
from PIL import Image, ImageDraw, ImageFont
import pathlib, re
root = pathlib.Path(__file__).resolve().parent.parent
text = "".join(p.read_text() for p in [root/"src/game.rs", root/"src/hud.rs"] if p.exists())
chars = set("".join(re.findall(r'"([^"\n]*)"', text))) | set(map(chr, range(32, 127))) | set("公分斤尺牛頓張力出線拖曳×·：！？、，。（）／")
chars = sorted(c for c in chars if c.isprintable())
f = ImageFont.truetype("/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc", 48, index=3)
W = 1024; x = y = 4; row = 0; out = []
im = Image.new("L", (W, 2048), 0); d = ImageDraw.Draw(im); d.rectangle([0, 0, 2, 2], fill=255)
x = 8
for c in chars:
    b = f.getbbox(c); w, h = b[2]-b[0], b[3]-b[1]
    if x + w + 6 > W: x = 4; y += row + 6; row = 0
    d.text((x-b[0], y-b[1]), c, font=f, fill=255)
    out.append(f"{ord(c)} {x} {y} {w} {h} {b[0]} {b[1]} {f.getlength(c):.2f}"); x += w + 6; row = max(row, h)
H = 1
while H < y + row + 6: H *= 2
im.crop((0, 0, W, H)).save(root/"assets/font.png", optimize=True); (root/"assets/font.txt").write_text("\n".join(out))
print(len(chars), "字", W, H)
