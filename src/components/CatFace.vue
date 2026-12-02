<script setup lang="ts">
// 吉祥物“薄荷猫”的头像（CT-01、CT-05）。猫的颜色是品牌色，不随皮肤变化。
// 图形来自 brand/mascot/litedo-cat-sheet.svg，这里把身体和六种表情拆开按需组合。

import { computed, useId } from 'vue'
import type { CatExpr } from '../types'

withDefaults(defineProps<{ expr?: CatExpr; size?: number }>(), { expr: 'idle', size: 28 })

const uid = useId().replace(/[^a-zA-Z0-9]/g, '')
// 两份图形都要有唯一的编号：同一个页面里会出现好几只猫
const bodyId = computed(() => `cat-body-${uid}`)
const clipId = computed(() => `cat-clip-${uid}`)
</script>

<template>
  <svg
    class="cat"
    :width="size"
    :height="size"
    viewBox="0 0 120 120"
    role="img"
    aria-label="LiteDo"
  >
    <defs>
      <clipPath :id="clipId"><circle cx="60" cy="60" r="58" /></clipPath>
      <g :id="bodyId">
        <path d="M86 102Q108 98 104 78" fill="none" stroke="var(--cat-teal)" stroke-width="9" stroke-linecap="round" />
        <path d="M104 85V78" fill="none" stroke="var(--cat-deep)" stroke-width="9" stroke-linecap="round" />
        <path d="M60 68C84 68 94 86 94 100Q94 112 82 112H38Q26 112 26 100C26 86 36 68 60 68Z" fill="var(--cat-teal)" />
        <ellipse cx="60" cy="99" rx="17" ry="12" fill="var(--cat-pale)" />
        <ellipse cx="45" cy="109" rx="9" ry="5.5" fill="var(--cat-pale)" />
        <ellipse cx="75" cy="109" rx="9" ry="5.5" fill="var(--cat-pale)" />
        <path d="M30 36V14Q30 2 40 7L58 36Z" fill="var(--cat-pale)" stroke="var(--cat-teal)" stroke-width="4.5" stroke-linejoin="round" />
        <path d="M90 36V14Q90 2 80 7L62 36Z" fill="var(--cat-pale)" stroke="var(--cat-teal)" stroke-width="4.5" stroke-linejoin="round" />
        <rect x="24" y="18" width="72" height="64" rx="24" fill="var(--cat-teal)" />
        <path d="M52 20V27M60 18V26M68 20V27" fill="none" stroke="var(--cat-deep)" stroke-width="3" stroke-linecap="round" />
        <ellipse cx="37" cy="64" rx="5.5" ry="3.2" fill="var(--cat-blush)" />
        <ellipse cx="83" cy="64" rx="5.5" ry="3.2" fill="var(--cat-blush)" />
        <path d="M30 58L17 55M31 63L17 63M30 68L17 71" fill="none" stroke="var(--cat-pale)" stroke-width="1.8" stroke-linecap="round" />
        <path d="M90 58L103 55M89 63L103 63M90 68L103 71" fill="none" stroke="var(--cat-pale)" stroke-width="1.8" stroke-linecap="round" />
      </g>
    </defs>

    <g :clip-path="`url(#${clipId})`">
      <rect x="0" y="0" width="120" height="120" fill="var(--cat-disc, var(--cat-pale))" />
      <use :href="`#${bodyId}`" />
      <path d="M56.5 60H63.5L60 64.5Z" fill="var(--cat-coral)" />

      <template v-if="expr === 'idle'">
        <rect x="42" y="46" width="8" height="13" rx="4" fill="var(--cat-ink)" />
        <rect x="70" y="46" width="8" height="13" rx="4" fill="var(--cat-ink)" />
        <circle cx="48.4" cy="49" r="2.2" fill="#FFFFFF" />
        <circle cx="76.4" cy="49" r="2.2" fill="#FFFFFF" />
        <path d="M60 64.5Q57 69.5 52.5 66.5M60 64.5Q63 69.5 67.5 66.5" fill="none" stroke="var(--cat-ink)" stroke-width="1.8" stroke-linecap="round" />
      </template>

      <template v-else-if="expr === 'happy'">
        <path d="M40 53Q46 45 52 53M68 53Q74 45 80 53" fill="none" stroke="var(--cat-ink)" stroke-width="3.2" stroke-linecap="round" />
        <path d="M52 65Q60 75 68 65Z" fill="var(--cat-ink)" />
        <path d="M56 69Q60 73.5 64 69Z" fill="var(--cat-coral)" />
      </template>

      <template v-else-if="expr === 'sleep'">
        <path d="M40 52Q46 56.5 52 52M68 52Q74 56.5 80 52" fill="none" stroke="var(--cat-ink)" stroke-width="2.6" stroke-linecap="round" />
        <path d="M58 65Q60 67.5 62 65" fill="none" stroke="var(--cat-ink)" stroke-width="1.8" stroke-linecap="round" />
        <path d="M95 20H105L95 28H105" fill="none" stroke="var(--cat-deep)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" />
        <path d="M107 8H114L107 13.5H114" fill="none" stroke="var(--cat-deep)" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" />
      </template>

      <template v-else-if="expr === 'remind'">
        <circle cx="46" cy="52" r="6.5" fill="#FFFFFF" />
        <circle cx="74" cy="52" r="6.5" fill="#FFFFFF" />
        <circle cx="46.8" cy="52.5" r="3.2" fill="var(--cat-ink)" />
        <circle cx="74.8" cy="52.5" r="3.2" fill="var(--cat-ink)" />
        <circle cx="60" cy="68.5" r="2.8" fill="var(--cat-ink)" />
        <circle cx="106" cy="16" r="10" fill="var(--cat-deep)" />
        <rect x="104.8" y="10" width="2.4" height="8" rx="1.2" fill="#FFFFFF" />
        <circle cx="106" cy="21.6" r="1.4" fill="#FFFFFF" />
      </template>

      <template v-else-if="expr === 'privacy'">
        <g fill="none" stroke-linecap="round" stroke-linejoin="round">
          <path d="M40 104Q27 80 42 56" stroke="var(--cat-pale)" stroke-width="12.5" />
          <path d="M40 104Q27 80 42 56" stroke="var(--cat-teal)" stroke-width="7.5" />
          <path d="M80 104Q93 80 78 56" stroke="var(--cat-pale)" stroke-width="12.5" />
          <path d="M80 104Q93 80 78 56" stroke="var(--cat-teal)" stroke-width="7.5" />
        </g>
        <path d="M56 69Q60 72 64 69" fill="none" stroke="var(--cat-ink)" stroke-width="1.8" stroke-linecap="round" />
        <g transform="rotate(12 44.5 50)">
          <rect x="33" y="40" width="23" height="20" rx="9" fill="var(--cat-pale)" />
          <path d="M40.7 57.5V52M47.3 57.5V52" fill="none" stroke="var(--cat-deep)" stroke-width="1.6" stroke-linecap="round" />
        </g>
        <g transform="rotate(-12 75.5 50)">
          <rect x="64" y="40" width="23" height="20" rx="9" fill="var(--cat-pale)" />
          <path d="M71.3 57.5V52M77.9 57.5V52" fill="none" stroke="var(--cat-deep)" stroke-width="1.6" stroke-linecap="round" />
        </g>
      </template>

      <template v-else>
        <rect x="42" y="46" width="8" height="13" rx="4" fill="var(--cat-ink)" />
        <circle cx="48.4" cy="49" r="2.2" fill="#FFFFFF" />
        <path d="M70 52H78" fill="none" stroke="var(--cat-ink)" stroke-width="2.8" stroke-linecap="round" />
        <path d="M55 67Q58 64.5 61 67Q64 69.5 67 67" fill="none" stroke="var(--cat-ink)" stroke-width="1.8" stroke-linecap="round" />
        <circle cx="107" cy="16" r="10" fill="var(--cat-pale)" />
        <path d="M103.5 13.5Q103.5 9 107.5 9Q111.5 9 111.5 13Q111.5 16 107.5 17.5V19.5" fill="none" stroke="var(--cat-deep)" stroke-width="2.2" stroke-linecap="round" />
        <circle cx="107.5" cy="22.6" r="1.2" fill="var(--cat-deep)" />
      </template>
    </g>
  </svg>
</template>

<style scoped>
.cat {
  display: block;
  flex: none;
}
</style>
