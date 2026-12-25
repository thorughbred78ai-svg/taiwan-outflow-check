# MCP 調用說明 / MCP Invocation — taiwan-outflow-check

台灣出流管制計畫申請輔助平台 / Taiwan Outflow-Control Plan Application Assistant · Creator: HHHuang · MIT

## 現況（誠實標示）/ Current state

**本 repo 未內建 MCP server**，也未發布 MCP 套件。服務本體是本機 HTTP（Rust axum，`http://127.0.0.1:8905`）；AI Agent 目前應直接以 HTTP/curl 呼叫（見 [../SKILL.md](../SKILL.md) 與 [../docs/API.md](../docs/API.md)）。若你的 MCP host 需要 tool 介面，可用任一通用 HTTP-to-MCP wrapper 把下表端點逐一映射為 tool；映射是呼叫端設定，不是本 repo 提供的程式。

**This repo does not ship an MCP server.** Call the local HTTP API directly, or map the endpoints below to tools with a generic HTTP-to-MCP wrapper on the caller side.

## 建議 tool 映射 / Suggested tool mapping

| Tool 名稱（建議） | 對應 HTTP | 用途 |
|---|---|---|
| `taiwan_outflow_check_get_api_health` | GET `/api/health` | 健康檢查 |
| `taiwan_outflow_check_get_api_defaults` | GET `/api/defaults` | 預設參數與逕流係數參考 |
| `taiwan_outflow_check_post_api_check` | POST `/api/check` | 綜合檢核（合理化+演算+抽水） |
| `taiwan_outflow_check_post_api_threshold` | POST `/api/threshold` | 適用門檻判斷 |
| `taiwan_outflow_check_post_api_estimate` | POST `/api/estimate` | 保守滯洪量體估算 |
| `taiwan_outflow_check_get_api_case` | GET `/api/case` | 案例對照（國道1號案例驗證） |
| `taiwan_outflow_check_get_api_resources` | GET `/api/resources` | 法規資源連結（附驗證狀態） |

## Wrapper 設定要點 / Wrapper configuration notes

- Base URL 固定 `http://127.0.0.1:8905`；先以 `GET /api/health` 健康檢查，服務未啟動時回報錯誤，不要回傳假造資料。
- Tool 的 input schema 直接採 [../docs/API.md](../docs/API.md) 表格的「輸入」欄；輸出原樣回傳 JSON/CSV/GeoJSON，錯誤時回傳 HTTP 狀態碼與錯誤訊息。
- 寫入型端點（POST/PUT）若有覆寫或持久化效果，wrapper 應標示為需確認操作，不要自動重試。
- 金鑰類參數（如有）只能由使用者當次提供或經環境變數注入 wrapper，**不得**寫入 wrapper 設定檔後 commit、不得寫入本 repo 任何檔案；文件與範例一律佔位符。
- 服務僅綁 127.0.0.1；wrapper 與服務應在同一台機器，不要為了遠端 MCP 把服務改綁公網位址。

## 設定範例 / Configuration example（通用 wrapper 概念示意，非本 repo 提供的程式）

```json
{
  "mcpServers": {
    "taiwan-outflow-check": {
      "command": "<your-http-to-mcp-wrapper>",
      "args": ["--base-url", "http://127.0.0.1:8905"],
      "env": {}
    }
  }
}
```

實際欄位依你使用的 MCP host / wrapper 文件為準；重點是 base URL 指向本機服務且不內嵌任何金鑰。

## 直接呼叫範例 / Direct call examples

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

## 限制 / Limitations

- 初步估算非審查核定：門檻判斷、保守量體與案例對照僅供申請前規劃；核定量體須依核定雨型/歷線演算等檢核，並經技師簽證與主管機關審查。
- 規劃級初估：合理化公式適用小集水區；三角歷線為簡化入流形狀，正式案件應依檢核基準以核定設計雨型/單位歷線演算。
- Qa、各縣市門檻與量體標準不一且可能修正；本工具不宣稱符合出流管制審查，參數須向主管機關確認。
- 滯洪池為單一矩形池+孔口/堰出流，未含入滲、蒸發、串聯池、管涵水理、尾水位影響與沉砂量體。
- 抽水機檢核未含揚程、泵曲線、啟停水位與電力備援。
- 僅綁127.0.0.1、無登入；對外提供服務前請自行加反向代理與存取控制。
