import { computed, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { Snapshot } from '../ai/search'

export type Source = {favorite: {confirmed:boolean; rank:number|null; folders:number[]} | null; customTags:string[]}
export type Account = {username:string; limited:boolean; syncedAt:number; folders:Record<string,string>;customTags:string[]}
export type Book = {title:string; author:string; tags:string[]|null;customTags:string[]; sources:Record<string,Source>}
type Archive = Omit<Snapshot,'accounts'|'comics'> & {
  accounts:Record<string,Account>;comics:Record<string,Book>
  changes?:Record<string,Record<string,{at:number;present:boolean}>>
}
export type Preview = { replace?:boolean; token:string;accounts:number;books:number;added:number;overlap:number;removed:number;total:number;limited:number;hidden:number }
type File = {revision:string;archive:Archive}
const file=shallowRef<File>()
export const archive=computed(()=>file.value?.archive)
export const revision=computed(()=>file.value?.revision||'')
export const temporaryActive=ref(false)
export const followingActive=ref(false)
export const overviewActive=ref(false)
try{overviewActive.value=localStorage.getItem('view:mobileShelf')==='overview'}catch{/* session only */}
watch(overviewActive,value=>{try{localStorage.setItem('view:mobileShelf',value?'overview':'current')}catch{/* session only */}})
export const jumpToBook=ref<number>()
export const busy=ref(false)
export const fault=ref('')
export const preview=shallowRef<Preview>()
export function owner(uid:string){
  const name=archive.value?.accounts[uid]?.username
  return name && name!==uid?name+' · '+uid:'UID '+uid
}
function call<T>(action:unknown){return invoke<T>('mobile_library',{action})}
export async function write(action:unknown){
  if(busy.value)throw Error('正在处理档案，请稍候')
  busy.value=true
  ticket++
  try{
    const next=await call<File>(action)
    if(!next?.archive?.accounts||!next.archive.comics)throw Error('读取档案失败')
    file.value=next
    fault.value=''
  } finally {busy.value=false}
}
let ticket=0
export async function refreshLibrary(){
  const request=++ticket
  try{
    const result=await call<File>({kind:'load'})
    if(request===ticket && !busy.value && result?.archive?.comics){file.value=result;fault.value=''}
  }catch(e){if(request===ticket)fault.value=String(e)}
}
export const rebuilt=ref(0)
export async function pick(replace=false){
  if(busy.value||preview.value)return
  busy.value=true
  try{
    const result=await call<Preview|null>({kind:replace?'pickReplacement':'pick'})
    preview.value=result?{...result,replace}:undefined
  }
  finally{busy.value=false}
}
export async function confirm(){
  const p=preview.value
  if(!p||busy.value)return
  ticket++
  try{
    await write({kind:p.replace?'replace':'confirm',token:p.token})
    if(p.replace){jumpToBook.value=undefined;rebuilt.value++}
    overviewActive.value=true
  }
  finally{preview.value=undefined}
}
export function cancel(){
  const p=preview.value
  if(!p||busy.value)return
  preview.value=undefined
  void call({kind:'cancel',token:p.token}).catch(()=>{})
}
export const normalized=(s:string)=>s.trim().toLowerCase()
export function uniqueTags(tags:string[]){
  const names=new Map<string,string>()
  for(const s of tags)if(!names.has(normalized(s)))names.set(normalized(s),s.trim())
  return [...names.values()]
}
