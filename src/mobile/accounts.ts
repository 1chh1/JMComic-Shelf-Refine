import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { GetUserProfileRespData } from '../bindings'
import { useStore } from '../store'
import { markAuthReady } from '../errors'
import { clearFavoriteFolderCache } from '../favoriteFolders'
import { modelOperations, keysReset } from './models'
import { refreshLibrary } from './library'

type Account = { uid:string; name:string; count:number|null; expired:boolean; current:boolean }
type Result = { favorite:boolean; changed:boolean; count:number|null; localFailed:boolean; cacheFailed:boolean; verifiedOnly:boolean }
export const accounts = ref<Account[]>([])
export const expired = ref(false)
export const switching = ref(false)
export const restoring = ref(false)
export const authAttempt = ref(0)
export const epoch = ref(0)
export const writing = ref(false)
let ticket = 0
const call = <T>(action:unknown) => invoke<T>('mobile_accounts',{action})

export type Recovery = 'resetSessions' | 'resetModels'
export async function recover(kind:Recovery){
  if(switching.value||writing.value||modelOperations.value)throw Error('请等待账号、收藏或模型操作完成')
  const sessions=kind==='resetSessions'
  const store=useStore()
  if(sessions){switching.value=true;ticket++}
  modelOperations.value++
  try{
    const result=await call<{incomplete?:boolean}|null>({kind})
    if(!sessions)return
    ticket++
    accounts.value=[]
    clearFavoriteFolderCache()
    store.favoriteChange=undefined
    expired.value=false
    store.userProfile=undefined
    epoch.value++
    if(result?.incomplete)throw Error('已退出，登录会话清理可能未完成，请重试')
  } finally {
    modelOperations.value--
    if(sessions)switching.value=false
    else keysReset.value++
  }
}

export async function listAccounts(uid?:string) {
  const request = ++ticket
  const rows = await call<Account[]>(uid ? {kind:'refresh',uid} : {kind:'list'})
  if(request !== ticket) return
  accounts.value = rows
  const profile = useStore().userProfile
  const count = rows.find(row=>row.uid===profile?.uid)?.count
  if(profile && count!=null) profile.album_favorites=count
  if(uid && profile?.uid===uid)expired.value=false
}

type Auth = {kind:'restore';uid?:string} | {kind:'login';username:string;password:string} | {kind:'switch'|'forget';uid:string}
export async function changeAccount(action:Auth) {
  if(switching.value || writing.value) throw Error('请等待当前操作完成')
  const store=useStore()
  switching.value=true
  restoring.value=action.kind==='restore' && !action.uid
  authAttempt.value=action.kind==='restore'||action.kind==='login'?1:0
  try {
    let next:GetUserProfileRespData|undefined
    if(action.kind==='forget') {
      accounts.value=await call<Account[]>(action)
      ticket++
      if(action.uid!==store.userProfile?.uid)return
    } else {
      next=await call<GetUserProfileRespData>(action)
      if(action.kind==='restore' && action.uid && next?.uid!==action.uid)throw Error('无法核实上次登录的账号')
      if(!next)return
      markAuthReady()
    }
    clearFavoriteFolderCache()
    store.favoriteChange=undefined
    expired.value=false
    store.userProfile=next
    epoch.value++
    if(next) void listAccounts().catch(()=>{accounts.value=[]})
  } catch(e) {
    if(action.kind==='restore') void listAccounts().catch(()=>{})
    throw e
  } finally {
    authAttempt.value=0
    restoring.value=false
    switching.value=false
  }
}

export async function setFavorite(uid:string,id:number,desired:boolean,cross=false){
  if(switching.value || writing.value)throw Error('请等待当前操作完成')
  const store=useStore(), current=store.userProfile?.uid
  writing.value=true
  try {
    const result=await call<Result>({kind:'favorite',uid,id,desired,cross,current:current??null})
    ticket++
    const row=accounts.value.find(a=>a.uid===uid)
    if(row)row.count=result.count
    if(store.userProfile?.uid===uid){
      store.userProfile.album_favorites=result.count??-1
      store.invalidateFavorites(uid,result.favorite?undefined:id)
    } else await refreshLibrary()
    return result
  } finally {writing.value=false}
}

export function warning(r:Result){
  const state=r.favorite?'已收藏':'未收藏'
  if(r.localFailed)return '服务器'+state+'，本机总览更新失败，请核对档案，勿重复切换'
  if(r.cacheFailed)return '服务器'+state+'，账号缓存保存失败，请刷新数量'
  if(r.verifiedOnly)return '仅核实上次操作，服务器状态为'+state
  return ''
}
