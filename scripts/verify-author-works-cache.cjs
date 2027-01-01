// Isolated Edge profile, intercepted document and local modules only. No live network or accounts.
const assert = require('node:assert/strict')
const {chromium} = require('playwright-core')
const {createRequire} = require('node:module')
const {buildSync} = createRequire(require.resolve('vite'))('esbuild')
const bundle = buildSync({stdin:{contents:`
  import {createWorksCache} from './src/shared/authorWorksCache.ts'
  import {emptyCatalogue,mergePage,works} from './src/shared/authorWorks.ts'
  import {createPinia,setActivePinia} from 'pinia'
  import {useStore} from './src/store.ts'
  import {useAuthorFollowing} from './src/shared/useAuthorFollowing.ts'
  import {useAuthorWorks} from './src/shared/useAuthorWorks.ts'
  setActivePinia(createPinia())
  window.api={cache:createWorksCache(),emptyCatalogue,mergePage,works,useStore,useAuthorWorks,useAuthorFollowing}
`,resolveDir:process.cwd()},bundle:true,write:false,format:'iife',define:{'import.meta.env.MODE':'"production"'}}).outputFiles[0].text
;(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true})
 try {
  const page=await browser.newPage({serviceWorkers:'block'})
  await page.route('**/*',r=>r.request().url()==='https://shelf.localhost/'?
    r.fulfill({contentType:'text/html',body:'<title>Offline</title>'}):r.abort())
  await page.addInitScript({content:bundle})
  await page.goto('https://shelf.localhost/')
  await page.evaluate(async()=>{
    const {cache,emptyCatalogue,mergePage}=window.api
    const author={name:'甲',followedAt:11}
    const list=mergePage(emptyCatalogue('1',author),1,{total:2,content:[
      {id:99,name:'早',author:'甲',updateAt:50},{id:100,name:'新',author:'甲',updateAt:5}]},1)
    list.revision=1
    await cache.write(list)
    await cache.write({...list,revision:2})
    let rejected=false
    try { await cache.write(list) } catch { rejected=true }
    if(!rejected) throw Error('stale cache accepted')
  })
  await page.reload()
  const state=await page.evaluate(async()=>{
    const {cache,works}=window.api
    const a={name:'甲',followedAt:11}
    const c=await cache.read('1',a)
    return [c.revision,works(c).map(w=>w.id),!!await cache.read('2',a),
      !!await cache.read('1',{...a,followedAt:12})]
  })
  assert.deepEqual(state,[2,[100,99],false,false])
  const integrated=await page.evaluate(async()=>{
    const {useStore,useAuthorWorks,useAuthorFollowing}=window.api
    const calls=[]
    window.__TAURI_INTERNALS__={invoke:async(command,args)=>{
      calls.push([command,args])
      if(command==='author_following')return {uid:args.uid,version:1,authors:[{name:'示例',followedAt:12}]}
      if(command==='author_works')return {total:1,content:[{id:101,name:'示例作品',author:'示例',updateAt:null}]}
      throw Error(command)
    }}
    const store=useStore()
    const following=useAuthorFollowing()
    const catalogue=useAuthorWorks()
    store.userProfile={uid:'7'}
    await following.refresh()
    await catalogue.refresh()
    const result=catalogue.feedPage().map(x=>x.id)
    const saved=await window.api.cache.read('7',{name:'示例',followedAt:12})
    store.userProfile=undefined
    return [result,saved?.highest,catalogue.feedPage().length,calls.filter(c=>c[0]==='author_works')]
  })
  assert.deepEqual(integrated,[[101],101,0,[['author_works',{uid:'7',name:'示例',followedAt:12,request:{action:'page',page:1}}]]])
  console.log('PASS IndexedDB reload, stale writer rejection, UID and re-follow isolation')
 } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
