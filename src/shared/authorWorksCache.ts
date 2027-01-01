import type { Cache, Catalogue } from './authorWorks.ts'

// Disposable WebView cache only. No API credentials, login data or portable lists.
export function createWorksCache(): Cache {
  let connection: Promise<IDBDatabase> | undefined
  function open() {
    if (!connection) {
      connection = new Promise<IDBDatabase>((resolve, reject) => {
        const request = indexedDB.open('refine.author-works', 1)
        request.onupgradeneeded = () => request.result.createObjectStore('catalogues')
        request.onerror = () => reject(request.error)
        request.onsuccess = () => {
          const db = request.result
          db.onversionchange = () => { db.close(); connection = undefined }
          resolve(db)
        }
      })
    }
    return connection
  }
  return {
    async read(uid, author) {
      const db = await open()
      return new Promise<Catalogue | undefined>((resolve, reject) => {
        const request = db.transaction('catalogues').objectStore('catalogues').get([uid, author.name])
        request.onerror = () => reject(request.error)
        request.onsuccess = () => {
          const c: Catalogue | undefined = request.result
          resolve(c && c.uid === uid && c.name === author.name && c.followedAt === author.followedAt &&
            Number.isSafeInteger(c.revision) && c.records && c.pages ? c : undefined)
        }
      })
    },
    async write(value) {
      const db = await open()
      return new Promise<void>((resolve, reject) => {
        const tx = db.transaction('catalogues', 'readwrite')
        tx.oncomplete = () => resolve()
        tx.onabort = () => reject(tx.error ?? new Error('作品缓存已变化，请重新读取'))
        const store = tx.objectStore('catalogues')
        const key = [value.uid, value.name]
        const read = store.get(key)
        read.onsuccess = () => {
          const previous: Catalogue | undefined = read.result
          if (previous && previous.followedAt === value.followedAt && previous.revision >= value.revision) {
            tx.abort()
          } else store.put(value, key)
        }
      })
    },
  }
}
