import { defineStore } from 'pinia'
import { invoke } from '@tauri-apps/api/core'
import { useStore } from '../store.ts'
import { useAuthorFollowing } from './useAuthorFollowing.ts'
import { createWorksCache } from './authorWorksCache.ts'
import { createWorksStore } from './authorWorksStore.ts'

export const useAuthorWorks = defineStore('author-works', () => {
  const store = useStore()
  const following = useAuthorFollowing()
  return createWorksStore(() => store.userProfile?.uid, () => following.authors, {
    page: (uid, author, page) => invoke('author_works', { uid, ...author, request: { action: 'page', page } }),
    detail: (uid, author, id) => invoke('author_works', { uid, ...author, request: { action: 'detail', id } }),
  }, createWorksCache())
})
