// Synthetic archive and offline IPC. No real keys or site requests.
if(require.main===module){
  process.argv.push('--ai')
  require('./verify-android-8.cjs')
}
exports.install=()=>{
  addEventListener('DOMContentLoaded',()=>{
    const invoke=window.__TAURI_INTERNALS__.invoke
    const item=(id,name)=>({id,name,author:'远山',tags:['青春']})
    const book=title=>({title,author:'远山',tags:['青春'],customTags:['治愈'],sources:{101:{favorite:{confirmed:true},customTags:[]}}})
    window.library={revision:'ai',archive:{accounts:{101:{username:'私有账户样本'}},comics:{1:book('夏日旅行'),4:book('星空'),5:{...book('无关书目样本'),author:'另一作者',tags:[],customTags:[]}},notes:{1:{alias:'夏天',description:'海边电车'}}}}
    window.rows=[{uid:'123',name:'模拟账号',count:1}]
    window.requests=[]
    window.cancelled=[]
    window.site=[]
    window.details=[]
    window.inFlight=window.peak=0
    const saved=new Set()
    const delay=()=>new Promise(resolve=>setTimeout(resolve,25))
    window.__TAURI_INTERNALS__.invoke=async(cmd,a)=>{
      if(cmd==='mobile_library'&&a.action.kind==='load'&&window.pauseLibrary){
        await new Promise(resolve=>window.resumeLibrary=resolve)
      }
      if(cmd==='ai_key'){
        if(!a.base.startsWith('https://'))throw 'address'
        const slot=a.base+':'+!!a.embedding
        if(a.key!==null)a.key?saved.add(slot):saved.delete(slot)
        return saved.has(slot)
      }
      if(cmd==='ai_cancel'){cancelled.push(a.id);return}
      if(cmd==='ai_request'){
        const r=a.request
        requests.push(r)
        if(window.delay)return new Promise(resolve=>window.release=()=>resolve({text:'{"queries":["迟到"],"terms":["旅行"]}'}))
        if(window.failure)throw window.failure
        if(r.kind==='embedding')return {vectors:[Array(1024).fill(0.1)]}
        if(r.input==='连接测试')return {text:'{"ok":true}'}
        const ranking=r.system.includes('"results"')
        if(ranking&&window.emptyRank)return {text:'{"results":[]}'}
        if(window.mountain){
          if(!ranking)return {text:JSON.stringify({queries:[window.mountain]})}
          const rows=JSON.parse(r.input).rows
          const match=rows.find(row=>row.title.includes(window.mountain))
          return {text:JSON.stringify({results:match?[{ref:match.ref}]:[]})}
        }
        if(ranking&&window.badRank)return {text:'{"results":[{"ref":999}]}'}
        const answer=ranking?{results:[{ref:1,reason:'简明理由'},{ref:1},{ref:999}]}:
          r.system.includes('"queries"')?{queries:['海风','海風','潮汐','旅路','第五词'],year:2022,month:8,
            authors:['远山'],exclude:['排除项'],sort:window.sort,limit:10}:{terms:['旅行'],limit:10}
        return {text:'<think>{"results":[]}</think>\n'+JSON.stringify(answer),tokens:12}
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
      if(cmd==='search'){
        site.push(a)
        window.peak=Math.max(peak,++window.inFlight)
        await delay()
        window.inFlight--
        if(window.mountain)return {SearchResult:{content:[item(99,'森林露营'),item(100,'雪峰攀登'),item(101,'山岳旅行')]}}
        const basic=[item(1,'夏日旅行'),item(77,'旅行日记'),item(77,'重复'),{...item(78,'已收藏'),isFavorite:true},item(79,'屏蔽作品')]
        if(window.extra)basic.push(item(80,'新的旅程'))
        if(!window.rich)return {SearchResult:{content:basic}}
        const common=item(90,'绿野仙踪')
        const sparse=Array.from({length:10},(_,i)=>({...item(200+i,'稀疏'+i),tags:[]}))
        return {SearchResult:{content:a.keyword==='海风'?
          [item(91,'首词独有'),common,item(92,'排除项'),{...item(93,'其他作者'),author:'无名'},
           item(94,'屏蔽作品'),...sparse]:[common]}}
      }
      if(cmd==='get_comic'&&a.aid>=200){
        details.push(a.aid)
        return {id:a.aid,name:'详情',author:['远山'],tags:[a.aid===200?'屏蔽':'公开'],description:'公开简介'}
      }
      return invoke(cmd,a)
    }
  })
}
exports.run=async({p,assert,wait,click,back,shot})=>{
  const tab=async name=>{await click(name);await p.waitForTimeout(380)}
  const start=async q=>{await p.locator('.ai form input').fill(q);await click('发送')}
  const done=()=>p.locator('.ai form [aria-label=发送]').waitFor()
  const send=async q=>{await start(q);await done()}
  const cloud=()=>p.locator('.ai .options').getByLabel('云端 AI').check()
  const last=()=>p.locator('.ai article').last()
  const titles=()=>last().locator('.hit b').allTextContents()
  const calls=()=>p.evaluate(()=>requests)
  const rank=async()=>JSON.parse((await calls()).at(-1).input).rows
  const text=()=>p.locator('.ai .feed').innerText()
  assert.deepEqual(await p.locator('.bottom-nav button').allTextContents(),['发现','书架','AI 搜索','本地','我的'])
  await tab('我的')
  await p.locator('.swatches').getByRole('button',{name:'经典深色'}).click()
  await p.reload();await wait('.feature')
  assert.deepEqual(await p.evaluate(()=>[
    document.documentElement.classList.contains('night'),document.documentElement.dataset.shelfEffect,
    getComputedStyle(document.querySelector('.shell')).backgroundColor,
    getComputedStyle(document.querySelector('.bottom-nav')).backgroundColor
  ]),[true,'modern','rgb(24, 25, 30)','rgb(40, 41, 49)'])
  await tab('本地');await click('历史');await wait('.meta-row')
  await p.evaluate(()=>{
    const el=document.querySelector('.slide:not([inert]) .screen-page')
    for(const [type,x] of [['touchstart',70],['touchmove',290],['touchend',290]]){
      const point=new Touch({identifier:5,target:el,clientX:x,clientY:380})
      el.dispatchEvent(new TouchEvent(type,{bubbles:true,cancelable:true,touches:type==='touchend'?[]:[point],changedTouches:[point]}))
    }
  })
  await p.locator('.slide:not([inert]) .tabs .active').filter({hasText:'画廊'}).waitFor()
  await click('AI 搜索')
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
  await p.reload();await wait('.feature')
  await p.evaluate(()=>window.pauseLibrary=true)
  await tab('AI 搜索')
  assert.deepEqual(await recent.allTextContents(),expected)
  await recent.nth(3).click()
  await p.waitForFunction(()=>!!window.resumeLibrary)
  await p.evaluate(()=>{window.pauseLibrary=false;window.resumeLibrary()})
  await done()
  assert(!(await last().innerText()).includes('已停止'))
  assert.equal(await p.locator('.question').innerText(),'旅行9')
  await click('新对话');assert.equal(await recent.first().innerText(),'旅行9')
  assert.equal(await recent.count(),10)
  await p.locator('.recent-head button').click();assert.equal(await recent.count(),0)
  await send('海边电车');await wait('.hit')
  assert(await p.getByLabel('联网补封面').isChecked())
  await p.getByLabel('联网补封面').uncheck()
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
  await send('青春');assert.equal(await p.locator('.hit').count(),3)
  await click('找相似');await p.getByText('向量相似度 0.91').waitFor()
  await p.locator('.hit button').first().click();await wait('button.read');await back()
  assert.equal(await p.locator('.hit').count(),4)
  assert(await p.locator('.feed').evaluate(el=>el.scrollHeight>el.clientHeight))
  await shot('a841-results')
  await click('在线');await send('旅行')
  assert.deepEqual(await titles(),['旅行日记'])
  assert((await p.locator('.poster img').first().getAttribute('src')).includes('/cover/77'))
  assert.equal(await p.evaluate(()=>site.at(-1).sort),'View')
  await click('综合');await send('旅行')
  assert.deepEqual(await titles(),['夏天','旅行日记'])
  await click('个性推荐');await send('青春')
  assert.deepEqual(await titles(),['旅行日记'])
  await send('青春');assert.deepEqual(await titles(),['旅行日记'])
  assert.equal((await calls()).length,0)
  const local=()=>p.locator('.ai nav button').first().click()
  await local();await cloud();await send('旅行')
  assert((await text()).includes('请先保存对应 API Key'))
  assert.deepEqual(await titles(),['夏天'])
  assert.equal((await calls()).length,0)
  await click('在线');await cloud();await send('旅行')
  assert((await text()).includes('请先保存对应 API Key'))
  assert.deepEqual(await titles(),['旅行日记'])
  assert.equal((await calls()).length,0)
  await local()
  const toggle=()=>p.locator('.ai .model-link').click()
  const panel=p.locator('.ai .models')
  const provider=panel.getByLabel('服务商')
  const key=panel.locator('input[type=password]')
  const save=async()=>{
    await panel.getByText('保存',{exact:true}).click()
    await panel.getByText('配置与密钥已保存',{exact:true}).waitFor()
  }
  await toggle()
  assert.equal(await provider.locator('option').count(),7)
  assert.equal(await panel.locator('.privacy input:checked').count(),0)
  await key.fill('synthetic-only')
  await provider.selectOption({label:'通义千问 · 百炼'})
  assert.equal(await key.inputValue(),'')
  assert.equal(await panel.getByLabel('模型名').inputValue(),'qwen-plus')
  await key.fill('synthetic-only');await save()
  await click('测试连接');await panel.getByText('连接成功').waitFor()
  assert.equal((await calls()).at(-1).model,'qwen-plus')
  await click('清除密钥');await panel.getByText('此地址的密钥已清除').waitFor()
  await provider.selectOption({label:'自定义兼容接口'})
  await panel.getByLabel('服务地址').fill('http://invalid.example')
  await panel.getByLabel('模型名').fill('demo')
  await panel.getByText('保存',{exact:true}).click()
  await panel.locator('[role=status]').filter({hasText:'HTTPS'}).waitFor()
  await panel.getByLabel('服务地址').fill('https://example.org/v1')
  await panel.getByLabel('模型名').fill('demo')
  await key.fill('synthetic-only');await save()
  assert(!await p.evaluate(()=>JSON.stringify(localStorage).includes('synthetic-only')))
  await shot('ai-settings')
  await panel.getByLabel('模型用途').selectOption({label:'Embedding 向量'})
  await key.fill('vector-only');await save()
  await click('测试连接');await panel.getByText('连接成功').waitFor()
  assert.deepEqual((await calls()).map(r=>r.kind),['chat','embedding'])
  await click('导入桌面索引');await click('取消');assert.equal(await p.evaluate(()=>window.indexOp),'cancel')
  await click('导入桌面索引');await click('确认替换索引')
  assert.equal(await p.evaluate(()=>window.indexOp),'confirm')
  await p.evaluate(()=>window.bad=true);await click('检查索引')
  assert((await text()).includes('维度与索引不同'))
  await p.evaluate(()=>window.bad=false)
  await panel.getByLabel('模型用途').selectOption({label:'云端聊天'})
  assert.equal(await panel.getByLabel('模型名').inputValue(),'demo')
  await toggle()
  await p.locator('.ai .options').getByLabel('向量',{exact:true}).check();await send('星空')
  await p.getByText('向量相似度 0.91').waitFor()
  await click('新对话');await cloud()
  await send('出门玩')
  assert.deepEqual(await titles(),['夏天'])
  assert((await text()).includes('简明理由'))
  const rows=await rank()
  assert.deepEqual(rows,[{ref:1,title:'夏日旅行',author:'远山',tags:'青春',score:7}])
  assert((await calls()).slice(-2).every(r=>r.base==='https://example.org/v1'&&r.model==='demo'))
  await send('另一个独立问题')
  assert.equal((await calls()).at(-2).input,'另一个独立问题')
  await send('出门玩')
  await click('继续追问')
  await send('类似第一本')
  const follow=(await calls()).at(-2).input
  assert(follow.includes('出门玩')&&follow.includes('夏日旅行')&&!follow.includes('夏天'))
  await click('新对话');await cloud()
  const count=(await calls()).length
  await recent.first().click();await done()
  assert.equal((await calls()).length,count+2)
  assert.equal((await calls()).at(-2).input,'类似第一本')
  await click('继续追问')
  await p.evaluate(()=>window.failure='timeout')
  await send('不要把本次失败带入下一轮')
  assert.deepEqual(await titles(),[])
  assert((await last().innerText()).includes('保留原书单'))
  await p.evaluate(()=>window.failure='')
  await send('重新选')
  assert(!(await calls()).at(-2).input.includes('不要把本次失败带入下一轮'))
  assert((await calls()).at(-2).input.includes('类似第一本'))
  await click('改为独立提问')
  await send('旅行')
  assert.equal((await calls()).at(-2).input,'旅行')
  await p.locator('.ai .range summary').click()
  await p.locator('.ai .range [aria-label="收藏范围"]').selectOption('duplicates')
  assert.equal(await p.locator('.ai article').count(),0)
  const none=(await calls()).length
  await send('旅行')
  assert((await last().innerText()).includes('暂无可见'))
  assert.equal((await calls()).length,none)
  await p.locator('.ai .range [aria-label="收藏范围"]').selectOption('all')
  await p.locator('.ai .range [aria-label="检索来源账号"]').selectOption('101')
  await send('旅行')
  assert.deepEqual(await titles(),['夏天'])
  await p.locator('.ai .range [aria-label="检索来源账号"]').selectOption('')
  await p.locator('.ai .range summary').click()
  await p.locator('.ai .options').getByLabel('向量',{exact:true}).check()
  await send('旅行')
  await send('星空')
  const embedded=async()=>JSON.parse((await calls()).filter(r=>r.kind==='embedding').at(-1).input)
  assert.deepEqual(await embedded(),['星空'])
  await click('继续追问');await send('换个作者')
  assert.deepEqual(await embedded(),['星空\n换个作者'])
  await p.locator('.ai .options').getByLabel('向量',{exact:true}).uncheck()
  const fields=[['别名','alias','夏天'],['自定义标签','custom','治愈'],['个人备注','notes','海边电车']]
  for(const [label,field,value] of fields){
    await toggle()
    for(const [name] of fields)await panel.getByLabel(name,{exact:true}).setChecked(name===label)
    await save();await toggle();await cloud();await send('出门玩')
    assert.deepEqual(await rank(),[{...rows[0],[field]:value}])
  }
  await toggle();await panel.getByLabel('个人备注',{exact:true}).uncheck();await save();await toggle()
  await click('综合');await cloud()
  const before=(await calls()).length
  await send('旅行')
  assert.equal((await calls()).length,before+4)
  assert.deepEqual(await titles(),['夏天','旅行日记'])
  await click('个性推荐');await cloud();await send('另一本')
  const suggest=(await calls()).at(-2).input
  assert(suggest.includes('青春')&&suggest.includes('远山')&&!suggest.includes('治愈'))
  await send('另一本')
  assert.equal((await calls()).at(-2).input,suggest)
  assert.deepEqual(await titles(),['旅行日记'])
  await click('换一批');await done()
  assert((await last().innerText()).includes('保留上批书单'))
  assert.equal((await calls()).at(-1).input,suggest)
  await p.evaluate(()=>window.extra=true)
  await click('换一批');await done()
  assert.deepEqual(await titles(),['新的旅程'])
  assert.equal((await calls()).at(-2).input,suggest)
  await p.evaluate(()=>window.extra=false)
  await send('另一本')
  assert.deepEqual(await titles(),['旅行日记'])
  await click('在线');await cloud()
  await p.evaluate(()=>{window.failure='timeout';site.length=0})
  const planned=(await calls()).length
  await send('不要将我的原问题发给站内')
  assert((await last().innerText()).includes('请求超时'))
  assert.equal((await calls()).length,planned+1)
  assert.equal(await p.evaluate(()=>site.length),0)
  await p.evaluate(()=>{window.failure='';window.mountain='雪峰'})
  await send('高山')
  assert.deepEqual(await titles(),['雪峰攀登'])
  await p.evaluate(()=>window.mountain='山岳')
  await send('高山')
  assert.equal((await calls()).at(-2).input,'高山')
  assert.deepEqual(await titles(),['山岳旅行'])
  await shot('ai-independent-mountains')
  await p.evaluate(()=>{window.mountain='';window.rich=true;site.length=0;window.peak=0;window.badRank=true})
  await send('找新书')
  const state=await p.evaluate(()=>({site,details,peak}))
  assert.equal(state.peak,2)
  assert.deepEqual(state.site,['海风','海風','潮汐','旅路'].map(keyword=>({keyword,page:1,sort:'View',year:2022,month:8})))
  assert.equal(state.details.length,8)
  const expectedWeb=['绿野仙踪','首词独有',...Array.from({length:7},(_,i)=>'稀疏'+(i+1))]
  assert.deepEqual(await titles(),expectedWeb)
  assert((await text()).includes('保留站内融合顺序'))
  const webRows=await rank()
  assert.deepEqual(webRows.map(r=>r.title),expectedWeb)
  assert(webRows.every((r,i)=>r.ref===i+1&&Object.keys(r).every(k=>['ref','title','author','category','tags','summary'].includes(k))))
  assert.equal(webRows[2].summary,'公开简介')
  assert.equal(await p.getByRole('button',{name:'继续追问'}).count(),0)
  await shot('ai-rrf')
  await p.evaluate(()=>{window.badRank=false;window.sort='Like'})
  await send('换一种排序')
  assert.equal(await p.evaluate(()=>site.at(-1).sort),'Like')
  assert.deepEqual(await titles(),['绿野仙踪'])
  assert((await last().innerText()).includes('简明理由'))
  await local();await cloud()
  await p.evaluate(()=>window.badRank=true);await send('出门玩')
  assert.deepEqual(await titles(),[])
  await send('旅行')
  assert.deepEqual(await titles(),['夏天'])
  assert((await last().innerText()).includes('仅为关键词匹配'))
  assert.equal(await p.getByRole('button',{name:'继续追问'}).count(),0)
  await p.evaluate(()=>{window.badRank=false;window.emptyRank=true})
  await send('旅行')
  assert.deepEqual(await titles(),[])
  assert((await last().innerText()).includes('暂无匹配'))
  await p.evaluate(()=>window.emptyRank=false)
  await toggle()
  await panel.locator('.limits summary').click()
  const numeric=panel.locator('.limits input')
  await numeric.nth(0).fill('61')
  await panel.getByText('保存',{exact:true}).click()
  await panel.locator('[role=status]').filter({hasText:'整数'}).waitFor()
  await numeric.nth(0).fill('5')
  await numeric.nth(1).fill('4096')
  await numeric.nth(2).fill('120')
  await save();await toggle()
  await cloud();await send('旅行')
  assert.equal((await calls()).at(-1).timeout,120)
  assert.equal((await calls()).at(-1).maxTokens,4096)
  await click('在线');await cloud();await send('四词')
  assert.equal((await rank()).length,5)
  await local();await cloud()
  await p.evaluate(()=>window.badRank=false)
  for(const [code,label] of [['http429','请求过多'],['http401','密钥失效'],['timeout','请求超时'],['network','连接失败']]){
    await p.evaluate(code=>window.failure=code,code);await send('旅行')
    assert((await last().innerText()).includes(label))
    assert.deepEqual(await titles(),['夏天'])
  }
  assert((await calls()).every(r=>!('outputMode' in r)&&!('thinking' in r)&&!('key' in r)))
  assert(!JSON.stringify(await calls()).match(/私有账户样本|无关书目样本|模拟账号|synthetic-only|vector-only|cookie|sources|favorite|username|owners|confirmed|customTags|uid/i))
  await p.evaluate(()=>{window.failure='';window.delay=true})
  const delayed=async q=>{
    await p.evaluate(()=>delete window.release)
    await start(q);await p.waitForFunction(()=>!!window.release)
  }
  await delayed('中止');await click('停止');await p.evaluate(()=>release())
  assert((await text()).includes('已停止'))
  assert(await p.evaluate(()=>cancelled.includes(requests.at(-1).id)))
  await delayed('旧请求');await click('综合');await p.evaluate(()=>release())
  assert(!(await text()).includes('迟到'))
  await cloud();await delayed('账号隔离');await tab('我的');await click('切换')
  await p.locator('.profile-box b').filter({hasText:'模拟账号'}).waitFor()
  const sent=(await calls()).length
  await p.evaluate(()=>release());await tab('AI 搜索')
  assert.equal((await calls()).length,sent)
  assert(!(await text()).includes('账号隔离'))
  assert.equal(await recent.count(),0)
  assert(await p.evaluate(()=>JSON.parse(localStorage['mobile.ai.questions.v1.guest'])[0]==='账号隔离'))
  await send('新账号问题')
  assert.deepEqual(await p.evaluate(()=>JSON.parse(localStorage['mobile.ai.questions.v1.123'])),['新账号问题'])
  console.log('PASS independent planning and embeddings, follow-up recovery, batch rotation, varied rankings, delayed archive, scope, budgets, four modes, profiles, private fields, context, history, covers, RVI1, View/date, two workers, eight details, RRF fallback, cancellation and account isolation')
}
