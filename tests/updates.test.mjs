import assert from 'node:assert/strict'
import { test } from 'node:test'
import { checkForUpdate, selectUpdate, latestReleaseUrl } from '../src/lib/updates.ts'

function release(version = '0.1.6') {
  const names = [
    'windows-x64-MarkLite_x64-setup.exe', 'windows-x64-MarkLite_x64.msi',
    'macos-arm64-MarkLite_aarch64.dmg', 'macos-x64-MarkLite_x64.dmg',
    'linux-x64-MarkLite_amd64.deb', 'linux-x64-MarkLite_x86_64.rpm', 'linux-x64-MarkLite_amd64.AppImage',
  ]
  return {
    tag_name: `v${version}`, body: '更新说明', draft: false, prerelease: false,
    assets: names.map((suffix) => {
      const name = `marklite-${version}-${suffix}`
      return { name, browser_download_url: `https://github.com/Darkerhao/marklite-desktop/releases/download/v${version}/${name}` }
    }),
  }
}

test('compares semantic version parts and never offers a downgrade', () => {
  for (const [latest, current, available] of [
    ['0.1.6', '0.1.5', true], ['0.1.10', '0.1.9', true],
    ['0.10.0', '0.9.9', true], ['1.0.0', '0.99.99', true],
    ['0.1.5', '0.1.5', false], ['0.1.4', '0.1.5', false], ['0.9.99', '1.0.0', false],
  ]) {
    assert.equal(Boolean(selectUpdate(release(latest), current, 'windows-x64', 'nsis')), available)
  }
})

test('matches the four published platforms and preserves installer format', () => {
  for (const [platform, bundle, extension] of [
    ['windows-x64', 'nsis', '.exe'], ['windows-x64', 'msi', '.msi'],
    ['macos-arm64', 'app', '_aarch64.dmg'], ['macos-x64', 'app', '_x64.dmg'],
    ['linux-x64', 'deb', '.deb'], ['linux-x64', 'rpm', '.rpm'], ['linux-x64', 'appimage', '.AppImage'],
  ]) {
    assert.ok(selectUpdate(release(), '0.1.5', platform, bundle).downloadUrl.endsWith(extension))
  }
})

test('ignores drafts and prereleases, rejects invalid versions', () => {
  assert.equal(selectUpdate({ ...release(), draft: true }, '0.1.5', 'windows-x64', null), null)
  assert.equal(selectUpdate({ ...release(), prerelease: true }, '0.1.5', 'windows-x64', null), null)
  assert.throws(() => selectUpdate(release('invalid'), '0.1.5', 'windows-x64', null), /版本信息无效/)
})

test('does not substitute an incompatible package or unrelated download URL', () => {
  assert.equal(selectUpdate(release(), '0.1.5', 'windows-arm64', null).downloadUrl, null)
  assert.equal(selectUpdate({ ...release(), assets: [] }, '0.1.5', 'windows-x64', null).downloadUrl, null)
  const data = release()
  data.assets[0].browser_download_url = 'https://example.com/installer.exe'
  assert.equal(selectUpdate(data, '0.1.5', 'windows-x64', 'nsis').downloadUrl, null)
})

test('checks the release endpoint and reports network and HTTP failures', async (context) => {
  const request = context.mock.method(globalThis, 'fetch', async (url, options) => {
    assert.equal(url, latestReleaseUrl)
    assert.equal(options.cache, 'no-store')
    assert.ok(options.signal instanceof AbortSignal)
    return Response.json(release())
  })
  assert.equal((await checkForUpdate('0.1.5', 'windows-x64', 'nsis')).version, '0.1.6')
  for (const [status, message] of [[403, /限制访问/], [429, /限制访问/], [404, /暂未找到/], [500, /500/]]) {
    request.mock.mockImplementation(async () => new Response(null, { status }))
    await assert.rejects(checkForUpdate('0.1.5', 'windows-x64', 'nsis'), message)
  }
  request.mock.mockImplementation(async () => { throw new TypeError('Failed to fetch') })
  await assert.rejects(checkForUpdate('0.1.5', 'windows-x64', 'nsis'), /检查网络/)
})
