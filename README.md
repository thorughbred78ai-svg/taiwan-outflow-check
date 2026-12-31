# Taiwan Outflow Check — Navigate outflow-control approval

> **Pain point:** Outflow-control applications stall on thresholds and forms. This assistant covers regulations, process, checklists and conservative detention estimates.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-outflow-check && cd taiwan-outflow-check && cargo run --release → http://127.0.0.1:8905`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣出流管制計畫申請輔助平台（taiwan-outflow-check）v2.0.0

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-outflow-check)](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-outflow-check.git && cd taiwan-outflow-check && cargo run --release`，然後開啟 <http://127.0.0.1:8905>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。台灣水資源開放系列 #6。

Rust axum 單一服務（綁 `127.0.0.1:8905`，前端內嵌 binary、無外部依賴、免金鑰）。v2.0.0 由檢核工具延伸為申請輔助平台，六個分頁：檢核計算、法規與門檻、申請流程與表格、資料檢核表、保守滯洪估算、案例驗證。

- **法規查詢與門檻判斷**：條文摘要關鍵字搜尋（水利法 83-7~83-10、審核監督及免辦認定辦法、檢核基準 114.9.5 修正）；輸入面積/都市計畫樣態/階段，初步判斷需規劃書或計畫書、簡易或一般基準
- **申請流程與表格**：登錄取號→目的事業受理轉送→審查→核定→開工→施工監督→完工檢查步驟圖；中央格式與桃園/新北/臺中連結彙整（標示 curl 驗證日期 2026-12-25）
- **所需資料檢核表**：21 項可勾選（申請文件、技師證照、集水區排水路、暴雨量/Horner、CN 值、聯外通洪、外水位、設施布置圖等），進度 %、localStorage 保存、CSV/列印匯出
- **保守滯洪量體初步估算**：保守預設開發後 C=0.95、安全係數 ≥1.2、簡易基準下限 520 m³/ha 與出流上限 0.16 m³/s/ha；`V = max(三角歷線量體×安全係數, 520×面積) + 淹水補償量`，含 C/雨量 ±20% 敏感度表，並整合進檢核計算結果與 CSV
- **案例驗證**：省道台1線 346K+600~350K+300 拓寬（5.7268 ha，須留設約 5,187 m³、設計 6,402 m³、安全係數 1.20~1.28）；520 下限 2,978 m³ 同量級，差額以淹水補償與分區留設說明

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

### v2 法規摘要與連結（2026-12-25 curl 驗證）

- 水利法第 83-7 至 83-10 條：[全國法規資料庫](https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0110001)（curl 200）
- 出流管制計畫書與規劃書審核監督及免辦認定辦法：[經濟部主管法規](https://law.moea.gov.tw/LawContent.aspx?id=GL000738)（curl 403，網站阻擋程式抓取，請以瀏覽器開啟）
- 檢核基準及洪峰流量計算方法 114.9.5 修正（第十四、十五點）：[行政院公報 PDF](https://gazette.nat.gov.tw/EG_FileManager/eguploadpub/eg031169/ch04/type1/gov31/num7/Eg.pdf)（curl 200）。簡易基準：1 公頃以上未達 2 公頃、2~5 公頃且聯外排水達 10 年通洪並重力排水、免建照農林漁牧與地面型太陽光電，滯洪每公頃 ≥520 m³、10 年出流每公頃 ≤0.16 m³/s；一般基準開發後 2/5/10 年洪峰 ≤ 開發前、滯洪演算安全係數 ≥1.2。適用門檻一般 1 公頃以上（都市計畫新建建築 0.2 公頃以上），地方可能更嚴
- 水利署出流管制系統專區：<https://web.wra.gov.tw/outflow/Wrap_OutflowCtrl/wra_web/topic_catalog_07.html>（curl 200）；計畫書格式附件見[法規彙編 PDF](https://www-ws.wra.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDAxL3JlbGZpbGUvMC82NjE5LzhjMTMyNDU5LTFlZTItNGIxNS1hNTgyLTliMTg0ZDFhODU0Yy5wZGY%3D&n=6YCV5rWB5YiG5pOU5Ye65rWB566h5Yi25rOV6KaP5b2Z57eoKEE06ZuZ6Z2i5YiX5Y2wKS5wZGYucGRm&icon=.pdf)（curl 200）
- 水務主管機關審查頁：<https://wrb.tycg.gov.tw/cp.aspx?n=10847>（curl 200；90 工作日內完成審查、審查以三次為限，以現行公告為準）
- 案例簡報（台1線拓寬）：[水利署公開 PDF](https://web.wra.gov.tw/outflow/wrap_outflowctrl/wra_web/download/%E5%87%BA%E6%B5%81%E7%AE%A1%E5%88%B6%E5%AF%A6%E5%8B%99%E8%88%87%E6%A1%88%E4%BE%8B%28%E9%81%93%E8%B7%AF%E9%A1%9E%E5%88%A5%29.pdf)（curl 200）。GitHub 無成熟台灣出流管制申請平台；EPA SWMM（public domain）、PySWMM（MIT）僅借鑑演算概念，未複製碼

預設值出處（皆為教科書/規劃參考值，可調整）：

| 參數 | 預設 | 出處/說明 |
|---|---|---|
| 逕流係數 C | 開發前 0.45、開發後 0.85 | 參考範圍：綠地/農地 0.30–0.50、住宅 0.50–0.70、商業/工業 0.70–0.90、不透水鋪面/屋頂 0.85–0.95（教科書/規劃常用值）；實際應依適用規範（如水土保持技術規範、縣市出流管制檢核基準）與土地利用核定 |
| 退水比 | 1.67（tb = 2.67·tp） | SCS 三角單位歷線形狀（USDA，公共領域方法） |
| 孔口 Cd | 0.62 | 孔口流教科書常用值 |
| 堰 Cw | 1.7（SI） | 寬頂堰近似值 |
| 安全係數 | 檢核頁 1.0；保守估算 ≥1.2 | 一般基準滯洪演算安全係數 ≥1.2；保守估算強制至少 1.2 |
| 簡易基準下限/上限 | 520 m³/ha、0.16 m³/s/ha | 檢核基準第十四點（114.9.5 修正） |
| 保守開發後 C | 0.95 | 不透水鋪面/屋頂參考上限，申請前篩選用 |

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
curl -X POST http://127.0.0.1:8905/api/threshold -H 'content-type: application/json' -d '{"area_ha":1.5,"category":"general","stage":"construction","downstream_capacity_q10":false,"gravity_drainage":true}'
curl -X POST http://127.0.0.1:8905/api/estimate -H 'content-type: application/json' -d '{"area_ha":5,"c_pre":0.45,"c_post":0.95,"intensity_mm_hr":100,"tc_post_min":20,"safety_factor":1.2,"compensation_m3":0}'
curl http://127.0.0.1:8905/api/case
curl http://127.0.0.1:8905/api/resources
```

## 建置與執行

```bash
cargo build --release
./target/release/taiwan-outflow-check
# 開啟 http://127.0.0.1:8905（PORT 環境變數可改埠）
cargo test   # 含手算對照（合理化公式、三角滯洪量體、池體幾何、孔口/堰、routing 質量守恆、抽水機、520 下限、台1線案例、門檻判斷、敏感度）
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
| **taiwan-outflow-check（本工具，#6）** | 出流管制計畫申請輔助（法規/門檻、流程表格、檢核表、保守估算、案例、檢核演算） | 8905 |

## 限制

- **初步估算非審查核定**：門檻判斷、保守量體與案例對照僅供申請前規劃；核定量體須依核定雨型/歷線演算、分區布置、淹水補償、聯外通洪與尾水位檢核，並經技師簽證與主管機關審查
- 規劃級初估：合理化公式適用小集水區；三角歷線為簡化入流形狀，正式案件應依檢核基準以核定設計雨型/單位歷線演算（如 24 小時雨型歷線）
- Qa、各縣市門檻與量體標準不一且可能修正；本工具不宣稱符合出流管制審查，參數須向主管機關確認
- 滯洪池為單一矩形池＋孔口/堰出流，未含入滲、蒸發、串聯池、管涵水理、尾水位影響與沉砂量體
- 抽水機檢核未含揚程、泵曲線、啟停水位與電力備援
- 僅綁 127.0.0.1、無登入；對外提供服務前請自行加反向代理與存取控制

## Telegram 查詢與推播範例

[`telegram/`](telegram/) 提供標準函式庫 Python Bot 範例：`/threshold`、`/estimate`、`/resources`、`/case` 指令查詢、`/status` 狀態查詢與訂閱變更推播（snapshot 去重）。token 只走環境變數、chat id 白名單，詳見 [telegram/README.md](telegram/README.md)。

---

## English

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-outflow-check)](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-outflow-check.git && cd taiwan-outflow-check && cargo run --release`, then open <http://127.0.0.1:8905>. Prebuilt binaries (Linux x86_64) are on [Releases](https://github.com/thorughbred78ai-svg/taiwan-outflow-check/releases).

Creator: HHHuang. License: MIT (see LICENSE). Taiwan Water Open Series #6.

A single Rust axum service (bound to `127.0.0.1:8905`, front end embedded in the binary, no external dependencies, no API key). v2.0.0 extends the check tool into an application assistant with six tabs: Check, Regulations, Process & Forms, Document Checklist, Conservative Estimate and Case Validation.

- **Regulation lookup and threshold judgement**: keyword search over article summaries (Water Act Articles 83-7 to 83-10, the review/supervision/exemption rules, and the review criteria as amended 2025-09-05); enter area, urban-plan category and stage for a preliminary planning-report vs plan and simplified vs general criteria judgement
- **Process and forms**: step diagram (register, industry-authority forwarding, review, approval, construction, supervision, completion inspection) and central plus Taoyuan/New Taipei/Taichung links with curl verification dates (2026-12-25)
- **Document checklist**: 21 tickable items (application documents, engineer licences, catchment/drainage, rainfall/Horner, CN values, receiving-drainage capacity, tailwater, facility layout), progress percentage, localStorage persistence, CSV/print export
- **Conservative detention screening**: post-development C = 0.95, safety factor at least 1.2, simplified floor 520 m3/ha and outflow cap 0.16 m3/s/ha; `V = max(triangular volume x safety factor, 520 x area) + flood compensation`, with C/rainfall +/-20% sensitivity, also integrated into the check result and CSV
- **Case validation**: Provincial Highway 1 widening, 346K+600 to 350K+300 (5.7268 ha, required about 5,187 m3, design 6,402 m3, safety factors 1.20-1.28); the 520 floor (2,978 m3) is the same order of magnitude, with the gap explained by flood compensation and subcatchment layout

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

### v2 regulation summary and links (curl-verified 2026-12-25)

- Water Act Articles 83-7 to 83-10: [Laws and Regulations Database](https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0110001) (curl 200)
- Review, supervision and exemption rules: [Ministry of Economic Affairs law system](https://law.moea.gov.tw/LawContent.aspx?id=GL000738) (curl 403; scripted fetching is blocked, open in a browser)
- Review criteria and peak-flow method, amended 2025-09-05 (points 14-15): [Executive Yuan Gazette PDF](https://gazette.nat.gov.tw/EG_FileManager/eguploadpub/eg031169/ch04/type1/gov31/num7/Eg.pdf) (curl 200). Simplified criteria (1 to under 2 ha; 2-5 ha with Q10-capable receiving drainage and gravity outflow; permit-exempt agriculture/solar): detention at least 520 m3/ha, 10-year outflow at most 0.16 m3/s/ha. General criteria: post-development 2/5/10-year peaks not above pre-development, routing safety factor at least 1.2. Thresholds are generally 1 ha and above (0.2 ha for new buildings in urban-plan areas); local rules may be stricter
- WRA outflow-control portal: <https://web.wra.gov.tw/outflow/Wrap_OutflowCtrl/wra_web/topic_catalog_07.html> (curl 200); plan-format appendices in the [regulation compilation PDF](https://www-ws.wra.gov.tw/Download.ashx?u=LzAwMS9VcGxvYWQvNDAxL3JlbGZpbGUvMC82NjE5LzhjMTMyNDU5LTFlZTItNGIxNS1hNTgyLTliMTg0ZDFhODU0Yy5wZGY%3D&n=6YCV5rWB5YiG5pOU5Ye65rWB566h5Yi25rOV6KaP5b2Z57eoKEE06ZuZ6Z2i5YiX5Y2wKS5wZGYucGRm&icon=.pdf) (curl 200)
- Taoyuan review page: <https://wrb.tycg.gov.tw/cp.aspx?n=10847> (curl 200; review within 90 working days, at most three rounds, per the current announcement)
- Highway 1 case slides: [WRA public PDF](https://web.wra.gov.tw/outflow/wrap_outflowctrl/wra_web/download/%E5%87%BA%E6%B5%81%E7%AE%A1%E5%88%B6%E5%AF%A6%E5%8B%99%E8%88%87%E6%A1%88%E4%BE%8B%28%E9%81%93%E8%B7%AF%E9%A1%9E%E5%88%A5%29.pdf) (curl 200). No mature Taiwan outflow-control application platform was found on GitHub; EPA SWMM (public domain) and PySWMM (MIT) informed routing concepts only, with no code copied

Default values and sources (textbook/planning reference values, all adjustable):

| Parameter | Default | Source / note |
|---|---|---|
| Runoff coefficient C | 0.45 pre, 0.85 post | Reference ranges: green/agricultural 0.30-0.50, residential 0.50-0.70, commercial/industrial 0.70-0.90, impervious pavement/roof 0.85-0.95 (textbook/planning values); adopt per the applicable standard (for example soil-and-water conservation technical norms or city/county outflow-control review criteria) and land use |
| Recession ratio | 1.67 (tb = 2.67 tp) | SCS triangular unit-hydrograph shape (USDA, public-domain method) |
| Orifice Cd | 0.62 | Textbook orifice-flow value |
| Weir Cw | 1.7 (SI) | Broad-crested weir approximation |
| Safety factor | 1.0 on the Check tab; at least 1.2 for the conservative estimate | General-criteria routing safety factor is at least 1.2 |
| Simplified floor / cap | 520 m3/ha, 0.16 m3/s/ha | Review criteria point 14 (amended 2025-09-05) |
| Conservative post-development C | 0.95 | Upper impervious-surface reference value for screening |

The level-pool routing concept follows US EPA SWMM storage units (EPA SWMM is public domain); this is an independent implementation and copies no GPL code.

## API

See the Chinese section above for curl examples: `GET /api/health`, `GET /api/defaults`, `POST /api/check`, `POST /api/threshold`, `POST /api/estimate`, `GET /api/case`, `GET /api/resources`.

## Build and run

```bash
cargo build --release
./target/release/taiwan-outflow-check
# Open http://127.0.0.1:8905 (PORT env var changes the port)
cargo test   # hand-calculation checks incl. 520 floor, Highway 1 case, threshold judgement, sensitivity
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
| **taiwan-outflow-check (this tool, #6)** | Outflow-control plan application assistant (regulations/thresholds, process and forms, checklist, conservative estimate, case, check routing) | 8905 |

## Limitations

- **Preliminary estimate, not a review determination**: threshold judgement, conservative volume and case comparison are for pre-application planning; the approved volume requires adopted-storm routing, subcatchment layout, flood compensation, receiving-drainage and tailwater checks, engineer certification and authority review
- Planning-level estimate: the rational method suits small catchments and the triangular hydrograph is a simplified inflow shape; formal cases should route the adopted design storm / unit hydrograph (for example a 24-hour hyetograph) under the review criteria
- Qa, city/county thresholds and detention standards differ and may be amended; this tool does not claim compliance with outflow-control review - confirm parameters with the competent authority
- Single rectangular pond with orifice/weir outlet only; no infiltration, evaporation, ponds in series, conduit hydraulics, tailwater effects or sediment volume
- Pump check excludes head, pump curves, start/stop levels and power backup
- Binds 127.0.0.1 only with no login; add a reverse proxy and access control before exposing it

## Telegram query & push example

[`telegram/`](telegram/) contains a standard-library Python bot example: `/threshold`, `/estimate`, `/resources`, `/case` queries, `/status`, plus subscription change pushes (snapshot de-duplication). Token via environment only, chat-ID allow-list; see [telegram/README.md](telegram/README.md).

<!-- related-projects -->
## AI Agent / Skill / MCP

AI Agent 使用說明見 [SKILL.md](SKILL.md)（用途、觸發時機、端點表、curl 範例、限制與安全）；完整 API 說明見 [docs/API.md](docs/API.md)；MCP 調用方式（本 repo 未內建 MCP server，以 HTTP 呼叫或通用 wrapper 映射）見 [mcp/README.md](mcp/README.md)。服務本機位址 `http://127.0.0.1:8905`，呼叫前先 `curl http://127.0.0.1:8905/api/health`。

For AI agents: see [SKILL.md](SKILL.md), [docs/API.md](docs/API.md), and [mcp/README.md](mcp/README.md) (no built-in MCP server; call the local HTTP API at `http://127.0.0.1:8905` or map it with a generic wrapper).

## 相關專案 / Related projects

- 台灣水資源開放系列入口 / Taiwan Water Open Series portal: https://github.com/thorughbred78ai-svg/taiwan-water-open-series
- 全部公開專案 / All public projects: https://github.com/thorughbred78ai-svg?tab=repositories
- 創作者 / Creator: HHHuang（MIT License）

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

---

## Offline behaviour / 離線行為

- 繁體中文：本機服務與內嵌 UI 可離線開啟，但上游資料查詢需連線至官方來源（部分來源另需 API 金鑰）；斷網或來源失敗時資料無法更新、可能缺漏或過期，不得視為即時狀態或安全結論（無法判讀不等於安全）。本套未提供 service worker 離線快取。
- English: The local service and embedded UI open offline, but upstream data queries require reaching the official sources (some also need an API key); when the network or a source fails the data cannot update and may be missing or stale — never treat it as live state or a safety conclusion (cannot-judge is not safe). No service-worker offline cache is provided.

## Batch A flagship parity / 旗艦比照改版 (2026-12-31, unreleased / 未發布)

- 日夜主題：Primer 色票 + Linear 字體/圓角/陰影，右下角切換鈕（附加 CSS/JS，
  不改原版面結構與操作），localStorage `hhhuang-theme`，預設跟隨系統。
  Day/night Primer+Linear theme via additive CSS/JS; original layout/operations unchanged.
- 六語 UI（部分翻譯）：繁體中文/English/日本語/한국어/Français/Deutsch，
  僅 AI 狀態卡與主要文案；未譯內容維持繁中/英文並如實標示。README 另有
  ja/ko/fr/de 摘要存根（非全文）。Six-language UI is partial, labelled honestly.
- 本機 AI 狀態卡：`GET /api/ai/status`、`POST /api/ai/start|stop`（僅切換本服務
  AI 閘門，不啟停共用 Ollama）；負載/溫度自動降載（≥85°C 小模型、≥90°C 延後
  推論且不升級雲端）；讀不到負載/溫度 = `cannot_judge`，不代表閒置/安全。
  AI 輸出需專家最終判斷，不取代專業判斷。
- 證據/PMTiles 標示：`GET /api/evidence` 公布證據類別（observed/satellite/
  model/registry/statistics/cannot_judge）；本套非 GIS 圖台，PMTiles 不適用，明示 cannot_judge。
- 離線行為：本機服務（127.0.0.1:8905）可離線啟動；CDN/圖磚/上游即時資料
  需連網，斷網時可能空白、缺漏或過期，不得視為即時或安全結論
  （cannot_judge ≠ 安全）。未提供 service worker（除非本套另有說明）。
  Offline: local service starts offline; CDN/tiles/upstream data need connectivity.
- 截圖：docs/screenshot.png 存在，但為改版前擷取、本批未重拍，日夜主題外觀以實機為準（缺口如實）。
- 授權/作者：MIT · HHHuang。無密鑰、無個資；金鑰一律由使用者本機填入。
