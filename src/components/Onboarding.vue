<script setup lang="ts">
// 首次启动漫游引导（聚光式）：每一步高亮真实界面元素，半透明遮罩把其余部分压暗，
// 提示卡贴着目标出现；点遮罩/下一步前进，跳过后不再出现（settings.onboarded）。
import { nextTick, onMounted, ref, watch } from 'vue'
import CatFace from './CatFace.vue'

const emit = defineEmits<{ done: [] }>()

const step = ref(0)
const hole = ref({ x: 0, y: 0, w: 0, h: 0 })
const card = ref({ x: 0, y: 0, below: true })

const STEPS = [
  {
    sel: '.quickadd',
    title: '这里添加待办',
    body: '输入文字按 Enter 创建一条今日待办；支持算式（3*4 按 Tab 补结果）、批量粘贴和快速录音。',
  },
  {
    sel: '.rail',
    title: '左侧是页签栏',
    body: '待办、置顶清单、便签和便签库都在这一列。长按页签可以拖动排序，＋ 号新建便签。',
  },
  {
    sel: '.tool[title*="外观"]',
    title: '右上角调外观',
    body: '衣服图标换皮肤、调面板透明度；铃铛查看提醒；头像打开设置窗口。',
  },
  {
    sel: '.tool.close',
    title: '× 是隐藏到托盘',
    body: '点 × 面板缩进托盘，应用继续运行（提醒照常）；点托盘里的猫图标就找回来。⧉ 按钮还能把便签开成独立窗口。',
  },
]

function place() {
  const el = document.querySelector(STEPS[step.value].sel)
  if (!el) return
  const r = el.getBoundingClientRect()
  hole.value = { x: r.left - 8, y: r.top - 8, w: r.width + 16, h: r.height + 16 }
  // 提示卡默认放目标下方，放不下就放上方
  const cardW = 320
  const cardH = 170
  const below = r.bottom + cardH + 14 < window.innerHeight
  const x = Math.min(Math.max(8, r.left), window.innerWidth - cardW - 8)
  const y = below ? r.bottom + 12 : Math.max(8, r.top - cardH - 12)
  card.value = { x, y, below }
}

function next() {
  if (step.value < STEPS.length - 1) {
    step.value += 1
    nextTick(place)
  } else {
    emit('done')
  }
}

onMounted(() => {
  // 挂载瞬间布局可能未完成，短重试直到量到目标尺寸
  const tryPlace = (n: number) => {
    place()
    if (!hole.value.w && n > 0) window.setTimeout(() => tryPlace(n - 1), 120)
  }
  tryPlace(5)
  window.addEventListener('resize', place)
})
watch(step, () => nextTick(place))
</script>

<template>
  <div class="ob-root" @click="next" @keydown.esc="emit('done')">
    <div class="ob-hole" :style="{ left: `${hole.x}px`, top: `${hole.y}px`, width: `${hole.w}px`, height: `${hole.h}px` }" />
    <div class="ob-card" :style="{ left: `${card.x}px`, top: `${card.y}px` }" @click.stop>
      <div class="ob-head">
        <CatFace :expr="step === 0 ? 'idle' : 'happy'" :size="40" />
        <div class="ob-dots">
          <i v-for="(s, i) in STEPS" :key="i" class="ob-dot" :class="{ on: i === step }" />
        </div>
      </div>
      <h3 class="ob-title">{{ STEPS[step].title }}</h3>
      <p class="ob-body">{{ STEPS[step].body }}</p>
      <div class="ob-foot">
        <button class="ob-skip" @click.stop="emit('done')">跳过引导</button>
        <button class="ob-next" @click.stop="next()">{{ step === STEPS.length - 1 ? '开始使用' : '下一步 ›' }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ob-root {
  position: fixed;
  inset: 0;
  z-index: 95;
}

/* 聚光洞：目标元素透亮，其余被巨幅阴影压暗 */
.ob-hole {
  position: fixed;
  z-index: 1;
  border-radius: calc(10px * var(--scale));
  box-shadow: 0 0 0 200000px rgba(0, 0, 0, 0.55);
  transition: all 0.25s ease;
  cursor: pointer;
}

.ob-card {
  position: fixed;
  z-index: 2;
  width: min(320px, calc(100vw - 32px));
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 14px 16px 12px;
  border-radius: calc(12px * var(--scale));
  background: var(--surface-panel);
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.25);
  transition: all 0.25s ease;
}

.ob-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.ob-dots {
  display: flex;
  gap: 5px;
}

.ob-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--line-strong);
  transition: all 0.2s ease;
}

.ob-dot.on {
  width: 16px;
  border-radius: 3px;
  background: var(--accent);
}

.ob-title {
  margin: 0;
  color: var(--text-1);
  font-size: 14.5px;
  font-weight: 700;
}

.ob-body {
  margin: 0;
  min-height: 52px;
  color: var(--text-2);
  font-size: 12px;
  line-height: 1.7;
}

.ob-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.ob-skip {
  border: 0;
  background: transparent;
  color: var(--text-3);
  font-size: 11.5px;
}

.ob-skip:hover {
  color: var(--text-1);
}

.ob-next {
  height: 28px;
  padding: 0 16px;
  border: 0;
  border-radius: calc(8px * var(--scale));
  background: var(--accent);
  color: var(--on-accent);
  font-size: 12px;
  font-weight: 600;
}

.ob-next:hover {
  filter: brightness(1.05);
}
</style>
