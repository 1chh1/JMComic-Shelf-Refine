import { invoke } from '@tauri-apps/api/core'
import { computed, onBeforeUnmount, ref, shallowReactive, watch, type Ref } from 'vue'

const PREFERENCE_KEY = 'jm-shelf.reader-upscale'
const MAX_CACHED_PAGES = 4
const CACHE_BYTES = 32 * 1024 * 1024

interface Page {
  token: number
  index: number
  count: number
}

export function useReaderUpscale(page: Readonly<Ref<Page | undefined>>, ready: (index: number) => boolean) {
  const available = ref(false)
  const enabled = ref(localStorage.getItem(PREFERENCE_KEY) === 'on')
  const active = computed(() => available.value && enabled.value ? page.value : undefined)
  const pages = shallowReactive(new Map<number, { url: string; bytes: number }>())
  const failed = shallowReactive(new Set<number>())
  const deferred = new Set<number>()
  const pending = ref<{ generation: number; index: number }>()
  let generation = 0
  let disposed = false
  let timer: number | undefined
  let cachedBytes = 0
  const working = computed(() => active.value !== undefined && pending.value?.generation === generation &&
    pending.value.index === active.value.index)
  const fallback = computed(() => active.value !== undefined && failed.has(active.value.index))

  void invoke<boolean>('reader_upscale_available')
    .then((hasEngine) => {
      if (!disposed) available.value = hasEngine
    })
    .catch(() => {})

  function evict(index: number) {
    const entry = pages.get(index)
    if (!entry) return
    pages.delete(index)
    cachedBytes -= entry.bytes
    URL.revokeObjectURL(entry.url)
  }

  function reset() {
    generation++
    window.clearTimeout(timer)
    timer = undefined
    failed.clear()
    deferred.clear()
    for (const index of pages.keys()) evict(index)
    // 已交给 Rust 的任务自然结束，保留 pending 防止重复排队。
  }

  function inWindow(index: number) {
    const current = active.value
    return current !== undefined && index >= current.index - 1 && index <= current.index + 2 && index < current.count
  }

  watch(() => active.value?.token, reset, { flush: 'sync' })
  watch(active, (current) => {
    if (!current) return
    for (const index of pages.keys()) if (!inWindow(index)) evict(index)
    for (const index of failed) if (!inWindow(index)) failed.delete(index)
    deferred.clear()
    // 快速翻页只保留最后一次停留，后续两页无需再次等待。
    window.clearTimeout(timer)
    timer = window.setTimeout(() => {
      timer = undefined
      pump()
    }, 180)
  })

  // 等待原图加载成功，滚动模式直接使用可见/懒加载图片的状态。
  const candidates = computed(() => {
    const current = active.value
    if (!current) return []
    return [current.index, current.index + 1, current.index + 2]
      .filter(index => index < current.count && ready(index))
  })
  watch(candidates, pump)

  function pump() {
    const current = active.value
    if (disposed || !current || timer !== undefined || pending.value) return
    if (!ready(current.index) && !pages.has(current.index)) return
    const index = candidates.value.find(i => !pages.has(i) && !failed.has(i) && !deferred.has(i))
    if (index !== undefined) void enhance(current.token, index, generation)
  }

  // 容量不足时优先保留当前、下一页、下下页、上一页。避免驱逐后反复推理。
  function reserve(index: number, bytes: number) {
    const current = active.value!.index
    if (bytes > CACHE_BYTES) {
      failed.add(index)
      return false
    }
    const order = [current, current + 1, current + 2, current - 1]
    const victims: number[] = []
    let total = cachedBytes + bytes
    for (const victim of order.slice(order.indexOf(index) + 1).reverse()) {
      if (pages.size - victims.length < MAX_CACHED_PAGES && total <= CACHE_BYTES) break
      const entry = pages.get(victim)
      if (!entry) continue
      victims.push(victim)
      total -= entry.bytes
    }
    // 新结果仍放不下时，保留原有缓存。
    if (total > CACHE_BYTES || pages.size - victims.length >= MAX_CACHED_PAGES) {
      deferred.add(index)
      return false
    }
    for (const victim of victims) {
      evict(victim)
      deferred.add(victim)
    }
    return true
  }

  async function enhance(token: number, index: number, run: number) {
    pending.value = { generation: run, index }
    const valid = () => !disposed && run === generation && inWindow(index)
    try {
      const data = await invoke<ArrayBuffer>('upscale_reader_page', { token, index })
      if (!valid()) return
      const blob = new Blob([data], { type: 'image/png' })
      const url = URL.createObjectURL(blob)
      try {
        const preview = new Image()
        preview.src = url
        await preview.decode()
        if (!valid() || !reserve(index, blob.size)) return
        pages.set(index, { url, bytes: blob.size })
        cachedBytes += blob.size
      } finally {
        if (pages.get(index)?.url !== url) URL.revokeObjectURL(url)
      }
    } catch {
      if (valid()) failed.add(index)
    } finally {
      pending.value = undefined
      pump()
    }
  }

  function toggle() {
    enabled.value = !enabled.value
    localStorage.setItem(PREFERENCE_KEY, enabled.value ? 'on' : 'off')
  }

  function urlFor(token: number | undefined, index: number): string | undefined {
    if (token === undefined || token !== active.value?.token) return undefined
    return pages.get(index)?.url
  }

  function useOriginal(token: number | undefined, index: number): boolean {
    if (!urlFor(token, index)) return false
    failed.add(index)
    evict(index)
    return true
  }

  onBeforeUnmount(() => {
    disposed = true
    reset()
  })

  return { available, enabled, working, fallback, toggle, urlFor, useOriginal }
}
