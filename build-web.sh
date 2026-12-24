#!/usr/bin/env bash
# 編成網頁版到 web/pkg
set -e; cd "$(dirname "$0")"
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~"  # 成品不夾帶本機路徑
cargo build --lib --profile web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir web/pkg target/wasm32-unknown-unknown/web/bass.wasm
ls -la web/pkg | awk '{print $5,$9}'
