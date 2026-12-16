export interface Release {
  tag_name: string
  body: string | null
  draft: boolean
  prerelease: boolean
  assets: { name: string; browser_download_url: string }[]
}

export interface AppUpdate {
  version: string
  notes: string
  downloadUrl: string | null
}

export const latestReleaseUrl = 'https://api.github.com/repos/Darkerhao/marklite-desktop/releases/latest'

export function selectUpdate(release: Release, currentVersion: string, platform: string, bundleType: string | null): AppUpdate | null {
  if (release.draft || release.prerelease) return null
  const version = release.tag_name.replace(/^v/, '')
  const pattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/
  if (!pattern.test(version) || !pattern.test(currentVersion)) {
    throw new Error('版本信息无效，请稍后重试。')
  }
  const current = currentVersion.split('.').map(Number)
  const latest = version.split('.').map(Number)
  const difference = latest.findIndex((part, index) => part !== current[index])
  if (difference === -1 || latest[difference] < current[difference]) return null

  const extensions: Record<string, string> = {
    'windows-x64': bundleType === 'msi' ? '.msi' : '.exe',
    'macos-arm64': '.dmg',
    'macos-x64': '.dmg',
    'linux-x64': bundleType === 'deb' ? '.deb' : bundleType === 'rpm' ? '.rpm' : '.AppImage',
  }
  const extension = extensions[platform]
  const prefix = `marklite-${version}-${platform}-`
  const asset = extension && release.assets.find((item) => item.name.startsWith(prefix) && item.name.endsWith(extension))
  const downloadPrefix = `https://github.com/Darkerhao/marklite-desktop/releases/download/${release.tag_name}/`
  return {
    version,
    notes: release.body?.trim() ?? '',
    downloadUrl: asset && asset.browser_download_url.startsWith(downloadPrefix) ? asset.browser_download_url : null,
  }
}

export async function checkForUpdate(currentVersion: string, platform: string, bundleType: string | null): Promise<AppUpdate | null> {
  let response: Response
  try {
    response = await fetch(latestReleaseUrl, {
      headers: { Accept: 'application/vnd.github+json' },
      signal: AbortSignal.timeout(15000),
      cache: 'no-store',
    })
  } catch {
    throw new Error('无法连接更新服务，请检查网络后重试。')
  }
  if (response.status === 403 || response.status === 429) {
    throw new Error('更新服务暂时限制访问，请稍后再试。')
  }
  if (response.status === 404) throw new Error('暂未找到已发布版本，请稍后再试。')
  if (!response.ok) throw new Error(`检查更新失败（${response.status}），请稍后重试。`)
  return selectUpdate(await response.json(), currentVersion, platform, bundleType)
}
