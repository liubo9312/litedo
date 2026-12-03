#!/usr/bin/env bash
# LiteDo 发版脚本（本次更新新增）：
#   scripts/release.sh <版本号，如 0.1.1>
# 做的事：改三处版本号 → 签名构建 → 推 tag → 建/复用 GitHub Release →
#         上传安装包(.exe + .sig) 和 latest.json（应用内自动更新的清单）。
# 需要：GH_TOKEN 环境变量（Fine-grained，Contents 读写）；签名私钥在 ~/.tauri/litedo.key。
set -euo pipefail
cd "$(dirname "$0")/.."

V="${1:?用法: scripts/release.sh <版本号，如 0.1.1>}"
: "${GH_TOKEN:?需要 GH_TOKEN 环境变量（GitHub Fine-grained token，Contents 读写）}"
OWNER=liubo9312
REPO=litedo
REPO_URL="https://github.com/$OWNER/$REPO"
API="https://api.github.com/repos/$OWNER/$REPO"
UPLOADS="https://uploads.github.com/repos/$OWNER/$REPO/releases"
AUTH=(-H "Authorization: Bearer $GH_TOKEN" -H "Accept: application/vnd.github+json")

# ---- 1) 三处版本号统一（tauri.conf.json / package.json / Cargo.toml）----
node -e "
const fs = require('fs');
const v = process.argv[1];
for (const [p, fn] of [
  ['src-tauri/tauri.conf.json', c => { c.version = v; return c }],
  ['package.json', c => { c.version = v; return c }],
]) {
  fs.writeFileSync(p, JSON.stringify(fn(JSON.parse(fs.readFileSync(p, 'utf8'))), null, 2) + '\n');
}
let cargo = fs.readFileSync('src-tauri/Cargo.toml', 'utf8');
cargo = cargo.replace(/^version = \".*\"/m, 'version = \"' + v + '\"');
fs.writeFileSync('src-tauri/Cargo.toml', cargo);
" "$V"
echo "== 版本号已统一为 $V =="

# ---- 2) 签名构建（updater 产物需要私钥签名；Windows 下要用 C:/ 风格路径）----
TAURI_SIGNING_PRIVATE_KEY="C:/Users/Admin/.tauri/litedo.key" \
TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
pnpm tauri build 2>&1 | tail -3

SETUP_EXE="src-tauri/target/release/bundle/nsis/LiteDo_${V}_x64-setup.exe"
SIG="${SETUP_EXE}.sig"
[ -f "$SETUP_EXE" ] || { echo "找不到 $SETUP_EXE"; exit 1; }
[ -f "$SIG" ] || { echo "找不到签名文件 $SIG"; exit 1; }

# ---- 3) latest.json 先生成并随 main 提交（本次更新）：
#         更新端点走 jsDelivr/raw 的仓库分支文件（固定 URL、内容随提交更新），
#         不再依赖 releases/latest 别名（那条链路会被 CDN 缓存到旧版本清单）。
#         同时调 jsDelivr 的 purge 接口清缓存，保证发版后立即生效。
TAG="v$V"
node -e "
const fs = require('fs');
const v = process.argv[1];
const sig = fs.readFileSync('src-tauri/target/release/bundle/nsis/LiteDo_' + v + '_x64-setup.exe.sig', 'utf8').trim();
const latest = {
  version: v,
  notes: 'LiteDo ' + v,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature: sig,
      url: 'https://github.com/liubo9312/litedo/releases/download/v' + v + '/LiteDo_' + v + '_x64-setup.exe',
    },
  },
};
fs.writeFileSync('latest.json', JSON.stringify(latest, null, 2));
" "$V"
if git rev-parse "$TAG" >/dev/null 2>&1; then
  echo "== tag $TAG 已存在，复用 =="
else
  git add -A
  git commit -m "v$V（含 latest.json 更新清单）" --allow-empty --no-verify
  git tag -a "$TAG" -m "v$V"
fi
for i in 1 2 3 4 5; do
  if git push origin main > /d/tmp/litedo-push.log 2>&1 && git push origin "$TAG" >> /d/tmp/litedo-push.log 2>&1; then
    echo "== main 与 tag 已推送（第 $i 次）=="
    break
  fi
  echo "推送失败（第 $i 次），15 秒后重试"; tail -1 /d/tmp/litedo-push.log 2>/dev/null; sleep 15
done
curl -s -m 20 "https://purge.jsdelivr.net/gh/liubo9312/litedo@main/latest.json" > /dev/null && echo "== jsDelivr 缓存已清理 ==" || echo "== jsDelivr 清理失败（缓存最长 12 小时后自动过期）=="

# ---- 4) Release：按 tag 找，没有就建 ----
REL_JSON=$(curl -s -H "Authorization: Bearer $GH_TOKEN" "$API/releases/tags/$TAG")
REL_ID=$(echo "$REL_JSON" | node -e "let d='';process.stdin.on('data',c=>d+=c).on('end',()=>{const j=JSON.parse(d);console.log(j.id||'')})")
if [ -z "$REL_ID" ]; then
  printf '{"tag_name":"%s","name":"LiteDo %s"}' "$TAG" "$TAG" > /tmp/litedo-rel.json
  REL_ID=$(curl -s -X POST "${AUTH[@]}" -H "Content-Type: application/json" --data-binary @/tmp/litedo-rel.json "$API/releases" | node -e "let d='';process.stdin.on('data',c=>d+=c).on('end',()=>{console.log(JSON.parse(d).id||'')})")
  rm -f /tmp/litedo-rel.json
  echo "== Release $TAG 已创建 (id=$REL_ID) =="
else
  echo "== Release $TAG 已存在，替换产物 (id=$REL_ID) =="
fi

# ---- 5) 清掉同名旧产物再上传 ----
for NAME in "LiteDo_${V}_x64-setup.exe" "LiteDo_${V}_x64-setup.exe.sig" "latest.json"; do
  OLD_ID=$(curl -s -H "Authorization: Bearer $GH_TOKEN" "$API/releases/$REL_ID/assets?per_page=100" | node -e "let d='';process.stdin.on('data',c=>d+=c).on('end',()=>{for(const a of JSON.parse(d)){if(a.name===process.argv[1])console.log(a.id)}})" "$NAME")
  [ -n "$OLD_ID" ] && curl -s -X DELETE -H "Authorization: Bearer $GH_TOKEN" "$API/releases/assets/$OLD_ID" > /dev/null && echo "已删除旧产物 $NAME"
done

curl -s -X POST -H "Authorization: Bearer $GH_TOKEN" -H "Content-Type: application/octet-stream" \
  --data-binary @"$SETUP_EXE" "$UPLOADS/$REL_ID/assets?name=LiteDo_${V}_x64-setup.exe" > /dev/null && echo "已上传安装包"
curl -s -X POST -H "Authorization: Bearer $GH_TOKEN" -H "Content-Type: application/octet-stream" \
  --data-binary @"$SIG" "$UPLOADS/$REL_ID/assets?name=LiteDo_${V}_x64-setup.exe.sig" > /dev/null && echo "已上传签名"

# ---- 6) latest.json 上传到 Release（备份通道；主通道是仓库分支文件 + jsDelivr）----
node -e "
const fs = require('fs');
const v = process.argv[1];
const sig = fs.readFileSync('src-tauri/target/release/bundle/nsis/LiteDo_' + v + '_x64-setup.exe.sig', 'utf8').trim();
const latest = {
  version: v,
  notes: 'LiteDo ' + v,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature: sig,
      url: 'https://github.com/liubo9312/litedo/releases/download/v' + v + '/LiteDo_' + v + '_x64-setup.exe',
    },
  },
};
fs.writeFileSync('latest.json', JSON.stringify(latest, null, 2));
" "$V"
curl -s -X POST -H "Authorization: Bearer $GH_TOKEN" -H "Content-Type: application/octet-stream" \
  --data-binary @latest.json "$UPLOADS/$REL_ID/assets?name=latest.json" > /dev/null && echo "已上传 latest.json"

echo "== 完成：$REPO_URL/releases/tag/$TAG =="
echo "下载：$REPO_URL/releases/download/$TAG/LiteDo_${V}_x64-setup.exe"
