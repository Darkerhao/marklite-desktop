<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { getBundleType, getVersion } from '@tauri-apps/api/app'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import { Download, RefreshCw, X } from 'lucide-vue-next'
import { checkForUpdate, type AppUpdate } from '../lib/updates'

const dialog = ref<HTMLDialogElement>()
const currentVersion = ref('')
const update = ref<AppUpdate | null>(null)
const checking = ref(false)
const opening = ref(false)
const error = ref('')
const downloadStarted = ref(false)

async function check() {
  if (checking.value) return
  checking.value = true
  error.value = ''
  downloadStarted.value = false
  update.value = null
  try {
    if (!isTauri()) throw new Error('请在 MarkLite 桌面应用中检查更新。')
    const [version, platform, bundleType] = await Promise.all([
      getVersion(), invoke<string>('update_platform'), getBundleType(),
    ])
    currentVersion.value = version
    update.value = await checkForUpdate(version, platform, bundleType)
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : '检查更新失败，请稍后重试。'
  } finally {
    checking.value = false
  }
}

function showUpdates() {
  dialog.value?.showModal()
  if (!update.value) void check()
}

async function download() {
  if (!update.value?.downloadUrl || opening.value) return
  opening.value = true
  error.value = ''
  try {
    await openUrl(update.value.downloadUrl)
    downloadStarted.value = true
  } catch {
    error.value = '无法打开下载链接，请检查默认浏览器设置后重试。'
  } finally {
    opening.value = false
  }
}

onMounted(() => { if (isTauri()) void check() })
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
          <pre v-if="update.notes" class="update-notes">{{ update.notes }}</pre>
          <p v-if="!update.downloadUrl">此版本暂未提供适合当前系统的安装包，请稍后重试。</p>
          <p v-else class="update-hint">通过默认浏览器下载安装包，下载完成后运行安装程序即可更新。</p>
        </template>
        <p v-else-if="!error">当前已是最新版本。</p>
        <p v-if="error" role="alert">{{ error }}</p>
        <p v-if="downloadStarted" class="update-hint">已打开下载链接，请在浏览器中查看下载进度。</p>
      </div>
      <footer>
        <button class="update-secondary" :disabled="checking || opening" @click="check">{{ checking ? '检查中…' : '重新检查' }}</button>
        <button v-if="update?.downloadUrl" class="primary-button" :disabled="opening" @click="download"><Download :size="16" />{{ opening ? '正在打开…' : '下载新版本' }}</button>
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
.update-notes { max-height: 240px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; line-height: 1.7; padding: 12px; background: var(--reader-code); border-radius: 6px; }
.update-dialog footer { justify-content: flex-end; margin-top: 24px; }
.update-secondary { height: 42px; padding: 0 16px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface-solid); cursor: pointer; }
.update-dialog button:disabled { opacity: .5; cursor: wait; }
</style>
