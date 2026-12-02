<script setup lang="ts">
// 无限取色器（日历/主面板共用）：跟随项 + HSV 渐变区 + 色相条 + 常用色板。
// 拖动中只发 preview（外层做实时预览），松手或点选后发 commit（外层落库）。
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'

const props = defineProps<{
  /** 当前颜色（null = 跟随外层的默认方案） */
  color: string | null
  /** 跟随项的文字（跟随透明度 / 跟随皮肤） */
  adaptiveLabel?: string
}>()

const emit = defineEmits<{
  preview: [hex: string]
  commit: [hex: string | null]
}>()

/** 常用色板：浅色系为主，深浅壁纸下都压得住 */
const SWATCHES = ['#ffffff', '#ffe08a', '#a8e6cf', '#9ad7ff', '#ffb3c7', '#e2a14a', '#212730', '#1d1d1f']

const hue = ref(42)
const sat = ref(0.65) // 0 左白右全饱和
const val = ref(1) // 1 上亮下暗

function hexToHsv(hex: string): { h: number; s: number; v: number } {
  const r = parseInt(hex.slice(1, 3), 16) / 255
  const g = parseInt(hex.slice(3, 5), 16) / 255
  const b = parseInt(hex.slice(5, 7), 16) / 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const d = max - min
  let h = 0
  if (d > 0) {
    if (max === r) h = 60 * (((g - b) / d) % 6)
    else if (max === g) h = 60 * ((b - r) / d + 2)
    else h = 60 * ((r - g) / d + 4)
  }
  if (h < 0) h += 360
  return { h, s: max === 0 ? 0 : d / max, v: max }
}

function hsvToHex(h: number, s: number, v: number): string {
  const f = (n: number) => {
    const k = (n + h / 60) % 6
    const c = v - v * s * Math.max(Math.min(k, 4 - k, 1), 0)
    return Math.round(c * 255)
      .toString(16)
      .padStart(2, '0')
  }
  return `#${f(5)}${f(3)}${f(1)}`
}

const pickerHex = computed(() => hsvToHex(hue.value, sat.value, val.value))
const hueCss = computed(() => `hsl(${hue.value} 100% 50%)`)

/** 外部颜色变化时同步回 HSV（拖动中不回同步，免得互相踩） */
let dragging = false
watch(
  () => props.color,
  (color) => {
    if (dragging || !color) return
    const hsv = hexToHsv(color)
    hue.value = hsv.h
    sat.value = hsv.s || 0.65
    val.value = hsv.v || 1
  },
  { immediate: true },
)

let commitTimer: number | undefined

function applyFromHsv(persist = false) {
  emit('preview', pickerHex.value)
  if (!persist) return
  window.clearTimeout(commitTimer)
  commitTimer = window.setTimeout(() => emit('commit', pickerHex.value), 200)
}

const svEl = ref<HTMLDivElement | null>(null)

function pointToSv(event: PointerEvent) {
  const rect = svEl.value!.getBoundingClientRect()
  sat.value = Math.min(Math.max((event.clientX - rect.left) / rect.width, 0), 1)
  val.value = Math.min(Math.max(1 - (event.clientY - rect.top) / rect.height, 0), 1)
  applyFromHsv()
}

function startSv(event: PointerEvent) {
  dragging = true
  pointToSv(event)
  const move = (e: PointerEvent) => pointToSv(e)
  const up = () => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    dragging = false
    applyFromHsv(true)
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}

function onHueInput(event: Event) {
  hue.value = Number((event.target as HTMLInputElement).value)
  applyFromHsv()
}

function onHueChange() {
  applyFromHsv(true)
}

function pick(color: string) {
  const hsv = hexToHsv(color)
  hue.value = hsv.h
  sat.value = hsv.s
  val.value = hsv.v
  emit('commit', color)
}
</script>

<template>
  <button class="adaptive" :class="{ on: !color }" @click="emit('commit', null)">
    <span class="chip adaptive-chip">A</span>
    {{ adaptiveLabel ?? '跟随' }}
  </button>
  <div ref="svEl" class="sv" :style="{ background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, ${hueCss})` }" @pointerdown.prevent="startSv">
    <span class="sv-cursor" :style="{ left: `${sat * 100}%`, top: `${(1 - val) * 100}%`, background: pickerHex }" />
  </div>
  <input class="hue" type="range" min="0" max="360" :value="hue" @input="onHueInput" @change="onHueChange" />
  <div class="swatches">
    <button
      v-for="swatch in SWATCHES"
      :key="swatch"
      class="chip"
      :class="{ on: color === swatch }"
      :style="{ background: swatch }"
      @click="pick(swatch)"
    />
    <span class="chip current" :style="{ background: pickerHex }" :title="pickerHex" />
  </div>
</template>

<style scoped>
.adaptive {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 4px 6px;
  border-radius: 7px;
  color: var(--text-2);
  font-size: calc(11px * var(--scale));
}

.adaptive:hover {
  background: var(--hover);
}

.adaptive.on {
  color: var(--accent-strong);
}

.chip {
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border: 1px solid color-mix(in srgb, var(--line-strong) 70%, transparent);
  border-radius: 6px;
  color: var(--text-1);
}

.adaptive-chip {
  font-weight: 700;
}

.sv {
  position: relative;
  height: 120px;
  margin-top: 8px;
  border: 1px solid color-mix(in srgb, var(--line) 60%, transparent);
  border-radius: 8px;
  cursor: crosshair;
}

.sv-cursor {
  position: absolute;
  width: 12px;
  height: 12px;
  border: 2px solid #fff;
  border-radius: 50%;
  box-shadow: 0 0 0 1px rgb(0 0 0 / 35%);
  transform: translate(-50%, -50%);
  pointer-events: none;
}

.hue {
  width: 100%;
  margin: 10px 0 0;
  appearance: none;
  height: 10px;
  border: 1px solid color-mix(in srgb, var(--line) 60%, transparent);
  border-radius: 6px;
  background: linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00);
}

.hue::-webkit-slider-thumb {
  appearance: none;
  width: 14px;
  height: 14px;
  border: 2px solid #fff;
  border-radius: 50%;
  box-shadow: 0 0 0 1px rgb(0 0 0 / 35%);
  background: transparent;
}

.swatches {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 10px;
}

.chip.on {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

.chip.current {
  border-style: dashed;
}
</style>
