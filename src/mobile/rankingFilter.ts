import { ref, watch } from 'vue'
import type { ComicInSearch } from '../bindings'

const key = 'mobile.ranking.hideHanman'
export const hideHanman = ref(false)
try { hideHanman.value = localStorage.getItem(key) === '1' } catch { /* session only */ }
watch(hideHanman, enabled => {
  try { localStorage.setItem(key, enabled ? '1' : '0') } catch { /* session only */ }
})

type Evidence = Partial<Pick<ComicInSearch, 'category' | 'categorySub' | 'tags'>>
const matches = (text?: string | null) => /^(?:韩漫|韓漫|hanman)$/i.test(text?.trim() ?? '')

function isHanman(item: Evidence) {
  return [item.category, item.categorySub].some(c => matches(c?.title) || matches(c?.id))
    || item.tags?.some(matches)
}

// Apply before merging recommendation sources. Weekly picks and explicit category browsing stay intact.
export function filterRanking<T extends Evidence>(items: T[], order: string, enabled: boolean, category = '0') {
  if (!enabled || category === 'hanman' || !['mr', 'mv_t', 'mv_w', 'mv_m'].includes(order)) return items
  return items.filter(item => !isHanman(item))
}
