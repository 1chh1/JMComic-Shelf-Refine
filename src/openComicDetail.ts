import { commands } from './bindings.ts'
import { showError } from './errors.ts'
import { useStore } from './store.ts'

/// 详情请求与来源页面分离，关闭后忽略迟到的响应。
/// 只传 id/名字/作者就切页签会让详情页缺章节和标签——所有入口都必须走这里。
/// 失败在这里统一弹一次通知：调用方只关心成功后的事，不用各自处理错误。
export async function openComicDetail(comicId: number): Promise<boolean> {
  const store = useStore()
  const current = store.beginComicDetail(comicId)
  // 离线时本地库存已经握着完整详情，直接打开，别先等一个必然超时的请求
  const local = store.downloadedComics.find((comic) => comic.id === comicId)
  if (!navigator.onLine && local !== undefined && (local.chapterInfos?.length ?? 0) > 0) {
    store.pickComic(local)
    return true
  }
  const result = await commands.getComic(comicId).catch(() => undefined)
  if (!current()) return false
  if (!result || result.status === 'error' || result.data.id !== comicId) {
    if (store.detailRequest) store.detailRequest.failed = true
    if (result?.status === 'error') showError(result.error)
    return false
  }
  store.pickComic(result.data)
  return true
}
