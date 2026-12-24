#!/bin/bash
# 一次平行跑完：動作測試、物理測試、自動畫質測試、自動試玩、網頁版、xvfb 視窗。用法 tools/check.sh [種子,種子,…]；約 25 秒
cd "$(dirname "$0")/.."; mkdir -p logs/check; L=logs/check; unset WAYLAND_DISPLAY; export XDG_SESSION_TYPE=x11 # 視窗只開在虛擬螢幕，不要跳到桌面上
if ! cargo build --tests > $L/build.log 2>&1 || ! cargo build >> $L/build.log 2>&1; then grep '^error' -A8 $L/build.log | head -40; echo 編譯失敗; exit 1; fi
( timeout 100 cargo test --test motion -- --nocapture > $L/motion.log 2>&1; echo "動作：$(grep 'test result' $L/motion.log)"; grep panicked -A2 $L/motion.log ) &
( timeout 100 cargo test --test physics -- --nocapture > $L/physics.log 2>&1; echo "物理：$(grep -o 'test result.*' $L/physics.log)"; grep panicked -A2 $L/physics.log ) &
( timeout 110 cargo test --test coach -- --nocapture > $L/coach.log 2>&1; echo "新手導覽：$(grep -o "test result.*" $L/coach.log)"; grep "上手\|panicked" $L/coach.log ) &
( timeout 60 cargo test --test tier > $L/tier.log 2>&1; echo "自動畫質：$(grep -o 'test result.*' $L/tier.log)" ) &
( timeout 100 ./target/debug/bass --play "${1:-1,2,3,4,5,6,7,8,9,10}" good 60 > $L/play.log 2>&1; grep 小計 $L/play.log | cut -c4-90 ) &
( timeout 110 ./tools/webcheck.sh > $L/web.log 2>&1; echo "網頁：$(tail -1 $L/web.log)" ) &
( BASS_SECS=10 BASS_AUTO=1 timeout 60 xvfb-run -a ./target/debug/bass > $L/win.log 2>&1; echo "視窗：$(grep 平均 $L/win.log)"; grep -i "panic\|validation" $L/win.log | head -3 ) &
wait; date +%T
