// 应用内更新（R-10/X-01）：走 tauri-plugin-updater。
// 端点和公钥在 src-tauri/tauri.conf.json 的 plugins.updater 里，
// 指向 GitHub Releases 的 latest.json（由 scripts/release.sh 发版时生成上传）。
import { check, type Update } from '@tauri-apps/plugin-updater'
import { relaunch } from '@tauri-apps/plugin-process'
import { api } from './api'

/** 检查有没有新版本；顺带把本次检查时间记进设置（自动检查按它做 24 小时节流） */
export async function checkForUpdate(): Promise<Update | null> {
  const update = await check()
  // 记录本地时间（原先是 UTC，显示会差 8 小时）
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  const at = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T${pad(now.getHours())}:${pad(now.getMinutes())}`
  await api.settings.patch({ updateLastCheck: at }).catch(() => {})
  return update
}

/** 下载并安装更新（等待完成，不重启） */
export async function installUpdate(update: Update): Promise<void> {
  await update.downloadAndInstall()
}

export { relaunch }
