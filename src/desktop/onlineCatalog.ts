import { commands, type Comic } from '../bindings'
import type { Catalog, Work } from '../ai/online'
import type { Snapshot } from '../ai/search'
import { invoke } from '@tauri-apps/api/core'

// Reuse the normal read commands without touching SearchPane's state, history or filters.
function detail(comic: Comic): Work {
  return {
    id:comic.id, title:comic.name, author:comic.author.join('、'), category:'',
    tags:comic.tags ?? [], favorite:comic.is_favorite, summary:comic.description || '',
  }
}
export const onlineCatalog: Catalog = {
  async find(term, sort, year, month) {
    const result = await commands.search(term, 1, sort, year, month)
    if (result.status === 'error') throw Error('catalogFailed')
    if ('Comic' in result.data) return [detail(result.data.Comic)]
    return result.data.SearchResult.content.map(row=>({
      id:row.id,title:row.name,author:row.author,tags:row.tags || [],favorite:row.isFavorite,
      category:[row.category?.title,row.categorySub?.title].filter(Boolean).join(' · '),
    }))
  },
  async detail(id) {
    const result = await commands.getComic(id)
    if (result.status==='error' || result.data.id!==id) throw Error('catalogFailed')
    return detail(result.data)
  },
}

export async function knownFavorites(uid?:string) {
  const archive = await invoke<Snapshot>('get_favorites_overview')
  const ids = new Set<number>()
  // Hidden records are still favorites. Tags alone don't prove membership.
  for (const [id,book] of Object.entries(archive.comics)) {
    if (Object.values(book.sources).some(source=>source.favorite?.confirmed)) ids.add(Number(id))
  }
  if (uid) {
    const records = await invoke<Record<string,{ids:number[]}>>('get_bookmark_sources',{accountUid:uid}).catch(()=>({}))
    for (const record of Object.values(records) as {ids:number[]}[]) for (const id of record.ids) ids.add(id)
  }
  return ids
}
