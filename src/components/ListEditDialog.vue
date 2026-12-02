<script setup lang="ts">
// 清单的新建和编辑弹窗（K-01）：浮层小弹窗，不替换主面板。
// 名称最多 30 字、不能重名（重名由后端拦，弹窗里提示）；
// 颜色用色板 + “更多颜色”（原生取色器）；“在日期列表中显示”开关。
// 有未保存的修改时，点取消、ESC 或点外面都会先问一下。
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { PALETTE } from '../lib/palette'
import type { TodoList } from '../types'
import { useCollections } from '../stores/collections'
import { useUi } from '../stores/ui'
import Icon from './Icon.vue'

const props = defineProps<{ /** 传 null 是新建 */ list: TodoList | null }>()
const emit = defineEmits<{ close: []; /** 新建成功时把名字带出去，让导航进入这个清单并收起浮层 */ created: [name: string] }>()

const ui = useUi()
const collections = useCollections()

const name = ref(props.list?.name ?? '')
const color = ref<string | null>(props.list?.color ?? null)
const showInDates = ref(props.list?.showInDates ?? true)
const customColor = ref('') // “更多颜色”选出来的颜色，和色板互斥着显示
const saving = ref(false)
const nameInput = ref<HTMLInputElement | null>(null)

const isCreate = computed(() => props.list === null)

/** 和打开时比，有没有改过。改过再离开就要先问 */
function dirty(): boolean {
  const origin = props.list
  if (!origin) return name.value.trim() !== '' || color.value !== null || customColor.value !== ''
  const now = customColor.value || color.value
  const before = origin.color
  return name.value.trim() !== origin.name || now !== before || showInDates.value !== origin.showInDates
}

function pickSwatch(value: string) {
  color.value = color.value === value ? null : value
  if (color.value) customColor.value = ''
}

function pickCustom(event: Event) {
  const value = (event.target as HTMLInputElement).value
  customColor.value = value
  color.value = null
}

const shownColor = computed(() => customColor.value || color.value)

async function requestClose() {
  if (dirty() && !(await ui.ask({ title: isCreate.value ? '放弃新建清单？' : '放弃修改？', text: '有还没保存的修改，离开后会丢掉。' }))) {
    return
  }
  emit('close')
}

async function save() {
  const title = name.value.trim()
  if (!title) {
    nameInput.value?.focus()
    return
  }
  saving.value = true
  try {
    if (isCreate.value) {
      const ok = await ui.perform(() => collections.createList(title, shownColor.value || null))
      if (ok) {
        ui.notify(`已创建清单“${title}”`)
        emit('created', title)
      }
    } else {
      await ui.perform(() =>
        collections.updateList(props.list!.id, {
          name: title,
          color: shownColor.value || '',
          showInDates: showInDates.value,
        }),
      )
    }
    emit('close')
  } finally {
    saving.value = false
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.stopPropagation()
    void requestClose()
  }
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown, true)
  nameInput.value?.focus()
  nameInput.value?.select()
})

onUnmounted(() => window.removeEventListener('keydown', onKeydown, true))
</script>

<template>
  <div class="list-dialog" @keydown.enter.prevent="save">
    <p class="title">{{ isCreate ? '新建清单' : '编辑清单' }}</p>

    <input
      ref="nameInput"
      v-model="name"
      class="name"
      placeholder="清单名称"
      maxlength="30"
    />

    <p class="field-label">颜色</p>
    <div class="swatches">
      <button
        v-for="value in PALETTE"
        :key="value"
        class="swatch"
        :class="{ picked: color === value }"
        :style="{ background: value }"
        @click="pickSwatch(value)"
      >
        <Icon v-if="color === value" name="check" :size="12" class="swatch-check" />
      </button>
      <label class="more" :class="{ picked: !!customColor }" :style="customColor ? { background: customColor } : undefined">
        <input type="color" class="more-input" value="#d96842" @input="pickCustom" />
        <span v-if="customColor"><Icon name="check" :size="12" class="swatch-check" /></span>
        <span v-else class="more-label">更多颜色</span>
      </label>
    </div>

    <label class="switch-row">
      <span class="field-label">在日期列表中显示</span>
      <input v-model="showInDates" type="checkbox" class="switch" />
    </label>
    <p class="hint">关闭后，这个清单的待办只出现在清单里，今天、本周、本月和待安排不再显示，提醒照常。</p>

    <div class="actions">
      <button class="btn" @click="requestClose">取消</button>
      <button class="btn primary" :disabled="saving || !name.trim()" @click="save">{{ isCreate ? '创建' : '保存' }}</button>
    </div>
  </div>
</template>

<style scoped>
.list-dialog {
  position: fixed;
  left: 50%;
  top: 42%;
  z-index: 74;
  width: min(calc(320px * var(--scale)), calc(100vw - 32px));
  padding: calc(14px * var(--scale)) calc(16px * var(--scale)) calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(11px * var(--scale));
  background: var(--surface-raised);
  box-shadow: 0 calc(20px * var(--scale)) calc(56px * var(--scale)) var(--shadow);
  transform: translate(-50%, -50%);
}

.title {
  margin: 0 0 calc(10px * var(--scale));
  color: var(--text-1);
  font-size: calc(13.5px * var(--scale));
  font-weight: 600;
}

.name {
  width: 100%;
  height: calc(30px * var(--scale));
  padding: 0 calc(10px * var(--scale));
  border: 1px solid var(--input-border);
  border-radius: var(--r-control);
  background: var(--surface-input);
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
}

.name:focus {
  outline: 0;
  border-color: var(--accent);
}

.field-label {
  margin: calc(10px * var(--scale)) 0 calc(6px * var(--scale));
  color: var(--text-2);
  font-size: calc(11.5px * var(--scale));
}

.swatches {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: calc(8px * var(--scale));
}

.swatch {
  position: relative;
  display: grid;
  place-items: center;
  width: calc(22px * var(--scale));
  height: calc(22px * var(--scale));
  border: 1px solid color-mix(in srgb, #000000 12%, transparent);
  border-radius: calc(7px * var(--scale));
}

.swatch.picked {
  outline: calc(2px * var(--scale)) solid var(--accent);
  outline-offset: 1px;
}

.swatch-check {
  color: #ffffff;
  filter: drop-shadow(0 0 1px rgb(0 0 0 / 40%));
}

.more {
  position: relative;
  display: grid;
  place-items: center;
  width: auto;
  height: calc(22px * var(--scale));
  padding: 0 calc(8px * var(--scale));
  border: 1px dashed var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
  cursor: pointer;
}

.more.picked {
  border-style: solid;
  border-color: transparent;
}

.more.picked .more-label {
  display: none;
}

.more-input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: 0;
  cursor: pointer;
}

.switch-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: calc(10px * var(--scale));
}

.switch-row .field-label {
  margin: calc(12px * var(--scale)) 0 0;
}

.switch {
  appearance: none;
  width: calc(34px * var(--scale));
  height: calc(20px * var(--scale));
  margin-top: calc(12px * var(--scale));
  border-radius: 999px;
  background: color-mix(in srgb, var(--text-3) 32%, transparent);
  transition: background-color 0.15s ease;
  cursor: pointer;
  position: relative;
}

.switch::after {
  content: '';
  position: absolute;
  top: calc(2px * var(--scale));
  left: calc(2px * var(--scale));
  width: calc(16px * var(--scale));
  height: calc(16px * var(--scale));
  border-radius: 50%;
  background: #ffffff;
  box-shadow: 0 calc(1px * var(--scale)) calc(2px * var(--scale)) rgb(0 0 0 / 25%);
  transition: left 0.15s ease;
}

.switch:checked {
  background: var(--accent);
}

.switch:checked::after {
  left: calc(16px * var(--scale));
}

.hint {
  margin: calc(6px * var(--scale)) 0 0;
  color: var(--text-3);
  font-size: calc(10.5px * var(--scale));
  line-height: 1.5;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: calc(8px * var(--scale));
  margin-top: calc(14px * var(--scale));
}

.btn {
  height: calc(28px * var(--scale));
  padding: 0 calc(12px * var(--scale));
  border: 1px solid var(--line);
  border-radius: calc(7px * var(--scale));
  color: var(--text-1);
  font-size: calc(12.5px * var(--scale));
}

.btn:hover {
  background: var(--hover);
}

.btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: #ffffff;
}

.btn.primary:hover {
  background: color-mix(in srgb, var(--accent) 88%, #000000);
}

.btn:disabled {
  opacity: 0.55;
  cursor: default;
}
</style>
