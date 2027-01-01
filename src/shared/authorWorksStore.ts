import { computed, shallowReactive, ref, watch, onScopeDispose } from 'vue'
import { emptyCatalogue, pendingIds, timeline, updateCatalogue, works } from './authorWorks.ts'
import type { Action, Cache, Catalogue, Source } from './authorWorks.ts'
import type { FollowedAuthor } from './authorFollowing.ts'

type Batch = Action | 'cache' | 'visible' | 'retry'
type Status = 'cached' | 'updated' | 'partial' | 'failed' | 'skipped'
const FRESH = 15 * 60 * 1000

export function createWorksStore(uid: () => string | undefined,
  following: () => readonly FollowedAuthor[], source: Source, cache: Cache) {
  const lists = shallowReactive(new Map<string, Catalogue>())
  const errors = shallowReactive(new Map<string, string>())
  const retries = new Map<string, Action>()
  const cacheErrors = shallowReactive(new Set<string>())
  const progress = ref({ total: 0, done: 0, failed: 0, partial: 0, added: 0, running: false, cancelled: false })
  const authors = computed(() => new Map(following().map(a => [a.name, a])))
  let generation = 0

  function cancel() {
    generation++
    if (progress.value.running) progress.value = { ...progress.value, running: false, cancelled: true }
  }
  onScopeDispose(cancel)
  watch([uid, following], ([owner], previous) => {
    cancel()
    const changed = owner !== previous?.[0]
    const active = new Map(following().map(a => [a.name, a]))
    for (const name of new Set([...lists.keys(), ...errors.keys(), ...cacheErrors])) {
      const author = active.get(name)
      if (changed || !author || author.followedAt !== lists.get(name)?.followedAt) {
        lists.delete(name)
        errors.delete(name)
        retries.delete(name)
        cacheErrors.delete(name)
      }
    }
    progress.value = { total: 0, done: 0, failed: 0, partial: 0, added: 0, running: false, cancelled: false }
  }, { flush: 'sync' })

  // Call hydrate before a network refresh to display all previously saved rows immediately.
  async function batch(action: Batch, selection = [...authors.value.keys()]) {
    if (progress.value.running) throw new Error('已有刷新任务，请先取消或等待结束')
    const owner = uid()
    if (!owner) throw new Error('请先登录')
    const names = [...new Set(selection)].filter(name => authors.value.has(name))
    const run = ++generation
    const alive = () => generation === run && uid() === owner
    progress.value = { total: names.length, done: 0, failed: 0, partial: 0, added: 0, running: true, cancelled: false }
    const outcomes = new Map<string, Status>()
    const added = new Set<number>()
    let cursor = 0
    async function worker() {
      while (alive() && cursor < names.length) {
        const name = names[cursor++]
        const author = authors.value.get(name)!
        let operation: Action = action === 'retry' ? retries.get(name) ?? 'refresh'
          : action === 'visible' || action === 'cache' ? 'refresh' : action
        try {
          let old = lists.get(name)
          if (!old) {
            try { old = await cache.read(owner!, author) }
            catch { if (alive()) cacheErrors.add(name) }
            if (!alive()) return
            if (old) lists.set(name, old)
          }
          if (action === 'cache' || (action === 'visible' && old && Date.now() - old.refreshed < FRESH)) {
            outcomes.set(name, old ? 'cached' : 'skipped')
            continue
          }
          const base = old ?? emptyCatalogue(owner!, author)
          if (operation === 'more' && base.next === null) {
            if (!pendingIds(base).length) { outcomes.set(name, 'skipped'); continue }
            operation = 'verify'
          }
          if (operation === 'verify' && !pendingIds(base).length) { outcomes.set(name, 'skipped'); continue }
          const { list, partial, addedIds } = await updateCatalogue(base, operation, source, alive)
          if (!alive()) return
          lists.set(name, list)
          errors.delete(name)
          retries.delete(name)
          if (partial) {
            errors.set(name, '部分作品未能刷新，可重试')
            retries.set(name, pendingIds(list).length ? 'verify' : 'refresh')
          }
          try {
            await cache.write(list)
            if (alive()) cacheErrors.delete(name)
          } catch { if (alive()) cacheErrors.add(name) }
          if (!alive()) return
          for (const id of addedIds) added.add(id)
          progress.value.added = added.size
          if (partial || list.incomplete) {
            progress.value.partial++
            outcomes.set(name, 'partial')
          } else outcomes.set(name, 'updated')
        } catch (e) {
          if (!alive()) return
          errors.set(name, e instanceof Error ? e.message : String(e))
          retries.set(name, operation)
          progress.value.failed++
          outcomes.set(name, 'failed')
        } finally {
          if (alive()) progress.value.done++
        }
      }
    }
    try { await Promise.all([worker(), worker()]) }
    finally { if (alive()) progress.value.running = false }
    return outcomes
  }

  function byAuthor(name: string, offset = 0, size = 8) {
    const list = lists.get(name)
    return list ? works(list).slice(offset, offset + size) : []
  }
  const feed = computed(() => timeline([...lists.values()]))
  const coverage = computed(() => {
    let missing = 0, more = 0, unresolved = 0, incomplete = 0
    for (const name of authors.value.keys()) {
      const c = lists.get(name)
      if (!c) { missing++; continue }
      if (c.next !== null) more++
      if (c.incomplete) incomplete++
      unresolved += pendingIds(c).length
    }
    return { missing, more, unresolved, incomplete }
  })
  return { lists, errors, cacheErrors, progress, coverage, cancel, byAuthor,
    feedPage: (offset = 0, size = 40) => feed.value.slice(offset, offset + size),
    hydrate: () => batch('cache'), visible: (names: string[]) => batch('visible', names),
    refresh: (names?: string[]) => batch('refresh', names),
    loadMore: (names?: string[]) => batch('more', names),
    verify: (names?: string[]) => batch('verify', names),
    retry: () => batch('retry', [...errors.keys()]),
  }
}
