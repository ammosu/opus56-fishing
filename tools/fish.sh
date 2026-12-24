#!/usr/bin/env bash
# 魚與手的近看流程：編譯、重烘魚皮、拍鏡位。用法：tools/fish.sh 種子 鏡位,鏡位
cd "$(dirname "$0")/.."; cargo build > logs/build.log 2>&1 || { grep -E "^error" -A9 logs/build.log | head -40; echo 編譯失敗，沒有出新圖; exit 1; }
[ src/gfx/bake.rs -nt assets/fish_col.png ] || [ src/gfx/fishmesh.rs -nt assets/fish_col.png ] && ./target/debug/bass --bake-fish
./target/debug/bass --scenes "${2:-hold,head,release}" out/s5 1920 1080 "${1:-5}" 2>&1 | grep -vE "adapter|png"
date +%T
