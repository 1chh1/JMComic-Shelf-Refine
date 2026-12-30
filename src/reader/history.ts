import { storedRecords } from './storedRecords.ts'
import { ref } from 'vue'

/// 本地阅读历史：只记漫画与章节，不记页码
/// - 存 `reader-history:<comicId>`，一漫画一条，按 lastAt 保留最近的记录
export interface LocalHistoryEntry {
  comicId: number
  comicTitle: string
  chapter: number
  chapterTitle: string
  totalChapters: number
  lastAt: number
  firstAt: number
}

const KEY_PREFIX = 'reader-history:'
const LIMIT_KEY = 'view:localHistoryLimit'
export const LOCAL_HISTORY_LIMITS = [500, 1000, 1500] as const

function loadLimit(): number {
  try {
    const saved = Number(localStorage.getItem(LIMIT_KEY))
    if (LOCAL_HISTORY_LIMITS.includes(saved as (typeof LOCAL_HISTORY_LIMITS)[number])) {
      return saved
    }
  } catch {
    // 忽略读取失败
  }
  return 500
}

/// 本地历史保留上限（本），可在设置页调整
export const localHistoryLimit = ref<number>(loadLimit())

export function setLocalHistoryLimit(value: number): void {
  if (!LOCAL_HISTORY_LIMITS.includes(value as (typeof LOCAL_HISTORY_LIMITS)[number])) {
    return
  }
  try {
    localStorage.setItem(LIMIT_KEY, String(value))
  } catch {
    return
  }
  localHistoryLimit.value = value
  loadAll()
  trim()
}

const { items: entries, load: loadAll } = storedRecords<LocalHistoryEntry>(KEY_PREFIX, (raw, id) => {
  if (!raw || typeof raw !== 'object') return
  const item = raw as Partial<LocalHistoryEntry>
  if (Number(item.comicId) !== id) return
  return {
    comicId: id, comicTitle: String(item.comicTitle ?? ''), chapter: Number(item.chapter) || 0,
    chapterTitle: String(item.chapterTitle ?? ''), totalChapters: Number(item.totalChapters) || 0,
    lastAt: Number(item.lastAt) || 0, firstAt: Number(item.firstAt) || 0,
  }
})

function trim(): void {
  const list = Object.values(entries).sort((a, b) => b.lastAt - a.lastAt)
  if (list.length <= localHistoryLimit.value) {
    return
  }
  for (const entry of list.slice(localHistoryLimit.value)) {
    delete entries[String(entry.comicId)]
    try {
      localStorage.removeItem(KEY_PREFIX + entry.comicId)
    } catch {
      // 忽略删除失败
    }
  }
}

export function recordLocalHistory(entry: Omit<LocalHistoryEntry, 'lastAt' | 'firstAt'>): void {
  if (!Number.isFinite(entry.comicId) || entry.comicId <= 0) {
    return
  }
  const key = String(entry.comicId)
  const previous = entries[key]
  const now = Date.now()
  const next: LocalHistoryEntry = {
    ...entry,
    lastAt: now,
    firstAt: previous?.firstAt ?? now,
  }
  entries[key] = next
  trim()
  try {
    localStorage.setItem(KEY_PREFIX + key, JSON.stringify(next))
  } catch {
    // 忽略写入失败
  }
}

export function localHistoryChapterLabel(entry: LocalHistoryEntry): string {
  return entry.chapterTitle !== '' ? entry.chapterTitle : `第 ${entry.chapter + 1} 话`
}

export function formatHistoryTime(ms: number): string {
  const date = new Date(ms)
  return `${date.getMonth() + 1}/${date.getDate()} ${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`
}

export function listLocalHistory(): LocalHistoryEntry[] {
  return Object.values(entries).sort((a, b) => b.lastAt - a.lastAt)
}

export function removeLocalHistory(comicId: number): void {
  const key = String(comicId)
  if (entries[key] === undefined) {
    return
  }
  delete entries[key]
  try {
    localStorage.removeItem(KEY_PREFIX + key)
  } catch {
    // 忽略删除失败
  }
}

export function clearLocalHistory(): void {
  for (const comicId of Object.keys(entries)) {
    delete entries[comicId]
    try {
      localStorage.removeItem(KEY_PREFIX + comicId)
    } catch {
      // 忽略删除失败
    }
  }
}

window.addEventListener('storage', ({ key }) => {
  if (key === null || key === LIMIT_KEY) localHistoryLimit.value = loadLimit()
})
