import { invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'
import type { Comic } from '../bindings.ts'

export interface LocalBook {
  comic: Comic
  bytes: number
  parts: { id: number; ready: boolean; partial: boolean; managed: boolean }[]
}
export const libraryRevision = ref(0)
type Inventory = { rows: LocalBook[]; skipped: number }
let cache: { revision: number; data: Promise<Inventory> } | undefined
export const resources = {
  list(force = false) {
    const revision = libraryRevision.value
    if (!force && cache?.revision === revision) return cache.data
    const data = invoke<Inventory>('mobile_resources', { action: { kind: 'list' } })
    cache = { revision, data }
    void data.catch(() => {
      if (cache?.data === data) cache = undefined
    })
    return data
  },
  queue: (comic: Comic, ids: number[]) => invoke<number>('mobile_resources', { action: { kind: 'queue', comic, ids } }),
  remove: (id: number, chapter?: number) =>
    invoke<boolean>('mobile_resources', { action: { kind: 'delete', id, chapter } }),
  failures: () => invoke<Record<number, string>>('mobile_resources', { action: { kind: 'failures' } }),
}

export async function saveToAlbum(url: string, name: string) {
  const bridge = (
    window as Window & { JMGallery?: { saveImage: (data: string, mime: string, name: string) => string } }
  ).JMGallery
  if (!bridge?.saveImage) throw Error('此设备不支持保存到系统相册')
  const response = await fetch(url)
  if (!response.ok) throw Error('无法读取原图')
  const blob = await response.blob()
  const data = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '')
    reader.onerror = () => reject(Error('读取失败'))
    reader.readAsDataURL(blob)
  })
  const mime = blob.type || 'image/jpeg'
  const ext = mime.split('/')[1]?.replace('jpeg', 'jpg') || 'jpg'
  const result = bridge.saveImage(data, mime, name + '.' + ext)
  if (result !== 'ok') throw Error('保存未完成，请检查系统相册权限与可用空间')
}
