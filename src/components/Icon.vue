<script setup lang="ts">
import { ICONS, type IconName } from '../lib/icons'

// stroke 是线宽。原版页签栏里的图标是 1.6，顶栏和纸飞机是 1.7；这里默认 1.8，用到时按原版的值传。
const props = withDefaults(defineProps<{ name: IconName; size?: number; stroke?: number }>(), {
  size: 16,
  stroke: 1.8,
})
const markup = () => ICONS[props.name]
</script>

<template>
  <svg
    class="icon"
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    :stroke-width="stroke"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    v-html="markup()"
  />
</template>

<style scoped>
.icon {
  flex: none;
  display: block;
}
</style>
