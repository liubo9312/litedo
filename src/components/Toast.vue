<script setup lang="ts">
// 底部的提示条（卡片样式同原版）：左边图标、中间文字，可以带一个撤销按钮。
import { useUi } from '../stores/ui'
import { usePanelTeleport } from '../lib/panelTeleport'
import Icon from './Icon.vue'

const ui = useUi()
// 提示条在多个窗口使用：有面板的窗口挂进面板，没有的挂 body
const { target: tpTarget, ready: tpReady } = usePanelTeleport()

async function runAction() {
  const action = ui.toast?.action
  ui.toast = null
  if (action) await ui.perform(action)
}
</script>

<template>
  <!-- 挂进面板：提示条只在面板范围内，不压页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport v-if="tpReady" :to="tpTarget">
  <Transition name="toast">
    <div v-if="ui.toast" class="toast" role="status">
      <span class="icon"><Icon :name="ui.toast.icon ?? 'bell'" :size="16" /></span>
      <span class="text">{{ ui.toast.text }}</span>
      <button v-if="ui.toast.actionLabel && ui.toast.action" class="action" @click="runAction">
        {{ ui.toast.actionLabel }}
      </button>
    </div>
  </Transition>
  </Teleport>
</template>

<style scoped>
.toast {
  position: absolute;
  bottom: calc(18px * var(--scale));
  left: 50%;
  z-index: 80;
  display: grid;
  grid-template-columns: calc(28px * var(--scale)) minmax(0, 1fr) auto;
  align-items: center;
  gap: calc(9px * var(--scale));
  width: min(calc(360px * var(--scale)), calc(100% - 32px));
  padding: calc(9px * var(--scale)) calc(11px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(11px * var(--scale));
  background: color-mix(in srgb, var(--surface-panel) 98%, transparent);
  box-shadow: 0 calc(9px * var(--scale)) calc(28px * var(--scale)) color-mix(in srgb, var(--text-1) 20%, transparent);
  transform: translateX(-50%);
}

.icon {
  display: grid;
  place-items: center;
  color: var(--text-3);
}

.text {
  min-width: 0;
  overflow: hidden;
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
  white-space: nowrap;
  text-overflow: ellipsis;
}

.action {
  height: 26px;
  padding: 0 10px;
  border-radius: calc(7px * var(--scale));
  background: var(--tint-16);
  color: var(--accent-strong);
  font-size: calc(12.5px * var(--scale));
  font-weight: 600;
}

.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.16s ease, transform 0.16s ease;
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translate(-50%, 8px);
}
</style>
