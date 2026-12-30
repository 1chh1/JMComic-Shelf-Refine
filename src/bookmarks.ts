import { computed, onBeforeUnmount, onMounted, reactive, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useStore } from './store.ts'
import { t } from './i18n.ts'

interface Source { name: string; count: number | null; ids: number[]; removed: number[] }
interface Owner { uid: string; name: string; count?: number | null }
interface Snapshot {
  owners: Map<number, Owner[]>
  removed: Set<number>
}
const empty = (): Snapshot => ({ owners: new Map(), removed: new Set() })
const snapshot = shallowRef(empty())
const changes = reactive(new Map<number, Map<string, Owner | false>>())
const pending = reactive(new Set<string>())
let account = ''
let sequence = 0
let timer: number | undefined

// A confirmed operation takes effect immediately, even if the source card predates it.
export function recordBookmark(uid: string | undefined, id: number, present: boolean, name?: string) {
  if (!uid || !account) return
  if (!changes.has(id)) changes.set(id, new Map())
  const old = snapshot.value.owners.get(id)?.find(a => a.uid === uid)
  changes.get(id)!.set(uid, present ? old ?? { uid, name: name || uid } : false)
  refreshBookmarks()
}

export function refreshBookmarks() {
  window.clearTimeout(timer)
  const version = ++sequence
  const uid = account
  if (!uid) return
  timer = window.setTimeout(async () => {
    try {
      const data = await invoke<Record<string, Source>>('get_bookmark_sources', { accountUid: uid })
      if (version !== sequence || uid !== account) return
      const next = empty()
      for (const [owner, source] of Object.entries(data)) {
        const row = { uid: owner, name: source.name || owner, count: source.count }
        for (const id of source.ids) {
          const list = next.owners.get(id)
          if (list) list.push(row)
          else next.owners.set(id, [row])
        }
        if (uid === owner) next.removed = new Set(source.removed)
      }
      // Keep local negative results over stale props, even if a later full scan
      // has compacted its removal records. A fresh positive source supersedes them.
      for (const [id, edits] of changes) {
        for (const [owner, edit] of edits) {
          const source = data[owner]
          const confirmed = next.owners.get(id)?.some(a => a.uid === owner)
          const previouslyConfirmed = snapshot.value.owners.get(id)?.some(a => a.uid === owner)
          if (edit ? confirmed || source?.removed.includes(id) : confirmed && !previouslyConfirmed) {
            edits.delete(owner)
          }
        }
        if (!edits.size) changes.delete(id)
      }
      snapshot.value = next
    } catch (e) {
      console.warn('Unable to read local bookmarks', e)
    }
  }, 100)
}

export function useBookmarkUpdates() {
  const store = useStore()
  watch(() => store.userProfile?.uid, uid => {
    account = uid ?? ''
    snapshot.value = empty()
    changes.clear()
    refreshBookmarks()
  }, { immediate: true, flush: 'sync' })
  const stop = listen('bookmark-sources-changed', refreshBookmarks).catch(() => undefined)
  onMounted(() => window.addEventListener('focus', refreshBookmarks))
  onBeforeUnmount(() => {
    void stop.then(unlisten => unlisten?.())
    window.removeEventListener('focus', refreshBookmarks)
    window.clearTimeout(timer)
    sequence++
  })
}

export function useBookmark(id: () => number, favorite: () => boolean = () => false) {
  const store = useStore()
  const key = computed(() => (store.userProfile?.uid ?? 'reader') + '/' + id())
  const busy = computed(() => pending.has(key.value))
  const state = computed(() => {
    const uid = store.userProfile?.uid
    const book = id()
    const s = snapshot.value
    const list = new Map((s.owners.get(book) ?? []).map(a => [a.uid, a]))
    if (uid && !list.has(uid) && favorite() && !s.removed.has(book)) {
      list.set(uid, { uid, name: store.userProfile?.username || uid })
    }
    for (const [owner, edit] of changes.get(book) ?? []) {
      if (edit) list.set(owner, edit)
      else list.delete(owner)
    }
    const current = !!uid && list.has(uid)
    const color: 'purple' | 'orange' | 'blue' | undefined = list.size > 1 ? 'purple' : current ? 'orange' : list.size ? 'blue' : undefined
    const owners = Array.from(list.values(), a =>
      a.name + (a.count == null ? '' : ' · ' + a.count + ' / 2000'))
    const hint = color ? [t('marks.' + color), ...owners].join('\n') : ''
    return { current, color, hint }
  })
  function begin() {
    const action = key.value
    pending.add(action)
    return () => pending.delete(action)
  }
  return { state, busy, begin }
}
