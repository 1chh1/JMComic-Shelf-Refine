import { reactive, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { library, type Book, type Snapshot } from './search'
import { errorName } from './transport'

export const fields = ['title','author','tags','custom','alias','notes'] as const
type Field = typeof fields[number]
export interface Spec { recipe: number; base: string; model: string; dim: number; fields: Field[] }
export interface Options extends Spec { enabled: boolean; price: number; batch: number; sendDim: boolean }
const storage = 'refine.embedding.v1'
export const defaults: Options = {
  recipe:1, enabled:false, price:0.5, batch:10, sendDim:true,
  base:'https://dashscope.aliyuncs.com/compatible-mode/v1', model:'text-embedding-v4',
  dim:1024, fields:['title','author','tags'],
}
export function validate(input: Options): Options {
  const url = new URL(input.base.trim())
  if (url.protocol !== 'https:' || url.search || url.hash || url.username || url.password) throw Error('address')
  const base = url.href.replace(/\/+$/,'').replace(/\/embeddings$/,'')
  const model = input.model.trim()
  const selected = fields.filter(f => input.fields.includes(f))
  if (!model || !selected.length || !Number.isInteger(input.dim) || input.dim < 64 || input.dim > 4096 ||
      !Number.isInteger(input.batch) || input.batch < 1 || input.batch > 10 ||
      !Number.isFinite(input.price) || input.price < 0 || input.price > 10000) throw Error('options')
  return {recipe:1,base,model,fields:selected,dim:input.dim,price:input.price,batch:input.batch,
    enabled:input.enabled === true,sendDim:input.sendDim === true}
}
function read() {
  try { return validate(JSON.parse(localStorage.getItem(storage) || '{}')) } catch { return {...defaults,fields:[...defaults.fields]} }
}
export const preferences = shallowRef(read())
export function saveVectors(input:Options) {
  const next = validate(input)
  localStorage.setItem(storage,JSON.stringify(next))
  preferences.value = next
}
export const vectorKey = (base:string,key?:string) => invoke<boolean>('ai_key',{base,key:key ?? null,embedding:true})
function call<T>(op:string, options:Options, args:Record<string,unknown> = {}) {
  const {base,model,dim,recipe,fields} = options
  return invoke<T>('vector_index',{job:{op,spec:{base,model,dim,recipe,fields},...args}})
}
export interface Status {active:string[]; staged:string[]; compatible:boolean; rebuilding:boolean; bad:boolean; count:number}
export const status = (options:Options) => call<Status>('status', options)
export const removeIndex = () => call('delete',preferences.value)
export const snapshot = () => invoke<Snapshot>('get_favorites_overview')
const labels:Record<Field,string> = {title:'标题',author:'作者',tags:'漫画标签',custom:'自定义标签',alias:'别名',notes:'个人简介'}
export interface Document {key:string; text:string; tokens:number}
async function documentFor(book:Book, options:Options):Promise<Document|undefined> {
  const lines = options.fields.map(f => {
    const raw = book[f]
    const value = (Array.isArray(raw) ? [...new Set(raw)].sort().join('、') : raw).normalize('NFKC').trim()
    return value ? labels[f] + '：' + Array.from(value).slice(0, f === 'notes' ? 2000 : 350).join('') : ''
  }).filter(Boolean)
  if (!lines.length) return
  const text = Array.from(lines.join('\n')).slice(0,3500).join('')
  const hash = await crypto.subtle.digest('SHA-256',new TextEncoder().encode(text))
  const digest = Array.from(new Uint8Array(hash),x=>x.toString(16).padStart(2,'0')).join('')
  const ascii = text.match(/[\x00-\x7f]/g)?.length || 0
  return { key:book.id+':'+digest, text, tokens: Math.ceil(ascii/4 + (text.length-ascii)*0.9) }
}
export async function documents(books:Book[],options:Options) {
  const entries = new Map<string,Document>()
  for (let i=0;i<books.length;i+=128) {
    const part = await Promise.all(books.slice(i,i+128).map(b=>documentFor(b,options)))
    for (const doc of part) if (doc) entries.set(doc.key,doc)
  }
  return entries
}
export async function plan(options:Options, force=false) {
  const [data, state] = await Promise.all([snapshot(), status(options)])
  const books = library(data,'','all')
  const variants = [...books]
  // Account-specific tags never leak into another account's filtered similarity.
  if (options.fields.includes('custom')) for (const book of books) {
    for (const source of Object.values(data.comics[book.id]!.sources)) {
      if (source.favorite?.confirmed) variants.push({...book, custom:source.customTags})
    }
  }
  const docs = await documents(variants,options)
  const reuse = new Set(force ? [] : [...state.staged,...(state.rebuilding ? [] : state.active)])
  const pending = [...docs.values()].filter(doc=>!reuse.has(doc.key))
  const tokens = pending.reduce((n,d)=>n+d.tokens,0)
  const stale = state.active.filter(key=>!docs.has(key)).length
  return {state,docs,pending,tokens,stale,books:books.length,force,options}
}
export type Plan = Awaited<ReturnType<typeof plan>>

export function embedding(options:Options) {
  const id = crypto.randomUUID()
  let stopped = false
  return {
    cancel() { stopped = true; void invoke('ai_cancel',{id}).catch(()=>{}) },
    async embed(texts:string[]) {
      if (stopped) throw Error('cancelled')
      const result = await invoke<{vectors:number[][];tokens?:number}>('ai_request',{request:{
        kind:'embedding',id,base:options.base,model:options.model,system:'',input:JSON.stringify(texts),
        dimensions:options.sendDim ? options.dim : null,timeout:90,maxTokens:0,
      }})
      if (stopped) throw Error('cancelled')
      if (result.vectors.length!==texts.length || result.vectors.some(v=>v.length!==options.dim ||
        !v.every(Number.isFinite) || !v.some(n=>n!==0))) throw Error('dimension')
      return result
    },
  }
}
export function vectorError(e:unknown) {
  const code = e instanceof Error ? e.message : String(e)
  if (['index','missing','stale','options','dimension','mismatch','emptyIndex'].includes(code)) return 'vec.'+code
  return 'ai.'+errorName(e)
}
export const job = reactive({running:false,pause:false,done:0,total:0,tokens:0,message:'',revision:0})
export function pause() { if (job.running) job.pause = true }
// Lives outside the settings drawer so closing it never drops a completed batch.
export async function build(preview: Plan) {
  if (job.running) return
  const {options, force} = preview
  let session:string|undefined
  Object.assign(job,{running:true,pause:false,done:0,total:preview.pending.length,tokens:0,message:''})
  try {
    session = await call<string>('begin',options,{force})
    const work = await plan(options)
    const approved = new Set(preview.pending.map(doc=>doc.key))
    if (work.docs.size!==preview.docs.size || [...work.docs.keys()].some(k=>!preview.docs.has(k)) ||
        work.pending.some(doc=>!approved.has(doc.key))) throw Error('stale')
    job.total = work.pending.length
    const service = embedding(options)
    for (let i=0;i<work.pending.length;i+=options.batch) {
      if (job.pause) break
      const batch = work.pending.slice(i,i+options.batch)
      const {vectors,tokens} = await service.embed(batch.map(d=>d.text))
      await call('put',options,{session,keys:batch.map(d=>d.key),vectors})
      job.done += batch.length
      job.tokens += tokens || 0
      if (job.done < job.total) await new Promise(resolve=>setTimeout(resolve,250))
    }
    if (job.pause) { job.message = 'vec.paused'; return }
    const latest = await plan(options)
    if (job.pause) { job.message = 'vec.paused'; return }
    if (latest.docs.size!==work.docs.size || [...latest.docs.keys()].some(k=>!work.docs.has(k))) throw Error('stale')
    await call('commit',options,{session,keys:[...work.docs.keys()],force})
    job.message = 'vec.finished'
  } catch(e) { job.message = vectorError(e) }
  finally {
    if (session) await call('release',options,{session}).catch(()=>{job.message='vec.index'})
    job.running=false
    job.revision++
  }
}
watch(preferences,pause)

type Scores = [string,number][]
function mapped(values:Scores) {
  return new Map(values.map(([key,value])=>[Number(key.split(':')[0]),value]))
}
export async function similar(books:Book[], id:number) {
  const options = preferences.value
  const docs = await documents(books,options)
  const keys = [...docs.keys()]
  const source = keys.find(k=>k.startsWith(id+':'))
  if (!source) throw Error('missing')
  const scores = mapped(await call<Scores>('similar',options,{keys,source}))
  const byId = new Map(books.map(b=>[b.id,b]))
  return [...scores].slice(0,20).map(([key,score])=>({book:byId.get(key)!,score}))
}
export async function semantic(books:Book[],query:string,api:ReturnType<typeof embedding>) {
  const options = preferences.value
  const state = await status(options)
  if (!state.compatible || state.bad) throw Error('mismatch')
  const docs = await documents(books,options)
  const keys = state.active.filter(k=>docs.has(k))
  if (!keys.length) throw Error('missing')
  const {vectors,tokens} = await api.embed([query])
  const scores = mapped(await call<Scores>('query',options,{keys,vectors}))
  return {scores,tokens:tokens||0}
}
