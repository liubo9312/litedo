<script setup lang="ts">
// 浮层：贴在触发按钮下方展开，点外面关闭。
import { computed } from 'vue'
import Icon from './Icon.vue'

// 触发按钮在窗口里的位置
const props = withDefaults(
  defineProps<{ anchor: DOMRect | null; align?: 'left' | 'right'; title?: string; width?: number }>(),
  { align: 'right', title: '', width: 0 },
)
const emit = defineEmits<{ close: [] }>()

const style = computed(() => {
  const rect = props.anchor
  if (!rect) return {}
  return {
    top: `${rect.bottom + 6}px`,
    ...(props.align === 'right' ? { right: `${Math.max(window.innerWidth - rect.right, 6)}px` } : { left: `${rect.left}px` }),
    ...(props.width ? { width: `${props.width}px` } : {}),
  }
})
</script>

<template>
  <div class="backdrop" @mousedown.self="emit('close')" @contextmenu.prevent.self="emit('close')">
    <section class="popover" :style="style" role="dialog" @contextmenu.stop.prevent>
      <header v-if="title" class="head">
        <span>{{ title }}</span>
        <button class="close" title="关闭" @click="emit('close')"><Icon name="close" :size="14" /></button>
      </header>
      <slot />
    </section>
  </div>
</template>

<style scoped>
.backdrop {
  position: fixed;
  inset: 0;
  z-index: 60;
}

.popover {
  position: absolute;
  min-width: calc(150px * var(--scale));
  max-width: calc(100vw - 16px);
  padding: calc(6px * var(--scale));
  background: var(--surface-raised);
  border: 1px solid var(--line);
  border-radius: calc(11px * var(--scale));
  box-shadow: 0 calc(12px * var(--scale)) calc(30px * var(--scale)) var(--shadow);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 2px 4px 4px 8px;
  margin-bottom: 2px;
  font-weight: 600;
}

.close {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  color: var(--text-3);
}

.close:hover {
  background: var(--hover);
  color: var(--text-1);
}
</style>
