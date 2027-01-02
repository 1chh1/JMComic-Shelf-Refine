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
  const f=path.join(process.cwd(),process.env.QA_ANDROID_DIST || 'dist-android',u.pathname==='/'?'index.html':u.pathname)
  return fs.existsSync(f)?r.fulfill({path:f}):r.abort()
 })
 await p.addInitScript(aiMode=>{
  window.calls=[]
  window.JMGallery={setSystemPalette(rgb,dark){window.systemPalette=[rgb,dark]},openSourceSearch(){window.browserOpened=true;return true}}
  const item=id=>({id,name:'旅行日记 '+id,author:'小林',tags:[],isFavorite:false,category:{title:'故事'},categorySub:{title:'旅行'}})
  window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(){}}
  window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},transformCallback:()=>1,unregisterCallback(){},invoke:async(cmd,a)=>{
   calls.push([cmd,a])
   switch(cmd){
    case 'author_following':if(a.request.action!=='list')throw Error('Unexpected follow write');return {uid:a.uid,version:1,authors:[]}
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
     if(kind==='setHidden'){
       const {id,revision,hidden}=a.action, file=window.library
       if(window.failVisibility) {
         await new Promise(resolve=>window.finishVisibility=resolve)
         throw '模拟写入失败'
       }
       if(!file.archive.comics[id]||revision!==file.revision)throw '档案已变化，请重新打开'
       const ids=new Set(file.archive.hidden)
       if(hidden)ids.add(id);else ids.delete(id)
       file.archive.hidden=[...ids]
       file.revision+='.'
     }
     if(kind==='edit'){
       const {id,note,uid,tags}=a.action
       window.library.archive.notes[id]=note
       if(tags)window.library.archive.comics[id].sources[uid].customTags=tags
       window.library.revision='second'
     }
     return structuredClone(window.library)
    }
    case 'get_config':return {language:window.fixtureLocale||'zh-CN',autoLogin:false,username:'',password:'',blockedTags:aiMode?['屏蔽']:[],manualBlockedTags:[],apiDomainMode:'Domain1',splitReader:false}
    case 'mobile_accounts':{
     const {kind,uid,username,password,desired,cross,id,current}=a.action
     window.rows??=[]
     const profile=row=>({uid:row.uid,username:row.name,photo:'',album_favorites:row.count})
     if(kind==='restore'){
      if(!window.authTest)return null
      if(!uid){
       window.rows=[{uid:'456',name:'其他账号',count:9},{uid:'123',name:'模拟账号',count:1,current:true}]
       await new Promise(resolve=>window.failBoot=resolve)
       throw '模拟网络不可用'
      }
      if(uid!=='123')throw '目标错误'
      if(window.failRefresh)throw '模拟登录核验失败'
      window.uid=uid
      return profile(rows.find(a=>a.uid===uid))
     }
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
    case 'get_favorite_folder':{
     const list=window.gridFixture??(window.removed?[]:[item(88)])
     return {list,folderList:[],count:40,total:list.length}
    }
    case 'get_favorite_folders':
     if(window.uid==='456')return new Promise(resolve=>window.delayed=()=>resolve([{FID:8,uid:'456',name:'旧账号文件夹'}]))
     return []
    case 'get_sign_status':return {signed_today:true}
    case 'get_notifications':return {list:[],total:0}
    case 'get_favorites_tags':return {tags:[],comics:[]}
    case 'get_ranking':
     if(window.rankData){
      if(window.rankFailure)throw 'offline'
      if(window.rankEmpty)return {total:0,content:[]}
      return {total:81,content:a.page===2?[rankData[0]]:rankData}
     }
     return {total:20,content:Array.from({length:20},(_,i)=>item(i+1))}
    case 'get_weekly_info':return {categories:[{id:'8',time:'第八期',title:''},{id:'7',time:'',title:'第七期'}],
     type:[{id:'11',title:'日漫'},{id:'0',title:' '},{id:'22',title:'其他'}]}
    case 'get_weekly':
     if(window.emptyWeekly)return {total:0,list:[]}
     // fall through
    case 'get_serialization':return {total:2,list:[{...item(41),tags:window.rankData?['韩漫']:[]},item(42)]}
    case 'get_categories':return {categories:window.rankData?[{id:9,slug:'hanman',name:'韩漫',subCategories:[],totalAlbums:7}]:[],blocks:[]}
    case 'search':
     if(window.pauseSearch)await new Promise(resolve=>window.resumeSearch=resolve)
     return {SearchResult:{total:window.detailTags?160:1,content:[{...item(77),tags:window.rankData?['韓漫']:[]}]}}
    case 'get_comic':return {...item(a.aid),tags:window.detailTags||[],author:['小林'],works:[],actors:[],related_list:[],chapterInfos:[{chapterId:11,chapterTitle:'第一话'}],description:'测试',is_favorite:a.aid===88&&!window.removed}
    case 'open_reader_by_id':case 'open_comic_reader':return {title:'旅行日记',chapters:[{token:1,title:'第一话',chapterId:11,online:false,pageCount:3}]}
    case 'get_novel_list':return {total:1,list:[{id:101,name:'小说示例',author:'青川'}]}
    case 'search_novels':return {total:1,list:[{id:102,name:'标签结果',author:'青川'}]}
    case 'get_comments':case 'get_novel_comments':
     return {total:31,list:[{CID:String(a.page),nickname:'读者',content:'第'+a.page+'页留言',replys:[{CID:'99',nickname:'作者',content:'嵌套回复'}]}]}
    case 'get_novel_detail':return {id:101,name:'小说示例',tags:['科幻'],series:[{NCID:'901',title:'第一章'}]}
    case 'get_novel_chapter':return {content:'测试正文内容',title:'第一章'}
    default:return []
   }
  }}
 },process.argv.includes('--ai'))
 const resources=process.argv.includes('--resources')?require('./verify-android-resources.cjs'):null
 const recovery=process.argv.includes('--recovery')?require('./verify-android-recovery.cjs'):null
 if(recovery)await p.addInitScript(recovery.install)
 const ai=process.argv.includes('--update')?require('./verify-android-update.cjs'):process.argv.includes('--ai')?require('./verify-android-ai.cjs'):null
 if(ai)await p.addInitScript(ai.install)
 if(resources)await p.addInitScript(resources.install)
 const ranking=process.argv.includes('--ranking')?require('./verify-android-ranking.cjs'):null
 if(ranking)await p.addInitScript(data=>{window.rankData=data},ranking.data)
 if(process.argv.includes('--auth-refresh'))await p.addInitScript(()=>{window.isTauri=true;window.authTest=true})
 await p.goto('http://shelf.localhost/')
 const click=s=>p.getByRole('button',{name:s,exact:true}).first().click()
 const back=async()=>{await p.evaluate(()=>window.__jmBack());await p.waitForTimeout(260)}
 const wait=q=>p.locator(q).first().waitFor()
 const shot=async n=>p.screenshot({path:'src-tauri/target/'+n+'.png'})
 await wait('.feature')
 if(process.argv.includes('--auth-refresh')){
  await p.waitForFunction(()=>!!window.failBoot)
  await click('我的')
  const box=p.locator('.profile-box')
  const refresh=box.getByRole('button',{name:'刷新登录状态'})
  await box.getByText(/正在核实登录状态/).waitFor()
  await p.evaluate(()=>window.failBoot())
  await box.getByText('上次登录：模拟账号').waitFor()
  assert.equal(await box.locator('b').innerText(),'尚未登录')
  await refresh.click()
  await box.getByText('收藏 1 部').waitFor()
  await p.evaluate(()=>window.failRefresh=true)
  await refresh.click()
  await p.getByText('模拟登录核验失败').first().waitFor()
  assert.equal(await box.locator('b').innerText(),'模拟账号')
  await p.evaluate(()=>{window.failRefresh=false;window.rows[1].count=28})
  await refresh.click()
  await box.getByText('收藏 28 部').waitFor()
  await box.getByText('退出登录').click()
  await p.locator('.n-dialog button').filter({hasText:'退出登录'}).last().click()
  await box.getByText('尚未登录').waitFor()
  assert.equal(await refresh.count(),0)
  const actions=await p.evaluate(()=>calls.filter(([cmd])=>cmd==='mobile_accounts').map(([,a])=>a.action))
  assert.deepEqual(actions.filter(a=>a.kind==='restore').map(a=>a.uid??null),[null,'123','123','123'])
  assert(!actions.some(a=>['login','favorite','switch'].includes(a.kind)))
  assert.deepEqual(errors,[])
  console.log('PASS startup failure, last account, manual restore, failed refresh, count, logout isolation')
  return
 }
 if(process.argv.includes('--favorite-grid')){
  await p.evaluate(()=>{
   window.gridFixture=[
    {id:1,name:'短标题',author:'长作者名'.repeat(12)},
    {id:2,name:'LongTitle'.repeat(30),author:'小林'},
    {id:3,name:'普通标题',author:'远山'},
    {id:4,name:'超长中文标题'.repeat(25),author:''},
    {id:5,name:'Mixed混合'.repeat(30),author:'Author'.repeat(40)},
    {id:6,name:'短',author:'星'}
   ]
  })
  await p.locator('.profile-dot').click()
  await p.locator('.n-dialog input').first().fill('demo')
  await p.locator('.n-dialog input[type=password]').fill('offline-only')
  await p.locator('.n-dialog input[type=password]').press('Enter')
  await p.locator('.n-dialog').waitFor({state:'hidden'})
  await click('书架')
  await click('当前收藏')
  const cards=p.locator('.comic-grid > div > .comic-card:visible')
  await cards.nth(5).waitFor()
  for(const width of [360,391,430]){
   await p.setViewportSize({width,height:868})
   for(const effect of ['classic','modern','glass']){
    await p.evaluate(effect=>{
     document.documentElement.toggleAttribute('data-floating',effect!=='classic')
     document.documentElement.dataset.shelfEffect=effect
    },effect)
    const sizes=await cards.evaluateAll(nodes=>nodes.map(c=>{
     const box=c.getBoundingClientRect(),slot=c.parentElement.getBoundingClientRect()
     const title=c.querySelector('.title'),author=c.querySelector('.author')
     return {width:box.width,height:box.height,slot:slot.width,top:c.nextElementSibling.getBoundingClientRect().top,
      titleOverflow:title.scrollWidth-title.clientWidth,ellipsis:author&&author.scrollWidth>author.clientWidth&&getComputedStyle(author).textOverflow==='ellipsis'}
    }))
    assert.equal(sizes.length,6)
    for(const [i,s] of sizes.entries()){
     assert(Math.abs(s.width-s.slot)<1 && Math.abs(s.height-sizes[2].height)<1,JSON.stringify({width,effect,i,s}))
     assert(Math.abs(s.top-sizes[i-i%3].top)<1)
     assert(s.titleOverflow<=1)
    }
    assert(sizes[0].ellipsis && sizes[4].ellipsis)
   }
  }
  assert.deepEqual(errors,[])
  console.log('PASS current favorites grid: 3 widths x 3 effects, six title/author cases')
  return
 }
 if(process.argv.includes('--matrix')){
  await click('我的')
  await require('./verify-appearance-matrix.cjs')(p,true)
  assert.deepEqual(errors,[])
  return
 }
 if(process.argv.includes('--effects')){
  const nav=p.locator('.bottom-nav')
  const tab=async name=>{await nav.getByText(name,{exact:true}).click();await p.waitForTimeout(320)}
  await tab('我的')
  const style=()=>nav.evaluate(el=>getComputedStyle(el).backdropFilter)
  const choose=async name=>p.locator('.appearance .effects').getByRole('button',{name,exact:true}).click()
  await choose('经典')
  assert.equal(await nav.evaluate(el=>getComputedStyle(el).position),'static')
  await choose('现代悬浮')
  assert.equal(await style(),'none')
  assert.equal(await nav.evaluate(el=>getComputedStyle(el).position),'absolute')
  await choose('玻璃效果')
  assert.match(await style(),/blur/)
  await p.locator('.motion input').uncheck()
  assert.equal(await p.locator('.track').evaluate(el=>getComputedStyle(el).transitionDuration),'0s')
  await p.locator('.motion input').check()
  const root=p.locator('.slide:not([inert]) .screen-page')
  await root.evaluate(el=>el.scrollTop=el.scrollHeight)
  const bottom=async el=>el.evaluate(node=>node.getBoundingClientRect().bottom)
  const top=()=>nav.evaluate(node=>node.getBoundingClientRect().top)
  assert(await bottom(root.locator('.about'))<=await top())
  await tab('AI 搜索')
  await p.setViewportSize({width:360,height:500})
  await root.locator('form input').focus()
  assert(await bottom(root.locator('form'))<=await top())
  await p.setViewportSize({width:391,height:868})
  await tab('发现')
  assert.equal(await root.locator('.comic-card').first().evaluate(el=>getComputedStyle(el).backdropFilter),'none')
  if(process.env.QA_SHOTS) await p.screenshot({path:process.env.QA_SHOTS+'/mobile-effects.png'})
  assert.deepEqual(errors,[])
  console.log('PASS mobile effects, last row, short viewport AI input and motion toggle')
  if(!process.argv.includes('--swipe')) return
 }
 if(process.argv.includes('--swipe')){
  await require('./verify-android-swipe.cjs')({p,assert,back,wait,click})
  assert.deepEqual(errors,[])
  return
 }
 if(process.argv.includes('--defaults')){
  await click('书架');await click('收藏总览')
  const images=p.getByLabel('联网加载封面')
  assert(await images.isChecked())
  await images.uncheck()
  await click('AI 搜索')
  const cloud=p.locator('.ai .options').getByLabel('云端 AI')
  const covers=p.getByLabel('联网补封面')
  for(const [name,aiOn,local] of [['本地',false,true],['在线',true,false],['综合',true,true],['个性推荐',true,false],['本地',false,true]]){
   await p.locator('.ai nav').getByText(name,{exact:true}).click()
   for(let i=0;i<2;i++){
    assert.equal(await cloud.isChecked(),aiOn)
    assert.equal(await covers.count(),Number(local))
    if(local){
     assert(await covers.isChecked())
     assert(!await p.locator('.ai .options').getByLabel('向量',{exact:true}).isChecked())
     await covers.uncheck()
    }
    await cloud.setChecked(!aiOn)
    if(!i)await click('新对话')
   }
  }
  assert.deepEqual(await p.evaluate(()=>calls.filter(([k])=>k==='ai_request')),[])
  assert.deepEqual(errors,[])
  return
 }
 if(process.argv.includes('--advanced')){
  await p.locator('button[aria-label="搜索"]').first().click()
  await require('./verify-search-flow.cjs')(p,true,back)
  assert.deepEqual(errors,[])
  return
 }
 if(process.argv.includes('--following')){
  await require('./verify-android-following.cjs')({p,assert,back,wait,click,shot})
  assert.deepEqual(errors,[])
  return
 }
 if(process.argv.includes('--author-transfer')){
  const test=require('./verify-author-transfer.cjs')
  await test.install(p)
  await click('我的');await wait('.about')
  await p.locator('.profile-box button').click()
  await p.locator('.n-dialog input').first().fill('demo')
  await p.locator('.n-dialog input[type=password]').fill('offline-only')
  await p.locator('.n-dialog input[type=password]').press('Enter')
  await p.getByText('模拟账号',{exact:true}).first().waitFor()
  await test.run(p,'123')
  assert.deepEqual(errors,[])
  return
 }
 if(process.argv.includes('--visibility')){
  await require('./verify-android-visibility.cjs')({p,assert,wait,click,back,shot})
  assert.deepEqual(errors,[])
  return
 }
 if(process.argv.includes('--palette')){
  await wait('.discover-tabs')
  await click('我的');await wait('.about')
  await p.locator('.appearance .effects button').first().click()
  for(const [name,hex,dark] of [['经典浅色',0xffffff,false],['经典深色',0x18191e,true],['午夜黑粉',0x120f16,true],['晨雾白青',0xf3fbfa,false]]){
   await click(name)
   const expected='rgb('+[hex>>16,(hex>>8)&255,hex&255].join(', ')+')'
   assert.deepEqual(await p.evaluate(()=>window.systemPalette),[hex,dark])
   for(const sel of ['.shell','.top-bar','.bottom-nav'])
    assert.equal(await p.locator(sel).evaluate(el=>getComputedStyle(el).backgroundColor),expected)
   const color=sel=>p.locator(sel).first().evaluate(el=>getComputedStyle(el).color)
   assert.notEqual(await color('.recovery.danger'),await color('.bottom-nav .chosen'))
   await p.locator('.profile-box button').click();await wait('.n-dialog')
   await p.waitForTimeout(350)
   assert.equal(await p.locator('.n-dialog input').count(),2)
   if(hex===0x120f16||hex===0xf3fbfa)
    assert.equal(await p.locator('.n-dialog').evaluate(el=>getComputedStyle(el).backgroundColor),dark?'rgb(33, 26, 38)':'rgb(255, 255, 255)')
   await back()
   await p.locator('.n-dialog').waitFor({state:'hidden'})
  }
  assert.deepEqual(errors,[])
  console.log('PASS mobile palette, navigation, danger, login and system bar bridge')
  return
 }
 if(process.argv.includes('--login-theme')){
  await click('我的');await wait('.about')
  for(const dark of [true,false]){
   await p.locator('.swatches').getByRole('button',{name:dark?'经典深色':'经典浅色'}).click()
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
 if(ranking){await ranking.run({p,assert,wait,click});assert.deepEqual(errors,[]);return}
 if(recovery){await recovery.run({p,assert,wait,click,back});assert.deepEqual(errors,[]);return}
 if(ai){await ai.run({p,assert,wait,click,back,shot});assert.deepEqual(errors,[]);return}
 if(resources){await resources.run({p,assert,wait,click,back,shot});assert.deepEqual(errors,[]);return}
 async function checkReadOnlyComments(){
  await p.locator('.pushed').last().getByRole('button',{name:'评论',exact:true}).tap()
  const drawer=p.locator('.n-drawer:visible')
  await drawer.getByText('第1页留言').tap()
  await drawer.getByText('嵌套回复').tap()
  assert.equal(await drawer.locator('textarea, .cursor-pointer').count(),0)
  assert.deepEqual(await drawer.locator('.comment-read-only').evaluateAll(nodes=>nodes.map(n=>getComputedStyle(n).userSelect)),['none','none'])
  await drawer.getByRole('button',{name:'下一页'}).tap()
  await drawer.getByText('第2页留言').waitFor()
  assert(!await p.evaluate(()=>calls.some(([k])=>k==='send_comment')))
  await back()
  await drawer.waitFor({state:'hidden'})
 }
 await shot('a8home')
 await click('换一批 ↻')
 await click('排行榜')
 for(const label of ['日榜','周榜','月榜','每周必看']){await click(label);await wait('.comic-card')}
 await click('连载');await wait('.comic-card')
 await p.locator('.comic-card').first().click();await wait('button.read')
 await checkReadOnlyComments()
 await p.locator('button.read').first().click();await wait('.reader img')
 await back();await back();await click('小说');await wait('.search-form')
 await p.locator('.slide:not([inert]) .comic-card').first().click();await wait('button.read');await checkReadOnlyComments();await p.locator('button.read').first().click();await wait('.novel-paragraph')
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
 await p.locator('.profile-box .ref-primary').click()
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
