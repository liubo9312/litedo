<script setup lang="ts">
// 全局确认框（K-07 删除清单、K-01 未保存离开都走它）。样式同右键菜单里的删除确认。
// 通过 ui.ask() 弹出，点按钮后 ui.answerConfirm() 把结果带回给等待方。
import { useUi } from '../stores/ui'
import { usePanelTeleport } from '../lib/panelTeleport'

const ui = useUi()
// 确认框在多个窗口使用（标签管理等）：有面板的窗口挂进面板，没有的挂 body
const { target: tpTarget, ready: tpReady } = usePanelTeleport()
</script>

<template>
  <!-- 挂进面板：确认框只在面板范围内，不压页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport v-if="tpReady" :to="tpTarget">
    <div v-if="ui.confirm" class="dialog">
      <p class="dialog-title">{{ ui.confirm.title }}</p>
      <p class="dialog-text">{{ ui.confirm.text }}</p>
      <div class="dialog-actions">
        <button class="dialog-btn" @click="ui.answerConfirm(false)">{{ ui.confirm.cancelLabel ?? '取消' }}</button>
        <button class="dialog-btn" :class="{ danger: ui.confirm.danger }" @click="ui.answerConfirm(true)">
          {{ ui.confirm.confirmLabel ?? '确定' }}
        </button>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.dialog {
  position: absolute;
  left: 50%;
  top: 40%;
  z-index: 72;
  width: min(calc(340px * var(--scale)), calc(100% - 32px));
  padding: calc(14px * var(--scale)) calc(18px * var(--scale)) calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(11px * var(--scale));
  background: var(--surface-raised);
  box-shadow: 0 calc(20px * var(--scale)) calc(56px * var(--scale)) var(--shadow);
  transform: translate(-50%, -50%);
}

.dialog-title {
  margin: 0 0 calc(8px * var(--scale));
  color: var(--text-1);
  font-size: calc(13.5px * var(--scale));
  font-weight: 600;
}

.dialog-text {
  margin: 0;
  color: var(--text-2);
  font-size: calc(12.5px * var(--scale));
  line-height: 1.6;
  overflow-wrap: anywhere;
  -webkit-user-select: text;
  user-select: text;
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: calc(14px * var(--scale));
}

.dialog-btn {
  height: calc(28px * var(--scale));
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
}

.dialog-btn:hover {
  background: var(--hover);
}

.dialog-btn.danger {
  background: var(--danger);
  border-color: var(--danger);
  color: #ffffff;
}

.dialog-btn.danger:hover {
  background: color-mix(in srgb, var(--danger) 88%, #000000);
}
</style>
