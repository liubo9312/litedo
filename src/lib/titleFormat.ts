// E-10 标题里的文字格式：标题允许少量内联标签（加粗/倾斜/下划线/颜色），
// 其余一律剥掉。列表里富文本渲染，其他视图（日历/四象限/提醒）显示纯文本。

const ALLOWED = new Set(['B', 'STRONG', 'I', 'EM', 'U', 'S', 'SPAN'])

/** 清洗标题 HTML：只留加粗/倾斜/下划线/删除线/带颜色的 span，其余标签和属性全剥 */
export function sanitizeTitleHtml(html: string): string {
  const div = document.createElement('div')
  div.innerHTML = html
  div.querySelectorAll('*').forEach((el) => {
    if (!ALLOWED.has(el.tagName)) {
      const parent = el.parentElement
      if (!parent) return
      while (el.firstChild) parent.insertBefore(el.firstChild, el)
      parent.removeChild(el)
      return
    }
    for (const a of [...el.attributes]) {
      const keep = el.tagName === 'SPAN' && a.name === 'style' && /^color\s*:\s*[^;]+;?$/i.test(a.value.trim())
      if (!keep) el.removeAttribute(a.name)
    }
  })
  return div.innerHTML
}

/** 纯文本（日历/四象限/提醒等处显示用） */
export function titleToPlain(html: string): string {
  const div = document.createElement('div')
  div.innerHTML = html
  return (div.textContent ?? '').replace(/\s+/g, ' ').trim()
}

/** 列表渲染用（清洗后富文本） */
export function renderTitle(html: string): string {
  return sanitizeTitleHtml(html)
}
