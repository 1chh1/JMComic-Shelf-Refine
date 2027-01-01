import { invoke } from '@tauri-apps/api/core'
import { defineStore } from 'pinia'
import { useStore } from '../store.ts'
import { createAuthorFollowing } from './authorFollowing.ts'

// Both shells create this lazily when a follow surface is first opened.
export const useAuthorFollowing = defineStore('author-following', () => {
  const store = useStore()
  return createAuthorFollowing(
    () => store.userProfile?.uid,
    (uid, request) => invoke('author_following', { uid, request }),
  )
})
