declare module 'markdown-it-task-lists' {
  import type MarkdownIt from 'markdown-it'
  interface TaskListOptions {
    enabled?: boolean
    label?: boolean
    labelAfter?: boolean
  }
  const taskLists: (markdown: MarkdownIt, options?: TaskListOptions) => MarkdownIt
  export default taskLists
}

declare module 'markdown-it-texmath' {
  import type MarkdownIt from 'markdown-it'
  interface TexmathOptions {
    engine?: unknown
    delimiters?: string
    throwOnError?: boolean
  }
  const texmath: (markdown: MarkdownIt, options?: TexmathOptions) => MarkdownIt
  export default texmath
}
