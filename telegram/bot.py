#!/usr/bin/env python3
"""Telegram query/push example for taiwan-outflow-check.

Standard library only. The bot token is read from the environment and is
never stored in this repository. Only chat IDs listed in
TELEGRAM_ALLOWED_CHAT_IDS may query the local API or subscribe to pushes;
everyone else can only use /id. Pushes are de-duplicated by a snapshot id
of the subscribed data/status, so unchanged data is never re-sent.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

API_BASE = os.environ.get("OUTFLOW_API_BASE", "http://127.0.0.1:8905").rstrip("/")
HEALTH_PATH = "/api/health"
STATE_PATH = Path(os.environ.get("TELEGRAM_STATE_PATH", "telegram_subscriptions.json"))
PUSH_INTERVAL_SECS = int(os.environ.get("TELEGRAM_PUSH_INTERVAL_SECS", "1800"))
MAX_MESSAGE = 3900

HELP = """台灣出流管制計畫申請輔助 / Taiwan outflow-control check
/threshold [面積ha] - 適用門檻判斷（預設 1.5）
/estimate [面積ha] - 保守滯洪量體估算（預設 5）
/resources - 法規資源連結
/case - 國道 1 號案例對照
/status - 本機服務狀態
/subscribe [關鍵字] - 訂閱資料／狀態變更推播（去重，不補推舊資料）
/unsubscribe - 取消訂閱
/subscriptions - 查看訂閱
/id - 顯示 chat id（設定白名單用）
初步估算非審查核定；須經技師簽證與主管機關審查。"""


def allowed_chat_ids() -> set[str]:
    raw = os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "")
    return {part.strip() for part in raw.split(",") if part.strip()}


def is_authorized(chat_id: Any) -> bool:
    return str(chat_id) in allowed_chat_ids()


def api_get(path: str, params: dict[str, Any] | None = None) -> Any:
    url = API_BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=90) as resp:
        return json.loads(resp.read().decode("utf-8"))


def api_post(path: str, payload: dict[str, Any]) -> Any:
    req = urllib.request.Request(
        API_BASE + path,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json", "Accept": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=90) as resp:
        return json.loads(resp.read().decode("utf-8"))


def clip(text: str) -> str:
    return text if len(text) <= MAX_MESSAGE else text[: MAX_MESSAGE - 20] + "\n…（已截斷）"


def _scalar(value: Any) -> str:
    if isinstance(value, float):
        return f"{value:.6g}"
    return str(value)


def format_value(data: Any, heading: str, limit: int = 8) -> str:
    """Compact generic rendering of a JSON response (scalars + first rows)."""
    lines = [heading]
    if isinstance(data, dict):
        for key, value in data.items():
            if isinstance(value, (str, int, float, bool)) or value is None:
                lines.append(f"{key}: {_scalar(value)}")
            elif isinstance(value, list):
                lines.append(f"{key}: 共 {len(value)} 筆")
                for item in value[:limit]:
                    if isinstance(item, dict):
                        row = "｜".join(
                            f"{k}={_scalar(v)}" for k, v in item.items()
                            if isinstance(v, (str, int, float, bool))
                        )
                        lines.append(f"• {row}" if row else "• …")
                    else:
                        lines.append(f"• {_scalar(item)}")
                if len(value) > limit:
                    lines.append(f"…另 {len(value) - limit} 筆未顯示")
            elif isinstance(value, dict):
                row = "｜".join(
                    f"{k}={_scalar(v)}" for k, v in value.items()
                    if isinstance(v, (str, int, float, bool))
                )
                if row:
                    lines.append(f"{key}: {row}")
    elif isinstance(data, list):
        lines.append(f"共 {len(data)} 筆")
        for item in data[:limit]:
            lines.append(f"• {_scalar(item) if not isinstance(item, dict) else '｜'.join(f'{k}={_scalar(v)}' for k, v in item.items() if isinstance(v, (str, int, float, bool)))}")
    else:
        lines.append(_scalar(data))
    return clip("\n".join(lines))


def nums(arg: str) -> list[float]:
    out = []
    for part in arg.replace(",", " ").split():
        try:
            out.append(float(part))
        except ValueError:
            pass
    return out


def load_state() -> dict[str, Any]:
    if not STATE_PATH.exists():
        return {"subscriptions": {}}
    try:
        data = json.loads(STATE_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {"subscriptions": {}}
    if not isinstance(data.get("subscriptions"), dict):
        data["subscriptions"] = {}
    return data


def save_state(state: dict[str, Any]) -> None:
    tmp = STATE_PATH.with_suffix(STATE_PATH.suffix + ".tmp")
    tmp.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")
    tmp.replace(STATE_PATH)


def snapshot_id(payload: Any) -> str:
    raw = json.dumps(payload, ensure_ascii=False, sort_keys=True, default=str)
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()[:16]


def _resources_text(keyword: str = "") -> str:
    data = api_get("/api/resources")
    if keyword and isinstance(data, dict):
        data = dict(data)
        data["resources"] = [r for r in data.get("resources", [])
                             if keyword in json.dumps(r, ensure_ascii=False)]
    return format_value(data, "📚 出流管制法規資源")


def custom_command(command: str, arg: str) -> str | None:
    if command == "/threshold":
        values = nums(arg)
        payload = {"area_ha": values[0] if values else 1.5, "category": "general",
                   "stage": "construction", "downstream_capacity_q10": False,
                   "gravity_drainage": True}
        return format_value(api_post("/api/threshold", payload),
                            "📋 適用門檻判斷（初步估算，非審查核定）")
    if command == "/estimate":
        values = nums(arg)
        payload = {"area_ha": values[0] if values else 5, "c_pre": 0.45, "c_post": 0.95,
                   "intensity_mm_hr": 100, "tc_post_min": 20, "safety_factor": 1.2,
                   "compensation_m3": 0}
        return format_value(api_post("/api/estimate", payload),
                            "📋 保守滯洪量體估算（初步估算，非審查核定）")
    if command == "/resources":
        return _resources_text(arg)
    if command == "/case":
        return format_value(api_get("/api/case"), "📋 案例對照")
    return None


def snapshot(keyword: str) -> tuple[str, str]:
    health = api_get(HEALTH_PATH)
    resources = api_get("/api/resources")
    items = resources.get("resources", []) if isinstance(resources, dict) else []
    if keyword:
        items = [r for r in items if keyword in json.dumps(r, ensure_ascii=False)]
    text = (f"服務狀態：{health}\n法規資源（{keyword or '全部'}）：{len(items)} 筆"
            f"（驗證日期 {resources.get('verified_date', '?')}）")
    return snapshot_id({"health": health, "resources": items,
                        "verified_date": resources.get("verified_date")}), text


def dry_run() -> str:
    return _resources_text()


def subscribe(chat_id: Any, keyword: str, state: dict[str, Any]) -> str:
    snap_id, _ = snapshot(keyword)
    state["subscriptions"][str(chat_id)] = {"keyword": keyword, "seen_ids": [snap_id]}
    save_state(state)
    return f"已訂閱「{keyword or '全部'}」變更推播（以目前狀態為基準，不補推舊資料；無變更不推播）。"


def new_push_messages(state: dict[str, Any]) -> list[tuple[str, str]]:
    """Return (chat_id, text) when a subscribed snapshot changed; updates state."""
    messages: list[tuple[str, str]] = []
    changed = False
    for chat_id, sub in list(state.get("subscriptions", {}).items()):
        keyword = str(sub.get("keyword") or "")
        try:
            snap_id, text = snapshot(keyword)
        except Exception as exc:  # service down: push once, de-duplicated as "down"
            snap_id = "down"
            text = f"⚠️ 本機服務無法連線（{type(exc).__name__}，{API_BASE}）。恢復後會再通知。"
        seen = set(sub.get("seen_ids") or [])
        if snap_id not in seen:
            messages.append((chat_id, clip(f"🔔 出流管制平台變更（{keyword or '全部'}）\n{text}")))
        sub["seen_ids"] = [snap_id]
        changed = True
    if changed:
        save_state(state)
    return messages


def handle_text(chat_id: Any, text: str, state: dict[str, Any]) -> str:
    text = (text or "").strip()
    if text in {"/id", "id"}:
        return f"chat id: {chat_id}\n請將此值加入 TELEGRAM_ALLOWED_CHAT_IDS 後重新啟動。"
    if not is_authorized(chat_id):
        return "未授權的 chat。請先傳 /id，並由管理者加入白名單。"
    parts = text.split(maxsplit=1)
    command = parts[0].split("@", 1)[0].lower() if parts else ""
    arg = parts[1].strip() if len(parts) > 1 else ""
    try:
        if command in {"/start", "/help"}:
            return HELP
        if command == "/status":
            return format_value(api_get(HEALTH_PATH), f"📊 出流管制平台狀態（{API_BASE}）")
        if command == "/subscribe":
            return subscribe(chat_id, arg, state)
        if command == "/unsubscribe":
            existed = state["subscriptions"].pop(str(chat_id), None) is not None
            save_state(state)
            return "已取消訂閱。" if existed else "目前沒有訂閱。"
        if command == "/subscriptions":
            sub = state["subscriptions"].get(str(chat_id))
            return f"目前訂閱：{sub.get('keyword') or '全部'}" if sub else "目前沒有訂閱。"
        result = custom_command(command, arg)
        if result is not None:
            return result
    except Exception as exc:  # keep bot alive; never echo token-bearing URLs
        return f"查詢失敗：{type(exc).__name__}。請確認本機平台已啟動（{API_BASE}）。"
    return HELP


class Telegram:
    def __init__(self, token: str):
        self.base = f"https://api.telegram.org/bot{token}"

    def call(self, method: str, payload: dict[str, Any]) -> dict[str, Any]:
        req = urllib.request.Request(
            f"{self.base}/{method}",
            data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=40) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def send(self, chat_id: Any, text: str) -> None:
        self.call("sendMessage", {"chat_id": chat_id, "text": clip(text), "disable_web_page_preview": True})


def run_bot() -> int:
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        print("TELEGRAM_BOT_TOKEN is required", file=sys.stderr)
        return 2
    if not allowed_chat_ids():
        print("TELEGRAM_ALLOWED_CHAT_IDS is empty; only /id will answer", file=sys.stderr)
    tg = Telegram(token)
    state = load_state()
    offset = 0
    next_push = time.monotonic() + PUSH_INTERVAL_SECS
    while True:
        try:
            data = tg.call("getUpdates", {"offset": offset, "timeout": 5})
            for update in data.get("result", []):
                offset = max(offset, int(update.get("update_id", 0)) + 1)
                message = update.get("message") or {}
                chat_id = (message.get("chat") or {}).get("id")
                if chat_id is not None and message.get("text"):
                    tg.send(chat_id, handle_text(chat_id, message["text"], state))
            if time.monotonic() >= next_push:
                for chat_id, text in new_push_messages(state):
                    if is_authorized(chat_id):
                        tg.send(chat_id, text)
                next_push = time.monotonic() + PUSH_INTERVAL_SECS
        except KeyboardInterrupt:
            return 0
        except Exception as exc:
            print(f"polling error: {type(exc).__name__}", file=sys.stderr)
            time.sleep(5)


def self_test() -> int:
    os.environ["TELEGRAM_ALLOWED_CHAT_IDS"] = "123"
    state: dict[str, Any] = {"subscriptions": {}}
    assert "未授權" in handle_text(999, "/status", state)
    assert "123" in handle_text(123, "/id", state)
    assert "共 2 筆" in format_value({"rows": [{"a": 1}, {"a": 2}]}, "測試")
    assert snapshot_id({"a": 1}) == snapshot_id({"a": 1})
    assert snapshot_id({"a": 1}) != snapshot_id({"a": 2})
    assert nums('1.5') == [1.5]
    print("self-test ok")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="offline logic test")
    parser.add_argument("--dry-run", action="store_true", help="query local API and print, no Telegram")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if args.dry_run:
        print(format_value(api_get(HEALTH_PATH), f"📊 出流管制平台狀態（{API_BASE}）"))
        print()
        print(dry_run())
        return 0
    return run_bot()


if __name__ == "__main__":
    raise SystemExit(main())
