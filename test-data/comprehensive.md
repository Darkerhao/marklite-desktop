# MarkLite 综合 Markdown 样例

> 用这个文档检查本地阅读界面和 Markdown 功能。

![山景示例](./images/山景示例.png)

## 基础语法

这里包含 **粗体**、*斜体*、~~删除线~~、`行内代码` 和一个 [外部链接](https://tauri.app/)。

### 列表与任务

- 无序项目
- 嵌套项目
  1. 有序项目
  2. 第二项
- [x] 已完成任务
- [ ] 待办任务

### 表格

| 功能 | 状态 | 说明 |
|:--|:--:|--:|
| Markdown | 可用 | GFM |
| 搜索 | 可用 | 当前文件 |

## 代码高亮

```typescript
interface ReaderSettings {
  theme: 'light' | 'dark' | 'system'
  contentWidth: number
}

const settings: ReaderSettings = { theme: 'light', contentWidth: 860 }
```

## 数学公式

行内公式 $E = mc^2$，以及块级公式：

$$
\int_0^1 x^2 \, dx = \frac{1}{3}
$$

## Mermaid

```mermaid
flowchart LR
  A[打开 Markdown] --> B[本地读取]
  B --> C[安全渲染]
```

## 安全 HTML

<details>
<summary>折叠内容</summary>

常见安全 HTML 会经过过滤后显示。
</details>

```html
<script>alert('此脚本不得执行')</script>
```
