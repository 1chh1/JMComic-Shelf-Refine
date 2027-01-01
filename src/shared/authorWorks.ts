import { normalizeAuthorName, splitAuthorNames } from '../authorNames.ts'
import type { FollowedAuthor } from './authorFollowing.ts'

export interface Work {
  id: number
  name: string
  author: string
  updateAt: number | null
}
export interface AuthorPage { total: number; content: Work[] }
export interface Source {
  page: (uid: string, author: FollowedAuthor, page: number) => Promise<AuthorPage>
  detail: (uid: string, author: FollowedAuthor, id: number) => Promise<string[]>
}
interface RecordItem {
  work: Work
  // Detail is authoritative for ambiguous credits. Null means not checked yet.
  match: boolean | null
  checked: number
}
export interface Catalogue {
  uid: string
  name: string
  followedAt: number
  refreshed: number
  highest: number
  total: number
  pages: Record<number, number[]>
  records: Record<number, RecordItem>
  next: number | null
  audit: number
  incomplete: boolean
  revision: number
}
export interface Cache {
  read: (uid: string, author: FollowedAuthor) => Promise<Catalogue | undefined>
  write: (value: Catalogue) => Promise<void>
}
export function emptyCatalogue(uid: string, author: FollowedAuthor): Catalogue {
  return { uid, name: author.name, followedAt: author.followedAt, refreshed: 0, highest: 0,
    total: 0, pages: {}, records: {}, next: 1, audit: 2, incomplete: false, revision: 0 }
}

const PAGE_SIZE = 80
const DETAIL_TTL = 7 * 86400000
const DETAIL_BUDGET = 4
const descending = (a: Work, b: Work) => b.id - a.id
function validId(value: number) { return Number.isSafeInteger(value) && value > 0 }

// Never infer authors by splitting spaces. The list may concatenate several names.
function credit(raw: string, target: string): boolean | null {
  if (splitAuthorNames(raw).includes(target)) return true
  const value = normalizeAuthorName(raw)
  if (!value || /[\s、()（）&＆]/u.test(value) && value.includes(target)) return null
  return false
}

export function mergePage(old: Catalogue, page: number, response: AuthorPage, now: number): Catalogue {
  const { total, content } = response
  if (!validId(page) || !Number.isSafeInteger(total) || total < 0 ||
      !Array.isArray(content) || content.length > PAGE_SIZE || total < content.length ||
      content.some(w => !validId(w.id) || !w.name.trim() || typeof w.author !== 'string')) {
    throw new Error('作者作品数据异常')
  }
  if (!content.length && (page !== 1 || total || old.total)) {
    throw new Error('作者作品页意外为空，已保留缓存')
  }
  const pages = { ...old.pages }
  const records = { ...old.records }
  const ids = new Set<number>()
  for (const work of content) {
    if (ids.has(work.id)) continue
    ids.add(work.id)
    const previous = records[work.id]
    const match = credit(work.author, old.name)
    const reusable = match === null && previous?.work.author === work.author &&
      (previous.match === null || (previous.checked > now - DETAIL_TTL && previous.checked > 0))
    records[work.id] = reusable ? { ...previous, work } : { work, match, checked: 0 }
  }
  const last = Math.max(1, Math.ceil(total / PAGE_SIZE))
  for (const key of Object.keys(pages)) if (+key > last) delete pages[+key]
  const prior = new Set<number>()
  for (const [key, values] of Object.entries(pages)) if (+key < page) for (const id of values) prior.add(id)
  const repeated = page > 1 && [...ids].every(id => prior.has(id))
  if (!repeated) pages[page] = [...ids]
  // Page offsets can drift. Only exact exhaustion or a page with zero new IDs stops traversal.
  let next = 1
  while (pages[next]) next++
  const short = content.length < PAGE_SIZE && page < last
  const stalled = repeated || short
  const seen = new Set(Object.values(pages).flat())
  const incomplete = stalled || (next > last && seen.size !== total)
  return { ...old, records, pages, total, incomplete,
    next: stalled || next > last ? null : next,
    refreshed: page === 1 ? now : old.refreshed,
    audit: page > 1 ? (page >= last ? 2 : page + 1) : old.audit,
    highest: Object.values(records).reduce((max, r) => r.match ? Math.max(max, r.work.id) : max, old.highest),
  }
}

export function pendingIds(c: Catalogue) {
  // A failed detail must not starve all lower IDs on successive verification passes.
  return Object.values(c.records).filter(r => r.match === null)
    .sort((a,b) => a.checked - b.checked || b.work.id - a.work.id).map(r => r.work.id)
}
export function works(c: Catalogue): Work[] {
  return Object.values(c.records).filter(r => r.match).map(r => r.work).sort(descending)
}
export function timeline(lists: Catalogue[]): (Work & { sources: string[] })[] {
  const index = new Map<number, Work & { sources: string[] }>()
  for (const list of lists) {
    for (const { work, match } of Object.values(list.records)) {
      if (!match) continue
      const previous = index.get(work.id)
      const sources = previous?.sources ?? []
      if (!sources.includes(list.name)) sources.push(list.name)
      if (!previous || (work.updateAt ?? 0) > (previous.updateAt ?? 0)) index.set(work.id, { ...work, sources })
    }
  }
  return [...index.values()].sort(descending)
}

export type Action = 'refresh' | 'more' | 'verify'
export async function updateCatalogue(old: Catalogue, action: Action, source: Source,
  alive: () => boolean, now = Date.now()) {
  function check() { if (!alive()) throw new Error('刷新已取消') }
  check()
  const author = { name: old.name, followedAt: old.followedAt }
  let list = { ...old, records: { ...old.records } }
  const fetch = async (page: number) => {
    check()
    const data = await source.page(old.uid, author, page)
    check()
    list = mergePage(list, page, data, now)
  }
  let partial = false
  if (action === 'refresh') {
    await fetch(1)
    // Refresh the head immediately and rotate through previously visited pages.
    // Old IDs cannot prove the rest is old. A shifted boundary can hide a higher ID.
    if (list.pages[2]) {
      const boundaryMoved = list.highest > old.highest || list.total !== old.total
      try { await fetch(!boundaryMoved && list.pages[list.audit] ? list.audit : 2) }
      catch { check(); partial = true }
    }
  } else if (action === 'more' && old.next !== null) await fetch(old.next)

  const pending = pendingIds(list)
  for (const id of pending.slice(0, DETAIL_BUDGET)) {
    check()
    try {
      const names = await source.detail(old.uid, author, id)
      check()
      const match = splitAuthorNames(names).includes(old.name)
      list.records[id] = { work: list.records[id].work, match, checked: now }
      if (match) list.highest = Math.max(list.highest, id)
    } catch {
      check()
      partial = true
      const previous = old.records[id]
      // A timeout does not disprove an earlier confirmation for the same credit.
      list.records[id] = previous?.match === true && previous.work.author === list.records[id].work.author
        ? { ...previous, work: list.records[id].work }
        : { ...list.records[id], checked: now }
    }
  }
  check()
  list.revision++
  const addedIds = old.refreshed ? Object.values(list.records)
    .filter(r => r.match && r.work.id > old.highest && !old.records[r.work.id]?.match)
    .map(r => r.work.id) : []
  return { list, partial, addedIds }
}
