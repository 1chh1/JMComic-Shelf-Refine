// Offline only: synthetic accounts, credits, thumbnails and native return callbacks.
module.exports=async({p,assert,back,wait,click,shot})=>{
 p.setDefaultTimeout(5000)
 await p.route('http://comic.localhost/cover/**',route=>{
   const id=+new URL(route.request().url()).pathname.split('/').at(-1)
   const [a,b,c]=[['#bfe3e2','#427d97','#153d54'],['#f8cea6','#d17461','#673750'],['#e0daed','#8b85b0','#423065'],['#cde0bc','#629484','#26494b'],['#ffdfa8','#dc9855','#6b4044']][id%5]
   const body=`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 150 200" width="300" height="400"><rect width="150" height="200" fill="${a}"/><circle cx="${30+id%91}" cy="${54+id%40}" r="23" fill="#fff5d5"/><path d="M0 120L${17+id%56} ${60+id%57}L118 135L150 97V200H0Z" fill="${b}"/><path d="M0 ${114+id%37}Q80 166 150 ${105+id%38}V200H0Z" fill="${c}"/><path d="M0 165Q65 150 150 166M0 180Q50 163 150 179" stroke="${a}" fill="none" opacity=".45"/><text x="12" y="20" fill="${c}" font-size="10" letter-spacing="2">VOL. ${id%100}</text></svg>`
   return route.fulfill({headers:{'Access-Control-Allow-Origin':'*'},contentType:'image/svg+xml',body})
 })
 await p.evaluate(()=>{
   const api=window.__TAURI_INTERNALS__,original=api.invoke
   const names=['南风绘社','小岛晴','千川','微光','青禾','水月','非常非常长的作者名及合作社团 Studio With Spaces','秋空','银河','山岛']
   const authors=names.map((name,i)=>({name,followedAt:100-i}))
   window.changes=[]
   api.invoke=async(cmd,a)=>{
     if(cmd==='author_following'){
       const r=a.request
       if(r.action==='set'){
         changes.push([a.uid,r.name,r.following])
         if(r.following)authors.unshift({name:r.name,followedAt:500})
         else authors.splice(authors.findIndex(x=>x.name===r.name),1)
       }
       return {uid:a.uid,version:1,authors:structuredClone(authors)}
     }
     if(cmd==='author_works'){
       const k=names.indexOf(a.name)
       const titles=['海岸线','晚风集','远山来信','风的旅人','月亮湾','向海去','岛屿日记','旧车站','晴空下','北极星']
       const n=k===1?2:k===0?36:8
       return {total:n,content:Array.from({length:n},(_,i)=>({id:k<=1&&i===0?99001:90000-k*100-i,
         author:k<=1&&i===0?'南风绘社 / 小岛晴':a.name,name:titles[(i+1+k)%10],updateAt:1798000000-i*86400})).reverse()}
     }
     const result=await original(cmd,a)
     if(cmd==='get_comic')result.author=a.aid===99001?['南风绘社','新作者']:['独立作者']
     return result
   }
 })
 const tap=(root,name)=>root.getByRole('button',{name,exact:true}).first().tap()
 const root=p.locator('.slide:not([inert]) .screen-page')
 const top=p.locator('.pushed:visible .screen-page')
 const rows=root.locator('.author-row')
 const offset=loc=>loc.evaluate(el=>el.scrollTop)
 const settle=()=>p.waitForTimeout(370)
 const reset=async loc=>{await loc.evaluate(el=>el.scrollTop=0);await settle()}
 const checkWidth=async loc=>assert(await loc.evaluate(el=>el.scrollWidth<=el.clientWidth+1 &&
  [...el.querySelectorAll('.discover-tabs, .byline, .follow-tools, .follow-books, .author-row')].every(n=>n.scrollWidth<=n.clientWidth+1)))
 await click('关注的作品')
 await root.getByText('请登录以查看当前账号的关注列表').waitFor()
 await back();await wait('.feature')
 await click('我的');await settle()
 await p.locator('.profile-box button').click();await wait('.n-dialog')
 await p.locator('.n-dialog input').first().fill('demo')
 await p.locator('.n-dialog input[type=password]').fill('offline-only')
 await p.locator('.n-dialog input[type=password]').press('Enter')
 await wait('.profile-box b');await p.getByText('模拟账号',{exact:true}).first().waitFor()
 await click('书架');await settle();await click('我的关注')
 await rows.first().locator('article:nth-child(3)').waitFor()
 await settle()
 assert.equal(await rows.first().locator('article').count(),3)
 assert.equal(await rows.nth(1).locator('article').count(),2)
 assert.equal(await rows.last().locator('article').count(),0)
 assert.deepEqual(await root.locator('.shelf-tabs .active').allTextContents(),['我的关注'])
 await p.locator('.n-message').first().waitFor({state:'hidden'})
 await shot('android-following')
 await tap(root,'导入 / 导出');await wait('.transfer-sheet')
 await back();assert.equal(await p.locator('.sheet-mask').count(),0)
 await root.getByRole('searchbox').fill('小岛')
 assert.equal(await rows.count(),1)
 await root.getByRole('searchbox').fill('')
 await rows.first().locator('.author-name').tap()
 await top.locator('.follow-books article').first().waitFor()
 assert.equal(await top.locator('article').count(),30)
 await tap(top,'加载更多');assert.equal(await top.locator('article').count(),36)
 await reset(top)
 await top.locator('.comic-card').first().tap()
 await wait('.hero-meta .mobile-follow')
 await top.locator('.mobile-follow').tap()
 await wait('.author-choice');await back()
 assert.equal(await p.locator('.sheet-mask').count(),0)
 await top.locator('.mobile-follow').tap()
 await p.locator('.author-choice').filter({hasText:'新作者'}).tap()
 await top.getByText('已关注 2/2').waitFor()
 await top.locator('.mobile-follow').tap()
 await p.locator('.author-choice').filter({hasText:'新作者'}).tap()
 await wait('.confirm-buttons');await back()
 assert.equal(await p.evaluate(()=>changes.length),1)
 await top.locator('.mobile-follow').tap()
 await p.locator('.author-choice').filter({hasText:'新作者'}).tap()
 await tap(p.locator('.confirm-buttons'),'取消关注')
 await top.getByText('已关注 1/2').waitFor()
 await back();await top.locator('.follow-books').waitFor()
 await top.locator('.comic-card').nth(20).scrollIntoViewIfNeeded()
 const at=await offset(top);assert(at>0)
 await top.locator('.comic-card').nth(20).tap()
 await top.locator('.mobile-follow').tap()
 await top.getByText('已关注',{exact:true}).waitFor()
 await top.locator('.mobile-follow').tap()
 await tap(p.locator('.confirm-buttons'),'取消关注')
 await top.locator('button.read').first().tap();await wait('.reader img')
 await back();await top.locator('.hero-meta').waitFor()
 await back();await top.locator('.follow-books').waitFor()
 assert(Math.abs(await offset(top)-at)<4)
 await p.locator('.top-bar [aria-label="返回"]').tap()
 await rows.nth(4).scrollIntoViewIfNeeded();await rows.nth(4).locator('.comic-card').first().waitFor()
 const old=await offset(root);assert(old>0)
 await tap(rows.nth(4),'全部作品');await top.locator('h2').waitFor()
 await back();assert(Math.abs(await offset(root)-old)<4)
 await reset(root)
 assert.deepEqual(await p.evaluate(()=>changes),[['123','新作者',true],['123','新作者',false],['123','独立作者',true],['123','独立作者',false]])
 for(const width of [320,360,430,780]){
  await p.setViewportSize({width,height:width>500?391:780});await settle()
  await checkWidth(root)
  const count=await rows.first().locator('article').count()
  assert.equal(count,width>500?6:width>=430?4:3)
 }
 await p.setViewportSize({width:391,height:868});await settle()
 await back();assert.equal(await rows.count(),0)
 await click('我的关注');await settle()
 const session=await p.context().newCDPSession(p)
 const touch=(type,x)=>session.send('Input.dispatchTouchEvent',{type,touchPoints:x?[{x,y:405}]:[]})
 await touch('touchStart',60);await touch('touchMove',180);await touch('touchMove',320);await touch('touchEnd')
 await settle();assert.equal(await root.locator('.shelf-tabs .active').innerText(),'临时收藏')
 await click('发现');await settle();await root.locator('.discovery-tabs').waitFor()
 await click('关注的作品');await root.locator('.follow-books').waitFor();await settle()
 assert.deepEqual(await root.locator('.discovery-tabs .active').allTextContents(),['关注的作品'])
 await root.locator('.discovery-tabs .refresh').tap()
 await root.locator('.discovery-tabs .refresh:enabled').waitFor()
 const ids=await root.locator('article[data-jm]').evaluateAll(els=>els.map(e=>+e.dataset.jm))
 assert.deepEqual(ids,[...new Set(ids)].sort((a,b)=>b-a))
 assert.equal(await root.locator('[data-jm="99001"] .credit').count(),2)
 await shot('android-follow-feed')
 await root.locator('.credit').first().tap();await top.locator('.follow-books').waitFor()
 await back();await root.locator('.follow-books').waitFor()
 await root.locator('.comic-card').nth(19).scrollIntoViewIfNeeded()
 const feedTop=await offset(root)
 await root.locator('.comic-card').nth(19).tap();await wait('.hero-meta')
 await back();assert(Math.abs(await offset(root)-feedTop)<4)
 await reset(root)
 await click('我的');await settle()
 await p.locator('.swatches').getByRole('button',{name:'经典深色'}).click()
 await click('发现');await settle()
 await p.setViewportSize({width:320,height:720});await settle()
 await checkWidth(root);await shot('android-follow-dark')
 await back();await wait('.feature');await checkWidth(root)
 assert.equal(await p.locator('.bottom-nav button').count(),5)
 assert.deepEqual(await p.evaluate(()=>calls.filter(([k,a])=>['toggle_favorite','ai_request'].includes(k) ||
   (k==='mobile_accounts' && a.action.kind==='favorite') ||
   (k==='mobile_library' && a.action.kind!=='load')).map(([k])=>k)),[])
 console.log('PASS Android following: guest, rows, author details, reader, native back, swipe, sheets, names, history, account, feed, dark and widths')
}
