---
name: taiwan-outflow-check
description: "出流管制法規門檻判斷、申請流程/文件清單、保守滯洪量體估算、合理化公式檢核、單池水位演算（level-pool routing）與抽水機檢核、案例對照。Threshold judgement, application flow/documents, conservative detention estimate, rational-method check, level-pool routing, pump checks and case validation. 使用者要判斷開發案是否適用出流管制、估滯洪量體、做滯洪池演算/抽水機檢核，或查申請文件與法規資源時。Use for outflow-control applicability, detention volume estimate, pond routing and pump checks."
---

# 台灣出流管制計畫申請輔助平台（taiwan-outflow-check）

**Taiwan Outflow-Control Plan Application Assistant** · Creator: HHHuang · License: MIT · Repo: https://github.com/thorughbred78ai-svg/taiwan-outflow-check

## 用途與觸發時機 / Purpose & when to use

出流管制法規門檻判斷、申請流程/文件清單、保守滯洪量體估算、合理化公式檢核、單池水位演算（level-pool routing）與抽水機檢核、案例對照。Threshold judgement, application flow/documents, conservative detention estimate, rational-method check, level-pool routing, pump checks and case validation.

觸發：使用者要判斷開發案是否適用出流管制、估滯洪量體、做滯洪池演算/抽水機檢核，或查申請文件與法規資源時。Use for outflow-control applicability, detention volume estimate, pond routing and pump checks.

## 安裝與啟動 / Install & run

```bash
git clone https://github.com/thorughbred78ai-svg/taiwan-outflow-check.git
cd taiwan-outflow-check
cargo run --release   # http://127.0.0.1:8905（binary名稱 taiwan-outflow-check）
# 或下載 GitHub Releases 的 Linux x86_64 binary 直接執行（若該 repo 有 release）
curl http://127.0.0.1:8905/api/health   # 先確認服務已啟動
```

環境變數 / Environment: `PORT`（預設8905）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。
另有 `systemd/` socket activation 單位（127.0.0.1:8905、閒置600秒自動停）可供本機常駐喚醒。

服務僅綁 `127.0.0.1:8905`、無登入、無需 Authorization header。Agent 呼叫前先打健康檢查；連不上時先啟動服務（或確認 socket activation），不要假造結果。The service binds localhost only; health-check before calling and never fabricate results if it is down.

## API 端點 / API endpoints

完整說明見 [docs/API.md](docs/API.md)；MCP 包裝方式見 [mcp/README.md](mcp/README.md)（本 repo 未內建 MCP server，以 HTTP 呼叫為準）。

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 網頁介面 Web UI | - | HTML |
| GET | `/api/health` | 健康檢查 | - | JSON {status,service,version} |
| GET | `/api/defaults` | 預設參數與逕流係數參考 | - | JSON {note,runoff_coeff_reference[{land_use_zh,land_use_en,c_range}],...} |
| POST | `/api/check` | 綜合檢核（合理化+演算+抽水） | {area_ha,c_pre,c_post,intensity_mm_hr,tc_pre_min,tc_post_min,allowable_mode:pre_peak|unit|direct,allowable_unit_m3_s_ha?,allowable_direct_m3_s?,recession_ratio?,safety_factor?,pond:{bottom_length_m,bottom_width_m,side_slope_z,design_depth_m},outlet:{orifice_diameter_m,orifice_cd,orifice_invert_m,weir_crest_m,weir_length_m,weir_cw},pump:{unit_capacity_m3_s,installed_units,standby_units,target_drawdown_hr},dt_min?,sim_duration_min?} | JSON 檢核結果（含演算series、peak_outflow、max_depth、freeboard、抽水檢核） |
| POST | `/api/threshold` | 適用門檻判斷 | {area_ha,category,stage,downstream_capacity_q10,gravity_drainage} | JSON {area_ha,category,criteria,likely_applies,document,floor_volume_m3,cap_discharge_m3_s,notes} |
| POST | `/api/estimate` | 保守滯洪量體估算 | {area_ha,c_pre,c_post,intensity_mm_hr?或rain24_mm?,tc_post_min,recession_ratio?,safety_factor?,compensation_m3?} | JSON {inputs_echo,intensity_source,量體估算與敏感度列,...} |
| GET | `/api/case` | 案例對照（國道1號案例驗證） | - | JSON {case,...} |
| GET | `/api/resources` | 法規資源連結（附驗證狀態） | - | JSON {verified_date,resources[{id,url,curl_status}]} |

## curl 範例 / Examples

```bash
curl http://127.0.0.1:8905/api/health
curl http://127.0.0.1:8905/api/defaults
curl -X POST http://127.0.0.1:8905/api/threshold -H 'content-type: application/json' \
  -d '{"area_ha":1.5,"category":"general","stage":"construction","downstream_capacity_q10":false,"gravity_drainage":true}'
curl -X POST http://127.0.0.1:8905/api/estimate -H 'content-type: application/json' \
  -d '{"area_ha":5,"c_pre":0.45,"c_post":0.95,"intensity_mm_hr":100,"tc_post_min":20,"safety_factor":1.2,"compensation_m3":0}'
curl -X POST http://127.0.0.1:8905/api/check -H 'content-type: application/json' -d '{
  "area_ha":5,"c_pre":0.45,"c_post":0.85,"intensity_mm_hr":100,
  "tc_pre_min":30,"tc_post_min":15,"allowable_mode":"pre_peak",
  "pond":{"bottom_length_m":20,"bottom_width_m":15,"side_slope_z":1.5,"design_depth_m":2},
  "outlet":{"orifice_diameter_m":0.45,"orifice_cd":0.62,"orifice_invert_m":0,
            "weir_crest_m":1.7,"weir_length_m":2,"weir_cw":1.7},
  "pump":{"unit_capacity_m3_s":0.35,"installed_units":3,"standby_units":1,"target_drawdown_hr":24}}'
```

## 輸入輸出 / Input & output notes

面積ha、強度mm/hr、集流時間min、流量m3/s、量體m3。allowable_mode=unit時加allowable_unit_m3_s_ha、=direct時加allowable_direct_m3_s。category/stage合法值見網頁介面與/api/defaults回應，勿臆測。錯誤回400 JSON {error}。

## 限制 / Limitations

- 初步估算非審查核定：門檻判斷、保守量體與案例對照僅供申請前規劃；核定量體須依核定雨型/歷線演算等檢核，並經技師簽證與主管機關審查。
- 規劃級初估：合理化公式適用小集水區；三角歷線為簡化入流形狀，正式案件應依檢核基準以核定設計雨型/單位歷線演算。
- Qa、各縣市門檻與量體標準不一且可能修正；本工具不宣稱符合出流管制審查，參數須向主管機關確認。
- 滯洪池為單一矩形池+孔口/堰出流，未含入滲、蒸發、串聯池、管涵水理、尾水位影響與沉砂量體。
- 抽水機檢核未含揚程、泵曲線、啟停水位與電力備援。
- 僅綁127.0.0.1、無登入；對外提供服務前請自行加反向代理與存取控制。

## 安全 / Safety

僅綁127.0.0.1、免金鑰、無外部請求。Agent回報結果須明示「初步估算、非審查核定」，不得作為申請核定依據。

- 不要把任何金鑰/token 寫入本檔、README、程式碼或 commit；需要金鑰時用環境變數或單次請求帶入，範例一律佔位符。Never commit keys/tokens; use environment variables or per-request fields with placeholders in docs.
- 本工具為輔助參考，AI 產出須經使用者專業判斷，不得作為行政處分/正式判定之唯一依據。AI output requires professional human judgment and must not be the sole basis for official decisions.

## 雙語摘要 / Bilingual summary

- 繁體中文：台灣出流管制計畫申請輔助平台，本機 Rust axum 服務（`http://127.0.0.1:8905`），端點與限制如上表；先健康檢查、再呼叫、結果附限制說明。
- English: Taiwan Outflow-Control Plan Application Assistant, a local Rust axum service at `http://127.0.0.1:8905`. Health-check first, call the endpoints above, and report results together with the stated limitations.
