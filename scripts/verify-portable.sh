#!/bin/bash
# 便携模式全流程验证：标记文件 → 数据走 exe 旁 data/；去掉标记 → 回到 AppData。
set -e
export RUSTUP_HOME='E:\soft\Rust\rustup' CARGO_HOME='E:\soft\Rust\cargo' PATH="/e/soft/Rust/cargo/bin:$PATH" WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9222"
LITEDO_DIR="$(cd "$(echo /d/ZCodeData/.zcode/workspace/1795484045088-*)/litedo" && pwd)"
EXE="$LITEDO_DIR/src-tauri/target/debug/litedo.exe"
MARKER="$LITEDO_DIR/src-tauri/target/debug/LiteDo.portable"

kill_app() { powershell -NoProfile -Command "Get-Process litedo -ErrorAction SilentlyContinue | Stop-Process -Force" 2>/dev/null; sleep 2; }

wait_up() {
  for i in $(seq 1 100); do
    if curl -s http://127.0.0.1:9222/json 2>/dev/null | grep -q '"type": "page"' && tasklist //FI "IMAGENAME eq litedo.exe" 2>/dev/null | grep -qi "litedo.exe"; then break; fi
    sleep 5
  done
  sleep 8
}

probe() {
  python -X utf8 -I - <<'PYEOF'
import json, sys, time, urllib.request
sys.path.insert(0, 'scripts')
import websocket
def eval_target(ws_url, expr, timeout=15):
    ws = websocket.create_connection(ws_url, timeout=timeout)
    ws.send(json.dumps({'id': 1, 'method': 'Runtime.evaluate', 'params': {'expression': expr, 'returnByValue': True, 'awaitPromise': True}}))
    ws.settimeout(timeout)
    while True:
        try:
            msg = json.loads(ws.recv())
        except Exception:
            ws.close()
            return 'TIMEOUT'
        if msg.get('id') == 1:
            ws.close()
            return msg['result'].get('result', {}).get('value')
pages = [p for p in json.load(urllib.request.urlopen('http://127.0.0.1:9222/json')) if p.get('type') == 'page']
main = next(p for p in pages if eval_target(p['webSocketDebuggerUrl'], "window.__LITEDO_WINDOW ?? 'none'") == 'main')
print(eval_target(main['webSocketDebuggerUrl'], "(async () => await window.__TAURI_INTERNALS__.invoke('data_dir'))()", 12))
PYEOF
}

cd "$LITEDO_DIR"

echo "== 1) 放置便携标记，重启应用 =="
kill_app
touch "$MARKER"
export -f probe 2>/dev/null || true
pnpm tauri dev > /tmp/tauri-dev-portable.log 2>&1 &
DEV_PID=$!
wait_up
echo "便携模式 data_dir:"
probe

echo "== 2) 移除标记，重启应用 =="
kill_app
sleep 1
[ $DEV_PID -gt 0 ] 2>/dev/null && kill $DEV_PID 2>/dev/null
PIDV=$(netstat -ano 2>/dev/null | grep ":1420" | grep LISTEN | head -1 | awk '{print $NF}')
[ -n "$PIDV" ] && taskkill //PID $PIDV //F 2>/dev/null
rm -f "$MARKER"
pnpm tauri dev > /tmp/tauri-dev-appdata.log 2>&1 &
NEW_PID=$!
wait_up
echo "默认模式 data_dir:"
probe

echo "== 3) 清理便携测试数据目录 =="
rm -rf "$LITEDO_DIR/src-tauri/target/debug/data"
echo "已清理 target/debug/data"

kill_app 2>/dev/null
sleep 1
[ $NEW_PID -gt 0 ] 2>/dev/null && kill $NEW_PID 2>/dev/null
PIDV=$(netstat -ano 2>/dev/null | grep ":1420" | grep LISTEN | head -1 | awk '{print $NF}')
[ -n "$PIDV" ] && taskkill //PID $PIDV //F 2>/dev/null
sleep 1
echo "== 重新拉起正常开发栈 =="
pnpm tauri dev > /tmp/tauri-dev-final.log 2>&1 &
sleep 2
echo "验证脚本完成"
