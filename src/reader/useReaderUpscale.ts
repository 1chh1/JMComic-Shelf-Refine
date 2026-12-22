import { invoke } from '@tauri-apps/api/core'
import { computed, onBeforeUnmount, ref, shallowReactive, watch, type Ref } from 'vue'

const PREFERENCE_KEY = 'jm-shelf.reader-upscale'
const MAX_CACHED_PAGES = 4
const CACHE_BYTES = 32 * 1024 * 1024

interface Page {
  token: number
  index: number
}

function pageKey({ token, index }: Page) {
  return `${token}/${index}`
}

export function useReaderUpscale(page: Readonly<Ref<Page | undefined>>) {
  const available = ref(false)
  const enabled = ref(localStorage.getItem(PREFERENCE_KEY) === 'on')
  const pages = shallowReactive(new Map<string, { url: string; bytes: number }>())
  const pending = ref<string>()
  const failed = ref<string>()
  const activeKey = computed(() => {
    if (available.value && enabled.value && page.value !== undefined) return pageKey(page.value)
  })
  const working = computed(() => activeKey.value !== undefined && pending.value === activeKey.value)
  const fallback = computed(() => activeKey.value !== undefined && failed.value === activeKey.value)
  let timer: number | undefined
  let disposed = false
  let cachedBytes = 0

  void invoke<boolean>('reader_upscale_available')
    .then((hasEngine) => {
      if (!disposed) available.value = hasEngine
    })
    .catch(() => {})

  function evict(key: string) {
    const entry = pages.get(key)
    if (entry === undefined) return
    URL.revokeObjectURL(entry.url)
    cachedBytes -= entry.bytes
    pages.delete(key)
  }

  function schedule() {
    window.clearTimeout(timer)
    const key = activeKey.value
    const target = page.value
    if (
      disposed ||
      key === undefined ||
      target === undefined ||
      pending.value !== undefined ||
      failed.value === key ||
      pages.has(key)
    )
      return

    // 只处理停留的页。一次任务结束后再看滚动到了哪一页。
    timer = window.setTimeout(() => {
      void enhance(key, target)
    }, 180)
  }

  async function enhance(key: string, target: Page) {
    pending.value = key
    try {
      const data = await invoke<ArrayBuffer>('upscale_reader_page', { token: target.token, index: target.index })
      if (disposed || activeKey.value !== key) return
      const blob = new Blob([data], { type: 'image/png' })
      const url = URL.createObjectURL(blob)
      try {
        const preview = new Image()
        preview.src = url
        await preview.decode()
        if (disposed || activeKey.value !== key) return
        pages.set(key, { url, bytes: blob.size })
      } finally {
        if (!pages.has(key)) URL.revokeObjectURL(url)
      }
      cachedBytes += blob.size
      while (pages.size > 1 && (pages.size > MAX_CACHED_PAGES || cachedBytes > CACHE_BYTES)) {
        const oldest = pages.keys().next().value
        if (oldest !== undefined) evict(oldest)
      }
    } catch {
      if (!disposed && activeKey.value === key) failed.value = key
    } finally {
      pending.value = undefined
      schedule()
    }
  }

  watch(activeKey, () => {
    failed.value = undefined
    schedule()
  })

  function toggle() {
    enabled.value = !enabled.value
    localStorage.setItem(PREFERENCE_KEY, enabled.value ? 'on' : 'off')
  }

  function urlFor(token: number | undefined, index: number): string | undefined {
    if (!enabled.value || token === undefined) return undefined
    return pages.get(pageKey({ token, index }))?.url
  }

  function useOriginal(token: number | undefined, index: number): boolean {
    if (token === undefined) return false
    const key = pageKey({ token, index })
    if (!pages.has(key)) return false
    if (activeKey.value === key) failed.value = key
    evict(key)
    return true
  }

  onBeforeUnmount(() => {
    disposed = true
    window.clearTimeout(timer)
    for (const key of pages.keys()) evict(key)
  })

  return { available, enabled, working, fallback, toggle, urlFor, useOriginal }
}
