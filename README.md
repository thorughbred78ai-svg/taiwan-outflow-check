# 台灣開發出流檢核工具（taiwan-outflow-check）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-outflow-check)](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-outflow-check.git && cd taiwan-outflow-check && cargo run --release`，然後開啟 <http://127.0.0.1:8905>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。台灣水資源開放系列 #6。

Rust axum 單一服務（綁 `127.0.0.1:8905`，前端內嵌 binary、無外部依賴、免金鑰），做開發案出流管制的規劃級初估檢核：

- **開發前/後尖峰流量**：合理化公式 `Q = C·I·A / 360`（Q：m³/s，I：mm/hr，A：公頃）；集水面積、開發前/後逕流係數、設計雨量強度與集流時間皆可手動輸入。強度 I 可由同系列 [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf)（Horner 公式、埠 8902）估算後填入
- **允許放流量 Qa 檢核**：三種訂定方式——開發前尖峰（逕流零增量概念）、單位面積允許放流量 × 面積、直接輸入 Qa；顯示超出量與需削減率
- **滯洪池量體估算（三角歷線法）**：入流歷線尖峰為開發後 Q、到峰時間 tp = 開發後 Tc、基期 tb = tp×(1+退水比)；所需量體為歷線高出 Qa 之部分（相似三角形）`V = 0.5·tb·(Qp−Qa)²/Qp`，可乘安全係數，並給單位面積量體（m³/公頃）
- **Level-pool 滯洪池演算**：矩形池底 L×W＋邊坡 z 的水位-面積-蓄水量關係，孔口（Cd·Ao·√(2g·h)）＋堰（Cw·L·h^1.5）出流，`dS/dt = I − O` 梯形法逐步演算；輸出尖峰出流、最高水深、出水高餘裕、退水時間與入/出流歷線圖
- **抽水機檢核表**：單機容量、安裝/備援台數、值勤容量、所需總台數、排空時間 vs 目標退水時間
- **多情境比較**：保存多組輸入快照並排比較 Q、Qa、所需量體、尖峰出流、最高水深與檢核結果
- **檢核報告匯出**：CSV（輸入、尖峰、量體、演算、抽水機、情境、演算歷線）與列印（print CSS）
- **雙語介面**：頁首按鈕即時切換繁體中文 / English，偏好存 localStorage（`taiwan-outflow-check-lang`）

## 法規概念與參數來源（重要）

法規背景：水利法第七章之一「逕流分擔與出流管制」（第 83-2 至 83-13 條，2018 年增訂），及「出流管制計畫書與規劃書審核監督及免辦認定辦法」「出流管制計畫書與規劃書檢核基準及洪峰流量計算方法」。實務上允許放流量（出流管制量 Qa）依聯外排水路通洪能力與重現期（如 Q10/Q5/Q2）等訂定，**各縣市標準、門檻不一且可能修正**；本工具所有參數皆可調整，**不宣稱符合任何審查標準**，正式送審前請向主管機關確認現行規定並經專業技師簽證檢核。

預設值出處（皆為教科書/規劃參考值，可調整）：

| 參數 | 預設 | 出處/說明 |
|---|---|---|
| 逕流係數 C | 開發前 0.45、開發後 0.85 | 參考範圍：綠地/農地 0.30–0.50、住宅 0.50–0.70、商業/工業 0.70–0.90、不透水鋪面/屋頂 0.85–0.95（教科書/規劃常用值）；實際應依適用規範（如水土保持技術規範、縣市出流管制檢核基準）與土地利用核定 |
| 退水比 | 1.67（tb = 2.67·tp） | SCS 三角單位歷線形狀（USDA，公共領域方法） |
| 孔口 Cd | 0.62 | 孔口流教科書常用值 |
| 堰 Cw | 1.7（SI） | 寬頂堰近似值 |
| 安全係數 | 1.0 | 使用者依案件需求調整 |

方法概念借鑑 US EPA SWMM 蓄水單元之 level-pool（storage）演算概念（EPA SWMM 為 public domain）；本工具為獨立實作，未複製任何 GPL 程式碼。

## API

```bash
curl http://127.0.0.1:8905/api/health
curl http://127.0.0.1:8905/api/defaults
curl -X POST http://127.0.0.1:8905/api/check -H 'content-type: application/json' -d '{
  "area_ha":5,"c_pre":0.45,"c_post":0.85,"intensity_mm_hr":100,
  "tc_pre_min":30,"tc_post_min":15,"allowable_mode":"pre_peak",
  "pond":{"bottom_length_m":20,"bottom_width_m":15,"side_slope_z":1.5,"design_depth_m":2},
  "outlet":{"orifice_diameter_m":0.45,"orifice_cd":0.62,"orifice_invert_m":0,
            "weir_crest_m":1.7,"weir_length_m":2,"weir_cw":1.7},
  "pump":{"unit_capacity_m3_s":0.35,"installed_units":3,"standby_units":1,"target_drawdown_hr":24}}'
# allowable_mode 另可為 "unit"（加 allowable_unit_m3_s_ha）或 "direct"（加 allowable_direct_m3_s）
```

## 建置與執行

```bash
cargo build --release
./target/release/taiwan-outflow-check
# 開啟 http://127.0.0.1:8905（PORT 環境變數可改埠）
cargo test   # 含手算對照（合理化公式、三角滯洪量體、池體幾何、孔口/堰、routing 質量守恆、抽水機）
```

## systemd socket activation（閒置自動停）

程式支援 systemd socket activation（無額外依賴）：由 `taiwan-outflow-check.socket` 常駐監聽 `127.0.0.1:8905`，第一個連線才喚醒 `taiwan-outflow-check.service`（fd 3 傳入 listening socket，程式偵測 `LISTEN_FDS` 後接手）；閒置超過 `IDLE_TIMEOUT_SECS` 秒（service 預設 600，設 0 停用）自行 exit 0，socket 仍在、下次連線再喚醒。直接執行 binary 則照常自行 bind。unit 範例在 [`systemd/`](systemd/)（路徑為作者機器佈局，複製後請改 ExecStart / WorkingDirectory）：

```bash
cp systemd/taiwan-outflow-check.service systemd/taiwan-outflow-check.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-outflow-check.service   # service 不要 enable
systemctl --user enable --now taiwan-outflow-check.socket     # 只 enable socket
curl http://127.0.0.1:8905/                                   # 首次連線喚醒
```

## 記憶體分配器

全域分配器採 [mimalloc](https://github.com/microsoft/mimalloc)（feature `mimalloc`，預設啟用）；`cargo build --release --no-default-features` 可改回系統分配器。小型服務建議 `MIMALLOC_ARENA_EAGER_COMMIT=0 MIMALLOC_PURGE_DELAY=0` 降低閒置 RSS（unit 範例已設定）。

## 台灣水資源開放系列

| 工具 | 說明 | 埠 |
|---|---|---|
| [taoyuan-impact](https://github.com/thorughbred78ai-svg/taoyuan-impact) | 桃園災害衝擊平台（淹水/避難/警戒圖層） | 8888 |
| [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | 台灣即時水情 API 整合（河川/地下水/水庫/警戒） | 8901 |
| [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | 降雨頻率 / IDF（Horner 公式、設計雨型、合理化公式） | 8902 |
| [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | 水質指標 RPI / CTSI 計算 | 8903 |
| **taiwan-outflow-check（本工具，#6）** | 開發出流檢核（允許放流、滯洪量體、level-pool 演算、抽水機） | 8905 |

## 限制

- 規劃級初估：合理化公式適用小集水區；三角歷線為簡化入流形狀，正式案件應依檢核基準以核定設計雨型/單位歷線演算（如 24 小時雨型歷線）
- Qa、各縣市門檻與量體標準不一且可能修正；本工具不宣稱符合出流管制審查，參數須向主管機關確認
- 滯洪池為單一矩形池＋孔口/堰出流，未含入滲、蒸發、串聯池、管涵水理、尾水位影響與沉砂量體
- 抽水機檢核未含揚程、泵曲線、啟停水位與電力備援
- 僅綁 127.0.0.1、無登入；對外提供服務前請自行加反向代理與存取控制

---

## English

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-outflow-check)](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-outflow-check.git && cd taiwan-outflow-check && cargo run --release`, then open <http://127.0.0.1:8905>. Prebuilt binaries (Linux x86_64) are on [Releases](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases).

Creator: HHHuang. License: MIT (see LICENSE). Taiwan Water Open Series #6.

A single Rust axum service (bound to `127.0.0.1:8905`, front end embedded in the binary, no external dependencies, no API key) for planning-level outflow-control checks for land development in Taiwan:

- **Pre/post-development peak flow**: rational method `Q = C*I*A / 360` (Q in m3/s, I in mm/hr, A in hectares); catchment area, pre/post runoff coefficients, design intensity and times of concentration are all manual inputs. Intensity I can be estimated with the companion [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) tool (Horner formula, port 8902) and pasted in
- **Allowable discharge Qa check**: three bases - pre-development peak (zero runoff increase), unit-area allowable times area, or direct Qa entry; shows the excess and the reduction percentage needed
- **Detention volume (triangular hydrograph)**: inflow peak = post-development Q, time to peak tp = post-development Tc, base time tb = tp*(1+recession ratio); required volume is the hydrograph part above Qa (similar triangles), `V = 0.5*tb*(Qp-Qa)^2/Qp`, with an optional safety factor and unit volume (m3/ha)
- **Level-pool pond routing**: stage-area-storage for a rectangular bottom L x W with side slope z, orifice (`Cd*Ao*sqrt(2g*h)`) plus weir (`Cw*L*h^1.5`) outlet, trapezoidal `dS/dt = I - O` routing; outputs peak outflow, maximum depth, freeboard, drawdown time and inflow/outflow hydrograph chart
- **Pump check table**: unit capacity, installed/standby units, duty capacity, total units required, emptying time vs target drawdown time
- **Scenario comparison**: save input snapshots and compare Q, Qa, required volume, peak outflow, maximum depth and verdict side by side
- **Report export**: CSV (inputs, peaks, detention, routing, pumps, scenarios, routing series) and printing (print CSS)
- **Bilingual UI**: header toggle switches Traditional Chinese / English instantly; preference stored in localStorage (`taiwan-outflow-check-lang`)

## Regulatory context and parameter sources (important)

Regulatory background: Chapter 7-1 of Taiwan's Water Act, Runoff Sharing and Outflow Control (Articles 83-2 to 83-13, added 2018), plus the outflow-control plan review rules and the review criteria / peak-flow calculation method. In practice the allowable discharge (outflow-control quantity Qa) is set from the receiving drainage capacity and return period (for example Q10/Q5/Q2); **standards and thresholds differ by city/county and may be amended**. Every parameter in this tool is adjustable and it **does not claim compliance with any review standard**; confirm current rules with the competent authority and have formal submissions certified by a licensed professional engineer.

Default values and sources (textbook/planning reference values, all adjustable):

| Parameter | Default | Source / note |
|---|---|---|
| Runoff coefficient C | 0.45 pre, 0.85 post | Reference ranges: green/agricultural 0.30-0.50, residential 0.50-0.70, commercial/industrial 0.70-0.90, impervious pavement/roof 0.85-0.95 (textbook/planning values); adopt per the applicable standard (for example soil-and-water conservation technical norms or city/county outflow-control review criteria) and land use |
| Recession ratio | 1.67 (tb = 2.67 tp) | SCS triangular unit-hydrograph shape (USDA, public-domain method) |
| Orifice Cd | 0.62 | Textbook orifice-flow value |
| Weir Cw | 1.7 (SI) | Broad-crested weir approximation |
| Safety factor | 1.0 | Adjust per project requirements |

The level-pool routing concept follows US EPA SWMM storage units (EPA SWMM is public domain); this is an independent implementation and copies no GPL code.

## API

See the Chinese section above for curl examples: `GET /api/health`, `GET /api/defaults`, `POST /api/check` (`allowable_mode` is `pre_peak`, `unit` with `allowable_unit_m3_s_ha`, or `direct` with `allowable_direct_m3_s`).

## Build and run

```bash
cargo build --release
./target/release/taiwan-outflow-check
# Open http://127.0.0.1:8905 (PORT env var changes the port)
cargo test   # hand-calculation checks: rational method, triangular detention, pond geometry, orifice/weir, routing mass balance, pumps
```

## systemd socket activation (idle auto-exit)

The program supports systemd socket activation with no extra dependencies: `taiwan-outflow-check.socket` listens on `127.0.0.1:8905` and wakes `taiwan-outflow-check.service` on the first connection (listening socket passed as fd 3; the program checks `LISTEN_FDS`). After idling longer than `IDLE_TIMEOUT_SECS` (600 in the example unit; 0 disables) it exits with code 0 and is woken again by the next connection. Running the binary directly binds as usual. Example units are in [`systemd/`](systemd/) (paths reflect the author's machine; adjust ExecStart / WorkingDirectory after copying). Enable only the socket, not the service.

## Memory allocator

The global allocator is [mimalloc](https://github.com/microsoft/mimalloc) (feature `mimalloc`, enabled by default); `cargo build --release --no-default-features` falls back to the system allocator. For small services, `MIMALLOC_ARENA_EAGER_COMMIT=0 MIMALLOC_PURGE_DELAY=0` reduces idle RSS (already set in the example unit).

## Taiwan Water Open Series

| Tool | Description | Port |
|---|---|---|
| [taoyuan-impact](https://github.com/thorughbred78ai-svg/taoyuan-impact) | Taoyuan disaster-impact platform (flood / shelter / alert layers) | 8888 |
| [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | Taiwan realtime water-data API integration (river / groundwater / reservoir / alerts) | 8901 |
| [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | Rainfall frequency / IDF (Horner formula, design hyetograph, rational method) | 8902 |
| [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | Water-quality indices RPI / CTSI calculator | 8903 |
| **taiwan-outflow-check (this tool, #6)** | Development outflow check (allowable discharge, detention volume, level-pool routing, pumps) | 8905 |

## Limitations

- Planning-level estimate: the rational method suits small catchments and the triangular hydrograph is a simplified inflow shape; formal cases should route the adopted design storm / unit hydrograph (for example a 24-hour hyetograph) under the review criteria
- Qa, city/county thresholds and detention standards differ and may be amended; this tool does not claim compliance with outflow-control review - confirm parameters with the competent authority
- Single rectangular pond with orifice/weir outlet only; no infiltration, evaporation, ponds in series, conduit hydraulics, tailwater effects or sediment volume
- Pump check excludes head, pump curves, start/stop levels and power backup
- Binds 127.0.0.1 only with no login; add a reverse proxy and access control before exposing it

<!-- related-projects -->
## 相關專案 / Related projects

- 台灣水資源開放系列入口 / Taiwan Water Open Series portal: https://github.com/thorughbred78ai-svg/taiwan-water-open-series
- 全部公開專案 / All public projects: https://github.com/thorughbred78ai-svg?tab=repositories
- 創作者 / Creator: HHHuang（MIT License）
