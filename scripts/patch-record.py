"""快速录音：设置开关 + 录音文件夹 + QuickAdd 麦克风按钮（MediaRecorder → 存数据目录 recordings/）。"""

# ---------- settings.rs ----------
p = 'src-tauri/src/settings.rs'
s = open(p, encoding='utf-8').read()
old = """    /// 提醒提示音（E-08）：ring-default（默认）等 / off 关闭
    #[serde(default)]
    pub remind_sound: String,"""
new = """    /// 提醒提示音（E-08）：ring-default（默认）等 / off 关闭
    #[serde(default)]
    pub remind_sound: String,
    /// 快速录音（E-11）：开启后输入框出现麦克风入口
    #[serde(default)]
    pub quick_record: bool,"""
assert old in s, 'settings field anchor'
s = s.replace(old, new, 1)
s = s.replace('            remind_sound: String::new(),',
              '            remind_sound: String::new(),\n            quick_record: false,', 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- types.ts ----------
p = 'src/types.ts'
s = open(p, encoding='utf-8').read()
old = """  /** 提醒提示音（E-08）：ring-* 或 off；空 = ring-default */
  remindSound: string"""
new = """  /** 提醒提示音（E-08）：ring-* 或 off；空 = ring-default */
  remindSound: string
  /** 快速录音（E-11）：输入框出现麦克风入口 */
  quickRecord: boolean"""
assert old in s, 'types anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- SettingsApp.vue：开关 + 打开录音文件夹 ----------
p = 'src/settings/SettingsApp.vue'
s = open(p, encoding='utf-8').read()
old = """          <div class="row">
            <div class="row-label">
              <span>快速录音</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="pill-btn" disabled title="后续版本提供">打开录音文件夹</button>
            <p class="hint">输入框录音功能。后续版本提供。</p>
          </div>"""
new = """          <div class="row">
            <div class="row-label">
              <span>快速录音</span>
              <Icon name="info" :size="12" class="info" />
            </div>
            <button class="switch" :class="{ on: current?.quickRecord }" role="switch" :aria-checked="current?.quickRecord ?? false" @click="flip('quickRecord')">
              <span class="knob" />
            </button>
            <p class="hint">开启后，输入框为空时出现麦克风入口：点一下开始，再点一下停止。录音保存在本机数据目录，不自动转写、不上传。</p>
          </div>
          <div class="row" v-if="current?.quickRecord">
            <div class="row-label">
              <span>录音文件夹</span>
            </div>
            <button class="pill-btn" @click="openRecordingsFolder">打开录音文件夹</button>
            <p class="hint">录音文件保存在本机数据目录的 recordings 文件夹，可自行另存备份。</p>
          </div>"""
assert old in s, 'quick record row anchor'
s = s.replace(old, new, 1)

# flip union 扩展
old = "'autostart' | 'autostartHide' | 'updateAutoRemind'"
new = "'autostart' | 'autostartHide' | 'updateAutoRemind' | 'quickRecord'"
assert old in s, 'flip union anchor'
s = s.replace(old, new, 1)

# openRecordingsFolder 方法（挂到 flip 附近 script）
old = "async function flip(key:"
new = """async function openRecordingsFolder() {
  const dir = await api.data.dir()
  await api.data.openPath(dir + '/recordings')
}

async function flip(key:"""
assert old in s, 'openRecordings anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)

# ---------- lib/recordings.ts ----------
open('src/lib/recordings.ts', 'w', encoding='utf-8').write('''// 快速录音（E-11）：MediaRecorder 录音存到数据目录 recordings/ 下，文件名带时间戳。
// 不自动转写、不上传；保存失败会抛错给调用方提示。
import { api } from './api'

export async function recordingsDir(): Promise<string> {
  const dir = await api.data.dir()
  return dir.replace(/[\\\\/]+$/, '') + '/recordings'
}

export async function saveRecording(blob: Blob): Promise<{ name: string; path: string }> {
  const dir = await recordingsDir()
  const { mkdir, writeFile } = await import('@tauri-apps/plugin-fs')
  await mkdir(dir, { recursive: true }).catch(() => {})
  const stamp = new Date()
    .toLocaleString('sv-SE', { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' })
    .replace(/[^0-9]/g, '')
  const name = `录音-${stamp}.webm`
  const buf = new Uint8Array(await blob.arrayBuffer())
  await writeFile(dir + '/' + name, buf)
  return { name, path: dir + '/' + name }
}
''')

# ---------- QuickAdd.vue：麦克风按钮 ----------
p = 'src/components/QuickAdd.vue'
s = open(p, encoding='utf-8').read()
old = "import { useSettings } from '../stores/settings'"
if old not in s:
    old = "import { useTodos } from '../stores/todos'"
    assert old in s, 'QuickAdd import anchor'
    s = s.replace(old, old + "\nimport { useSettings } from '../stores/settings'", 1)
s = s.replace("const todos = useTodos()", "const todos = useTodos()\nconst settings = useSettings()", 1)

old = """// ---- E-07 数学表达式：输入 3*4 等出现浅色“计算结果 12”，Tab 补入 ----"""
new = """// ---- E-11 快速录音：输入框为空且开了开关时出现麦克风入口 ----
const recording = ref(false)
let recorder: MediaRecorder | null = null
let chunks: Blob[] = []

async function toggleRecord() {
  if (recording.value) {
    recorder?.stop()
    return
  }
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true })
    recorder = new MediaRecorder(stream)
    chunks = []
    recorder.ondataavailable = (e) => {
      if (e.data.size) chunks.push(e.data)
    }
    recorder.onstop = async () => {
      stream.getTracks().forEach((t) => t.stop())
      const blob = new Blob(chunks, { type: recorder?.mimeType || 'audio/webm' })
      recording.value = false
      try {
        const { saveRecording } = await import('../lib/recordings')
        const saved = await saveRecording(blob)
        ui.notify(`已保存录音 ${saved.name}`)
      } catch (error) {
        ui.notify(messageOf(error))
      }
    }
    recorder.start()
    recording.value = true
  } catch {
    ui.notify('无法访问麦克风，请检查系统权限')
  }
}

// ---- E-07 数学表达式：输入 3*4 等出现浅色“计算结果 12”，Tab 补入 ----"""
assert old in s, 'record anchor'
s = s.replace(old, new, 1)

# messageOf 导入
old = "import { useSettings } from '../stores/settings'"
if 'messageOf' not in s.split('<template>')[0]:
    s = s.replace("import { useTodos } from '../stores/todos'", "import { messageOf } from '../lib/api'\nimport { useTodos } from '../stores/todos'", 1)

# 模板：麦克风按钮（send 旁边）
old = """    <button class="send" :disabled="!text.trim() || busy" title="创建" @click="submit">"""
new = """    <button
      v-if="settings.current?.quickRecord && !text.trim()"
      class="mic"
      :class="{ rec: recording }"
      :title="recording ? '停止录音' : '快速录音'"
      @click="toggleRecord"
    >{{ recording ? '⏹' : '🎤' }}</button>
    <button class="send" :disabled="!text.trim() || busy" title="创建" @click="submit">"""
assert old in s, 'mic button anchor'
s = s.replace(old, new, 1)

# 样式
old = """.calc-hint {"""
new = """/* E-11 快速录音入口 */
.mic {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  margin-right: 2px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--text-3);
  font-size: 13px;
}

.mic:hover {
  background: var(--hover);
  color: var(--text-1);
}

.mic.rec {
  background: #e05a5a;
  color: #fff;
  animation: mic-pulse 1.1s ease infinite;
}

@keyframes mic-pulse {
  0%, 100% { transform: scale(1); }
  50% { transform: scale(1.12); }
}

.calc-hint {"""
assert old in s, 'mic css anchor'
s = s.replace(old, new, 1)
open(p, 'w', encoding='utf-8').write(s)
print('quick record patched')
