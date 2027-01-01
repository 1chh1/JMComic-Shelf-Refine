import { t } from '../i18n'
import { fold, unique } from './tagLibrary.ts'

export const count = (value: string) => Array.from(value).length
export function compose(keyword: string, positive: string[], negative: string[]) {
  const include = [...positive]
  const base = keyword.trim() || include.shift() || ''
  return [base, ...include.map((v) => '+' + v), ...negative.map((v) => '-' + v)].filter(Boolean).join(' ')
}

// Keep implicit exclusions out of history and editable input.
export function planSearch(input: string, blocked: string[], ignore = false) {
  const raw = input.trim()
  const direct = /^(?:jm)?\d+$/i.test(raw)
  const words = raw.split(/\s+/)
  const excluded = new Set(words.filter((w) => w.startsWith('-')).map((w) => fold(w.slice(1))))
  const included = new Set(words.filter((w) => !w.startsWith('-')).map((w) => fold(w.replace(/^\+/, ''))))
  const extra = ignore || direct ? [] : unique(blocked).filter((w) => !excluded.has(fold(w)))
  const query = compose(raw, [], extra)
  const size = count(query)
  let error = ''
  if (!raw || !included.size || included.has('')) error = t('advanced.need')
  else if (extra.some((w) => included.has(fold(w)))) error = t('advanced.clashes')
  else if ([...excluded].some((v) => included.has(v))) error = t('advanced.duplicate')
  else if (size > 40) error = t('advanced.length')
  return { raw, query, size, error }
}
