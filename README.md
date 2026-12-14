# MarkLite

MarkLite 是一款跨平台的轻量级 Markdown 桌面阅读器，基于 Tauri 2 + Vue 3 + TypeScript。

## 技术栈

- 前端：Vue 3、TypeScript、Less、Vite
- Markdown：markdown-it、Shiki、KaTeX、Mermaid、DOMPurify
- 桌面端：Tauri 2、Rust、SQLite

## 目录

- `src/`：Vue 页面、Markdown 渲染与样式
- `src-tauri/`：Rust 命令、文件安全边界与本地数据层
- `src-tauri/migrations/`：版本化 SQLite DDL
- `docs/`：架构、接口与开发流程文档
- `原型/`：界面原型图

## 开发

```bash
npm install
npm run dev      # 前端调试
npm run build    # 类型检查并构建
npm run tauri dev
```

## 当前状态

第一阶段开发中：依赖、Markdown 渲染核心与数据库脚本已就绪，界面与 Tauri 端待补齐。架构与产品边界见 `docs/architecture.md`。
