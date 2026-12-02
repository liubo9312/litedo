// 提醒提示音（E-08）：铃声来自原版内置的 8 个 wav（assets/sounds/），按选择播放。
// 关闭（off）不发声；试听用同一个入口。
const RING_URLS = import.meta.glob('../assets/sounds/*.wav', { eager: true, query: '?url', import: 'default' }) as Record<string, string>

export const RING_NAMES = ['ring-default', 'ring-pulse', 'ring-chime', 'ring-marimba', 'ring-echo', 'ring-bright', 'ring-notify', 'ring-soft'] as const

function ringUrl(name: string): string | null {
  const hit = Object.keys(RING_URLS).find((k) => k.includes(`/${name}-`))
  return hit ? RING_URLS[hit] : null
}

let lastAudio: HTMLAudioElement | null = null

/** 播放提示音；off 或找不到文件时静默 */
export function playRemindSound(name: string) {
  const ring = name || 'ring-default'
  if (ring === 'off') return
  const url = ringUrl(ring)
  if (!url) return
  try {
    lastAudio?.pause()
    const audio = new Audio(url)
    audio.volume = 0.9
    void audio.play().catch(() => {})
    lastAudio = audio
  } catch {
    // 播放失败静默（自动播放策略等）
  }
}
