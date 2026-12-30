import { shallowRef } from 'vue'

export const presets = [
  ['DeepSeek', 'https://api.deepseek.com', 'deepseek-flash'],
  ['通义千问 · 百炼', 'https://dashscope.aliyuncs.com/compatible-mode/v1', 'qwen-plus'],
  ['智谱 GLM', 'https://open.bigmodel.cn/api/paas/v4', 'glm-5.4'],
  ['Kimi', 'https://api.moonshot.cn/v1', 'kimi-k3.1-pro'],
  ['豆包 · 火山方舟', 'https://ark.cn-beijing.volces.com/api/v3', ''],
  ['硅基流动', 'https://api.siliconflow.cn/v1', ''],
  ['Custom', '', ''],
] as const
export type Profile = { base: string; model: string }
export type Config = {
  enabled: boolean; provider: number; profiles: Profile[]
  timeout: number; maxTokens: number; limit: number
  alias: boolean; tags: boolean; notes: boolean
}
const storageKey = 'refine.ai.preferences.v1'
const clamp = (value: number | undefined, low: number, high: number, fallback: number) =>
  Number.isInteger(value) ? Math.min(high, Math.max(low, value!)) : fallback
// Only these fields are serializable. Secrets live in the platform adapter.
export function clean(raw: Partial<Config>): Config {
  return {
    enabled: raw.enabled === true, provider: clamp(raw.provider, 0, presets.length - 1, 0),
    profiles: presets.map(([, base, model], i) => {
      const entry = raw.profiles?.[i]
      return { base: base || (typeof entry?.base === 'string' ? entry.base.trim() : ''),
        model: typeof entry?.model === 'string' ? entry.model.trim() : model }
    }),
    timeout: clamp(raw.timeout,10,180,60), maxTokens: clamp(raw.maxTokens,128,8192,2048),
    limit: clamp(raw.limit,5,60,30), alias: raw.alias === true, tags: raw.tags === true, notes: raw.notes === true,
  }
}
function read(): Config {
  try { return clean(JSON.parse(localStorage.getItem(storageKey) || '{}')) } catch { return clean({}) }
}
export const settings = shallowRef(read())
export function save(raw: Config) {
  const next = clean(raw)
  // An endpoint is public metadata. Never persist query strings or embedded credentials.
  for (const { base } of next.profiles) {
    if (!base) continue
    let url: URL
    try { url = new URL(base) } catch { throw Error('address') }
    if (url.protocol !== 'https:' || url.username || url.password || url.search || url.hash) throw Error('address')
  }
  localStorage.setItem(storageKey, JSON.stringify(next))
  settings.value = next
}
