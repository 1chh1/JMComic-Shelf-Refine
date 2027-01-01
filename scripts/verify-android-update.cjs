exports.install=()=>addEventListener('DOMContentLoaded',()=>{
  window.opened=[]
  window.checks=0
  window.JMGallery={androidVersion:()=>window.current||'8.5.3',openProject:release=>{
    if(window.noBrowser)return false
    opened.push(release)
    return true
  }}
  const invoke=window.__TAURI_INTERNALS__.invoke
  window.__TAURI_INTERNALS__.invoke=async(cmd,a)=>{
    if(cmd!=='android_release')return invoke(cmd,a)
    checks++
    if(window.hold)await new Promise(r=>window.resumeCheck=r)
    if(typeof window.reply==='string')throw window.reply
    return window.reply
  }
})
exports.run=async({p,assert,click,wait})=>{
  await click('我的');await wait('.about')
  assert((await p.locator('.identity').innerText()).includes('Android · 8.5.3'))
  await p.waitForFunction(()=>document.querySelector('.identity img').naturalWidth>0)
  assert.equal(await p.evaluate(()=>checks),0)
  await click('GitHub 项目主页 ↗')
  const opened=()=>p.evaluate(()=>window.opened)
  assert.deepEqual(await opened(),[false])
  const exe='JMComic-Shelf-Refine-v7.4.2-Windows-x64.exe'
  const pack=(v,suffix='')=>'JMComic-Shelf-Refine-v'+v+'-Android-arm64'+suffix+'.apk'
  const release=(v,suffix='')=>['windows-7.4.2-android-'+v,[exe,pack(v,suffix)]]
  const check=async reply=>{await p.evaluate(x=>window.reply=x,reply);await click('检查更新')}
  for(const [reply,msg] of [[release('8.4.2','-login-fix'),'最新版本'],[release('8.5.3','-login-fix'),'最新版本'],
    [['v10.0.0',[exe]],'没有可用'],[['windows-11.0.0',[exe]],'没有可用'],
    [['android-8.6.0',[pack('8.7.0')]],'不一致'],[['v10.0.0',[pack('8.7.0')]],'格式'],
    [release('8.bad.0'),'格式'],['network','网络'],['timeout','超时'],['rate','限流'],['missing','正式发布']]){
    await check(reply)
    assert((await p.locator('.about [role=status]').innerText()).includes(msg),msg)
  }
  await p.evaluate(()=>window.hold=true)
  await check(release('8.5.4'))
  assert(await p.locator('.about .ref-primary').isDisabled())
  await p.evaluate(()=>{window.hold=false;resumeCheck()})
  await click('取消');assert.deepEqual(await opened(),[false])
  await check(release('8.10.0'));await click('前往发布页')
  assert.deepEqual(await opened(),[false,true])
  await p.evaluate(()=>window.noBrowser=true)
  await click('GitHub 项目主页 ↗')
  const url='https://github.com/1chh1/JMComic-Shelf-Refine'
  assert.equal(await p.locator('.copy').innerText(),url)
  await check(release('8.6.0'));await click('前往发布页')
  assert.equal(await p.locator('.copy').innerText(),url+'/releases/latest')
  await p.addInitScript(()=>window.current='8.9.0')
  await p.reload();await wait('.feature');await click('我的')
  await check(release('8.10.0'));await click('取消')
  console.log('PASS manual release, version, APK/tag, errors, cancel, fixed browser targets, copy fallback')
}
