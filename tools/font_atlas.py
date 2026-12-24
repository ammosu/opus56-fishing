"""把介面用到的字烘成單張字圖。用法：.venv/bin/python tools/font_atlas.py（字型 Noto Sans CJK TC，OFL）"""
from PIL import Image, ImageDraw, ImageFont
import pathlib, re
root = pathlib.Path(__file__).resolve().parent.parent
text = "".join(p.read_text() for p in [root/"src/game.rs", root/"src/hud.rs", root/"src/coach.rs"] if p.exists())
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

# 圖示：放大四倍畫再縮小，邊緣才平滑
Z = 4
def shape(w, h, fn):
    m = Image.new("L", (w*Z, h*Z), 0); fn(ImageDraw.Draw(m), lambda *a: [v*Z for v in a]); return m.resize((w, h), Image.LANCZOS)
def mouse(part):
    def f(d, k):
        d.rounded_rectangle(k(3, 3, 53, 77), 25*Z, outline=255, width=4*Z)
        if part in "LR":
            m = Image.new("L", d.im.size, 0); e = ImageDraw.Draw(m); e.rounded_rectangle(k(3, 3, 53, 77), 25*Z, fill=255)
            e.rectangle(k(0, 34, 56, 80), fill=0); e.rectangle(k(26, 0, 56, 80) if part == "L" else k(0, 0, 30, 80), fill=0); d.bitmap((0, 0), m, fill=255)
        d.line(k(4, 34, 52, 34), fill=255, width=3*Z); d.line(k(28, 4, 28, 34), fill=255, width=3*Z)
        if part == "W": d.rounded_rectangle(k(20, 10, 36, 32), 8*Z, fill=255)
    return shape(56, 80, f)
def key(w): return shape(w, 80, lambda d, k: (d.rounded_rectangle(k(3, 3, w-3, 77), 14*Z, outline=255, width=4*Z), d.line(k(14, 68, w-14, 68), fill=130, width=3*Z)))
def tap(side):
    def f(d, k): # 橫放的手機，亮的那半邊就是要碰的地方
        d.rounded_rectangle(k(3, 8, 113, 72), 12*Z, outline=255, width=4*Z)
        if side: x = 84 if side == "R" else 32; d.ellipse(k(x-15, 25, x+15, 55), fill=255); d.ellipse(k(x-22, 18, x+22, 62), outline=150, width=3*Z)
        if side == "D": d.polygon(k(60, 34, 84, 34, 72, 54), fill=255)
    return shape(116, 80, f)
def half(left): return shape(40, 80, lambda d, k: d.ellipse(k(0, 0, 80, 80) if left else k(-40, 0, 40, 80), fill=255))
icons = [mouse("-"), mouse("L"), mouse("R"), mouse("W"), key(80), key(124), tap(""), tap("R"), tap("D"),
    shape(56, 80, lambda d, k: (d.rounded_rectangle(k(10, 16, 23, 64), 5*Z, fill=255), d.rounded_rectangle(k(33, 16, 46, 64), 5*Z, fill=255))),
    shape(32, 32, lambda d, k: d.ellipse(k(2, 2, 30, 30), fill=255)), shape(32, 32, lambda d, k: d.ellipse(k(2, 2, 30, 30), outline=255, width=4*Z)), half(True), half(False)]
for i, m in enumerate(icons):
    w, h = m.size
    if x + w + 6 > W: x = 4; y += row + 6; row = 0
    im.paste(m, (x, y)); out.append(f"{0xe000+i} {x} {y} {w} {h} 0 0 {w}"); x += w + 6; row = max(row, h)
H = 1
while H < y + row + 6: H *= 2
im.crop((0, 0, W, H)).save(root/"assets/font.png", optimize=True); (root/"assets/font.txt").write_text("\n".join(out))
print(len(chars), "字", W, H)
