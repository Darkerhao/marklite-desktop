import assert from 'node:assert/strict'
import { test } from 'node:test'
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createUpdateManifest } from '../scripts/update-manifest.mjs'

test('publishes signed updater files for both Windows installers, both Macs and Linux AppImage', () => {
  const dir = mkdtempSync(join(tmpdir(), 'marklite-updater-'))
  try {
    const names = ['windows-x64-MarkLite_x64-setup.exe', 'windows-x64-MarkLite_x64.msi', 'macos-arm64-MarkLite.app.tar.gz', 'macos-x64-MarkLite.app.tar.gz', 'linux-x64-MarkLite_0.1.8_amd64.AppImage']
    for (const suffix of names) {
      const name = 'marklite-0.1.8-' + suffix
      writeFileSync(join(dir, name), 'package')
      writeFileSync(join(dir, name + '.sig'), 'signed-' + suffix)
    }
    const linuxPrefix = join(dir, 'marklite-0.1.8-linux-x64-')
    writeFileSync(linuxPrefix + 'linuxdeploy-07333c6-x86_64.AppImage', 'tool')
    writeFileSync(linuxPrefix + 'linuxdeploy-plugin-appimage.AppImage', 'tool')
    const manifest = createUpdateManifest(dir, '0.1.8', 'Darkerhao/marklite-desktop', ['修复阅读进度'])
    assert.equal(manifest.version, '0.1.8')
    assert.equal(manifest.notes, '修复阅读进度')
    assert.equal(manifest.platforms['windows-x86_64-msi'].url, 'https://github.com/Darkerhao/marklite-desktop/releases/download/v0.1.8/marklite-0.1.8-windows-x64-MarkLite_x64.msi')
    assert.match(manifest.platforms['windows-x86_64-nsis'].url, /-setup\.exe$/)
    assert.equal(manifest.platforms['windows-x86_64'].url, manifest.platforms['windows-x86_64-nsis'].url)
    assert.match(manifest.platforms['darwin-aarch64'].url, /macos-arm64.*app\.tar\.gz$/)
    assert.match(manifest.platforms['darwin-x86_64'].url, /macos-x64.*app\.tar\.gz$/)
    assert.ok(manifest.platforms['linux-x86_64'].url.endsWith('-MarkLite_0.1.8_amd64.AppImage'))
    for (const entry of Object.values(manifest.platforms)) assert.match(entry.signature, /^signed-/)
    const duplicate = linuxPrefix + 'MarkLite_duplicate.AppImage'
    writeFileSync(duplicate, 'package')
    writeFileSync(duplicate + '.sig', 'signed-duplicate')
    assert.throws(() => createUpdateManifest(dir, '0.1.8', 'Darkerhao/marklite-desktop', []), /linux-x86_64, found 2/)
    rmSync(duplicate)
    rmSync(duplicate + '.sig')
    rmSync(join(dir, 'marklite-0.1.8-windows-x64-MarkLite_x64.msi.sig'))
    assert.throws(() => createUpdateManifest(dir, '0.1.8', 'Darkerhao/marklite-desktop', []), /signature|签名/i)
  } finally { rmSync(dir, { recursive: true, force: true }) }
})
