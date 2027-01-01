import { onScopeDispose, ref, watch } from 'vue'

type Mode = 'merge' | 'replace'
type Request = { action: 'export' } | { action: 'preview'; mode: Mode }
  | { action: 'cancel'; token: string }
  | { action: 'confirm'; token: string; mode: Mode; acknowledged: boolean }
interface Preview {
  token: string
  mode: Mode
  count: number
  duplicates: number
  existing: number
  added: number
  overlap: number
  removed: number
  total: number
}
type Send = (uid: string, request: Request) => Promise<Preview | { total: number } | null>

export function createAuthorTransfer(uid: () => string | undefined, send: Send, refresh: () => Promise<boolean>) {
  const preview = ref<Preview>()
  const busy = ref(false)
  const warning = ref(false)
  const error = ref('')
  const result = ref<{ action: 'export' | 'confirm'; total: number }>()
  let generation = 0
  function discard(owner: string | undefined, token?: string) {
    if (owner && token) void send(owner, { action: 'cancel', token }).catch(() => {})
  }
  function reset(owner = uid()) {
    generation++
    discard(owner, preview.value?.token)
    preview.value = undefined
    warning.value = busy.value = false
    result.value = undefined
    error.value = ''
  }
  watch(uid, (_, old) => reset(old), { flush: 'sync' })
  onScopeDispose(() => reset())

  async function perform(request: Exclude<Request, { action: 'cancel' }>) {
    const owner = uid()
    if (!owner || busy.value) return
    const run = generation
    busy.value = true
    result.value = undefined
    error.value = ''
    try {
      const response = await send(owner, request)
      if (!response) return
      if ('token' in response) {
        if (run !== generation) discard(owner, response.token)
        else preview.value = response
        return
      }
      if (request.action === 'confirm' && uid() === owner) {
        // Commit may have completed after the user closed the settings panel.
        const ok = await refresh()
        if (!ok && run === generation) error.value = '导入已保存，但本地显示未刷新，请重新打开关注列表。'
      }
      if (run === generation && request.action !== 'preview') {
        result.value = { action: request.action, total: response.total }
      }
    } catch (e) {
      if (run === generation) error.value = e instanceof Error ? e.message : String(e)
    } finally {
      if (run === generation) {
        busy.value = false
        if (request.action === 'confirm') {
          preview.value = undefined
          warning.value = false
        }
      }
    }
  }

  function start(mode: Mode | 'export') {
    if (preview.value || busy.value) return
    return perform(mode === 'export' ? { action: 'export' } : { action: 'preview', mode })
  }
  function confirm() {
    if (!preview.value || busy.value) return
    const { token, mode } = preview.value
    if (mode === 'replace' && !warning.value) {
      warning.value = true
      return
    }
    return perform({ action: 'confirm', token, mode, acknowledged: warning.value })
  }
  return { preview, warning, busy, error, result, start, confirm, cancel: () => reset() }
}
