"""把 WAV 畫成頻譜圖：python tools/spec.py a.wav out.png"""
import sys, wave, numpy as np
from PIL import Image
w = wave.open(sys.argv[1]); a = np.frombuffer(w.readframes(w.getnframes()), np.int16).reshape(-1, w.getnchannels()).mean(1) / 32768; n, h = 2048, max(512, len(a) // 1900)
f = np.stack([np.abs(np.fft.rfft(a[i:i + n] * np.hanning(n))) for i in range(0, len(a) - n, h)], 1); d = np.clip((20 * np.log10(f + 1e-6) + 60) / 90, 0, 1)
y = (np.geomspace(60, 16000, 420) / (w.getframerate() / 2) * (n / 2)).astype(int)[::-1]; g = d[y]; im = np.stack([np.clip(g * 1.8, 0, 1), np.clip(g * 1.8 - 0.5, 0, 1), np.clip(0.5 - np.abs(g - 0.3) * 2, 0, 1)], 2); Image.fromarray((im * 255).astype(np.uint8)).save(sys.argv[2])
