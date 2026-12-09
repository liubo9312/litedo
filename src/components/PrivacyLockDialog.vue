<script setup lang="ts">
// 隐藏锁密码弹窗（对齐原版 privacy-lock）：setup 设置密码 / verify 解锁校验 / clear 解除全部。
// 校验逻辑在 Rust 端（salt+SHA256），这里只收集密码；done 事件后由调用方继续（上锁/解锁/刷新）。
import { computed, ref } from 'vue'
import { api, messageOf } from '../lib/api'
import { usePanelTeleport } from '../lib/panelTeleport'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'

const props = defineProps<{ mode: 'setup' | 'verify' | 'clear'; title?: string }>()
const emit = defineEmits<{ done: []; close: [] }>()
const ui = useUi()
const { target: tpTarget, ready: tpReady } = usePanelTeleport()
const password = ref('')
const repeat = ref('')
const busy = ref(false)

const label = computed(() =>
  props.mode === 'setup' ? '设置隐藏锁密码' : props.mode === 'clear' ? '解除隐藏锁' : '输入隐藏锁密码',
)
const hint = computed(() => {
  if (props.mode === 'clear') return '将清除密码，并解除所有便签的隐藏锁。'
  if (props.mode === 'verify') return props.title || '该便签已开启隐藏锁，输入密码解锁。'
  return '密码用于解锁带隐藏锁的便签，没有找回途径，请牢记。'
})

async function confirm() {
  if (busy.value) return
  if (props.mode === 'setup') {
    if (password.value.length < 4) {
      ui.notify('密码至少 4 位')
      return
    }
    if (password.value !== repeat.value) {
      ui.notify('两次输入的密码不一致')
      return
    }
  }
  busy.value = true
  try {
    if (props.mode === 'setup') {
      await api.privacy.setup(password.value)
    } else if (props.mode === 'clear') {
      await api.privacy.clear(password.value)
    } else {
      const ok = await api.privacy.verify(password.value)
      if (!ok) {
        ui.notify('密码不对')
        busy.value = false
        return
      }
    }
    password.value = ''
    repeat.value = ''
    emit('done')
  } catch (error) {
    ui.notify(messageOf(error))
  }
  busy.value = false
}
</script>

<template>
  <Teleport v-if="tpReady" :to="tpTarget">
    <div class="pl-scrim" @mousedown.self="emit('close')">
      <div class="pl-card">
        <header class="pl-head">
          <b>{{ label }}</b>
          <button class="pl-close" title="关闭" @click="emit('close')"><Icon name="close" :size="13" /></button>
        </header>
        <p class="pl-hint">{{ hint }}</p>
        <input v-model="password" class="pl-input" type="password" placeholder="密码" autofocus @keydown.enter="confirm" />
        <input v-if="mode === 'setup'" v-model="repeat" class="pl-input" type="password" placeholder="再输一遍" @keydown.enter="confirm" />
        <footer class="pl-foot">
          <button class="pl-btn" @click="emit('close')">取消</button>
          <button class="pl-btn primary" :disabled="busy" @click="confirm">{{ mode === 'clear' ? '解除' : '确定' }}</button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
/* scrim 用 absolute（面板 clip-path 会裁 fixed），宽度 100% 只盖面板 */
.pl-scrim {
  position: absolute;
  inset: 0;
  z-index: 96;
  display: grid;
  place-items: center;
  width: 100%;
  background: rgb(0 0 0 / 32%);
}

.pl-card {
  display: flex;
  flex-direction: column;
  width: min(300px, calc(100% - 32px));
  padding: 14px 16px;
  border: 1px solid var(--panel-border);
  border-radius: calc(10px * var(--scale));
  background: var(--raised, var(--surface-raised));
  box-shadow: 0 16px 36px var(--shadow);
}

.pl-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}

.pl-head b {
  color: var(--text-1);
  font-size: calc(13px * var(--scale));
}

.pl-close {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: calc(5px * var(--scale));
  color: var(--text-3);
}

.pl-close:hover {
  background: var(--hover);
  color: var(--text-1);
}

.pl-hint {
  margin: 0 0 10px;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  line-height: 1.6;
}

.pl-input {
  height: 30px;
  margin-bottom: 8px;
  padding: 0 10px;
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12px * var(--scale));
}

.pl-foot {
  display: flex;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: 4px;
}

.pl-btn {
  height: calc(26px * var(--scale));
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.pl-btn:hover {
  background: var(--hover);
  color: var(--text-1);
}

.pl-btn.primary {
  border-color: transparent;
  background: var(--accent);
  color: var(--on-accent);
}

.pl-btn.primary:hover {
  filter: brightness(1.05);
}
</style>
