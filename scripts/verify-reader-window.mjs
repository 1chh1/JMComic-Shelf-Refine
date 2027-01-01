// Node 24, simulated Blob sizes and timers. Exercise the real Vue scheduler without a GPU.
import assert from 'node:assert/strict'
import { createRenderer, ref } from 'vue'
import { useReaderUpscale } from '../src/reader/useReaderUpscale.ts'

const page = ref({token:1,index:0,count:300})
const live = new Map()
const calls = []
const MB = 1024 * 1024
let serial = 0, size = 8, queue, reader
globalThis.localStorage = {getItem:()=> 'on',setItem(){}}
globalThis.window = {
  setTimeout(fn){queue=fn;return 1},
  clearTimeout(){queue=undefined},
  __TAURI_INTERNALS__: {async invoke(command, args){
    if(command==='reader_upscale_available')return true
    assert.equal(command,'upscale_reader_page')
    calls.push(args.index)
    assert(calls.length<400)
    return size*MB
  }},
}
globalThis.Blob = class {constructor([bytes]){this.size=bytes}}
globalThis.Image = class {async decode(){}}
URL.createObjectURL = blob => {const key='blob:'+ ++serial;live.set(key,blob.size);return key}
URL.revokeObjectURL = key => {assert(live.delete(key))}
const app=createRenderer({createComment:()=>({}),insert(){},remove(){},parentNode(){},nextSibling(){}})
  .createApp({setup(){reader=useReaderUpscale(page,()=>true);return ()=>null}})
app.mount({})
const flush=()=>new Promise(resolve=>setImmediate(resolve))
async function move(index){
  page.value={token:1,index,count:300}
  await flush()
  const run=queue
  queue=undefined
  run()
  await flush()
  assert(live.size<=4)
  assert([...live.values()].reduce((sum,n)=>sum+n,0)<=32*MB)
}
for(let i=0;i<300;i++){
  await move(i)
  assert(reader.urlFor(1,i))
  if(i)assert(reader.urlFor(1,i-1))
}
assert.deepEqual(calls,Array.from({length:300},(_,i)=>i))
size=17
await move(0)
assert.equal(live.size,1)
assert(reader.urlFor(1,0))
assert.equal(reader.urlFor(1,1),undefined)
await move(1)
assert(reader.urlFor(1,1))
size=33
await move(90)
assert.equal(live.size,0)
assert(reader.fallback.value)
size=8
await move(12)
assert.equal(live.size,3)
app.unmount()
assert.equal(live.size,0)
console.log('PASS 300 pages, 4 slots, 32 MiB budget, oversize fallback and URL cleanup')
