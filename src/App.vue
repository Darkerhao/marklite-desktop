<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import {
  BookOpen, FolderOpen, RefreshCw, Sun, Moon, Monitor, Search, ChevronDown,
  ChevronUp, ChevronLeft, ChevronRight, Download, Settings2, FileText,
  Type, Clock3, CalendarDays, Check, Copy, PanelLeftClose, PanelRightClose, Pencil, Save, Eye,
} from 'lucide-vue-next'
import dayjs from 'dayjs'
import AppUpdates from './components/AppUpdates.vue'
import { extractHeadings, renderMarkdown, renderMermaid } from './lib/markdown'
import { defaultSettings, type MarkdownDocument, type ReaderSettings, type RecentDocument } from './types'

const document = ref<MarkdownDocument | null>(null)
const recentDocuments = ref<RecentDocument[]>([])
const backHistory = ref<string[]>([])
const forwardHistory = ref<string[]>([])
const settings = ref<ReaderSettings>({ ...defaultSettings })
const headings = ref<ReturnType<typeof extractHeadings>>([])
const renderedHtml = ref('')
const editorContent = ref('')
const isEditing = ref(false)
const isSaving = ref(false)
const isDirty = computed(() => !!document.value && editorContent.value !== document.value.content)
const activeHeading = ref('')
const searchQuery = ref('')
const searchMatches = ref(0)
const searchIndex = ref(0)
const readingProgress = ref(0)
const selectedTab = ref<'toc' | 'recent'>()
const sidebarTab = computed(() => selectedTab.value ?? (document.value ? 'toc' : 'recent'))
const dragWidth = ref<number>()
const sidebarWidth = computed(() => dragWidth.value ?? settings.value.sidebarWidth)
const infoCollapsed = ref(false)
const imagePreview = ref('')
const errorMessage = ref('')
const copied = ref(false)
const isFullscreen = ref(false)
const preview = ref<HTMLElement>()
const editor = ref<HTMLTextAreaElement>()
let renderVersion = 0
let refreshTimer: number | undefined
let savePositionTimer: number | undefined
let stopWatch: (() => void) | undefined
let stopDragDrop: (() => void) | undefined
let stopOpenRequest: (() => void) | undefined

const wordCount = computed(() => document.value?.content.replace(/\s/g, '').length ?? 0)
const modifiedLabel = computed(() => document.value ? dayjs(document.value.modifiedAt).format('YYYY-MM-DD HH:mm') : '—')
const zoomLabel = computed(() => `${Math.round(settings.value.fontSize / defaultSettings.fontSize * 100)}%`)
const colorScheme = window.matchMedia('(prefers-color-scheme: dark)')
const systemTheme = ref<'light' | 'dark'>(colorScheme.matches ? 'dark' : 'light')
const currentTheme = computed(() => settings.value.theme === 'system'
  ? systemTheme.value
  : settings.value.theme)

function displayPath(path: string) {
  return path.replace(/^\\\\\?\\UNC\\/i, '\\\\').replace(/^\\\\\?\\/, '')
}

const recentItems = computed(() => recentDocuments.value.map(({ id, folder, name }) => {
  const directory = displayPath(folder)
  const separator = directory.startsWith('/') ? '/' : '\\'
  const split = directory.lastIndexOf(separator)
  const parent = directory.slice(split + 1) || directory
  const path = directory.endsWith(separator) ? directory + name : directory + separator + name
  return { id, name, parent, path, prefix: directory.slice(0, split), suffix: directory.slice(split) }
}))
const activePath = computed(() => document.value && displayPath(document.value.path))

function clampWidth(width: number) {
  return Math.min(380, Math.max(240, Math.round(width)))
}

function startResize(event: PointerEvent) {
  const handle = event.currentTarget as HTMLElement
  const offset = event.clientX - sidebarWidth.value
  handle.setPointerCapture(event.pointerId)
  handle.onpointermove = (move) => { dragWidth.value = clampWidth(move.clientX - offset) }
  handle.onlostpointercapture = () => {
    handle.onpointermove = null
    settings.value.sidebarWidth = sidebarWidth.value
    dragWidth.value = undefined
    updateProgress()
  }
}

function onSystemThemeChange(event: MediaQueryListEvent) {
  systemTheme.value = event.matches ? 'dark' : 'light'
}

watch(currentTheme, (theme) => {
  globalThis.document.documentElement.dataset.theme = theme
  if (document.value) void renderDocument()
}, { immediate: true })
watch(settings, (value) => {
  void invoke('save_settings', { settings: value }).catch(() => undefined)
}, { deep: true })

async function loadSettings() {
  if (!isTauri()) return
  try {
    settings.value = { ...defaultSettings, ...await invoke<ReaderSettings>('load_settings') }
    recentDocuments.value = await invoke<RecentDocument[]>('list_recent_documents')
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

async function chooseDocument() {
  try {
    const opened = await invoke<MarkdownDocument | null>('open_document_dialog')
    if (opened) await acceptDocument(opened)
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

async function openDocument(path: string, restorePosition = true) {
  try {
    errorMessage.value = ''
    const opened = await invoke<MarkdownDocument>('read_document', { path })
    await acceptDocument(opened, restorePosition)
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

async function openRecent(id: string) {
  try {
    const opened = await invoke<MarkdownDocument>('read_recent_document', { id })
    await acceptDocument(opened)
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

async function acceptDocument(opened: MarkdownDocument, restorePosition = true, recordHistory = true) {
  if (isDirty.value && (opened.path !== document.value?.path || opened.content !== document.value.content)) {
    if (!window.confirm('当前文档有未保存修改，确定放弃修改并继续吗？')) return
  }
  if (recordHistory && document.value && document.value.path !== opened.path) {
    backHistory.value.push(document.value.path)
    forwardHistory.value = []
  }
  errorMessage.value = ''
  document.value = opened
  editorContent.value = opened.content
  isEditing.value = false
  headings.value = extractHeadings(opened.content)
  await renderDocument()
  await invoke('remember_document', { path: opened.path, name: opened.name, modifiedAt: opened.modifiedAt }).catch(() => undefined)
  recentDocuments.value = await invoke<RecentDocument[]>('list_recent_documents').catch(() => recentDocuments.value)
  await startWatching(opened.path)
  await nextTick()
  if (restorePosition) {
    const position = await invoke<number | null>('load_reading_position', { path: opened.path }).catch(() => null)
    if (position !== null && preview.value) preview.value.scrollTop = position
  }
}

async function saveDocument() {
  if (!document.value || !isDirty.value || isSaving.value) return
  isSaving.value = true
  errorMessage.value = ''
  try {
    const saved = await invoke<MarkdownDocument>('save_document', {
      path: document.value.path,
      content: editorContent.value,
    })
    document.value = saved
    editorContent.value = saved.content
    headings.value = extractHeadings(saved.content)
    await renderDocument()
  } catch (error) {
    errorMessage.value = readableError(error)
  } finally {
    isSaving.value = false
  }
}

function toggleEditing() {
  if (!document.value) return
  if (!isEditing.value) {
    void enterEditing()
    return
  }
  isEditing.value = !isEditing.value
  if (!isEditing.value && isDirty.value && !window.confirm('放弃尚未保存的修改吗？')) {
    isEditing.value = true
    return
  }
  if (!isEditing.value && document.value) {
    editorContent.value = document.value.content
    errorMessage.value = ''
  }
}

async function enterEditing() {
  if (!document.value || isEditing.value) return
  isEditing.value = true
  await nextTick()
  editor.value?.focus()
}

async function navigateHistory(direction: 'back' | 'forward') {
  const source = direction === 'back' ? backHistory.value : forwardHistory.value
  const destination = direction === 'back' ? forwardHistory.value : backHistory.value
  const path = source.at(-1)
  if (!path || !document.value) return
  try {
    const opened = await invoke<MarkdownDocument>('read_document', { path })
    source.pop()
    destination.push(document.value.path)
    await acceptDocument(opened, true, false)
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

async function exportHtml() {
  if (!document.value || !preview.value) return
  const content = preview.value.cloneNode(true) as HTMLElement
  content.querySelectorAll('mark.search-hit').forEach((mark) => mark.replaceWith(globalThis.document.createTextNode(mark.textContent ?? '')))
  content.querySelectorAll('[data-copy-code]').forEach((button) => button.remove())
  content.normalize()

  let styles = [...globalThis.document.styleSheets].flatMap((sheet) => {
    try { return [...sheet.cssRules].map((rule) => rule.cssText) } catch { return [] }
  }).join('\n')
  for (const match of [...styles.matchAll(/url\((['"]?)([^'")]+)\1\)/g)]) {
    const asset = match[2]
    if (/^(?:data:|https?:|#)/i.test(asset)) continue
    try {
      const response = await fetch(new URL(asset, globalThis.document.baseURI))
      if (!response.ok) continue
      const blob = await response.blob()
      const bytes = new Uint8Array(await blob.arrayBuffer())
      let binary = ''
      bytes.forEach((byte) => binary += String.fromCharCode(byte))
      const embedded = `data:${blob.type || 'application/octet-stream'};base64,${btoa(binary)}`
      styles = styles.replaceAll(match[0], `url("${embedded}")`)
    } catch { /* Keep the original URL if an optional font cannot be embedded. */ }
  }

  const title = document.value.name.replace(/\.(?:md|markdown|mdown|mkd)$/i, '')
  const escapedTitle = title.replace(/[&<>"']/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[character] ?? character)
  const html = `<!doctype html><html lang="zh-CN" data-theme="${currentTheme.value}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>${escapedTitle}</title><style>${styles}\nhtml,body{width:auto;height:auto;min-height:100%;overflow:visible}body{padding:32px;background:var(--reader-bg);color:var(--text)}.markdown-preview{display:block;min-height:0;overflow:visible;padding:0;margin:0 auto;user-select:text}@media print{body{padding:0}.markdown-preview{max-width:none!important}}</style></head><body><article class="markdown-preview" style="--reader-width:${settings.value.contentWidth}px;--reader-font-size:${settings.value.fontSize}px">${content.innerHTML}</article></body></html>`
  try {
    await invoke('export_html', { suggestedName: `${title || 'MarkLite'}.html`, html })
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

async function renderDocument() {
  if (!document.value) return
  const version = ++renderVersion
  const nextHtml = await renderMarkdown(document.value.content, currentTheme.value)
  if (version !== renderVersion) return
  renderedHtml.value = nextHtml
  headings.value = extractHeadings(document.value.content)
  await nextTick()
  if (preview.value) await renderMermaid(preview.value, currentTheme.value)
  await addCodeCopyButtons()
  await loadLocalImages()
  updateProgress()
  applySearch()
}

async function loadLocalImages() {
  const images = preview.value?.querySelectorAll<HTMLImageElement>('img[data-local-path]') ?? []
  await Promise.all([...images].map(async (image) => {
    const path = image.dataset.localPath
    if (!path) return
    try {
      image.src = await invoke<string>('read_local_image', { documentPath: document.value?.path, assetPath: path })
      image.addEventListener('click', () => imagePreview.value = image.src, { once: true })
    } catch {
      image.classList.add('image-missing')
      image.alt = `${image.alt}（无法读取）`
    }
  }))
}

async function addCodeCopyButtons() {
  if (!preview.value) return
  preview.value.querySelectorAll('pre.shiki').forEach((block) => {
    if (block.querySelector('[data-copy-code]')) return
    const button = globalThis.document.createElement('button')
    button.type = 'button'
    button.className = 'code-copy-button'
    button.dataset.copyCode = 'true'
    button.textContent = '复制'
    block.append(button)
  })
}

async function startWatching(path: string) {
  if (stopWatch) await stopWatch()
  stopWatch = await getCurrentWindow().listen<string>('document-changed', (event) => {
    if (event.payload !== path) return
    if (isDirty.value) {
      errorMessage.value = '文件已被其他程序修改，当前编辑内容尚未保存。保存会覆盖磁盘上的版本。'
      return
    }
    window.clearTimeout(refreshTimer)
    refreshTimer = window.setTimeout(() => openDocument(path, false), 300)
  })
  await invoke('watch_document', { path }).catch(() => undefined)
}

async function refreshDocument() {
  if (document.value) await openDocument(document.value.path, false)
}

function updateProgress() {
  const element = preview.value
  if (!element) return
  const max = element.scrollHeight - element.clientHeight
  readingProgress.value = max <= 0 ? 100 : Math.round(element.scrollTop / max * 100)
  const top = element.getBoundingClientRect().top
  const visible = headings.value.filter((heading) => {
    const target = element.querySelector<HTMLElement>(`#${CSS.escape(heading.id)}`)
    return target && target.getBoundingClientRect().top <= top + 90
  })
  activeHeading.value = visible.at(-1)?.id ?? headings.value[0]?.id ?? ''
  if (document.value) {
    window.clearTimeout(savePositionTimer)
    savePositionTimer = window.setTimeout(() => {
      void invoke('save_reading_position', { path: document.value?.path, position: element.scrollTop })
    }, 500)
  }
}

function jumpTo(id: string) {
  preview.value?.querySelector<HTMLElement>(`#${CSS.escape(id)}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

function applySearch() {
  if (!preview.value) return
  preview.value.querySelectorAll('mark.search-hit').forEach((mark) => {
    mark.replaceWith(globalThis.document.createTextNode(mark.textContent ?? ''))
  })
  preview.value.normalize()
  const query = searchQuery.value.trim()
  if (!query) {
    searchMatches.value = 0
    searchIndex.value = 0
    return
  }
  const walker = window.document.createTreeWalker(preview.value, NodeFilter.SHOW_TEXT, {
    acceptNode: (node) => node.parentElement?.closest('code, pre, .katex, script, style')
      ? NodeFilter.FILTER_REJECT
      : NodeFilter.FILTER_ACCEPT,
  })
  const textNodes: Text[] = []
  while (walker.nextNode()) textNodes.push(walker.currentNode as Text)
  let total = 0
  const escaped = query.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const matcher = new RegExp(escaped, 'gi')
  for (const textNode of textNodes) {
    const text = textNode.textContent ?? ''
    matcher.lastIndex = 0
    if (!matcher.test(text)) continue
    matcher.lastIndex = 0
    const fragment = window.document.createDocumentFragment()
    let last = 0
    for (const match of text.matchAll(matcher)) {
      const index = match.index ?? 0
      fragment.append(text.slice(last, index))
      const mark = window.document.createElement('mark')
      mark.className = 'search-hit'
      mark.textContent = match[0]
      fragment.append(mark)
      last = index + match[0].length
      total++
    }
    fragment.append(text.slice(last))
    textNode.replaceWith(fragment)
  }
  searchMatches.value = total
  searchIndex.value = total ? Math.min(searchIndex.value, total) : 0
  if (total) selectSearchResult()
}

function selectSearchResult(direction = 1) {
  const marks = [...(preview.value?.querySelectorAll<HTMLElement>('mark.search-hit') ?? [])]
  if (!marks.length) return
  searchIndex.value = ((searchIndex.value - 1 + direction + marks.length) % marks.length) + 1
  marks.forEach((mark, index) => mark.classList.toggle('current', index === searchIndex.value - 1))
  marks[searchIndex.value - 1]?.scrollIntoView({ behavior: 'smooth', block: 'center' })
}

function changeFont(amount: number) {
  settings.value.fontSize = Math.max(13, Math.min(24, settings.value.fontSize + amount))
}

function toggleFullscreen() {
  isFullscreen.value = !isFullscreen.value
  void getCurrentWindow().setFullscreen(isFullscreen.value)
}

function startWindowDrag(event: MouseEvent) {
  if (!isTauri() || event.button !== 0 || (event.target as HTMLElement).closest('button, input, a')) return
  void getCurrentWindow().startDragging()
}

async function copyCode(event: MouseEvent) {
  const target = event.target as HTMLElement
  const button = target.closest<HTMLButtonElement>('[data-copy-code]')
  if (!button) return
  const code = button.parentElement?.querySelector('code')?.textContent ?? ''
  await navigator.clipboard.writeText(code)
  copied.value = true
  window.setTimeout(() => copied.value = false, 1400)
}

async function onPreviewClick(event: MouseEvent) {
  const target = event.target as HTMLElement
  const link = target.closest<HTMLAnchorElement>('a[href]')
  if (!link) return
  const href = link.getAttribute('href') ?? ''
  if (/^https?:\/\//i.test(href)) {
    event.preventDefault()
    void openUrl(href)
    return
  }
  if (href.startsWith('#')) return
  const [relativePath, fragment] = href.split('#', 2)
  if (!relativePath || !document.value) return
  event.preventDefault()
  try {
    const opened = await invoke<MarkdownDocument>('open_linked_document', {
      currentPath: document.value.path,
      relativePath: decodeURIComponent(relativePath),
    })
    await acceptDocument(opened)
    if (fragment) {
      await nextTick()
      jumpTo(decodeURIComponent(fragment))
    }
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

function onPreviewDoubleClick(event: MouseEvent) {
  const target = event.target as HTMLElement
  if (target.closest('a, button, input, img, [data-copy-code]')) return
  void enterEditing()
}

function onKeydown(event: KeyboardEvent) {
  const modifier = event.ctrlKey || event.metaKey
  if (modifier && event.key.toLowerCase() === 's') {
    event.preventDefault()
    void saveDocument()
  } else if (modifier && event.key.toLowerCase() === 'o') {
    event.preventDefault()
    void chooseDocument()
  } else if (modifier && event.shiftKey && event.key.toLowerCase() === 'f') {
    event.preventDefault()
    toggleFullscreen()
  } else if (modifier && event.key.toLowerCase() === 'f') {
    event.preventDefault()
    globalThis.document.querySelector<HTMLInputElement>('.search-input')?.focus()
  } else if (modifier && event.key.toLowerCase() === 'r') {
    event.preventDefault()
    void refreshDocument()
  } else if (event.altKey && event.key === 'ArrowLeft') {
    event.preventDefault()
    void navigateHistory('back')
  } else if (event.altKey && event.key === 'ArrowRight') {
    event.preventDefault()
    void navigateHistory('forward')
  } else if (modifier && (event.key === '+' || event.key === '=')) {
    event.preventDefault()
    changeFont(1)
  } else if (modifier && event.key === '-') {
    event.preventDefault()
    changeFont(-1)
  } else if (modifier && event.key === '0') {
    event.preventDefault()
    settings.value.fontSize = defaultSettings.fontSize
  } else if (event.key === 'Escape' && isFullscreen.value) {
    toggleFullscreen()
  }
}

function onDrop(event: DragEvent) {
  const path = event.dataTransfer?.files[0]
  if (!path) return
  const tauriPath = (path as File & { path?: string }).path
  if (tauriPath) void openDroppedDocument(tauriPath)
}

async function openDroppedDocument(path: string) {
  try {
    const opened = await invoke<MarkdownDocument>('open_dropped_document', { path })
    await acceptDocument(opened)
  } catch (error) {
    errorMessage.value = readableError(error)
  }
}

async function onTauriDrop() {
  if (!isTauri()) return
  const unlisten = await getCurrentWindow().onDragDropEvent((event) => {
    if (event.payload.type === 'drop' && event.payload.paths.length) void openDroppedDocument(event.payload.paths[0])
  })
  stopDragDrop = unlisten
  stopOpenRequest = await getCurrentWindow().listen<string>('document-open-request', (event) => {
    void openDroppedDocument(event.payload)
  })
}

async function loadStartupDocument() {
  const opened = await invoke<MarkdownDocument | null>('take_startup_document').catch(() => null)
  if (opened) await acceptDocument(opened)
}

function readableError(error: unknown) {
  const message = String(error)
  if (message.includes('链接文件')) return message
  if (message.includes('HTML 文件')) return message
  if (message.includes('not found') || message.includes('不存在')) return '文件不存在或无法访问'
  if (message.includes('unsupported') || message.includes('编码')) return '文件编码暂不支持，请另存为 UTF-8 后重试'
  return message.includes('Tauri') ? '桌面服务暂不可用，请重新打开 MarkLite' : '无法打开此 Markdown 文件，请检查文件是否可读'
}

function closeImagePreview() { imagePreview.value = '' }

onMounted(() => {
  if (isTauri()) {
    void loadSettings()
    void loadStartupDocument()
    void onTauriDrop()
  }
  colorScheme.addEventListener('change', onSystemThemeChange)
  window.addEventListener('keydown', onKeydown)
  window.addEventListener('resize', updateProgress)
})

onUnmounted(() => {
  colorScheme.removeEventListener('change', onSystemThemeChange)
  window.removeEventListener('keydown', onKeydown)
  window.removeEventListener('resize', updateProgress)
  if (stopWatch) void stopWatch()
  if (stopDragDrop) stopDragDrop()
  if (stopOpenRequest) stopOpenRequest()
  void invoke('stop_watching').catch(() => undefined)
  window.clearTimeout(refreshTimer)
  window.clearTimeout(savePositionTimer)
})
</script>

<template>
  <div class="app-shell" :class="{ 'is-fullscreen': isFullscreen }" :style="{ '--sidebar-width': sidebarWidth + 'px' }" @dragover.prevent @drop.prevent="onDrop">
    <header class="topbar" data-tauri-drag-region @mousedown="startWindowDrag">
      <div class="brand-area" data-tauri-drag-region>
        <div class="brand-mark"><BookOpen :size="19" :stroke-width="2.5" /></div>
        <span class="brand-name">MarkLite</span>
        <button class="icon-button panel-trigger" :title="settings.showToc ? '隐藏侧边栏' : '显示侧边栏'" @click="settings.showToc = !settings.showToc"><PanelLeftClose :size="17" /></button>
      </div>
      <div class="toolbar" data-tauri-drag-region>
        <button class="toolbar-button open-file" title="打开文件" @click="chooseDocument"><FolderOpen :size="19" /><span>打开文件</span></button>
        <button class="icon-button history-button" title="后退（Alt + ←）" :disabled="!backHistory.length" @click="navigateHistory('back')"><ChevronLeft :size="19" /></button>
        <button class="icon-button history-button" title="前进（Alt + →）" :disabled="!forwardHistory.length" @click="navigateHistory('forward')"><ChevronRight :size="19" /></button>
        <button class="toolbar-button" title="刷新文档" :disabled="!document" @click="refreshDocument"><RefreshCw :size="18" /><span>刷新</span></button>
        <button class="toolbar-button" :title="isEditing ? '预览文档' : '编辑 Markdown'" :disabled="!document" @click="toggleEditing">
          <Eye v-if="isEditing" :size="18" /><Pencil v-else :size="18" /><span>{{ isEditing ? '预览' : '编辑' }}</span>
        </button>
        <button v-if="isEditing" class="toolbar-button save-button" title="保存（Ctrl + S）" :disabled="!isDirty || isSaving" @click="saveDocument">
          <Save :size="18" /><span>{{ isSaving ? '保存中' : isDirty ? '保存' : '已保存' }}</span>
        </button>
        <button class="toolbar-button" title="导出 HTML" :disabled="!document" @click="exportHtml"><Download :size="18" /><span>导出 HTML</span></button>
        <span class="toolbar-divider" />
        <div class="theme-switch" aria-label="显示主题">
          <button :class="{ selected: settings.theme === 'light' }" title="亮色" @click="settings.theme = 'light'"><Sun :size="18" /></button>
          <button :class="{ selected: settings.theme === 'dark' }" title="暗色" @click="settings.theme = 'dark'"><Moon :size="17" /></button>
          <button :class="{ selected: settings.theme === 'system' }" title="跟随系统" @click="settings.theme = 'system'"><Monitor :size="16" /></button>
        </div>
        <div class="search-box">
          <Search :size="18" />
          <input v-model="searchQuery" class="search-input" placeholder="搜索文档内容..." @input="applySearch" @keydown.enter.prevent="selectSearchResult(1)" />
          <span v-if="searchQuery" class="search-count">{{ searchMatches ? `${searchIndex}/${searchMatches}` : '无结果' }}</span>
          <kbd v-else>Ctrl + F</kbd>
        </div>
        <button class="icon-button toolbar-settings" :title="settings.showInfo ? '隐藏阅读设置' : '显示阅读设置'" @click="settings.showInfo = !settings.showInfo"><Settings2 :size="19" /></button>
      </div>
      <div class="window-actions">
        <button title="最小化" @click="getCurrentWindow().minimize()"><span class="minimize-icon" /></button>
        <button title="最大化" @click="getCurrentWindow().toggleMaximize()"><span class="maximize-icon" /></button>
        <button class="close-window" title="关闭" @click="getCurrentWindow().close()"><span /></button>
      </div>
    </header>

    <main class="workspace">
      <aside v-if="settings.showToc" class="toc-panel">
        <div class="segmented-control sidebar-tabs" role="group" aria-label="侧边栏">
          <button :class="{ selected: sidebarTab === 'toc' }" :aria-pressed="sidebarTab === 'toc'" @click="selectedTab = 'toc'">目录</button>
          <button :class="{ selected: sidebarTab === 'recent' }" :aria-pressed="sidebarTab === 'recent'" @click="selectedTab = 'recent'">
            最近打开 <span>{{ recentItems.length }}</span>
          </button>
        </div>
        <nav v-if="sidebarTab === 'toc'" class="sidebar-list" aria-label="目录">
          <button v-for="heading in headings" :key="heading.id" class="toc-item" :class="['level-' + heading.level, { active: activeHeading === heading.id }]"
            :title="heading.text" :style="{ '--level': heading.level - 1 }" @click="jumpTo(heading.id)">{{ heading.text }}</button>
          <p v-if="!headings.length" class="sidebar-empty">{{ document ? '本文档没有标题' : '打开文档后显示目录' }}</p>
        </nav>
        <section v-else class="sidebar-list" aria-label="最近打开">
          <button v-for="item in recentItems" :key="item.id" class="recent-document" :title="item.path"
            :aria-current="item.path === activePath ? 'page' : undefined" @click="openRecent(item.id)">
            <FileText :size="16" />
            <span class="recent-document-info">
              <span class="recent-name"><span>{{ item.parent }}</span> / <span>{{ item.name }}</span></span>
              <small><span>{{ item.prefix }}</span><bdi><span dir="ltr">{{ item.suffix }}</span></bdi></small>
            </span>
          </button>
          <p v-if="!recentItems.length" class="sidebar-empty">打开过的文件会显示在这里</p>
        </section>
        <div class="sidebar-resizer" role="separator" aria-label="侧边栏宽度" aria-orientation="vertical" tabindex="0"
          aria-valuemin="240" aria-valuemax="380" :aria-valuenow="sidebarWidth" @pointerdown.left.prevent="startResize"
          @keydown.left.prevent="settings.sidebarWidth = clampWidth(sidebarWidth - 10)"
          @keydown.right.prevent="settings.sidebarWidth = clampWidth(sidebarWidth + 10)" />
      </aside>

      <section class="reading-column">
        <div v-if="!document" class="welcome-view">
          <button class="primary-button" @click="chooseDocument"><FolderOpen :size="18" />打开 Markdown 文件</button>
          <span class="welcome-hint">支持 .md · .markdown · 拖拽文件即可打开</span>
        </div>

        <template v-else>
          <div v-if="errorMessage" class="error-banner"><span>{{ errorMessage }}</span><button @click="errorMessage = ''">关闭</button></div>
          <article
            v-if="!isEditing"
            ref="preview"
            class="markdown-preview"
            :style="{ '--reader-width': `${settings.contentWidth}px`, '--reader-font-size': `${settings.fontSize}px` }"
            v-html="renderedHtml"
            @scroll.passive="updateProgress"
            @click="onPreviewClick"
            @click.capture="copyCode"
            @dblclick="onPreviewDoubleClick"
          />
          <textarea
            v-else
            ref="editor"
            v-model="editorContent"
            class="markdown-editor"
            aria-label="Markdown 编辑器"
            spellcheck="false"
            autofocus
          />
        </template>
      </section>

      <aside v-if="settings.showInfo" class="info-panel" :class="{ collapsed: infoCollapsed }">
        <div class="panel-heading">
          <button class="panel-heading-title" @click="infoCollapsed = !infoCollapsed"><Settings2 :size="19" /><span>阅读设置</span></button>
          <button class="icon-button subtle-button" :title="infoCollapsed ? '展开设置' : '收起设置'" @click="infoCollapsed = !infoCollapsed"><ChevronDown v-if="!infoCollapsed" :size="18" /><ChevronUp v-else :size="18" /></button>
        </div>
        <template v-if="!infoCollapsed">
          <div class="setting-section">
            <h3>显示模式</h3>
            <div class="segmented-control theme-options">
              <button :class="{ selected: settings.theme === 'light' }" @click="settings.theme = 'light'"><Sun :size="16" />亮色</button>
              <button :class="{ selected: settings.theme === 'dark' }" @click="settings.theme = 'dark'"><Moon :size="16" />暗色</button>
              <button :class="{ selected: settings.theme === 'system' }" @click="settings.theme = 'system'"><Monitor :size="15" />跟随系统</button>
            </div>
          </div>
          <div class="setting-section">
            <h3>字体大小</h3>
            <div class="segmented-control font-options">
              <button @click="changeFont(-1)">A-</button><button class="font-current" @click="settings.fontSize = defaultSettings.fontSize">A</button><button @click="changeFont(1)">A+</button>
            </div>
          </div>
          <div class="setting-section width-setting">
            <div class="setting-label"><h3>预览宽度</h3><span>{{ settings.contentWidth }}px</span></div>
            <input v-model.number="settings.contentWidth" type="range" min="640" max="1120" step="20" />
          </div>
          <div class="setting-section progress-section">
            <div class="setting-label"><h3>阅读进度</h3><span>{{ headings.length ? `${headings.findIndex(item => item.id === activeHeading) + 1} / ${headings.length}` : '—' }}</span></div>
            <div class="progress-value"><strong>{{ readingProgress }}%</strong></div>
            <div class="progress-track"><span :style="{ width: `${readingProgress}%` }" /></div>
          </div>
          <div class="document-info">
            <h3>文档信息</h3>
            <div class="info-row"><FileText :size="17" /><span>文件名</span><strong :title="document?.name">{{ document?.name ?? '—' }}</strong></div>
            <div class="info-row"><Type :size="17" /><span>字数</span><strong>{{ wordCount.toLocaleString() }}</strong></div>
            <div class="info-row"><Clock3 :size="17" /><span>编码</span><strong>{{ document?.encoding ?? '—' }}</strong></div>
            <div class="info-row"><CalendarDays :size="17" /><span>修改时间</span><strong>{{ modifiedLabel }}</strong></div>
          </div>
          <div class="supported-info">
            <h3>支持格式</h3>
            <div v-for="feature in ['表格 / 任务列表', '代码高亮', '数学公式', 'Mermaid 图表', '本地图片']" :key="feature"><Check :size="17" />{{ feature }}</div>
          </div>
          <button class="hide-panel-button" @click="settings.showInfo = false"><PanelRightClose :size="16" />隐藏面板</button>
        </template>
      </aside>
    </main>

    <footer class="statusbar">
      <div class="status-file"><FileText :size="16" /><span>{{ document?.name ?? '未打开文件' }}</span></div>
      <div class="status-meta"><AppUpdates /><i /><span>{{ wordCount.toLocaleString() }} 字</span><i /><span>阅读进度：{{ readingProgress }}%</span><i /><button @click="changeFont(1)">{{ zoomLabel }} <ChevronDown :size="14" /></button></div>
    </footer>

    <div v-if="errorMessage && !document" class="toast-message">{{ errorMessage }}</div>
    <div v-if="imagePreview" class="image-overlay" @click.self="closeImagePreview" @keydown.esc="closeImagePreview"><button class="image-close" @click="closeImagePreview">×</button><img :src="imagePreview" alt="图片预览" /></div>
    <div v-if="copied" class="copy-feedback"><Copy :size="15" />已复制代码</div>
  </div>
</template>
