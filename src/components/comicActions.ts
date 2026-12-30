import { shallowRef } from 'vue'
import { commands, type Comic, type FavoriteFolderRespData } from '../bindings.ts'
import { useStore } from '../store.ts'
import { showError } from '../errors.ts'
import { useConfirmWholeComic } from '../confirmWholeComic.ts'
import { hideCoverPreviewNow } from './coverPreview.ts'

export interface ComicActionTarget {
  id: number
  title: string
  author: string
  favorite?: boolean
  folder?: FavoriteFolderRespData
  directory?: string
  local?: Comic
  editNote?: () => void
  select?: () => void
  selected?: boolean
}

export const contextTarget = shallowRef<(ComicActionTarget & { x: number; y: number })>()
export function openComicMenu(event: MouseEvent, target: ComicActionTarget) {
  if (!Number.isSafeInteger(target.id) || target.id <= 0) return
  event.preventDefault()
  event.stopPropagation()
  hideCoverPreviewNow()
  contextTarget.value = { ...target, x: event.clientX, y: event.clientY }
}

// Both the original buttons and the menu go through the same chapter confirmation.
export function useComicActions() {
  const store = useStore()
  const confirm = useConfirmWholeComic()
  function download(id: number) {
    void confirm(id, 'download', async () => {
      const result = await commands.downloadComic(id)
      if (result.status === 'error') showError(result.error)
      else store.showProgressesTab('uncompleted')
    })
  }
  function exportCbz(id: number) {
    void confirm(id, 'export', async () => {
      store.showProgressesTab('uncompleted')
      const result = await commands.exportCbzWithoutDownload([id])
      if (result.status === 'error') showError(result.error)
    })
  }
  async function openDir(path: string) {
    const result = await commands.showPathInFileManager(path)
    if (result.status === 'error') showError(result.error)
  }
  return { download, exportCbz, openDir }
}
