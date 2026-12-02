<script setup lang="ts">
// “完全隐藏”贴边方式的感应条窗口：面板藏起来后，它是屏幕边缘上 3 像素宽的一条，透明。
// 鼠标在这条上停留片刻（或者点它一下），面板就展开。
import { onMounted, onUnmounted } from 'vue'
import { api } from './lib/api'

/** 停留多久算“想打开”：太短会被路过的鼠标误触 */
const DWELL = 260

let timer: number | undefined

function expand() {
  api.dock.expand().catch(() => undefined)
}

function arm() {
  if (timer !== undefined) return
  timer = window.setTimeout(() => {
    timer = undefined
    expand()
  }, DWELL)
}

function cancel() {
  if (timer === undefined) return
  window.clearTimeout(timer)
  timer = undefined
}

onMounted(() => {
  document.title = 'LiteDo 哨兵'
})

onUnmounted(cancel)
</script>

<template>
  <div class="sentinel" @pointerenter="arm" @pointermove="arm" @pointerleave="cancel" @click="expand" />
</template>

<style scoped>
.sentinel {
  width: 100%;
  height: 100%;
  background: transparent;
}
</style>
