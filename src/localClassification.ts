import { invoke } from '@tauri-apps/api/core'
import { shallowRef } from 'vue'
import { splitAuthorNames } from './authorNames.ts'

export interface ComicLabel {
  id: number
  title: string
  author: string
}

interface ClassifiedComic extends ComicLabel {
  tags: string[]
}

interface Classification {
  tags: string[]
  comics: ClassifiedComic[]
}

type Edit =
  | { kind: 'assign'; comic: ComicLabel; tags: string[]; newTags: string[] }
  | { kind: 'create' | 'delete'; name: string }
  | { kind: 'rename'; from: string; to: string }

function createClassificationScope(accountUid: string | null) {
  const classification = shallowRef<Classification>()
  const comicToClassify = shallowRef<ComicLabel>()
  const removedFavorites = shallowRef<number[]>([])
  let pendingRead: Promise<void> | undefined
  let pendingSync: Promise<void> | undefined
  let revision = 0

  async function loadClassification() {
    if (pendingRead === undefined) {
      const requestedRevision = revision
      const request = invoke<Classification>('get_local_classification', { accountUid })
        .then((data) => {
          if (requestedRevision === revision) classification.value = data
        })
        .finally(() => {
          if (pendingRead === request) pendingRead = undefined
        })
      pendingRead = request
    }
    await pendingRead
  }

  async function editClassification(edit: Edit) {
    const requestedRevision = revision
    const data = await invoke<Classification>('edit_local_classification', { accountUid, edit })
    if (requestedRevision === revision) {
      revision += 1
      classification.value = data
    } else {
      await reloadClassification()
    }
  }

  async function reloadClassification() {
    revision += 1
    pendingRead = undefined
    await loadClassification()
  }

  function checkFavorite(comicId: number) {
    return invoke<void>('check_local_classification_favorite', { accountUid, comicId })
  }

  function syncFavorites() {
    if (accountUid === null) return
    pendingSync ??= invoke<void>('sync_local_classification_favorites', { accountUid }).finally(() => {
      pendingSync = undefined
    })
    return pendingSync
  }

  function onFavoritesRemoved(comicIds: number[]) {
    removedFavorites.value = comicIds
    if (classification.value !== undefined || pendingRead !== undefined) {
      void reloadClassification().catch((error: unknown) => console.warn(error))
    }
  }

  return {
    accountUid,
    key: Symbol(),
    classification,
    comicToClassify,
    removedFavorites,
    loadClassification,
    editClassification,
    checkFavorite,
    syncFavorites,
    onFavoritesRemoved,
  }
}

export const classificationScope = shallowRef(createClassificationScope(null))

export function switchClassificationAccount(accountUid: string | null) {
  if (classificationScope.value.accountUid !== accountUid) {
    // 让旧账号的异步请求只回到原来的视图状态，并重新挂载分类页和编辑弹窗。
    classificationScope.value = createClassificationScope(accountUid)
  }
}

export function openClassificationEditor(id: number, title: string, author: string | string[]) {
  classificationScope.value.comicToClassify.value = { id, title, author: splitAuthorNames(author).join(' / ') }
}
