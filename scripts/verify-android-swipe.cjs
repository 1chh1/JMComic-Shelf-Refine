// Offline touch smoke test for the active root screen.
module.exports=async({p,assert,back,wait,click})=>{
 const cdp=await p.context().newCDPSession(p)
 const root=p.locator('.slide:not([inert])')
 const settle=()=>p.waitForTimeout(310)
 const tab=async name=>{await p.locator('.bottom-nav').getByText(name,{exact:true}).click();await settle()}
 const swipe=async(right=false,y=405)=>{
  const touch=(type,x)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:x?[{x,y}]:[]})
  await touch('touchStart',right?65:320)
  await touch('touchMove',195)
  await touch('touchMove',right?320:65)
  await touch('touchEnd')
  await p.waitForTimeout(205)
 }
 const check=async(name)=>assert.equal(await root.locator('.discover-tabs .active,.ai nav .selected,.screen > .tabs:first-child .active').first().innerText(),name)
 await swipe(true);await check('推荐')
 for(const kind of ['edge','vertical','multi','cancel','jitter']){
  await root.locator('.screen-page').evaluate((el,kind)=>{
   const fire=(type,x,y,extra=false)=>{
    const point=new Touch({identifier:1,target:el,clientX:x,clientY:y})
    const touches=type==='touchend'||type==='touchcancel'?[]:[point]
    if(extra)touches.push(new Touch({identifier:2,target:el,clientX:200,clientY:y}))
    el.dispatchEvent(new TouchEvent(type,{bubbles:true,cancelable:true,touches,changedTouches:[point]}))
   }
   fire('touchstart',kind==='edge'?388:320,400)
   fire('touchmove',kind==='jitter'?309:90,kind==='vertical'?720:405,kind==='multi')
   fire(kind==='cancel'?'touchcancel':'touchend',90,405)
  },kind)
  await check('推荐')
 }
 await swipe(false,195);await check('推荐') // horizontal carousel
 await swipe();await check('排行榜');await wait('.ref-pair')
 await swipe();await check('连载')
 await swipe();await check('小说')
 await p.setViewportSize({width:320,height:700})
 assert(await root.locator('.search-form').evaluate(el=>el.scrollWidth<=el.clientWidth))
 await p.setViewportSize({width:391,height:868})
 assert.equal(await p.locator('.pushed').count(),0)
 await root.locator('.comic-card').first().click()
 await p.locator('.pushed .tag').first().click()
 await wait('.pushed .comic-card')
 assert.equal(await p.locator('.pushed .search-input').inputValue(),'科幻')
 await back();await p.locator('button.read').first().click();await wait('.novel-paragraph')
 await back();await back();await check('小说')
 assert.equal(await root.locator('.search-input').inputValue(),'')
 await swipe();await check('关注的作品')
 await swipe();await check('关注的作品')
 await swipe(true);await check('小说')
 await tab('书架');await swipe(true);await check('收藏总览')
 for(const name of ['当前收藏','临时收藏','我的关注']){await swipe();await check(name)}
 await tab('AI 搜索');await swipe();await check('在线')
 await root.getByLabel('云端 AI').uncheck()
 await p.evaluate(()=>window.pauseSearch=true)
 await root.locator('form input').fill('旅行');await click('发送')
 await p.waitForFunction(()=>!!window.resumeSearch)
 await swipe();await check('在线')
 await p.evaluate(()=>{window.pauseSearch=false;window.resumeSearch()})
 await wait('.ai [aria-label=发送]')
 await swipe();await check('综合');await swipe();await check('个性推荐')
 await tab('本地');await swipe();await check('画廊');await swipe();await check('历史')
 await tab('我的');await swipe(true)
 assert.equal(await p.locator('.bottom-nav .chosen').innerText(),'我的')
 console.log('PASS root boundaries, carousel, secondary tabs, novel tag/reader/back, AI busy guard')
}
