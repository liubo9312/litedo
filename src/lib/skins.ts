// 11 套皮肤的名称、描述和配色数值。名称和描述取自原版的界面文字，配色数值取自原版的取色记录
// （_ref/daibantie/out）；变量名和写法是我们自己的。
// 这里只放“每个皮肤各不相同”的颜色；由它们算出来的派生色在 styles/base.css 里。

export interface Skin {
  id: string
  name: string
  /** 一句话描述，外观面板里显示 */
  description: string
  dark: boolean
  colors: Record<string, string>
}

type ColorKey =
  | '--panel' | '--subtle' | '--muted' | '--raised' | '--input'
  | '--text-1' | '--text-2' | '--text-3'
  | '--line' | '--line-strong'
  | '--accent' | '--accent-strong' | '--on-accent'
  | '--ok' | '--warn' | '--remind' | '--danger'
  | '--overlay' | '--shadow'
  | '--capsule-ink' | '--progress-active' | '--composer-placeholder'
  // 只有部分皮肤单独指定的几项：页签的底色、悬浮色、文字色，完成圈的填充色
  | '--rail-surface' | '--rail-hover' | '--rail-label' | '--rail-label-hover' | '--completed-check'

/** 每个皮肤的颜色，键就是 CSS 变量名 */
type Colors = Partial<Record<ColorKey, string>>

/** 默认皮肤“暖白秩序”，其余皮肤只写与它不同的颜色 */
function base(colors: Colors = {}): Record<string, string> {
  return {
    '--panel': '#fbfaf7',
    '--subtle': '#f7f5ef',
    '--muted': '#eeebe2',
    '--raised': '#ffffff',
    '--input': '#ffffff',
    '--text-1': '#212730',
    '--text-2': '#5c6a80',
    '--text-3': '#78879f',
    '--line': '#e5e1d6',
    '--line-strong': '#d7d1c4',
    '--accent': '#e8734a',
    '--accent-strong': '#c45a32',
    '--on-accent': '#ffffff',
    '--ok': '#5b8c5a',
    '--warn': '#d4a843',
    '--remind': '#d96842',
    '--danger': '#e05a5a',
    '--overlay': '#21273029',
    '--shadow': '#2c303429',
    '--capsule-ink': '#176f7b',
    '--progress-active': 'var(--accent-strong)',
    ...colors,
  }
}

export const SKINS: Skin[] = [
  {
    id: 'warm-order',
    name: '暖白秩序',
    description: '暖白纸面与清晰橙色强调',
    dark: false,
    colors: base(),
  },
  {
    id: 'paper-companion',
    name: '纸感陪伴',
    description: '克制的和纸质感与茶褐强调',
    dark: false,
    colors: base({
      '--panel': '#f7f4ee',
      '--subtle': '#efebe2',
      '--muted': '#e4dfd3',
      '--raised': '#fbf8f2',
      '--input': '#fbf8f2',
      '--text-1': '#2c2a26',
      '--text-2': '#6e6860',
      '--text-3': '#8a847b',
      '--line': '#d6d0c2',
      '--line-strong': '#c6beae',
      '--accent': '#8b7355',
      '--accent-strong': '#6e5a42',
      '--ok': '#7a8470',
      '--warn': '#b8a078',
      '--remind': '#9c684f',
      '--danger': '#a66b5b',
      '--overlay': '#2c2a262b',
      '--shadow': '#37322a2b',
    }),
  },
  {
    id: 'modern-warm',
    name: '现代暖调',
    description: '柔和桃杏色，轻盈且亲近',
    dark: false,
    colors: base({
      '--panel': '#fbf6f1',
      '--subtle': '#f7efe6',
      '--muted': '#f0e4d6',
      '--raised': '#fff9f5',
      '--input': '#fff9f5',
      '--text-1': '#3d3229',
      '--text-2': '#8a7466',
      '--text-3': '#9b8577',
      '--line': '#e8d5c4',
      '--line-strong': '#d9c1ad',
      '--accent': '#e8a07a',
      '--accent-strong': '#b96e4d',
      '--ok': '#8b9e7a',
      '--warn': '#d4b483',
      '--remind': '#cf7d59',
      '--danger': '#c47a6a',
      '--overlay': '#3d322929',
      '--shadow': '#4a382b29',
      '--progress-active': '#9c5738',
    }),
  },
  {
    id: 'matcha-calm',
    name: '抹茶清宁',
    description: '低饱和抹茶与温润米色纸面',
    dark: false,
    colors: base({
      '--panel': '#f6f3ec',
      '--subtle': '#efe9dc',
      '--muted': '#e4dccb',
      '--raised': '#fbf9f3',
      '--input': '#fbf9f3',
      '--text-1': '#3f3a32',
      '--text-2': '#7a7264',
      '--text-3': '#8d8575',
      '--line': '#d8cfba',
      '--line-strong': '#c8bea7',
      '--accent': '#7a9a6a',
      '--accent-strong': '#5f7d52',
      '--ok': '#6f8f61',
      '--warn': '#c4a574',
      '--remind': '#b86f52',
      '--danger': '#c47a6a',
      '--overlay': '#3f3a3229',
      '--shadow': '#433e342b',
      '--capsule-ink': '#42618b',
      '--progress-active': '#526d45',
    }),
  },
  {
    id: 'honey-apricot',
    name: '蜜糖杏',
    description: '蜜糖杏橙，暖而轻快',
    dark: false,
    colors: base({
      '--panel': '#fbf6ee',
      '--subtle': '#f7efe0',
      '--muted': '#f0e4cf',
      '--raised': '#fffaf2',
      '--input': '#fffaf2',
      '--text-1': '#3a3228',
      '--text-2': '#7d6e5c',
      '--text-3': '#9a8a76',
      '--line': '#e6d8c2',
      '--line-strong': '#d6c3a6',
      '--accent': '#e59a4f',
      '--accent-strong': '#c97f35',
      '--ok': '#7d9a6b',
      '--warn': '#d4a743',
      '--remind': '#cf7a52',
      '--danger': '#cd6860',
      '--overlay': '#3a322829',
      '--shadow': '#42362829',
      '--progress-active': '#9a5a1f',
    }),
  },
  {
    id: 'caramel-latte',
    name: '焦糖拿铁',
    description: '焦糖咖啡，醇厚安定',
    dark: false,
    colors: base({
      '--panel': '#f6f1ea',
      '--subtle': '#efe7dc',
      '--muted': '#e4d8c8',
      '--raised': '#faf5ee',
      '--input': '#faf5ee',
      '--text-1': '#332c24',
      '--text-2': '#6f6456',
      '--text-3': '#8b7f70',
      '--line': '#dccdba',
      '--line-strong': '#cab7a0',
      '--accent': '#a9744f',
      '--accent-strong': '#8a5a3c',
      '--ok': '#7d8f6d',
      '--warn': '#c09a4e',
      '--remind': '#bd6f52',
      '--danger': '#bd6258',
      '--overlay': '#332c242b',
      '--shadow': '#3a30262b',
    }),
  },
  {
    id: 'rose-mist',
    name: '玫瑰晨雾',
    description: '玫瑰豆沙，温柔软雾',
    dark: false,
    colors: base({
      '--panel': '#faf3f1',
      '--subtle': '#f6eae8',
      '--muted': '#efdedb',
      '--raised': '#fff8f6',
      '--input': '#fff8f6',
      '--text-1': '#3a2f2d',
      '--text-2': '#7c6a67',
      '--text-3': '#99827e',
      '--line': '#e8d3cf',
      '--line-strong': '#d8beb9',
      '--accent': '#cf8f91',
      '--accent-strong': '#b06f72',
      '--ok': '#7e9a74',
      '--warn': '#cfa15a',
      '--remind': '#c5745b',
      '--danger': '#c7616a',
      '--overlay': '#3a2f2d29',
      '--shadow': '#42323029',
      '--progress-active': '#934b58',
    }),
  },
  {
    id: 'butter-chestnut',
    name: '奶油栗',
    description: '奶油金黄，明亮温暖',
    dark: false,
    colors: base({
      '--panel': '#fbf7ec',
      '--subtle': '#f6efe0',
      '--muted': '#ede2cb',
      '--raised': '#fffcf2',
      '--input': '#fffcf2',
      '--text-1': '#3a3427',
      '--text-2': '#7a6f56',
      '--text-3': '#96896d',
      '--line': '#e6d9bd',
      '--line-strong': '#d4c39f',
      '--accent': '#d3a23f',
      '--accent-strong': '#b5852a',
      '--ok': '#7d9a6b',
      '--warn': '#d4a743',
      '--remind': '#c57b52',
      '--danger': '#c86a5e',
      '--overlay': '#3a342729',
      '--shadow': '#40382829',
      '--progress-active': '#886115',
    }),
  },
  {
    id: 'sea-salt-blue',
    name: '海盐蓝',
    description: '白色纸面与清透浅蓝点缀，轻盈、安静',
    dark: false,
    colors: base({
      '--panel': '#fefdf8',
      '--subtle': '#d5efff',
      '--muted': '#c7eeff',
      '--raised': '#ffffff',
      '--input': '#ffffff',
      '--text-1': '#2f4554',
      '--text-2': '#486576',
      '--text-3': '#5a7483',
      '--line': '#b5d9eb',
      '--line-strong': '#89b5ce',
      '--accent': '#92c5e6',
      '--accent-strong': '#35617b',
      '--on-accent': '#29495f',
      '--ok': '#30532f',
      '--warn': '#825314',
      '--remind': '#80301f',
      '--danger': '#842337',
      '--overlay': '#2f455429',
      '--shadow': '#2f455424',
      '--capsule-ink': '#56509a',
      '--progress-active': 'var(--accent-strong)',
      // 这套皮肤的页签是浅蓝底，原版单独指定了颜色
      '--rail-surface': '#c7eeff',
      '--rail-hover': '#abddf5',
      '--rail-label': '#355c74',
    }),
  },
  {
    id: 'minimal-fresh',
    name: '极简清爽',
    description: '白窗炭灰选中，紧急点缀柔和橙',
    dark: false,
    colors: base({
      '--panel': '#fefdfc',
      '--subtle': '#fefdfc',
      '--muted': '#f8f8f5',
      '--raised': '#ffffff',
      '--input': '#ffffff',
      '--text-1': '#15140f',
      '--text-2': '#716e69',
      '--text-3': '#8e8c87',
      '--line': '#eeedea',
      '--line-strong': '#dfdeda',
      '--accent': '#312e25',
      '--accent-strong': '#221f17',
      '--ok': '#312e25',
      '--warn': '#eb8656',
      '--remind': '#d16631',
      '--danger': '#d23c3c',
      '--overlay': '#15140f1f',
      '--shadow': '#15140f0f',
      '--completed-check': '#312e25',
      '--progress-active': 'var(--accent-strong)',
      // 这套皮肤的页签不用主色，底色就是面板色，字是次一级的文字色；悬浮时字变深
      '--rail-surface': 'var(--panel)',
      '--rail-hover': 'var(--muted)',
      '--rail-label': 'var(--text-2)',
      '--rail-label-hover': 'var(--text-1)',
    }),
  },
  {
    id: 'dark-heal',
    name: '深色治愈',
    description: '暖褐夜色与蜜金强调',
    dark: true,
    colors: base({
      '--panel': '#2c2722',
      '--subtle': '#342e28',
      '--muted': '#3e3730',
      '--raised': '#382f28',
      '--input': '#332c26',
      '--text-1': '#f4eee6',
      '--text-2': '#c4b8a8',
      '--text-3': '#9a8e80',
      '--line': '#5a5046',
      '--line-strong': '#6d6256',
      '--accent': '#e2a14a',
      '--accent-strong': '#d4923c',
      '--on-accent': '#2a241c',
      '--ok': '#c9b48a',
      '--warn': '#e2a14a',
      '--remind': '#e2a14a',
      '--danger': '#e06a6a',
      '--overlay': '#120e0a6b',
      '--shadow': '#0c090673',
      '--capsule-ink': '#8ad4dc',
      '--progress-active': '#f2bd73',
      '--composer-placeholder': '#969696',
      '--composer-bg': 'color-mix(in srgb, #332c26 90%, #fff)',
    }),
  },
]

export const DEFAULT_SKIN_ID = SKINS[0].id

export function findSkin(id: string): Skin {
  return SKINS.find((skin) => skin.id === id) ?? SKINS[0]
}

// 每套皮肤都要把页签的这几项写成自己的值：没有单独指定的也要清掉，才会落回 base.css 里的默认算法
const ALWAYS_SET = ['--rail-label', '--rail-surface', '--rail-hover', '--rail-label-hover']
const ALL_KEYS = [...new Set([...SKINS.flatMap((skin) => Object.keys(skin.colors)), ...ALWAYS_SET])]

/** 把皮肤的颜色写到根元素上，之后所有样式都从这些变量取色 */
export function applySkin(id: string): void {
  const skin = findSkin(id)
  const root = document.documentElement
  const colors: Record<string, string> = { ...skin.colors }
  for (const key of ALL_KEYS) {
    // 文字颜色先记在 --skin-text-* 里。平时 --text-* 就是它；半透明时 --text-* 会换成
    // 更深的可读色，见 base.css 和 applyTranslucency。
    const cssKey = key.startsWith('--text-') ? `--skin-${key.slice(2)}` : key
    if (key in colors) root.style.setProperty(cssKey, colors[key])
    else root.style.removeProperty(cssKey)
  }
  // 标上当前是哪套皮肤、是不是深色，个别样式要按这个区分
  root.dataset.skin = skin.id
  root.dataset.theme = skin.dark ? 'dark' : 'light'
}

/**
 * 不透明度，0 到 1。底色按它变透；文字任何透明度都用皮肤墨色（用户定案，不随透明度切换深浅）。
 * 字色覆盖（可选）：日历窗口用 calendarFontColor，其余面板窗口用 panelFontColor，
 * 都是用户在浮层里单独固定的颜色，内联到根元素上，优先级最高。
 */
export function applyTranslucency(value: number, calendarFontColor?: string | null, panelFontColor?: string | null): void {
  const clamped = Math.min(Math.max(value, 0), 1)
  const root = document.documentElement
  root.style.setProperty('--panel-opacity', String(clamped))
  root.dataset.translucent = clamped < 0.999 ? 'true' : 'false'
  const win = (window as unknown as { __LITEDO_WINDOW?: string }).__LITEDO_WINDOW
  const override = (win === 'calendar' ? calendarFontColor : panelFontColor) || null
  if (override) {
    root.style.setProperty('--text-1', override)
    root.style.setProperty('--text-2', `color-mix(in srgb, ${override} 82%, transparent)`)
    root.style.setProperty('--text-3', `color-mix(in srgb, ${override} 62%, transparent)`)
  } else {
    root.style.removeProperty('--text-1')
    root.style.removeProperty('--text-2')
    root.style.removeProperty('--text-3')
  }
}
