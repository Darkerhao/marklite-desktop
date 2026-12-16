# MarkLite

MarkLite 是基于 Tauri 2、Rust 和 Vue 3 的本地 Markdown 阅读器，默认浅色主题，支持暗色和系统主题。所有文档只在本机读取和渲染。

## 开发

环境需要 Node.js 22.12 或更新版本、Rust stable、Windows 10/11 WebView2 和 MSVC Build Tools。

```powershell
npm install
npm run tauri dev
```

构建 Windows 安装包：

```powershell
npm run tauri build
```

## 发布

发布前将 `package.json`、`package-lock.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 和 `src-tauri/Cargo.lock` 的版本改为同一个正式语义版本号，然后提交并推送对应标签。版本校验和跨平台打包由 GitHub Actions 执行。

```powershell
npm run release:check -- v0.1.0
git tag v0.1.0
git push origin v0.1.0
```

标签发布流程会在 Windows、macOS 和 Linux runner 上分别执行 `npm ci` 与 `npm run desktop:build`，收集安装包、更新签名和 `latest.json` 后创建 GitHub Release。发布工作流需要仓库 Actions 具备 `contents: write` 权限。发布说明从上一个正式 Release 到当前标签的提交标题生成，只保留汉字内容。更新签名与操作系统的代码签名、公证是不同配置，后者仍须在对应平台发布前完成。

构建更新包前，需要在仓库 Actions Secrets 配置 `TAURI_SIGNING_PRIVATE_KEY`，内容为与 `src-tauri/tauri.conf.json` 中公钥配对的私钥；有密码时同时配置 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`。当前配对私钥保存在开发机用户目录的 `.tauri/marklite-updater.key`，不进入仓库。请备份该私钥，后续版本沿用同一密钥。未配置签名私钥时发布构建会失败，不会生成无法校验的更新。

本机打包前，在当前 PowerShell 会话设置签名私钥路径：

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Join-Path $env:USERPROFILE '.tauri/marklite-updater.key'
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
npm run desktop:build
```

已发布的 0.1.7 及更早版本没有应用内安装能力。用户需要手动安装一次包含新更新器的版本，此后可在应用内更新。

纯前端开发预览可运行 `npm run dev`。此模式没有 Rust 命令，因此不能打开本机文件或保存阅读数据。

## 阅读功能

- 启动时静默检查新版本，底部状态栏支持手动检查更新；展示当前版本到新版本之间的中文提交说明，支持应用内下载进度、签名校验和确认重启安装

- 原生文件选择器、系统拖放、最近文档和文件变化自动刷新
- Markdown / GFM、代码高亮、数学公式、Mermaid 和安全 HTML 清理
- 本地图片与 Markdown 链接、前进后退、目录跳转、文档搜索、阅读进度和位置恢复
- 保留当前主题与渲染效果的独立 HTML 导出
- 亮色、暗色、系统主题，字体和阅读宽度设置
- 隐藏左右面板、全屏、常用键盘快捷键

## 数据与安全

检查更新由 Tauri 官方更新器读取 GitHub Release 的 `latest.json`，中文说明读取 GitHub 两个版本标签之间的提交记录，不上传文档或阅读数据。启动检查失败不会打断阅读，可点击底部“检查更新”查看结果并重试。点击“下载新版本”后在应用内下载并校验签名，完成后点击“重启并安装”。Windows 保持 MSI / NSIS 安装格式，安装器会退出并重新启动应用；macOS 匹配芯片架构；Linux AppImage 支持应用内更新，deb/rpm 版本提示通过系统包管理器更新。纯前端预览不执行自动检查。

SQLite 数据库保存在系统应用数据目录，DDL 位于 `src-tauri/migrations/0001_init.sql`。数据库不保存 Markdown 正文。最近路径、阅读位置和设置使用 AES-256-GCM 加密，随机密钥保存在 Windows Credential Manager、macOS Keychain 或 Linux Secret Service。系统凭据库不可用时，应用启动失败并报告存储错误，不会将密钥写入文件。

前端不展示绝对路径。Rust 命令只读取经原生文件选择器、最近文件记录或桌面拖放登记的 Markdown 文件。相对图片资源受限于文档目录及其上一级目录，单个图片最大 20 MiB。Markdown HTML 使用 DOMPurify 清理，脚本和嵌入式活动内容会被移除。

本产品没有远程后端、用户账号、JWT、MySQL、Redis 或云同步。通用 RBAC 文档中的服务端部署和权限模块不适用于本地阅读器。

## 验证

```powershell
npm test
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

Markdown 综合样例见 `test-data/comprehensive.md`。跨平台实际构建状态和已知限制见 `docs/platform-support.md`。
