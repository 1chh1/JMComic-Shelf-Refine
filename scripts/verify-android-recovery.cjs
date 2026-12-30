// Offline WebView contract. Native storage is exercised separately.
exports.install=()=>addEventListener('DOMContentLoaded',()=>{
 const invoke=window.__TAURI_INTERNALS__.invoke
 window.resets=[]
 window.rows=[{uid:'123',name:'模拟账号',count:1}]
 window.keys=['chat','embedding']
 window.__TAURI_INTERNALS__.invoke=async(cmd,a)=>{
  const kind=a?.action?.kind
  if(cmd==='mobile_accounts'){
   if(kind==='restore'&&sessionStorage.broken)throw '模拟旧密钥丢失'
   if(kind==='resetModels'){resets.push(kind);window.keys=[];return null}
   if(kind==='resetSessions'){resets.push(kind);window.rows=[];window.uid=null
    if(window.partial)return {incomplete:true}
    window.broken=false;delete sessionStorage.broken;return null}
   if(kind==='list'&&(window.broken||sessionStorage.broken))throw '模拟密文损坏'
  }
  if(cmd==='ai_key'){
   if(window.keys.length===2)throw 'vault'
   if(a.key&&window.holdSave)await new Promise(resolve=>window.saved=resolve)
   if(a.key)window.keys.push(a.embedding?'embedding':'chat')
   return window.keys.length>0
  }
  if(cmd==='mobile_library'){
   if(kind==='pickReplacement')return window.abortPick?null:{token:'fresh',books:1,accounts:1,hidden:0,limited:0}
   if(kind==='replace'){
    if(a.action.token!=='fresh')throw 'bad token'
    window.library.revision='fresh'
    window.library.archive.comics={1:window.library.archive.comics[1]}
    window.library.archive.notes={1:{alias:'重建成功',description:''}}
    return structuredClone(window.library)
   }
  }
  return invoke(cmd,a)
 }
})
exports.run=async({p,assert,wait,click,back})=>{
 const tab=async name=>{await click(name);await p.waitForTimeout(400)}
 await tab('我的')
 await click('切换')
 await p.locator('.profile-box b').filter({hasText:'模拟账号'}).waitFor()
 await p.getByText('收藏总览 · 导入桌面档案',{exact:false}).first().click()
 await wait('.archive81')
 const danger='清空本地档案并重新导入'
 const begin=async()=>{await click(danger);await click('继续选择档案')}
 await click(danger);await back()
 await click('导入桌面档案');await click('确认合并');await wait('.archive81 article')
 const read=()=>p.evaluate(()=>window.library)
 const original=await read()
 await click(danger);await click('取消')
 await p.evaluate(()=>window.abortPick=true)
 await begin();assert.deepEqual(await read(),original)
 await p.evaluate(()=>window.abortPick=false)
 await begin();await wait('.sheet');assert.equal(await p.locator('.sheet').count(),1)
 await back();assert.deepEqual(await read(),original)
 await click('导入桌面档案');await wait('.numbers');await back()
 await tab('AI 搜索');await p.locator('.ai form input').fill('夏天');await click('发送');await wait('.hit')
 await tab('书架');await begin();await click('确认清空并重新导入')
 await p.locator('.archive81 article').filter({hasText:'重建成功'}).first().waitFor()
 await tab('AI 搜索');assert.equal(await p.locator('.hit').count(),0)
 await tab('我的')
 const rebuilt=await read()
 const sessions='重置本机登录会话',models='重置本机 AI 密钥'
 const reset=async name=>{await click(name);await click('继续重置');await click('确认'+name);await p.locator('.sheet').waitFor({state:'hidden'})}
 for(const name of [sessions,models]){
  await click(name);await back()
  await click(name);await click('继续重置');await click('取消')
 }
 assert.deepEqual(await p.evaluate(()=>resets),[])
 const panel=p.locator('.slide:not([inert]) .models')
 await panel.locator('.model-link').click()
 await panel.getByText('安全存储不可用').waitFor()
 await panel.locator('input[type=password]').fill('discard-draft')
 await reset(models);await reset(models)
 assert.equal(await panel.locator('input[type=password]').inputValue(),'')
 assert.equal(await p.evaluate(()=>window.uid),'123')
 assert.deepEqual(await p.evaluate(()=>window.keys),[])
 await panel.locator('input[type=password]').fill('synthetic-only')
 await p.evaluate(()=>window.holdSave=true)
 await panel.getByText('保存',{exact:true}).click()
 await p.waitForFunction(()=>!!window.saved)
 assert(await p.getByRole('button',{name:models,exact:true}).isDisabled())
 assert(await p.getByRole('button',{name:sessions,exact:true}).isDisabled())
 await p.evaluate(()=>window.saved())
 await panel.getByText('配置与密钥已保存').waitFor()
 await p.evaluate(()=>window.broken=true)
 await reset(sessions);await reset(sessions)
 await p.locator('.profile-box b').filter({hasText:'尚未登录'}).waitFor()
 assert.equal(await p.locator('.account-row').count(),0)
 assert.deepEqual(await p.evaluate(()=>window.keys),['chat'])
 assert.deepEqual(await p.evaluate(()=>resets),['resetModels','resetModels','resetSessions','resetSessions'])
 assert.deepEqual(await read(),rebuilt)
 assert.deepEqual(await p.evaluate(()=>JSON.parse(localStorage['mobile.ai.questions.v1.123'])),['夏天'])
 assert(!await p.evaluate(()=>calls.some(([cmd,a])=>cmd==='mobile_accounts'&&a.action.kind==='favorite')))
 await p.evaluate(()=>sessionStorage.broken='1')
 await p.reload();await wait('.feature');await tab('我的')
 await p.getByText('模拟密文损坏',{exact:true}).first().waitFor()
 await p.evaluate(()=>window.partial=true)
 await reset(sessions)
 await p.getByText('已退出，登录会话清理可能未完成，请重试',{exact:false}).first().waitFor()
 await p.evaluate(()=>window.partial=false)
 await reset(sessions)
 await p.locator('.profile-box button').click();await wait('.n-dialog')
 await p.locator('.n-dialog input').first().fill('demo')
 await p.locator('.n-dialog input[type=password]').fill('offline-only')
 await p.locator('.n-dialog input[type=password]').press('Enter')
 await p.locator('.profile-box b').filter({hasText:'模拟账号'}).waitFor()
 console.log('PASS archive cancellation, replacement, stale AI cards, recovery confirmations, isolation, repeated resets and saved history')
}
