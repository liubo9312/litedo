<script setup lang="ts">
// 完成动画（F-12）：今天的待办全部完成时播放，可撤销最后一条；4.5 秒自动消失。
import { computed, onMounted, ref } from 'vue'
import { usePanelTeleport } from '../lib/panelTeleport'
import { api } from '../lib/api'
import { useTodos } from '../stores/todos'
import { useUi } from '../stores/ui'
import CatFace from './CatFace.vue'

const props = defineProps<{ anim: string; todoId: string }>()
const { target: tpTarget } = usePanelTeleport()
const emit = defineEmits<{ done: [] }>()

const leaving = ref(false)
let timer = 0

function close() {
  clearTimeout(timer)
  leaving.value = true
  window.setTimeout(() => emit('done'), 220)
}

onMounted(() => {
  timer = window.setTimeout(close, 4500)
})

async function undo() {
  await api.todos.setDone(props.todoId, false)
  const todos = useTodos()
  await todos.load()
  close()
}

const isCat = computed(() => (props.anim || 'cat') !== 'check')
</script>

<template>
  <!-- 挂进面板：完成动画只在面板范围内，不压页签栏（见 App.vue 的 #litedo-panel） -->
  <Teleport :to="tpTarget">
  <div class="anim-scrim" :class="{ leaving }" @click="close">
    <div class="anim-card" @click.stop>
      <CatFace v-if="isCat" expr="happy" :size="88" class="anim-cat" />
      <div v-else class="anim-check"><i /></div>
      <p class="anim-text">今天的待办都完成啦</p>
      <div class="anim-foot">
        <button class="anim-btn" @click="undo">撤销</button>
        <button class="anim-btn primary" @click="close">好耶</button>
      </div>
    </div>
  </div>
  </Teleport>
</template>

<style scoped>
.anim-scrim {
  position: absolute;
  inset: 0;
  z-index: 90;
  display: flex;
  align-items: center;
  justify-content: center;
  background: color-mix(in srgb, var(--accent) 14%, rgba(0, 0, 0, 0.25));
  animation: anim-in 0.25s ease;
}

.anim-scrim.leaving {
  opacity: 0;
  transition: opacity 0.2s ease;
}

.anim-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 28px 36px;
  border-radius: calc(14px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.22);
  animation: anim-pop 0.35s cubic-bezier(0.34, 1.56, 0.64, 1);
}

.anim-cat {
  animation: anim-bounce 0.9s ease infinite alternate;
}

.anim-check {
  display: grid;
  place-items: center;
  width: 88px;
  height: 88px;
  border-radius: 50%;
  background: var(--accent);
}

.anim-check i {
  width: 34px;
  height: 18px;
  margin-top: -6px;
  border: solid var(--on-accent);
  border-width: 0 0 5px 5px;
  transform: rotate(-45deg);
}

.anim-text {
  margin: 0;
  color: var(--text-1);
  font-size: 15px;
  font-weight: 700;
}

.anim-foot {
  display: flex;
  gap: 8px;
}

.anim-btn {
  height: 28px;
  padding: 0 16px;
  border: 0;
  border-radius: calc(7px * var(--scale));
  background: var(--hover);
  color: var(--text-2);
  font-size: 12px;
}

.anim-btn.primary {
  background: var(--accent);
  color: var(--on-accent);
}

@keyframes anim-in {
  from { opacity: 0; }
}

@keyframes anim-pop {
  from { transform: scale(0.6); opacity: 0; }
}

@keyframes anim-bounce {
  from { transform: translateY(0); }
  to { transform: translateY(-8px); }
}
</style>
