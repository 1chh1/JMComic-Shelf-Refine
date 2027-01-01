import { invoke } from '@tauri-apps/api/core'
import { errorName } from '../ai/transport'
import { documents, embedding, preferences, type Spec } from '../ai/vectors'
import { library, type Book } from '../ai/search'
import { archive, revision, refreshLibrary } from './library'
import { shallowRef } from 'vue'

export const modelOperations = shallowRef(0)
export const keysReset = shallowRef(0)
const errors:Record<string,string>={
  archive:'无法读取本机收藏总览，请重试',traits:'偏好已变化，请核对后重新提问',
  catalogFailed:'站内连接失败',empty:'没有匹配的作品',contextChanged:'上轮书目已变化，请新建对话',
  network:'连接失败，请检查网络和服务地址', auth:'密钥失效或无权限', rate:'请求过多，请稍后重试',
  modelError:'请检查模型名和地址',timeout:'请求超时',vault:'安全存储不可用',noKey:'请先保存对应 API Key',
  key:'密钥格式无效',address:'请填写不含凭据、参数的 HTTPS 地址',busy:'服务忙，请稍后再试',
  missing:'尚无索引，请从桌面导入',large:'文件或响应过大',space:'写入失败，请检查剩余空间',
  index:'索引损坏或版本不支持',stale:'与当前总览无匹配，请重新导入',mismatch:'服务、模型或维度与索引不同',
  dimension:'返回维度不符',
  format:'模型未返回可用的结构化内容',options:'请检查模型、地址和维度',cancelled:'已停止'
}
export function message(e:unknown){
  const key=e instanceof Error?e.message:String(e)
  return errors[key]||errors[errorName(e)]||'操作失败'
}
export function indexCall<T>(op:string,spec:Spec=preferences.value,extra:Record<string,unknown>={}){
  return invoke<T>('mobile_index',{job:{op,spec,...extra}})
}
export const books=(uid='',scope='all')=>archive.value?library(archive.value,uid,scope):[]
type Header={spec:Spec;keys:string[];token:string}
export async function inspect(op:'inspect'|'pick',scope?:Book[]){
  if(!archive.value)await refreshLibrary()
  const version=revision.value
  const header=await indexCall<Header|null>(op)
  if(!header)return
  const {spec,token}=header
  try{
    const docs=await documents(scope??books(),{...preferences.value,...spec})
    const keys=header.keys.filter(k=>docs.has(k))
    if(!keys.length||version!==revision.value)throw Error('stale')
    return {spec,token,keys,version,total:header.keys.length}
  }catch(e){
    if(op==='pick')await indexCall('cancel',spec,{session:token}).catch(()=>{})
    throw e
  }
}

export async function vectorScores(text:string,sourceId:number|undefined,api:ReturnType<typeof embedding>,check:()=>void,scope:Book[]){
  const index=await inspect('inspect',scope)
  check()
  if(!index)throw Error('missing')
  const {keys,spec}=index
  const source=sourceId?keys.find(k=>k.startsWith(sourceId+':')):undefined
  if(sourceId&&!source)throw Error('stale')
  const vectors=source?undefined:(await api.embed([text])).vectors
  check()
  const hits=await indexCall<[string,number][]>(source?'similar':'query',spec,{keys,source,vectors})
  check()
  return new Map(hits.map(([key,score])=>[Number(key.split(':')[0]),score]))
}
