import MarkdownIt from 'markdown-it'
import taskLists from 'markdown-it-task-lists'
import DOMPurify from 'dompurify'

const markdown = new MarkdownIt({
  html: true,
  linkify: true,
  typographer: true,
  breaks: false,
})
  .use(taskLists, { enabled: false, label: true, labelAfter: true })

let mathEnabled = false

async function enableMath() {
  if (mathEnabled) return
  const [{ default: texmath }, { default: katex }] = await Promise.all([
    import('markdown-it-texmath'),
    import('katex'),
  ])
  markdown.use(texmath, { engine: katex, delimiters: 'dollars', throwOnError: false })
  mathEnabled = true
}

const slugCounts = new Map<string, number>()

markdown.renderer.rules.heading_open = (tokens, index, options, _env, renderer) => {
  const inline = tokens[index + 1]
  const text = inline?.content ?? ''
  const base = text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, '-')
    .replace(/^-+|-+$/g, '') || 'section'
  const count = slugCounts.get(base) ?? 0
  slugCounts.set(base, count + 1)
  const id = count === 0 ? base : `${base}-${count + 1}`
  tokens[index].attrSet('id', id)
  tokens[index].attrSet('data-heading', text)
  return renderer.renderToken(tokens, index, options)
}

markdown.renderer.rules.fence = (tokens, index) => {
  const token = tokens[index]
  const language = token.info.trim().split(/\s+/)[0] || 'text'
  return `<pre class="code-block"><div class="code-label">${markdown.utils.escapeHtml(language)}</div><code class="language-${markdown.utils.escapeHtml(language)}">${markdown.utils.escapeHtml(token.content)}</code></pre>`
}

markdown.renderer.rules.table_open = () => '<div class="table-scroll"><table>'
markdown.renderer.rules.table_close = () => '</table></div>'

export function extractHeadings(source: string) {
  slugCounts.clear()
  const tokens = markdown.parse(source, {})
  const headings: Array<{ id: string; text: string; level: number }> = []
  tokens.forEach((token, index) => {
    if (token.type !== 'heading_open') return
    const inline = tokens[index + 1]
    const text = inline?.content ?? ''
    const base = text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '') || 'section'
    const count = slugCounts.get(base) ?? 0
    slugCounts.set(base, count + 1)
    headings.push({ id: count === 0 ? base : `${base}-${count + 1}`, text, level: Number(token.tag.slice(1)) })
  })
  return headings
}

export async function renderMarkdown(source: string, theme: 'light' | 'dark') {
  if (/\${1,2}[^\n]+?\${1,2}/.test(source)) await enableMath()
  slugCounts.clear()
  const tokens = markdown.parse(source, {})
  const codeBlocks = tokens.filter((token) => token.type === 'fence')
  const codeToHtml = codeBlocks.length
    ? (await import('shiki/bundle/web')).codeToHtml
    : null
  const renderedCodes = await Promise.all(codeBlocks.map(async (token) => {
    const language = token.info.trim().split(/\s+/)[0] || 'text'
    if (language.toLowerCase() === 'mermaid') {
      return `<pre class="mermaid-source"><code class="language-mermaid">${markdown.utils.escapeHtml(token.content)}</code></pre>`
    }
    try {
      return await codeToHtml!(token.content, {
        lang: language as never,
        theme: theme === 'dark' ? 'github-dark' : 'github-light',
      })
    } catch {
      return `<pre class="shiki"><code>${markdown.utils.escapeHtml(token.content)}</code></pre>`
    }
  }))

  let codeIndex = 0
  const html = markdown.renderer.render(tokens, markdown.options, {})
    .replace(/<pre class="code-block">[\s\S]*?<\/pre>/g, () => renderedCodes[codeIndex++] ?? '')
  const sanitized = DOMPurify.sanitize(html, {
    USE_PROFILES: { html: true, svg: true, svgFilters: true, mathMl: true },
    ADD_ATTR: ['target', 'rel', 'class', 'id', 'align', 'data-heading', 'start'],
    FORBID_TAGS: ['script', 'iframe', 'object', 'embed', 'form'],
  })
  const container = document.createElement('div')
  container.innerHTML = sanitized
  container.querySelectorAll('a[href]').forEach((anchor) => {
    anchor.setAttribute('rel', 'noreferrer noopener')
  })
  container.querySelectorAll('img[src]').forEach((image) => {
    const sourcePath = image.getAttribute('src') ?? ''
    if (/^(https?:|data:image\/)/i.test(sourcePath)) return
    image.setAttribute('data-local-path', decodeURIComponent(sourcePath))
    image.removeAttribute('src')
    image.setAttribute('alt', image.getAttribute('alt') || '本地图片')
  })
  return container.innerHTML
}

export async function renderMermaid(container: HTMLElement, theme: 'light' | 'dark') {
  const diagrams = container.querySelectorAll<HTMLElement>('pre code.language-mermaid')
  if (!diagrams.length) return
  const mermaid = (await import('mermaid')).default
  mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', htmlLabels: false, theme: theme === 'dark' ? 'dark' : 'default' })
  for (const [index, code] of [...diagrams].entries()) {
    const pre = code.closest('pre')
    if (!pre) continue
    try {
      const { svg } = await mermaid.render(`marklite-diagram-${index}`, code.textContent ?? '')
      pre.outerHTML = DOMPurify.sanitize(svg, { USE_PROFILES: { svg: true, svgFilters: true } })
    } catch {
      pre.classList.add('mermaid-error')
      pre.insertAdjacentHTML('afterbegin', '<span class="mermaid-message">图表无法渲染</span>')
    }
  }
}

