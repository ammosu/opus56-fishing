"""閃爍：連續格的二階差分（去掉平滑移動），由上到下分 12 條；用法 python tools/flicker.py 目錄"""
import sys, os
import numpy as np
from PIL import Image
d = sys.argv[1]; F = [np.asarray(Image.open(os.path.join(d, f)).convert('L'), np.float32) for f in sorted(os.listdir(d)) if f.endswith('.png')][3:]
D = np.mean([np.abs(F[i - 1] - 2 * F[i] + F[i + 1]) for i in range(1, len(F) - 1)], 0); H = D.shape[0]
print(d, ' '.join(f'{D[k * H // 12:(k + 1) * H // 12].mean():.2f}' for k in range(12)))
