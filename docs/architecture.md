# MarkLite 第一版架构

## 产品边界

MarkLite 是本地 Markdown 阅读器。文件选择、读取、文件监听和本机数据访问由 Tauri 2 与 Rust 承担，Vue 3 负责阅读界面和交互。应用没有远程 API、账户或云同步。RBAC 文档里的 Spring Boot、MySQL、Redis、JWT、权限菜单和部署服务器属于另一类产品，不适用于本项目。

## 模块

```text
Vue 3 + TypeScript + Less
  ├─ 阅读工作区：目录、正文、设置面板、状态栏
  ├─ Markdown：markdown-it / GFM / Shiki / KaTeX / Mermaid / DOMPurify
  └─ Tauri invoke
      └─ Rust commands
          ├─ 文件选择与受限读取
          ├─ 文件变化监听
          ├─ SQLite 数据访问
          └─ 本地敏感记录加解密
```

Rust 命令只接受当前选中的 Markdown 文件及其父目录中的资源路径。WebView 不获得任意文件系统读写权限。Markdown HTML 经 DOMPurify 清理，外部链接由受控事件打开。

## 本地数据与隐私

Markdown 正文只在打开文档时从原文件读取，不复制进 SQLite。最近文档路径、文件名和阅读位置放进加密 payload。AES-256-GCM 密钥存于操作系统凭据库，数据库中不保存密钥。数据库只放在应用数据目录。无法使用系统凭据库时，应用报告存储初始化错误，不回退到明文密钥。

阅读正文必须忠实呈现源文件，不能自动遮盖其内容，否则会改变 Markdown 预览结果。前端不显示完整本机路径，最近文件查询也只返回文档 ID、文件名和时间。错误信息不包含路径。文件名和正文仍按阅读器用途显示。

## 数据库

SQLite 作为嵌入式本地数据库，不部署 MySQL 服务。DDL 位于 `src-tauri/migrations/0001_init.sql`。业务表保留项目数据库规范要求的审计字段和软删除字段。加密字段用 BLOB 保存完整 AES-GCM nonce 与密文封包。

## 交互数据流

```text
打开文件 → Rust 文件对话框 → Rust 受限读取 → Vue 渲染
                                      ├─ 标题目录与阅读进度
                                      ├─ 相对图片通过 Rust 安全读取
                                      └─ 最近记录和进度加密写入 SQLite
文件变更 → Rust watcher → Vue 重新读取并保留阅读位置
```

## 目录约定

- `src/`：Vue 页面、Markdown 渲染、样式和 Tauri API 调用
- `src-tauri/src/`：Rust 命令、文件安全边界和本地数据层
- `src-tauri/migrations/`：版本化 SQLite DDL
- `docs/`：产品技术文档与平台限制

## 当前迭代

第一版优先实现单窗口阅读流程、明暗主题、两侧面板显示切换、搜索、目录跳转、阅读设置、文件刷新和最近文件。数据库不保存正文，也不建立独立 HTTP 后端。
