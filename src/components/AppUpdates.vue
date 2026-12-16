<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import { getBundleType, getVersion } from '@tauri-apps/api/app'
import { isTauri } from '@tauri-apps/api/core'
import { check as checkUpdate, type Update } from '@tauri-apps/plugin-updater'
import { relaunch } from '@tauri-apps/plugin-process'
import { Download, RefreshCw, X } from 'lucide-vue-next'
import { fetchChineseCommitNotes } from '../lib/updates'

const dialog = ref<HTMLDialogElement>()
const currentVersion = ref('')
const update = shallowRef<Update | null>(null)
const notes = ref<string[]>([])
const notesError = ref(false)
const checking = ref(false)
const phase = ref<'idle' | 'downloading' | 'ready' | 'installing' | 'installed'>('idle')
const downloaded = ref(0)
const total = ref<number>()
const error = ref('')
const unsupported = ref(false)
const busy = computed(() => phase.value === 'downloading' || phase.value === 'installing')
const progress = computed(() => total.value ? Math.min(100, Math.floor(downloaded.value / total.value * 100)) : undefined)

async function check() {
  if (checking.value || busy.value || phase.value === 'ready' || phase.value === 'installed') return
  checking.value = true
  error.value = ''
  try {
    if (!isTauri()) throw new Error('请在 MarkLite 桌面应用中检查更新。')
    await update.value?.close()
    update.value = null
    notes.value = []
    notesError.value = false
    const [version, bundle] = await Promise.all([getVersion(), getBundleType()])
    currentVersion.value = version
    unsupported.value = bundle === 'deb' || bundle === 'rpm'
    if (unsupported.value) return
    update.value = await checkUpdate({ timeout: 15000 })
    if (update.value) {
      try { notes.value = await fetchChineseCommitNotes(version, update.value.version) }
      catch { notesError.value = true }
    }
  } catch {
    error.value = '无法检查更新，请检查网络或稍后重试。'
  } finally {
    checking.value = false
  }
}

function showUpdates() {
  dialog.value?.showModal()
  if (!update.value) void check()
}

async function download() {
  if (!update.value || busy.value) return
  phase.value = 'downloading'
  downloaded.value = 0
  total.value = undefined
  error.value = ''
  try {
    await update.value.download((event) => {
      if (event.event === 'Started') total.value = event.data.contentLength
      if (event.event === 'Progress') downloaded.value += event.data.chunkLength
    }, { timeout: 120000 })
    phase.value = 'ready'
  } catch {
    phase.value = 'idle'
    error.value = '下载或校验更新失败，请检查网络后重试。'
  }
}

async function install() {
  if (!update.value || (phase.value !== 'ready' && phase.value !== 'installed')) return
  error.value = ''
  try {
    if (phase.value === 'ready') {
      phase.value = 'installing'
      await update.value.install()
      phase.value = 'installed'
    }
    await relaunch()
  } catch {
    if (phase.value === 'installing') phase.value = 'ready'
    error.value = phase.value === 'installed' ? '更新已安装，请重新启动应用。' : '安装更新失败，请重试。'
  }
}

onMounted(() => { if (isTauri()) void check() })
onUnmounted(() => { void update.value?.close() })
</script>

<template>
  <button class="update-trigger" :class="{ 'has-update': update }" @click="showUpdates">
    <Download v-if="update" :size="14" /><RefreshCw v-else :size="14" />
    {{ update ? `发现新版本 ${update.version}` : '检查更新' }}
  </button>
  <Teleport to="body">
    <dialog ref="dialog" class="update-dialog" aria-labelledby="update-title" @click.self="dialog?.close()" @keydown.stop>
      <header>
        <h2 id="update-title">软件更新</h2>
        <button class="icon-button" aria-label="关闭更新窗口" @click="dialog?.close()"><X :size="18" /></button>
      </header>
      <p class="update-current">MarkLite<span v-if="currentVersion"> · 当前版本 {{ currentVersion }}</span></p>
      <div aria-live="polite">
        <p v-if="checking">正在检查新版本…</p>
        <template v-else-if="update">
          <h3>发现新版本 {{ update.version }}</h3>
          <ul v-if="notes.length" class="update-notes"><li v-for="(note, index) in notes" :key="index">{{ note }}</li></ul>
          <p v-else-if="notesError" class="update-hint">更新说明暂时加载失败，可继续下载或重新检查。</p>
          <p v-else class="update-hint">暂无中文更新说明。</p>
          <template v-if="phase === 'downloading'">
            <progress :value="progress" max="100" aria-label="更新下载进度" />
            <p class="update-hint">正在下载{{ progress === undefined ? '…' : ` ${progress}%` }}（{{ (downloaded / 1048576).toFixed(1) }} MB）</p>
          </template>
          <p v-else-if="phase === 'ready'" class="update-hint">更新已下载并通过校验，重启应用后完成安装。</p>
          <p v-else-if="phase === 'installing'" class="update-hint">正在安装更新，应用即将重新启动…</p>
          <p v-else-if="phase === 'installed'" class="update-hint">更新已安装，重新启动应用即可使用。</p>
          <p v-else class="update-hint">在应用内下载更新，下载完成后可重启并安装。</p>
        </template>
        <p v-else-if="unsupported">请通过系统包管理器更新此安装版本。应用内更新支持 Windows、macOS 和 Linux AppImage。</p>
        <p v-else-if="!error">当前已是最新版本。</p>
        <p v-if="error" role="alert">{{ error }}</p>
      </div>
      <footer>
        <button class="update-secondary" :disabled="checking || busy || phase === 'ready' || phase === 'installed'" @click="check">{{ checking ? '检查中…' : '重新检查' }}</button>
        <button v-if="phase === 'ready' || phase === 'installed'" class="primary-button" @click="install">{{ phase === 'installed' ? '重新启动' : '重启并安装' }}</button>
        <button v-else-if="update" class="primary-button" :disabled="busy || checking" @click="download"><Download :size="16" />{{ phase === 'downloading' ? '正在下载…' : phase === 'installing' ? '正在安装…' : '下载新版本' }}</button>
        <button v-else class="primary-button" @click="dialog?.close()">关闭</button>
      </footer>
    </dialog>
  </Teleport>
</template>

<style scoped>
.update-trigger.has-update { color: var(--primary); }
.update-dialog { width: min(480px, calc(100vw - 40px)); max-height: calc(100vh - 48px); padding: 24px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface-solid); color: var(--text); box-shadow: var(--shadow); font-size: 14px; }
.update-dialog::backdrop { background: rgb(0 0 0 / 35%); }
.update-dialog header, .update-dialog footer { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.update-dialog h2 { margin: 0; font-size: 18px; }
.update-dialog h3 { font-size: 16px; }
.update-dialog p { line-height: 1.7; }
.update-current, .update-hint { color: var(--text-secondary); font-size: 13px; }
.update-notes { max-height: 240px; overflow: auto; overflow-wrap: anywhere; line-height: 1.7; padding: 12px 12px 12px 32px; background: var(--reader-code); border-radius: 6px; }
.update-dialog progress { width: 100%; accent-color: var(--primary); }
.update-dialog footer { justify-content: flex-end; margin-top: 24px; }
.update-secondary { height: 42px; padding: 0 16px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface-solid); cursor: pointer; }
.update-dialog button:disabled { opacity: .5; cursor: wait; }
</style>
