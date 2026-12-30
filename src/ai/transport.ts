// Platform boundary: Android can supply its own credential store and request adapter.
import { invoke } from '@tauri-apps/api/core'
import type { Config } from './config'

export type Completion = { text: string; tokens: number | null }
export type Ask = (system: string, input: string) => Promise<Completion>
export const credential = (base: string, key?: string) => invoke<boolean>('ai_key', { base, key: key ?? null })
export function transport(config: Config) {
  const { base, model } = config.profiles[config.provider]!
  const id = crypto.randomUUID()
  let stopped = false
  async function request<T>(kind: string, system = '', input = '') {
    if (stopped) throw Error('cancelled')
    const result = await invoke<T>('ai_request', { request: {
      id, base, model, timeout: config.timeout, maxTokens: config.maxTokens, kind, system, input,
    } })
    if (stopped) throw Error('cancelled')
    return result
  }
  return {
    ask: (system: string, input: string) => request<Completion>('chat', system, input),
    models: async () => (await request<{ models: string[] }>('models')).models,
    cancel() {
      stopped = true
      void invoke('ai_cancel', { id }).catch(() => {})
    },
  }
}
export function errorName(error: unknown) {
  const code = error instanceof Error ? error.message : String(error)
  if (['http401','http403'].includes(code)) return 'auth'
  if (code === 'http429') return 'rate'
  if (['http400','http404','http422','params'].includes(code)) return 'modelError'
  return ['vault','key','address','noKey','timeout','busy','cancelled','large','format','empty'].includes(code) ? code : 'network'
}
