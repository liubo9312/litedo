<script setup lang="ts">
// 首次启动的数据位置询问：默认在 C 盘 AppData，可当场改到其他盘（自动迁移后重启生效）。
import { ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api, messageOf } from '../lib/api'
import { useUi } from '../stores/ui'

const emit = defineEmits<{ done: [] }>()
const { target: tpTarget } = usePanelTeleport()
const ui = useUi()
const busy = ref(false)

async function useDefault() {
  busy.value = true
  try {
    // 之前选过其他盘（datapath.txt 有指针）时，“用默认位置”要真的迁回 C 盘 AppData：
    // 迁移 → 标记已询问 → 清指针 → 自动重启。迁移命令的成功路径就是重启，不会走到后面。
    const loc = await api.data.location()
    if (loc.custom) {
      await api.settings.patch({ dataLocAsked: true })
      await api.data.useDefault()
      return
    }
    await api.settings.patch({ dataLocAsked: true })
    emit('done')
  } catch (error) {
    ui.notify(messageOf(error))
  }
  busy.value = false
}

async function chooseCustom() {
  const { open } = await import('@tauri-apps/plugin-dialog')
  const picked = await open({ title: '选择数据保存位置', multiple: false, directory: true })
  if (!picked || Array.isArray(picked)) return
  busy.value = true
  try {
    // 迁移当前数据到所选目录，写指针后重启应用生效
    await api.data.migrateAndUse(String(picked))
  } catch (error) {
    busy.value = false
    ui.notify(messageOf(error))
  }
}
</script>

<template>
  <!-- 挂进面板：只在面板范围内，不压页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport :to="tpTarget">
  <div class="dl-scrim">
    <div class="dl-card">
      <h3 class="dl-title">数据保存在哪里？</h3>
      <p class="dl-body">待办、便签等数据默认保存在 C 盘的系统目录。想放在其他盘（比如 D 盘）或随程序目录移动，可以现在选择。</p>
      <p class="dl-note">之后也可以在 设置 → 数据 里随时更改（会自动迁移数据）。</p>
      <div class="dl-foot">
        <button class="dl-btn" :disabled="busy" @click="useDefault">用默认位置（C 盘）</button>
        <button class="dl-btn primary" :disabled="busy" @click="chooseCustom">更改位置…</button>
      </div>
    </div>
  </div>
  </Teleport>
</template>

<style scoped>
.dl-scrim {
  position: absolute;
  inset: 0;
  z-index: 92;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.3);
}

.dl-card {
  width: min(400px, calc(100% - 32px));
  padding: 18px 20px;
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.22);
}

.dl-title {
  margin: 0 0 8px;
  color: var(--text-1);
  font-size: 15px;
  font-weight: 700;
}

.dl-body {
  margin: 0;
  color: var(--text-2);
  font-size: 12.5px;
  line-height: 1.7;
}

.dl-note {
  margin: 8px 0 0;
  color: var(--text-3);
  font-size: 11px;
}

.dl-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 14px;
}

.dl-btn {
  height: 30px;
  padding: 0 14px;
  border: 0;
  border-radius: calc(8px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 12px;
}

.dl-btn.primary {
  background: var(--accent);
  color: var(--on-accent);
}
</style>
