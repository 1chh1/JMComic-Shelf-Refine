import { shallowReactive } from 'vue'

// Preserve existing keys and payloads. A malformed item affects only its own book.
export function storedRecords<T>(prefix: string, normalize: (raw: unknown, id: number) => T | undefined) {
  const items = shallowReactive<Record<string, T>>({})
  function read(key: string) {
    if (!key.startsWith(prefix)) return
    const id = Number(key.slice(prefix.length))
    if (!Number.isSafeInteger(id) || id <= 0 || key !== prefix + id) return
    try {
      const raw: unknown = JSON.parse(localStorage.getItem(key) ?? 'null')
      const entry = raw === null || Array.isArray(raw) ? undefined : normalize(raw, id)
      if (entry === undefined) delete items[id]
      else items[id] = entry
    } catch {
      // Keep the last good in-memory value. Never rewrite a damaged record on load.
    }
  }
  function clearMemory() {
    for (const id of Object.keys(items)) delete items[id]
  }
  function load() {
    try {
      const keys = Object.keys(localStorage).filter(key => key.startsWith(prefix))
      clearMemory()
      for (const key of keys) read(key)
    } catch { /* storage unavailable */ }
  }
  function sync(event: StorageEvent) {
    if (event.storageArea && event.storageArea !== localStorage) return
    if (event.key === null) clearMemory()
    else read(event.key)
  }
  load()
  window.addEventListener('storage', sync)
  if (import.meta.hot) import.meta.hot.dispose(() => window.removeEventListener('storage', sync))
  return { items, load }
}
