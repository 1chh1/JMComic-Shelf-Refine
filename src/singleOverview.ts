import { recordBookmark } from './bookmarks.ts'
import { computed, reactive } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useMessage } from 'naive-ui'
import type { FavoriteFolderRespData } from './bindings.ts'
import { useStore } from './store.ts'
import { useI18n } from './i18n.ts'

interface SyncResult {
  outcome: 'added' | 'imported' | 'already' | 'notFavorite' | 'localFailed'
  hidden: boolean
  cover: boolean
}

// One pending action per account and book, including the card shortcut and star menu.
const pending = reactive(new Set<string>())

export function useOverviewSync(id: () => number) {
  const store = useStore()
  const { t } = useI18n()
  const message = useMessage()
  const key = computed(() => (store.userProfile?.uid ?? 'reader') + '/' + id())
  const syncing = computed(() => pending.has(key.value))
  async function syncOne(action: 'sync' | 'add', folder?: FavoriteFolderRespData) {
    const accountUid = store.userProfile?.uid
    const comicId = id()
    if (!accountUid && getCurrentWindow().label !== 'reader') {
      message.warning(t('favoriteButton.needLogin'))
      return
    }
    if (syncing.value || !Number.isSafeInteger(comicId) || comicId < 1) return
    const task = key.value
    pending.add(task)
    try {
      const result = await invoke<SyncResult>('sync_overview_comic', {
        accountUid: accountUid ?? null,
        comicId,
        action,
        folder: folder ?? null,
      })
      if (store.userProfile?.uid !== accountUid) return
      recordBookmark(accountUid, comicId, result.outcome !== 'notFavorite', store.userProfile?.username)
      if (action === 'add' && result.outcome !== 'notFavorite') store.invalidateFavorites(accountUid)
      const text = t('singleSync.' + result.outcome)
      if (result.outcome === 'notFavorite' || result.outcome === 'localFailed') {
        message.warning(text)
      } else {
        const parts = [text]
        if (result.hidden) parts.push(t('singleSync.hidden'))
        if (!result.cover) parts.push(t('singleSync.coverMissing'))
        const notice = parts.join(' · ')
        if (result.outcome === 'already' || result.hidden || !result.cover) message.info(notice)
        else message.success(notice)
      }
      if (id() === comicId) return result.outcome
    } catch (e) {
      message.error(String(e))
    } finally {
      pending.delete(task)
    }
  }
  return { syncing, syncOne }
}
