import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { execFileSync } from 'node:child_process'
import { chineseCommitNotes } from '../src/lib/updates.ts'

export function createUpdateManifest(directory, version, repository, notes) {
  const files = readdirSync(directory)
  const formats = {
    'windows-x86_64-nsis': ['windows-x64', '.exe'],
    'windows-x86_64-msi': ['windows-x64', '.msi'],
    'darwin-aarch64': ['macos-arm64', '.app.tar.gz'],
    'darwin-x86_64': ['macos-x64', '.app.tar.gz'],
    'linux-x86_64': ['linux-x64', '.AppImage'],
  }
  const platforms = {}
  for (const [target, [platform, extension]] of Object.entries(formats)) {
    const prefix = `marklite-${version}-${platform}-MarkLite`
    const matches = files.filter(name => name.startsWith(prefix) && name.endsWith(extension))
    if (matches.length !== 1) throw new Error(`Expected one updater package for ${target}, found ${matches.length}`)
    const name = matches[0]
    if (!files.includes(name + '.sig')) throw new Error(`Missing signature for ${name}`)
    const signature = readFileSync(join(directory, name + '.sig'), 'utf8').trim()
    if (!signature) throw new Error(`Empty signature for ${name}`)
    platforms[target] = { signature, url: `https://github.com/${repository}/releases/download/v${version}/${encodeURIComponent(name)}` }
  }
  platforms['windows-x86_64'] = platforms['windows-x86_64-nsis']
  return { version, notes: notes.join('\n'), pub_date: new Date().toISOString(), platforms }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [directory, version, repository, previousTag] = process.argv.slice(2)
  if (!directory || !version || !repository) throw new Error('Usage: update-manifest.mjs <directory> <version> <repository> [previous-tag]')
  const range = previousTag ? `${previousTag}..v${version}` : `v${version}`
  const subjects = execFileSync('git', ['log', '--format=%s', range], { encoding: 'utf8' }).trim().split('\n')
  const notes = chineseCommitNotes(subjects.map(message => ({ commit: { message } })))
  writeFileSync(join(directory, 'latest.json'), JSON.stringify(createUpdateManifest(directory, version, repository, notes), null, 2) + '\n')
  writeFileSync(join(directory, 'release-notes.md'), notes.length ? notes.map(note => `- ${note}`).join('\n') + '\n' : '本次版本暂无中文提交说明。\n')
}
