# 平台构建与限制

## Windows

当前开发环境为 Windows 11、Rust stable MSVC、Node.js 24 和 MSVC 工具链。需要 WebView2 Runtime 和 Visual Studio C++ Build Tools。`npm run tauri dev`、生产构建和本机文件选择器应在 Windows 验证。

密钥存于 Windows Credential Manager。SQLite 和阅读器设置位于 Tauri 返回的用户应用数据目录。

## macOS

需要 macOS 12 或更新版本、Xcode Command Line Tools、Node.js 和 Rust。密钥存于 Keychain。macOS 构建及签名须在 macOS 主机完成，本仓库当前未声称已经构建或签名验证。

## Linux

需要 Rust、Node.js、GTK/WebKitGTK 与 AppIndicator 等 Tauri Linux 构建依赖。密钥存于 Secret Service。Linux 构建须在 Linux 主机完成，本仓库当前未声称已经完成 Linux 构建验证。

## 当前范围

应用内更新使用 Tauri 官方 updater：Windows MSI / NSIS、macOS 两种架构和 Linux AppImage 具有对应的签名更新产物及清单。Linux deb/rpm 通过系统包管理器更新。更新签名不替代 Windows 代码签名或 macOS 公证。跨平台安装更新仍须在对应平台验收。

已配置通用 Tauri 2 打包、窗口、SQLite 和系统凭据库接口。开发机目前只验证 Windows。跨平台包、签名、安装器、文件关联、命令行路径启动和双击 Markdown 的系统集成需在对应平台验收后记录结果。
