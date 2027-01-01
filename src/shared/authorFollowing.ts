import { computed, readonly, ref, shallowRef, watch } from 'vue'
import { normalizeAuthorName, splitAuthorNames } from '../authorNames.ts'

export interface FollowedAuthor {
  name: string
  followedAt: number
}
type Request = { action: 'list' } | { action: 'set'; name: string; following: boolean }
type Snapshot = { uid: string; version: 1; authors: FollowedAuthor[] }
type Send = (uid: string, request: Request) => Promise<Snapshot>

// One instance per app. Reject old work even when switching A → B → A.
export function createAuthorFollowing(currentUid: () => string | undefined, send: Send) {
  const authors = shallowRef<FollowedAuthor[]>([])
  const pending = ref(0)
  const error = ref('')
  const ready = ref(false)
  const names = computed(() => new Set(authors.value.map(item => item.name)))
  let generation = 0
  let queue = Promise.resolve()

  function enqueue(request: Request): Promise<boolean> {
    const uid = currentUid()
    if (!uid) {
      error.value = '请先登录'
      return Promise.resolve(false)
    }
    const session = generation
    const current = () => generation === session && currentUid() === uid
    pending.value++
    const job = queue.then(async () => {
      if (!current()) return false
      error.value = ''
      try {
        const list = await send(uid, request)
        if (!current()) return false
        if (list.uid !== uid || list.version !== 1) throw new Error('关注列表账号或版本不匹配')
        authors.value = list.authors
        ready.value = true
        return true
      } catch (e) {
        if (current()) error.value = e instanceof Error ? e.message : String(e)
        return false
      } finally {
        if (current()) pending.value--
      }
    })
    queue = job.then(() => {})
    return job
  }

  const refresh = () => enqueue({ action: 'list' })
  watch(currentUid, uid => {
    generation++
    queue = Promise.resolve()
    authors.value = []
    pending.value = 0
    ready.value = false
    error.value = ''
    if (uid) void refresh()
  }, { immediate: true, flush: 'sync' })

  function isFollowing(name: string) {
    return names.value.has(normalizeAuthorName(name))
  }
  function choices(source: string | string[]) {
    return splitAuthorNames(source).map(name => ({ name, following: isFollowing(name) }))
  }
  function setFollowing(name: string, following: boolean) {
    const single = normalizeAuthorName(name)
    if (!single || /[,/]/.test(single)) {
      error.value = '请选择一位有效的作者'
      return Promise.resolve(false)
    }
    return enqueue({ action: 'set', name: single, following })
  }

  return {
    authors: readonly(authors), ready: readonly(ready), error: readonly(error),
    busy: computed(() => pending.value > 0), refresh, choices, isFollowing, setFollowing,
  }
}
