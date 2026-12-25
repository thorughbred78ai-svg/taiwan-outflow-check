# API 說明 / API Reference — taiwan-outflow-check

台灣出流管制計畫申請輔助平台 / Taiwan Outflow-Control Plan Application Assistant · Creator: HHHuang · MIT

Base URL: `http://127.0.0.1:8905`（僅綁 127.0.0.1、無登入、無需 Authorization header；個別端點的金鑰需求見下表與限制）

出流管制法規門檻判斷、申請流程/文件清單、保守滯洪量體估算、合理化公式檢核、單池水位演算（level-pool routing）與抽水機檢核、案例對照。Threshold judgement, application flow/documents, conservative detention estimate, rational-method check, level-pool routing, pump checks and case validation.

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8905
curl http://127.0.0.1:8905/api/health
```

環境變數 / Environment: `PORT`（預設8905）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。

## 端點 / Endpoints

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

## 輸入輸出 / Input & output

面積ha、強度mm/hr、集流時間min、流量m3/s、量體m3。allowable_mode=unit時加allowable_unit_m3_s_ha、=direct時加allowable_direct_m3_s。category/stage合法值見網頁介面與/api/defaults回應，勿臆測。錯誤回400 JSON {error}。

## 錯誤處理 / Errors

參數不合法時回 4xx 與 JSON 錯誤訊息（部分端點為中英雙語 `{error,error_zh}`）；上游資料抓取失敗時，具快取的端點回舊快取並標示 `stale`，無快取時回 502 類錯誤。Agent 應把錯誤原文與狀態碼回報使用者，不要以猜測值替代。On error, report the status code and message verbatim; do not substitute guessed values.

## 限制與安全 / Limitations & safety

- 初步估算非審查核定：門檻判斷、保守量體與案例對照僅供申請前規劃；核定量體須依核定雨型/歷線演算等檢核，並經技師簽證與主管機關審查。
- 規劃級初估：合理化公式適用小集水區；三角歷線為簡化入流形狀，正式案件應依檢核基準以核定設計雨型/單位歷線演算。
- Qa、各縣市門檻與量體標準不一且可能修正；本工具不宣稱符合出流管制審查，參數須向主管機關確認。
- 滯洪池為單一矩形池+孔口/堰出流，未含入滲、蒸發、串聯池、管涵水理、尾水位影響與沉砂量體。
- 抽水機檢核未含揚程、泵曲線、啟停水位與電力備援。
- 僅綁127.0.0.1、無登入；對外提供服務前請自行加反向代理與存取控制。

- 僅綁127.0.0.1、免金鑰、無外部請求。Agent回報結果須明示「初步估算、非審查核定」，不得作為申請核定依據。
- 金鑰/token 不得寫入 repo 或文件；範例一律佔位符。Never write keys/tokens into the repo or docs.
