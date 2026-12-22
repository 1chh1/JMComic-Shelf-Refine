import { invoke } from '@tauri-apps/api/core'
import { onBeforeUnmount, onMounted, watch } from 'vue'
import type { FavoritesIndexComic } from '../bindings.ts'
import { PROTOCOL_BASE } from '../reader/protocol.ts'

export type Book = FavoritesIndexComic
export interface Origin {
  comicId: number
  comicTitle: string
  chapterId: number
  chapterTitle: string
  chapterIndex: number
  pageIndex: number
}
export interface Photo extends Origin {
  id: string
  width: number
  height: number
  ext: string
  createdAt: number
  cropOf: string | null
  owners: string[]
}
export interface Rect { x: number; y: number; width: number; height: number }
export type ExportSource = 'temp' | 'group' | 'favorites' | 'tags'
export function galleryUrl(item: Photo, thumb = false) {
  return PROTOCOL_BASE + '/gallery/' + (thumb ? 'thumb/' + item.id + '.jpg' : item.id + '.' + item.ext)
}
function run<T>(kind: string, args: Record<string, unknown> = {}) {
  return invoke<T>('local_shelf', { action: { kind, ...args } })
}
export const shelf = {
  books: () => run<Book[]>('books'),
  add: (book: Book) => run<number>('add', { book }),
  remove: (ids: number[]) => run<number>('remove', { ids }),
  preview: () => run<{ total: number; groups: boolean; comics: Book[] } | null>('preview'),
  merge: (comics: Book[]) => run<number>('merge', { comics }),
  export: (source: ExportSource) => run<boolean | null>('export', { source }),
  gallery: () => run<Photo[]>('gallery'),
  collect: (page: Origin & { token: number }) => run<{ item: Photo; replaced: boolean }>('collect', { page }),
  savePage: (page: Origin & { token: number }) => run<boolean | null>('savePage', { page }),
  cropPage: (page: Origin & { token: number }, rect: Rect) => run<{ item: Photo }>('cropPage', { page, ...rect }),
  saveImage: (id: string) => run<boolean | null>('saveImage', { id }),
  deleteImage: (id: string) => run<boolean>('deleteImage', { id }),
  crop: (id: string, rect: Rect) => run<{ item: Photo }>('crop', { id, ...rect }),
  exportGallery: () => run<boolean | null>('exportGallery'),
  importGallery: (folder: boolean) => run<{ added: number; total: number } | null>('importGallery', { folder }),
}

// Refresh on return from another profile or the detached reader, without polling.
export function useLibraryRefresh(active: () => boolean, refresh: () => void) {
  const update = () => { if (active()) refresh() }
  watch(active, update, { immediate: true })
  onMounted(() => window.addEventListener('focus', update))
  onBeforeUnmount(() => window.removeEventListener('focus', update))
}
