import { invoke } from '@tauri-apps/api/core'
import { clean, presets } from '../ai/config'
import { errorName } from '../ai/transport'
import { documents, preferences, type Spec } from '../ai/vectors'
import { library } from '../ai/search'
import { archive, revision, refreshLibrary } from './library'
import { shallowRef } from 'vue'

const initial = {base:presets[1][1] as string,model:'qwen-plus'}
export const modelOperations = shallowRef(0)
export const keysReset = shallowRef(0)
export const chat = shallowRef(initial)
try {
  const {base,model}=JSON.parse(localStorage.getItem('mobile.chat') || '{}')
  if(base && model) chat.value={base,model}
} catch { /* defaults */ }
export function chatConfig(profile=chat.value) {
  return {...clean({}),profiles:[profile],provider:0,timeout:35,maxTokens:600}
}
const errors:Record<string,string>={
  network:'连接失败，请检查网络和服务地址', auth:'密钥失效或无权限', rate:'请求过多，请稍后重试',
  modelError:'检查服务地址和模型名',timeout:'请求超时',vault:'安全存储不可用',noKey:'请先保存对应 API Key',
  key:'密钥格式无效',address:'请填写不含凭据、参数的 HTTPS 地址',busy:'服务忙，请稍后再试',
  missing:'尚无索引，请从桌面导入',large:'文件或响应过大',space:'写入失败，请检查剩余空间',
  index:'索引损坏或版本不支持',stale:'与当前总览无匹配，请重新导入',mismatch:'服务、模型或维度与索引不同',
  dimension:'返回维度不符',format:'模型返回格式不符',options:'请检查模型、地址和维度',cancelled:'已停止'
}
export function message(e:unknown){
  const key=e instanceof Error?e.message:String(e)
  return errors[key]||errors[errorName(e)]||'操作失败'
}
export function indexCall<T>(op:string,spec:Spec=preferences.value,extra:Record<string,unknown>={}){
  return invoke<T>('mobile_index',{job:{op,spec,...extra}})
}
export const books=()=>archive.value?library(archive.value,'','all'):[]
type Header={spec:Spec;keys:string[];token:string}
export async function inspect(op:'inspect'|'pick'){
  if(!archive.value)await refreshLibrary()
  const version=revision.value
  const header=await indexCall<Header|null>(op)
  if(!header)return
  const {spec,token}=header
  try{
    const docs=await documents(books(),{...preferences.value,...spec})
    const keys=header.keys.filter(k=>docs.has(k))
    if(!keys.length||version!==revision.value)throw Error('stale')
    return {spec,token,keys,version,total:header.keys.length}
  }catch(e){
    if(op==='pick')await indexCall('cancel',spec,{session:token}).catch(()=>{})
    throw e
  }
}
