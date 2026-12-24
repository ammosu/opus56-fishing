# 素材來源

目前沒有下載任何外部貼圖、模型或聲音。唯一的外部來源是介面字形（見表）。魚、釣具、手、植物、石頭、地形、天空、水和音效都由本專案的程式產生。

| 檔案 | 來源 | 授權 |
|---|---|---|
| `assets/font.png` | 介面用到的 192 個字（另有 14 個自己畫的圖示），由 `tools/font_atlas.py` 從本機的 Noto Sans CJK TC Medium 畫成點陣圖 | SIL Open Font License 1.1（**不是 CC0**；允許嵌入與散布） |
| `assets/fish_col.png`、`assets/fish_nrm.png` | 魚皮的顏色、銀光、法線、遮蔽與粗糙度，由 `src/gfx/bake.rs` 計算產生（`bass --bake-fish`） | 本專案 |
| （沒有檔案）枝葉貼圖 | 啟動時由 `src/gfx/foliage.rs` 畫出，樹、灌木、遠林都用它 | 本專案 |
| （沒有檔案）捲線器、竿、軟木、餌、手套、袖子 | 啟動時由 `src/gfx/gear.rs`、`hands.rs`、`arms.rs` 算出網格，花紋在 `mesh.wgsl` 逐像素算；沒有真實品牌 | 本專案 |
| `assets/font.txt` | 同上腳本輸出的字形座標 | 本專案 |

精華片 `out/demo.mp4` 的畫面與聲音全部由遊戲算出，沒有混入外部影片、音樂或音效；`ffmpeg` 只負責編碼。它不進 git，用 `bass --demo` 可以重做。

`ref/` 只供對照，不進 git，也沒有拿來當貼圖。
