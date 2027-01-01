import { t } from '../i18n'
import { shallowRef } from 'vue'
import han from './han.json'
import official from './officialTags.json'

// Single-character traditional → simplified mapping from Windows LCMapStringW.
// Keep the original spelling for display and requests.
const pairs = new Map(Array.from(han[0], (c, i) => [c, han[1][i]] as const))
export const fold = (s: string) =>
  Array.from(s.normalize('NFKC').toLowerCase().trim(), (c) => pairs.get(c) ?? c).join('')
export const selectable = (s: string) => !!s && !/^[+-]|\s/u.test(s.normalize('NFKC'))
export function unique(tags: string[]) {
  const seen = new Set<string>()
  return tags.filter((t) => {
    const k = fold(t)
    if (!k || seen.has(k)) return false
    seen.add(k)
    return true
  })
}
export const groups = (live: typeof official = []) => {
  const result = official.map((g) => ({ ...g, content: [...g.content] }))
  for (const g of live) {
    const item = result.find((x) => x.title === g.title)
    if (item) item.content = unique([...item.content, ...g.content])
    else result.push(g)
  }
  return result
}
export interface Library {
  tags: string[]
  blocked: string[]
  recent: string[]
}
const key = 'search.tagLibrary.v1'
const empty = (): Library => ({ tags: [], blocked: [], recent: [] })
const valid = (t: unknown): t is string =>
  typeof t === 'string' && !!t.trim() && t === t.trim() && t.length <= 128 && !/[\x00-\x1f\x7f]/.test(t)
export function validate(data: Library): Library {
  if (
    !data ||
    ![data.tags, data.blocked, data.recent].every((a) => Array.isArray(a) && a.length <= 20000 && a.every(valid)) ||
    data.blocked.length > 10 ||
    !data.blocked.every(selectable) ||
    data.recent.length > 30
  )
    throw Error(t('advanced.invalid'))
  const tags = unique([...data.tags, ...data.blocked])
  if (tags.length > 20000) throw Error(t('advanced.full'))
  return { tags, blocked: unique(data.blocked), recent: unique(data.recent) }
}
export const library = shallowRef(empty())
export const damaged = shallowRef(false)
function read() {
  try {
    const raw = localStorage.getItem(key)
    library.value = raw === null ? empty() : validate(JSON.parse(raw))
    damaged.value = false
  } catch {
    damaged.value = true
  }
}
read()
if (typeof window !== 'undefined')
  window.addEventListener('storage', (e) => {
    if (e.key === key || !e.key) read()
  })
export function save(data: Library) {
  if (damaged.value) throw Error(t('advanced.damaged'))
  const next = validate(data)
  localStorage.setItem(key, JSON.stringify(next))
  library.value = next
}
export function discover(input?: string[]) {
  if (!input?.length || damaged.value) return
  const names = input.filter(valid)
  const prev = library.value
  if (names.every((name) => prev.tags.includes(name))) return
  const tags = unique([...prev.tags, ...names])
  if (tags.length !== prev.tags.length) {
    try {
      save({ ...prev, tags })
    } catch {
      /* optional cache; never interrupt opening details */
    }
  }
}
