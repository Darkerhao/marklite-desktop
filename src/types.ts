export interface MarkdownDocument {
  path: string
  name: string
  content: string
  modifiedAt: string
  encoding: string
}

export interface RecentDocument {
  id: string
  name: string
  folder: string
  modifiedAt: string
}

export interface TocHeading {
  id: string
  text: string
  level: number
}

export interface ReaderSettings {
  theme: 'light' | 'dark' | 'system'
  fontSize: number
  contentWidth: number
  sidebarWidth: number
  showToc: boolean
  showInfo: boolean
}

export const defaultSettings: ReaderSettings = {
  theme: 'light',
  fontSize: 17,
  contentWidth: 860,
  sidebarWidth: 288,
  showToc: true,
  showInfo: true,
}
