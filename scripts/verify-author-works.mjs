import assert from 'node:assert/strict'
import { effectScope, ref } from 'vue'
import { emptyCatalogue, mergePage, pendingIds, timeline, updateCatalogue, works } from '../src/shared/authorWorks.ts'
import { createWorksStore } from '../src/shared/authorWorksStore.ts'

const a = { name: '甲', followedAt: 3 }
const b = { name: '乙', followedAt: 2 }
const work = (id, author='甲') => ({ id, name: '作品'+id, author, updateAt: 10000-id })
const rows = (start, n, name) => Array.from({length:n}, (_, i) => work(start-i,name))
const blank = () => emptyCatalogue('1',a)
const ids = arr => arr.map(w => w.id)
const head = rows(200,80)
head[7] = work(450)
let c = mergePage(blank(),1,{total:163,content:head},10)
assert.equal(c.next,2)
assert.equal(c.highest,450)
assert.deepEqual(ids(works(c).slice(0,3)),[450,200,199])
const repeat = mergePage(c,2,{total:163,content:head.slice().reverse()},11)
assert.equal(repeat.incomplete,true)
assert.equal(repeat.next,null)
assert.throws(()=>mergePage(c,2,{total:0,content:[]},11))
assert.throws(()=>mergePage(c,2,{total:163,content:[work(Number.MAX_SAFE_INTEGER+1)]},11))
assert.throws(()=>mergePage(c,2,{total:163,content:[work(-1)]},11))
c = mergePage(c,2,{total:163,content:[work(130),work(501),...rows(120,78)]},11)
assert.equal(c.next,3)
assert.equal(c.highest,501)
assert.equal(works(c).length,159)
c = mergePage(c,3,{total:163,content:[work(42),work(41),work(40)]},11)
assert.equal(c.next,null)
assert.equal(c.incomplete,true)
assert.equal(works(c).length,162)
assert.equal(works(c)[0].id,501)
const calls=[]
const audit=await updateCatalogue(c,'refresh',{
  async page(_uid,_a,p) {
    calls.push(p)
    return {total:163,content:p===1?head:[work(502),...rows(120,79)]}
  },
},()=>true)
assert.deepEqual(calls,[1,2])
assert.equal(audit.list.highest,502)
assert.deepEqual(audit.addedIds,[502])
assert.equal(works(audit.list).some(w=>w.id===501),true)
assert.equal(audit.list.audit,3)
const nextAudit=await updateCatalogue(audit.list,'refresh',{
  async page(_uid,_a,p) {
    calls.push(p)
    return {total:163,content:p===1?head:[work(42),work(41),work(40)]}
  },
},()=>true)
assert.deepEqual(calls,[1,2,1,3])
assert.equal(nextAudit.list.audit,2)

let detailCalls=0
const source={
 async page(){return {total:7,content:[work(99,'甲乙'),work(100,'甲／乙'),work(101,'甲 乙'),
   work(102,'组（甲）'),work(95,'甲'),work(103,'乙'),work(104,'甲、乙')]}},
 async detail(_uid,_author,id){detailCalls++;return id===102?['其他']:['甲','乙']},
}
let r=await updateCatalogue(blank(),'refresh',source,()=>true)
assert.deepEqual(ids(works(r.list)),[104,101,100,95])
assert.equal(detailCalls,3)
r=await updateCatalogue(r.list,'refresh',source,()=>true)
assert.equal(detailCalls,3)
const expired = await updateCatalogue(r.list,'refresh',{
  ...source, async detail(){ throw Error('timeout') },
},()=>true, Date.now()+8*86400000)
assert.equal(expired.partial,true)
assert.deepEqual(ids(works(expired.list)),[104,101,100,95])
const second=mergePage(emptyCatalogue('1',b),1,{total:2,content:[work(100,'甲／乙'),work(123,'乙')]},1)
assert.deepEqual(ids(timeline([r.list,second])),[123,104,101,100,95])
assert.deepEqual(timeline([r.list,second])[3].sources,['甲','乙'])
const mixed={...source,async page(){return {total:7,content:rows(200,7,'甲 乙')}}}
r=await updateCatalogue(blank(),'refresh',mixed,()=>true)
assert.equal(pendingIds(r.list).length,3)
const broken={...mixed,async detail(){throw Error('offline')}}
r=await updateCatalogue(r.list,'verify',broken,()=>true)
assert.equal(r.partial,true)
assert.equal(works(r.list).length,4)
r=await updateCatalogue(r.list,'verify',mixed,()=>true)
assert.equal(works(r.list).length,7)

const cacheData=new Map()
const cache={
 async read(uid,author){return cacheData.get(uid+author.name)},
 async write(value){cacheData.set(value.uid+value.name,value)},
}
const uid=ref('1'), authors=ref([a,b,...Array.from({length:98},(_,i)=>({name:'组'+i,followedAt:1}))])
let requests=0, parallel=0, peak=0, fail=false
const api={
 async page(owner,author){
  requests++; parallel++; peak=Math.max(parallel,peak)
  await new Promise(resolve=>setTimeout(resolve,1))
  parallel--
  if(fail&&author.name==='乙')throw Error('offline')
  return {total:10,content:rows(200,10,author.name)}
 },
}
const scope=effectScope()
const make=()=>scope.run(()=>createWorksStore(()=>uid.value,()=>authors.value,api,cache))
const store=make()
await store.hydrate()
assert.equal(requests,0)
await store.visible(['甲','甲','乙','not-followed'])
await store.visible(['甲'])
assert.equal(requests,2)
assert.equal(store.byAuthor('甲').length,8)
assert.equal(store.byAuthor('甲',0,3).length,3)
assert.equal(store.byAuthor('甲',8,10).length,2)
fail=true
await store.refresh()
assert.equal(store.progress.value.failed,1)
assert.equal(store.progress.value.done,100)
assert.equal(store.byAuthor('乙').length,8)
assert.equal(peak,2)
assert.equal(store.feedPage()[0].sources.length,100)
fail=false
await store.retry()
assert.equal(store.errors.size,0)
const restored=make()
await restored.hydrate()
assert.equal(restored.lists.size,100)
assert.equal(requests,103)
const task=store.refresh()
store.cancel()
await task
assert.equal(store.progress.value.cancelled,true)
assert.equal(requests,105)
authors.value=[b]
assert.equal(store.byAuthor('甲').length,0)
assert.deepEqual(store.feedPage()[0].sources,['乙'])
const old=store.refresh()
uid.value='2'
uid.value='1'
await old
assert.equal(store.lists.size,0)
assert.equal(store.errors.size,0)
uid.value=undefined
await assert.rejects(store.refresh())
scope.stop()
console.log('PASS numeric JM order, overlaps, rotating audits, ambiguous authors, detail budget, coauthors, 100 authors, concurrency, retry, cancellation and account isolation')
