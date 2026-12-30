// Synthetic archive and offline IPC. No real keys or site requests.
exports.install=()=>{
  addEventListener('DOMContentLoaded',()=>{
    const invoke=window.__TAURI_INTERNALS__.invoke
    const item=(id,name)=>({id,name,author:'远山',tags:['青春']})
    const book=title=>({title,author:'远山',tags:['青春'],customTags:['治愈'],sources:{101:{favorite:{confirmed:true},customTags:[]}}})
    window.library={revision:'ai',archive:{accounts:{101:{username:'模拟'}},comics:{1:book('夏日旅行'),4:book('星空')},notes:{1:{alias:'夏天',description:'海边电车'}}}}
    window.rows=[{uid:'123',name:'模拟账号',count:1}]
    window.requests=[]
    window.__TAURI_INTERNALS__.invoke=async(cmd,a)=>{
      if(cmd==='ai_key')return a.key!==''
      if(cmd==='ai_cancel')return
      if(cmd==='ai_request'){
        requests.push(a.request)
        if(window.delay)return new Promise(resolve=>window.release=()=>resolve({text:'{"term":"迟到"}'}))
        if(window.failure)throw window.failure
        return a.request.kind==='embedding'?{vectors:[Array(1024).fill(0.1)]}:{text:'{"term":"旅行"}'}
      }
      if(cmd==='mobile_index'){
        const {op,spec,keys}=a.job
        if(op==='pick'||op==='inspect'){
          if(window.bad)throw 'mismatch'
          const digest=async text=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode('标题：'+text))),n=>n.toString(16).padStart(2,'0')).join('')
          return {spec:{...spec,fields:['title']},token:'preview',keys:['1:'+await digest('夏日旅行'),'4:'+await digest('星空')]}
        }
        if(op==='similar'||op==='query')return [[keys[1],0.91]]
        window.indexOp=op
        return
      }
      if(cmd==='search')return {SearchResult:{content:[item(1,'夏日旅行'),item(77,'旅行日记'),item(77,'重复'),{...item(78,'已收藏'),isFavorite:true}]}}
      return invoke(cmd,a)
    }
  })
}
exports.run=async({p,assert,wait,click,back,shot})=>{
  const tab=async name=>{await click(name);await p.waitForTimeout(380)}
  const send=async q=>{await p.locator('.ai form input').fill(q);await click('发送')}
  const text=()=>p.locator('.ai .feed').innerText()
  assert.deepEqual(await p.locator('.bottom-nav button').allTextContents(),['发现','书架','AI 搜索','本地','我的'])
  await tab('我的')
  await p.getByRole('switch').check()
  await p.reload();await wait('.feature')
  assert(await p.evaluate(()=>document.documentElement.classList.contains('night')&&getComputedStyle(document.querySelector('.bottom-nav')).backgroundColor==='rgb(24, 25, 30)'))
  await tab('本地');await click('历史');await wait('.meta-row')
  await p.evaluate(()=>{
    const el=document.querySelector('.slide:not([inert]) .screen-page')
    for(const [type,x] of [['touchstart',70],['touchmove',290],['touchend',290]]){
      const point=new Touch({identifier:5,target:el,clientX:x,clientY:380})
      el.dispatchEvent(new TouchEvent(type,{bubbles:true,cancelable:true,touches:type==='touchend'?[]:[point],changedTouches:[point]}))
    }
  })
  await p.locator('.bottom-nav .chosen').filter({hasText:'AI 搜索'}).waitFor()
  await p.waitForTimeout(380);await shot('a84-night')
  assert(await p.evaluate(()=>document.querySelector('.ai form').getBoundingClientRect().bottom<=document.querySelector('.bottom-nav').getBoundingClientRect().top))
  assert.equal(await p.locator('.recent-list button').count(),0)
  const center=await p.locator('.ai form').boundingBox()
  assert(center.y>290&&center.y<515)
  for(let i=1;i<=12;i++)await send('旅行'+i)
  await click('新对话')
  const recent=p.locator('.recent-list button')
  const expected=Array.from({length:10},(_,i)=>'旅行'+(12-i))
  assert.deepEqual(await recent.allTextContents(),expected)
  assert.deepEqual(await p.evaluate(()=>JSON.parse(localStorage['mobile.ai.questions.v1.guest'])),expected)
  assert(await p.locator('.recent-list').evaluate(el=>el.scrollHeight>el.clientHeight))
  await shot('a841-recent')
  for(const [width,height] of [[320,568],[391,470],[412,915]]){
    await p.setViewportSize({width,height})
    await p.waitForTimeout(120)
    assert(await p.evaluate(()=>{
      const form=document.querySelector('.ai form').getBoundingClientRect()
      const area=document.querySelector('.recent-list')
      return form.top>0 && form.bottom<innerHeight && area.clientHeight>0 && area.scrollWidth<=area.clientWidth+1
    }))
  }
  await p.setViewportSize({width:391,height:868})
  await p.reload();await wait('.feature');await tab('AI 搜索')
  assert.deepEqual(await recent.allTextContents(),expected)
  await recent.nth(3).click()
  assert.equal(await p.locator('.question').innerText(),'旅行9')
  await click('新对话');assert.equal(await recent.first().innerText(),'旅行9')
  assert.equal(await recent.count(),10)
  await p.locator('.recent-head button').click();assert.equal(await recent.count(),0)
  await send('海边电车');await wait('.hit')
  await p.waitForFunction(()=>document.querySelector('.poster img')?.naturalWidth>0)
  assert((await p.locator('.poster img').first().getAttribute('src')).includes('/cached-cover/1'))
  await p.getByLabel('联网补封面').check()
  assert((await p.locator('.poster img').first().getAttribute('src')).includes('/cover/1'))
  await p.getByLabel('联网补封面').uncheck()
  await p.locator('.poster img').first().dispatchEvent('error')
  assert(await p.locator('.poster img').first().isHidden())
  assert((await p.locator('.poster').first().innerText()).includes('1'))
  assert((await text()).includes('夏天'))
  assert.equal(await p.locator('.ai form input').getAttribute('placeholder'),'输入关键词或问题')
  await send('只看 青春');assert.equal(await p.locator('.hit').count(),2)
  await click('找相似');await p.getByText('向量相似度 0.91').waitFor()
  await p.locator('.hit button').first().click();await wait('button.read');await back()
  assert.equal(await p.locator('.hit').count(),3)
  assert(await p.locator('.feed').evaluate(el=>el.scrollHeight>el.clientHeight))
  await shot('a841-results')
  await click('在线');await send('旅行');await wait('.hit')
  assert.equal(await p.locator('.hit').count(),1)
  assert((await p.locator('.poster img').first().getAttribute('src')).includes('/cover/77'))
  await click('综合');await send('旅行');await wait('.hit')
  assert.equal(await p.locator('.hit').count(),2);assert((await text()).includes('本地 · 在线'))
  await click('个性推荐');await send('青春');await wait('.hit')
  assert((await text()).includes('同作者'));await send('青春');assert.equal(await p.locator('.hit').count(),1)
  assert.equal(await p.evaluate(()=>requests.length),0)
  await p.locator('.ai nav button').first().click()
  await p.locator('.ai .model-link').click()
  const panel=p.locator('.ai .models')
  await panel.locator('input[type=password]').fill('synthetic-only')
  await panel.getByText('保存',{exact:true}).click()
  assert(!await p.evaluate(()=>JSON.stringify(localStorage).includes('synthetic-only')))
  await click('测试连接');await panel.getByText('连接成功').waitFor()
  await click('清除密钥');await panel.getByText('此地址的密钥已清除').waitFor()
  await panel.locator('select').selectOption({label:'Embedding 向量'})
  await click('测试连接');await panel.getByText('连接成功').waitFor()
  assert.deepEqual(await p.evaluate(()=>requests.map(r=>r.kind)),['chat','embedding'])
  await click('导入桌面索引');await wait('.ai .models [role=status]')
  await click('取消');assert.equal(await p.evaluate(()=>window.indexOp),'cancel')
  await click('导入桌面索引');await click('确认替换索引')
  assert.equal(await p.evaluate(()=>window.indexOp),'confirm')
  await p.evaluate(()=>window.bad=true);await click('检查索引')
  assert((await text()).includes('维度与索引不同'))
  await p.evaluate(()=>window.bad=false)
  await p.locator('.ai .model-link').click()
  await p.locator('.options input').nth(1).check();await send('星空')
  await p.getByText('向量相似度 0.91').waitFor()
  await click('新对话');await p.locator('.options input').first().check()
  await send('出门玩');await wait('.hit');assert((await text()).includes('夏天'))
  await click('新对话')
  await p.locator('.options input').first().check()
  const count=await p.evaluate(()=>requests.length)
  await recent.first().click();await wait('.hit')
  assert.equal(await p.evaluate(()=>requests.length),count+1)
  assert.deepEqual(await p.evaluate(()=>JSON.parse(requests.at(-1).input)),['出门玩'])
  await p.evaluate(()=>window.failure='http429');await send('旅行')
  assert((await text()).includes('请求过多'))
  for(const [code,label] of [['http401','密钥失效'],['timeout','请求超时'],['network','连接失败'],['noKey','请先保存']]){
    await p.evaluate(code=>window.failure=code,code);await click('重试')
    assert((await text()).includes(label))
  }
  await p.evaluate(()=>{window.failure='';window.delay=true})
  await send('中止');await click('停止');await p.evaluate(()=>release())
  assert((await text()).includes('已停止'))
  await send('旧请求');await click('综合');await p.evaluate(()=>release())
  assert(!(await text()).includes('迟到'))
  await p.locator('.options input').first().check()
  await send('账号隔离');await tab('我的');await click('切换')
  await p.locator('.profile-box b').filter({hasText:'模拟账号'}).waitFor()
  await p.evaluate(()=>release());await tab('AI 搜索')
  assert(!(await text()).includes('账号隔离'))
  assert.equal(await recent.count(),0)
  assert(await p.evaluate(()=>JSON.parse(localStorage['mobile.ai.questions.v1.guest'])[0]==='账号隔离'))
  assert(!await p.evaluate(()=>JSON.stringify(requests).includes('海边电车')))
  console.log('PASS 10 questions, replay, scroll, thumbnail routing, isolation, theme reload, five tabs, history, four modes, follow-up, dedup, detail return, index, similarity, privacy, rate, stop and stale replies')
}
