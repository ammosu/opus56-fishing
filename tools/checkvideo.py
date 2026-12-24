"""檢查影片：長度、規格、黑格、突然變亮變暗的單格、停格、聲音爆音。用法 python3 tools/checkvideo.py out/demo.mp4"""
import subprocess, sys
import numpy as np
from concurrent.futures import ThreadPoolExecutor
p = sys.argv[1]
def run(*a): return subprocess.run(a, capture_output=True, check=True).stdout
def info(): return run("ffprobe", "-v", "error", "-show_entries", "format=duration,size:stream=codec_name,width,height,r_frame_rate,nb_frames,sample_rate,channels", "-of", "compact=nk=0", p).decode()
def video(): return np.frombuffer(run("ffmpeg", "-v", "error", "-threads", "8", "-i", p, "-vf", "scale=96:54", "-f", "rawvideo", "-pix_fmt", "gray", "-"), np.uint8).reshape(-1, 54, 96).astype(np.float32)
def audio(): return np.frombuffer(run("ffmpeg", "-v", "error", "-i", p, "-f", "f32le", "-ac", "2", "-ar", "48000", "-"), np.float32).reshape(-1, 2)
with ThreadPoolExecutor() as ex: i, v, a = [f.result() for f in (ex.submit(info), ex.submit(video), ex.submit(audio))]
print(i.strip()); bad = 0; m = v.mean((1, 2)); d = np.abs(np.diff(v, axis=0)).mean((1, 2))
print(f"{len(v)} 格；平均亮度最暗 {m.min():.0f}（第 {m.argmin()} 格）、最亮 {m.max():.0f}（第 {m.argmax()} 格）")
dark = np.where(m < 16)[0]; bad += len(dark); print("黑格：", dark[:20].tolist() or "無")
flat = np.where(v.std((1, 2)) < 3)[0]; bad += len(flat); print("整片同色的格：", flat[:20].tolist() or "無")
still = np.where(d < 0.02)[0]; bad += len(still); print("停格：", still[:20].tolist() or "無")
# 單格破圖：跟前後兩格都差很多，但前後兩格彼此很像
one = [k for k in range(1, len(v) - 1) if min(d[k - 1], d[k]) > 6 and np.abs(v[k + 1] - v[k - 1]).mean() < 0.5 * min(d[k - 1], d[k])]; bad += len(one); print("單格破圖：", one[:20] or "無")
print("剪接或切鏡頭：", "、".join(f"{(k + 1) / 60:.2f}" for k in np.where(d > 14)[0]))
print("每秒音量 dB：", " ".join(f"{10 * np.log10((a[k:k + 48000] ** 2).mean() + 1e-12):.0f}" for k in range(0, len(a) - 24000, 48000)), f"　峰值 {np.abs(a).max():.2f}")
j = np.abs(np.diff(a[:, 0], 2)); print(f"波形最大轉折 {j.max():.2f}（{j.argmax() / 48000:.2f} 秒）"); clip = int((np.abs(a) > 0.999).sum()); bad += clip; print("爆音取樣數：", clip)
print("影片正常" if bad == 0 else "影片有問題"); sys.exit(bad != 0)
