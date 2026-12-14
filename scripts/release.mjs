import { readFileSync } from 'node:fs'
import process from 'node:process'

const tag = process.argv[2] ?? process.env.GITHUB_REF_NAME
const versionPattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/

if (!/^v\d+\.\d+\.\d+$/.test(tag ?? '')) {
  throw new Error('发布必须使用 vX.Y.Z 格式的 Git 标签。')
}

const version = tag.slice(1)
if (!versionPattern.test(version)) {
  throw new Error(`无效的版本号：${version}`)
}

const packageVersion = JSON.parse(readFileSync('package.json', 'utf8')).version
const packageLockVersion = JSON.parse(readFileSync('package-lock.json', 'utf8')).packages[''].version
const tauriVersion = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version
const cargo = readFileSync('src-tauri/Cargo.toml', 'utf8')
const cargoVersion = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1]
const cargoLock = readFileSync('src-tauri/Cargo.lock', 'utf8')
const cargoLockVersion = cargoLock.match(/\[\[package\]\]\s+name\s*=\s*"marklite"\s+version\s*=\s*"([^"]+)"/)?.[1]

const versions = {
  package: packageVersion,
  'package-lock': packageLockVersion,
  tauri: tauriVersion,
  cargo: cargoVersion,
  'cargo.lock': cargoLockVersion,
}
const mismatched = Object.entries(versions).filter(([, value]) => value !== version)
if (mismatched.length > 0) {
  const details = mismatched.map(([name, value]) => `${name}=${value ?? '缺失'}`).join(', ')
  throw new Error(`Git 标签 ${tag} 与应用版本不一致：${details}`)
}

console.log(`version=${version}`)
console.log(`tag=${tag}`)
