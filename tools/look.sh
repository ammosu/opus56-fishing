#!/bin/bash
# 編譯後拍鏡位：tools/look.sh 目錄 鏡位,鏡位 種子；編譯失敗就停，不會拿舊程式拍圖
cd "$(dirname "$0")/.."; cargo build > logs/build.log 2>&1 || { grep -E "^error" -A9 logs/build.log | head -50; echo 編譯失敗，沒有出新圖; exit 1; }
./target/debug/bass --scenes "$2" "$1" 1920 1080 "${3:-5}" 2>&1 | grep -vE "adapter|png" | head -30; date +%T
