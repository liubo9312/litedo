"""提示音：原版 8 个铃声接入。settings.remindSound + 提醒时播放 + 设置行可试听。"""

# ---------- settings.rs ----------
p = 'src-tauri/src/settings.rs'
s = open(p, encoding='utf-8').read()
old = """    /// 完成动画（F-12）：cat 可爱猫咪（默认）/ check 简洁勾选 / off 关闭
    #[serde(default)]
    pub completion_anim: String,"""
new = """    /// 完成动画（F-12）：cat 可爱猫咪（默认）/ check 简洁勾选 / off 关闭
    #[serde(default)]
    pub completion_anim: String,
    /// 提醒提示音（E-08）：ring-default（默认）等 / off 关闭
    #[serde(default)]
    pub remind_sound: String,"""
assert old in s, 'settings field anchor'
s = s.replace(old, new, 1)
s = s.replace('            completion_anim: String::new(),',
              '            completion_anim: String::new(),\n            remind_sound: String::new(),', 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- types.ts ----------
p = 'src/types.ts'
s = open(p, encoding='utf-8').read()
old = """  /** 完成动画（F-12）：cat 可爱猫咪 / check 简洁勾选 / off 关闭 */
  completionAnim: string"""
new = """  /** 完成动画（F-12）：cat 可爱猫咪 / check 简洁勾选 / off 关闭 */
  completionAnim: string
  /** 提醒提示音（E-08）：ring-* 或 off；空 = ring-default */
  remindSound: string"""
assert old in s, 'types anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- lib/remindSound.ts ----------
open('src/lib/remindSound.ts', 'w', encoding='utf-8').write('''// 提醒提示音（E-08）：铃声来自原版内置的 8 个 wav（assets/sounds/），按选择播放。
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
''')

# ---------- SettingsApp.vue：提示音行接真数据 + 试听 ----------
p = 'src/settings/SettingsApp.vue'
s = open(p, encoding='utf-8').read()
old = """            <select class="control" disabled title="后续版本提供">
              <option>默认铃声</option>
            </select>
            <p class="hint">选择待办提醒的提示音，可试听。后续版本提供。</p>"""
new = """            <div class="sound-row">
              <select
                class="control"
                :value="settings.remindSound || 'ring-default'"
                @change="ui.perform(() => settings.patch({ remindSound: ($event.target as HTMLSelectElement).value }))"
              >
                <option value="off">关闭</option>
                <option v-for="ring in RING_NAMES" :key="ring" :value="ring">{{ RING_LABELS[ring] }}</option>
              </select>
              <button class="sound-preview" title="试听" @click="playRemindSound(settings.remindSound || 'ring-default')">▶ 试听</button>
            </div>
            <p class="hint">选择待办提醒的提示音，可试听。</p>"""
assert old in s, 'sound row anchor'
s = s.replace(old, new, 1)

# script：导入铃声表 + 标签映射
old = "const settings = useSettings()"
first_ui = s.find(old)
assert first_ui >= 0, 'settings store anchor'
insert_at = s.find('\n', first_ui) + 1
s = s[:insert_at] + """import { playRemindSound, RING_NAMES } from '../lib/remindSound'

const RING_LABELS: Record<string, string> = {
  'ring-default': '默认铃声',
  'ring-pulse': '脉冲',
  'ring-chime': '风铃',
  'ring-marimba': '马林巴',
  'ring-echo': '回声',
  'ring-bright': '清亮',
  'ring-notify': '通知',
  'ring-soft': '柔和',
}
""" + s[insert_at:]

# 样式
old = '</style>'
new = """
/* E-08 提示音 */
.sound-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.sound-preview {
  height: 28px;
  padding: 0 10px;
  border: 0;
  border-radius: calc(6px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 11.5px;
}

.sound-preview:hover {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  color: var(--accent-strong);
}
</style>"""
assert s.rstrip().endswith('</style>'), 'style tail'
s = s[: s.rfind(old)] + new
open(p, 'w', encoding='utf-8').write(s)

# ---------- App.vue：提醒触发时播放 ----------
p = 'src/App.vue'
s = open(p, encoding='utf-8').read()
old = """      notifiedReminders.add(t.id)
      sendNotification({ title: 'LiteDo 提醒', body: t.title })"""
new = """      notifiedReminders.add(t.id)
      sendNotification({ title: 'LiteDo 提醒', body: t.title })
      playRemindSound(settings.current?.remindSound || 'ring-default')"""
assert old in s, 'App notify anchor'
s = s.replace(old, new, 1)
old = "import CompletionAnim from './components/CompletionAnim.vue'"
new = "import CompletionAnim from './components/CompletionAnim.vue'\nimport { playRemindSound } from './lib/remindSound'"
assert old in s, 'App import anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)
print('提示音 wired')
