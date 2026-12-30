// Offline mobile contract smoke test. No login, network, downloads or collection writes.
const { chromium } = require('playwright-core')
const path=require('path'), fs=require('fs'), assert=require('assert/strict')
;(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true})
 try{
 const p=await browser.newPage({viewport:{width:391,height:868},isMobile:true,hasTouch:true})
 p.setDefaultTimeout(3000)
 const errors=[]
 p.on('pageerror',e=>{console.log('error',e.message);errors.push(e.message)})
 await p.route('**/*',r=>{
  const u=new URL(r.request().url())
  if(u.hostname==='comic.localhost')return r.fulfill({headers:{'Access-Control-Allow-Origin':'*'},contentType:'image/svg+xml',body:'<svg xmlns="http://www.w3.org/2000/svg" width="400" height="600"><rect width="400" height="600" fill="teal"/></svg>'})
  if(u.hostname!=='shelf.localhost')return r.abort()
  const f=path.join(process.cwd(),'dist-android',u.pathname==='/'?'index.html':u.pathname)
  return fs.existsSync(f)?r.fulfill({path:f}):r.abort()
 })
 await p.addInitScript(()=>{
  window.calls=[]
  window.JMGallery={openSourceSearch(){window.browserOpened=true;return true}}
  const item=id=>({id,name:'旅行日记 '+id,author:'小林',tags:[],isFavorite:false,category:{title:'故事'},categorySub:{title:'旅行'}})
  window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(){}}
  window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},transformCallback:()=>1,unregisterCallback(){},invoke:async(cmd,a)=>{
   calls.push([cmd,a])
   switch(cmd){
    case 'mobile_library':{
     const {kind}=a.action
     const account=(username,customTags)=>({username,syncedAt:100,limited:false,folders:{1:'旅行'},customTags})
     const source=(customTags,confirmed=true)=>({favorite:{confirmed,rank:1,folders:[1]},customTags})
     const archive={accounts:{101:account('小满',['治愈','旅行']),202:account('青屿',['日常'])},hidden:[3],
       notes:{1:{alias:'夏天',description:'海边的电车'}},comics:{
       1:{title:'夏日旅行',author:'远山',tags:['青春'],customTags:['治愈','日常'],sources:{101:source(['治愈']),202:source(['日常'])}},
       2:{title:'旧记录',author:'星',tags:null,customTags:[],sources:{101:source([],false)}},
       3:{title:'隐藏作品',author:'白',tags:[],customTags:[],sources:{202:source([])}}}}
     if(kind==='load')return structuredClone(window.library||{revision:'',archive:{accounts:{},comics:{}}})
     if(kind==='pick')return {token:'only-preview',accounts:2,books:3,added:3,overlap:0,removed:0,total:3,limited:0,hidden:1}
     if(kind==='cancel')return null
     if(kind==='confirm')window.library={revision:'first',archive}
     if(kind==='edit'){
       const {id,note,uid,tags}=a.action
       window.library.archive.notes[id]=note
       if(tags)window.library.archive.comics[id].sources[uid].customTags=tags
       window.library.revision='second'
     }
     return structuredClone(window.library)
    }
    case 'get_config':return {language:'zh-CN',autoLogin:false,username:'',password:'',blockedTags:[],manualBlockedTags:[],apiDomainMode:'Domain1',splitReader:false}
    case 'mobile_accounts':{
     const {kind,uid,username,password,desired,cross,id,current}=a.action
     window.rows??=[]
     const profile=row=>({uid:row.uid,username:row.name,photo:'',album_favorites:row.count})
     if(kind==='restore')return null
     if(kind==='login'){
      if(password==='wrong')throw '模拟登录失败'
      const row=username==='second'?{uid:'456',name:'第二账号',count:21}:{uid:'123',name:'模拟账号',count:1}
      window.rows.push(row);window.uid=row.uid
      return profile(row)
     }
     if(kind==='switch'){
      if(window.failSwitch)throw '模拟失效'
      window.uid=uid
      return profile(rows.find(a=>a.uid===uid))
     }
     if(kind==='forget'){window.rows=rows.filter(a=>a.uid!==uid);if(window.uid===uid)window.uid=null}
     if(kind==='refresh')rows.find(a=>a.uid===uid).count=22
     if(kind==='favorite'){
      if(id!==88||window.uid!==current||(!cross&&uid!==current)||(cross&&(!desired||uid!=='456')))throw '错误的账号或目标'
      if(!cross)window.removed=!desired
      return {favorite:desired,changed:true,localFailed:cross,count:cross?23:0}
     }
     return structuredClone(rows)
    }
    case 'get_favorite_folder':return {list:window.removed?[]:[item(88)],folderList:[],count:40,total:1}
    case 'get_favorite_folders':
     if(window.uid==='456')return new Promise(resolve=>window.delayed=()=>resolve([{FID:8,uid:'456',name:'旧账号文件夹'}]))
     return []
    case 'get_sign_status':return {signed_today:true}
    case 'get_notifications':return {list:[],total:0}
    case 'get_favorites_tags':return {tags:[],comics:[]}
    case 'get_ranking':return {total:20,content:Array.from({length:20},(_,i)=>item(i+1))}
    case 'get_weekly_info':return {categories:[{id:'1',title:'本周'}],type:[{id:'2',title:'精选'}]}
    case 'get_weekly':case 'get_serialization':return {total:2,list:[item(41),item(42)]}
    case 'get_categories':return {categories:[],blocks:[]}
    case 'search':return {SearchResult:{total:1,content:[item(77)]}}
    case 'get_comic':return {...item(a.aid),author:['小林'],works:[],actors:[],related_list:[],chapterInfos:[{chapterId:11,chapterTitle:'第一话'}],description:'测试',is_favorite:a.aid===88&&!window.removed}
    case 'open_reader_by_id':case 'open_comic_reader':return {title:'旅行日记',chapters:[{token:1,title:'第一话',chapterId:11,online:false,pageCount:3}]}
    case 'get_novel_list':return {total:1,list:[{id:101,name:'小说示例',author:'青川'}]}
    case 'get_novel_detail':return {id:101,name:'小说示例',series:[{NCID:'901',title:'第一章'}]}
    case 'get_novel_chapter':return {content:'测试正文内容',title:'第一章'}
    default:return []
   }
  }}
 })
 const resources=process.argv.includes('--resources')?require('./verify-android-resources.cjs'):null
 const recovery=process.argv.includes('--recovery')?require('./verify-android-recovery.cjs'):null
 if(recovery)await p.addInitScript(recovery.install)
 const ai=process.argv.includes('--ai')?require('./verify-android-ai.cjs'):null
 if(ai)await p.addInitScript(ai.install)
 if(resources)await p.addInitScript(resources.install)
 await p.goto('http://shelf.localhost/')
 const click=s=>p.getByRole('button',{name:s,exact:true}).first().click()
 const back=async()=>{await p.evaluate(()=>window.__jmBack());await p.waitForTimeout(260)}
 const wait=q=>p.locator(q).first().waitFor()
 const shot=async n=>p.screenshot({path:'src-tauri/target/'+n+'.png'})
 await wait('.feature')
 if(process.argv.includes('--login-theme')){
  await click('我的');await wait('.about')
  for(const dark of [true,false]){
   await p.getByRole('switch').setChecked(dark)
   await p.locator('.profile-box button').click();await wait('.n-dialog')
   await p.waitForTimeout(400)
   const dialog=p.locator('.n-dialog')
   await dialog.screenshot({path:'src-tauri/target/login-'+(dark?'dark':'light')+'.png'})
   assert.equal(await dialog.locator('.float-label.bg-white').count(),0)
   const inputs=dialog.locator('input')
   assert.equal(await inputs.count(),2)
   for(const [i,label] of ['用户名','密码'].entries()){
    const field=inputs.nth(i)
    assert.equal(await field.getAttribute('aria-label'),label)
    await dialog.getByText(label,{exact:true}).waitFor()
    await field.fill('offline')
    await dialog.getByText(label,{exact:true}).waitFor({state:'hidden'})
    await field.fill('')
    await dialog.getByText(label,{exact:true}).waitFor()
   }
   assert.equal(await inputs.last().getAttribute('type'),'password')
   await back()
  }
  assert.deepEqual(errors,[])
  console.log('PASS light and dark login hints, typing, clearing, masking and back')
  return
 }
 if(recovery){await recovery.run({p,assert,wait,click,back});assert.deepEqual(errors,[]);return}
 if(ai){await ai.run({p,assert,wait,click,back,shot});assert.deepEqual(errors,[]);return}
 if(resources){await resources.run({p,assert,wait,click,back,shot});assert.deepEqual(errors,[]);return}
 await shot('a8home')
 await click('换一批 ↻')
 await click('排行榜')
 for(const label of ['日榜','周榜','月榜','每周必看']){await click(label);await wait('.comic-card')}
 await click('连载');await wait('.comic-card')
 await p.locator('.comic-card').first().click();await wait('button.read')
 await p.locator('button.read').first().click();await wait('.reader img')
 await back();await back();await click('小说');await wait('.pushed .comic-card')
 await p.locator('.pushed .comic-card').first().click();await wait('button.read');await p.locator('button.read').first().click();await wait('.novel-paragraph')
 await back();await back();await back()
 await p.locator('button[aria-label="搜索"]').first().click()
 await click('以图搜源')
 await p.locator('.source-body button').first().click()
 assert(await p.evaluate(()=>window.browserOpened))
 await p.locator('.source-body textarea').fill('[作者] 旅行日记 [汉化组].zip')
 await p.waitForFunction(()=>document.querySelector('.source-body input').value==='旅行日记')
 await click('恢复原文')
 assert.equal(await p.locator('.source-body input').inputValue(),'[作者] 旅行日记 [汉化组].zip')
 await click('重新清洗')
 await p.locator('.source-body input').fill('旅行改')
 await click('回填并搜索')
 await p.getByText('旅行日记 77',{exact:true}).first().waitFor()
 assert.equal(await p.locator('.search-input:visible').first().inputValue(),'旅行改')
 await p.locator('.search-input:visible').first().fill('旅行');await p.locator('.search-input:visible').first().press('Enter')
 await p.getByText('旅行日记 77',{exact:true}).first().waitFor()
 await back();await click('书架');await p.waitForTimeout(360)
 await p.locator('.ref-empty button').last().click();await wait('.n-dialog');await back()
 await click('我的');await p.waitForTimeout(360);await wait('.about')
 await p.locator('.profile-box button').click();await wait('.n-dialog')
 await p.locator('.n-dialog input').first().fill('demo')
 await p.locator('.n-dialog input[type=password]').fill('wrong')
 await p.locator('.n-dialog input[type=password]').press('Enter')
 await p.waitForTimeout(300)
 assert(await p.locator('.n-dialog').isVisible())
 assert.equal(await p.evaluate(()=>calls.filter(([c])=>c==='get_favorite_folder').length),0)
 await p.locator('.n-dialog input[type=password]').fill('offline-only')
 await p.locator('.n-dialog input[type=password]').press('Enter')
 await p.getByText('模拟账号',{exact:true}).first().waitFor()
 await p.waitForTimeout(500);assert.equal(await p.locator('.n-dialog:visible').count(),0)
 await click('＋ 添加账号')
 await p.locator('.n-dialog input').first().fill('second')
 await p.locator('.n-dialog input[type=password]').fill('offline-only')
 await p.locator('.n-dialog input[type=password]').press('Enter')
 await p.locator('.profile-box b').filter({hasText:'第二账号'}).waitFor()
 await p.waitForTimeout(400)
 await p.evaluate(()=>window.failSwitch=true)
 await click('切换')
 await p.getByText('模拟失效').first().waitFor()
 assert.equal(await p.locator('.profile-box b').textContent(),'第二账号')
 await p.evaluate(()=>window.failSwitch=false)
 await click('切换')
 await p.locator('.profile-box b').filter({hasText:'模拟账号'}).waitFor()
 await p.waitForFunction(()=>!!window.delayed)
 await p.evaluate(()=>window.delayed())
 await p.waitForTimeout(100)
 assert(!await p.evaluate(()=>JSON.stringify(localStorage).includes('旧账号文件夹')))
 await click('书架');await p.getByText('旅行日记 88',{exact:true}).first().waitFor()
 await p.getByText('旅行日记 88',{exact:true}).first().click()
 await click('跨账号收藏')
 await p.locator('.cross-row').filter({hasText:'456'}).getByText('刷新数量').click()
 await p.locator('.cross-row').filter({hasText:'22 部'}).locator('button').first().click()
 await p.locator('.cross-body .warn').waitFor()
 await back()
 assert.equal(await p.evaluate(()=>calls.filter(([c,a])=>c==='mobile_accounts'&&a.action.kind==='favorite').length),0)
 await click('跨账号收藏')
 await p.locator('.cross-row').filter({hasText:'456'}).locator('button').first().click()
 await click('确认仍要收藏')
 await p.getByText('本机总览更新失败',{exact:false}).first().waitFor()
 assert.equal(await p.evaluate(()=>window.uid),'123')
 await p.locator('.pushed button[aria-label="取消收藏"]').click()
 await p.getByText('返回',{exact:true}).last().click()
 assert.equal(await p.evaluate(()=>calls.filter(([c])=>c==='toggle_favorite').length),0)
 await p.locator('.pushed button[aria-label="取消收藏"]').click()
 await click('确认移除')
 await wait('.pushed button[aria-label="收藏"]')
 await back()
 await p.getByText('暂无收藏',{exact:true}).waitFor()
 await click('我的');await p.waitForTimeout(370)
 await p.locator('.profile-box button').click()
 await p.locator('.n-dialog button').filter({hasText:'退出登录'}).last().click()
 await p.getByText('尚未登录',{exact:true}).first().waitFor()
 await p.getByText('收藏总览 · 导入桌面档案',{exact:false}).first().click()
 await p.waitForTimeout(380)
 await click('导入桌面档案');await wait('.review81');await back()
 assert.equal(await p.evaluate(()=>window.library),undefined)
 await click('导入桌面档案');await click('确认合并')
 await wait('.archive81 article')
 assert.equal(await p.locator('.archive81 article').count(),2)
 await click('重复');assert.equal(await p.locator('.archive81 article').count(),1)
 await click('隐藏');await p.getByText('隐藏作品',{exact:true}).waitFor()
 await click('待确认');await click('编辑 JM2')
 assert.equal(await p.locator('.edit81 select').count(),0)
 await back();await click('全部')
 await p.locator('[aria-label=来源账号]').selectOption('101')
 await click('筛选与排序')
 await p.locator('[aria-label=自定义标签]').selectOption('治愈')
 assert.equal(await p.locator('.archive81 article').count(),1)
 assert(!await p.locator('.archive81 article').innerText().then(s=>s.includes('日常')))
 await p.locator('[aria-label=搜索总览]').fill('电车')
 await shot('a81-library')
 await click('编辑 JM1')
 await p.locator('.edit81 input').first().fill('夏天的车站')
 await p.locator('.edit81 textarea').fill('我喜欢的海边故事')
 await click('旅行');await p.getByPlaceholder('新增标签').fill('喜欢')
 await shot('a81-edit')
 await click('保存到本机')
 await p.locator('.sheet').waitFor({state:'hidden'})
 await p.locator('[aria-label=搜索总览]').fill('夏天的车站')
 await wait('.archive81 article')
 assert.deepEqual(await p.evaluate(()=>window.library.archive.comics[1].sources[202].customTags),['日常'])
 assert.deepEqual(await p.evaluate(()=>window.library.archive.comics[1].sources[101].customTags),['治愈','旅行','喜欢'])
 const calls=await p.evaluate(()=>window.calls)
 assert(!calls.slice(calls.findIndex(([k,a])=>k==='mobile_library'&&a.action.kind==='pick')).some(([k])=>['login','toggle_favorite','get_favorite_folder','get_comic','get_ranking','ai_request'].includes(k)))
 const auth=calls.filter(([c])=>c==='mobile_accounts').map(([,a])=>a.action)
 assert.deepEqual(auth.filter(a=>a.kind==='favorite'),[
  {kind:'favorite',uid:'456',id:88,desired:true,cross:true,current:'123'},
  {kind:'favorite',uid:'123',id:88,desired:false,cross:false,current:'123'}])
 assert.equal(auth.filter(a=>a.kind==='forget').length,1)
 assert.equal(auth.filter(a=>a.kind==='login').length,3)
 assert.equal(auth.filter(a=>a.kind==='refresh').length,1)
 assert(!calls.some(([c])=>['login','logout','toggle_favorite'].includes(c)))
 assert(!calls.filter(([c])=>c==='save_config').some(([,a])=>a.config.password))

 assert(!calls.some(([c])=>['ai_request','reader_upscale_available'].includes(c)))
 assert.deepEqual(errors,[])
 console.log('PASS discovery, rankings, serial, detail, comic, novel, search, title cleanup, failed switch, duplicate confirmation, local failure, favorites, imports, offline filters, scope, labels, notes and back stack')
 }finally{await browser.close()}
})()