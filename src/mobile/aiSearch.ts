// Mobile orchestration only. The planners, prompts, candidate scoring, ranking,
// reference validation and merge order are the same functions used by AiPane.
import { onlineCatalog } from '../ai/catalog'
import { settings } from '../ai/config'
import { combine, contextualize, type Turn } from '../ai/discovery'
import { onlineSearch, type RemoteHit } from '../ai/online'
import { keywords, recommend, type Book, type Hit } from '../ai/search'
import { credential, transport } from '../ai/transport'
import { embedding, preferences } from '../ai/vectors'
import { locale } from '../i18n'
import { message, vectorScores } from './models'

interface Search {
  question: string
  previous: Turn[]
  traits: string[]
  items: Book[]
  known: Set<number>
  skip: number[]
  blocked: string[]
  excludeKnown: boolean
  local: boolean
  online: boolean
  cloud: boolean
  semantic: boolean
  similar?: number
  again: boolean
  check: () => void
  progress: (stage: string, terms?: string[]) => void
}

export function mobileSearch(o: Search) {
  const config = settings.value
  const api = transport(config)
  const vector = embedding(preferences.value)
  const traditional = locale.value === 'zh-TW'
  const { check, progress, items, question, previous } = o
  const ask = async (system: string, content: string) => {
    check()
    const result = await api.ask(system, content)
    check()
    return result
  }
  const cancel = () => { api.cancel(); vector.cancel() }

  async function run() {
    const notes: string[] = []
    let ai = o.cloud && !o.similar
    if (ai) {
      const visible = new Set(items.map(book => book.id))
      if (previous[previous.length - 1]?.localIds.some(id => !visible.has(id))) throw Error('contextChanged')
      const hasKey = await credential(config.profiles[config.provider]!.base)
      check()
      if (!hasKey) {
        if (previous.length || o.again) throw Error('noKey')
        ai = false
        notes.push(message(Error('noKey')) + '，改用普通检索')
      }
    }

    const prompt = contextualize(question, previous, o.traits)
    let scores: Map<number, number> | undefined
    if (items.length && (o.similar || (o.local && o.semantic))) {
      progress(o.similar ? '查找相似作品' : '查询向量索引')
      try {
        const text = [...previous.map(turn => turn.text), question].join('\n')
        scores = await vectorScores(text, o.similar, vector, check, items)
      } catch (e) {
        check()
        notes.push(message(e) + '，改用关键词')
      }
    }

    let own: Hit[] = [], remote: RemoteHit[] = []
    let limit = 20
    if (o.similar) {
      const byId = new Map(items.map(book => [book.id, book]))
      const origin = byId.get(o.similar)
      if (!origin) throw Error('contextChanged')
      for (const [id, similarity] of scores || []) {
        const book = byId.get(id)
        if (book && id !== origin.id) own.push({ book, similarity, reason: '', matched: [] })
        if (own.length === 20) break
      }
      if (!own.length) own = keywords(items.filter(b => b !== origin),
        [origin.author, ...origin.tags, ...origin.custom].join(' '))
    } else if (o.local && items.length) {
      if (!ai) own = keywords(items, question, scores)
      else {
        progress('规划本地检索')
        try {
          const result = await recommend(items, prompt, config, ask, n => {
            check()
            progress('重排本地候选 · ' + n + ' 本')
          }, traditional, scores)
          check()
          own = result.hits
          limit = result.limit
        } catch (e) {
          check()
          // Like AiPane, only independent local questions can fall back to keywords.
          if (!(e instanceof Error && e.message === 'empty')) {
            if (o.online) notes.push('本地检索失败：' + message(e))
            else if (previous.length) throw e
            else {
              notes.push(message(e) + '，以下仅为关键词匹配')
              own = keywords(items, question)
            }
          }
        }
      }
    }

    if (o.online && !o.similar) {
      check()
      progress(ai ? '规划站内检索' : '站内检索')
      try {
        const result = await onlineSearch({
          query: ai ? prompt : question, ask: ai ? ask : undefined, catalog: onlineCatalog,
          limit: config.limit, traditional, known: o.known, excludeKnown: o.excludeKnown,
          skip: new Set([...o.skip, ...own.map(hit => hit.book.id)]), blocked: o.blocked, check,
          progress(phase, n, words) {
            check()
            progress(phase === 'ranking' ? '重排站内候选 · ' + n + ' 本'
              : phase === 'details' ? '补充公开详情' : '站内检索', words)
          },
        })
        check()
        if (result.fallback) notes.push('重排失败，保留站内融合顺序，未经 AI 筛选')
        if (result.partial) notes.push('部分检索词查询失败')
        remote = result.hits
        limit = Math.min(limit, result.limit)
      } catch (e) {
        check()
        // Never forward the raw question to the site after a failed AI plan.
        if (!(e instanceof Error && e.message === 'empty')) {
          if (!own.length) throw e
          notes.push('站内检索失败：' + message(e))
        }
      }
    }
    check()
    const hits = combine(own, remote).slice(0, limit)
    return { hits, notes, ai }
  }
  return { cancel, run }
}
