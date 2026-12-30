import { storedRecords } from './storedRecords.ts'

/// 小说阅读进度：存在 localStorage 的 `novel:<nid>` 里，只精确到章节，
/// 用来在详情页给「继续阅读」定位。与漫画进度（reader:<id>）分开存，避免 id 撞车。
export interface NovelProgress {
  /// 章节下标（从 0 开始）
  chapter: number
  chapterTitle: string
  novelTitle: string
  totalChapters: number
  /// 最后阅读时间（毫秒时间戳）
  updatedAt: number
}

const KEY_PREFIX = 'novel:'


function normalize(raw: unknown): NovelProgress | undefined {
  if (raw === null || typeof raw !== 'object') {
    return undefined
  }
  const data = raw as Record<string, unknown>
  return {
    chapter: Number(data.chapter) || 0,
    chapterTitle: String(data.chapterTitle ?? ''),
    novelTitle: String(data.novelTitle ?? ''),
    totalChapters: Number(data.totalChapters) || 0,
    updatedAt: Number(data.updatedAt) || 0,
  }
}

const { items: progressMap } = storedRecords(KEY_PREFIX, normalize)

export function getNovelProgress(nid: number): NovelProgress | undefined {
  return progressMap[String(nid)]
}

export function saveNovelProgress(nid: number, progress: Omit<NovelProgress, 'updatedAt'>): void {
  const value: NovelProgress = { ...progress, updatedAt: Date.now() }
  progressMap[nid] = value
  try {
    localStorage.setItem(KEY_PREFIX + String(nid), JSON.stringify(value))
  } catch {
    // 忽略 localStorage 写入失败
  }
}
