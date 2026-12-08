// 弹层挂载目标（本次更新）：主窗口挂进面板（不压页签栏），其他窗口没有面板就挂 body。
// 用法：const { target, ready } = usePanelTeleport() + <Teleport v-if="ready" :to="target">
import { onMounted, ref } from 'vue'

export function usePanelTeleport() {
  const target = ref('body')
  const ready = ref(false)
  onMounted(() => {
    // onMounted 时各窗口的 DOM 都已就绪，能准确判断本窗口有没有面板
    target.value = document.querySelector('#litedo-panel') ? '#litedo-panel' : 'body'
    ready.value = true
  })
  return { target, ready }
}
