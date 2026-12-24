#!/usr/bin/env bash
# 編網頁版並截圖；瀏覽器有任何著色器或執行錯誤就失敗
cd "$(dirname "$0")/.."; unset WAYLAND_DISPLAY; export XDG_SESSION_TYPE=x11; mkdir -p out logs; ./build-web.sh > logs/web.log 2>&1 || { grep -A9 '^error' logs/web.log; exit 1; }
xvfb-run -a timeout 60 node tools/webshot.mjs "${1:-out/w.png}" "${2:-?auto=1}" > logs/webshot.log 2>&1
if grep -E 'Invalid|Error while|\[error\]|panicked|no-webgpu' logs/webshot.log | head -8 | grep .; then echo 網頁版失敗; exit 1; fi
grep -E 'adapter|result' logs/webshot.log && echo 網頁版正常
