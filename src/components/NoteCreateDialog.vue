<script setup lang="ts">
// 新增便签弹窗（本次更新从便签库抽取共享）：便签库「新建便签」和侧边栏「＋」都用它。
// 创建后 emit created(便签id)，由调用方决定打开/刷新。
import { computed, ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api } from '../lib/api'
import { useNotes } from '../stores/notes'
import { useUi } from '../stores/ui'

const props = withDefaults(defineProps<{ defaultGroupId?: string | null }>(), { defaultGroupId: null })
const { target: tpTarget } = usePanelTeleport()
const emit = defineEmits<{ close: []; created: [noteId: string] }>()

const notes = useNotes()
const ui = useUi()

const name = ref('')
const kind = ref<'doc' | 'timeline'>('doc')
const groupId = ref<string | null>(props.defaultGroupId)
const busy = ref(false)

const groups = computed(() => notes.groups)

async function submit() {
  if (busy.value) return
  const n = name.value.trim()
  if (n.length > 20) {
    ui.notify('便签名称最多 20 个字符')
    return
  }
  busy.value = true
  try {
    const created = await api.notes.create(kind.value, n || '无标题便签')
    if (groupId.value) {
      await api.notes.setGroup(created.id, groupId.value)
      // 分组内便签默认不上侧边页签：点分组进入查看，需要时再侧边显示
      await api.notes.setSide(created.id, false)
    }
    await notes.load()
    void notes.loadGroups()
    emit('created', created.id)
  } catch (error) {
    ui.notify(String(error))
  }
  busy.value = false
}
</script>

<template>
  <!-- 弹窗挂进面板（#litedo-panel）：弹窗按面板居中、只盖住面板，不压页签栏；
       面板的 clip-path 裁圆角只影响贴到面板圆角上的那几个像素 -->
  <Teleport :to="tpTarget">
    <div class="scrim" @click.self="emit('close')">
      <div class="dialog">
        <div class="d-head"><b>新增便签</b><button class="d-x" @click="emit('close')">×</button></div>
        <p class="d-hint">创建后会自动打开，可以立即开始记录</p>
        <label class="d-label">便签名称</label>
        <input v-model="name" class="d-input" maxlength="20" placeholder="便签名" autofocus @keydown.enter="submit" />
        <p class="d-hint2">最多20个字符，较长名称会在页签中分行显示</p>
        <div class="kind-row">
          <button class="kind" :class="{ on: kind === 'doc' }" @click="kind = 'doc'">
            <b>普通便签</b><span>自由编辑的一篇文档</span>
          </button>
          <button class="kind" :class="{ on: kind === 'timeline' }" @click="kind = 'timeline'">
            <b>时间轴便签</b><span>带时间的一条条记录</span>
          </button>
        </div>
        <label class="d-label">所属分组</label>
        <select v-model="groupId" class="d-select">
          <option value="">不分组（便签库首页）</option>
          <option v-for="g in groups" :key="g.id" :value="g.id">{{ g.name }}</option>
        </select>
        <div class="d-foot">
          <button class="d-btn" @click="emit('close')">取消</button>
          <button class="d-btn primary" :disabled="busy" @click="submit">创建并打开</button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.scrim {
  position: absolute;
  inset: 0;
  z-index: 60;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  background: rgba(0, 0, 0, 0.28);
}

.dialog {
  width: min(400px, calc(100% - 32px));
  padding: 14px 16px;
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.2);
}

.d-head {
  display: flex;
  align-items: center;
  color: var(--text-1);
  font-size: 13.5px;
}

.d-head b {
  flex: 1;
}

.d-x {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.d-x:hover {
  background: var(--hover);
  color: var(--text-1);
}

.d-hint {
  margin: 4px 0 0;
  color: var(--text-3);
  font-size: 10.5px;
}

.d-label {
  display: block;
  margin: 12px 0 6px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 600;
}

.d-input {
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--input-border);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
}

.d-input:focus {
  outline: 0;
  border-color: var(--accent);
}

.d-hint2 {
  margin: 6px 0 0;
  color: var(--text-3);
  font-size: 10.5px;
}

.kind-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin-top: 4px;
}

.kind {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 12px;
  border: 1.5px solid var(--line);
  border-radius: calc(10px * var(--scale));
  background: transparent;
  text-align: left;
}

.kind b {
  color: var(--text-1);
  font-size: 12.5px;
}

.kind span {
  color: var(--text-3);
  font-size: 10.5px;
}

.kind.on {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 8%, transparent);
}

.kind.on b {
  color: var(--accent-strong);
}

.d-select {
  width: 100%;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--input-border);
  border-radius: calc(8px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.d-foot {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 16px;
}

.d-btn {
  height: 30px;
  padding: 0 14px;
  border: 1px solid var(--line);
  border-radius: calc(8px * var(--scale));
  color: var(--text-2);
  font-size: 12px;
}

.d-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.d-btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--on-accent);
}

.d-btn.primary:hover {
  background: color-mix(in srgb, var(--accent) 88%, #000000);
}
</style>
